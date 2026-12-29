use super::atomic::{insert_virtual_atomic_program_import, is_atomic_program_import};
use super::css_parser;
use super::dependency_tracker::{DEFAULT_EXPORT, QUERY_SOURCE_IMPORT, STAR_IMPORT};
use super::error::{TransformError, TransformWarning};
use super::transformer::{Transformer, VirtualImport};
use super::types::CssVariableIdentifier;
use super::visitor::VisitorTransformer;
use crate::LIBRARY_CORE_IMPORT_NAME;
use crate::ast;
use crate::compiler::atomic::{
    OrderConflict, add_atomic, dedupe_atomic_declarations, order_conflict,
    rewrite_merge_styles_imports,
};
use crate::error_mapping;
use crate::library_references::{LibraryExport, LibraryReferences};
use crate::react::react_prepass;
use crate::solid_js::solid_js_prepass;
use crate::styled_component_transformer::ClassDisplayNames;
use crate::utils::{self, JsString, insert_after_imports, transpile_ts_to_js};
use indoc::formatdoc;
use oxc_allocator::{Allocator, ArenaVec, CloneIn, GetAllocator};
use oxc_ast::ast::{
    BindingIdentifier, Ident, ImportDeclaration, ImportDeclarationSpecifier, ImportOrExportKind,
    Program, Statement, Str, StringLiteral, VariableDeclarationKind,
};
use oxc_ast::builder::AstBuilder;
use oxc_ast_visit::VisitMut;
use oxc_codegen::{Codegen, CodegenOptions};
use oxc_parser::{ParseOptions, Parser};
use oxc_sourcemap::ConcatSourceMapBuilder;
use oxc_span::{GetSpan, SourceType};
use oxc_syntax::identifier::is_identifier_name;
use oxc_syntax::keyword::is_reserved_keyword_or_global_object;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::str::FromStr;
use wasm_bindgen::prelude::*;

