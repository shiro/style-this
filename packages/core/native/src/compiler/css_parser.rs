use super::atomic::{atomic_prefix, declaration_property};
use lightningcss::properties::{Property, PropertyId};
use lightningcss::rules::CssRule;
use lightningcss::stylesheet::{ParserOptions, StyleSheet};
use std::iter::Peekable;

/// Result of parsing a CSS block
#[derive(Debug, Clone)]
pub struct ParseCssResult {
    /// Statements that can be atomized (simple top-level declarations), in source order
    pub atomizable: Vec<String>,
    /// Remaining CSS that cannot be atomized (media queries, nested rules, etc.)
    pub non_atomizable: Option<String>,
}

pub fn parse_css(css: &str) -> ParseCssResult {
    // STRATEGY:
    // 1. Split CSS into top-level segments (declarations and blocks) by tracking brace depth,
    //    each segment is a slice of the original CSS, so multi-line declarations stay intact.
    // 2. For each top-level declaration, validate it with lightningcss.
    // 3. Join the segments that can't be atomized to get the non-atomizable CSS.
    //
    // WHY NOT use lightningcss to parse the whole wrapped CSS?
    // - lightningcss normalizes CSS: `color: red` -> `RGBA(...)`, `margin: 10px` -> `Margin { top: ... }`
    // - We need to preserve ORIGINAL TEXT for proper formatting and special values like calc()
    // - lightningcss also puts bare declarations in NestedDeclarationsRule, not declarations

    let mut atomizable: Vec<String> = Vec::new();
    let mut non_atomizable: Vec<&str> = Vec::new();

    let stripped = strip_comments(css);

    for segment in split_top_level_segments(&stripped) {
        match segment {
            TopLevelSegment::Declaration(decl_text) if has_empty_value(decl_text) => {}
            TopLevelSegment::Declaration(decl_text) if is_atomizable_declaration(decl_text) => {
                let normalized = normalize_declaration(declaration_text(decl_text));
                atomizable.retain(|existing| existing != &normalized);
                atomizable.push(normalized);
            }
            TopLevelSegment::Declaration(text) | TopLevelSegment::Block(text) => {
                non_atomizable.push(text);
            }
        }
    }

    let non_atomizable = (!non_atomizable.is_empty()).then(|| {
        let mut output = String::new();
        for text in non_atomizable {
            if !output.is_empty() {
                // a declaration ended by a stray `}` has no `;`
                if !output.ends_with([';', '}']) || ends_with_escape(&output[..output.len() - 1]) {
                    output.push(';');
                }
                output.push('\n');
            }
            output.push_str(strip_leading_lines(text));
        }
        close_at_eof(&mut output);
        if css.ends_with('\n') {
            output.push('\n');
        }
        output
    });

    ParseCssResult {
        atomizable,
        non_atomizable,
    }
}

/// Represents a top-level CSS segment, a slice of the original CSS
enum TopLevelSegment<'a> {
    /// A CSS declaration (e.g., "color: red;" or multi-line)
    Declaration(&'a str),
    /// A block including its prelude (e.g., "@media (...) { ... }" or "&:hover { ... }")
    Block(&'a str),
}

/// Strips surrounding whitespace, but keeps the indentation of the first line.
fn strip_leading_lines(text: &str) -> &str {
    let text = trim_css_end(text);
    let content_start = text.len() - text.trim_ascii_start().len();
    let line_start = text[..content_start]
        .rfind('\n')
        .map(|idx| idx + 1)
        .unwrap_or(0);
    &text[line_start..]
}

/// A slice of CSS, see `tokens`.
#[derive(Clone, Copy)]
struct Token<'a> {
    kind: Kind,
    text: &'a str,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// A character outside escapes, strings, urls and comments, e.g. a delimiter
    Char(char),
    /// A `\` and the escaped character, an escaped `\r\n` is a single newline. A hex escape has up
    /// to 6 digits and the optional whitespace ending it, e.g. `\31 `.
    Escape,
    /// A string with its quotes, an unescaped newline ends a (bad) string. Unclosed at EOF.
    String { closed: bool },
    /// The `(` and arguments of an unquoted url, e.g. `(a/*.png)`. An unquoted url is a single
    /// token, quotes and `/*` in it don't start strings/comments.
    Url { closed: bool },
    /// A comment, unterminated ones run to the end
    Comment,
}

/// Splits CSS into tokens with their start index, together they're the whole CSS. Delimiters
/// (`Kind::Char`) in escapes, strings, urls and comments aren't delimiters, e.g. `a\;b` or `"}"`.
fn tokens(css: &str) -> impl Iterator<Item = (usize, Token<'_>)> {
    let mut start = 0;
    std::iter::from_fn(move || {
        let rest = &css[start..];
        let ch = rest.chars().next()?;
        let (kind, len) = match ch {
            '\\' => (Kind::Escape, escape_len(rest)),
            '\'' | '"' => string_token(rest, ch),
            '/' if rest[1..].starts_with('*') => (
                Kind::Comment,
                rest[2..].find("*/").map_or(rest.len(), |end| end + 4),
            ),
            '(' => match unquoted_url_end(css, start) {
                Some((end, closed)) => (Kind::Url { closed }, end - start),
                None => (Kind::Char(ch), 1),
            },
            _ => (Kind::Char(ch), ch.len_utf8()),
        };
        let token = Token {
            kind,
            text: &rest[..len],
        };
        start += len;
        Some((start - len, token))
    })
}

/// Splits a value into its top-level components, e.g. `1px solid rgb(1 2 3)` into 3. They're
/// separated by whitespace and comments, a function also ends at its `)`.
pub fn split_components(value: &str) -> Vec<&str> {
    let mut components = Vec::new();
    let mut component_start = 0;
    let mut depth = 0usize;
    for (idx, token) in tokens(value) {
        let token_end = idx + token.text.len();
        let component_end = match token.kind {
            Kind::Char('(') => {
                depth += 1;
                continue;
            }
            Kind::Char(')') => {
                depth = depth.saturating_sub(1);
                token_end
            }
            Kind::Char(ch) if ch.is_ascii_whitespace() => idx,
            Kind::Comment => idx,
            _ => continue,
        };
        if depth == 0 {
            components.push(&value[component_start..component_end]);
            component_start = token_end;
        }
    }
    components.push(&value[component_start..]);
    components.retain(|component| !component.is_empty());
    components
}

/// The length of the escape at the start of `css`, see `Kind::Escape`.
fn escape_len(css: &str) -> usize {
    let rest = &css[1..];
    let hex = rest
        .bytes()
        .take(6)
        .take_while(u8::is_ascii_hexdigit)
        .count();
    let next = &rest[hex..];
    let next_len = if next.starts_with("\r\n") {
        2
    } else {
        next.chars().next().map_or(0, char::len_utf8)
    };
    match hex {
        0 => 1 + next_len,
        _ if next.starts_with(|ch: char| ch.is_ascii_whitespace()) => 1 + hex + next_len,
        _ => 1 + hex,
    }
}

