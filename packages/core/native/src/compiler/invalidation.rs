//! Finds out which files are affected when a file changes.
//!
//! Exports are compared statically: an export's value only depends on the part of its program
//! needed to evaluate it (its slice) and the imports that slice reads. Exports are considered
//! changed if their slice or its imports differ, or if one of the imported values changed.

use super::dependency_tracker::STAR_IMPORT;
use super::evaluator::{
    get_import_export_name, get_import_local_name, program_imports, slice_program,
};
use super::transformer::Transformer;
use crate::utils::{
    binding_pattern_get_idents, statement_get_references, transformed_source_type,
    ts_declaration_id,
};
use js_sys::Array;
use oxc_allocator::{Allocator, CloneIn, Vec as ArenaVec};
use oxc_ast::ast::{Expression, Statement};
use oxc_ast::builder::AstBuilder;
use oxc_codegen::Codegen;
use oxc_parser::{ParseOptions, Parser};
use oxc_span::GetSpan;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use wasm_bindgen::prelude::*;

#[derive(Clone, Debug, PartialEq)]
enum ChangedExports {
    All,
    Names(HashSet<String>),
}

impl ChangedExports {
    fn contains(&self, name: &str) -> bool {
        match self {
            Self::All => true,
            Self::Names(names) => names.contains(name),
        }
    }

    fn is_empty(&self) -> bool {
        matches!(self, Self::Names(names) if names.is_empty())
    }

    fn names(&self) -> Option<&HashSet<String>> {
        match self {
            Self::All => None,
            Self::Names(names) => Some(names),
        }
    }

    /// Adds `other`, returns what wasn't contained before
    fn merge(&mut self, other: Self) -> Option<Self> {
        let Self::Names(names) = self else {
            return None;
        };
        let Self::Names(other) = other else {
            *self = Self::All;
            return Some(Self::All);
        };

        let added: HashSet<String> = other
            .into_iter()
            .filter(|name| !names.contains(name))
            .collect();
        if added.is_empty() {
            return None;
        }
        names.extend(added.iter().cloned());
        Some(Self::Names(added))
    }
}

#[derive(Debug, PartialEq)]
struct ExportSlice {
    /// exported name -> local name, all exports for the namespace (`STAR_IMPORT`)
    exports: BTreeMap<String, String>,
    code: String,
    /// (module id, imported name)
    imports: BTreeSet<(String, String)>,
}

/// Slices the given exports out of `code`, exports that can't be sliced are missing.
///
/// The program is sliced once for all exports, the slice of an export is the part of it the
/// export depends on.
fn slice_exports(
    transformer: &Transformer,
    filepath: &str,
    code: &str,
    exports: &HashSet<String>,
) -> HashMap<String, ExportSlice> {
    let Some(source_type) = transformed_source_type(filepath) else {
        return HashMap::new();
    };

    let allocator = Allocator::default();
    let ast_builder = AstBuilder::new(&allocator);
    let parsed = Parser::new(&allocator, code, source_type)
        .with_options(ParseOptions {
            parse_regular_expression: true,
            ..ParseOptions::default()
        })
        .parse();
    if parsed.fatal_error || parsed.diagnostics.has_errors() {
        return HashMap::new();
    }

    let mut program = parsed.program;
    let Ok(slice) = slice_program(
        &ast_builder,
        transformer,
        false,
        &transformer.cwd,
        filepath,
        code,
        &mut program,
        exports.clone(),
        &HashSet::new(),
    ) else {
        return HashMap::new();
    };

    // same as the imports `evaluate_dependencies` evaluates, local name -> (module id, imported)
    let mut imports: Vec<(&str, (String, String))> = vec![];
    for import in program_imports(&program, &ast_builder) {
        let Some(specifiers) = &import.specifiers else {
            continue;
        };
        for specifier in specifiers {
            let imported = get_import_export_name(specifier).unwrap_or(STAR_IMPORT);
            imports.push((
                get_import_local_name(specifier),
                (
                    import.source.value.display().to_string(),
                    imported.to_string(),
                ),
            ));
        }
    }

    let mut slice_program = slice.tmp_program;
    let statements = std::mem::replace(&mut slice_program.body, ArenaVec::new_in(&ast_builder));
    let dependencies = SliceDependencies::new(&statements);

    exports
        .iter()
        .filter_map(|export| {
            // the namespace consists of all exports, including the ones of `export * from`
            let exports: BTreeMap<String, String> = if export == STAR_IMPORT {
                slice
                    .exported_idents
                    .iter()
                    .map(|(exported, local)| (exported.clone(), local.clone()))
                    .collect()
            } else {
                let local = slice.exported_idents.get(export)?;
                BTreeMap::from([(export.clone(), local.clone())])
            };

            let (kept, references) = dependencies.resolve(exports.values().cloned().collect());

            let imports = imports
                .iter()
                .filter(|(local, _)| references.contains(*local))
                .map(|(_, import)| import.clone())
                .collect();

            // the evaluated program places shared statements by their users, which include the
            // other exports, the source order only depends on the export itself
            let mut kept: Vec<usize> = kept.into_iter().collect();
            kept.sort_by_key(|&idx| statements[idx].span().start);

            slice_program.body = ArenaVec::from_iter_in(
                kept.into_iter()
                    .map(|idx| statements[idx].clone_in(&allocator)),
                &ast_builder,
            );

            Some((
                export.clone(),
                ExportSlice {
                    exports,
                    code: Codegen::new().build(&slice_program).code,
                    imports,
                },
            ))
        })
        .collect()
}

