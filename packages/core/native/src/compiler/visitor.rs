use super::atomic::ATOMIC_CLASSES_IDENT;
use super::dependency_tracker::{DEFAULT_EXPORT, STAR_IMPORT};
use super::error::{TransformError, TransformWarning};
use super::types::{CssVariableIdentifier, VirtualProgramInsert};
use crate::ast;
use crate::error_mapping::get_pos_from_offset;
use crate::library_references::{LibraryExport, LibraryReferences};
use crate::styled_component_transformer::{CSS_TAG_LOCAL_NAME, ClassDisplayNames};
use crate::utils::{
    self, binding_pattern_get_idents, declared_values, program_declared_values,
    replace_in_class_body_using_spans, replace_in_class_using_identifiers,
    replace_in_declaration_using_identifiers, replace_in_declaration_using_spans,
    replace_in_expression_using_identifiers, replace_in_expression_using_spans,
    replace_in_function_using_identifiers, replace_in_function_using_spans,
    replace_in_variable_declarator_using_identifiers, replace_in_variable_declarator_using_spans,
};
use crate::{LIBRARY_CORE_IMPORT_NAME, PREFIX};
use oxc_allocator::{Allocator, ArenaBox, ArenaVec, CloneIn, TakeIn};
use oxc_ast::ast::{
    Argument, AssignmentOperator, AssignmentTargetPropertyIdentifier, BindingIdentifier,
    BindingPattern, ChainElement, ClassType, Declaration, ExportDeclaration,
    ExportDefaultDeclaration, ExportDefaultDeclarationKind, ExportFromDeclaration,
    ExportNamedDeclaration, Expression, ForStatementInit, ForStatementLeft, Ident, IdentifierName,
    ImportDeclarationSpecifier, LogicalOperator, MemberExpression, ObjectProperty,
    ObjectPropertyKind, Program, SimpleAssignmentTarget, Statement, Str, TSModuleReference,
    TSTypeName, TaggedTemplateExpression, TemplateElement, TemplateElementValue,
    VariableDeclaration, VariableDeclarationKind, VariableDeclarator,
};
use oxc_ast::builder::AstBuilder;
use oxc_ast_visit::VisitMut;
use oxc_semantic::ScopeFlags;
use oxc_span::{GetSpan, Span};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

pub struct VisitorTransformer<'a, 'alloc> {
    ast_builder: &'a AstBuilder<'alloc>,
    allocator: &'alloc Allocator,
    cwd: &'a str,
    program_filepath: &'a str,
    program_code: &'a str,
    value_cache: &'a HashSet<String>,
    /// top level values whose export is cached, local name -> exported name
    cached_locals: HashMap<String, String>,
    /// top level names declared more than once, e.g. a function merged with a namespace
    redeclared_locals: HashSet<String>,

    library_references: &'a LibraryReferences,
    class_display_names: ClassDisplayNames,

    store: String,
    referenced_idents: Vec<HashSet<String>>,
    css_variable_identifiers: Vec<CssVariableIdentifier>,
    style_variable_identifiers: HashSet<String>,
    /// exported name -> local name
    exported_idents: HashMap<String, String>,
    scope_depth: u32,
    scope_flags: Vec<ScopeFlags>,
    /// kind of the declaration whose declarators are being visited
    declaration_kind: VariableDeclarationKind,
    /// original names of the included function declarations with an alias, by alias
    function_names: BTreeMap<String, (Span, String)>,
    /// name of the variable whose initializer is being visited
    variable_name: Option<String>,
    /// class name for the `css` templates in the object property being visited, see
    /// `utils::object_property_style_name`
    property_style_name: Option<String>,

    scan_pass: bool,
    /// depth of the scope whose statements are being scanned
    scan_depth: usize,
    aliases: Vec<HashMap<String, Option<String>>>,
    dynamic_variable_names: Vec<HashSet<String>>,
    /// per scope, the offsets of the initializers and assignments of its variables, see
    /// `track_assignment`
    assignments: Vec<HashMap<String, Vec<u32>>>,
    namespace_imports: HashMap<String, (String, HashSet<String>)>,
    unique_number_counter: u32,
    css_unique_number_counter: u32,
    /// separate from `unique_number_counter`, the anonymous `css` class names can't depend on
    /// what's included or aliased
    anonymous_number_counter: u32,

    replacements: utils::Replacements<'alloc>,

    random: utils::SeededRandom,
    tmp_program: Program<'alloc>,
    tmp_program_statement_buffer: Vec<Vec<Statement<'alloc>>>,
    /// per statement list being visited, with the depth of its scope
    pending_declarations: Vec<(usize, Vec<PendingDeclaration<'alloc>>)>,

    atomic: bool,

    pub error: Option<TransformError>,
    pub warnings: Vec<TransformWarning>,
}

/// A declaration that wasn't referenced when it was visited. Statements are visited bottom-up, so
/// a declaration above it can still reference it, e.g. `function f() { return size; }
/// const size = 4;`.
struct PendingDeclaration<'alloc> {
    declaration: VirtualProgramInsert<'alloc>,
    right_references: Vec<String>,
    /// statements hoisted out of it, they move with it
    inner: Vec<Statement<'alloc>>,
}

impl<'a, 'alloc> VisitorTransformer<'a, 'alloc> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        ast_builder: &'a AstBuilder<'alloc>,
        allocator: &'alloc Allocator,
        store: &str,
        referenced_idents: HashSet<String>,
        cwd: &'a str,
        program_filepath: &'a str,
        program_code: &'a str,
        value_cache: &'a HashSet<String>,
        library_references: &'a LibraryReferences,
        class_display_names: ClassDisplayNames,
        atomic: bool,
    ) -> Self {
        Self {
            ast_builder,
            allocator,
            cwd,
            program_filepath,
            program_code,
            value_cache,
            cached_locals: Default::default(),
            redeclared_locals: Default::default(),

            library_references,
            class_display_names,

            store: store.to_string(),
            referenced_idents: vec![referenced_idents],
            css_variable_identifiers: Default::default(),
            style_variable_identifiers: Default::default(),
            exported_idents: Default::default(),
            scope_depth: 0,
            scope_flags: Default::default(),
            declaration_kind: VariableDeclarationKind::Let,
            function_names: Default::default(),
            variable_name: None,
            property_style_name: None,

            replacements: Default::default(),

            scan_pass: false,
            scan_depth: 0,
            aliases: Default::default(),
            dynamic_variable_names: Default::default(),
            assignments: Default::default(),
            namespace_imports: Default::default(),
            unique_number_counter: 0,
            css_unique_number_counter: 0,
            anonymous_number_counter: 0,

            random: Default::default(),
            tmp_program: utils::build_new_ast(allocator).program,
            tmp_program_statement_buffer: Default::default(),
            pending_declarations: Default::default(),

            atomic,

            error: None,
            warnings: Default::default(),
        }
    }

    /// The imports of `css`, `style` and `extraClass` aren't available in the evaluated program, their
    /// templates and calls are compiled away. What's left of them is used as a value, e.g.
    /// `const tag = css`, and throws once it's evaluated.
    pub fn replace_tag_values(&mut self) {
        TagValueReplacer {
            ast_builder: self.ast_builder,
            library_references: self.library_references,
            program_code: self.program_code,
        }
        .visit_program(&mut self.tmp_program);
    }

    #[allow(clippy::type_complexity)]
    pub fn finish(
        mut self,
    ) -> (
        Vec<CssVariableIdentifier>,
        HashSet<String>,
        HashMap<String, HashSet<String>>,
        HashMap<String, String>,
        Program<'alloc>,
    ) {
        let mut referenced_idents = self.referenced_idents.into_iter().next().unwrap();
        let mut namespace_imports_by_module: HashMap<String, HashSet<String>> = HashMap::new();
        for (namespace, (module_id, remote_referenced_idents)) in self.namespace_imports {
            // only used for our compiled away exports, e.g. `ns.css`, the copied declarations
            // still reference it, see the named imports skipped by the evaluator
            if remote_referenced_idents.is_empty() && module_id == LIBRARY_CORE_IMPORT_NAME {
                referenced_idents.remove(&namespace);
            }
            namespace_imports_by_module
                .entry(module_id)
                .or_default()
                .extend(remote_referenced_idents);
        }

        // function declarations are hoisted, so their `.name` is right before anything reads it. They
        // can't be named like the other functions, as variables they'd no longer be hoisted
        let ast_builder = self.ast_builder;
        self.tmp_program.body.splice(
            0..0,
            self.function_names.iter().map(|(alias, (span, name))| {
                ast::build_function_name_definition(ast_builder, *span, alias, name)
            }),
        );

        // since we collected variable names buttom-up we reverse
        self.css_variable_identifiers.reverse();

        (
            self.css_variable_identifiers,
            referenced_idents,
            namespace_imports_by_module,
            self.exported_idents,
            self.tmp_program,
        )
    }
}

impl<'a, 'alloc> VisitorTransformer<'a, 'alloc> {
    fn visit_function_declaration(
        &mut self,
        it: &mut oxc_ast::ast::Function<'alloc>,
        flags: oxc_semantic::ScopeFlags,
    ) {
        let pos = self.tmp_program_statement_buffer.last().unwrap().len();

        oxc_ast_visit::walk_mut::walk_function(self, it, flags);

        // after the walk hoisted the CSS inside, the copy points to it
        let right_references = utils::function_get_references(it, &self.replacements);
        self.include_or_defer_declaration(
            VirtualProgramInsert::FunctionDeclaration(it.clone_in(self.allocator)),
            right_references,
            pos,
        );
    }

    fn visit_class_declaration(&mut self, it: &mut oxc_ast::ast::Class<'alloc>) {
        let pos = self.tmp_program_statement_buffer.last().unwrap().len();

        oxc_ast_visit::walk_mut::walk_class(self, it);

        // after the walk hoisted the CSS inside, the copy points to it
        let right_references = utils::class_get_references(it, &self.replacements);
        self.include_or_defer_declaration(
            VirtualProgramInsert::ClassDeclaration(it.clone_in(self.allocator)),
            right_references,
            pos,
        );
    }

