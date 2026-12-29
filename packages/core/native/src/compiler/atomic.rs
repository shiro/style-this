use super::cache_registry::CacheRegistry;
use super::css_parser::trim_css;
use super::error::TransformError;
use super::transformer::{Transformer, VirtualImport};
use crate::LIBRARY_CORE_IMPORT_NAME;
use crate::library_references::LibraryReferences;
use crate::utils::insert_after_imports;
use oxc_allocator::ArenaVec;
use oxc_ast::ast::{
    BindingIdentifier, ImportDeclaration, ImportDeclarationSpecifier, ImportOrExportKind, Program,
    Statement, StaticMemberExpression, Str, StringLiteral,
};
use oxc_ast::builder::AstBuilder;
use oxc_ast_visit::{VisitMut, walk_mut};
use oxc_span::Span;
use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::LazyLock;

/// Entries of a JSON table shared with the TS runtime (`mergeStyles`). The JSON is a flat object
/// of strings without escapes, so every quoted string is either a key or a value.
fn flat_json_entries(json: &'static str) -> Vec<(&'static str, &'static str)> {
    let strings: Vec<&'static str> = json.split('"').skip(1).step_by(2).collect();
    let (pairs, _) = strings.as_chunks::<2>();
    pairs.iter().map(|&[key, value]| (key, value)).collect()
}

/// Property -> class prefix
static ATOMIC_PREFIXES: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
    flat_json_entries(include_str!("../../../src/atomicPrefixes.json"))
        .into_iter()
        .collect()
});

/// Shorthand -> the longhands it fully overrides, transitively (`margin` includes `margin-inline-start`)
static ATOMIC_SHORTHANDS: LazyLock<HashMap<&'static str, Vec<&'static str>>> =
    LazyLock::new(|| {
        flat_json_entries(include_str!("../../../src/atomicShorthands.json"))
            .into_iter()
            .map(|(shorthand, longhands)| (shorthand, longhands.split(' ').collect()))
            .collect()
    });

pub fn atomic_prefix(property: &str) -> Option<&'static str> {
    ATOMIC_PREFIXES
        .get(property.trim_ascii().to_ascii_lowercase().as_str())
        .copied()
}

pub fn declaration_property(declaration: &str) -> &str {
    declaration
        .split_once(':')
        .map(|(property, _)| property.trim_ascii())
        .unwrap_or("")
}

/// Longhands sharing their value with physical ones depending on the writing mode. Others can be named
/// alike, e.g. `grid-row-start` or `animation-range-end`.
fn is_logical_longhand(longhand: &str) -> bool {
    matches!(
        longhand,
        "margin-inline-start"
            | "margin-inline-end"
            | "margin-block-start"
            | "margin-block-end"
            | "padding-inline-start"
            | "padding-inline-end"
            | "padding-block-start"
            | "padding-block-end"
            | "inset-inline-start"
            | "inset-inline-end"
            | "inset-block-start"
            | "inset-block-end"
            | "border-inline-start-width"
            | "border-inline-end-width"
            | "border-block-start-width"
            | "border-block-end-width"
            | "border-inline-start-style"
            | "border-inline-end-style"
            | "border-block-start-style"
            | "border-block-end-style"
            | "border-inline-start-color"
            | "border-inline-end-color"
            | "border-block-start-color"
            | "border-block-end-color"
            | "border-start-start-radius"
            | "border-start-end-radius"
            | "border-end-start-radius"
            | "border-end-end-radius"
            | "overflow-inline"
            | "overflow-block"
            | "inline-size"
            | "block-size"
            | "min-inline-size"
            | "min-block-size"
            | "max-inline-size"
            | "max-block-size"
    )
}

/// Group of physical and logical longhands sharing a value depending on the writing mode, e.g.
/// `margin-*` for `margin-top` and `margin-inline-start`, `*-size` for `width` and `inline-size`,
/// and whether the longhand is logical.
fn writing_mode_group(longhand: &str) -> (String, bool) {
    let logical = is_logical_longhand(longhand);
    let mut group = Vec::new();
    // `top` is the physical `inset-block-start`
    for segment in longhand.trim_start_matches("inset-").split('-') {
        let (segment, suffix) = match segment {
            "inline" | "block" | "start" | "end" if logical => ("*", None),
            "top" | "right" | "bottom" | "left" | "x" | "y" => ("*", None),
            "width" | "height" => ("*", Some("size")),
            segment => (segment, None),
        };
        if segment != "*" || group.last() != Some(&"*") {
            group.push(segment);
        }
        group.extend(suffix);
    }
    (group.join("-"), logical)
}

