use super::atomic::{atomic_prefix, declaration_property};
use lightningcss::rules::CssRule;
use lightningcss::stylesheet::{ParserOptions, StyleSheet};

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
        let mut output = non_atomizable
            .into_iter()
            .map(strip_leading_lines)
            .collect::<Vec<_>>()
            .join("\n");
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

/// Replaces comments with whitespace, so `;` and braces inside them don't split segments.
/// Newlines are kept so line numbers stay the same, unterminated comments run to the end.
fn strip_comments(css: &str) -> String {
    let mut output = String::with_capacity(css.len());
    let mut chars = css.char_indices().peekable();
    let mut string_char: Option<char> = None;
    let mut escaped = false;

    while let Some((idx, ch)) = chars.next() {
        if let Some(quote) = string_char {
            if !escaped && (ch == quote || is_newline(ch)) {
                string_char = None;
            }
            escaped = escapes_next(ch, escaped, chars.peek().map(|(_, ch)| *ch));
            output.push(ch);
            continue;
        }

        match ch {
            '\'' | '"' if !escaped => string_char = Some(ch),
            '/' if !escaped && chars.peek().is_some_and(|(_, ch)| *ch == '*') => {
                chars.next();
                output.push_str("  ");
                let mut prev = ' ';
                for (_, ch) in chars.by_ref() {
                    output.push(if ch == '\n' { '\n' } else { ' ' });
                    if prev == '*' && ch == '/' {
                        break;
                    }
                    prev = ch;
                }
                escaped = false;
                continue;
            }
            // `/*` in an unquoted url is part of the url, e.g. `url(//a/*.png)`
            '(' if !escaped => {
                if let Some(url_end) = unquoted_url_end(css, idx) {
                    output.push_str(&css[idx..url_end]);
                    while chars.next_if(|(idx, _)| *idx < url_end).is_some() {}
                    continue;
                }
            }
            _ => {}
        }

        escaped = escapes_next(ch, escaped, chars.peek().map(|(_, ch)| *ch));
        output.push(ch);
    }

    output
}

/// An unescaped newline ends a (bad) string.
fn is_newline(ch: char) -> bool {
    matches!(ch, '\n' | '\r' | '\x0c')
}

/// Whether `ch` escapes the next character, an escaped `\r\n` is a single newline.
fn escapes_next(ch: char, escaped: bool, next: Option<char>) -> bool {
    if escaped {
        ch == '\r' && next == Some('\n')
    } else {
        ch == '\\'
    }
}