    /// The name of a function or class expression is only declared inside it, like a local of a
    /// scope around it, e.g. `const f = function fib() { return css\`${fib.length}\`; }`. The CSS
    /// using it is hoisted out, so it's declared as a variable holding the expression.
    fn visit_named_expression(
        &mut self,
        name: &str,
        walk: impl FnOnce(&mut Self) -> Expression<'alloc>,
    ) {
        self.enter_scope(ScopeFlags::empty(), &Default::default());
        let alias = format!("{PREFIX}_var_{name}_{}", self.unique_number());
        self.aliases
            .last_mut()
            .unwrap()
            .insert(name.to_string(), Some(alias));

        let expression = walk(self);

        if self.is_variable_referenced(name) {
            // after the walk hoisted the CSS inside, the copy points to it
            let right_references =
                utils::expression_get_references(&expression, &self.replacements);
            let span = expression.span();
            let declarator =
                ast::build_variable_declarator(self.ast_builder, span, name, expression);
            self.include_declaration(
                VirtualProgramInsert::VariableDeclarator(
                    declarator,
                    VariableDeclarationKind::Const,
                ),
                right_references,
                0,
            );
        }
        self.leave_scope();
    }

    /// See `VirtualProgramInsert::TSDeclaration`.
    fn visit_ts_declaration(&mut self, it: &mut Statement<'alloc>) {
        let pos = self.tmp_program_statement_buffer.last().unwrap().len();

        oxc_ast_visit::walk_mut::walk_statement(self, it);

        let declaration = it.as_declaration().unwrap();
        // after the walk hoisted the CSS inside, the copy points to it
        let right_references = utils::declaration_get_references(declaration, &self.replacements);
        let declaration = declaration.clone_in(self.allocator);
        self.include_or_defer_declaration(
            VirtualProgramInsert::TSDeclaration(declaration),
            right_references,
            pos,
        );
    }

    /// Visits the default export as a variable declaration of the default export sentinel.
    fn visit_default_export_expression(&mut self, span: Span, expression: Expression<'alloc>) {
        let variable_declarator =
            ast::build_variable_declarator(self.ast_builder, span, DEFAULT_EXPORT, expression);

        let mut statement = Statement::new_variable_declaration(
            span,
            VariableDeclarationKind::Let,
            [variable_declarator],
            false,
            self.ast_builder,
        );
        self.visit_statement(&mut statement);
    }

    fn include_or_defer_declaration(
        &mut self,
        declaration: VirtualProgramInsert<'alloc>,
        right_references: Vec<String>,
        pos: usize,
    ) {
        let Some(names) = declaration.name() else {
            return;
        };

        // a `var` in a nested block can be referenced anywhere in the function
        let depth = match &declaration {
            VirtualProgramInsert::VariableDeclarator(_, kind) => self.declaration_depth(*kind),
            _ => self.current_depth(),
        };

        if names.iter().any(|name| self.is_variable_referenced(name)) {
            self.include_declaration(declaration, right_references, pos);
        } else if let Some((_, pending)) = self
            .pending_declarations
            .iter_mut()
            .rfind(|(pending_depth, _)| *pending_depth == depth)
        {
            pending.push(PendingDeclaration {
                declaration,
                right_references,
                inner: self
                    .tmp_program_statement_buffer
                    .last_mut()
                    .unwrap()
                    .drain(pos..)
                    .collect(),
            });
        }
    }

    /// Includes the pending declarations that got referenced, including the ones they reference.
    ///
    /// They can't keep their position, the `css` templates inside functions are evaluated where
    /// the function is, e.g. `function f() { return css\`${size}\`; } const size = 4;`. So each
    /// one is inserted right above the first statement using it, or calling a function using it
    /// (function declarations are hoisted). The statements hoisted out of it and the ones below
    /// that point it depends on move up with it, e.g. `const size = base * 2;` with `base`
    /// declared below `f`. The ones only used by exports or other pending declarations go to the
    /// bottom, the latter pull them up once included.
    fn include_pending_declarations(&mut self) {
        let (_, mut pending) = self.pending_declarations.pop().unwrap();
        let mut included = vec![];
        while let Some(idx) = pending.iter().position(|declaration| {
            declaration
                .declaration
                .name()
                .unwrap()
                .iter()
                .any(|name| self.is_variable_referenced(name))
        }) {
            let declaration = pending.swap_remove(idx);
            for ident in &declaration.right_references {
                self.reference_variable(ident.clone());
            }
            included.push(declaration);
        }

        // e.g. the CSS of unused functions, the bottom is after anything they could use
        let buffer = self.tmp_program_statement_buffer.last_mut().unwrap();
        for declaration in pending {
            buffer.splice(0..0, declaration.inner);
        }

        for PendingDeclaration {
            declaration,
            right_references,
            inner,
        } in included
        {
            let buffer = self.tmp_program_statement_buffer.last_mut().unwrap();
            let len = buffer.len();
            buffer.extend(inner);
            let len = self.include_declaration(declaration, right_references, len);
            if self.error.is_some() {
                return;
            }

            let buffer = self.tmp_program_statement_buffer.last_mut().unwrap();
            let mut statements: Vec<_> = buffer.drain(len..).collect();
            let mut names = program_declared_values(&statements);
            let references: Vec<_> = buffer.iter().map(utils::statement_get_references).collect();
            let uses = |idx: usize, names: &HashSet<String>| {
                references[idx].iter().any(|name| names.contains(name))
            };
            // function declarations are hoisted, they use it where they're called
            loop {
                let len = names.len();
                for (idx, statement) in buffer.iter().enumerate() {
                    if let Statement::FunctionDeclaration(function) = statement
                        && uses(idx, &names)
                    {
                        names.extend(function.id.as_ref().map(|id| id.name.to_string()));
                    }
                }
                if names.len() == len {
                    break;
                }
            }
            // the buffer is bottom-up
            let Some(user) = (0..buffer.len()).rev().find(|&idx| {
                !matches!(buffer[idx], Statement::FunctionDeclaration(_)) && uses(idx, &names)
            }) else {
                buffer.splice(0..0, statements);
                continue;
            };

            let below: Vec<_> = buffer.drain(..user).collect();
            let dependencies = statement_dependencies(&below, &statements);
            let (dependencies, below): (Vec<_>, Vec<_>) = below
                .into_iter()
                .enumerate()
                .partition(|(idx, _)| dependencies.contains(idx));
            statements.extend(dependencies.into_iter().map(|(_, statement)| statement));
            buffer.splice(1..1, statements);
            buffer.splice(0..0, below.into_iter().map(|(_, statement)| statement));
        }
    }

    /// The statements hoisted out of the declaration while walking it are above `pos`, the ones
    /// using the declaration go below it instead, e.g. `class A { static f() { const y = A.x;
    /// return css\`${y}\`; } }`. The ones using statements below move those up with them, e.g.
    /// `const m = () => css\`${gap}\`; const gap = 2;`. Returns the new `pos`.
    fn include_declaration(
        &mut self,
        declaration: VirtualProgramInsert<'alloc>,
        right_references: Vec<String>,
        pos: usize,
    ) -> usize {
        let inner: Vec<_> = self
            .tmp_program_statement_buffer
            .last_mut()
            .unwrap()
            .drain(pos..)
            .collect();

        self.insert_declaration(declaration, right_references, pos);

        let buffer = self.tmp_program_statement_buffer.last_mut().unwrap();
        let mut names = program_declared_values(&buffer[pos..]);
        let references: Vec<_> = inner.iter().map(utils::statement_get_references).collect();
        let mut dependent = vec![false; inner.len()];
        while let Some(idx) = (0..inner.len())
            .find(|&idx| !dependent[idx] && references[idx].iter().any(|name| names.contains(name)))
        {
            dependent[idx] = true;
            names.extend(program_declared_values(std::slice::from_ref(&inner[idx])));
        }

        let (dependents, independents): (Vec<_>, Vec<_>) = inner
            .into_iter()
            .zip(dependent)
            .partition(|(_, dependent)| *dependent);
        buffer.splice(
            pos..pos,
            dependents.into_iter().map(|(statement, _)| statement),
        );
        let independents: Vec<_> = independents
            .into_iter()
            .map(|(statement, _)| statement)
            .collect();
        if independents.is_empty() {
            return pos;
        }

        // function declarations are hoisted
        let dependencies: HashSet<_> = statement_dependencies(&buffer[..pos], &independents)
            .into_iter()
            .filter(|&idx| !matches!(buffer[idx], Statement::FunctionDeclaration(_)))
            .collect();
        if dependencies.is_empty() {
            buffer.extend(independents);
            return pos;
        }
        let (dependencies, below): (Vec<_>, Vec<_>) = buffer
            .drain(..pos)
            .enumerate()
            .partition(|(idx, _)| dependencies.contains(idx));
        let pos = below.len();
        buffer.splice(0..0, below.into_iter().map(|(_, statement)| statement));
        // the buffer is bottom-up
        buffer.extend(independents);
        buffer.extend(dependencies.into_iter().map(|(_, statement)| statement));
        pos
    }