/// The string at the start of `css`, see `Kind::String`.
fn string_token(css: &str, quote: char) -> (Kind, usize) {
    let mut len = 1;
    while let Some(ch) = css[len..].chars().next() {
        if ch == '\\' {
            len += escape_len(&css[len..]);
            continue;
        }
        len += ch.len_utf8();
        if ch == quote || is_newline(ch) {
            return (Kind::String { closed: true }, len);
        }
    }
    (Kind::String { closed: false }, len)
}

/// An unescaped newline ends a (bad) string.
fn is_newline(ch: char) -> bool {
    matches!(ch, '\n' | '\r' | '\x0c')
}

/// If the `(` at `paren_idx` starts an unquoted url, e.g. `url(a/*.png)`, the end of the url (after
/// its `)`) and whether it's closed.
fn unquoted_url_end(css: &str, paren_idx: usize) -> Option<(usize, bool)> {
    let args = &css[paren_idx + 1..];
    if !ends_with_url_function_name(&css[..paren_idx])
        || args.trim_ascii_start().starts_with(['\'', '"'])
    {
        return None;
    }
    let mut escaped = false;
    for (idx, ch) in args.char_indices() {
        if ch == ')' && !escaped {
            return Some((paren_idx + 1 + idx + 1, true));
        }
        escaped = ch == '\\' && !escaped;
    }
    Some((css.len(), false))
}

fn ends_with_url_function_name(css: &str) -> bool {
    let Some(name_start) = css
        .len()
        .checked_sub(3)
        .filter(|&idx| css.is_char_boundary(idx))
    else {
        return false;
    };
    css[name_start..].eq_ignore_ascii_case("url")
        && !css[..name_start].ends_with(|ch: char| {
            ch.is_ascii_alphanumeric() || !ch.is_ascii() || matches!(ch, '-' | '_' | '\\')
        })
}

/// Replaces comments with whitespace, so `;` and braces inside them don't split segments.
/// Newlines are kept so line numbers stay the same, unterminated comments run to the end.
/// Comments inside a compound selector are dropped, whitespace would make it a descendant selector
/// (`.a/* b */.c`).
fn strip_comments(css: &str) -> String {
    let mut output = String::with_capacity(css.len());
    for (start, token) in tokens(css) {
        match token.kind {
            Kind::Comment
                if !output.ends_with(|ch: char| ch.is_ascii_whitespace())
                    && starts_with_subclass_selector_after_comments(
                        &css[start + token.text.len()..],
                    ) => {}
            Kind::Comment => output.extend(
                token
                    .text
                    .chars()
                    .map(|ch| if ch == '\n' { '\n' } else { ' ' }),
            ),
            _ => output.push_str(token.text),
        }
    }
    output
}

/// Like `starts_with_subclass_selector`, but skips the comments directly after `css` first, so
/// `/* 1 *//* 2 */.b` counts.
fn starts_with_subclass_selector_after_comments(css: &str) -> bool {
    tokens(css)
        .find(|(_, token)| token.kind != Kind::Comment)
        .is_some_and(|(start, _)| starts_with_subclass_selector(&css[start..]))
}

/// Whether `css` starts with a class, id, attribute or pseudo selector. In values none of these can
/// become part of the token before it, a number like `.5` could.
fn starts_with_subclass_selector(css: &str) -> bool {
    css.starts_with(['#', '[', ':'])
        || css
            .strip_prefix('.')
            .is_some_and(|name| !name.starts_with(|ch: char| ch.is_ascii_digit()))
}

/// Normalizes a declaration so equivalent ones get the same atomic class: `property: value` with
/// the (never custom, so case-insensitive) property lowercased, see `normalize_whitespace`.
fn normalize_declaration(declaration: &str) -> String {
    let (property, value) = declaration.split_once(':').unwrap_or((declaration, ""));
    format!(
        "{}: {}",
        property.trim_ascii().to_ascii_lowercase(),
        normalize_whitespace(trim_css(value))
    )
}

/// A declaration without surrounding whitespace and `;`, see `trim_css`. A `;` in an unclosed
/// string or function (e.g. `calc(1px;`) is part of the value.
fn declaration_text(decl_text: &str) -> &str {
    let text = trim_css(decl_text);
    match text.strip_suffix(';') {
        Some(without_semi) if !ends_with_escape(without_semi) && eof_closers(text).is_empty() => {
            trim_css_end(without_semi)
        }
        _ => text,
    }
}

/// Trims CSS whitespace, see `trim_css_end`.
pub fn trim_css(css: &str) -> &str {
    trim_css_end(css.trim_ascii_start())
}

/// Trims trailing CSS whitespace, which is only ASCII (e.g. U+00A0 is a name character), except
/// escaped whitespace, e.g. `a\ ` is kept, and whitespace in a string, e.g. `"a ` at EOF.
fn trim_css_end(css: &str) -> &str {
    let mut end = css.trim_ascii_end().len();
    if end < css.len() && ends_with_escape(&css[..end]) {
        end += 1;
    }
    // up to the newline ending a (bad) string, otherwise the string would be closed at EOF
    if end < css.len() && matches!(eof_closers(&css[..end]).last(), Some('\'' | '"')) {
        end = css[end..]
            .find(is_newline)
            .map_or(css.len(), |newline| end + newline + 1);
    }
    &css[..end]
}

/// Whether the character after `css` is escaped, i.e. `css` ends with an odd number of `\`.
fn ends_with_escape(css: &str) -> bool {
    css.bytes().rev().take_while(|&b| b == b'\\').count() % 2 == 1
}