/// Precedence of atomized properties setting the same longhand, either directly or depending on the
/// writing mode: the one setting fewer longhands wins, so longhands win against their shorthands
/// (`margin-top` > `margin-inline` > `margin`), on a tie a physical property wins against a logical
/// one (`margin-top` > `margin-inline-start`). Every property gets the lowest rank above the ones it
/// wins against, so overlapping properties never share a rank and class names never decide.
static PROPERTY_RANKS: LazyLock<HashMap<&'static str, usize>> = LazyLock::new(|| {
    let longhands = |property: &'static str| match ATOMIC_SHORTHANDS.get(property) {
        Some(longhands) => longhands
            .iter()
            .copied()
            .filter(|longhand| !ATOMIC_SHORTHANDS.contains_key(longhand))
            .collect(),
        None => vec![property],
    };
    let mut properties: Vec<(&str, Vec<_>)> = ATOMIC_PREFIXES
        .keys()
        .map(|&property| {
            let longhands = longhands(property)
                .into_iter()
                .map(|longhand| (atomic_prefix(longhand), writing_mode_group(longhand)))
                .collect();
            (property, longhands)
        })
        .collect();
    // lowest precedence first
    properties.sort_by_key(|(property, longhands)| {
        let physical = longhands.iter().all(|(_, (_, logical))| !logical);
        (Reverse(longhands.len()), physical, *property)
    });

    let mut ranks = HashMap::new();
    for (i, (property, longhands)) in properties.iter().enumerate() {
        let overlaps = |other_longhands: &Vec<_>| {
            longhands.iter().any(|(prefix, (group, logical))| {
                other_longhands
                    .iter()
                    .any(|(other_prefix, (other_group, other_logical))| {
                        prefix == other_prefix || (group == other_group && logical != other_logical)
                    })
            })
        };
        let rank = properties[..i]
            .iter()
            // aliases (`font-stretch`, `font-width`) share a prefix and rank
            .filter(|(other, other_longhands)| {
                atomic_prefix(other) != atomic_prefix(property) && overlaps(other_longhands)
            })
            .map(|(other, _)| ranks[other] + 1)
            .max()
            .unwrap_or(0);
        ranks.insert(*property, rank);
    }
    ranks
});

fn property_rank(property: &str) -> usize {
    PROPERTY_RANKS
        .get(property.trim_ascii().to_ascii_lowercase().as_str())
        .copied()
        .unwrap_or(0)
}

/// Sort atomic rules (declaration, class name) deterministically, lowest rank (see
/// `PROPERTY_RANKS`) first.
pub fn sort_atomic_rules(rules: &mut [(&String, &String)]) {
    rules.sort_by(|(decl_a, class_a), (decl_b, class_b)| {
        property_rank(declaration_property(decl_a))
            .cmp(&property_rank(declaration_property(decl_b)))
            .then_with(|| class_a.cmp(class_b))
            .then_with(|| decl_a.cmp(decl_b))
    });
}