    fn insert_declaration(
        &mut self,
        declaration: VirtualProgramInsert<'alloc>,
        right_references: Vec<String>,
        pos: usize,
    ) {
        let span = declaration.span();
        let is_class = matches!(declaration, VirtualProgramInsert::ClassDeclaration(_));
        // the copies in the enclosing declarations point to the included one instead of
        // evaluating to a different object, functions keep theirs, they're hoisted
        let mut pointed_to_name = None;
        let declaration = match declaration {
            VirtualProgramInsert::FunctionDeclaration(mut function) => {
                if let Some(body) = &mut function.body {
                    if self.check_dynamic_variable_access(&right_references, body.span().start) {
                        return;
                    }

                    for ident in right_references {
                        self.reference_variable(ident);
                    }
                }

                if let Some(id) = &function.id
                    && function.body.is_some()
                {
                    if let Some(alias) = self.get_alias(&id.name).map(str::to_string) {
                        self.function_names
                            .insert(alias, (function.span, id.name.to_string()));
                    // a cached one is a variable, it's named already
                    } else if id.name == DEFAULT_EXPORT
                        && !self.cached_locals.contains_key(DEFAULT_EXPORT)
                    {
                        self.function_names.insert(
                            DEFAULT_EXPORT.to_string(),
                            (function.span, "default".to_string()),
                        );
                    }
                }

                replace_in_function_using_spans(
                    self.ast_builder,
                    &mut function,
                    &self.replacements,
                );
                replace_in_function_using_identifiers(self.ast_builder, &mut function, &|name| {
                    self.get_alias(name).map(|v| v.to_string())
                });

                VirtualProgramInsert::FunctionDeclaration(function)
            }
            VirtualProgramInsert::ClassDeclaration(mut class) => {
                let span = class.span;
                if self.check_dynamic_variable_access(&right_references, class.body.span.start) {
                    return;
                }

                for ident in right_references {
                    self.reference_variable(ident);
                }

                pointed_to_name = class.id.as_ref().map(|id| id.name.to_string());
                let alias = pointed_to_name
                    .as_deref()
                    .and_then(|name| self.get_alias(name))
                    .map(str::to_string);
                if alias.is_some() {
                    // keeps its name as an expression, it's the `.name` of the class
                    class.r#type = ClassType::ClassExpression;
                }
                replace_in_class_body_using_spans(
                    self.ast_builder,
                    &mut class.body,
                    &self.replacements,
                );

                replace_in_class_using_identifiers(self.ast_builder, &mut class, &|name| {
                    self.get_alias(name).map(|v| v.to_string())
                });

                match alias {
                    // anonymous default export
                    None if pointed_to_name.as_deref() == Some(DEFAULT_EXPORT) => {
                        class.id = None;
                        class.r#type = ClassType::ClassExpression;
                        VirtualProgramInsert::VariableDeclarator(
                            ast::build_variable_declarator(
                                self.ast_builder,
                                span,
                                DEFAULT_EXPORT,
                                ast::build_named_expression(
                                    self.ast_builder,
                                    "default",
                                    Expression::ClassExpression(ArenaBox::new_in(
                                        class,
                                        self.ast_builder,
                                    )),
                                ),
                            ),
                            VariableDeclarationKind::Let,
                        )
                    }
                    Some(alias) => VirtualProgramInsert::VariableDeclarator(
                        ast::build_variable_declarator(
                            self.ast_builder,
                            span,
                            &alias,
                            Expression::ClassExpression(ArenaBox::new_in(class, self.ast_builder)),
                        ),
                        VariableDeclarationKind::Let,
                    ),
                    None => VirtualProgramInsert::ClassDeclaration(class),
                }
            }
            VirtualProgramInsert::TSDeclaration(mut declaration) => {
                if self.check_dynamic_variable_access(&right_references, declaration.span().start) {
                    return;
                }
                // CommonJS, its module isn't evaluated as a dependency
                if let Declaration::TSImportEqualsDeclaration(import) = &declaration
                    && let TSModuleReference::ExternalModuleReference(module) =
                        &import.module_reference
                {
                    let (row, column) =
                        get_pos_from_offset(self.program_code, import.span.start as usize);
                    self.error = Some(TransformError::ImportRequireError {
                        name: import.id.name.to_string(),
                        module: module.expression.value.display().to_string(),
                        filepath: self.program_filepath.to_string(),
                        row,
                        column,
                    });
                    return;
                }

                for ident in right_references {
                    self.reference_variable(ident);
                }

                // aliases evaluate to the object they point to
                if !matches!(declaration, Declaration::TSImportEqualsDeclaration(_)) {
                    pointed_to_name =
                        utils::ts_declaration_id(&declaration).map(|id| id.name.to_string());
                }
                replace_in_declaration_using_spans(
                    self.ast_builder,
                    &mut declaration,
                    &self.replacements,
                );
                replace_in_declaration_using_identifiers(
                    self.ast_builder,
                    &mut declaration,
                    &|name| self.get_alias(name).map(|v| v.to_string()),
                );

                VirtualProgramInsert::TSDeclaration(declaration)
            }
            VirtualProgramInsert::VariableDeclarator(mut declarator, kind) => {
                let span = declarator.span;
                let Some(init_span) = declarator.init.as_ref().map(GetSpan::span) else {
                    return;
                };

                if self.check_dynamic_variable_access(&right_references, init_span.start) {
                    return;
                }

                for ident in right_references {
                    self.reference_variable(ident);
                }

                // the pattern too, e.g. `const { a = css\`\` } = obj;`
                replace_in_variable_declarator_using_spans(
                    self.ast_builder,
                    &mut declarator,
                    &self.replacements,
                );

                replace_in_variable_declarator_using_identifiers(
                    self.ast_builder,
                    &mut declarator,
                    &|name| self.get_alias(name).map(|v| v.to_string()),
                );

                // e.g. `export default () => {}`
                if let BindingPattern::BindingIdentifier(id) = &declarator.id
                    && id.name == DEFAULT_EXPORT
                    && let Some(init) = &mut declarator.init
                {
                    utils::name_anonymous_expression(self.ast_builder, "default", init);
                }

                let ret = self.insert_into_virtual_program(
                    VirtualProgramInsert::VariableDeclarator(declarator, kind),
                    Some(pos),
                );

                // point to the newly hoisted variable on global level
                if let Some(variable_name) = ret {
                    self.replacements.expressions.insert(
                        init_span,
                        ast::build_identifier(self.ast_builder, span, &variable_name),
                    );
                };
                return;
            }
        };

        // nested ones are included under their alias, top level ones have no enclosing copy
        if let Some(alias) = self.insert_into_virtual_program(declaration, Some(pos))
            && let Some(name) = pointed_to_name
            && alias != name
        {
            // `var`, merged declarations each point to it, e.g. a class and a namespace. A class
            // in a block can't be merged, its `var` would leak into the function instead
            let kind = if is_class && !self.scope_flags.last().is_some_and(|flags| flags.is_var()) {
                VariableDeclarationKind::Let
            } else {
                VariableDeclarationKind::Var
            };
            let value = ast::build_identifier(self.ast_builder, span, &alias);
            let declaration = Declaration::new_variable_declaration(
                span,
                kind,
                [ast::build_variable_declarator(
                    self.ast_builder,
                    span,
                    &name,
                    value,
                )],
                false,
                self.ast_builder,
            );
            self.replacements.declarations.insert(span, declaration);
        }
    }

    fn create_virtual_css_template(&mut self, variable_name: &str) -> String {
        let unique_number = self.css_unique_number();
        let relative_program_filepath = self
            .program_filepath
            .strip_prefix(self.cwd)
            .unwrap_or(self.program_filepath);

        let random_suffix = self
            .random
            .random_string(6, &format!("{relative_program_filepath}_{unique_number}"));

        // `$` is valid in JS identifiers but not in CSS class names
        let variable_name = variable_name.replace('$', "__");

        format!("{variable_name}-{random_suffix}")
    }

    /// Name used for the class name and atomic export key of a declaration, the styled wrapper's
    /// class binding uses the component's display name instead of the binding name.
    fn get_display_name<'b>(&'b self, init_span: Span, binding_name: &'b str) -> &'b str {
        self.class_display_names
            .get(&init_span)
            .map_or(binding_name, String::as_str)
    }

    /// `Css` or `Style` for our templates, including the ones generated for styled components.
    fn template_export(&self, template: &TaggedTemplateExpression) -> Option<LibraryExport> {
        if matches!(&template.tag, Expression::Identifier(tag) if tag.name == CSS_TAG_LOCAL_NAME) {
            return Some(LibraryExport::Css);
        }
        self.library_references
            .get(template.tag.get_inner_expression())
            .filter(|export| matches!(export, LibraryExport::Css | LibraryExport::Style))
    }

    /// `css.global` (also `ns.css.global`).
    fn is_global_css_target(&self, it: &MemberExpression<'alloc>) -> bool {
        it.static_property_name() == Some("global".into())
            && self.library_references.get(it.object()) == Some(LibraryExport::Css)
    }

    /// Transforms a top level `css.global = css\`...\`;`, returns whether `it` is one. Other uses
    /// of `css.global` are rejected by `visit_member_expression`.
    fn visit_global_css(&mut self, it: &mut Statement<'alloc>) -> bool {
        let Statement::ExpressionStatement(statement) = it else {
            return false;
        };
        let Expression::AssignmentExpression(assignment) = &mut statement.expression else {
            return false;
        };
        if assignment.operator != AssignmentOperator::Assign
            || !assignment
                .left
                .as_member_expression()
                .is_some_and(|target| self.is_global_css_target(target))
        {
            return false;
        }
        let Expression::TaggedTemplateExpression(template) =
            assignment.right.without_parentheses_mut()
        else {
            return false;
        };
        if self.template_export(template) != Some(LibraryExport::Css) {
            return false;
        }

        let variable_name = format!("{PREFIX}_global_{}", self.unique_number());
        self.transform_template(template, LibraryExport::Css, &variable_name, true);
        true
    }