/// Wraps an eval program in an async IIFE with isolated globals
///
/// This prevents user code from accidentally (or maliciously) calling into Node's global,
/// accessing environment variables, or reaching other global state outside the CSS variables
/// we want to expose. Only the specified references are made available to the eval context.
///
/// Returns the wrapped program as JavaScript that returns a Promise.
fn wrap_eval_program(
    eval_program_js: &str,
    css_file_store_ref: &str,
    value_cache_ref: &str,
    require_ref: Option<&str>,
    import_meta: Option<&str>,
) -> String {
    let import_meta = import_meta.unwrap_or_default();
    // JSX in code styles reference is fine as long as it doesn't run, see `utils::transpile_ts_to_js`
    let jsx_ref = utils::eval_jsx_ref();
    let jsx = formatdoc!(
        "
        const {jsx_ref} = (() => {{
                        const fail = () => {{ throw new Error(\"JSX can't run while evaluating styles, move the value the style needs out of it\"); }};
                        return {{ get createElement() {{ return fail(); }}, get Fragment() {{ return fail(); }} }};
                    }})();"
    );

    // conditions (`${cond && '...'}`) render nothing instead of `false`,
    // values with their own string conversion are fine, e.g. styled components. Outside of the async
    // function, the program can redeclare the globals it uses
    let interpolation_ref = utils::eval_interpolation_ref();
    let interpolation = formatdoc!(
        "
        const {interpolation_ref} = (value) => {{
            if (value === undefined || value === null || value === false) return '';
            const isDefault = (type) => value.toString === type.prototype.toString && !(Symbol.toPrimitive in value);
            if (value instanceof Promise && isDefault(Object))
                throw new TypeError(\"can't interpolate a promise, interpolations aren't awaited\");
            if (typeof value === 'function' && isDefault(Function))
                throw new TypeError(\"can't interpolate a function, interpolate its result instead\");
            return value;
        }};"
    );

    // `module.exports` of CommonJS, except transpiled ES modules, which mark themselves like the
    // namespaces `require` returns for ES modules
    let default_export_ref = utils::eval_default_export_ref();
    let default_export = format!(
        "const {default_export_ref} = (module) => module && module.__esModule ? module.default : module;"
    );

    // code styles reference may contain them as long as it doesn't run, like JSX
    let tag_value_ref = utils::eval_tag_value_ref();
    let tag_value = formatdoc!(
        "
        const {tag_value_ref} = (tag, usage) => {{
            throw new Error(`'${{tag}}' can't be used as a value by styles, it's compiled away: ${{usage}}`);
        }};"
    );

    if let Some(require_ref) = require_ref {
        formatdoc!(
            "
            {interpolation}
            {default_export}
            {tag_value}
            {import_meta}
            const _global = {{
                {css_file_store_ref}: globalThis.{css_file_store_ref},
                {value_cache_ref}: globalThis.{value_cache_ref},
            }};

            const _require = (typeof globalThis !== 'undefined' && globalThis.{require_ref})
                || (typeof global !== 'undefined' && global.{require_ref})
                || (function() {{ throw new Error('require not found in globalThis or global'); }})();

            (async (require) => {{
                const global = _global;
                {jsx}
                // start
    {eval_program_js}
            }})(_require)
            "
        )
    } else {
        formatdoc!(
            "
            {interpolation}
            {default_export}
            {tag_value}
            {import_meta}
            const _global = {{
                {css_file_store_ref},
                {value_cache_ref},
            }};

            (async () => {{
                const global = _global;
                {jsx}
                // start
    {eval_program_js}
            }})()
            "
        )
    }
}

/// Declaration of the `import.meta` of an evaluated file, see `utils::replace_import_meta`. `callback_ref`
/// is the `importMeta` option.
fn import_meta(filepath: &str, callback_ref: Option<&str>) -> String {
    let import_meta_ref = utils::eval_import_meta_ref();
    let filepath = JsString(filepath);
    let custom = callback_ref.map_or_else(String::new, |callback| {
        format!("\n    ...globalThis.{callback}({filepath}),")
    });
    formatdoc!(
        "
        const {import_meta_ref} = {{
            get url() {{ return process.getBuiltinModule('node:url').pathToFileURL({filepath}).href; }},
            get dirname() {{ return process.getBuiltinModule('node:path').dirname({filepath}); }},
            filename: {filepath},{custom}
        }};"
    )
}

fn codegen_transform_result(program: &Program, program_filepath: &str) -> JsValue {
    let options = CodegenOptions {
        source_map_path: Some(PathBuf::from_str(program_filepath).unwrap()),
        ..Default::default()
    };
    let output_js = Codegen::new().with_options(options).build(program);
    // shift the mappings below the prepended `// @ts-nocheck` line
    let map = output_js.map.unwrap();
    let sourcemap = ConcatSourceMapBuilder::from_sourcemaps(&[(&map, 1)]).into_sourcemap();

    let result = js_sys::Object::new();
    js_sys::Reflect::set(
        &result,
        &JsValue::from_str("code"),
        &JsValue::from_str(&format!("// @ts-nocheck\n{}", output_js.code)),
    )
    .unwrap();
    js_sys::Reflect::set(
        &result,
        &JsValue::from_str("sourcemap"),
        &JsValue::from_str(&sourcemap.to_json_string()),
    )
    .unwrap();
    result.into()
}

/// Helper to get the local name from any import specifier type
pub(crate) fn get_import_local_name<'a>(specifier: &'a ImportDeclarationSpecifier<'a>) -> &'a str {
    match specifier {
        ImportDeclarationSpecifier::ImportSpecifier(import) => import.local.name.as_str(),
        ImportDeclarationSpecifier::ImportDefaultSpecifier(import) => import.local.name.as_str(),
        ImportDeclarationSpecifier::ImportNamespaceSpecifier(import) => import.local.name.as_str(),
    }
}

/// `ignored_list` lists the imported names (`DEFAULT_EXPORT` for the default import), an empty
/// list ignores the whole module.
fn is_import_ignored(
    specifier: &ImportDeclarationSpecifier,
    ignored_list: Option<&Vec<String>>,
) -> bool {
    let Some(ignored_list) = ignored_list else {
        return false;
    };
    if ignored_list.is_empty() {
        return true;
    }

    let Some(imported_name) = get_import_export_name(specifier) else {
        return false;
    };
    ignored_list.iter().any(|name| name == imported_name)
}

/// The name the imported value is cached under, `DEFAULT_EXPORT` for the default export, `None`
/// for namespace imports.
pub(crate) fn get_import_export_name<'a>(
    specifier: &'a ImportDeclarationSpecifier<'a>,
) -> Option<&'a str> {
    match specifier {
        ImportDeclarationSpecifier::ImportSpecifier(import) => {
            match import.imported.name().as_str() {
                "default" => Some(DEFAULT_EXPORT),
                name => Some(name),
            }
        }
        ImportDeclarationSpecifier::ImportDefaultSpecifier(_) => Some(DEFAULT_EXPORT),
        ImportDeclarationSpecifier::ImportNamespaceSpecifier(_) => None,
    }
}

type DependencyFuture<'alloc> = std::pin::Pin<
    Box<
        dyn futures::future::Future<Output = Result<Vec<Statement<'alloc>>, TransformError>>
            + 'alloc,
    >,
>;

#[allow(clippy::too_many_arguments)]
/// Iterate over program's imports and run an evaluation on each of them we import referenced
/// identifiers from.
/// Then copy over imports into temporary program, but transform them into variable assignments.
fn evaluate_dependencies<'alloc>(
    program: &'alloc Program<'alloc>,
    ast_builder: &'alloc AstBuilder<'alloc>,
    transformer: &Transformer,
    referenced_idents: &HashSet<String>,
    namespace_imports: &mut HashMap<String, HashSet<String>>,
    program_filepath: String,
    cwd: &str,
    skip_css_eval: bool,
    import_chain: Rc<Vec<String>>,
) -> Vec<DependencyFuture<'alloc>> {
    let mut futures = vec![];
    let cwd = cwd.to_string();

    // handle imports - resolve other modules and rewrite return values into variable declarations
    for import_declaration in program_imports(program, ast_builder) {
        let remote_module_id = import_declaration.source.value.display().to_string();

        // the `.style-this.js` module is generated from this program's evaluation, the other
        // inserted virtual module imports are side-effect imports and skipped below
        if is_atomic_program_import(import_declaration) {
            continue;
        }

        let Some(specifiers) = &import_declaration.specifiers else {
            continue;
        };

        let ignored_list = transformer.ignored_imports.get(&remote_module_id);
        let specifiers = ArenaVec::from_iter_in(
            specifiers
                .iter()
                .filter(|specifier| !is_import_ignored(specifier, ignored_list))
                .map(|specifier| specifier.clone_in(ast_builder.allocator())),
            ast_builder,
        );

        let any_ident_referenced = specifiers
            .iter()
            .any(|specifier| referenced_idents.contains(get_import_local_name(specifier)));

        if !any_ident_referenced {
            continue;
        }

        // only now, another import of the module might be the one using the namespace
        let mut remote_referenced_idents = namespace_imports
            .remove(&remote_module_id)
            .unwrap_or_default();

        let future: std::pin::Pin<
            std::boxed::Box<
                dyn futures::future::Future<Output = Result<Vec<Statement<'alloc>>, TransformError>>,
            >,
        > = {
            let program_filepath = program_filepath.clone();
            let referenced_idents = referenced_idents.clone();
            let import_chain = import_chain.clone();
            let cwd = cwd.clone();
            let transformer =
                unsafe { std::mem::transmute::<&Transformer, &'static Transformer>(transformer) };

            Box::pin(async move {
                // declarations of the imported values, in the order they're inserted at the start
                // of the evaluated program
                let mut statements = vec![];

                let (remote_filepath, code) = transformer
                    .load_file(&remote_module_id, &program_filepath)
                    .await?;

                // the source of the cached values, needed to find out which exports changed on HMR.
                // Skipped evaluations don't evaluate values, the code they load can differ from the
                // one the values get evaluated from.
                let record_module_code = |filepath: &str, code: &str| {
                    if !skip_css_eval {
                        transformer
                            .cache_registry
                            .record_module_code(filepath, code);
                    }
                };

                // modules with a query are separate modules generated from the file
                let (code, query_source) = match remote_filepath.split_once('?') {
                    None => (code, None),
                    Some((source, "raw")) => {
                        // to find out whether the source changed, see `get_evaluated_dependencies`
                        record_module_code(source, &code);
                        (raw_module(&code), Some(source))
                    }
                    Some(_) => {
                        return Err(TransformError::UnsupportedImportQuery {
                            filepath: remote_filepath,
                        });
                    }
                };

                if !code.is_empty() {
                    record_module_code(&remote_filepath, &code);
                    let tracker = transformer.cache_registry.dependency_tracker();
                    let tracker = tracker.borrow();
                    tracker.register_resolution(
                        &program_filepath,
                        &remote_module_id,
                        &remote_filepath,
                    );
                    if let Some(query_source) = query_source {
                        tracker.register_import(
                            query_source,
                            QUERY_SOURCE_IMPORT,
                            &remote_filepath,
                        );
                    }
                }

                for specifier in specifiers.iter() {
                    // `css`, `style` and `extraClass` uses are compiled away, the tag is only
                    // referenced by the declarations the templates were copied from
                    if import_declaration.source.value.as_str() == Some(LIBRARY_CORE_IMPORT_NAME)
                        && let ImportDeclarationSpecifier::ImportSpecifier(import_specifier) =
                            specifier
                        && LibraryExport::from_import(
                            LIBRARY_CORE_IMPORT_NAME,
                            &import_specifier.imported.name(),
                        )
                        .is_some()
                    {
                        continue;
                    }

                    let local_name = get_import_local_name(specifier);
                    if !referenced_idents.contains(local_name) {
                        continue;
                    }
                    let span = specifier.span();

                    let remote_name = get_import_export_name(specifier);

                    // node_modules imports
                    if code.is_empty() {
                        // `require()`/`import()` name the default export `default`
                        let node_module_name = remote_name.map(|name| {
                            if name == DEFAULT_EXPORT {
                                "default"
                            } else {
                                name
                            }
                        });
                        statements.push(utils::make_node_module_import(
                            ast_builder,
                            transformer.use_require,
                            local_name,
                            node_module_name,
                            &remote_filepath,
                            span,
                        ));
                        continue;
                    }

                    let cache_ref = &transformer.value_cache_ref;
                    let module_source = if import_chain.contains(&remote_filepath) {
                        // circular imports aren't evaluated, see below
                        let message = format!(
                            "circular import of '{remote_filepath}' from '{program_filepath}', its values can't be used before it's evaluated"
                        );
                        format!(
                            "({cache_ref}[{}] ?? (() => {{ throw new Error({}); }})())",
                            JsString(&remote_filepath),
                            JsString(&message),
                        )
                    } else {
                        format!("{cache_ref}[{}]", JsString(&remote_filepath))
                    };
                    let cache_source = match remote_name {
                        Some(remote_name) => format!("{module_source}[{}]", JsString(remote_name)),
                        None => module_source,
                    };

                    // add new variable declaration to our tmp program
                    statements.push(ast::build_variable_declaration_ident(
                        ast_builder,
                        span,
                        VariableDeclarationKind::Const,
                        local_name,
                        &cache_source,
                    ));

                    // Track this import dependency
                    transformer
                        .cache_registry
                        .dependency_tracker()
                        .borrow()
                        .register_import(
                            &remote_filepath,
                            remote_name.unwrap_or(STAR_IMPORT),
                            &program_filepath,
                        );

                    if let Some(remote_name) = remote_name {
                        remote_referenced_idents.insert(remote_name.to_string());
                    }
                }

                // if nothing referenced, nothing to do. Empty code (node modules, empty files) is
                // imported directly by the statements above, namespace members (`ns.x`) included
                if remote_referenced_idents.is_empty() || code.is_empty() {
                    return Ok(statements);
                }

                // circular import, like in JS the importer sees the partially initialized
                // module, i.e. only the values that are already in the value cache
                if import_chain.contains(&remote_filepath) {
                    return Ok(statements);
                }

                let (source_type, code) = if query_source.is_some() {
                    (SourceType::mjs(), code)
                } else if remote_filepath.ends_with(".json") {
                    (SourceType::mjs(), json_module(&remote_filepath, &code)?)
                } else {
                    let source_type = SourceType::from_path(&remote_filepath).map_err(|_| {
                        TransformError::UnknownExtension {
                            filepath: remote_filepath.clone(),
                            row: 1,
                            column: 1,
                        }
                    })?;
                    (source_type, code)
                };

                let allocator = Allocator::default();
                let ast_builder = AstBuilder::new(&allocator);

                let ast = Parser::new(&allocator, &code, source_type)
                    .with_options(ParseOptions {
                        parse_regular_expression: true,
                        ..ParseOptions::default()
                    })
                    .parse();

                if ast.fatal_error {
                    return Err(TransformError::parse_failed(remote_filepath, &code, &ast));
                }

                let mut remote_program = ast.program;

                evaluate_program(
                    &ast_builder,
                    transformer,
                    false,
                    &cwd,
                    remote_filepath,
                    Some(&program_filepath),
                    &code,
                    &mut remote_program,
                    remote_referenced_idents,
                    None,
                    skip_css_eval,
                    &import_chain,
                )
                .await?;
                Ok(statements)
            })
        };
        futures.push(future);
    }

    futures
}

/// Imports of `program`, re-exports (`export { x as y } from "./b"`, `export * from "./b"`) are
/// included as imports bound to their `utils::reexport_local_name`s and
/// `utils::star_reexport_namespace_name`s, type-only `export * from` are left out.
pub(crate) fn program_imports<'a, 'alloc>(
    program: &'a Program<'alloc>,
    ast_builder: &'a AstBuilder<'alloc>,
) -> Vec<&'a ImportDeclaration<'alloc>> {
    let mut star_reexport_idx = 0;
    program
        .body
        .iter()
        .filter_map(|stmt| match stmt {
            Statement::ImportDeclaration(import) => Some(&**import),
            Statement::ExportFromDeclaration(export) => {
                let specifiers = ArenaVec::from_iter_in(
                    export.specifiers.iter().map(|specifier| {
                        let span = specifier.span;
                        let local = BindingIdentifier::new(
                            span,
                            Ident::from_str_in(
                                &utils::reexport_local_name(&specifier.exported.name()),
                                ast_builder,
                            ),
                            ast_builder,
                        );
                        ImportDeclarationSpecifier::new_import_specifier(
                            span,
                            specifier.local.clone_in(ast_builder.allocator()),
                            local,
                            specifier.export_kind,
                            ast_builder,
                        )
                    }),
                    ast_builder,
                );
                let import = ImportDeclaration::new(
                    export.span,
                    Some(specifiers),
                    export.source.clone_in(ast_builder.allocator()),
                    None,
                    None,
                    export.export_kind,
                    ast_builder,
                );
                Some(&*ast_builder.allocator().alloc(import))
            }
            Statement::ExportAllDeclaration(export) => {
                let local = match &export.exported {
                    Some(exported) => utils::reexport_local_name(&exported.name()),
                    // never evaluated, numbering them would rename the namespaces after them
                    None if export.export_kind.is_type() => return None,
                    None => {
                        let name = utils::star_reexport_namespace_name(star_reexport_idx);
                        star_reexport_idx += 1;
                        name
                    }
                };
                let local = BindingIdentifier::new(
                    export.span,
                    Ident::from_str_in(&local, ast_builder),
                    ast_builder,
                );
                let import = ImportDeclaration::new(
                    export.span,
                    Some(ArenaVec::from_iter_in(
                        [ImportDeclarationSpecifier::new_import_namespace_specifier(
                            export.span,
                            local,
                            ast_builder,
                        )],
                        ast_builder,
                    )),
                    export.source.clone_in(ast_builder.allocator()),
                    None,
                    None,
                    export.export_kind,
                    ast_builder,
                );
                Some(&*ast_builder.allocator().alloc(import))
            }
            _ => None,
        })
        .collect()
}

/// Module of a file imported with `?raw`, like Vite it default-exports the file's contents.
fn raw_module(code: &str) -> String {
    let code = js_sys::JSON::stringify(&JsValue::from_str(code)).unwrap();
    format!("export default {};\n", String::from(code))
}

/// Module of a JSON file, like Vite it default-exports the JSON and exports top level keys that
/// are valid identifiers by name.
fn json_module(filepath: &str, code: &str) -> Result<String, TransformError> {
    let parse_error = |cause: JsValue| {
        let message = String::from(js_sys::Error::from(cause).message());
        let (row, column) = json_error_position(&message, code);
        TransformError::RawParseFailed {
            filepath: filepath.to_string(),
            message,
            row,
            column,
        }
    };
    let value = js_sys::JSON::parse(code).map_err(parse_error)?;

    let mut module = format!("export default {code};\n");
    if let Some(object) = value.dyn_ref::<js_sys::Object>()
        && !js_sys::Array::is_array(object)
    {
        for (key, value) in js_sys::Object::entries(object).iter().filter_map(|entry| {
            let entry = js_sys::Array::from(&entry);
            Some((entry.get(0).as_string()?, entry.get(1)))
        }) {
            if !is_identifier_name(&key)
                || is_reserved_keyword_or_global_object(&key)
                || matches!(key.as_str(), "arguments" | "eval")
            {
                continue;
            }
            let value = js_sys::JSON::stringify(&value).map_err(parse_error)?;
            module.push_str(&format!("export const {key} = {};\n", String::from(value)));
        }
    }
    Ok(module)
}

/// 1-based row and column of V8's JSON syntax error `message` in `code`.
///
/// V8 locates them as `... in JSON at position 16 (line 3 column 6)`, except unexpected tokens
/// (`Unexpected token ',', "[1,]" is not valid JSON`) and the end of input. These are located by
/// parsing it again. The values are ignored, building them would add about 15 KB (9 KB gzipped) to the wasm.
fn json_error_position(message: &str, code: &str) -> (usize, usize) {
    if let Some(position) = message.rsplit_once(" (line ").and_then(|(_, position)| {
        let (row, column) = position.strip_suffix(')')?.split_once(" column ")?;
        Some((row.parse().ok()?, column.parse().ok()?))
    }) {
        return position;
    }
    let Err(error) = serde_json::from_str::<serde::de::IgnoredAny>(code) else {
        return (1, 1);
    };
    if error.is_eof() {
        return error_mapping::get_pos_from_offset(code, code.trim_end().len());
    }
    // its columns are in bytes
    let line_start: usize = code
        .split_inclusive('\n')
        .take(error.line().saturating_sub(1))
        .map(str::len)
        .sum();
    error_mapping::get_pos_from_offset(code, line_start + error.column().saturating_sub(1))
}

/// Inserts the imports of the entrypoint's virtual modules. Only the entrypoint's code is emitted,
/// in dependencies the virtual modules aren't needed.
fn insert_virtual_imports<'alloc>(
    program: &mut Program<'alloc>,
    ast_builder: &'alloc AstBuilder<'alloc>,
    transformer: &Transformer,
    program_filepath: &str,
    has_css: bool,
) -> Result<(), TransformError> {
    if transformer.atomic && has_css {
        insert_virtual_atomic_program_import(program, ast_builder, transformer, program_filepath)?;
    }
    insert_virtual_css_import(program, ast_builder, transformer, program_filepath)
}

/// Insert a side-effect import of the program's virtual CSS module.
fn insert_virtual_css_import<'alloc>(
    program: &mut Program<'alloc>,
    ast_builder: &'alloc AstBuilder<'alloc>,
    transformer: &Transformer,
    program_filepath: &str,
) -> Result<(), TransformError> {
    let module_id = transformer.virtual_import(VirtualImport::Css, program_filepath)?;

    let import_declaration = Statement::new_import_declaration(
        program.span,
        None,
        StringLiteral::new(
            program.span,
            Str::from_str_in(&module_id, ast_builder),
            None,
            ast_builder,
        ),
        None,
        None,
        ImportOrExportKind::Value,
        ast_builder,
    );

    insert_after_imports(program, import_declaration);
    Ok(())
}

