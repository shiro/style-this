use super::cache_registry::CacheRegistry;
use super::css_parser::{is_valid_value, split_components, trim_css};
use super::error::TransformError;
use super::transformer::{Transformer, VirtualImport};
use crate::LIBRARY_CORE_IMPORT_NAME;
use crate::library_references::LibraryReferences;
use crate::styled_component_transformer::uses_style_function_var;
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

/// The longhands a property sets, itself if it isn't a shorthand.
fn leaf_longhands(property: &str) -> Vec<&str> {
    match ATOMIC_SHORTHANDS.get(property) {
        Some(longhands) => longhands
            .iter()
            .copied()
            .filter(|longhand| !ATOMIC_SHORTHANDS.contains_key(longhand))
            .collect(),
        None => vec![property],
    }
}

/// Precedence of atomized properties setting the same longhand, either directly or depending on the
/// writing mode: the one setting fewer longhands wins, so longhands win against their shorthands
/// (`margin-top` > `margin-inline` > `margin`), on a tie a physical property wins against a logical
/// one (`margin-top` > `margin-inline-start`). Every property gets the lowest rank above the ones it
/// wins against, so overlapping properties never share a rank and class names never decide.
static PROPERTY_RANKS: LazyLock<HashMap<&'static str, usize>> = LazyLock::new(|| {
    let mut properties: Vec<(&str, Vec<_>)> = ATOMIC_PREFIXES
        .keys()
        .map(|&property| {
            let longhands = leaf_longhands(property)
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

/// A declaration which can't override an earlier one in atomic mode, unlike in default mode.
pub struct OrderConflict {
    pub property: String,
    pub earlier: String,
    /// A property to use after `property` instead, setting only what's needed
    pub narrower: Option<String>,
}

/// The first of `declarations` (see `dedupe_atomic_declarations`) setting a longhand that an earlier
/// one with a higher precedence sets too. Logical and physical longhands aren't compared, which ones
/// they share depends on the writing mode.
pub fn order_conflict(declarations: &[String]) -> Option<OrderConflict> {
    let properties: Vec<(String, HashSet<&'static str>)> = declarations
        .iter()
        .map(|declaration| {
            let property = declaration_property(declaration).to_ascii_lowercase();
            let prefixes = leaf_longhands(&property)
                .into_iter()
                .filter_map(atomic_prefix)
                .collect();
            (property, prefixes)
        })
        .collect();
    properties
        .iter()
        .enumerate()
        .find_map(|(i, (property, prefixes))| {
            let (earlier, _) = properties[..i].iter().find(|(earlier, other)| {
                property_rank(earlier) > property_rank(property) && !prefixes.is_disjoint(other)
            })?;
            // e.g. `border-top-color` for `border-color` after `border-top`
            let narrower = match property.strip_prefix("border-") {
                Some(part @ ("width" | "style" | "color"))
                    if BORDER_SIDES.contains(&earlier.as_str()) =>
                {
                    Some(format!("{earlier}-{part}"))
                }
                _ => (earlier == "text-wrap").then(|| "text-wrap-style".to_string()),
            };
            Some(OrderConflict {
                property: property.clone(),
                earlier: earlier.clone(),
                narrower,
            })
        })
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

/// Shorthands setting the width, style and color of some of the border's sides.
const BORDER_SIDES: &[&str] = &[
    "border-top",
    "border-right",
    "border-bottom",
    "border-left",
    "border-inline",
    "border-block",
    "border-inline-start",
    "border-inline-end",
    "border-block-start",
    "border-block-end",
];

/// Split border sides into their width, style and color. `border-top` and `border-color` only overlap
/// partly, so their precedence would decide regardless of order. The parts are fully covered by
/// `border-width`, `-style` and `-color`, so earlier ones are dropped like any other longhand.
///
/// Sides that can't be split stay as they are, and so do other declarations of them, which are their
/// fallbacks. Axes are split into both of their sides: `border-inline-width` would win against a later
/// `border-inline-start: var(--a)`.
fn split_border_sides(declarations: Vec<String>) -> Vec<String> {
    let unsplittable: Vec<String> = declarations
        .iter()
        .filter_map(|declaration| border_side(declaration))
        .filter(|(_, parts)| parts.is_none())
        .map(|(side, _)| side)
        .collect();

    let mut result: Vec<String> = Vec::new();
    for declaration in declarations {
        let split = match border_side(&declaration) {
            Some((side, Some([width, style, color]))) if !unsplittable.contains(&side) => {
                let ends: &[&str] = match side.as_str() {
                    "border-inline" | "border-block" => {
                        // overridden, but not by the parts of a single side
                        result.retain(|existing| {
                            let property = declaration_property(existing).to_ascii_lowercase();
                            !["-width", "-style", "-color"]
                                .iter()
                                .any(|part| property.strip_suffix(part) == Some(&side))
                        });
                        &["-start", "-end"]
                    }
                    _ => &[""],
                };
                ends.iter()
                    .flat_map(|end| {
                        [
                            format!("{side}{end}-width: {width}"),
                            format!("{side}{end}-style: {style}"),
                            format!("{side}{end}-color: {color}"),
                        ]
                    })
                    .collect()
            }
            _ => vec![declaration],
        };
        for declaration in split {
            // fallbacks usually only differ in one of the parts
            result.retain(|existing| existing != &declaration);
            result.push(declaration);
        }
    }
    result
}

/// The property of a border side declaration and its parts, see `border_side_parts`.
fn border_side(declaration: &str) -> Option<(String, Option<[&str; 3]>)> {
    let (property, value) = declaration.split_once(':')?;
    let property = property.trim_ascii().to_ascii_lowercase();
    BORDER_SIDES
        .contains(&property.as_str())
        .then(|| (property, border_side_parts(value)))
}

/// The width, style and color of a border side, omitted ones are reset to their initial value.
/// `None` if it isn't certain what each component is, e.g. `var(--a)` can be any or all of them, and
/// for values that browsers would drop or lightningcss doesn't know.
fn border_side_parts(value: &str) -> Option<[&str; 3]> {
    let components = split_components(value);
    match components[..] {
        [] => return None,
        [keyword] if is_css_wide_keyword(keyword) => return Some([keyword; 3]),
        _ => {}
    }
    // a style function's result can be empty, which drops the declaration, but not all split parts
    if uses_style_function_var(value) {
        return None;
    }

    let [mut width, mut style, mut color, mut substitution] = [None; 4];
    for component in components {
        // e.g. `var(--w)px` is a single dimension
        let start = component.as_ptr() as usize - value.as_ptr() as usize;
        if value[..start].ends_with(')') {
            return None;
        }
        let part = match border_component(component)? {
            BorderComponent::Width => &mut width,
            BorderComponent::Style => &mut style,
            BorderComponent::Color => &mut color,
            BorderComponent::Substitution => &mut substitution,
        };
        if part.replace(component).is_some() {
            return None;
        }
    }
    if substitution.is_some() {
        // only certain if a single part is missing
        let mut missing = [&mut width, &mut style, &mut color]
            .into_iter()
            .filter(|part| part.is_none());
        *missing.next()? = substitution;
        if missing.next().is_some() {
            return None;
        }
    }
    Some([
        width.unwrap_or("medium"),
        style.unwrap_or("none"),
        color.unwrap_or("currentcolor"),
    ])
}

enum BorderComponent {
    Width,
    Style,
    Color,
    /// Replaced with a value that isn't known at build time, e.g. `var()`
    Substitution,
}

/// What a component is, per lightningcss, or per its function if it contains a substitution.
fn border_component(component: &str) -> Option<BorderComponent> {
    let lowercase = component.to_ascii_lowercase();
    if !["var(", "env(", "attr(", "if("]
        .iter()
        .any(|function| lowercase.contains(function))
    {
        // lightningcss also accepts negative widths and unitless ones other than zero
        if component.starts_with('-') || component.parse::<f32>().is_ok_and(|number| number != 0.0)
        {
            return None;
        }
        return [
            (BorderComponent::Width, "border-top-width"),
            (BorderComponent::Style, "border-top-style"),
            (BorderComponent::Color, "border-top-color"),
        ]
        .into_iter()
        .find(|(_, property)| is_valid_value(property, component))
        .map(|(part, _)| part);
    }
    match lowercase.split_once('(')?.0 {
        "var" | "env" | "attr" | "if" => Some(BorderComponent::Substitution),
        "calc" | "min" | "max" | "clamp" | "round" | "mod" | "rem" | "abs" | "sign" | "sin"
        | "cos" | "tan" | "asin" | "acos" | "atan" | "atan2" | "pow" | "sqrt" | "hypot" | "log"
        | "exp" => Some(BorderComponent::Width),
        "rgb" | "rgba" | "hsl" | "hsla" | "hwb" | "lab" | "lch" | "oklab" | "oklch" | "color"
        | "color-mix" | "light-dark" => Some(BorderComponent::Color),
        _ => None,
    }
}

fn is_css_wide_keyword(value: &str) -> bool {
    ["inherit", "initial", "unset", "revert", "revert-layer"]
        .iter()
        .any(|keyword| value.eq_ignore_ascii_case(keyword))
}

/// Join the declarations of each property into a single declaration (and class), so fallbacks
/// (`display: -webkit-box; ...; display: flex`) keep their order, and drop longhands followed by
/// their shorthand (`margin-top` before `margin`), mirroring `mergeStyles` semantics. Longhands
/// always win against shorthands in the atomic CSS (see `PROPERTY_RANKS`), so they can't be kept.
/// Partly overlapping properties (`padding-left`, `padding-inline`) are kept, their precedence
/// decides regardless of order: each sets values the other doesn't, and logical properties only
/// overlap physical ones depending on the writing mode. Declarations that are kept, but can't
/// override an earlier one, are reported by `order_conflict`.
/// Properties are matched by prefix, which aliases (`font-stretch`, `font-width`) share.
pub fn dedupe_atomic_declarations(declarations: Vec<String>) -> Vec<String> {
    let declarations = split_border_sides(declarations);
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
    fn border_sides_are_split_into_parts() {
        for (value, parts) in [
            // any order
            ("1px solid red", ["1px", "solid", "red"]),
            ("red 1px solid", ["1px", "solid", "red"]),
            ("solid #F00a .5em", [".5em", "solid", "#F00a"]),
            // omitted ones are reset
            ("1px", ["1px", "none", "currentcolor"]),
            ("dashed", ["medium", "dashed", "currentcolor"]),
            ("red", ["medium", "none", "red"]),
            ("0", ["0", "none", "currentcolor"]),
            ("none", ["medium", "none", "currentcolor"]),
            ("thick double", ["thick", "double", "currentcolor"]),
            ("inset transparent", ["medium", "inset", "transparent"]),
            // functions
            (
                "calc(1px + 2px) solid rgb(1 2 3 / 50%)",
                ["calc(1px + 2px)", "solid", "rgb(1 2 3 / 50%)"],
            ),
            (
                "color-mix(in srgb, red, rgb(0 0 0) 20%) max(1px, (1em + 2px)) ridge",
                [
                    "max(1px, (1em + 2px))",
                    "ridge",
                    "color-mix(in srgb, red, rgb(0 0 0) 20%)",
                ],
            ),
            // comments and whitespace in them
            (
                "1px/* a b */solid\n  rgb(1 /* ) */ 2 3)",
                ["1px", "solid", "rgb(1 /* ) */ 2 3)"],
            ),
            // the text is kept
            ("1PX SOLID CurrentColor", ["1PX", "SOLID", "CurrentColor"]),
            ("THIN Dotted RGB(1 2 3)", ["THIN", "Dotted", "RGB(1 2 3)"]),
            ("CALC(1px) RED", ["CALC(1px)", "none", "RED"]),
            // CSS-wide keywords
            ("inherit", ["inherit"; 3]),
            ("initial", ["initial"; 3]),
            ("unset", ["unset"; 3]),
            ("revert", ["revert"; 3]),
            ("Revert-Layer", ["Revert-Layer"; 3]),
            // escapes
            ("1px solid r\\65 d", ["1px", "solid", "r\\65 d"]),
            ("+0.0 solid", ["+0.0", "solid", "currentcolor"]),
            // the only component left
            ("1px solid var(--c)", ["1px", "solid", "var(--c)"]),
            ("var(--w, 1px) solid red", ["var(--w, 1px)", "solid", "red"]),
            ("red VAR(--s) 1px", ["1px", "VAR(--s)", "red"]),
            ("env(--w, 1px) solid red", ["env(--w, 1px)", "solid", "red"]),
            ("1px IF(else: solid) red", ["1px", "IF(else: solid)", "red"]),
            ("+0.0 solid Attr(data-c)", ["+0.0", "solid", "Attr(data-c)"]),
            // named like the variables of style functions
            (
                "1px solid var(--variant)",
                ["1px", "solid", "var(--variant)"],
            ),
            // `var()` in a function doesn't change what it is
            (
                "calc(var(--w) * 2) rgb(var(--c))",
                ["calc(var(--w) * 2)", "none", "rgb(var(--c))"],
            ),
        ] {
            assert_eq!(border_side_parts(value), Some(parts), "'{value}'");
        }
    }

    #[test]
    fn unsplittable_border_sides_stay_whole() {
        for value in [
            "",
            " ",
            "var(--border)",
            "1px var(--x)",
            "var(--x) solid",
            "var(--a) var(--b) red",
            "var(--a) env(--b) 1px solid",
            "1px solid red var(--x)",
            "attr(data-border)",
            "1px solid --fn(var(--c))",
            "1px solid random(var(--a), 2px)",
            "1px foo var(--c)",
            "1 solid var(--c)",
            // variables of style functions, which can be empty
            "1px solid var(--var1-aB3dE9)",
            "var(--var1-abc) solid red",
            "1px solid rgb(var(--var2-abc))",
            "calc(var(--var12-abc) * 1px) solid",
            "var(--w, var(--var1-abc)) solid red",
            // repeated or too many
            "1px 2px",
            "solid dashed",
            "red blue",
            "1px solid red blue",
            "1px solid red 2px",
            // not valid in a list
            "1px solid inherit",
            "revert-layer red",
            // neither a width, style nor color
            "-1px solid red",
            "10% solid red",
            "1px / solid",
            "1px, solid",
            "1px solid \"red\"",
            // valid, but more than one token
            "1px solid#fff",
            "solid.5px",
            "solid.5px red",
            // browsers drop the declaration, but not all of its parts
            "1px solid foo",
            "1px solid undefined",
            "1px solid #ggg",
            "foo",
            "1 solid red",
            "1px solid\u{a0}red",
            "var(--w)px solid",
            // valid, but unknown to lightningcss or without whitespace after a function
            "random(2px, 5px) solid",
            "rgb(0 0 0)calc(1px)solid",
        ] {
            assert_eq!(border_side_parts(value), None, "'{value}'");
        }
    }

    #[test]
    fn border_sides_are_split_before_deduping() {
        for (declarations, expected) in [
            (
                vec!["border-top: 1px solid gray", "border-color: red"],
                vec![
                    "border-top-width: 1px",
                    "border-top-style: solid",
                    "border-color: red",
                ],
            ),
            (
                vec!["border-color: red", "border-top: 1px solid gray"],
                vec![
                    "border-color: red",
                    "border-top-width: 1px",
                    "border-top-style: solid",
                    "border-top-color: gray",
                ],
            ),
            (
                vec!["Border-Inline: 0", "border-block-end: inherit"],
                vec![
                    "border-inline-start-width: 0",
                    "border-inline-start-style: none",
                    "border-inline-start-color: currentcolor",
                    "border-inline-end-width: 0",
                    "border-inline-end-style: none",
                    "border-inline-end-color: currentcolor",
                    "border-block-end-width: inherit",
                    "border-block-end-style: inherit",
                    "border-block-end-color: inherit",
                ],
            ),
            // logical sides are covered too
            (
                vec![
                    "border-inline: 1px solid gray",
                    "border-block-start: 2px dashed gray",
                    "border-style: none",
                    "border-color: red",
                ],
                vec![
                    "border-inline-start-width: 1px",
                    "border-inline-end-width: 1px",
                    "border-block-start-width: 2px",
                    "border-style: none",
                    "border-color: red",
                ],
            ),
            (
                vec!["border-inline-start-color: red", "border-color: blue"],
                vec!["border-color: blue"],
            ),
            (
                vec!["border-width: 0", "border-inline-start-width: 4px"],
                vec!["border-width: 0", "border-inline-start-width: 4px"],
            ),
            // fallbacks, identical parts are only kept once
            (
                vec![
                    "border-top: 1px solid red",
                    "border-top: 1px solid oklch(60% 0.2 20)",
                    "border-top-width: 1px",
                ],
                vec![
                    "border-top-style: solid",
                    "border-top-color: red; border-top-color: oklch(60% 0.2 20)",
                    "border-top-width: 1px",
                ],
            ),
            // unsplittable ones are kept with their fallbacks
            (
                vec!["border-top: var(--border)", "border-color: red"],
                vec!["border-top: var(--border)", "border-color: red"],
            ),
            (
                vec![
                    "border-top: 1px solid red",
                    "border-top: var(--border)",
                    "border-left: 1px",
                ],
                vec![
                    "border-top: 1px solid red; border-top: var(--border)",
                    "border-left-width: 1px",
                    "border-left-style: none",
                    "border-left-color: currentcolor",
                ],
            ),
            // the other side of an axis is still split
            (
                vec![
                    "border-inline: 1px solid red",
                    "border-inline-start: var(--x)",
                ],
                vec![
                    "border-inline-end-width: 1px",
                    "border-inline-end-style: solid",
                    "border-inline-end-color: red",
                    "border-inline-start: var(--x)",
                ],
            ),
            (
                vec![
                    "border-inline: 1px solid gray",
                    "border-color: red",
                    "border-inline-start: var(--x)",
                ],
                vec![
                    "border-inline-end-width: 1px",
                    "border-inline-end-style: solid",
                    "border-color: red",
                    "border-inline-start: var(--x)",
                ],
            ),
            (
                vec!["border-inline: 1px solid red", "border-inline: var(--x)"],
                vec!["border-inline: 1px solid red; border-inline: var(--x)"],
            ),
            // others aren't split
            (
                vec!["border: 1px solid red", "outline: 1px solid red"],
                vec!["border: 1px solid red", "outline: 1px solid red"],
            ),
        ] {
            let result =
                dedupe_atomic_declarations(declarations.iter().map(|d| d.to_string()).collect());
            assert_eq!(result, expected, "{declarations:?}");
        }
    }

    /// Later border declarations set the longhands they share with earlier ones, as in plain CSS, or
    /// are reported. A physical longhand and a logical one (`border-top`, `border-inline`) don't count
    /// as shared, that depends on the writing mode.
    #[test]
    fn later_border_declarations_win() {
        let properties: Vec<&str> = ATOMIC_PREFIXES
            .keys()
            .copied()
            .filter(|property| {
                *property == "border"
                    || BORDER_SIDES.contains(property)
                    || property.starts_with("border-")
                        && !property.starts_with("border-image")
                        && ["-width", "-style", "-color"]
                            .iter()
                            .any(|part| property.ends_with(part))
            })
            .collect();
        // the border, its 10 sides and axes, and the parts of each
        assert_eq!(properties.len(), 11 + 11 * 3);

        // sides also as a value that can't be split
        let items: Vec<(&str, bool)> = properties
            .iter()
            .flat_map(|&property| {
                let whole = BORDER_SIDES.contains(&property).then_some((property, true));
                std::iter::once((property, false)).chain(whole)
            })
            .collect();
        let declare = |(property, whole): (&str, bool), [width, style, color]: [&str; 3]| {
            let value = match property.rsplit('-').next() {
                _ if whole => format!("var(--{color})"),
                Some("width") => width.to_string(),
                Some("style") => style.to_string(),
                Some("color") => color.to_string(),
                _ => format!("{width} {style} {color}"),
            };
            format!("{property}: {value}")
        };
        const VALUES: [[&str; 3]; 3] = [
            ["1px", "solid", "red"],
            ["2px", "dashed", "blue"],
            ["3px", "dotted", "lime"],
        ];
        let longhands: HashMap<&str, BTreeSet<String>> = properties
            .iter()
            .map(|&property| (property, leaves(property)))
            .collect();
        // the other sides and the block axis mirror these
        let is_representative = |(property, _): &(&str, bool)| {
            !["right", "bottom", "left", "block"]
                .iter()
                .any(|side| property.contains(side))
        };
        // every pair (triples repeating the first one), but only representative triples
        for first in &items {
            for second in &items {
                for third in &items {
                    let order = [*first, *second, *third];
                    if first != second && !order.iter().all(is_representative) {
                        continue;
                    }
                    let result = dedupe_atomic_declarations(
                        order
                            .into_iter()
                            .zip(VALUES)
                            .map(|(item, value)| declare(item, value))
                            .collect(),
                    );
                    let is_correct = |longhand: &String| {
                        let winner = result
                            .iter()
                            .filter(|rule| longhands[declaration_property(rule)].contains(longhand))
                            .max_by_key(|rule| property_rank(declaration_property(rule)));
                        // the last one of joined declarations applies
                        let value = winner.and_then(|rule| rule.rsplit(": ").next()).unwrap();
                        let last = order
                            .iter()
                            .rposition(|(property, _)| longhands[property].contains(longhand))
                            .unwrap();
                        VALUES[last].iter().any(|part| value.contains(part))
                    };
                    let right = order
                        .iter()
                        .flat_map(|(property, _)| &longhands[property])
                        .all(is_correct);
                    let reported = order_conflict(&result).is_some();
                    assert!(right || reported, "{order:?}: {result:?}");
                    // pairs are only reported if they're wrong
                    assert!(
                        first != second || !(right && reported),
                        "{order:?}: {result:?}"
                    );
                }
            }
        }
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

    /// Longhands of a property per lightningcss and the specs, itself if it isn't a shorthand.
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