    fn extra_class_call<'b>(
        &self,
        expression: &'b Expression<'alloc>,
    ) -> Option<&'b oxc_ast::ast::CallExpression<'alloc>> {
        match expression {
            Expression::CallExpression(call)
                if self
                    .library_references
                    .get(call.callee.get_inner_expression())
                    == Some(LibraryExport::ExtraClass) =>
            {
                Some(call)
            }
            _ => None,
        }
    }

    fn get_alias(&self, name: &str) -> Option<&str> {
        for alias_map in self.aliases.iter().rev() {
            if let Some(alias) = alias_map.get(name) {
                return alias.as_ref().map(|x| x.as_str());
            }
        }
        None
    }

    fn current_depth(&self) -> usize {
        self.aliases.len() - 1
    }

    /// Depth of the scope the `var`s of the current scope belong to, i.e. the function's.
    fn var_scope_depth(&self) -> usize {
        self.scope_flags
            .iter()
            .rposition(|flags| flags.is_var())
            .unwrap_or(0)
    }

    fn declaration_depth(&self, kind: VariableDeclarationKind) -> usize {
        if kind.is_var() {
            self.var_scope_depth()
        } else {
            self.current_depth()
        }
    }

    /// Depth of the innermost scope declaring the name, the global scope for unknown names.
    fn declaring_depth(&self, name: &str) -> usize {
        self.aliases
            .iter()
            .rposition(|alias_map| alias_map.contains_key(name))
            .unwrap_or(0)
    }

    fn reference_variable(&mut self, name: String) {
        let depth = self.declaring_depth(&name);
        self.referenced_idents[depth].insert(name);
    }

    fn is_variable_referenced(&self, name: &str) -> bool {
        self.referenced_idents[self.declaring_depth(name)].contains(name)
    }

    /// checks if the variable exits in the current scope or any scope above it
    fn variable_exists(&self, name: &str) -> bool {
        self.aliases
            .iter()
            .any(|aliases| aliases.contains_key(name))
    }

    /// The names requested from a namespace import, unless a local variable shadows it.
    fn namespace_import_mut(&mut self, name: &str) -> Option<&mut HashSet<String>> {
        if self.variable_exists(name) {
            return None;
        }
        self.namespace_imports
            .get_mut(name)
            .map(|(_, remote_referenced_idents)| remote_referenced_idents)
    }

    /// Whether the innermost declaration of the name is dynamic, e.g. a parameter.
    fn get_dynamic_variable(&self, name: &str) -> bool {
        self.dynamic_variable_names
            .iter()
            .zip(&self.aliases)
            .rev()
            .find_map(|(dynamic, aliases)| {
                if dynamic.contains(name) {
                    Some(true)
                } else {
                    aliases.contains_key(name).then_some(false)
                }
            })
            .unwrap_or(false)
    }

    /// Loop bindings change with each iteration, so they're dynamic.
    fn visit_loop_declaration(&mut self, it: &mut VariableDeclaration<'alloc>) {
        let depth = self.declaration_depth(it.kind);
        for declarator in it.declarations.iter_mut() {
            self.dynamic_variable_names[depth].extend(binding_pattern_get_idents(&declarator.id));
            oxc_ast_visit::walk_mut::walk_variable_declarator(self, declarator);
        }
    }

    /// The evaluated program only has the declarations, each with its initializer, so variables
    /// assigned more than once (e.g. `let a = 1; a = 2;` or `var a = 1; var a = 2;`) may be
    /// evaluated with another value than at runtime. Assignments in nested functions aren't
    /// tracked, they usually run after the styles are evaluated.
    fn track_assignment(&mut self, depth: usize, name: &str, offset: u32) {
        self.assignments[depth]
            .entry(name.to_string())
            .or_default()
            .push(offset);
    }

    fn track_assignment_target(&mut self, name: &str, offset: u32) {
        if self.scan_pass || !self.variable_exists(name) {
            return;
        }
        let depth = self.declaring_depth(name);
        if self.var_scope_depth() <= depth {
            self.track_assignment(depth, name, offset);
        }
    }

    /// Warns about the variables of the scope being left that are assigned more than once and
    /// used by the evaluated program, at their second assignment.
    fn warn_reassigned_variables(&mut self) {
        let assignments = self.assignments.pop().unwrap();
        let referenced = self.referenced_idents.last().unwrap();
        let mut reassigned: Vec<_> = assignments
            .into_iter()
            .filter(|(name, offsets)| offsets.len() > 1 && referenced.contains(name))
            .map(|(name, mut offsets)| {
                offsets.sort_unstable();
                (offsets[1], name)
            })
            .collect();
        reassigned.sort_unstable();

        for (offset, variable) in reassigned {
            let (row, column) = get_pos_from_offset(self.program_code, offset as usize);
            self.warnings.push(TransformWarning::ReassignedVariable {
                variable,
                filepath: self.program_filepath.to_string(),
                row,
                column,
            });
        }
    }

    /// Checks if any references are dynamic variables and sets error if found
    /// Returns true if error was set (meaning there was a dynamic variable access)
    fn check_dynamic_variable_access(&mut self, references: &[String], span_start: u32) -> bool {
        for ident in references {
            if self.get_dynamic_variable(ident) {
                let (row, column) = get_pos_from_offset(self.program_code, span_start as usize);
                self.error = Some(TransformError::AccessDynamicVariableError {
                    variable: ident.to_string(),
                    filepath: self.program_filepath.to_string(),
                    row,
                    column,
                });
                return true;
            }
        }
        false
    }

    fn insert_into_virtual_program(
        &mut self,
        it: VirtualProgramInsert<'alloc>,
        pos: Option<usize>,
    ) -> Option<String> {
        let variable_names = it.name()?;
        let span = it.span();
        // `var`s can be redeclared, e.g. `var a = 1; var a = 2;`
        let kind = match &it {
            VirtualProgramInsert::VariableDeclarator(_, kind) if kind.is_var() => {
                VariableDeclarationKind::Var
            }
            _ => VariableDeclarationKind::Let,
        };

        // if cached, grab from cache. A destructuring pattern with any uncached name is copied
        // whole, which declares the cached names as well
        if let Some(cached) = variable_names
            .iter()
            .map(|variable_name| Some((variable_name, self.cached_locals.get(variable_name)?)))
            .collect::<Option<Vec<_>>>()
        {
            for (variable_name, exported) in cached {
                // each declaration of a merged one reads it from the cache
                let kind = if self.redeclared_locals.contains(variable_name) {
                    VariableDeclarationKind::Var
                } else {
                    kind
                };
                let variable_declaration = ast::build_variable_declaration_ident(
                    self.ast_builder,
                    span,
                    kind,
                    self.get_alias(variable_name).unwrap_or(variable_name),
                    &format!("{}[{}]", self.store, utils::JsString(exported)),
                );

                self.tmp_program_statement_buffer
                    .last_mut()
                    .unwrap()
                    .push(variable_declaration);
            }
            return None;
        }

        let pos = pos.unwrap_or(self.tmp_program_statement_buffer.last().unwrap().len());

        // copy the entire variable/function/class declaration verbatim
        let (temporary_variable_name, statement) = match it {
            VirtualProgramInsert::VariableDeclarator(mut variable_declarator, _) => {
                if let BindingPattern::BindingIdentifier(left) = &variable_declarator.id {
                    (
                        left.name.to_string(),
                        Statement::new_variable_declaration(
                            span,
                            kind,
                            [variable_declarator],
                            false,
                            self.ast_builder,
                        ),
                    )
                } else {
                    let variable_name = format!("{PREFIX}_expression_{}", self.unique_number());

                    // we swap the left side with the new variable identifier, then add another
                    // declaration destructuring the values out of it
                    let pattern = std::mem::replace(
                        &mut variable_declarator.id,
                        BindingPattern::new_binding_identifier(
                            span,
                            Ident::from_str_in(&variable_name, self.ast_builder),
                            self.ast_builder,
                        ),
                    );
                    let destructure_declarator = ast::build_variable_declarator_pattern(
                        self.ast_builder,
                        span,
                        pattern,
                        ast::build_identifier(self.ast_builder, span, &variable_name),
                    );

                    let variable_declaration = Statement::new_variable_declaration(
                        span,
                        VariableDeclarationKind::Let,
                        [variable_declarator.clone_in(self.allocator)],
                        false,
                        self.ast_builder,
                    );

                    self.tmp_program_statement_buffer
                        .last_mut()
                        .unwrap()
                        .insert(pos, variable_declaration);

                    let s = Statement::new_variable_declaration(
                        span,
                        kind,
                        [destructure_declarator],
                        false,
                        self.ast_builder,
                    );
                    (variable_name, s)
                }
            }
            VirtualProgramInsert::FunctionDeclaration(function) => (
                function.name().unwrap().to_string(),
                Statement::FunctionDeclaration(ArenaBox::new_in(function, self.ast_builder)),
            ),
            VirtualProgramInsert::ClassDeclaration(class) => (
                class.name().unwrap().to_string(),
                Statement::ClassDeclaration(ArenaBox::new_in(class, self.ast_builder)),
            ),
            VirtualProgramInsert::TSDeclaration(declaration) => {
                let name = utils::ts_declaration_id(&declaration)
                    .unwrap()
                    .name
                    .to_string();
                let statement = match &declaration {
                    // as `let A = N.B`, oxc drops aliases without value references, e.g. the ones
                    // only read by importers
                    Declaration::TSImportEqualsDeclaration(import) => {
                        let type_name = match &import.module_reference {
                            TSModuleReference::IdentifierReference(ident) => {
                                TSTypeName::IdentifierReference(ident.clone_in(self.allocator))
                            }
                            TSModuleReference::QualifiedName(name) => {
                                TSTypeName::QualifiedName(name.clone_in(self.allocator))
                            }
                            TSModuleReference::ExternalModuleReference(_) => unreachable!(),
                        };
                        let value =
                            ast::build_ts_type_name_expression(self.ast_builder, &type_name);
                        Statement::new_variable_declaration(
                            span,
                            kind,
                            [ast::build_variable_declarator(
                                self.ast_builder,
                                span,
                                &name,
                                value,
                            )],
                            false,
                            self.ast_builder,
                        )
                    }
                    _ => Statement::from(declaration),
                };
                (name, statement)
            }
        };

        self.tmp_program_statement_buffer
            .last_mut()
            .unwrap()
            .insert(pos, statement);

        Some(temporary_variable_name)
    }

    /// The template copied into the virtual program, nested templates point to their variables.
    fn build_virtual_template_literal(
        &self,
        span: Span,
        mut quasis: ArenaVec<'alloc, TemplateElement<'alloc>>,
        mut expressions: ArenaVec<'alloc, Expression<'alloc>>,
    ) -> Expression<'alloc> {
        utils::trim_whitespace(self.ast_builder, &mut quasis);
        utils::escape_raw_quasis(self.ast_builder, &mut quasis);

        for expression in expressions.iter_mut() {
            let span = expression.span();
            replace_in_expression_using_spans(self.ast_builder, expression, &self.replacements);
            replace_in_expression_using_identifiers(self.ast_builder, expression, &|name| {
                self.get_alias(name).map(|v| v.to_string())
            });
            let is_text = match expression {
                // render nothing
                Expression::BooleanLiteral(_) | Expression::NullLiteral(_) => false,
                Expression::TemplateLiteral(_) => true,
                _ => expression.is_literal(),
            };
            if is_text {
                continue;
            }
            // located at the interpolation, so its error is too
            *expression = Expression::new_call_expression(
                span,
                ast::build_identifier(self.ast_builder, span, &utils::eval_interpolation_ref()),
                None,
                [Argument::from(expression.take_in(self.ast_builder))],
                false,
                self.ast_builder,
            );
        }

        Expression::new_template_literal(span, quasis, expressions, self.ast_builder)
    }

    /// inserts the `var.css = \`...\`` part
    fn insert_into_virtual_program_css(
        &mut self,
        it: &TaggedTemplateExpression<'alloc>,
        variable_name: &str,
        class_name: &str,
        global: bool,
        extra_classes: BTreeSet<String>,
    ) {
        let span = it.span;

        // Filter out extraClass calls from expressions and adjust quasis accordingly
        let mut new_quasis = ArenaVec::new_in(self.ast_builder);
        let mut new_expressions = ArenaVec::new_in(self.ast_builder);

        let mut quasi_iter = it.quasi.quasis.iter();

        let template_element = |raw: &str, span, tail| {
            let raw = Str::from_str_in(raw, self.ast_builder);
            let value = TemplateElementValue {
                raw,
                cooked: Some(raw.into()),
            };
            TemplateElement::new(span, value, tail, self.ast_builder)
        };

        // First quasi always exists
        if let Some(first_quasi) = quasi_iter.next() {
            let mut current_quasi_raw = first_quasi.value.raw.as_str();
            let mut current_span = first_quasi.span;
            let mut current_tail = first_quasi.tail;

            for expr in it.quasi.expressions.iter() {
                let is_extra_class = self.extra_class_call(expr).is_some();
                let next_quasi = quasi_iter.next().unwrap();

                if is_extra_class {
                    // Merge this quasi with the next one
                    let merged_value =
                        format!("{}{}", current_quasi_raw, next_quasi.value.raw.as_str());
                    current_quasi_raw = self.allocator.alloc_str(&merged_value);
                    current_tail = next_quasi.tail;
                } else {
                    // Keep the expression and add current quasi
                    new_quasis.push(template_element(
                        current_quasi_raw,
                        current_span,
                        current_tail,
                    ));
                    new_expressions.push(expr.clone_in(self.allocator));
                    current_quasi_raw = next_quasi.value.raw.as_str();
                    current_span = next_quasi.span;
                    current_tail = next_quasi.tail;
                }
            }

            // Add the final quasi
            new_quasis.push(template_element(
                current_quasi_raw,
                current_span,
                current_tail,
            ));
        }

        let right = self.build_virtual_template_literal(span, new_quasis, new_expressions);

        // Store the CSS variable identifier for the evaluator
        self.css_variable_identifiers
            .push(CssVariableIdentifier::new(
                variable_name.to_string(),
                class_name.to_string(),
                global,
                extra_classes,
                span,
            ));

        let stmt = Statement::new_expression_statement(
            span,
            ast::build_object_member_string_assignment(
                self.ast_builder,
                span,
                variable_name,
                "css",
                right,
            ),
            self.ast_builder,
        );

        self.tmp_program_statement_buffer
            .last_mut()
            .unwrap()
            .push(stmt);
    }

    /// In the virtual program, the variable only holds the generated class so it can be used in
    /// other selectors (e.g. `.${Other} {}`), extra classes are only part of the runtime value.
    fn insert_css_class_into_virtual_program(
        &mut self,
        span: Span,
        variable_name: &str,
        class_name: &str,
    ) {
        let variable_declarator = ast::build_variable_declarator(
            self.ast_builder,
            span,
            variable_name,
            ast::build_decorated_string(self.ast_builder, span, class_name),
        );

        self.insert_into_virtual_program(
            VirtualProgramInsert::VariableDeclarator(
                variable_declarator,
                VariableDeclarationKind::Const,
            ),
            None,
        );

        self.replacements.expressions.insert(
            span,
            ast::build_identifier(self.ast_builder, span, variable_name),
        );
    }

    /// Copies a `css`/`style` template into the virtual program, returns its runtime value.
    /// `global` CSS is emitted without a wrapping class.
    fn transform_template(
        &mut self,
        template: &mut TaggedTemplateExpression<'alloc>,
        export: LibraryExport,
        variable_name: &str,
        global: bool,
    ) -> Option<Expression<'alloc>> {
        let pos = self.tmp_program_statement_buffer.last().unwrap().len();

        oxc_ast_visit::walk_mut::walk_tagged_template_expression(self, template);

        // after the walk hoisted the CSS inside, the copy points to it, e.g. to a styled
        // wrapper's class instead of the wrapper
        let right_references =
            utils::tagged_template_expression_get_references(template, &self.replacements);

        // the statements are reversed later, templates nested in this one have to come first
        let nested_statements = self
            .tmp_program_statement_buffer
            .last_mut()
            .unwrap()
            .split_off(pos);

        let span = template.span;

        if self.check_dynamic_variable_access(&right_references, span.start) {
            return None;
        }

        self.reference_variable(variable_name.to_string());
        for ident in right_references {
            self.reference_variable(ident);
        }

        let resolved_variable_name = self
            .get_alias(variable_name)
            .unwrap_or(variable_name)
            .to_string();

        let value = match export {
            LibraryExport::Css => {
                // global CSS has no class, its variable stands in for it in the virtual program
                let class_name = if global {
                    resolved_variable_name.clone()
                } else {
                    let display_name = self.get_display_name(span, variable_name).to_string();
                    self.create_virtual_css_template(&display_name)
                };
                let extra_classes = self.extract_extra_classes(template);

                self.insert_into_virtual_program_css(
                    template,
                    &resolved_variable_name,
                    &class_name,
                    global,
                    extra_classes.clone(),
                );

                self.insert_css_class_into_virtual_program(
                    span,
                    &resolved_variable_name,
                    &class_name,
                );

                self.build_css_class_value(
                    span,
                    &resolved_variable_name,
                    &class_name,
                    &extra_classes,
                )
            }
            LibraryExport::Style => {
                let variable_declarator = ast::build_variable_declarator(
                    self.ast_builder,
                    span,
                    &resolved_variable_name,
                    self.build_virtual_template_literal(
                        span,
                        template.quasi.quasis.clone_in(self.allocator),
                        template.quasi.expressions.clone_in(self.allocator),
                    ),
                );

                self.style_variable_identifiers
                    .insert(variable_name.to_string());

                self.insert_into_virtual_program(
                    VirtualProgramInsert::VariableDeclarator(
                        variable_declarator,
                        VariableDeclarationKind::Const,
                    ),
                    None,
                );

                self.replacements.expressions.insert(
                    span,
                    ast::build_identifier(self.ast_builder, span, &resolved_variable_name),
                );

                ast::build_undefined(self.ast_builder, span)
            }
            _ => {
                unreachable!()
            }
        };

        self.tmp_program_statement_buffer
            .last_mut()
            .unwrap()
            .extend(nested_statements);

        Some(value)
    }

    /// Builds the runtime value of a `css` template, atomic mode references the class list
    /// exported by the `.style-this.js` module (`_styleThisClasses._styleThis_xxx`), which also
    /// includes the extra classes.
    fn build_css_class_value(
        &self,
        span: Span,
        variable_name: &str,
        class_name: &str,
        extra_classes: &BTreeSet<String>,
    ) -> Expression<'alloc> {
        if self.atomic {
            return Expression::new_static_member_expression(
                span,
                ast::build_identifier(self.ast_builder, span, ATOMIC_CLASSES_IDENT),
                IdentifierName::new(
                    span,
                    Ident::from_str_in(variable_name, self.ast_builder),
                    self.ast_builder,
                ),
                false,
                self.ast_builder,
            );
        }

        let mut class_list = vec![class_name];
        class_list.extend(extra_classes.iter().map(String::as_str));
        ast::build_string(self.ast_builder, span, &class_list.join(" "))
    }

    /// extracts extraClass("a b c") calls from template expressions
    fn extract_extra_classes(&self, it: &TaggedTemplateExpression<'alloc>) -> BTreeSet<String> {
        let mut extra_classes = BTreeSet::new();

        for call in it
            .quasi
            .expressions
            .iter()
            .filter_map(|expr| self.extra_class_call(expr))
        {
            for arg in &call.arguments {
                if let oxc_ast::ast::Argument::StringLiteral(str_lit) = arg {
                    // Split by whitespace and collect class names
                    for class in str_lit
                        .value
                        .as_str()
                        .into_iter()
                        .flat_map(str::split_whitespace)
                    {
                        extra_classes.insert(class.to_string());
                    }
                }
            }
        }

        extra_classes
    }

    /// Handles `export { x as y }`, `export { x as y } from "./b"`, `export * as y from "./b"` and
    /// `export * from "./b"`, their locals are referenced up front since the declarations can come
    /// after the export.
    ///
    /// Referenced names that aren't exported by the program itself are evaluated in all
    /// `export * from` modules, the first module exporting a name provides it.
    ///
    /// `STAR_IMPORT` requests all exports, for namespaces that are used as a whole.
    fn reference_export_specifiers(&mut self, statements: &[Statement<'alloc>]) {
        let declared_values = program_declared_values(statements);
        let exported_names = program_exported_names(statements);
        let requested = self.referenced_idents.first_mut().unwrap();
        if requested.contains(STAR_IMPORT) {
            requested.extend(exported_names.iter().cloned());
        }
        let mut star_reexports = vec![];
        let forwarded_names: BTreeSet<String> = requested
            .difference(&exported_names)
            .filter(|name| *name != DEFAULT_EXPORT)
            .cloned()
            .collect();

        for stmt in statements {
            if let Statement::ExportAllDeclaration(export) = stmt {
                if export.export_kind.is_type() {
                    continue;
                }
                match &export.exported {
                    Some(exported) => {
                        let local = utils::reexport_local_name(&exported.name());
                        let exported = match exported.name().as_str() {
                            "default" => DEFAULT_EXPORT.to_string(),
                            name => name.to_string(),
                        };
                        if self.referenced_idents.first().unwrap().contains(&exported) {
                            self.referenced_idents
                                .first_mut()
                                .unwrap()
                                .insert(local.clone());
                            self.namespace_imports.insert(
                                local.clone(),
                                (
                                    export.source.value.display().to_string(),
                                    HashSet::from([STAR_IMPORT.to_string()]),
                                ),
                            );
                            self.exported_idents.insert(exported, local);
                        }
                    }
                    None => star_reexports.push((
                        utils::star_reexport_namespace_name(star_reexports.len()),
                        export.source.value.display().to_string(),
                    )),
                }
                continue;
            }

            let (specifiers, export_kind, has_source) = match stmt {
                Statement::ExportNamedDeclaration(export) => {
                    (&export.specifiers, export.export_kind, false)
                }
                Statement::ExportFromDeclaration(export) => {
                    (&export.specifiers, export.export_kind, true)
                }
                _ => continue,
            };
            if export_kind.is_type() {
                continue;
            }

            for specifier in specifiers {
                let exported_name = specifier.exported.name().to_string();
                let exported = match exported_name.as_str() {
                    "default" => DEFAULT_EXPORT.to_string(),
                    name => name.to_string(),
                };
                if specifier.export_kind.is_type()
                    || !self.referenced_idents.first().unwrap().contains(&exported)
                {
                    continue;
                }

                let local = if has_source {
                    utils::reexport_local_name(&exported_name)
                } else {
                    let local = specifier.local.name().to_string();
                    // e.g. types, which don't exist at runtime
                    if !declared_values.contains(&local) {
                        continue;
                    }
                    // e.g. `import * as ns from "./b"; export { ns };`
                    if let Some((_, remote_referenced_idents)) =
                        self.namespace_imports.get_mut(&local)
                    {
                        remote_referenced_idents.insert(STAR_IMPORT.to_string());
                    }
                    local
                };

                self.referenced_idents
                    .first_mut()
                    .unwrap()
                    .insert(local.clone());
                self.exported_idents.insert(exported, local);
            }
        }

        if star_reexports.is_empty() || forwarded_names.is_empty() {
            return;
        }

        for (namespace, module_id) in &star_reexports {
            self.referenced_idents
                .first_mut()
                .unwrap()
                .insert(namespace.clone());
            self.namespace_imports.insert(
                namespace.clone(),
                (module_id.clone(), forwarded_names.iter().cloned().collect()),
            );
        }

        // `const local = namespace_1?.["name"] ?? namespace_2?.["name"];`, all exports are
        // `const local = { ...namespace_2, ...namespace_1 };`
        let span = Span::default();
        for (idx, name) in forwarded_names.into_iter().enumerate() {
            let local = format!("{PREFIX}_star_reexport_{idx}");
            let value = if name == STAR_IMPORT {
                Expression::new_object_expression(
                    span,
                    ArenaVec::from_iter_in(
                        star_reexports.iter().rev().map(|(namespace, _)| {
                            ObjectPropertyKind::new_spread_property(
                                span,
                                ast::build_identifier(self.ast_builder, span, namespace),
                                self.ast_builder,
                            )
                        }),
                        self.ast_builder,
                    ),
                    self.ast_builder,
                )
            } else {
                star_reexports
                    .iter()
                    .map(|(namespace, _)| {
                        Expression::new_chain_expression(
                            span,
                            ChainElement::new_computed_member_expression(
                                span,
                                ast::build_identifier(self.ast_builder, span, namespace),
                                ast::build_string(self.ast_builder, span, &name),
                                true,
                                self.ast_builder,
                            ),
                            self.ast_builder,
                        )
                    })
                    .reduce(|left, right| {
                        Expression::new_logical_expression(
                            span,
                            left,
                            LogicalOperator::Coalesce,
                            right,
                            self.ast_builder,
                        )
                    })
                    .unwrap()
            };

            self.tmp_program_statement_buffer.last_mut().unwrap().push(
                Statement::new_variable_declaration(
                    span,
                    VariableDeclarationKind::Const,
                    [ast::build_variable_declarator(
                        self.ast_builder,
                        span,
                        &local,
                        value,
                    )],
                    false,
                    self.ast_builder,
                ),
            );
            self.referenced_idents
                .first_mut()
                .unwrap()
                .insert(local.clone());
            self.exported_idents.insert(name, local);
        }
    }

    fn unique_number(&mut self) -> u32 {
        self.unique_number_counter += 1;
        self.unique_number_counter
    }

    fn css_unique_number(&mut self) -> u32 {
        self.css_unique_number_counter += 1;
        self.css_unique_number_counter
    }

    fn anonymous_number(&mut self) -> u32 {
        self.anonymous_number_counter += 1;
        self.anonymous_number_counter
    }
}