/// JS expression of the object evaluated exports of `filepath` are stored in.
fn value_store(transformer: &Transformer, filepath: &str) -> String {
    let cache_ref = &transformer.value_cache_ref;
    format!("global.{cache_ref}[{}]", JsString(filepath))
}

pub(crate) struct ProgramSlice<'alloc> {
    pub css_variable_identifiers: Vec<CssVariableIdentifier>,
    /// Identifiers the slice references, including local names of imports.
    pub referenced_idents: HashSet<String>,
    pub namespace_imports: HashMap<String, HashSet<String>>,
    /// exported name -> local name
    pub exported_idents: HashMap<String, String>,
    /// Program that only contains what's needed to evaluate the referenced identifiers.
    pub tmp_program: Program<'alloc>,
    /// The program is an entrypoint that doesn't use the library.
    pub return_early: bool,
    pub rewrote_merge_styles: bool,
    pub warnings: Vec<TransformWarning>,
}

/// Runs the prepasses on `program` and extracts the parts needed to evaluate
/// `referenced_idents` and the program's CSS into a separate program.
#[allow(clippy::too_many_arguments)]
pub(crate) fn slice_program<'alloc>(
    ast_builder: &'alloc AstBuilder<'alloc>,
    transformer: &Transformer,
    entrypoint: bool,
    cwd: &str,
    program_filepath: &str,
    program_code: &str,
    program: &mut Program<'alloc>,
    referenced_idents: HashSet<String>,
    value_cache: &HashSet<String>,
) -> Result<ProgramSlice<'alloc>, TransformError> {
    let store = value_store(transformer, program_filepath);

    let library_references = LibraryReferences::new(program);
    if let Some(span) = library_references.mixed_framework_import {
        let (row, column) = error_mapping::get_pos_from_offset(program_code, span.start as usize);
        return Err(TransformError::MixedFrameworkImportError {
            filepath: program_filepath.to_string(),
            row,
            column,
        });
    }
    // quit early if the entrypoint doesn't use us
    let return_early = entrypoint && !library_references.imported;

    let relative_program_filepath = program_filepath
        .strip_prefix(cwd)
        .unwrap_or(program_filepath)
        .to_string();

    let class_display_names = if library_references.uses(LibraryExport::SolidStyled) {
        solid_js_prepass(
            ast_builder,
            &library_references,
            relative_program_filepath,
            program,
        )
    } else if library_references.uses(LibraryExport::ReactStyled) {
        react_prepass(
            ast_builder,
            &library_references,
            relative_program_filepath,
            program,
        )
    } else {
        ClassDisplayNames::new()
    };

    let rewrote_merge_styles = !transformer.atomic
        && rewrite_merge_styles_imports(program, ast_builder, &library_references);

    // Always run CSS transformer to extract exports, even if we'll return early
    // This is necessary for dependency tracking to know what a file exports
    let mut css_transformer = VisitorTransformer::new(
        ast_builder,
        ast_builder.allocator(),
        &store,
        referenced_idents,
        cwd,
        program_filepath,
        program_code,
        value_cache,
        &library_references,
        class_display_names,
        transformer.atomic,
    );
    css_transformer.visit_program(program);
    css_transformer.replace_tag_values();
    if let Some(error) = css_transformer.error {
        return Err(error);
    }
    let warnings = std::mem::take(&mut css_transformer.warnings);
    let (
        css_variable_identifiers,
        referenced_idents,
        namespace_imports,
        exported_idents,
        tmp_program,
    ) = css_transformer.finish();

    Ok(ProgramSlice {
        css_variable_identifiers,
        referenced_idents,
        namespace_imports,
        exported_idents,
        tmp_program,
        return_early,
        rewrote_merge_styles,
        warnings,
    })
}