/// Collapses whitespace runs (e.g. from stripped comments or line breaks) into a single space,
/// drops it inside `()`/`[]` edges, before `,` and around `/`, and puts a single space after `,`,
/// where it's insignificant. Function names are lowercased, see
/// `is_case_insensitive_function_name`. Strings and unquoted urls are kept, escaped characters aren't
/// delimiters and the optional whitespace ending a hex escape becomes its own space, e.g. `\31  a`
/// is `1 a`.
fn normalize_whitespace(css: &str) -> String {
    let mut output = String::with_capacity(css.len());
    let mut tokens = tokens(css).map(|(_, token)| token).peekable();

    // output index where the current identifier starts and whether it contains escapes
    let mut name: Option<(usize, bool)> = None;

    while let Some(token) = tokens.next() {
        let ch = match token.kind {
            Kind::Escape => {
                name.get_or_insert((output.len(), false)).1 = true;
                let trimmed = token.text.trim_ascii_end();
                let is_hex = token.text[1..].starts_with(|ch: char| ch.is_ascii_hexdigit());
                if is_hex && trimmed.len() < token.text.len() {
                    output.push_str(trimmed);
                    output.push(' ');
                } else {
                    output.push_str(token.text);
                }
                continue;
            }
            Kind::Char(ch) if is_name_char(ch) => {
                if name.is_none()
                    && output
                        .chars()
                        .last()
                        .is_none_or(|prev| prev.is_ascii_whitespace() || "(,/[".contains(prev))
                {
                    name = Some((output.len(), false));
                }
                output.push(ch);
                continue;
            }
            Kind::Char(ch) => Some(ch),
            _ => None,
        };
        if let Some((start, false)) = name.take()
            && matches!(token.kind, Kind::Char('(') | Kind::Url { .. })
            && is_case_insensitive_function_name(&output[start..])
        {
            output[start..].make_ascii_lowercase();
        }
        output.push_str(token.text);
        match ch {
            Some('(' | '[') => {
                skip_whitespace(&mut tokens);
            }
            Some(',') => {
                if skip_whitespace(&mut tokens).is_some_and(|ch| !matches!(ch, ')' | ']')) {
                    output.push(' ');
                }
            }
            // `/ *` must not become a comment
            Some('/') => {
                if skip_whitespace(&mut tokens) == Some('*') {
                    output.push(' ');
                }
            }
            Some(ch) if ch.is_ascii_whitespace() => {
                output.pop();
                let next = skip_whitespace(&mut tokens);
                if next.is_some_and(|ch| !matches!(ch, ')' | ']' | ',' | '/'))
                    || next == Some('/') && output.ends_with('*')
                {
                    output.push(' ');
                }
            }
            _ => {}
        }
    }

    close_at_eof(&mut output);
    output
}

/// Skips whitespace tokens, returns the next character.
fn skip_whitespace<'a>(tokens: &mut Peekable<impl Iterator<Item = Token<'a>>>) -> Option<char> {
    while tokens
        .next_if(|token| matches!(token.kind, Kind::Char(ch) if ch.is_ascii_whitespace()))
        .is_some()
    {}
    tokens.peek().and_then(|token| token.text.chars().next())
}

fn is_name_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_') || !ch.is_ascii()
}

/// Function names are case-insensitive, except dashed (custom) ones, e.g. `--Fn()`.
fn is_case_insensitive_function_name(name: &str) -> bool {
    let name = name.strip_prefix('-').unwrap_or(name);
    name.starts_with(|ch: char| is_name_char(ch) && ch != '-' && !ch.is_ascii_digit())
}

/// Strings, urls, functions, blocks and comments left open at the end of the CSS, and a trailing `\`, would
/// swallow what follows once the CSS is emitted or joined (e.g. `content: "a }` or `a\; b`). Per
/// css-syntax they're closed at EOF and the `\` is U+FFFD (ignored in strings), so do the same.
fn close_at_eof(css: &mut String) {
    if ends_with_unclosed_comment(css) {
        css.push_str("*/");
    }
    let closers = eof_closers(css);
    if ends_with_escape(css) {
        css.pop();
        if !matches!(closers.last(), Some('\'' | '"')) {
            css.push('\u{fffd}');
        }
    }
    css.extend(closers.into_iter().rev());
}

/// Whether the CSS ends in a comment without `*/`, e.g. `color: red; /* todo`.
fn ends_with_unclosed_comment(css: &str) -> bool {
    tokens(css).last().is_some_and(|(_, token)| {
        token.kind == Kind::Comment && (token.text.len() < 4 || !token.text.ends_with("*/"))
    })
}

/// Closes what's left open in an emitted rule, or in the CSS of `css.global` which has no wrapper, so
/// it can't swallow the rules after it. Others aren't changed.
///
/// Only plain `css` is closed. A preprocessor (`scss`, `less`, ...) already fails on what's left
/// open, closing it would hide that. Its syntax isn't tokenized here either: `//` comments aren't
/// known, so `// todo (later` would get a stray `)` and `// }` would close the wrapper early. The
/// same goes for any rule with a `//` outside of strings, urls and comments, e.g. PostCSS with a
/// `postcss-scss` parser on `.css` files, plain CSS never has one.
pub fn close_rule(rule: &str, global: bool, css_extension: &str) -> String {
    if !is_plain_css(css_extension) || has_line_comment(rule) {
        return rule.to_string();
    }
    // the wrapper's `}` is part of whatever is unclosed, it's closed last instead
    let css = if global {
        rule
    } else {
        rule.strip_suffix('}').unwrap_or(rule)
    };
    let mut css = css.to_string();
    close_at_eof(&mut css);
    css
}

/// Whether the CSS of a block has a `}` that closes nothing. `parse_css` drops it, in default mode it
/// closes the generated rule, so what follows it isn't part of the class.
pub fn has_stray_brace(css: &str) -> bool {
    let mut brace_depth = 0usize;
    let mut paren_depth = 0usize;
    for (_, token) in tokens(css) {
        match token.kind {
            Kind::Char('(') => paren_depth += 1,
            Kind::Char(')') => paren_depth = paren_depth.saturating_sub(1),
            Kind::Char('{') if paren_depth == 0 => brace_depth += 1,
            Kind::Char('}') if paren_depth == 0 => {
                let Some(depth) = brace_depth.checked_sub(1) else {
                    return true;
                };
                brace_depth = depth;
            }
            _ => {}
        }
    }
    false
}

/// `has_stray_brace` of a rule emitted in default mode, or of the CSS of `css.global`. Preprocessor
/// rules and ones with `//` comments aren't checked, the brace may be in a comment, see `close_rule`.
pub fn has_stray_brace_in_rule(rule: &str, global: bool, css_extension: &str) -> bool {
    let css = if global {
        Some(rule)
    } else {
        rule.split_once('{')
            .map(|(_, css)| css.strip_suffix('}').unwrap_or(css))
    };
    is_plain_css(css_extension) && !has_line_comment(rule) && css.is_some_and(has_stray_brace)
}

/// At-rules that are only valid at the top level, browsers ignore them inside of a style rule.
const TOP_LEVEL_AT_RULES: &[&str] = &[
    "keyframes",
    "font-face",
    "property",
    "counter-style",
    "font-feature-values",
    "font-palette-values",
    "position-try",
    "view-transition",
    "page",
];