impl<'a, 'alloc> VisitMut<'alloc> for VisitorTransformer<'a, 'alloc> {
    // do a forward scan for variable declarations, then move backwards through statements
    fn visit_statements(&mut self, it: &mut ArenaVec<'alloc, Statement<'alloc>>) {
        if self.error.is_some() {
            return;
        }

        if self.scan_pass {
            // the `var`s in nested blocks belong to the scanned function
            if self.var_scope_depth() == self.scan_depth {
                for el in it.iter_mut().rev() {
                    self.visit_statement(el);
                }
            }
            return;
        }

        let scan_pass = self.scan_pass;
        self.scan_pass = true;
        self.scan_depth = self.current_depth();
        for el in it.iter_mut().rev() {
            self.visit_statement(el);
        }
        self.scan_pass = false;
        if self.scope_depth == 1 {
            self.cached_locals = cached_locals(it, self.value_cache);
            self.redeclared_locals = redeclared_locals(it);
            self.reference_export_specifiers(it);
        }
        self.pending_declarations
            .push((self.current_depth(), Default::default()));
        let mut global_css = HashSet::new();
        for (idx, el) in it.iter_mut().enumerate().rev() {
            if self.scope_depth == 1 && self.error.is_none() && self.visit_global_css(el) {
                global_css.insert(idx);
            } else {
                self.visit_statement(el);
            }
        }
        self.include_pending_declarations();
        self.scan_pass = scan_pass;

        // compiled away, `css.global` has no runtime value
        if !global_css.is_empty() {
            let mut idx = 0;
            it.retain(|_| {
                idx += 1;
                !global_css.contains(&(idx - 1))
            });
        }
    }

    fn enter_scope(
        &mut self,
        flags: oxc_semantic::ScopeFlags,
        _scope_id: &std::cell::Cell<Option<oxc_semantic::ScopeId>>,
    ) {
        self.scope_depth += 1;
        self.scope_flags.push(flags);
        self.aliases.push(Default::default());
        self.dynamic_variable_names.push(Default::default());
        self.assignments.push(Default::default());
        self.tmp_program_statement_buffer.push(Default::default());
        if self.scope_depth != 1 {
            self.referenced_idents.push(Default::default());
        }
    }

    fn leave_scope(&mut self) {
        self.warn_reassigned_variables();
        self.scope_flags.pop();
        self.aliases.pop();
        self.dynamic_variable_names.pop();

        let statements = self.tmp_program_statement_buffer.pop().unwrap();

        if self.scope_depth != 1 {
            self.referenced_idents.pop();

            self.tmp_program_statement_buffer
                .last_mut()
                .unwrap()
                .extend(statements);
        } else {
            self.tmp_program
                .body
                .splice(0..0, statements.into_iter().rev());
        }

        self.scope_depth -= 1;
    }

    fn visit_import_declaration(&mut self, it: &mut oxc_ast::ast::ImportDeclaration<'alloc>) {
        if self.scan_pass
            && let Some(specifiers) = &it.specifiers
        {
            for specifier in specifiers {
                if let ImportDeclarationSpecifier::ImportNamespaceSpecifier(namespace_spec) =
                    specifier
                {
                    let remote_module_id = it.source.value.display().to_string();
                    let namespace_name = namespace_spec.local.name.to_string();
                    self.namespace_imports
                        .insert(namespace_name, (remote_module_id, Default::default()));
                }
            }
        }
    }

    fn visit_member_expression(&mut self, it: &mut MemberExpression<'alloc>) {
        if !self.scan_pass && self.is_global_css_target(it) {
            let (row, column) = get_pos_from_offset(self.program_code, it.span().start as usize);
            self.error = Some(TransformError::GlobalCssError {
                target: it.span().source_text(self.program_code).to_string(),
                filepath: self.program_filepath.to_string(),
                row,
                column,
            });
            return;
        }

        let library_references = self.library_references;
        if !self.scan_pass
            && let Some(property) = it.static_property_name()
            && let Some(object) = it.object().get_identifier_reference()
            && let Some(remote_referenced_idents) = self.namespace_import_mut(&object.name)
        {
            // `ns.css`, `ns.style` and `ns.extraClass` are compiled away like named imports of them
            if !matches!(
                library_references.get(it),
                Some(LibraryExport::Css | LibraryExport::Style | LibraryExport::ExtraClass)
            ) {
                remote_referenced_idents.insert(property.display().to_string());
            }
            // the namespace object isn't used as a whole, see `visit_expression`
            return;
        }

        oxc_ast_visit::walk_mut::walk_member_expression(self, it);
    }

    /// `ns.X` of `import A = ns.X` is a type name, not a member expression.
    fn visit_ts_import_equals_declaration(
        &mut self,
        it: &mut oxc_ast::ast::TSImportEqualsDeclaration<'alloc>,
    ) {
        if !self.scan_pass {
            let (namespace, property) = match &it.module_reference {
                TSModuleReference::IdentifierReference(ident) => (Some(&**ident), None),
                TSModuleReference::QualifiedName(name) => {
                    let mut name = &**name;
                    while let TSTypeName::QualifiedName(left) = &name.left {
                        name = left;
                    }
                    match &name.left {
                        TSTypeName::IdentifierReference(ident) => {
                            (Some(&**ident), Some(name.right.name.to_string()))
                        }
                        _ => (None, None),
                    }
                }
                TSModuleReference::ExternalModuleReference(_) => (None, None),
            };
            if let Some(namespace) = namespace
                && let Some(remote_referenced_idents) = self.namespace_import_mut(&namespace.name)
            {
                remote_referenced_idents.insert(property.unwrap_or(STAR_IMPORT.to_string()));
            }
        }

        oxc_ast_visit::walk_mut::walk_ts_import_equals_declaration(self, it);
    }

    fn visit_expression(&mut self, it: &mut Expression<'alloc>) {
        if self.error.is_some() {
            return;
        }
        if self.scan_pass {
            oxc_ast_visit::walk_mut::walk_expression(self, it);
            return;
        }
        // e.g. `pick(ns)` or `{ ...ns }`, other than its members
        if let Expression::Identifier(ident) = it
            && let Some(remote_referenced_idents) = self.namespace_import_mut(&ident.name)
        {
            remote_referenced_idents.insert(STAR_IMPORT.to_string());
        }
        if let Expression::TaggedTemplateExpression(template) = it
            && let Some(export) = self.template_export(template)
        {
            let variable_name = format!("{PREFIX}_{}", self.anonymous_number());
            // templates nested in this one don't get the name
            let name = self.property_style_name.take();
            if let Some(name) = &name {
                self.class_display_names.insert(template.span, name.clone());
            }
            let value = self.transform_template(template, export, &variable_name, false);
            self.property_style_name = name;
            let Some(value) = value else {
                return;
            };
            *it = value;
        };

        oxc_ast_visit::walk_mut::walk_expression(self, it);
    }

    fn visit_function(&mut self, it: &mut oxc_ast::ast::Function<'alloc>, flags: ScopeFlags) {
        let name = match &it.id {
            Some(id) if !self.scan_pass && it.is_expression() => id.name.to_string(),
            _ => return oxc_ast_visit::walk_mut::walk_function(self, it, flags),
        };
        self.visit_named_expression(&name, |this| {
            oxc_ast_visit::walk_mut::walk_function(this, it, flags);
            Expression::FunctionExpression(ArenaBox::new_in(
                it.clone_in(this.allocator),
                this.ast_builder,
            ))
        });
    }

    fn visit_class(&mut self, it: &mut oxc_ast::ast::Class<'alloc>) {
        let name = match &it.id {
            Some(id) if !self.scan_pass && it.is_expression() => id.name.to_string(),
            _ => return oxc_ast_visit::walk_mut::walk_class(self, it),
        };
        self.visit_named_expression(&name, |this| {
            oxc_ast_visit::walk_mut::walk_class(this, it);
            Expression::ClassExpression(ArenaBox::new_in(
                it.clone_in(this.allocator),
                this.ast_builder,
            ))
        });
    }

    fn visit_variable_declarators(
        &mut self,
        it: &mut ArenaVec<'alloc, VariableDeclarator<'alloc>>,
    ) {
        if self.scan_pass {
            oxc_ast_visit::walk_mut::walk_variable_declarators(self, it);
            return;
        }
        // bottom-up like the statements, e.g. `const a = 1, b = a;`
        for el in it.iter_mut().rev() {
            let name = match &el.id {
                BindingPattern::BindingIdentifier(ident) => Some(ident.name.to_string()),
                _ => None,
            };
            let prev_name = std::mem::replace(&mut self.variable_name, name);
            let prev_property_name = self.property_style_name.take();
            self.visit_variable_declarator(el);
            self.variable_name = prev_name;
            self.property_style_name = prev_property_name;
        }
    }

    fn visit_object_property(&mut self, it: &mut ObjectProperty<'alloc>) {
        self.visit_property_key(&mut it.key);
        let outer = self
            .property_style_name
            .as_deref()
            .or(self.variable_name.as_deref());
        let name = utils::object_property_style_name(it, outer);
        let prev = std::mem::replace(&mut self.property_style_name, name);
        self.visit_expression(&mut it.value);
        self.property_style_name = prev;
    }

    fn visit_variable_declarator(&mut self, it: &mut VariableDeclarator<'alloc>) {
        if self.error.is_some() {
            return;
        }
        let kind = self.declaration_kind;
        if self.scan_pass {
            let depth = self.declaration_depth(kind);
            // nested blocks are only scanned for `var`s, the rest is scanned with the block
            let idents = if depth == self.scan_depth {
                binding_pattern_get_idents(&it.id)
            } else {
                Default::default()
            };
            for ident in idents {
                let alias = if depth == 0 {
                    None
                } else {
                    let display_name = it
                        .init
                        .as_ref()
                        .map_or(ident.as_str(), |init| {
                            self.get_display_name(init.span(), &ident)
                        })
                        // object keys can contain `-`
                        .replace('-', "_");
                    Some(format!(
                        "{PREFIX}_var_{display_name}_{}",
                        self.unique_number()
                    ))
                };

                self.aliases[depth].insert(ident, alias);
            }
            oxc_ast_visit::walk_mut::walk_variable_declarator(self, it);
            return;
        }

        if it.init.is_some() {
            let depth = self.declaration_depth(kind);
            for name in binding_pattern_get_idents(&it.id) {
                self.track_assignment(depth, &name, it.span.start);
            }
        }

        let Some(init) = &mut it.init else {
            return;
        };

        if let Expression::TaggedTemplateExpression(template) = init
            && let Some(export) = self.template_export(template)
        {
            let BindingPattern::BindingIdentifier(variable_name) = &it.id else {
                let (row, column) = get_pos_from_offset(self.program_code, it.span.start as usize);
                self.error = Some(TransformError::DestructuredTemplateError {
                    tag: template
                        .tag
                        .span()
                        .source_text(self.program_code)
                        .to_string(),
                    filepath: self.program_filepath.to_string(),
                    row,
                    column,
                });
                return;
            };

            let variable_name = variable_name.name.to_string();
            if let Some(value) = self.transform_template(template, export, &variable_name, false) {
                *init = value;
            }
            return;
        };

        let pos = self.tmp_program_statement_buffer.last().unwrap().len();

        oxc_ast_visit::walk_mut::walk_variable_declarator(self, it);

        // after the walk hoisted the CSS inside, the copy points to it
        let declarator = it.clone_in(self.allocator);
        let right_references =
            utils::variable_declarator_get_references(&declarator, &self.replacements);
        self.include_or_defer_declaration(
            VirtualProgramInsert::VariableDeclarator(declarator, kind),
            right_references,
            pos,
        );
    }

    fn visit_variable_declaration(&mut self, it: &mut VariableDeclaration<'alloc>) {
        let kind = std::mem::replace(&mut self.declaration_kind, it.kind);
        oxc_ast_visit::walk_mut::walk_variable_declaration(self, it);
        self.declaration_kind = kind;
    }

    fn visit_statement(&mut self, it: &mut Statement<'alloc>) {
        if self.error.is_some() {
            return;
        }
        // erased like types, e.g. `declare function A(): void;` in a namespace doesn't shadow an
        // outer `A`
        if it.as_declaration().is_some_and(utils::is_ambient) {
            return;
        }

        if self.scan_pass {
            let id = match &*it {
                Statement::FunctionDeclaration(function) => function.id.as_ref(),
                Statement::ClassDeclaration(class) => class.id.as_ref(),
                it => it.as_declaration().and_then(utils::ts_declaration_id),
            };
            if let Some(id) = id
                && self.current_depth() == self.scan_depth
            {
                let name = id.name.to_string();
                let alias = (self.scope_depth != 1)
                    .then(|| format!("{PREFIX}_var_{name}_{}", self.unique_number()));
                self.aliases.last_mut().unwrap().insert(name, alias);
            }
        } else {
            // these walk the declaration themselves
            match it {
                Statement::FunctionDeclaration(function) => {
                    self.visit_function_declaration(function, ScopeFlags::Function);
                    return;
                }
                Statement::ClassDeclaration(class) => {
                    self.visit_class_declaration(class);
                    return;
                }
                it if it
                    .as_declaration()
                    .and_then(utils::ts_declaration_id)
                    .is_some() =>
                {
                    self.visit_ts_declaration(it);
                    return;
                }
                _ => {}
            }
        }

        oxc_ast_visit::walk_mut::walk_statement(self, it);
    }

    fn visit_export_default_declaration(&mut self, it: &mut ExportDefaultDeclaration<'alloc>) {
        if self.error.is_some() {
            return;
        }
        if self.scan_pass {
            return;
        }
        // types aren't values, there's nothing to export
        if let ExportDefaultDeclarationKind::TSInterfaceDeclaration(_) = it.declaration {
            return;
        }

        let global_sentinel = DEFAULT_EXPORT;
        let referenced = self
            .referenced_idents
            .first()
            .unwrap()
            .contains(global_sentinel);

        if referenced {
            self.exported_idents
                .insert(global_sentinel.to_string(), global_sentinel.to_string());
        }

        // named declarations keep their name for same-file and self references, the default
        // export is a variable pointing to it, declared below it
        match &mut it.declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(function)
                if function.id.is_some() =>
            {
                // overload signatures would declare it once more
                if referenced && function.body.is_some() {
                    let name = &function.id.as_ref().unwrap().name;
                    let expression = ast::build_identifier(self.ast_builder, function.span, name);
                    self.visit_default_export_expression(function.span, expression);
                }
                self.visit_function_declaration(function, ScopeFlags::Function);
                return;
            }
            ExportDefaultDeclarationKind::ClassDeclaration(class) if class.id.is_some() => {
                if referenced {
                    let name = &class.id.as_ref().unwrap().name;
                    let expression = ast::build_identifier(self.ast_builder, class.span, name);
                    self.visit_default_export_expression(class.span, expression);
                }
                self.visit_class_declaration(class);
                return;
            }
            _ => {}
        }

        if !referenced {
            oxc_ast_visit::walk_mut::walk_export_default_declaration(self, it);
            return;
        }

        match &it.declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(function) => {
                let span = function.span;

                let mut function = function.clone_in(self.allocator);
                function.id = Some(BindingIdentifier::new(
                    span,
                    Ident::from_str_in(global_sentinel, self.ast_builder),
                    self.ast_builder,
                ));

                let mut statement = Statement::FunctionDeclaration(function);
                self.visit_statement(&mut statement);
            }
            ExportDefaultDeclarationKind::ClassDeclaration(class) => {
                let span = class.span;

                let mut class = class.clone_in(self.allocator);
                class.id = Some(BindingIdentifier::new(
                    span,
                    Ident::from_str_in(global_sentinel, self.ast_builder),
                    self.ast_builder,
                ));

                let mut statement = Statement::ClassDeclaration(class);
                self.visit_statement(&mut statement);
            }
            rest => {
                let span = rest.span();
                let expression =
                    utils::export_default_declaration_to_expression(self.allocator, rest);
                self.visit_default_export_expression(span, expression);
            }
        }
    }

    /// specifiers are handled by `reference_export_specifiers`
    fn visit_export_named_declaration(&mut self, _it: &mut ExportNamedDeclaration<'alloc>) {}

    /// specifiers are handled by `reference_export_specifiers`
    fn visit_export_from_declaration(&mut self, _it: &mut ExportFromDeclaration<'alloc>) {}

    fn visit_export_declaration(&mut self, it: &mut ExportDeclaration<'alloc>) {
        if self.error.is_some() {
            return;
        }

        // exports inside namespaces are members of the namespace, not of the program
        if !self.scan_pass && self.scope_depth == 1 {
            let requested = self.referenced_idents.first().unwrap();
            self.exported_idents.extend(
                declared_values(&it.declaration)
                    .into_iter()
                    .filter(|name| requested.contains(name))
                    .map(|name| (name.clone(), name)),
            );
        }

        // visit the declaration in place as a statement, so the rewrites end up in the output
        let mut statement = Statement::from(it.declaration.take_in(self.ast_builder));
        self.visit_statement(&mut statement);
        it.declaration = statement.into_declaration();
    }

    fn visit_formal_parameters(&mut self, it: &mut oxc_ast::ast::FormalParameters<'alloc>) {
        if self.error.is_some() {
            return;
        }
        // the rest element isn't a `FormalParameter`
        let rest = it.rest.iter().map(|rest| &rest.rest.argument);
        let idents = it
            .items
            .iter()
            .map(|param| &param.pattern)
            .chain(rest)
            .flat_map(binding_pattern_get_idents);

        self.dynamic_variable_names
            .last_mut()
            .unwrap()
            .extend(idents);

        // transforms the templates in default values
        oxc_ast_visit::walk_mut::walk_formal_parameters(self, it);
    }

    fn visit_catch_parameter(&mut self, it: &mut oxc_ast::ast::CatchParameter<'alloc>) {
        self.dynamic_variable_names
            .last_mut()
            .unwrap()
            .extend(binding_pattern_get_idents(&it.pattern));
        oxc_ast_visit::walk_mut::walk_catch_parameter(self, it);
    }

    fn visit_simple_assignment_target(&mut self, it: &mut SimpleAssignmentTarget<'alloc>) {
        if let SimpleAssignmentTarget::AssignmentTargetIdentifier(ident) = it {
            self.track_assignment_target(&ident.name, ident.span.start);
        }
        oxc_ast_visit::walk_mut::walk_simple_assignment_target(self, it);
    }

    /// `a` of `({ a } = obj)`
    fn visit_assignment_target_property_identifier(
        &mut self,
        it: &mut AssignmentTargetPropertyIdentifier<'alloc>,
    ) {
        self.track_assignment_target(&it.binding.name, it.binding.span.start);
        oxc_ast_visit::walk_mut::walk_assignment_target_property_identifier(self, it);
    }

    fn visit_for_statement_init(&mut self, it: &mut ForStatementInit<'alloc>) {
        match it {
            ForStatementInit::VariableDeclaration(declaration) => {
                self.visit_loop_declaration(declaration)
            }
            _ => oxc_ast_visit::walk_mut::walk_for_statement_init(self, it),
        }
    }

    fn visit_for_statement_left(&mut self, it: &mut ForStatementLeft<'alloc>) {
        match it {
            ForStatementLeft::VariableDeclaration(declaration) => {
                self.visit_loop_declaration(declaration)
            }
            _ => oxc_ast_visit::walk_mut::walk_for_statement_left(self, it),
        }
    }
}

/// See `VisitorTransformer::replace_tag_values`.
struct TagValueReplacer<'a, 'alloc> {
    ast_builder: &'a AstBuilder<'alloc>,
    library_references: &'a LibraryReferences,
    program_code: &'a str,
}

impl TagValueReplacer<'_, '_> {
    fn usage(&self, expression: &Expression) -> Option<&'static str> {
        match self.library_references.get(expression)? {
            LibraryExport::Css | LibraryExport::Style => Some("use it as a template tag"),
            LibraryExport::ExtraClass => Some("call it inside a 'css' template"),
            _ => None,
        }
    }
}