/// * `skip_css_eval` - If we already have the cached CSS and just want the transformed source file, we can set
///   this flag to skip the evaluation portion.
/// * `import_chain` - Files currently being evaluated up the import chain, used to detect circular
///   imports.
#[allow(clippy::too_many_arguments)]
pub async fn evaluate_program<'alloc>(
    ast_builder: &'alloc AstBuilder<'alloc>,
    transformer: &Transformer,
    entrypoint: bool,
    cwd: &str,
    program_filepath: String,
    importer_filepath: Option<&str>,
    program_code: &str,
    program: &mut Program<'alloc>,
    mut referenced_idents: HashSet<String>,
    tx: Option<futures::channel::oneshot::Sender<Result<Option<JsValue>, TransformError>>>,
    skip_css_eval: bool,
    import_chain: &[String],
) -> Result<(), TransformError> {
    let allocator = ast_builder.allocator();

    let entries = entrypoint.then(|| VirtualModuleEntries::capture(transformer, &program_filepath));
    let evaluation = transformer.cache_registry.start_evaluation();

    let value_cache_guard = transformer
        .cache_registry
        .get_or_create_value_cache(program_filepath.clone());

    // released while awaiting dependencies, otherwise circular imports (also across concurrent
    // evaluations) deadlock
    let value_cache = value_cache_guard.lock().await;

    referenced_idents.retain(|ident| !value_cache.contains(ident));
    // the namespace is the store, requesting it evaluates all exports into it, so it can be cached
    // even without `export * from`
    let namespace_requested = referenced_idents.contains(STAR_IMPORT);

    // We used to return early here if !entrypoint && referenced_idents.is_empty(),
    // but we need to continue to extract exports for dependency tracking
    // The CSS transformer visit is fast (just an AST walk), so we'll do it even if
    // the file doesn't use CSS

    let store = value_store(transformer, &program_filepath);

    let ProgramSlice {
        css_variable_identifiers,
        referenced_idents,
        mut namespace_imports,
        mut exported_idents,
        tmp_program,
        return_early: should_return_early,
        rewrote_merge_styles,
        warnings,
    } = match slice_program(
        ast_builder,
        transformer,
        entrypoint,
        cwd,
        &program_filepath,
        program_code,
        program,
        referenced_idents,
        &value_cache,
    ) {
        Ok(slice) => slice,
        Err(error) => {
            let Some(tx) = tx else {
                return Err(error);
            };
            if let Some(entries) = &entries {
                entries.resolve_all(&(&error).into());
            }
            let _ = tx.send(Err(error));
            return Ok(());
        }
    };
    for warning in &warnings {
        transformer.warn(warning);
    }

    // the evaluations of entrypoints and of their exports for importers register imports under
    // the same file, the ones of files it no longer imports are outdated either way
    let module_ids = program_imports(program, ast_builder)
        .iter()
        .map(|import| import.source.value.display().to_string())
        .collect();
    transformer
        .cache_registry
        .retain_file_imports(&program_filepath, &module_ids);

    // Now check if we should return early (no CSS functions imported)
    // But we've already extracted exports, so dependency tracking will work
    if should_return_early {
        if let Some(entries) = &entries {
            // the virtual modules of a previous evaluation with CSS may still be requested, resolve
            // them as empty so they don't wait forever
            entries.resolve_all(&"".into());
            if transformer.atomic {
                transformer.cache_registry.set_file_atomic_declarations(
                    &program_filepath,
                    evaluation,
                    BTreeSet::new(),
                );
            }
        }

        if let Some(tx) = tx {
            // files only using `mergeStyles` still need the non-atomic rewrite emitted
            let result = (entrypoint && rewrote_merge_styles)
                .then(|| codegen_transform_result(program, &program_filepath));
            let _ = tx.send(Ok(result));
        }
        return Ok(());
    }

    let has_css = !css_variable_identifiers.is_empty();

    if entrypoint {
        if let Err(error) = insert_virtual_imports(
            program,
            ast_builder,
            transformer,
            &program_filepath,
            has_css,
        ) {
            let Some(tx) = tx else {
                return Err(error);
            };
            if let Some(entries) = &entries {
                entries.resolve_all(&(&error).into());
            }
            let _ = tx.send(Err(error));
            return Ok(());
        }

        if let Some(tx) = tx {
            let _ = tx.send(Ok(Some(codegen_transform_result(
                program,
                &program_filepath,
            ))));
        }
    }

    // first evaluate dependencies (imports) and transform imports into variable assignments
    // NOTE: We MUST do this even when skip_css_eval is true, because import registration
    // happens inside evaluate_dependencies. If we skip it, dependency tracking won't work.
    let mut eval_program = tmp_program;
    // its nodes keep their spans in the program, they're mapped to it in errors
    eval_program.source_text = program.source_text;

    let css_file_store_ref = &transformer.css_file_store_ref;

    let dependency_futures = evaluate_dependencies(
        program,
        ast_builder,
        transformer,
        &referenced_idents,
        &mut namespace_imports,
        program_filepath.clone(),
        cwd,
        skip_css_eval,
        Rc::new(
            import_chain
                .iter()
                .cloned()
                .chain([program_filepath.clone()])
                .collect(),
        ),
    );

    drop(value_cache);
    let dependency_statements = match futures::future::try_join_all(dependency_futures).await {
        Ok(statements) => statements,
        Err(err) => return report_error(entries.as_ref(), err),
    };
    // prepended in import order, independent of which dependency finished loading first, so the
    // external modules they load (`require` / `import()`) run in source order
    eval_program
        .body
        .splice(0..0, dependency_statements.into_iter().flatten());
    // the dependencies only had to register their imports. The exports aren't evaluated, so they
    // mustn't be cached, importers would read them from the store before it's populated
    if skip_css_eval {
        return Ok(());
    }
    let value_cache = value_cache_guard.lock().await;

    let import_meta = utils::replace_import_meta(ast_builder, &mut eval_program)
        .then(|| import_meta(&program_filepath, transformer.import_meta_ref.as_deref()));

    transpile_ts_to_js(allocator, &mut eval_program);

    let mut eval_program_js = Codegen::new()
        .with_options(CodegenOptions::default())
        .build(&eval_program)
        .code;

    // we append all exported idents we evaluated to the cache
    let cached_exports = CachedExports::new(
        value_cache,
        exported_idents
            .keys()
            .cloned()
            .chain(namespace_requested.then(|| STAR_IMPORT.to_string()))
            .collect(),
    );

    // importers (which evaluate the file as a non-entrypoint) read the store even if none of the
    // names they import are values (e.g. types)
    if !entrypoint || !exported_idents.is_empty() {
        // the program's own exports take precedence over the ones of `export * from`
        let star_reexports = exported_idents
            .remove(STAR_IMPORT)
            .map(|local| format!("...{local},"))
            .unwrap_or_default();

        // TODO this only needs to be sorted for tests to stay consistent
        let mut idents: Vec<String> = exported_idents
            .into_iter()
            .map(|(exported, local)| {
                if exported == local {
                    local
                } else {
                    format!("{}: {local}", JsString(&exported))
                }
            })
            .collect();
        idents.sort();
        let idents = idents.join(",");

        eval_program_js.push_str(&format!(
            "\n{store} = {{...({store} ?? {{}}), {star_reexports}{idents}}};"
        ));
    }

    if entrypoint && has_css {
        if transformer.atomic {
            let css_return_statements = css_variable_identifiers
                .iter()
                .map(|css_var| {
                    let var = &css_var.variable_name;
                    format!("\"{var}\": {var}.css")
                })
                .collect::<Vec<_>>()
                .join(",\n");

            eval_program_js.push_str(&formatdoc!(
                "
                return {{
                {css_return_statements}
                }};
                "
            ));
        } else {
            // ===== NON-ATOMIC MODE =====
            // Keep existing behavior: inline CSS resolution
            let css = css_variable_identifiers
                .iter()
                .map(|css_var| {
                    let classname = &css_var.classname;
                    let var = &css_var.variable_name;

                    if css_var.global {
                        return format!("`${{{var}.css}}\n`");
                    }

                    format!("`.{classname} {{\n${{{var}.css}}\n}}`")
                })
                .collect::<Vec<_>>()
                .join(",\n");

            // joined by `join_css_rules`
            eval_program_js.push_str(&formatdoc!(
                "
                return [\n{css}\n];
                ",
            ));
        }
    }

    if transformer.debug
        && let Some(on_debug_virtual_module) = &transformer.on_debug_virtual_module
    {
        let importer_part = if let Some(importer_filepath) = importer_filepath {
            format!(" ({importer_filepath})")
        } else {
            String::new()
        };
        let mut sorted_idents = referenced_idents
            .iter()
            .map(|ident| format!("{ident:?}"))
            .collect::<Vec<_>>();
        sorted_idents.sort();
        let key = format!(
            "{program_filepath}{importer_part}: {{{}}}",
            sorted_idents.join(", ")
        );

        // a debug hook, its errors mustn't fail the transform
        let _ = on_debug_virtual_module.call2(
            &JsValue::UNDEFINED,
            &JsValue::from_str(&key),
            &JsValue::from_str(&eval_program_js),
        );
    }

    let value_cache_ref = &transformer.value_cache_ref;

    let warn_stray_brace = |css_var: &CssVariableIdentifier| {
        let (row, column) =
            error_mapping::get_pos_from_offset(program_code, css_var.span.start as usize);
        transformer.warn(&TransformWarning::StrayBrace {
            effect: if css_var.global {
                "it can break the rule after it"
            } else if transformer.atomic {
                "it was ignored"
            } else {
                "the styles after it aren't part of the class and the next rule can break"
            },
            filepath: program_filepath.clone(),
            row,
            column,
        });
    };

    // Handle atomic vs non-atomic mode evaluation
    // In atomic mode, only process CSS for entrypoint files
    // Non-entrypoint files are just evaluated for their exports
    if transformer.atomic && entrypoint && has_css {
        // ===== ATOMIC MODE: Process CSS Blocks (Entrypoint Only) =====
        // Wrap eval_program_js in async IIFE to get the CSS blocks

        let eval_program_js = wrap_eval_program(
            &eval_program_js,
            css_file_store_ref,
            value_cache_ref,
            transformer.require_ref.as_deref(),
            import_meta.as_deref(),
        );

        let evaluated = match evaluate(
            transformer.debug,
            &program_filepath,
            &eval_program,
            &eval_program_js,
        )
        .await
        {
            Ok(v) => v,
            Err(err) => return report_error(entries.as_ref(), err),
        };
        cached_exports.commit();

        // Extract CSS blocks from evaluated object
        // the program can only return the object literal appended above
        let obj = evaluated.unchecked_into::<js_sys::Object>();
        let keys = js_sys::Object::keys(&obj);
        let mut css_blocks: HashMap<String, String> = HashMap::new();

        for key_value in keys.iter() {
            if let Some(var_name) = key_value.as_string()
                && let Ok(css_string) = js_sys::Reflect::get(&obj, &JsValue::from_str(&var_name))
                && let Some(css_str) = css_string.as_string()
            {
                css_blocks.insert(var_name, css_str);
            }
        }

        // Parse each CSS block into atomic + non-atomic classes
        let mut variable_to_atomics: HashMap<String, BTreeSet<String>> = HashMap::new();
        let mut atomic_declarations = BTreeSet::new();
        let mut rules = Vec::new();

        for css_var in css_variable_identifiers.iter() {
            if let Some(css_string) = css_blocks.remove(&css_var.variable_name) {
                let css_string = match transformer.resolve_css_urls(&css_string, &program_filepath)
                {
                    Ok(css) => css,
                    Err(err) => return report_error(entries.as_ref(), err),
                };
                let classname = &css_var.classname;

                // Global styles don't need a wrapper selector
                if css_var.global {
                    if css_parser::has_stray_brace_in_rule(
                        &css_string,
                        true,
                        &transformer.css_extension,
                    ) {
                        warn_stray_brace(css_var);
                    }
                    rules.push((
                        css_var,
                        css_parser::close_rule(&css_string, true, &transformer.css_extension),
                    ));
                    continue;
                }

                if css_parser::has_stray_brace(&css_string) {
                    warn_stray_brace(css_var);
                }
                let parse_result = css_parser::parse_css(&css_string);

                let declarations = dedupe_atomic_declarations(parse_result.atomizable);
                if let Some(OrderConflict {
                    property,
                    earlier,
                    narrower,
                }) = order_conflict(&declarations)
                {
                    let start = css_var.span.start as usize;
                    let (row, column) = error_mapping::get_pos_from_offset(program_code, start);
                    let err = TransformError::AtomicOrderError {
                        property,
                        earlier,
                        narrower,
                        filepath: program_filepath.clone(),
                        row,
                        column,
                    };
                    return report_error(entries.as_ref(), err);
                }
                let atomic_classes: BTreeSet<String> = declarations
                    .iter()
                    .filter_map(|decl| add_atomic(decl.as_str(), &transformer.cache_registry))
                    .collect();
                atomic_declarations.extend(
                    declarations
                        .into_iter()
                        .map(|decl| css_parser::trim_css(&decl).to_string()),
                );

                variable_to_atomics.insert(css_var.variable_name.clone(), atomic_classes);

                let rule = if let Some(non_atomizable) = parse_result.non_atomizable {
                    css_parser::hoist_top_level_at_rules(
                        format!(".{classname} {{ {} }}", non_atomizable),
                        &transformer.css_extension,
                    )
                } else {
                    format!(".{classname} {{ /* marker */ }}")
                };
                rules.push((css_var, rule));
            }
        }

        // Generate the atomic module for .style-this.js
        let empty_set = BTreeSet::new();
        // global CSS has no class to reference
        let atomic_module = css_variable_identifiers
            .iter()
            .filter(|css_var| !css_var.global)
            .map(|css_var| {
                let var = &css_var.variable_name;
                let classname = &css_var.classname;

                let atomics = variable_to_atomics
                    .get(&css_var.variable_name)
                    .unwrap_or(&empty_set);

                let mut all_classes: Vec<String> = vec![classname.clone()];
                all_classes.extend(atomics.iter().cloned());
                all_classes.extend(css_var.extra_classes.iter().cloned());

                let class_list = all_classes.join(" ");
                format!("export const {var} = {}", JsString(&class_list))
            })
            .collect::<Vec<_>>()
            .join(";\n");

        // the rules contain all non-atomizable CSS
        let (mut css, rules) = join_css_rules(rules);
        css.truncate(css.trim_end().len());

        transformer.cache_registry.set_file_atomic_declarations(
            &program_filepath,
            evaluation,
            atomic_declarations,
        );

        // Stage 2: Resolve .style-this.js with atomic exports and .css with non-atomizable CSS.
        if let Some(entries) = &entries {
            entries.resolve_css(&css, &rules);
            entries.resolve_atomic(&atomic_module.into());
        }

        return Ok(());
    }

    if transformer.atomic && entrypoint {
        // files with CSS are handled above, the declarations of a previous evaluation are outdated
        transformer.cache_registry.set_file_atomic_declarations(
            &program_filepath,
            evaluation,
            BTreeSet::new(),
        );
    }

    // wrap into promise and hide global symbols
    let eval_program_js = wrap_eval_program(
        &eval_program_js,
        css_file_store_ref,
        value_cache_ref,
        transformer.require_ref.as_deref(),
        import_meta.as_deref(),
    );

    let evaluated = match evaluate(
        transformer.debug,
        &program_filepath,
        &eval_program,
        &eval_program_js,
    )
    .await
    {
        Ok(v) => v,
        Err(err) => return report_error(entries.as_ref(), err),
    };
    cached_exports.commit();

    if let Some(entries) = &entries {
        if has_css {
            // non-atomic entrypoints return the CSS rules of their declarations
            let rules = evaluated.unchecked_into::<js_sys::Array>();
            let rules = rules
                .iter()
                .map(|rule| rule.as_string().unwrap_or_default());
            let rules = css_variable_identifiers
                .iter()
                .zip(rules)
                .map(|(css_var, rule)| {
                    let rule = transformer.resolve_css_urls(&rule, &program_filepath)?;
                    if css_parser::has_stray_brace_in_rule(
                        &rule,
                        css_var.global,
                        &transformer.css_extension,
                    ) {
                        warn_stray_brace(css_var);
                    }
                    let mut rule =
                        css_parser::close_rule(&rule, css_var.global, &transformer.css_extension);
                    if !css_var.global {
                        rule =
                            css_parser::hoist_top_level_at_rules(rule, &transformer.css_extension);
                    }
                    Ok((css_var, rule))
                })
                .collect::<Result<Vec<_>, TransformError>>();
            let (css, rules) = match rules {
                Ok(rules) => join_css_rules(rules),
                Err(err) => return report_error(Some(entries), err),
            };
            entries.resolve_css(&css, &rules);
        } else {
            // entrypoints without any CSS still get their virtual modules requested, resolve them
            // as empty so they don't wait forever
            entries.resolve_all(&"".into());
        }
    }

    Ok(())
}