/// Which top level statements of a slice the locals depend on.
///
/// The visitor only adds referenced declarations to slices, but always adds all CSS of the program
/// since entrypoints need it.
struct SliceDependencies {
    references: Vec<Vec<String>>,
    /// statements that don't declare anything, they might have side effects
    undeclaring: Vec<usize>,
    /// name -> statements declaring it
    declarations: HashMap<String, Vec<usize>>,
}

impl SliceDependencies {
    fn new(statements: &[Statement]) -> Self {
        let mut undeclaring = vec![];
        let mut declarations: HashMap<String, Vec<usize>> = HashMap::new();
        for (idx, stmt) in statements.iter().enumerate() {
            match statement_declared_names(stmt) {
                Some(names) => {
                    for name in names {
                        declarations.entry(name).or_default().push(idx);
                    }
                }
                None => undeclaring.push(idx),
            }
        }

        Self {
            references: statements.iter().map(statement_get_references).collect(),
            undeclaring,
            declarations,
        }
    }

    /// Statements `locals` depend on, and the identifiers they reference.
    fn resolve(&self, locals: HashSet<String>) -> (BTreeSet<usize>, HashSet<String>) {
        let mut kept: BTreeSet<usize> = self.undeclaring.iter().copied().collect();
        let mut references = locals;
        for &idx in &self.undeclaring {
            references.extend(self.references[idx].iter().cloned());
        }

        let mut pending: Vec<String> = references.iter().cloned().collect();
        while let Some(name) = pending.pop() {
            for &idx in self.declarations.get(&name).into_iter().flatten() {
                if !kept.insert(idx) {
                    continue;
                }
                for reference in &self.references[idx] {
                    if references.insert(reference.clone()) {
                        pending.push(reference.clone());
                    }
                }
            }
        }

        (kept, references)
    }
}

/// Names a slice statement declares, assignments to members (e.g. `x.css = ...`) count as
/// declaring the object
fn statement_declared_names(stmt: &Statement) -> Option<HashSet<String>> {
    match stmt {
        Statement::VariableDeclaration(declaration) => Some(
            declaration
                .declarations
                .iter()
                .flat_map(|declarator| binding_pattern_get_idents(&declarator.id))
                .collect(),
        ),
        Statement::FunctionDeclaration(function) => {
            Some(HashSet::from([function.id.as_ref()?.name.to_string()]))
        }
        Statement::ClassDeclaration(class) => {
            Some(HashSet::from([class.id.as_ref()?.name.to_string()]))
        }
        Statement::ExpressionStatement(statement) => {
            let Expression::AssignmentExpression(assignment) = &statement.expression else {
                return None;
            };
            let object = assignment.left.as_member_expression()?.object();
            let Expression::Identifier(object) = object.without_parentheses() else {
                return None;
            };
            Some(HashSet::from([object.name.to_string()]))
        }
        stmt => stmt
            .as_declaration()
            .and_then(ts_declaration_id)
            .map(|id| HashSet::from([id.name.to_string()])),
    }
}