impl<'alloc> VisitMut<'alloc> for TagValueReplacer<'_, 'alloc> {
    fn visit_expression(&mut self, it: &mut Expression<'alloc>) {
        // `typeof css` doesn't throw
        if let Expression::UnaryExpression(unary) = it
            && unary.operator == oxc_ast::ast::UnaryOperator::Typeof
            && self.usage(unary.argument.get_inner_expression()).is_some()
        {
            return;
        }
        let Some(usage) = self.usage(it) else {
            return oxc_ast_visit::walk_mut::walk_expression(self, it);
        };
        // located at the tag, so its error is too
        let span = it.span();
        let tag = span.source_text(self.program_code);
        *it = Expression::new_call_expression(
            span,
            ast::build_identifier(self.ast_builder, span, &utils::eval_tag_value_ref()),
            None,
            [
                Argument::from(ast::build_string(self.ast_builder, span, tag)),
                Argument::from(ast::build_string(self.ast_builder, span, usage)),
            ],
            false,
            self.ast_builder,
        );
    }
}

/// Indices of the statements declaring something the dependents use, directly or through each
/// other.
fn statement_dependencies(statements: &[Statement], dependents: &[Statement]) -> HashSet<usize> {
    let declared: Vec<_> = statements
        .iter()
        .map(|statement| program_declared_values(std::slice::from_ref(statement)))
        .collect();
    let mut references: HashSet<_> = dependents
        .iter()
        .flat_map(utils::statement_get_references)
        .collect();
    let mut dependencies = HashSet::new();

    while let Some(idx) = (0..statements.len()).find(|idx| {
        !dependencies.contains(idx) && declared[*idx].iter().any(|name| references.contains(name))
    }) {
        dependencies.insert(idx);
        references.extend(utils::statement_get_references(&statements[idx]));
    }
    dependencies
}