/// Moves the at-rules that are only valid at the top level (e.g. `@keyframes`) from the body of an
/// emitted rule to after it. Preprocessors do that themselves, their CSS isn't changed, see
/// `close_rule`.
pub fn hoist_top_level_at_rules(rule: String, css_extension: &str) -> String {
    if !rule.contains('@') || !is_plain_css(css_extension) || has_line_comment(&rule) {
        return rule;
    }
    let Some((selector, body)) = rule.strip_suffix('}').and_then(|rule| rule.split_once('{'))
    else {
        return rule;
    };

    // the last `}` isn't the one of the rule, e.g. `color: red; } @keyframes a { b {} `
    if has_stray_brace(body) {
        return rule;
    }

    let mut rest = String::new();
    let mut hoisted = String::new();
    let mut copied = 0;
    for segment in split_top_level_segments(body) {
        let TopLevelSegment::Block(block) = segment else {
            continue;
        };
        let Some((start, _)) = tokens(block).find(|(_, token)| {
            token.kind != Kind::Comment
                && !matches!(token.kind, Kind::Char(ch) if ch.is_ascii_whitespace())
        }) else {
            continue;
        };
        // what closes an unclosed one is part of the rest
        if !is_top_level_at_rule(&block[start..]) || !eof_closers(block).is_empty() {
            continue;
        }
        // segments are slices of the body
        let block_start = block.as_ptr() as usize - body.as_ptr() as usize;
        rest.push_str(&body[copied..block_start + start]);
        copied = block_start + block.len();
        hoisted.push('\n');
        hoisted.push_str(&block[start..]);
    }
    if hoisted.is_empty() {
        return rule;
    }
    rest.push_str(&body[copied..]);
    format!("{selector}{{{rest}}}{hoisted}")
}

fn is_top_level_at_rule(css: &str) -> bool {
    let Some(css) = css.strip_prefix('@') else {
        return false;
    };
    let name = css[..css.find(|ch| !is_name_char(ch)).unwrap_or(css.len())].to_ascii_lowercase();
    let name = ["-webkit-", "-moz-", "-o-"]
        .iter()
        .find_map(|vendor| name.strip_prefix(vendor))
        .unwrap_or(&name);
    TOP_LEVEL_AT_RULES.contains(&name)
}

/// Replaces the relative urls (`./` and `../`) of `url()`s. Only in plain CSS, see `close_rule`.
pub fn replace_relative_urls(
    css: &str,
    css_extension: &str,
    mut replace: impl FnMut(&str) -> Option<String>,
) -> String {
    if !css.contains("./") || !is_plain_css(css_extension) || has_line_comment(css) {
        return css.to_string();
    }
    // escapes would have to be decoded
    let mut replace = |url: &str| {
        // without a path, e.g. `./#id`, there's no file to resolve
        let is_relative = url.starts_with("../")
            || url
                .strip_prefix("./")
                .is_some_and(|path| !path.is_empty() && !path.starts_with(['?', '#']));
        let url = (is_relative && !url.contains('\\')).then(|| replace(url))??;
        Some(format!(
            "\"{}\"",
            url.replace('\\', "\\\\").replace('"', "\\\"")
        ))
    };

    let mut output = String::with_capacity(css.len());
    let mut in_url = false;
    for (start, token) in tokens(css) {
        let replaced = match token.kind {
            Kind::Url { closed: true } => replace(trim_css(&token.text[1..token.text.len() - 1]))
                .map(|url| format!("({url})")),
            Kind::String { closed: true } if in_url && !token.text.ends_with(is_newline) => {
                replace(&token.text[1..token.text.len() - 1])
            }
            _ => None,
        };
        in_url = match token.kind {
            Kind::Char('(') => ends_with_url_function_name(&css[..start]),
            Kind::Char(ch) if ch.is_ascii_whitespace() => in_url,
            _ => false,
        };
        output.push_str(replaced.as_deref().unwrap_or(token.text));
    }
    output
}

/// `css` and `module.css`, but not `pcss` and the like, they may use the `postcss-scss` parser.
fn is_plain_css(css_extension: &str) -> bool {
    let extension = css_extension.to_ascii_lowercase();
    extension == "css" || extension.ends_with(".css")
}

/// Whether the CSS has `//` outside of strings, urls, escapes and comments, a line comment of
/// scss, less and the like.
fn has_line_comment(css: &str) -> bool {
    let mut slash_end = None;
    for (start, token) in tokens(css) {
        if token.kind == Kind::Char('/') {
            if slash_end == Some(start) {
                return true;
            }
            slash_end = Some(start + 1);
        } else {
            slash_end = None;
        }
    }
    false
}

/// The closers of what's open at the end of the CSS, innermost (e.g. a string's quote) last.
fn eof_closers(css: &str) -> Vec<char> {
    let mut closers = Vec::new();
    for (_, token) in tokens(css) {
        match token.kind {
            Kind::Char('(') | Kind::Url { closed: false } => closers.push(')'),
            Kind::Char('[') => closers.push(']'),
            Kind::Char('{') => closers.push('}'),
            Kind::Char(ch @ (')' | ']' | '}')) if closers.last() == Some(&ch) => {
                closers.pop();
            }
            Kind::String { closed: false } => closers.extend(token.text.chars().next()),
            _ => {}
        }
    }
    closers
}

/// Split CSS into top-level segments (declarations and blocks), `;` and braces inside parentheses
/// are part of the value, e.g. `url(data:image/png;base64,...)`. A stray `}` ends the declaration in
/// front of it and is dropped, emitted it would close the generated rule.
fn split_top_level_segments(css: &str) -> Vec<TopLevelSegment<'_>> {
    let mut segments = Vec::new();
    let mut segment_start = 0;
    let mut brace_depth = 0usize;
    let mut paren_depth = 0usize;

    for (idx, token) in tokens(css) {
        match token.kind {
            Kind::Char('(') => paren_depth += 1,
            Kind::Char(')') => paren_depth = paren_depth.saturating_sub(1),
            Kind::Char('{') if paren_depth == 0 => brace_depth += 1,
            Kind::Char('}') if brace_depth == 0 && paren_depth == 0 => {
                segments.push(TopLevelSegment::Declaration(&css[segment_start..idx]));
                segment_start = idx + 1;
            }
            Kind::Char('}') if paren_depth == 0 => {
                brace_depth -= 1;
                if brace_depth == 0 {
                    segments.push(TopLevelSegment::Block(&css[segment_start..=idx]));
                    segment_start = idx + 1;
                }
            }
            Kind::Char(';') if brace_depth == 0 && paren_depth == 0 => {
                segments.push(TopLevelSegment::Declaration(&css[segment_start..=idx]));
                segment_start = idx + 1;
            }
            _ => {}
        }
    }

    let rest = &css[segment_start..];
    if brace_depth > 0 {
        segments.push(TopLevelSegment::Block(rest));
    } else {
        segments.push(TopLevelSegment::Declaration(rest));
    }

    // empty declarations, e.g. from `;;` or `};`
    segments.retain(|segment| {
        !matches!(segment, TopLevelSegment::Declaration(text) if declaration_text(text).is_empty())
    });

    segments
}