/// Tracked exports of a file with their slices, `None` if unknown.
type ImporterSlices = Option<(HashSet<String>, HashMap<String, ExportSlice>)>;

#[wasm_bindgen]
impl Transformer {
    /// Updates the cached values after `filepath` changed to `code` (`None` if deleted).
    ///
    /// Returns the other files whose CSS is affected: importers of the changed exports, importers
    /// of their exports that depend on those, and so on.
    pub fn invalidate_file(&self, filepath: &str, code: Option<String>) -> Array {
        let old_code = self
            .cache_registry
            .update_module_code(filepath, code.clone());
        let changed = match (old_code, &code) {
            (Some(old_code), Some(code)) => self.changed_exports(filepath, &old_code, code),
            _ => ChangedExports::All,
        };
        // deleted files don't import anything
        if code.is_none() {
            self.cache_registry
                .retain_file_imports(filepath, &HashSet::new());
        }

        let tracker = self.cache_registry.dependency_tracker();
        let mut importer_slices = HashMap::new();
        let mut propagated = HashMap::from([(filepath.to_string(), changed.clone())]);
        let mut queue = vec![(filepath.to_string(), changed)];
        let mut affected = BTreeSet::new();

        while let Some((file, changed)) = queue.pop() {
            self.cache_registry.clear_values(&file, changed.names());

            let importers = match &changed {
                ChangedExports::All => tracker.borrow().get_all_importers(&file),
                ChangedExports::Names(names) => tracker
                    .borrow()
                    .get_importers_of_changed_exports(&file, names),
            };

            for importer in importers {
                let importer_changed =
                    self.changed_importer_exports(&importer, &file, &changed, &mut importer_slices);

                let added = propagated
                    .entry(importer.clone())
                    .or_insert_with(|| ChangedExports::Names(HashSet::new()))
                    .merge(importer_changed);
                if let Some(added) = added
                    && !added.is_empty()
                {
                    queue.push((importer.clone(), added));
                }

                affected.insert(importer);
            }
        }

        affected.remove(filepath);
        affected
            .iter()
            .map(|file| JsValue::from_str(file))
            .collect()
    }

    /// Files whose cached values the CSS of `filepath` was evaluated from, for bundlers that don't
    /// report changed files to check them with `invalidate_file`. Modules with a query are left
    /// out, they're generated from their source file, which is included.
    pub fn get_evaluated_dependencies(&self, filepath: &str) -> Array {
        let dependencies = self
            .cache_registry
            .dependency_tracker()
            .borrow()
            .get_transitive_dependencies(filepath);

        dependencies
            .into_iter()
            .filter(|file| !file.contains('?') && self.cache_registry.has_module_code(file))
            .collect::<BTreeSet<_>>()
            .iter()
            .map(|file| JsValue::from_str(file))
            .collect()
    }
}

impl Transformer {
    /// Exports of a file that are cached or imported by other files, `None` if unknown
    fn tracked_exports(&self, filepath: &str) -> Option<HashSet<String>> {
        let mut exports = self.cache_registry.cached_values(filepath)?;
        exports.extend(
            self.cache_registry
                .dependency_tracker()
                .borrow()
                .get_imported_names(filepath),
        );
        Some(exports)
    }

    fn changed_exports(&self, filepath: &str, old_code: &str, code: &str) -> ChangedExports {
        if old_code == code {
            return ChangedExports::Names(HashSet::new());
        }
        let Some(exports) = self.tracked_exports(filepath) else {
            return ChangedExports::All;
        };

        let old_slices = slice_exports(self, filepath, old_code, &exports);
        let slices = slice_exports(self, filepath, code, &exports);

        ChangedExports::Names(
            exports
                .iter()
                .filter(
                    |export| match (old_slices.get(*export), slices.get(*export)) {
                        (Some(old_slice), Some(slice)) => old_slice != slice,
                        _ => true,
                    },
                )
                .cloned()
                .collect(),
        )
    }