/// Top level values whose export is cached, local name -> exported name. The value cache and the
/// store are keyed by exported name, e.g. `const a = 1; export { a as b };` caches `b`.
fn cached_locals(
    statements: &[Statement],
    value_cache: &HashSet<String>,
) -> HashMap<String, String> {
    let mut locals = HashMap::new();
    let mut insert = |exported: String, local: String| {
        if value_cache.contains(&exported) {
            locals.insert(local, exported);
        }
    };

    for stmt in statements {
        match stmt {
            // declared as the sentinel, see `visit_default_export_expression`
            Statement::ExportDefaultDeclaration(_) => {
                insert(DEFAULT_EXPORT.to_string(), DEFAULT_EXPORT.to_string());
            }
            Statement::ExportNamedDeclaration(export) => {
                for specifier in &export.specifiers {
                    let exported_name = specifier.exported.name().to_string();
                    let exported = match exported_name.as_str() {
                        "default" => DEFAULT_EXPORT.to_string(),
                        _ => exported_name,
                    };
                    insert(exported, specifier.local.name().to_string());
                }
            }
            Statement::ExportDeclaration(_) => {
                for name in program_declared_values(std::slice::from_ref(stmt)) {
                    insert(name.clone(), name);
                }
            }
            _ => {}
        }
    }

    locals
}