/// Whether a declaration has no value, e.g. `color: ;` or an interpolation that rendered `''`.
/// It's invalid and ignored by browsers, but would override earlier declarations when atomized.
/// Custom properties may be empty (`--x: ;`).
fn has_empty_value(decl_text: &str) -> bool {
    declaration_text(decl_text)
        .split_once(':')
        .is_some_and(|(property, value)| {
            value.trim_ascii().is_empty() && !property.starts_with("--")
        })
}

/// Check if a declaration is a single valid declaration without `!important`, of a property with
/// an atomic prefix. The `;` is optional, since the last declaration of a template may omit it.
/// Layers reverse the cascade of `!important` declarations, layered (atomic) ones would beat the
/// unlayered ones of nested rules that are meant to override them.
/// Properties without a prefix (custom, vendor-prefixed, ...) can't be de-duped by `mergeStyles`,
/// so atomic ones would be ordered by class name instead of by the order they're applied in.
fn is_atomizable_declaration(decl_text: &str) -> bool {
    let without_semi = declaration_text(decl_text);

    if atomic_prefix(declaration_property(without_semi)).is_none() {
        return false;
    }

    // a nested `;` is invalid (e.g. `calc(1px;)`), but accepted by lightningcss
    if tokens(without_semi).any(|(_, token)| token.kind == Kind::Char(';')) {
        return false;
    }

    // validate what's emitted, an unclosed declaration would swallow the ` }`
    let mut declaration = without_semi.to_string();
    close_at_eof(&mut declaration);
    let wrapped = format!("a {{ {} }}", declaration);

    let stylesheet = match StyleSheet::parse(
        &wrapped,
        ParserOptions {
            filename: "inline.css".to_string(),
            error_recovery: false,
            warnings: None,
            css_modules: None,
            source_index: 0,
            flags: Default::default(),
        },
    ) {
        Ok(sheet) => sheet,
        Err(_) => return false,
    };

    if stylesheet.rules.0.len() != 1 {
        return false;
    }

    match &stylesheet.rules.0[0] {
        CssRule::Style(style_rule) => {
            style_rule.rules.0.is_empty()
                && style_rule.declarations.important_declarations.is_empty()
        }
        _ => false,
    }
}