/// Evaluates the wrapped program, mapping the error locations of the evaluated code to the source.
async fn evaluate(
    debug: bool,
    program_filepath: &str,
    eval_program: &Program<'_>,
    eval_program_js: &str,
) -> Result<JsValue, TransformError> {
    let evaluation_failed = |cause: JsValue| TransformError::EvaluationFailed {
        filepath: program_filepath.to_string(),
        program: debug.then(|| eval_program_js.to_string()),
        cause,
    };

    let promise = js_sys::eval(eval_program_js).map_err(evaluation_failed)?;
    wasm_bindgen_futures::JsFuture::from(js_sys::Promise::from(promise))
        .await
        .map_err(|cause| {
            error_mapping::resolve_err(&cause, program_filepath, eval_program, eval_program_js);
            evaluation_failed(cause)
        })
}

/// Exports added to the value cache before evaluating them, they're only stored at the end of the
/// program. Unless committed after a successful evaluation they're removed again on drop, also when
/// the evaluation is dropped mid-flight (e.g. `try_join_all` of a failing sibling dependency), so
/// the next importer evaluates them again instead of reading the missing values from the store.
struct CachedExports<'a> {
    value_cache: futures::lock::MutexGuard<'a, HashSet<String>>,
    exports: HashSet<String>,
}