/// Atomic rules of `declarations`, with every rank (see `PROPERTY_RANKS`) in its own cascade layer
/// (`r0`, `r1`, ...). The order of rules then doesn't matter, so stylesheets sharing declarations
/// can be loaded in any order and overlapping properties keep their precedence. All rank layers
/// up to the highest one are declared first, which keeps them ordered across stylesheets.
pub fn rank_layered_atomic_css<'a>(declarations: impl IntoIterator<Item = &'a String>) -> String {
    let mut ranks: BTreeMap<usize, Vec<(&String, String)>> = BTreeMap::new();
    for declaration in declarations {
        let Some(class) = generate_atomic_class_name(declaration) else {
            continue;
        };
        ranks
            .entry(property_rank(declaration_property(declaration)))
            .or_default()
            .push((declaration, class));
    }
    let Some(&max_rank) = ranks.keys().next_back() else {
        return String::new();
    };

    let layers = (0..=max_rank)
        .map(|rank| format!("r{rank}"))
        .collect::<Vec<_>>();
    let mut css = format!("@layer {};", layers.join(", "));
    for (rank, rules) in ranks {
        let mut rules: Vec<(&String, &String)> = rules
            .iter()
            .map(|(declaration, class)| (*declaration, class))
            .collect();
        sort_atomic_rules(&mut rules);
        css.push_str(&format!("\n@layer r{rank} {{"));
        for (declaration, class) in rules {
            css.push_str(&format!("\n.{class} {{ {declaration} }}"));
        }
        css.push_str("\n}");
    }
    css
}

/// Generate the atomic class name `<prefix>-<hash>` for a declaration, `None` if its property has
/// no prefix. The hash only depends on the declaration, so it's stable across builds.
pub fn generate_atomic_class_name(statement: &str) -> Option<String> {
    atomic_prefix(declaration_property(statement))
        .map(|prefix| format!("{prefix}-{}", generate_atomic_hash(statement)))
}

/// Join the declarations of each property into a single declaration (and class), so fallbacks
/// (`display: -webkit-box; ...; display: flex`) keep their order, and drop longhands followed by
/// their shorthand (`margin-top` before `margin`), mirroring `mergeStyles` semantics. Longhands
/// always win against shorthands in the atomic CSS (see `PROPERTY_RANKS`), so they can't be kept.
/// Partly overlapping properties (`padding-left`, `padding-inline`) are kept, their precedence
/// decides regardless of order: each sets values the other doesn't, and logical properties only
/// overlap physical ones depending on the writing mode.
/// Properties are matched by prefix, which aliases (`font-stretch`, `font-width`) share.
pub fn dedupe_atomic_declarations(declarations: Vec<String>) -> Vec<String> {
    // prefixes set by a later declaration
    let mut overridden = HashSet::new();
    // prefix -> index in `result` of the declarations earlier ones are joined with
    let mut joinable = HashMap::new();
    let mut result: Vec<String> = Vec::new();
    for declaration in declarations.into_iter().rev() {
        let property = declaration_property(&declaration).to_ascii_lowercase();
        let prefix = atomic_prefix(&property).unwrap_or(&property).to_string();
        if let Some(&index) = joinable.get(&prefix) {
            result[index] = format!("{declaration}; {}", result[index]);
        } else if overridden.insert(prefix.clone()) {
            joinable.insert(prefix, result.len());
            result.push(declaration);
        }
        // a shorthand resets its longhands, earlier ones can't be fallbacks of later ones
        for longhand in ATOMIC_SHORTHANDS
            .get(property.as_str())
            .into_iter()
            .flatten()
        {
            let longhand = atomic_prefix(longhand).unwrap_or(longhand);
            joinable.remove(longhand);
            overridden.insert(longhand.to_string());
        }
    }
    result.reverse();
    result
}

/// Generate a deterministic 5-character hash from a full CSS declaration statement (e.g., "color: red").
/// It starts with an uppercase letter, so `mergeStyles` can tell atomic classes apart from
/// hand-written ones like `bg-light`. Keep in sync with `ATOMIC_CLASS` in `src/index.ts`.
pub fn generate_atomic_hash(statement: &str) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    let input = trim_css(statement);
    let mut hasher = DefaultHasher::new();
    input.hash(&mut hasher);
    let hash = hasher.finish();

    let first_chars = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let chars = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ-_";
    let mut result = String::new();
    let mut n = hash;

    result.push(first_chars.chars().nth((n % 26) as usize).unwrap());
    n /= 26;

    for _ in 0..4 {
        result.push(chars.chars().nth((n % 64) as usize).unwrap());
        n /= 64;
    }

    result
}

/// Create atomic class for a CSS declaration
pub fn add_atomic(declaration: &str, cache_registry: &CacheRegistry) -> Option<String> {
    let key = trim_css(declaration).to_string();
    let class_name = generate_atomic_class_name(&key)?;
    cache_registry.insert_atomic_class(key, class_name.clone());
    Some(class_name)
}