/// If the `(` at `paren_idx` starts an unquoted url, e.g. `url(a/*.png)`, the end of the url (after
/// its `)`). An unquoted url is a single token, quotes and `/*` in it don't start strings/comments.
fn unquoted_url_end(css: &str, paren_idx: usize) -> Option<usize> {
    let args = &css[paren_idx + 1..];
    if !ends_with_url_function_name(&css[..paren_idx])
        || args.trim_ascii_start().starts_with(['\'', '"'])
    {
        return None;
    }
    let mut escaped = false;
    for (idx, ch) in args.char_indices() {
        if ch == ')' && !escaped {
            return Some(paren_idx + 1 + idx + 1);
        }
        escaped = ch == '\\' && !escaped;
    }
    Some(css.len())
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
    let mut chars = css.char_indices().peekable();
    let mut string_char: Option<char> = None;

    // output index where the current identifier starts and whether it contains escapes
    let mut name: Option<(usize, bool)> = None;

    while let Some((idx, ch)) = chars.next() {
        let function_name = match string_char {
            Some(_) => None,
            None if ch == '\\' => {
                name.get_or_insert((output.len(), false)).1 = true;
                None
            }
            None if is_name_char(ch) => {
                if name.is_none()
                    && output
                        .chars()
                        .last()
                        .is_none_or(|prev| prev.is_ascii_whitespace() || "(,/[".contains(prev))
                {
                    name = Some((output.len(), false));
                }
                None
            }
            None => name.take().filter(|_| ch == '('),
        };
        output.push(ch);
        match ch {
            '\\' => match chars.next() {
                Some((_, digit)) if digit.is_ascii_hexdigit() => {
                    output.push(digit);
                    for _ in 1..6 {
                        match chars.next_if(|(_, ch)| ch.is_ascii_hexdigit()) {
                            Some((_, digit)) => output.push(digit),
                            None => break,
                        }
                    }
                    output.extend(
                        chars
                            .next_if(|(_, ch)| ch.is_ascii_whitespace())
                            .map(|_| ' '),
                    );
                }
                Some((_, escaped)) => output.push(escaped),
                None => {}
            },
            _ if string_char.is_some() => {
                if string_char == Some(ch) {
                    string_char = None;
                }
            }
            '\'' | '"' => string_char = Some(ch),
            '(' => {
                if let Some((start, false)) = function_name
                    && is_case_insensitive_function_name(&output[start..output.len() - 1])
                {
                    output[start..].make_ascii_lowercase();
                }
                if let Some(url_end) = unquoted_url_end(css, idx) {
                    output.push_str(&css[idx + 1..url_end]);
                    while chars.next_if(|(idx, _)| *idx < url_end).is_some() {}
                } else {
                    while chars.next_if(|(_, ch)| ch.is_ascii_whitespace()).is_some() {}
                }
            }
            '[' => while chars.next_if(|(_, ch)| ch.is_ascii_whitespace()).is_some() {},
            ',' => {
                while chars.next_if(|(_, ch)| ch.is_ascii_whitespace()).is_some() {}
                if chars.peek().is_some_and(|(_, ch)| !matches!(ch, ')' | ']')) {
                    output.push(' ');
                }
            }
            '/' => {
                while chars.next_if(|(_, ch)| ch.is_ascii_whitespace()).is_some() {}
                // `/ *` must not become a comment
                if chars.peek().is_some_and(|(_, ch)| *ch == '*') {
                    output.push(' ');
                }
            }
            _ if ch.is_ascii_whitespace() => {
                output.pop();
                while chars.next_if(|(_, ch)| ch.is_ascii_whitespace()).is_some() {}
                if chars.peek().is_some_and(|(_, ch)| !matches!(ch, ')' | ']' | ',' | '/'))
                    || chars.peek().is_some_and(|(_, ch)| *ch == '/') && output.ends_with('*')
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

fn is_name_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_') || !ch.is_ascii()
}

/// Function names are case-insensitive, except dashed (custom) ones, e.g. `--Fn()`.
fn is_case_insensitive_function_name(name: &str) -> bool {
    let name = name.strip_prefix('-').unwrap_or(name);
    name.starts_with(|ch: char| is_name_char(ch) && ch != '-' && !ch.is_ascii_digit())
}

/// Strings, urls, functions and blocks left open at the end of the CSS, and a trailing `\`, would
/// swallow what follows once the CSS is emitted or joined (e.g. `content: "a }` or `a\; b`). Per
/// css-syntax they're closed at EOF and the `\` is U+FFFD (ignored in strings), so do the same.
/// Comments must already be stripped.
fn close_at_eof(css: &mut String) {
    let closers = eof_closers(css);
    if ends_with_escape(css) {
        css.pop();
        if !matches!(closers.last(), Some('\'' | '"')) {
            css.push('\u{fffd}');
        }
    }
    css.extend(closers.into_iter().rev());
}

/// The closers of what's open at the end of the CSS, innermost (e.g. a string's quote) last.
fn eof_closers(css: &str) -> Vec<char> {
    scan_blocks(css, |_| {})
}

/// Scans strings, escapes, unquoted urls and blocks, calling `on_other` with the other characters
/// outside strings and urls (e.g. delimiters), returns the closers like `eof_closers`.
fn scan_blocks(css: &str, mut on_other: impl FnMut(char)) -> Vec<char> {
    let mut closers = Vec::new();
    let mut string_char: Option<char> = None;
    let mut chars = css.char_indices().peekable();

    while let Some((idx, ch)) = chars.next() {
        match ch {
            '\\' => {
                if chars.next().is_some_and(|(_, ch)| ch == '\r') {
                    chars.next_if(|(_, ch)| *ch == '\n');
                }
            }
            _ if string_char.is_some() => {
                if string_char == Some(ch) || is_newline(ch) {
                    string_char = None;
                }
            }
            '\'' | '"' => string_char = Some(ch),
            '(' => match unquoted_url_end(css, idx) {
                Some(url_end) => {
                    let url = &css[idx + 1..url_end];
                    let closed = url
                        .strip_suffix(')')
                        .is_some_and(|url| !ends_with_escape(url));
                    if !closed {
                        closers.push(')');
                    }
                    while chars.next_if(|(idx, _)| *idx < url_end).is_some() {}
                }
                None => closers.push(')'),
            },
            '[' => closers.push(']'),
            '{' => closers.push('}'),
            ')' | ']' | '}' if closers.last() == Some(&ch) => {
                closers.pop();
            }
            _ => on_other(ch),
        }
    }

    closers.extend(string_char);
    closers
}

/// Split CSS into top-level segments (declarations and blocks), `;` and braces inside parentheses
/// are part of the value, e.g. `url(data:image/png;base64,...)`.
fn split_top_level_segments(css: &str) -> Vec<TopLevelSegment<'_>> {
    let mut segments = Vec::new();
    let mut segment_start = 0;
    let mut brace_depth = 0;
    let mut paren_depth = 0usize;
    let mut string_char: Option<char> = None;
    let mut escaped = false;
    let mut chars = css.char_indices().peekable();

    while let Some((idx, ch)) = chars.next() {
        let was_escaped = escaped;
        escaped = escapes_next(ch, escaped, chars.peek().map(|(_, ch)| *ch));

        if let Some(quote) = string_char {
            if !was_escaped && (ch == quote || is_newline(ch)) {
                string_char = None;
            }
            continue;
        }
        // escaped characters aren't delimiters, e.g. `a\;b` or `a\{b`
        if was_escaped {
            continue;
        }

        match ch {
            '\'' | '"' => string_char = Some(ch),
            // quotes in an unquoted url don't start strings, e.g. `url(a'b)`
            '(' => match unquoted_url_end(css, idx) {
                Some(url_end) => while chars.next_if(|(idx, _)| *idx < url_end).is_some() {},
                None => paren_depth += 1,
            },
            ')' => paren_depth = paren_depth.saturating_sub(1),
            '{' if paren_depth == 0 => brace_depth += 1,
            '}' if paren_depth == 0 => {
                brace_depth -= 1;
                if brace_depth == 0 {
                    segments.push(TopLevelSegment::Block(&css[segment_start..=idx]));
                    segment_start = idx + 1;
                }
            }
            ';' if brace_depth == 0 && paren_depth == 0 => {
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
    let mut has_semicolon = false;
    scan_blocks(without_semi, |ch| has_semicolon |= ch == ';');
    if has_semicolon {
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

#[cfg(test)]
mod tests {
    use super::*;
    use indoc::indoc;
    use std::collections::HashSet;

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
                "width: calc(1px*2) calc(1px/2) -webkit-x() --Fn(--X) var(--Y) url(A/B)".to_string(),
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
            (r#"content: "(" var(--a, ']"#, r#"content: "(" var(--a, ']')"#),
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