    /// Exports of `importer` that depend on the changed exports of `source`
    fn changed_importer_exports(
        &self,
        importer: &str,
        source: &str,
        source_changed: &ChangedExports,
        importer_slices: &mut HashMap<String, ImporterSlices>,
    ) -> ChangedExports {
        let slices = importer_slices
            .entry(importer.to_string())
            .or_insert_with(|| {
                let exports = self.tracked_exports(importer)?;
                if exports.is_empty() {
                    return Some((exports, HashMap::new()));
                }
                let code = self.cache_registry.module_code(importer)?;
                let slices = slice_exports(self, importer, &code, &exports);
                Some((exports, slices))
            });
        let Some((exports, slices)) = slices else {
            return ChangedExports::All;
        };

        let tracker = self.cache_registry.dependency_tracker();
        let tracker = tracker.borrow();

        ChangedExports::Names(
            exports
                .iter()
                .filter(|export| {
                    let Some(slice) = slices.get(*export) else {
                        return true;
                    };
                    slice.imports.iter().any(|(module_id, name)| {
                        (name == STAR_IMPORT || source_changed.contains(name))
                            && tracker.resolve(importer, module_id).as_deref() == Some(source)
                    })
                })
                .cloned()
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxc_span::SourceType;

    fn prune(code: &str, export: &str) -> (String, BTreeSet<String>) {
        let allocator = Allocator::default();
        let mut program = Parser::new(&allocator, code, SourceType::mjs())
            .parse()
            .program;
        let (kept, references) =
            SliceDependencies::new(&program.body).resolve(HashSet::from([export.to_string()]));
        let mut idx = 0..;
        program.body.retain(|_| kept.contains(&idx.next().unwrap()));
        (
            Codegen::new().build(&program).code,
            references.into_iter().collect(),
        )
    }

    fn names(names: &[&str]) -> HashSet<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn slice_dependencies_keep_dependencies_of_the_export() {
        let (code, references) = prune(
            "
            let base = 1;
            let size = base * scale;
            function unrelated() { return other; }
            let style = new String('style');
            style.css = `width: ${size}`;
            let other_style = new String('other');
            other_style.css = `color: ${color}`;
            let { a, b } = destructured;
            let derived = style + a;
            ",
            "derived",
        );

        assert_eq!(
            code,
            "let base = 1;\nlet size = base * scale;\nlet style = new String(\"style\");\nstyle.css = `width: ${size}`;\nlet { a, b } = destructured;\nlet derived = style + a;\n"
        );
        assert_eq!(
            references,
            [
                "String",
                "a",
                "base",
                "derived",
                "destructured",
                "scale",
                "size",
                "style"
            ]
            .map(String::from)
            .into()
        );
    }

    #[test]
    fn slice_dependencies_follow_function_bodies_and_keep_side_effects() {
        let (code, references) = prune(
            "
            let palette = { primary: 'red' };
            let unused = 1;
            function color(name) { let local = palette; return local[name] + suffix; }
            register(unused);
            ",
            "color",
        );

        assert!(code.contains("let palette"));
        assert!(code.contains("function color"));
        // statements without declarations might have side effects
        assert!(code.contains("register(unused)"));
        assert!(code.contains("let unused"));
        assert!(references.contains("suffix"));
        assert!(!references.contains("local") && !references.contains("name"));
    }

    #[test]
    fn changed_exports_merge_returns_added_names() {
        let mut changed = ChangedExports::Names(names(&["a"]));
        assert_eq!(changed.merge(ChangedExports::Names(names(&["a"]))), None);
        assert_eq!(
            changed.merge(ChangedExports::Names(names(&["a", "b"]))),
            Some(ChangedExports::Names(names(&["b"])))
        );
        assert_eq!(changed, ChangedExports::Names(names(&["a", "b"])));

        assert_eq!(
            changed.merge(ChangedExports::All),
            Some(ChangedExports::All)
        );
        assert_eq!(changed, ChangedExports::All);
        assert_eq!(changed.merge(ChangedExports::Names(names(&["c"]))), None);
        assert_eq!(changed.merge(ChangedExports::All), None);
    }
}