/// In non-atomic mode there are no atomic classes to de-dupe, so `mergeStyles` imports from
/// `@style-this/core` (and `ns.mergeStyles` of namespace imports) are swapped for the plain
/// `joinStyles`.
pub fn rewrite_merge_styles_imports<'alloc>(
    program: &mut Program<'alloc>,
    ast_builder: &AstBuilder<'alloc>,
    library_references: &LibraryReferences,
) -> bool {
    use oxc_ast::ast::ModuleExportName;

    struct NamespaceMembers<'a>(&'a HashSet<Span>);
    impl<'alloc> VisitMut<'alloc> for NamespaceMembers<'_> {
        fn visit_static_member_expression(&mut self, member: &mut StaticMemberExpression<'alloc>) {
            if self.0.contains(&member.span) {
                member.property.name = "joinStyles".into();
            }
            walk_mut::walk_static_member_expression(self, member);
        }
    }

    let mut rewrote = !library_references.namespace_merge_styles.is_empty();
    if rewrote {
        NamespaceMembers(&library_references.namespace_merge_styles).visit_program(program);
    }
    for stmt in program.body.iter_mut() {
        let Statement::ImportDeclaration(import_decl) = stmt else {
            continue;
        };
        if import_decl.source.value.as_str() != Some(LIBRARY_CORE_IMPORT_NAME) {
            continue;
        }
        let Some(specifiers) = import_decl.specifiers.as_mut() else {
            continue;
        };
        for specifier in specifiers.iter_mut() {
            if let ImportDeclarationSpecifier::ImportSpecifier(spec) = specifier
                && spec.imported.name() == "mergeStyles"
            {
                spec.imported =
                    ModuleExportName::new_identifier_name(spec.span, "joinStyles", ast_builder);
                rewrote = true;
            }
        }
    }
    rewrote
}

/// Local name of the atomic `.style-this.js` module's namespace import.
pub const ATOMIC_CLASSES_IDENT: &str = "_styleThisClasses";

/// Whether `import_decl` is the import inserted by `insert_virtual_atomic_program_import`.
pub fn is_atomic_program_import(import_decl: &ImportDeclaration) -> bool {
    import_decl.specifiers.as_ref().is_some_and(|specifiers| {
        specifiers.iter().any(|specifier| {
            matches!(
                specifier,
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(namespace)
                    if namespace.local.name == ATOMIC_CLASSES_IDENT
            )
        })
    })
}