fn redeclared_locals(statements: &[Statement]) -> HashSet<String> {
    let mut declared = HashSet::new();
    statements
        .iter()
        .flat_map(|stmt| program_declared_values(std::slice::from_ref(stmt)))
        .filter(|name| !declared.insert(name.clone()))
        .collect()
}

/// Names the program exports itself, i.e. not through `export * from`.
fn program_exported_names(statements: &[Statement]) -> HashSet<String> {
    let mut names = HashSet::new();

    for stmt in statements {
        match stmt {
            Statement::ExportDefaultDeclaration(_) => {
                names.insert(DEFAULT_EXPORT.to_string());
            }
            Statement::ExportAllDeclaration(export) => {
                names.extend(export.exported.as_ref().map(|name| name.name().to_string()));
            }
            Statement::ExportNamedDeclaration(export) => {
                names.extend(
                    export
                        .specifiers
                        .iter()
                        .map(|specifier| specifier.exported.name().to_string()),
                );
            }
            Statement::ExportFromDeclaration(export) => {
                names.extend(
                    export
                        .specifiers
                        .iter()
                        .map(|specifier| specifier.exported.name().to_string()),
                );
            }
            Statement::ExportDeclaration(_) => {
                names.extend(program_declared_values(std::slice::from_ref(stmt)));
            }
            _ => {}
        }
    }

    if names.remove("default") {
        names.insert(DEFAULT_EXPORT.to_string());
    }
    names
}