/// Whether lightningcss knows `value` of `property`, unlike e.g. `color: foo` or values with `var()`.
pub fn is_valid_value(property: &str, value: &str) -> bool {
    let property =
        Property::parse_string(PropertyId::from(property), value, ParserOptions::default());
    !matches!(
        property,
        Err(_) | Ok(Property::Unparsed(_) | Property::Custom(_))
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use indoc::indoc;
    use std::collections::HashSet;

    #[test]
    fn relative_urls_are_replaced() {
        let replace = |css: &str| {
            replace_relative_urls(css, "css", |url| {
                Some(format!("/src/{}", url.trim_start_matches("./")))
            })
        };
        assert_eq!(
            replace("a: url(./b.png), URL( '../c d.png?e#f' ) 1px; g: url( ./h.png );"),
            "a: url(\"/src/b.png\"), URL( \"/src/../c d.png?e#f\" ) 1px; g: url(\"/src/h.png\");"
        );
        for css in [
            "a: url(b.png) url(/c/./d.png) url(data:./e); f: './g' var(./h)",
            "a: url(./#id) url(\"./?x\") url(./)",
            "/* url(./a.png) */ b: \"url(./c.png)\"; d: url(./e\\ f.png)",
        ] {
            assert_eq!(replace(css), css);
        }
        assert_eq!(
            replace_relative_urls("a: url(./b)", "scss", |_| None),
            "a: url(./b)"
        );
    }

    #[test]
    fn top_level_at_rules_are_hoisted() {
        let hoist = |css: &str| hoist_top_level_at_rules(css.to_string(), "css");
        assert_eq!(
            hoist(
                ".a {\n  animation: b 1s;\n  /* c */ @keyframes b { from { d: \"}\" } }\n  @-WebKit-Keyframes b {}\n  color: red;\n}"
            ),
            ".a {\n  animation: b 1s;\n  /* c */ \n  \n  color: red;\n}\n@keyframes b { from { d: \"}\" } }\n@-WebKit-Keyframes b {}"
        );
        for css in [
            ".a { @media (b) { @keyframes c {} } @supports (d: e) { f: g } }",
            ".a { content: \"@keyframes b {}\"; @keyframes-b {} }",
            ".a { // b\n @keyframes c {} }",
        ] {
            assert_eq!(hoist(css), css);
        }
        let css = ".a { @keyframes b {} }";
        assert_eq!(hoist_top_level_at_rules(css.to_string(), "scss"), css);

        // moving these would leave the at-rule open, it would include the rules after it
        for css in [
            ".a {\ncolor: red; } @keyframes b { from { c: d; } }\n}",
            ".a {\ncolor: red; } @keyframes b { from { c: d; }\n}",
            ".a {\n@keyframes b {[\n}\n}",
        ] {
            let css = close_rule(css, false, "css");
            assert_eq!(hoist(&css), css);
        }
    }

    #[test]
    fn preprocessors_and_line_comments_are_left_alone() {
        // valid scss/less, `//` comments the tokenizer doesn't know about
        for css in [
            ".a {\n// todo (later\ncolor: red;\n}",
            ".a {\n// }\ncolor: red;\n}",
            ".a {\n  // don't {\n  color: red;\n}",
            "// body {\nbody { margin: 0;\n",
        ] {
            for global in [false, true] {
                assert_eq!(close_rule(css, global, "css"), css);
            }
        }

        // only plain css is closed, a preprocessor reports what's left open itself
        let unclosed = ".a {\nwidth: calc(1px;\n}";
        assert_eq!(
            close_rule(unclosed, false, "css"),
            ".a {\nwidth: calc(1px;\n)}"
        );
        assert_eq!(
            close_rule(unclosed, false, "CSS"),
            ".a {\nwidth: calc(1px;\n)}"
        );
        assert_eq!(
            close_rule(unclosed, false, "module.css"),
            ".a {\nwidth: calc(1px;\n)}"
        );
        for extension in ["scss", "sass", "less", "styl", "pcss", "postcss", "sss"] {
            assert_eq!(close_rule(unclosed, false, extension), unclosed);
        }

        // balanced CSS is never changed
        for css in [
            "@apply font-bold; color: theme('colors.red');",
            "--x: {a:b}; --y: [ ( { } ) ];",
            "background: url(//cdn.example/a.png), url( //x );",
            "background: url(data:image/svg+xml;utf8,<svg a='{' b=\"(\"/>);",
            "&[title='a{'] { color: red; }",
            "@layer a { &:is(.b, [data-x=\"]\"]) { c: d; } }",
            "/**/ a: b; /***/ c: d; font: 12px/1.5 a; e: calc(1px / 2) / 3;",
            "a: b\\{c; d: \"(\";",
            "",
        ] {
            for extension in ["css", "module.css"] {
                let rule = format!(".a {{\n{css}\n}}");
                assert_eq!(close_rule(&rule, false, extension), rule, "{css}");
                let global = format!("{css}\n");
                assert_eq!(close_rule(&global, true, extension), global, "{css}");
            }
        }

        // not line comments: `//` in urls, strings, comments and escapes
        for css in [
            "background: url(//cdn.example/a.png;",
            "background: url('//cdn.example/a.png';",
            "content: \"//\"; /* // */ a: calc(1px;",
            "a: b\\/\\/c; d: calc(1px;",
        ] {
            assert!(!has_line_comment(css), "{css}");
            let rule = format!(".a {{\n{css}\n}}");
            assert_ne!(close_rule(&rule, false, "css"), rule, "{css}");
        }
        assert!(has_line_comment("a: b; // c"));
        assert!(has_line_comment("a: b;//c"));
        assert!(!has_line_comment("a: calc(1px / 2); b: c /d/ e"));
    }

    #[test]
    fn unclosed_rules_dont_swallow_the_next_one() {
        let close = |css: &str, global: bool| {
            let rule = if global {
                format!("{css}\n")
            } else {
                format!(".a {{\n{css}\n}}")
            };
            let closed = close_rule(&rule, global, "css");
            let sheet = format!("{closed}\n.next {{ color: red }}");
            let options = ParserOptions {
                error_recovery: true,
                ..Default::default()
            };
            let rules = StyleSheet::parse(&sheet, options).unwrap().rules.0;
            assert!(
                matches!(rules.last(), Some(CssRule::Style(rule)) if format!("{:?}", rule.selectors).contains("next")),
                "{sheet}"
            );
            (closed != rule).then_some(closed)
        };
        let local = |css| close(css, false);
        let closed = |css: &str| Some(css.to_string());

        assert_eq!(
            local("width: calc(1px;"),
            closed(".a {\nwidth: calc(1px;\n)}")
        );
        assert_eq!(
            local("&:hover { color: red;"),
            closed(".a {\n&:hover { color: red;\n}}")
        );
        assert_eq!(
            local("&[href { a: url(b"),
            closed(".a {\n&[href { a: url(b\n)}]}")
        );
        // a surplus `}` closes the wrapper, the generated one isn't added on top
        assert_eq!(local("color: red; }"), closed(".a {\ncolor: red; }\n"));
        assert_eq!(local("a: b; /* c"), closed(".a {\na: b; /* c\n*/}"));
        assert_eq!(local("a: b; /*/"), closed(".a {\na: b; /*/\n*/}"));
        assert_eq!(
            close("body { margin: 0;", true),
            closed("body { margin: 0;\n}")
        );

        // strings end at the newline
        for css in ["a: b;", "/* ( */ a: \"{\";", "content: \"a;", "a: \\", ""] {
            assert_eq!(local(css), None);
        }
        assert_eq!(close("body { margin: 0; }", true), None);
    }

    #[test]
    fn test_full() {
        let input = indoc! {"
            color: red;
            invalid-something;
            background: var(--bg) !important;
            --accent: red ! IMPORTANT;
            @media (max-width: 600px) {
                .btn { color: blue; }
            }
            background: something-random-but-valid;
            margin-top: var(--mt);
            padding: var(--var1-abc)px var(--var2-abc, 2px);
            --accent: var(--brand);
            -webkit-line-clamp: 2;
            margin-bottom: calc( 100% - 20px );
        "};
        let expected = Some(indoc! {"
            invalid-something;
            background: var(--bg) !important;
            --accent: red ! IMPORTANT;
            @media (max-width: 600px) {
                .btn { color: blue; }
            }
            --accent: var(--brand);
            -webkit-line-clamp: 2;
        "});
        let expected_atomics = HashSet::from([
            "color: red".to_string(),
            "background: something-random-but-valid".to_string(),
            "margin-top: var(--mt)".to_string(),
            "padding: var(--var1-abc)px var(--var2-abc, 2px)".to_string(),
            "margin-bottom: calc(100% - 20px)".to_string(),
        ]);

        let result = parse_css(input);

        assert_eq!(result.non_atomizable.as_deref(), expected);
        assert_eq!(HashSet::from_iter(result.atomizable), expected_atomics);
    }

    #[test]
    fn media_query() {
        let input = indoc! {"
            @media (max-width: 500px) {
                background: blue;
            }
        "};
        let expected = Some(indoc! {"
            @media (max-width: 500px) {
                background: blue;
            }
        "});
        let expected_atomics: HashSet<String> = HashSet::from([]);

        let result = parse_css(input);

        assert_eq!(result.non_atomizable.as_deref(), expected);
        assert_eq!(HashSet::from_iter(result.atomizable), expected_atomics);
    }

    #[test]
    fn trailing_nested_rule_keeps_closing_brace() {
        // templates are trimmed, so the closing brace is the last character without a newline
        let input = "color: red;\n&:hover {\n  color: blue;\n}";
        let result = parse_css(input);

        assert_eq!(result.atomizable, vec!["color: red".to_string()]);
        assert_eq!(
            result.non_atomizable.as_deref(),
            Some("&:hover {\n  color: blue;\n}")
        );

        let input = "color: red;\n@media (max-width: 500px) {\n  .a {\n    color: blue;\n  }\n}";
        let result = parse_css(input);

        assert_eq!(
            result.non_atomizable.as_deref(),
            Some("@media (max-width: 500px) {\n  .a {\n    color: blue;\n  }\n}")
        );
    }

    #[test]
    fn last_declaration_without_semicolon() {
        let result = parse_css("color: red");
        assert_eq!(result.atomizable, vec!["color: red".to_string()]);
        assert_eq!(result.non_atomizable, None);

        let result = parse_css("&:hover {\n  color: blue;\n}\nmargin-top: 1px /* ; */");
        assert_eq!(result.atomizable, vec!["margin-top: 1px".to_string()]);
        assert_eq!(
            result.non_atomizable.as_deref(),
            Some("&:hover {\n  color: blue;\n}")
        );
    }

    #[test]
    fn empty_declarations_are_dropped() {
        let result = parse_css("color: red;;\n  ;\n&:hover {\n  color: blue;\n};");
        assert_eq!(result.atomizable, vec!["color: red".to_string()]);
        assert_eq!(
            result.non_atomizable.as_deref(),
            Some("&:hover {\n  color: blue;\n}")
        );
    }

    #[test]
    fn declarations_without_value_are_dropped() {
        let result = parse_css("color: red;\ncolor: ;\nmargin: /* none */;\n--x: ;\ncolor:");
        assert_eq!(result.atomizable, vec!["color: red".to_string()]);
        assert_eq!(result.non_atomizable.as_deref(), Some("--x: ;"));
    }

    #[test]
    fn multiline_declarations_next_to_blocks() {
        let input = indoc! {"
            grid-template-columns:
              minmax(0, 1fr)
              auto;
            transition:
              color 0.2s,
              background 0.2s;
            &:hover {
              color: blue;
            }
            margin-top:
              var(--mt);
        "};
        let result = parse_css(input);

        assert_eq!(
            result.atomizable,
            vec![
                "grid-template-columns: minmax(0, 1fr) auto".to_string(),
                "transition: color 0.2s, background 0.2s".to_string(),
                "margin-top: var(--mt)".to_string(),
            ]
        );
        assert_eq!(
            result.non_atomizable.as_deref(),
            Some(indoc! {"
                &:hover {
                  color: blue;
                }
            "})
        );
    }

    #[test]
    fn comments_in_selectors() {
        let result = parse_css(
            ".a/* 1 */.b { x: y }\n&:hover/* 2 */::before, &/* 3 */[a] /* 4 */.c { x: y }\ncolor/* 5 */: red;\nline-height: 1/* 6 */.5;\n.a/* 1 *//* 2 */.b { x: y }\n.a/* 1 */ /* 2 */.b { x: y }\nline-height: 1/* a *//* b */.5",
        );
        assert_eq!(
            result.non_atomizable.unwrap(),
            ".a.b { x: y }\n&:hover::before, &[a]        .c { x: y }\n.a.b { x: y }\n.a               .b { x: y }"
        );
        assert_eq!(result.atomizable, ["color: red", "line-height: 1 .5"]);
    }

    #[test]
    fn comments_are_ignored() {
        let result = parse_css("\n    /* overflow-x: scroll; */\n");
        assert!(result.atomizable.is_empty());
        assert_eq!(result.non_atomizable, None);

        let input = indoc! {"
            color: red; /* a; } { */
            /* multi
               line; */
            &:hover {
                /* color: green; */
                color: blue;
            }
            content: '/* not a comment */';
            background: url(//cdn/a/*.png);
            background-image: url(\"a)/*.svg\");
            cursor: URL( a\\)/*.png ), auto;
        "};
        let result = parse_css(input);

        assert_eq!(
            result.atomizable,
            vec![
                "color: red".to_string(),
                "content: '/* not a comment */'".to_string(),
                "background: url(//cdn/a/*.png)".to_string(),
                "background-image: url(\"a)/*.svg\")".to_string(),
                r"cursor: url( a\)/*.png ), auto".to_string(),
            ]
        );
        let non_atomizable = result.non_atomizable.unwrap();
        assert!(!non_atomizable.contains("/*") && !non_atomizable.contains("*/"));
        assert!(non_atomizable.contains("color: blue;"));
    }

    #[test]
    fn declarations_are_normalized() {
        let input = indoc! {r#"
            COLOR:/* a */ red ;
            Margin :	1px
              2px;
            padding: calc( 1px + ( 2px ) ) var( --a ,1px );
            transition: color 0.2s ,background 0.2s;
            width: var(--w, );
            animation-name: Fade;
            content: "a  b , ( c )" 'c	 d';
            background: url(  a.png  );
            font-family: \31
              a, b\, c , e\ ,f;
            grid-area: var(--g, a\31  );
            font-family: a\ ;
            font-family: \31 ;
            width: CALC(1px*2) Calc( 1px / 2 ) -WEBKIT-x() --Fn(--X) var(--Y) URL(A/B);
            height: c\41 lc(1px) -\2d Fn(1px) a\( B( ) 1PX(1px) "C(";
            grid-template-columns: [ a  b ] 1fr [c ,d];
            grid-area: 1 / 2/ 3 /4;
            font: 12px / 1.5 a\31  / b\/ c;
            aspect-ratio: 1 / * 2 * / 3;
        "#};
        let result = parse_css(input);

        assert_eq!(
            result.atomizable,
            vec![
                "color: red".to_string(),
                "margin: 1px 2px".to_string(),
                "padding: calc(1px + (2px)) var(--a, 1px)".to_string(),
                "transition: color 0.2s, background 0.2s".to_string(),
                "width: var(--w,)".to_string(),
                "animation-name: Fade".to_string(),
                "content: \"a  b , ( c )\" 'c\t d'".to_string(),
                "background: url(  a.png  )".to_string(),
                r"font-family: \31  a, b\, c, e\ , f".to_string(),
                r"grid-area: var(--g, a\31 )".to_string(),
                r"font-family: a\ ".to_string(),
                r"font-family: \31".to_string(),
                "width: calc(1px*2) calc(1px/2) -webkit-x() --Fn(--X) var(--Y) url(A/B)"
                    .to_string(),
                r#"height: c\41 lc(1px) -\2d Fn(1px) a\( b() 1PX(1px) "C(""#.to_string(),
                "grid-template-columns: [a b] 1fr [c, d]".to_string(),
                "grid-area: 1/2/3/4".to_string(),
                r"font: 12px/1.5 a\31 /b\/ c".to_string(),
                "aspect-ratio: 1/ * 2 * /3".to_string(),
            ]
        );
        // at EOF a trailing `\` is U+FFFD (ignored in strings) and strings, urls, functions and
        // blocks are closed, they must not escape or swallow what follows
        for (input, expected) in [
            (r"color: red\", "color: red\u{fffd}"),
            (r"color: red\\", r"color: red\\"),
            (r"content: 'a\", "content: 'a'"),
            (r"background: url(a\", "background: url(a\u{fffd})"),
            (r#"content: "a"#, r#"content: "a""#),
            ("width: calc(1px + (2px", "width: calc(1px + (2px))"),
            ("background: url(a", "background: url(a)"),
            (r"background: url(a\)", r"background: url(a\))"),
            (r#"background: url("a"#, r#"background: url("a")"#),
            ("grid-template-columns: [a", "grid-template-columns: [a]"),
            (
                r#"content: "(" var(--a, ']"#,
                r#"content: "(" var(--a, ']')"#,
            ),
            (r#"content: "a;"#, r#"content: "a;""#),
            ("content: \"a ", "content: \"a \""),
        ] {
            assert_eq!(parse_css(input).atomizable, vec![expected.to_string()]);
        }
        for (input, expected) in [
            ("--x: calc(1px", "--x: calc(1px)"),
            ("&:hover { width: calc(1px", "&:hover { width: calc(1px)}"),
            ("--x: \"a\n--y: (b", "--x: \"a\n--y: (b)"),
            ("--x: a\\", "--x: a\u{fffd}"),
            // a newline ends the string, the comment is stripped
            ("--x: \"a\n/* x", "--x: \"a\n"),
            ("--x: \"a \n/* x", "--x: \"a \n"),
            ("--x: \"a\\\r\n/* x", "--x: \"a\\\r\n/* x\""),
            // a `;` in an unclosed function is part of the (invalid) value
            ("width: calc(1px;", "width: calc(1px;)"),
        ] {
            assert_eq!(parse_css(input).non_atomizable.as_deref(), Some(expected));
        }

        // only ASCII whitespace is CSS whitespace, U+00A0 is a name character
        let result = parse_css("\u{a0}color: red;\nfont-family: a\u{a0}");
        assert_eq!(result.atomizable, vec!["font-family: a\u{a0}".to_string()]);
        assert_eq!(result.non_atomizable.as_deref(), Some("\u{a0}color: red;"));
        // escaped trailing whitespace of the last declaration and non-atomizable CSS is kept
        let result = parse_css("font-family: a\\\t\n");
        assert_eq!(result.atomizable, vec!["font-family: a\\\t".to_string()]);
        let result = parse_css("&:hover {}\n--x: a\\ ");
        assert_eq!(
            result.non_atomizable.as_deref(),
            Some("&:hover {}\n--x: a\\ ")
        );
    }

    #[test]
    fn stray_closing_braces_are_dropped() {
        for (input, atomizable, non_atomizable) in [
            ("color: red; }", &["color: red"][..], None),
            (
                "color: red }\nmargin: 0",
                &["color: red", "margin: 0"],
                None,
            ),
            ("}} color: red;", &["color: red"], None),
            (
                "&:hover { color: blue; } }\ncolor: red;\n--x: 1;\n&:focus { color: green; }",
                &["color: red"],
                Some("&:hover { color: blue; }\n--x: 1;\n&:focus { color: green; }"),
            ),
            // ended with a `;`, the custom property would include the rule after it otherwise
            (
                "--x: 1 }\n&:hover { color: blue; }",
                &[],
                Some("--x: 1;\n&:hover { color: blue; }"),
            ),
            ("--x: a\\; }\n--y: 2 }", &[], Some("--x: a\\;;\n--y: 2")),
            // part of the unclosed function
            (
                "width: calc(1px }; color: red;",
                &[],
                Some("width: calc(1px }; color: red;)"),
            ),
        ] {
            assert_eq!(has_stray_brace(input), !input.contains("calc"), "{input}");
            let rule = format!(".a {{\n{input}\n}}");
            assert_eq!(
                has_stray_brace_in_rule(&rule, false, "css"),
                has_stray_brace(input)
            );
            let result = parse_css(input);
            assert_eq!(result.atomizable, atomizable, "{input}");
            assert_eq!(result.non_atomizable.as_deref(), non_atomizable, "{input}");
        }

        for input in [
            "&:hover { a: b; }",
            "content: \"}\"; /* } */ a: url(});",
            "",
        ] {
            assert!(!has_stray_brace(input), "{input}");
        }
        let commented = ".a {\n// }\ncolor: red;\n}";
        assert!(!has_stray_brace_in_rule(commented, false, "css"));
        assert!(!has_stray_brace_in_rule(".a {\n}\n}", false, "scss"));
        assert!(has_stray_brace_in_rule(".a {\n}\n}", false, "css"));
        assert!(has_stray_brace_in_rule("body { a: b; } }", true, "css"));
        assert!(!has_stray_brace_in_rule("body { a: b; }", true, "css"));
    }

    #[test]
    fn multiline_css_grid() {
        let input = indoc! {"
            display: grid;
            grid-template-columns: repeat(3, 1fr);
            grid-template-areas:
                \"header header header\"
                \"sidebar main main\"
                \"footer footer footer\";
            gap: 16px;
        "};
        let expected_atomics = HashSet::from([
            "display: grid".to_string(),
            "grid-template-columns: repeat(3, 1fr)".to_string(),
            "grid-template-areas: \"header header header\" \"sidebar main main\" \"footer footer footer\""
                .to_string(),
            "gap: 16px".to_string(),
        ]);
        let expected_non_atomizable = None;

        let result = parse_css(input);

        assert_eq!(HashSet::from_iter(result.atomizable), expected_atomics);
        assert_eq!(result.non_atomizable, expected_non_atomizable);
    }

    #[test]
    fn strings_and_escapes() {
        let input = indoc! {r#"
            content: 'something { nice';
            content: "a \" ; }" '\';';
            content: "\\";
            font-family: '\\'; /* ; */
            color: red;
            &:hover {
              color: blue;
            }
        "#};
        let result = parse_css(input);

        assert_eq!(
            result.atomizable,
            vec![
                "content: 'something { nice'".to_string(),
                r#"content: "a \" ; }" '\';'"#.to_string(),
                r#"content: "\\""#.to_string(),
                r"font-family: '\\'".to_string(),
                "color: red".to_string(),
            ]
        );
        assert_eq!(
            result.non_atomizable.as_deref(),
            Some(indoc! {"
                &:hover {
                  color: blue;
                }
            "})
        );
    }

    #[test]
    fn escaped_semicolons_and_braces() {
        let input = indoc! {r"
            font-family: a\;b;
            font-family: a\{b, c\}d;
            &:hover {
              font-family: a\}b;
            }
            font-family: a\\;
            font-family: a\;
        "};
        let result = parse_css(input);

        assert_eq!(
            result.atomizable,
            vec![
                r"font-family: a\;b".to_string(),
                r"font-family: a\{b, c\}d".to_string(),
                r"font-family: a\\".to_string(),
                r"font-family: a\;".to_string(),
            ]
        );
        assert_eq!(
            result.non_atomizable.as_deref(),
            Some(indoc! {r"
                &:hover {
                  font-family: a\}b;
                }
            "})
        );
    }

    #[test]
    fn semicolons_and_braces_in_parentheses() {
        let input = indoc! {r"
            background: url(data:image/png;base64,iVBORw0KGgo=);
            background-image: url(data:image/svg+xml;utf8,<svg><style>a{fill:red}</style></svg>);
            cursor: url(a\)b;c.png), auto;
            &:hover {
              background-image: url(data:image/png;base64,AAAA);
            }
            background: url(a'b);
            color: red;
        "};
        let result = parse_css(input);

        assert_eq!(
            result.atomizable,
            vec![
                "background: url(data:image/png;base64,iVBORw0KGgo=)".to_string(),
                "background-image: url(data:image/svg+xml;utf8,<svg><style>a{fill:red}</style></svg>)"
                    .to_string(),
                r"cursor: url(a\)b;c.png), auto".to_string(),
                "color: red".to_string(),
            ]
        );
        assert_eq!(
            result.non_atomizable.as_deref(),
            Some(indoc! {"
                &:hover {
                  background-image: url(data:image/png;base64,AAAA);
                }
                background: url(a'b);
            "})
        );
    }
}