/// Insert a namespace import for the atomic .style-this.js module in atomic mode
/// Creates: import * as _styleThisClasses from "virtual:style-this:filename.style-this.js"
pub fn insert_virtual_atomic_program_import<'alloc>(
    program: &mut Program<'alloc>,
    ast_builder: &'alloc AstBuilder<'alloc>,
    transformer: &Transformer,
    program_filepath: &str,
) -> Result<(), TransformError> {
    let specifiers = [ImportDeclarationSpecifier::new_import_namespace_specifier(
        program.span,
        BindingIdentifier::new(program.span, ATOMIC_CLASSES_IDENT, ast_builder),
        ast_builder,
    )];

    let style_this_import_source =
        transformer.virtual_import(VirtualImport::AtomicProgram, program_filepath)?;

    let style_this_import = Statement::new_import_declaration(
        program.span,
        Some(ArenaVec::from_iter_in(specifiers, ast_builder)),
        StringLiteral::new(
            program.span,
            Str::from_str_in(&style_this_import_source, ast_builder),
            None,
            ast_builder,
        ),
        None,
        None,
        ImportOrExportKind::Value,
        ast_builder,
    );

    insert_after_imports(program, style_this_import);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn prefixes_are_unique() {
        // aliases of the same property share a prefix
        const ALIASES: &[&str] = &["font-width"];
        let mut seen = HashSet::new();
        for (_, prefix) in ATOMIC_PREFIXES
            .iter()
            .filter(|(property, _)| !ALIASES.contains(property))
        {
            assert!(seen.insert(*prefix), "duplicate atomic prefix '{prefix}'");
        }
        assert_eq!(atomic_prefix("font-width"), atomic_prefix("font-stretch"));
        assert!(ATOMIC_PREFIXES.len() > 100);
    }

    #[test]
    fn class_name_is_prefixed_hash() {
        assert_eq!(atomic_prefix("margin"), Some("m"));
        assert_eq!(atomic_prefix(" Padding-Top "), Some("pt"));
        assert_eq!(
            generate_atomic_class_name("margin: 8px"),
            Some(format!("m-{}", generate_atomic_hash("margin: 8px")))
        );
        assert_eq!(
            generate_atomic_class_name("margin: 8px").unwrap(),
            "m-EY4CD"
        );
        assert_eq!(generate_atomic_class_name("color: red").unwrap(), "c-TwPQN");
        assert_eq!(generate_atomic_class_name("--custom: 1"), None);
    }

    #[test]
    fn class_name_edge_cases() {
        let generate_atomic_class_name = |decl| generate_atomic_class_name(decl).unwrap();
        // property is matched case-insensitively, but the hash covers the exact declaration
        assert!(generate_atomic_class_name("MARGIN: 8px").starts_with("m-"));
        assert!(generate_atomic_class_name("margin: 8px !important").starts_with("m-"));
        assert!(generate_atomic_class_name("min-width: 0").starts_with("min-w-"));
        assert!(
            generate_atomic_class_name("grid-template-areas:\n  \"a b\"\n  \"c d\"")
                .starts_with("grid-areas-")
        );
        // surrounding whitespace doesn't affect the class
        assert_eq!(
            generate_atomic_class_name("  margin: 8px  "),
            generate_atomic_class_name("margin: 8px")
        );
        assert_ne!(
            generate_atomic_class_name("margin: 8px"),
            generate_atomic_class_name("margin: 9px")
        );
        for decl in ["margin: 8px", "background: url(a:b)", "content: ':'"] {
            let class = generate_atomic_class_name(decl);
            let hash = &class[class.len() - 5..];
            assert_eq!(&class[class.len() - 6..class.len() - 5], "-");
            assert!(hash.chars().next().unwrap().is_ascii_uppercase());
        }
        assert!(generate_atomic_class_name("background: url(a:b)").starts_with("bg-"));
    }

    #[test]
    fn dedupe_joins_fallbacks() {
        let result = dedupe_atomic_declarations(
            [
                "display: -webkit-box",
                "Width: 100%",
                "width: -webkit-fill-available",
                "color: red",
                "display: flex",
                "margin-top: 1px",
                "margin-top: 2px",
                "margin: 0",
                "margin-left: 1px",
                "margin: 2px",
                "font-stretch: 50%",
                "font-width: 50%",
                "color: blue",
            ]
            .map(String::from)
            .to_vec(),
        );
        assert_eq!(
            result,
            vec![
                "Width: 100%; width: -webkit-fill-available",
                "display: -webkit-box; display: flex",
                "margin: 0; margin: 2px",
                "font-stretch: 50%; font-width: 50%",
                "color: red; color: blue",
            ]
        );
    }

    #[test]
    fn dedupe_doesnt_join_fallbacks_reset_by_a_shorthand() {
        // `margin` resets `margin-left: 1px`, so it's no fallback of `margin-left: 2px`
        let result = dedupe_atomic_declarations(
            ["margin-left: 1px", "margin: 0", "margin-left: 2px"]
                .map(String::from)
                .to_vec(),
        );
        assert_eq!(result, vec!["margin: 0", "margin-left: 2px"]);
    }

    #[test]
    fn dedupe_drops_longhands_followed_by_their_shorthand() {
        let result = dedupe_atomic_declarations(
            [
                "margin-inline-start: 1px",
                "border-top-color: red",
                "margin-top: 2px",
                "border-radius: 4px",
                "margin: 0",
                "margin-bottom: 8px",
                "border: 0",
            ]
            .map(String::from)
            .to_vec(),
        );
        assert_eq!(
            result,
            vec![
                "border-radius: 4px",
                "margin: 0",
                "margin-bottom: 8px",
                "border: 0"
            ]
        );
    }

    #[test]
    fn shorthand_table_is_consistent() {
        for (shorthand, longhands) in ATOMIC_SHORTHANDS.iter() {
            assert!(
                atomic_prefix(shorthand).is_some(),
                "'{shorthand}' has no prefix"
            );
            for longhand in longhands {
                assert!(
                    atomic_prefix(longhand).is_some(),
                    "'{longhand}' has no prefix"
                );
                // transitive, so de-duping only has to look up the shorthand
                for nested in ATOMIC_SHORTHANDS.get(longhand).into_iter().flatten() {
                    assert!(
                        longhands.contains(nested),
                        "'{shorthand}' is missing '{nested}' of '{longhand}'"
                    );
                }
            }
            // shorthands it fully overrides (`border-image` of `border`) are dropped too
            for (nested, nested_longhands) in ATOMIC_SHORTHANDS.iter() {
                if nested != shorthand
                    && nested_longhands
                        .iter()
                        .all(|longhand| longhands.contains(longhand))
                {
                    assert!(
                        longhands.contains(nested),
                        "'{shorthand}' is missing '{nested}'"
                    );
                }
            }
        }
    }

    /// Longhands reset by shorthands that lightningcss doesn't know about, per the specs (if a
    /// browser implements them), and logical longhands sharing their value with reset physical ones.
    const SPEC_LONGHANDS: &[(&str, &str)] = &[
        (
            "border-radius",
            "border-start-start-radius border-start-end-radius border-end-start-radius border-end-end-radius",
        ),
        (
            "border-width",
            "border-inline-start-width border-inline-end-width border-block-start-width border-block-end-width",
        ),
        (
            "border-style",
            "border-inline-start-style border-inline-end-style border-block-start-style border-block-end-style",
        ),
        (
            "border-color",
            "border-inline-start-color border-inline-end-color border-block-start-color border-block-end-color",
        ),
        ("overflow", "overflow-inline overflow-block"),
        (
            "font",
            "font-width font-variant-ligatures font-variant-alternates font-variant-numeric \
             font-variant-east-asian font-variant-position font-variant-emoji font-kerning \
             font-size-adjust font-feature-settings font-variation-settings font-optical-sizing \
             font-language-override",
        ),
        (
            "font-variant",
            "font-variant-ligatures font-variant-caps font-variant-alternates font-variant-numeric \
             font-variant-east-asian font-variant-position font-variant-emoji",
        ),
        (
            "border",
            "border-width border-style border-color \
             border-image-source border-image-slice border-image-width border-image-outset border-image-repeat",
        ),
        (
            "columns",
            "column-width column-count column-height column-wrap",
        ),
        (
            "white-space",
            "white-space-collapse text-wrap-mode white-space-trim",
        ),
        ("text-wrap", "text-wrap-mode text-wrap-style"),
        (
            "vertical-align",
            "alignment-baseline baseline-shift baseline-source",
        ),
        ("transition", "transition-behavior"),
        ("animation", "animation-range-start animation-range-end"),
        (
            "animation-range",
            "animation-range-start animation-range-end",
        ),
    ];

    fn reset_longhands(shorthand: &str) -> Vec<String> {
        use lightningcss::properties::PropertyId;

        let known = PropertyId::from(shorthand)
            .longhands()
            .into_iter()
            .flatten();
        let spec = SPEC_LONGHANDS.iter().filter(|(name, _)| *name == shorthand);
        known
            .map(|longhand| longhand.name().to_string())
            .chain(spec.flat_map(|(_, longhands)| longhands.split_whitespace().map(String::from)))
            .collect()
    }

    /// Longhands of atomized shorthands must be atomized too. Unlayered (per-file) ones would win
    /// against later shorthands, and `mergeStyles` couldn't drop them.
    #[test]
    fn shorthand_table_covers_longhands() {
        for property in ATOMIC_PREFIXES.keys() {
            let listed = ATOMIC_SHORTHANDS.get(property).cloned().unwrap_or_default();
            for longhand in reset_longhands(property) {
                assert!(
                    listed.contains(&longhand.as_str()),
                    "'{property}' is missing '{longhand}'"
                );
            }
        }
    }

    /// Shorthands of atomized longhands must be atomized too, unlayered ones would win against
    /// later longhands.
    #[test]
    fn shorthands_of_atomized_longhands_are_atomized() {
        for longhand in ATOMIC_PREFIXES.keys() {
            // shorthands are named by a subset of their longhands' segments
            // (`border-inline-width` of `border-inline-start-width`)
            let segments: Vec<&str> = longhand.split('-').collect();
            let named = (0..1 << (segments.len() - 1)).map(|mask: u32| {
                let mut name = segments[0].to_string();
                for (i, segment) in segments[1..].iter().enumerate() {
                    if mask >> i & 1 == 1 {
                        name = format!("{name}-{segment}");
                    }
                }
                name
            });
            let spec = SPEC_LONGHANDS
                .iter()
                .map(|(shorthand, _)| shorthand.to_string());
            for shorthand in named.chain(spec) {
                // no browser supports `caret`
                if shorthand == "caret"
                    || !reset_longhands(&shorthand).contains(&longhand.to_string())
                {
                    continue;
                }
                assert!(
                    atomic_prefix(&shorthand).is_some(),
                    "'{shorthand}' of '{longhand}' has no prefix"
                );
            }
        }
    }

    /// Physical longhands and the logical ones sharing their values, depending on the writing mode.
    const LOGICAL_LONGHANDS: &[(&str, &str)] = &[
        (
            "margin-top margin-right margin-bottom margin-left",
            "margin-inline-start margin-inline-end margin-block-start margin-block-end",
        ),
        (
            "padding-top padding-right padding-bottom padding-left",
            "padding-inline-start padding-inline-end padding-block-start padding-block-end",
        ),
        (
            "top right bottom left",
            "inset-inline-start inset-inline-end inset-block-start inset-block-end",
        ),
        (
            "border-top-width border-right-width border-bottom-width border-left-width",
            "border-inline-start-width border-inline-end-width border-block-start-width border-block-end-width",
        ),
        (
            "border-top-style border-right-style border-bottom-style border-left-style",
            "border-inline-start-style border-inline-end-style border-block-start-style border-block-end-style",
        ),
        (
            "border-top-color border-right-color border-bottom-color border-left-color",
            "border-inline-start-color border-inline-end-color border-block-start-color border-block-end-color",
        ),
        (
            "border-top-left-radius border-top-right-radius border-bottom-right-radius border-bottom-left-radius",
            "border-start-start-radius border-start-end-radius border-end-start-radius border-end-end-radius",
        ),
        ("overflow-x overflow-y", "overflow-inline overflow-block"),
        ("width height", "inline-size block-size"),
        ("min-width min-height", "min-inline-size min-block-size"),
        ("max-width max-height", "max-inline-size max-block-size"),
    ];

    /// Every pair of atomized properties setting the same longhand (per lightningcss and the specs,
    /// in some writing mode) is ordered by `PROPERTY_RANKS`' precedence: fewer longhands win
    /// (so longhands win against their shorthands), then physical ones win against logical ones.
    #[test]
    fn overlapping_properties_have_distinct_ranks() {
        fn leaves(property: &str) -> BTreeSet<String> {
            let longhands = reset_longhands(property);
            if longhands.is_empty() {
                return BTreeSet::from([property.to_string()]);
            }
            longhands
                .iter()
                .flat_map(|longhand| leaves(longhand))
                .collect()
        }
        let groups: Vec<(Vec<&str>, Vec<&str>)> = LOGICAL_LONGHANDS
            .iter()
            .map(|(physical, logical)| {
                (physical.split(' ').collect(), logical.split(' ').collect())
            })
            .collect();
        let counterparts = |longhand: &str| -> Vec<&str> {
            groups
                .iter()
                .flat_map(|(physical, logical)| {
                    if physical.contains(&longhand) {
                        logical.clone()
                    } else if logical.contains(&longhand) {
                        physical.clone()
                    } else {
                        Vec::new()
                    }
                })
                .collect()
        };
        let is_logical = |longhand: &str| {
            groups
                .iter()
                .any(|(_, logical)| logical.contains(&longhand))
        };

        for property in ATOMIC_PREFIXES.keys() {
            assert_eq!(
                is_logical_longhand(property),
                is_logical(property),
                "'{property}'"
            );
        }

        // unatomized (unlayered) counterparts would always win
        for (physical, logical) in &groups {
            for longhand in physical.iter().chain(logical) {
                assert!(
                    atomic_prefix(longhand).is_some(),
                    "'{longhand}' has no prefix"
                );
            }
        }

        let properties: Vec<(&str, BTreeSet<String>)> = ATOMIC_PREFIXES
            .keys()
            .map(|property| (*property, leaves(property)))
            .collect();
        for (i, (a, leaves_a)) in properties.iter().enumerate() {
            for (b, leaves_b) in &properties[i + 1..] {
                let overlap = leaves_a.iter().any(|leaf| {
                    leaves_b.contains(leaf)
                        || counterparts(leaf).iter().any(|c| leaves_b.contains(*c))
                });
                if atomic_prefix(a) == atomic_prefix(b) || !overlap {
                    continue;
                }
                let logical =
                    |leaves: &BTreeSet<String>| leaves.iter().any(|leaf| is_logical(leaf));
                let (winner, loser) = match leaves_a.len().cmp(&leaves_b.len()) {
                    std::cmp::Ordering::Less => (a, b),
                    std::cmp::Ordering::Greater => (b, a),
                    _ => match (logical(leaves_a), logical(leaves_b)) {
                        (false, true) => (a, b),
                        (true, false) => (b, a),
                        _ => panic!("no precedence between '{a}' and '{b}'"),
                    },
                };
                assert!(
                    property_rank(winner) > property_rank(loser),
                    "'{winner}' must rank above '{loser}'"
                );
            }
        }
    }

    #[test]
    fn rules_sort_by_precedence() {
        let decls = [
            "margin-top: 0",
            "margin-inline-start: 0",
            "margin-inline: 0",
            "margin: 0",
            "border-top: 0",
            "border-inline: 0",
            "border-color: red",
            "width: 0",
            "inline-size: 0",
            "overflow-x: auto",
            "overflow-inline: auto",
            "text-wrap: wrap",
            "white-space: normal",
            "flex-direction: row",
            "flex-flow: row",
        ]
        .map(String::from);
        let classes = decls
            .clone()
            .map(|d| generate_atomic_class_name(&d).unwrap());
        let mut entries: Vec<(&String, &String)> = decls.iter().zip(classes.iter()).collect();
        sort_atomic_rules(&mut entries);
        let order: Vec<&str> = entries.iter().map(|(d, _)| d.as_str()).collect();
        let pos = |d: &str| order.iter().position(|o| *o == d).unwrap();
        assert!(pos("margin: 0") < pos("margin-inline: 0"));
        assert!(pos("margin-inline: 0") < pos("margin-inline-start: 0"));
        assert!(pos("margin-inline-start: 0") < pos("margin-top: 0"));
        assert!(pos("border-color: red") < pos("border-inline: 0"));
        assert!(pos("border-inline: 0") < pos("border-top: 0"));
        assert!(pos("inline-size: 0") < pos("width: 0"));
        assert!(pos("overflow-inline: auto") < pos("overflow-x: auto"));
        assert!(pos("white-space: normal") < pos("text-wrap: wrap"));
        assert!(pos("flex-flow: row") < pos("flex-direction: row"));
    }

    #[test]
    fn rank_layers_are_declared_up_to_the_highest_rank() {
        let decls = ["margin-top: 1px", "flex-grow: 1", "margin: 0"].map(String::from);
        let class = |decl| generate_atomic_class_name(decl).unwrap();
        assert_eq!(
            rank_layered_atomic_css(&decls),
            format!(
                "@layer r0, r1, r2, r3;\n\
                 @layer r0 {{\n.{} {{ margin: 0 }}\n}}\n\
                 @layer r1 {{\n.{} {{ flex-grow: 1 }}\n}}\n\
                 @layer r3 {{\n.{} {{ margin-top: 1px }}\n}}",
                class("margin: 0"),
                class("flex-grow: 1"),
                class("margin-top: 1px"),
            )
        );
        assert_eq!(rank_layered_atomic_css(&[]), "");
    }
}