impl<'a> CachedExports<'a> {
    fn new(
        mut value_cache: futures::lock::MutexGuard<'a, HashSet<String>>,
        exports: HashSet<String>,
    ) -> Self {
        value_cache.extend(exports.iter().cloned());
        Self {
            value_cache,
            exports,
        }
    }

    fn commit(mut self) {
        self.exports.clear();
    }
}

impl Drop for CachedExports<'_> {
    fn drop(&mut self) {
        self.value_cache
            .retain(|ident| !self.exports.contains(ident));
    }
}

/// Virtual module entries of an entrypoint, captured when its evaluation starts. Edits during the
/// evaluation replace the entries in the stores, the stale result must only resolve the old ones.
struct VirtualModuleEntries {
    css: JsValue,
    css_filepath: String,
    atomic: JsValue,
}

impl VirtualModuleEntries {
    fn capture(transformer: &Transformer, program_filepath: &str) -> Self {
        let get = |store_ref: &str, key: &str| {
            js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str(store_ref))
                .ok()
                .and_then(|store| store.dyn_into::<js_sys::Map>().ok())
                .map(|store| store.get(&JsValue::from_str(key)))
                .unwrap_or(JsValue::UNDEFINED)
        };

        let css_filepath = format!("{program_filepath}.{}", transformer.css_extension);
        Self {
            css: get(&transformer.css_file_store_ref, &css_filepath),
            atomic: get(
                &transformer.atomic_file_store_ref,
                &format!("{program_filepath}.style-this.js"),
            ),
            css_filepath,
        }
    }

    fn resolve(entry: &JsValue, args: &js_sys::Array) {
        if let Ok(resolve) = js_sys::Reflect::get(entry, &JsValue::from_str("resolve"))
            && let Ok(resolve) = resolve.dyn_into::<js_sys::Function>()
        {
            let _ = resolve.apply(entry, args);
        }
    }

    fn resolve_css(&self, css: &str, rules: &[(&CssVariableIdentifier, usize)]) {
        let sourcemap_data = rules
            .iter()
            .map(|(css_var, css_offset)| {
                let data = js_sys::Object::new();
                let set = |key: &str, value: JsValue| {
                    js_sys::Reflect::set(&data, &JsValue::from_str(key), &value).unwrap();
                };
                set("cssOffset", (*css_offset as u32).into());
                set("start", css_var.span.start.into());
                data
            })
            .collect::<js_sys::Array>();

        let args = js_sys::Array::of3(
            &JsValue::from_str(css),
            &sourcemap_data,
            &JsValue::from_str(&self.css_filepath),
        );
        Self::resolve(&self.css, &args);
    }

    fn resolve_atomic(&self, value: &JsValue) {
        Self::resolve(&self.atomic, &js_sys::Array::of1(value));
    }

    fn resolve_all(&self, value: &JsValue) {
        let args = js_sys::Array::of1(value);
        Self::resolve(&self.css, &args);
        Self::resolve(&self.atomic, &args);
    }
}

/// Joins the CSS rules of declarations with newlines, keeping each rule's UTF-8 byte offset in the
/// CSS for its source map.
fn join_css_rules<'a>(
    rules: impl IntoIterator<Item = (&'a CssVariableIdentifier, String)>,
) -> (String, Vec<(&'a CssVariableIdentifier, usize)>) {
    let mut css = String::new();
    let mut offsets = Vec::new();
    for (index, (css_var, rule)) in rules.into_iter().enumerate() {
        if index > 0 {
            css.push('\n');
        }
        offsets.push((css_var, css.len()));
        css.push_str(&rule);
    }
    (css, offsets)
}

/// Entrypoints report errors through their virtual modules, dependencies pass them on to their
/// importer.
fn report_error(
    entries: Option<&VirtualModuleEntries>,
    err: TransformError,
) -> Result<(), TransformError> {
    let Some(entries) = entries else {
        return Err(err);
    };

    entries.resolve_all(&err.into());
    Ok(())
}

/// Resolves the entrypoint's pending virtual modules with `err`, so their waiters don't hang. Only
/// for errors before `evaluate_program` captured the entries, the current entries in the stores
/// belong to this transform then.
pub(crate) fn resolve_virtual_modules_with_error(
    transformer: &Transformer,
    program_filepath: &str,
    err: &TransformError,
) {
    VirtualModuleEntries::capture(transformer, program_filepath).resolve_all(&err.into());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_errors_are_located() {
        for (code, message, position) in [
            // located by V8
            (
                "{\"a\" 1}",
                "Expected ':' after property name in JSON at position 5 (line 1 column 6)",
                (1, 6),
            ),
            (
                "[1,]",
                "Unexpected token ']', \"[1,]\" is not valid JSON",
                (1, 4),
            ),
            (
                "{\n  \"ü😀\": ,\n}",
                "Unexpected token ',', ... is not valid JSON",
                (2, 10),
            ),
            (
                "{\n  \"a\": [tru]\n}",
                "Unexpected token ']', ... is not valid JSON",
                (2, 12),
            ),
            (
                "{\n  \"a\": 1,\n\n",
                "Unexpected end of JSON input",
                (2, 10),
            ),
            ("", "Unexpected end of JSON input", (1, 1)),
            // valid lone surrogate before the error
            (
                "[\"\\ud800\", ,]",
                "Unexpected token ',', ... is not valid JSON",
                (1, 12),
            ),
            // only valid for V8's parser, never happens
            ("{}", "Unexpected token", (1, 1)),
        ] {
            assert_eq!(json_error_position(message, code), position, "{code}");
        }
        // no nesting limit
        let nested = format!("{}\n,", "[".repeat(1000));
        assert_eq!(json_error_position("Unexpected token ','", &nested), (2, 1));
    }
}
