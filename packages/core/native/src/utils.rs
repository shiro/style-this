use crate::*;
use oxc_allocator::{GetAllocator, TakeIn};
use oxc_ast::ast::{Argument, BindingPattern, BindingProperty, ObjectProperty};
use oxc_syntax::identifier::is_identifier_name;

pub fn set_panic_hook() {
    // When the `console_error_panic_hook` feature is enabled, we can call the
    // `set_panic_hook` function at least once during initialization, and then
    // we will get better error messages if our code ever panics.
    //
    // For more details see
    // https://github.com/rustwasm/console_error_panic_hook#readme
    #[cfg(feature = "console_error_panic_hook")]
    console_error_panic_hook::set_once();
}

/// The source type of a transformed file, Svelte files are transformed as their (TS) script.
pub fn transformed_source_type(filepath: &str) -> Option<SourceType> {
    if filepath.ends_with(".svelte") {
        return Some(SourceType::ts());
    }
    SourceType::from_path(filepath).ok()
}

pub fn binding_pattern_get_idents<'a>(pattern: &BindingPattern<'a>) -> HashSet<String> {
    let mut idents = HashSet::new();
    match pattern {
        BindingPattern::BindingIdentifier(binding_identifier) => {
            idents.insert(binding_identifier.name.to_string());
        }
        BindingPattern::ObjectPattern(object_pattern) => {
            let local_idents = object_pattern
                .properties
                .iter()
                .map(|v| binding_pattern_get_idents(&v.value))
                .fold(HashSet::new(), |mut acc, hashset| {
                    acc.extend(hashset);
                    acc
                });
            idents.extend(local_idents);

            if let Some(rest) = &object_pattern.rest {
                idents.extend(binding_pattern_get_idents(&rest.argument));
            }
        }
        BindingPattern::ArrayPattern(array_pattern) => {
            let local_idents = array_pattern
                .elements
                .iter()
                .filter_map(|element| element.as_ref())
                .map(|element| binding_pattern_get_idents(element))
                .fold(HashSet::new(), |mut acc, hashset| {
                    acc.extend(hashset);
                    acc
                });
            idents.extend(local_idents);

            if let Some(rest) = &array_pattern.rest {
                idents.extend(binding_pattern_get_idents(&rest.argument));
            }
        }
        BindingPattern::AssignmentPattern(assignment_pattern) => {
            idents.extend(binding_pattern_get_idents(&assignment_pattern.left));
        }
    };
    idents
}

/// Name a re-exported value (`export { x as y } from "./b"`, `export * as y from "./b"`) is bound
/// to during evaluation. It's derived from the exported name rather than the position so slices
/// stay the same when other code moves, non-identifier characters are escaped as `$<hex>$`.
pub fn reexport_local_name(exported: &str) -> String {
    let mut local = format!("{PREFIX}_reexport_");
    for char in exported.chars() {
        if char.is_ascii_alphanumeric() || char == '_' {
            local.push(char);
        } else {
            local.push_str(&format!("${:x}$", char as u32));
        }
    }
    local
}

/// Name the namespace of an `export * from "./b"` is bound to during evaluation, `idx` is its
/// index among the non-type-only `export * from` declarations of the program.
pub fn star_reexport_namespace_name(idx: usize) -> String {
    format!("{PREFIX}_star_namespace_{idx}")
}

pub fn export_default_declaration_to_expression<'alloc>(
    allocator: &'alloc Allocator,
    declaration: &ExportDefaultDeclarationKind<'alloc>,
) -> Expression<'alloc> {
    match declaration.clone_in(allocator) {
        ExportDefaultDeclarationKind::BooleanLiteral(it) => Expression::BooleanLiteral(it),
        ExportDefaultDeclarationKind::NullLiteral(it) => Expression::NullLiteral(it),
        ExportDefaultDeclarationKind::NumericLiteral(it) => Expression::NumericLiteral(it),
        ExportDefaultDeclarationKind::BigIntLiteral(it) => Expression::BigIntLiteral(it),
        ExportDefaultDeclarationKind::RegExpLiteral(it) => Expression::RegExpLiteral(it),
        ExportDefaultDeclarationKind::StringLiteral(it) => Expression::StringLiteral(it),
        ExportDefaultDeclarationKind::TemplateLiteral(it) => Expression::TemplateLiteral(it),
        ExportDefaultDeclarationKind::Identifier(it) => Expression::Identifier(it),
        ExportDefaultDeclarationKind::ImportMeta(it) => Expression::ImportMeta(it),
        ExportDefaultDeclarationKind::NewTarget(it) => Expression::NewTarget(it),
        ExportDefaultDeclarationKind::Super(it) => Expression::Super(it),
        ExportDefaultDeclarationKind::ArrayExpression(it) => Expression::ArrayExpression(it),
        ExportDefaultDeclarationKind::ArrowFunctionExpression(it) => {
            Expression::ArrowFunctionExpression(it)
        }
        ExportDefaultDeclarationKind::AssignmentExpression(it) => {
            Expression::AssignmentExpression(it)
        }
        ExportDefaultDeclarationKind::AwaitExpression(it) => Expression::AwaitExpression(it),
        ExportDefaultDeclarationKind::BinaryExpression(it) => Expression::BinaryExpression(it),
        ExportDefaultDeclarationKind::CallExpression(it) => Expression::CallExpression(it),
        ExportDefaultDeclarationKind::ChainExpression(it) => Expression::ChainExpression(it),
        ExportDefaultDeclarationKind::ClassExpression(it) => Expression::ClassExpression(it),
        ExportDefaultDeclarationKind::ConditionalExpression(it) => {
            Expression::ConditionalExpression(it)
        }
        ExportDefaultDeclarationKind::FunctionExpression(it) => Expression::FunctionExpression(it),
        ExportDefaultDeclarationKind::ImportExpression(it) => Expression::ImportExpression(it),
        ExportDefaultDeclarationKind::LogicalExpression(it) => Expression::LogicalExpression(it),
        ExportDefaultDeclarationKind::NewExpression(it) => Expression::NewExpression(it),
        ExportDefaultDeclarationKind::ObjectExpression(it) => Expression::ObjectExpression(it),
        ExportDefaultDeclarationKind::ParenthesizedExpression(it) => {
            Expression::ParenthesizedExpression(it)
        }
        ExportDefaultDeclarationKind::SequenceExpression(it) => Expression::SequenceExpression(it),
        ExportDefaultDeclarationKind::TaggedTemplateExpression(it) => {
            Expression::TaggedTemplateExpression(it)
        }
        ExportDefaultDeclarationKind::ThisExpression(it) => Expression::ThisExpression(it),
        ExportDefaultDeclarationKind::UnaryExpression(it) => Expression::UnaryExpression(it),
        ExportDefaultDeclarationKind::UpdateExpression(it) => Expression::UpdateExpression(it),
        ExportDefaultDeclarationKind::YieldExpression(it) => Expression::YieldExpression(it),
        ExportDefaultDeclarationKind::PrivateInExpression(it) => {
            Expression::PrivateInExpression(it)
        }
        ExportDefaultDeclarationKind::JSXElement(it) => Expression::JSXElement(it),
        ExportDefaultDeclarationKind::JSXFragment(it) => Expression::JSXFragment(it),
        ExportDefaultDeclarationKind::TSAsExpression(it) => Expression::TSAsExpression(it),
        ExportDefaultDeclarationKind::TSSatisfiesExpression(it) => {
            Expression::TSSatisfiesExpression(it)
        }
        ExportDefaultDeclarationKind::TSTypeAssertion(it) => Expression::TSTypeAssertion(it),
        ExportDefaultDeclarationKind::TSNonNullExpression(it) => {
            Expression::TSNonNullExpression(it)
        }
        ExportDefaultDeclarationKind::TSInstantiationExpression(it) => {
            Expression::TSInstantiationExpression(it)
        }
        ExportDefaultDeclarationKind::V8IntrinsicExpression(it) => {
            Expression::V8IntrinsicExpression(it)
        }
        ExportDefaultDeclarationKind::ComputedMemberExpression(it) => {
            Expression::ComputedMemberExpression(it)
        }
        ExportDefaultDeclarationKind::StaticMemberExpression(it) => {
            Expression::StaticMemberExpression(it)
        }
        ExportDefaultDeclarationKind::PrivateFieldExpression(it) => {
            Expression::PrivateFieldExpression(it)
        }
        _ => unreachable!(),
    }
}

pub fn generate_random_id(length: usize) -> String {
    (0..length)
        .map(|_| {
            let chars = b"abcdefghijklmnopqrstuvwxyz0123456789";
            let idx = (js_sys::Math::random() * chars.len() as f64) as usize;
            chars[idx] as char
        })
        .collect()
}

impl Default for SeededRandom {
    fn default() -> Self {
        Self::new()
    }
}

pub struct SeededRandom {
    chars: &'static [u8],
}

impl SeededRandom {
    pub fn new() -> Self {
        Self {
            chars: b"abcdefghijklmnopqrstuvwxyz0123456789",
        }
    }

    pub fn random_string(&mut self, length: usize, seed: &str) -> String {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        let mut hasher = DefaultHasher::new();
        seed.hash(&mut hasher);
        let mut rng_state = hasher.finish();

        (0..length)
            .map(|_| {
                rng_state = rng_state.wrapping_mul(1103515245).wrapping_add(12345);
                let idx = (rng_state as usize) % self.chars.len();
                self.chars[idx] as char
            })
            .collect()
    }
}

/// Collects the references to names not declared inside the visited node. The names the node
/// itself declares (e.g. a visited function declaration's name) count as references.
#[derive(Default)]
struct ExpressionCollectorVisitor<'r, 'alloc> {
    pub references: Vec<String>,
    scopes: Vec<CollectorScope>,
    /// the copies don't contain the replaced expressions, what replaces them was referenced when
    /// it was hoisted
    replacements: Option<&'r Replacements<'alloc>>,
}

#[derive(Default)]
struct CollectorScope {
    is_var: bool,
    declared: HashSet<String>,
    /// resolved when leaving the scope, declarations below a reference still apply to it
    references: Vec<String>,
}

impl ExpressionCollectorVisitor<'_, '_> {
    /// `var`s belong to the function, the outermost scope if the node is inside one.
    fn declare(&mut self, names: impl IntoIterator<Item = String>, var: bool) {
        let Some(last) = self.scopes.len().checked_sub(1) else {
            return;
        };
        let idx = if var {
            self.scopes
                .iter()
                .rposition(|scope| scope.is_var)
                .unwrap_or(0)
        } else {
            last
        };
        self.scopes[idx].declared.extend(names);
    }

    /// Declarations declare their name in the outer scope, named expressions only inside them.
    fn visit_named(
        &mut self,
        id: Option<&oxc_ast::ast::BindingIdentifier>,
        declaration: bool,
        walk: impl FnOnce(&mut Self),
    ) {
        let Some(id) = id else {
            return walk(self);
        };
        let name = id.name.to_string();
        if declaration {
            self.declare([name], false);
            return walk(self);
        }
        self.scopes.push(CollectorScope {
            declared: HashSet::from([name]),
            ..Default::default()
        });
        walk(self);
        self.leave_scope();
    }
}

use oxc_ast::ast::Declaration;
use oxc_ast_visit::walk;
use oxc_syntax::scope::{ScopeFlags, ScopeId};

impl<'a> Visit<'a> for ExpressionCollectorVisitor<'_, '_> {
    fn visit_expression(&mut self, it: &Expression<'a>) {
        if self
            .replacements
            .is_some_and(|replacements| replacements.expressions.contains_key(&it.span()))
        {
            return;
        }
        walk::walk_expression(self, it);
    }

    fn enter_scope(&mut self, flags: ScopeFlags, _scope_id: &std::cell::Cell<Option<ScopeId>>) {
        self.scopes.push(CollectorScope {
            is_var: flags.is_var(),
            ..Default::default()
        });
    }
    fn leave_scope(&mut self) {
        let scope = self.scopes.pop().unwrap();
        let references = scope
            .references
            .into_iter()
            .filter(|name| !scope.declared.contains(name));
        match self.scopes.last_mut() {
            Some(parent) => parent.references.extend(references),
            None => self.references.extend(references),
        }
    }

    fn visit_variable_declaration(&mut self, it: &oxc_ast::ast::VariableDeclaration<'a>) {
        for declarator in &it.declarations {
            self.declare(binding_pattern_get_idents(&declarator.id), it.kind.is_var());
            self.visit_variable_declarator(declarator);
        }
    }
    fn visit_function(&mut self, it: &oxc_ast::ast::Function<'a>, flags: ScopeFlags) {
        self.visit_named(it.id.as_ref(), it.is_declaration(), |this| {
            walk::walk_function(this, it, flags)
        });
    }
    fn visit_declaration(&mut self, it: &Declaration<'a>) {
        // erased like types, e.g. `declare class A extends B {}` doesn't use `B`, `declare
        // function B(): void;` in a namespace doesn't shadow an outer `B`
        if is_ambient(it) {
            return;
        }
        walk::walk_declaration(self, it);
    }
    fn visit_class(&mut self, it: &oxc_ast::ast::Class<'a>) {
        self.visit_named(it.id.as_ref(), it.is_declaration(), |this| {
            walk::walk_class(this, it)
        });
    }
    fn visit_ts_namespace_declaration(&mut self, it: &oxc_ast::ast::TSNamespaceDeclaration<'a>) {
        self.visit_named(Some(&it.id), true, |this| {
            walk::walk_ts_namespace_declaration(this, it)
        });
    }
    fn visit_ts_enum_declaration(&mut self, it: &oxc_ast::ast::TSEnumDeclaration<'a>) {
        self.visit_named(Some(&it.id), true, |this| {
            walk::walk_ts_enum_declaration(this, it)
        });
    }
    fn visit_ts_enum_body(&mut self, it: &oxc_ast::ast::TSEnumBody<'a>) {
        // the walk enters the enum scope only after this, so declare the members in a scope of
        // their own instead of the outer one
        self.scopes.push(CollectorScope {
            declared: enum_member_names(it),
            ..Default::default()
        });
        walk::walk_ts_enum_body(self, it);
        self.leave_scope();
    }
    fn visit_ts_import_equals_declaration(
        &mut self,
        it: &oxc_ast::ast::TSImportEqualsDeclaration<'a>,
    ) {
        self.visit_named(Some(&it.id), true, |this| {
            walk::walk_ts_import_equals_declaration(this, it)
        });
    }
    fn visit_formal_parameter(&mut self, it: &oxc_ast::ast::FormalParameter<'a>) {
        self.declare(binding_pattern_get_idents(&it.pattern), false);
        walk::walk_formal_parameter(self, it);
    }
    fn visit_catch_parameter(&mut self, it: &oxc_ast::ast::CatchParameter<'a>) {
        self.declare(binding_pattern_get_idents(&it.pattern), false);
        walk::walk_catch_parameter(self, it);
    }
    // types are erased, the names in them (even values, e.g. `typeof a`) aren't evaluated
    fn visit_ts_type(&mut self, _it: &oxc_ast::ast::TSType<'a>) {}
    fn visit_ts_class_implements(&mut self, _it: &oxc_ast::ast::TSClassImplements<'a>) {}
    fn visit_ts_interface_declaration(&mut self, _it: &oxc_ast::ast::TSInterfaceDeclaration<'a>) {}
    fn visit_identifier_reference(&mut self, it: &oxc_ast::ast::IdentifierReference<'a>) {
        let name = it.name.to_string();
        match self.scopes.last_mut() {
            Some(scope) => scope.references.push(name),
            None => self.references.push(name),
        }
    }
}

/// `declare`d declarations don't exist at runtime.
pub fn is_ambient(declaration: &Declaration) -> bool {
    match declaration {
        Declaration::VariableDeclaration(declaration) => declaration.declare,
        Declaration::FunctionDeclaration(declaration) => declaration.declare,
        Declaration::ClassDeclaration(declaration) => declaration.declare,
        Declaration::TSEnumDeclaration(declaration) => declaration.declare,
        Declaration::TSNamespaceDeclaration(declaration) => declaration.declare,
        _ => false,
    }
}

/// The name of a namespace, enum or `import A = ...` declaration that exists at runtime, i.e.
/// isn't `declare`d or type-only.
pub fn ts_declaration_id<'b, 'a>(
    declaration: &'b Declaration<'a>,
) -> Option<&'b oxc_ast::ast::BindingIdentifier<'a>> {
    if is_ambient(declaration) {
        return None;
    }
    match declaration {
        Declaration::TSEnumDeclaration(declaration) => Some(&declaration.id),
        Declaration::TSImportEqualsDeclaration(declaration)
            if declaration.import_kind.is_value() =>
        {
            Some(&declaration.id)
        }
        Declaration::TSNamespaceDeclaration(declaration) => Some(&declaration.id),
        _ => None,
    }
}

/// Names of the top level values of a program that exist at runtime.
pub fn program_declared_values(statements: &[Statement]) -> HashSet<String> {
    let mut names = HashSet::new();

    for stmt in statements {
        let declaration = match stmt {
            Statement::ImportDeclaration(import) => {
                if import.import_kind.is_type() {
                    continue;
                }
                let specifiers = import.specifiers.iter().flatten();
                names.extend(
                    specifiers
                        .filter(|specifier| {
                            !matches!(specifier, oxc_ast::ast::ImportDeclarationSpecifier::ImportSpecifier(spec) if spec.import_kind.is_type())
                        })
                        .map(|specifier| specifier.name().to_string()),
                );
                continue;
            }
            Statement::ExportDeclaration(export) => Some(&export.declaration),
            stmt => stmt.as_declaration(),
        };

        names.extend(declaration.into_iter().flat_map(declared_values));
    }

    names
}

/// Names of the values a declaration declares, e.g. not `declare`d ones.
pub fn declared_values(declaration: &Declaration) -> Vec<String> {
    if is_ambient(declaration) {
        return Vec::new();
    }
    match declaration {
        Declaration::VariableDeclaration(declaration) => declaration
            .declarations
            .iter()
            .flat_map(|declarator| binding_pattern_get_idents(&declarator.id))
            .collect(),
        Declaration::FunctionDeclaration(function) => {
            function.id.iter().map(|id| id.name.to_string()).collect()
        }
        Declaration::ClassDeclaration(class) => {
            class.id.iter().map(|id| id.name.to_string()).collect()
        }
        declaration => ts_declaration_id(declaration)
            .map(|id| id.name.to_string())
            .into_iter()
            .collect(),
    }
}

/// Enum members can reference each other by name, e.g. `enum E { A = 1, B = A }`.
fn enum_member_names(body: &oxc_ast::ast::TSEnumBody) -> HashSet<String> {
    body.members
        .iter()
        .map(|member| member.id.static_name().display().to_string())
        .collect()
}

pub fn statement_get_references<'a>(statement: &Statement<'a>) -> Vec<String> {
    let mut visitor = ExpressionCollectorVisitor {
        ..Default::default()
    };
    visitor.visit_statement(statement);
    visitor.references
}

/// The references of the copies of a walked declaration, i.e. without the replaced expressions.
pub fn declaration_get_references<'a>(
    declaration: &Declaration<'a>,
    replacements: &Replacements,
) -> Vec<String> {
    let mut visitor = ExpressionCollectorVisitor {
        replacements: Some(replacements),
        ..Default::default()
    };
    visitor.visit_declaration(declaration);
    visitor.references
}

/// See `declaration_get_references`.
pub fn expression_get_references<'a>(
    expression: &Expression<'a>,
    replacements: &Replacements,
) -> Vec<String> {
    let mut visitor = ExpressionCollectorVisitor {
        replacements: Some(replacements),
        ..Default::default()
    };
    visitor.visit_expression(expression);
    visitor.references
}

/// See `declaration_get_references`, includes the pattern defaults.
pub fn variable_declarator_get_references<'a>(
    declarator: &VariableDeclarator<'a>,
    replacements: &Replacements,
) -> Vec<String> {
    let mut visitor = ExpressionCollectorVisitor {
        replacements: Some(replacements),
        ..Default::default()
    };
    visitor.visit_variable_declarator(declarator);
    visitor.references
}

/// See `declaration_get_references`.
pub fn function_get_references<'a>(
    function: &oxc_ast::ast::Function<'a>,
    replacements: &Replacements,
) -> Vec<String> {
    let mut visitor = ExpressionCollectorVisitor {
        replacements: Some(replacements),
        ..Default::default()
    };
    visitor.visit_function(function, ScopeFlags::Function);
    visitor.references
}

/// See `declaration_get_references`.
pub fn class_get_references<'a>(
    class: &oxc_ast::ast::Class<'a>,
    replacements: &Replacements,
) -> Vec<String> {
    let mut visitor = ExpressionCollectorVisitor {
        replacements: Some(replacements),
        ..Default::default()
    };
    visitor.visit_class(class);
    visitor.references
}

/// See `declaration_get_references`.
pub fn tagged_template_expression_get_references<'a>(
    it: &TaggedTemplateExpression<'a>,
    replacements: &Replacements,
) -> Vec<String> {
    let mut visitor = ExpressionCollectorVisitor {
        replacements: Some(replacements),
        ..Default::default()
    };
    visitor.visit_tagged_template_expression(it);
    visitor.references
}

/// Inserts `statement` before the first non-import statement, or at the end if there is none.
pub fn insert_after_imports<'alloc>(program: &mut Program<'alloc>, statement: Statement<'alloc>) {
    let insert_pos = program
        .body
        .iter()
        .position(|stmt| !matches!(stmt, Statement::ImportDeclaration(_)))
        .unwrap_or(program.body.len());
    program.body.insert(insert_pos, statement);
}

pub fn build_new_ast<'a>(allocator: &'a Allocator) -> oxc_parser::ParserReturn<'a> {
    let source_type = SourceType::tsx();

    Parser::new(allocator, "", source_type)
        .with_options(ParseOptions {
            parse_regular_expression: true,
            ..ParseOptions::default()
        })
        .parse()
}

/// Object the JSX of eval programs is compiled to (`<jsx_ref>.createElement`, `<jsx_ref>.Fragment`),
/// defined by the eval program wrapper.
pub fn eval_jsx_ref() -> String {
    format!("{PREFIX}_jsx")
}

/// Function the interpolations of eval programs are passed through, throws for values that would end
/// up as garbage in the CSS. Defined by the eval program wrapper.
pub fn eval_interpolation_ref() -> String {
    format!("{PREFIX}_interpolation")
}

/// Function returning the default export of a `require`d module, `require` doesn't have the interop
/// `import()` has. Defined by the eval program wrapper.
pub fn eval_default_export_ref() -> String {
    format!("{PREFIX}_default_export")
}

/// Function replacing the compiled away tags (`css`, ...) in eval programs, throws when one is used as
/// a value. Defined by the eval program wrapper.
pub fn eval_tag_value_ref() -> String {
    format!("{PREFIX}_tag_value")
}

/// Stands in for `import.meta`, which is a syntax error in the evaluated scripts. Defined by the eval
/// program wrapper.
pub fn eval_import_meta_ref() -> String {
    format!("{PREFIX}_import_meta")
}

/// Replaces `import.meta` with `eval_import_meta_ref`, returns whether there was any.
pub fn replace_import_meta<'a>(ast_builder: &AstBuilder<'a>, program: &mut Program<'a>) -> bool {
    struct Replacer<'b, 'a> {
        ast_builder: &'b AstBuilder<'a>,
        replaced: bool,
    }
    impl<'a> VisitMut<'a> for Replacer<'_, 'a> {
        fn visit_expression(&mut self, it: &mut Expression<'a>) {
            if let Expression::ImportMeta(meta) = it {
                *it = ast::build_identifier(self.ast_builder, meta.span, &eval_import_meta_ref());
                self.replaced = true;
                return;
            }
            oxc_ast_visit::walk_mut::walk_expression(self, it);
        }
    }
    let mut replacer = Replacer {
        ast_builder,
        replaced: false,
    };
    replacer.visit_program(program);
    replacer.replaced
}

/// Name for the classes of the styles in `property`: its key after `outer`, the name of the nearest
/// property or variable around it. Computed keys and keys that aren't valid in class names keep `outer`.
pub fn object_property_style_name(
    property: &ObjectProperty,
    outer: Option<&str>,
) -> Option<String> {
    let key = match &property.key {
        PropertyKey::StaticIdentifier(key) => key.name.as_str(),
        PropertyKey::StaticStringLiteral(key) => key.value.as_str().unwrap_or_default(),
        _ => "",
    };
    let is_valid = !key.starts_with('-') && is_identifier_name(&key.replace('-', "_"));
    match outer {
        _ if !is_valid => outer.map(str::to_string),
        Some(outer) => Some(format!("{outer}-{key}")),
        None => Some(key.to_string()),
    }
}

pub fn transpile_ts_to_js<'a>(allocator: &'a Allocator, program: &mut Program<'a>) {
    use oxc_semantic::SemanticBuilder;
    use oxc_transformer::{JsxOptions, JsxRuntime, TransformOptions, Transformer};

    // enums are lowered with the member values it computes
    let ret = SemanticBuilder::new().with_enum_eval(true).build(program);
    let scoping = ret.semantic.into_scoping();
    let jsx_ref = eval_jsx_ref();
    let options = TransformOptions {
        env: oxc_transformer::EnvOptions {
            module: oxc_transformer::Module::CommonJS,
            ..Default::default()
        },
        // the automatic runtime requires `react/jsx-runtime` at the top of the program, which fails
        // the evaluation even if the JSX never runs, e.g. in a referenced component
        jsx: JsxOptions {
            runtime: JsxRuntime::Classic,
            pragma: Some(format!("{jsx_ref}.createElement")),
            pragma_frag: Some(format!("{jsx_ref}.Fragment")),
            ..JsxOptions::default()
        },
        ..Default::default()
    };
    let t = Transformer::new(allocator, Path::new("test.tsx"), &options);
    t.build_with_scoping(scoping, program);
}

/// `let { remote_name: local_name } = require(source)` or `await import(source)`, binds the whole
/// module if `remote_name` is `None`. The default export of a `require`d module goes through
/// `eval_default_export_ref`.
pub fn make_node_module_import<'a>(
    ast_builder: &AstBuilder<'a>,
    use_require: bool,
    local_name: &str,
    remote_name: Option<&str>,
    source: &str,
    span: Span,
) -> Statement<'a> {
    let local = BindingPattern::new_binding_identifier(
        span,
        Ident::from_str_in(local_name, ast_builder),
        ast_builder,
    );
    let required_default = use_require && remote_name == Some("default");
    let binding_pattern = match remote_name {
        _ if required_default => local,
        Some(remote_name) => BindingPattern::new_object_pattern(
            span,
            [BindingProperty::new(
                span,
                // e.g. `import { "a-b" as c }`
                if is_identifier_name(remote_name) {
                    PropertyKey::new_static_identifier(
                        span,
                        Ident::from_str_in(remote_name, ast_builder),
                        ast_builder,
                    )
                } else {
                    PropertyKey::new_static_string_literal(
                        span,
                        Str::from_str_in(remote_name, ast_builder),
                        None,
                        ast_builder,
                    )
                },
                local,
                remote_name == local_name,
                ast_builder,
            )],
            None,
            ast_builder,
        ),
        None => local,
    };
    let module = if use_require {
        Expression::new_call_expression(
            span,
            Expression::new_identifier(span, "require", ast_builder),
            None,
            [Argument::new_string_literal(
                span,
                Str::from_str_in(source, ast_builder),
                None,
                ast_builder,
            )],
            false,
            ast_builder,
        )
    } else {
        Expression::new_await_expression(
            span,
            Expression::new_import_expression(
                span,
                ast::build_string(ast_builder, span, &import_specifier(source)),
                None,
                None,
                ast_builder,
            ),
            ast_builder,
        )
    };
    let module = if required_default {
        Expression::new_call_expression(
            span,
            ast::build_identifier(ast_builder, span, &eval_default_export_ref()),
            None,
            [Argument::from(module)],
            false,
            ast_builder,
        )
    } else {
        module
    };
    Statement::new_variable_declaration(
        span,
        VariableDeclarationKind::Let,
        [ast::build_variable_declarator_pattern(
            ast_builder,
            span,
            binding_pattern,
            module,
        )],
        false,
        ast_builder,
    )
}

/// `import()` specifier of a resolved module, absolute paths become file URLs like Node's
/// `pathToFileURL` does, `import()` reads them as URLs (`#`, `?` and `%` in paths, Windows drive
/// letters as the scheme). Other specifiers (e.g. builtins) are kept.
fn import_specifier(source: &str) -> String {
    let bytes = source.as_bytes();
    let windows_drive = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'/' | b'\\');
    let (prefix, path) = if windows_drive {
        ("file:///", source.replace('\\', "/"))
    } else if let Some(unc) = source.strip_prefix("\\\\") {
        // `\\server\share\...`
        ("file://", unc.replace('\\', "/"))
    } else if source.starts_with('/') {
        ("file://", source.to_string())
    } else {
        return source.to_string();
    };

    let mut url = prefix.to_string();
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/:@!$&'()*+,;=".contains(&byte) {
            url.push(byte as char);
        } else {
            url.push_str(&format!("%{byte:02X}"));
        }
    }
    url
}

pub fn trim_whitespace<'alloc>(
    ast_builder: &AstBuilder<'alloc>,
    quasis: &mut oxc_allocator::Vec<'alloc, TemplateElement<'alloc>>,
) {
    const WHITESPACE: [char; 4] = [' ', '\n', '\r', '\t'];
    if !quasis.is_empty() {
        let last_idx = quasis.len() - 1;
        let trimmed_first = quasis[0].value.raw.trim_start_matches(WHITESPACE);
        quasis[0].value.raw = Str::from_str_in(trimmed_first, ast_builder);
        let raw = quasis[last_idx].value.raw.as_str();
        let mut trimmed = raw.trim_end_matches(WHITESPACE);
        // keep the whitespace of a trailing CSS escape like `\ `
        if trimmed.len() < raw.len()
            && trimmed.chars().rev().take_while(|c| *c == '\\').count() % 2 == 1
        {
            trimmed = &raw[..trimmed.len() + 1];
        }
        quasis[last_idx].value.raw = Str::from_str_in(trimmed, ast_builder);
    }
}

/// Displays a string as a JS string literal. Rust's `{:?}` isn't one: its `\0` followed by a
/// digit is a legacy octal escape, a syntax error in strict mode.
pub struct JsString<'a>(pub &'a str);

impl std::fmt::Display for JsString<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use std::fmt::Write;

        f.write_char('"')?;
        for c in self.0.chars() {
            match c {
                '\0' => f.write_str("\\x00")?,
                '\'' => f.write_char(c)?,
                // the remaining escapes (`\"`, `\n`, `\u{…}`, ...) are valid JS
                _ => write!(f, "{}", c.escape_debug())?,
            }
        }
        f.write_char('"')
    }
}

/// Escapes the quasis of a tagged template so that, re-emitted as an untagged template, they
/// evaluate to the raw text as written. Otherwise CSS escapes like `\2014` or `\f101` would be
/// interpreted as JS escapes (or be a syntax error).
pub fn escape_raw_quasis<'alloc>(
    ast_builder: &AstBuilder<'alloc>,
    quasis: &mut oxc_allocator::Vec<'alloc, TemplateElement<'alloc>>,
) {
    for quasi in quasis.iter_mut() {
        let raw = quasi.value.raw;
        if !raw.contains('\\') {
            quasi.value.cooked = Some(raw.into());
            continue;
        }

        let mut escaped = String::with_capacity(raw.len() + 8);
        let mut chars = raw.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '\\' {
                escaped.push_str("\\\\");
                // keep `` \` `` and `\$` escaped, they can't appear unescaped in a template
                if let Some('`' | '$') = chars.peek() {
                    escaped.push('\\');
                }
            } else {
                escaped.push(c);
            }
        }

        quasi.value.cooked = Some(raw.into());
        quasi.value.raw = Str::from_str_in(&escaped, ast_builder);
    }
}

/// What the copies of declarations get rewritten to, keyed by the span of the original node.
#[derive(Default)]
pub struct Replacements<'alloc> {
    /// e.g. a `css` template becomes the variable it's hoisted to, so does the wrapper of a
    /// styled component, it has the span of its template
    pub expressions: HashMap<Span, Expression<'alloc>>,
    /// a nested declaration included on its own becomes a variable pointing to it, so the
    /// enclosing one doesn't evaluate it a second time, e.g. a namespace inside a namespace
    pub declarations: HashMap<Span, Declaration<'alloc>>,
}

impl Replacements<'_> {
    fn is_empty(&self) -> bool {
        self.expressions.is_empty() && self.declarations.is_empty()
    }
}

/// The replacements are kept, each copy of a declaration needs them, e.g. a nested class is
/// included on its own and as part of the function declaring it.
struct SpanReplacer<'a, 'alloc> {
    ast_builder: &'a AstBuilder<'alloc>,
    replacements: &'a Replacements<'alloc>,
}

pub fn replace_in_expression_using_spans<'alloc>(
    ast_builder: &AstBuilder<'alloc>,
    expression: &mut Expression<'alloc>,
    replacements: &Replacements<'alloc>,
) {
    if replacements.is_empty() {
        return;
    }

    SpanReplacer {
        ast_builder,
        replacements,
    }
    .visit_expression(expression);
}

pub fn replace_in_variable_declarator_using_spans<'alloc>(
    ast_builder: &AstBuilder<'alloc>,
    declarator: &mut VariableDeclarator<'alloc>,
    replacements: &Replacements<'alloc>,
) {
    if replacements.is_empty() {
        return;
    }

    SpanReplacer {
        ast_builder,
        replacements,
    }
    .visit_variable_declarator(declarator);
}

pub fn replace_in_function_using_spans<'alloc>(
    ast_builder: &AstBuilder<'alloc>,
    function: &mut oxc_ast::ast::Function<'alloc>,
    replacements: &Replacements<'alloc>,
) {
    if replacements.is_empty() {
        return;
    }

    SpanReplacer {
        ast_builder,
        replacements,
    }
    .visit_function(function, ScopeFlags::Function);
}

pub fn replace_in_class_body_using_spans<'alloc>(
    ast_builder: &AstBuilder<'alloc>,
    class_body: &mut ClassBody<'alloc>,
    replacements: &Replacements<'alloc>,
) {
    if replacements.is_empty() {
        return;
    }

    SpanReplacer {
        ast_builder,
        replacements,
    }
    .visit_class_body(class_body);
}

pub fn replace_in_declaration_using_spans<'alloc>(
    ast_builder: &AstBuilder<'alloc>,
    declaration: &mut Declaration<'alloc>,
    replacements: &Replacements<'alloc>,
) {
    if replacements.is_empty() {
        return;
    }

    SpanReplacer {
        ast_builder,
        replacements,
    }
    .visit_declaration(declaration);
}

impl<'a, 'alloc> VisitMut<'alloc> for SpanReplacer<'a, 'alloc> {
    fn visit_expression(&mut self, it: &mut Expression<'alloc>) {
        if let Some(replacement) = self.replacements.expressions.get(&it.span()) {
            *it = replacement.clone_in(self.ast_builder.allocator());
            return;
        }

        oxc_ast_visit::walk_mut::walk_expression(self, it);
    }

    fn visit_declaration(&mut self, it: &mut Declaration<'alloc>) {
        if let Some(replacement) = self.replacements.declarations.get(&it.span()) {
            *it = replacement.clone_in(self.ast_builder.allocator());
            return;
        }

        oxc_ast_visit::walk_mut::walk_declaration(self, it);
    }
}

struct IdentifierReplacer<'a, 'alloc, F>
where
    F: Fn(&str) -> Option<String>,
{
    ast_builder: &'a AstBuilder<'alloc>,
    get_replacement: &'a F,
    /// names declared by the namespaces, enums and named function/class expressions being visited.
    /// The own name of an expression is its `.name`, uses inside refer to it. For the others,
    /// their members are observable by name, e.g. `export const gap` inside a namespace is `N.gap`. Only the top-level
    /// declarations of a namespace block are collected, a `var` in a nested block (hoisted to the
    /// namespace's function scope) is still renamed. That's harmless: all its uses are inside the
    /// namespace's wrapper function and renamed consistently, and it can't be exported.
    shadowed: Vec<HashSet<String>>,
}

pub fn replace_in_expression_using_identifiers<'alloc, F>(
    ast_builder: &AstBuilder<'alloc>,
    expression: &mut Expression<'alloc>,
    get_replacement: &F,
) where
    F: Fn(&str) -> Option<String>,
{
    IdentifierReplacer {
        ast_builder,
        get_replacement,
        shadowed: vec![],
    }
    .visit_expression(expression);
}

pub fn replace_in_variable_declarator_using_identifiers<'alloc, F>(
    ast_builder: &AstBuilder<'alloc>,
    declarator: &mut VariableDeclarator<'alloc>,
    get_replacement: &F,
) where
    F: Fn(&str) -> Option<String>,
{
    IdentifierReplacer {
        ast_builder,
        get_replacement,
        shadowed: vec![],
    }
    .visit_variable_declarator(declarator);
}

pub fn replace_in_function_using_identifiers<'alloc, F>(
    ast_builder: &AstBuilder<'alloc>,
    function: &mut oxc_ast::ast::Function<'alloc>,
    get_replacement: &F,
) where
    F: Fn(&str) -> Option<String>,
{
    IdentifierReplacer {
        ast_builder,
        get_replacement,
        shadowed: vec![],
    }
    .visit_function(function, ScopeFlags::Function);
}

pub fn replace_in_class_using_identifiers<'alloc, F>(
    ast_builder: &AstBuilder<'alloc>,
    class: &mut oxc_ast::ast::Class<'alloc>,
    get_replacement: &F,
) where
    F: Fn(&str) -> Option<String>,
{
    IdentifierReplacer {
        ast_builder,
        get_replacement,
        shadowed: vec![],
    }
    .visit_class(class);
}

pub fn replace_in_declaration_using_identifiers<'alloc, F>(
    ast_builder: &AstBuilder<'alloc>,
    declaration: &mut Declaration<'alloc>,
    get_replacement: &F,
) where
    F: Fn(&str) -> Option<String>,
{
    IdentifierReplacer {
        ast_builder,
        get_replacement,
        shadowed: vec![],
    }
    .visit_declaration(declaration);
}

impl<'a, 'alloc, F> VisitMut<'alloc> for IdentifierReplacer<'a, 'alloc, F>
where
    F: Fn(&str) -> Option<String>,
{
    fn visit_identifier_reference(&mut self, it: &mut oxc_ast::ast::IdentifierReference<'alloc>) {
        if let Some(replacement) = self.replacement(&it.name) {
            it.name = Ident::from_str_in(&replacement, self.ast_builder);
        }
    }

    fn visit_binding_identifier(&mut self, it: &mut oxc_ast::ast::BindingIdentifier<'alloc>) {
        if let Some(replacement) = self.replacement(&it.name) {
            it.name = Ident::from_str_in(&replacement, self.ast_builder);
        }
    }

    fn visit_function(&mut self, it: &mut oxc_ast::ast::Function<'alloc>, flags: ScopeFlags) {
        let name = it.is_expression().then_some(it.id.as_ref()).flatten();
        self.shadowed
            .push(name.iter().map(|id| id.name.to_string()).collect());
        oxc_ast_visit::walk_mut::walk_function(self, it, flags);
        self.shadowed.pop();
    }

    fn visit_class(&mut self, it: &mut oxc_ast::ast::Class<'alloc>) {
        let name = it.is_expression().then_some(it.id.as_ref()).flatten();
        self.shadowed
            .push(name.iter().map(|id| id.name.to_string()).collect());
        oxc_ast_visit::walk_mut::walk_class(self, it);
        self.shadowed.pop();
    }

    fn visit_variable_declarator(&mut self, it: &mut VariableDeclarator<'alloc>) {
        if let Some(init) = &mut it.init {
            self.keep_inferred_name(&it.id, init);
        }
        oxc_ast_visit::walk_mut::walk_variable_declarator(self, it);
    }

    fn visit_assignment_pattern(&mut self, it: &mut oxc_ast::ast::AssignmentPattern<'alloc>) {
        self.keep_inferred_name(&it.left, &mut it.right);
        oxc_ast_visit::walk_mut::walk_assignment_pattern(self, it);
    }

    fn visit_ts_module_block(&mut self, it: &mut oxc_ast::ast::TSModuleBlock<'alloc>) {
        self.shadowed.push(program_declared_values(&it.body));
        oxc_ast_visit::walk_mut::walk_ts_module_block(self, it);
        self.shadowed.pop();
    }

    fn visit_ts_enum_body(&mut self, it: &mut oxc_ast::ast::TSEnumBody<'alloc>) {
        self.shadowed.push(enum_member_names(it));
        oxc_ast_visit::walk_mut::walk_ts_enum_body(self, it);
        self.shadowed.pop();
    }
}

impl<'a, 'alloc, F> IdentifierReplacer<'a, 'alloc, F>
where
    F: Fn(&str) -> Option<String>,
{
    fn replacement(&self, name: &str) -> Option<String> {
        if self.shadowed.iter().any(|names| names.contains(name)) {
            return None;
        }
        (self.get_replacement)(name)
    }

    /// An anonymous function or class is named after the variable it's assigned to, which would be
    /// the replacement.
    fn keep_inferred_name(&self, pattern: &BindingPattern<'alloc>, value: &mut Expression<'alloc>) {
        // `{ __proto__: value }` sets the prototype
        if let BindingPattern::BindingIdentifier(id) = pattern
            && id.name != "__proto__"
            && self.replacement(&id.name).is_some()
        {
            name_anonymous_expression(self.ast_builder, &id.name, value);
        }
    }
}

/// Names anonymous functions and classes, other expressions are left as they are.
pub fn name_anonymous_expression<'alloc>(
    ast_builder: &AstBuilder<'alloc>,
    name: &str,
    value: &mut Expression<'alloc>,
) {
    if value
        .get_inner_expression()
        .is_anonymous_function_definition()
    {
        let function = value.take_in(ast_builder).into_inner_expression();
        *value = ast::build_named_expression(ast_builder, name, function);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reexport_local_names_are_unique_identifiers() {
        let names = ["a_b", "a-b", "a$2d$b", "default"].map(reexport_local_name);
        assert_eq!(
            names,
            [
                format!("{PREFIX}_reexport_a_b"),
                format!("{PREFIX}_reexport_a$2d$b"),
                format!("{PREFIX}_reexport_a$24$2d$24$b"),
                format!("{PREFIX}_reexport_default"),
            ]
        );
    }

    #[test]
    fn node_module_imports() {
        let allocator = Allocator::default();
        let ast_builder = AstBuilder::new(&allocator);
        let import = |use_require, remote_name| {
            let source_type = oxc_span::SourceType::mjs();
            let mut program = Parser::new(&allocator, "", source_type).parse().program;
            program.body.push(make_node_module_import(
                &ast_builder,
                use_require,
                "b",
                remote_name,
                "lib",
                Span::default(),
            ));
            oxc_codegen::Codegen::new().build(&program).code
        };
        assert_eq!(import(true, Some("b")), "let { b } = require(\"lib\");\n");
        assert_eq!(
            import(true, Some("a")),
            "let { a: b } = require(\"lib\");\n"
        );
        assert_eq!(
            import(true, Some("a-b")),
            "let { \"a-b\": b } = require(\"lib\");\n"
        );
        assert_eq!(
            import(true, Some("default")),
            format!("let b = {}(require(\"lib\"));\n", eval_default_export_ref())
        );
        assert_eq!(
            import(false, Some("default")),
            "let { default: b } = await import(\"lib\");\n"
        );
        assert_eq!(import(false, None), "let b = await import(\"lib\");\n");
    }

    #[test]
    fn import_specifiers_of_absolute_paths_are_file_urls() {
        assert_eq!(import_specifier("node:fs"), "node:fs");
        assert_eq!(import_specifier("fs"), "fs");
        assert_eq!(
            import_specifier("/a/node_modules/lib/index.js"),
            "file:///a/node_modules/lib/index.js"
        );
        assert_eq!(
            import_specifier("/a#b/c%41d/e?f g\\h/ü.js"),
            "file:///a%23b/c%2541d/e%3Ff%20g%5Ch/%C3%BC.js"
        );
        assert_eq!(import_specifier("C:/a/lib.js"), "file:///C:/a/lib.js");
        assert_eq!(
            import_specifier("C:\\a b\\lib.js"),
            "file:///C:/a%20b/lib.js"
        );
        assert_eq!(
            import_specifier("\\\\server\\share\\lib.js"),
            "file://server/share/lib.js"
        );
    }

    #[test]
    fn insert_after_imports_appends_to_imports_only_body() {
        let allocator = Allocator::default();
        let insert = |code: &str| {
            let source_type = oxc_span::SourceType::mjs();
            let mut program = Parser::new(&allocator, code, source_type).parse().program;
            let statement = Parser::new(&allocator, "import \"new\";", source_type)
                .parse()
                .program
                .body
                .remove(0);
            insert_after_imports(&mut program, statement);
            oxc_codegen::Codegen::new().build(&program).code
        };
        assert_eq!(insert(""), "import \"new\";\n");
        assert_eq!(insert("import \"a\";"), "import \"a\";\nimport \"new\";\n");
        assert_eq!(
            insert("import \"a\";\nlet b;"),
            "import \"a\";\nimport \"new\";\nlet b;\n"
        );
    }

    #[test]
    fn trim_whitespace_trims_template_ends() {
        let allocator = Allocator::default();
        let ast_builder = AstBuilder::new(&allocator);
        let trim = |code: &str| {
            let source_type = oxc_span::SourceType::mjs();
            let program = Parser::new(&allocator, code, source_type).parse().program;
            let Some(Statement::ExpressionStatement(statement)) = program.body.into_iter().next()
            else {
                unreachable!()
            };
            let Expression::TemplateLiteral(template) = statement.unbox().expression else {
                unreachable!()
            };
            let mut quasis = template.unbox().quasis;
            trim_whitespace(&ast_builder, &mut quasis);
            quasis
                .iter()
                .map(|q| q.value.raw.to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(trim("`\n  a: b;\n  `"), ["a: b;"]);
        assert_eq!(trim("`\n  ${x} \n ${y}\t\n  `"), ["", " \n ", ""]);
        assert_eq!(trim("`.a\\ \n`"), [".a\\ "]);
        assert_eq!(trim("`.a\\\\ \n`"), [".a\\\\"]);
    }

    #[test]
    fn escape_raw_quasis_preserves_raw_text() {
        let allocator = Allocator::default();
        let ast_builder = AstBuilder::new(&allocator);
        let source_type = oxc_span::SourceType::mjs();
        let parse = |code: &str| {
            let program = Parser::new(&allocator, allocator.alloc_str(code), source_type).parse();
            assert!(
                program.diagnostics.is_empty(),
                "{code}: {:?}",
                program.diagnostics
            );
            let Some(Statement::ExpressionStatement(statement)) =
                program.program.body.into_iter().next()
            else {
                unreachable!()
            };
            statement.unbox().expression
        };
        // re-emits a tagged template's escaped quasis as an untagged template, the re-parsed
        // template must evaluate to the raw text as written
        let check = |code: &str| {
            let Expression::TaggedTemplateExpression(tagged) = parse(&format!("css{code}")) else {
                unreachable!()
            };
            let mut template = tagged.unbox().quasi;
            let raws = template
                .quasis
                .iter()
                .map(|q| q.value.raw.to_string())
                .collect::<Vec<_>>();
            escape_raw_quasis(&ast_builder, &mut template.quasis);
            let mut program = Parser::new(&allocator, "", source_type).parse().program;
            program.body.push(Statement::new_expression_statement(
                Span::default(),
                Expression::new_template_literal(
                    Span::default(),
                    template.quasis,
                    template.expressions,
                    &ast_builder,
                ),
                &ast_builder,
            ));
            let output = oxc_codegen::Codegen::new().build(&program).code;
            let Expression::TemplateLiteral(template) = parse(&output) else {
                unreachable!()
            };
            let cooked = template
                .quasis
                .iter()
                .map(|q| q.value.cooked.unwrap().as_str().unwrap().to_string())
                .collect::<Vec<_>>();
            assert_eq!(cooked, raws, "{output}");
        };
        check("`a: b;`");
        // CSS escapes that are invalid or different JS escapes
        check(r#"`content: "\2014\f101\x\u{zz}\0";`"#);
        check(r"`\\`");
        check(r"`a\`b`");
        check(r"`\${a}\$b`");
        check(r"`\\${a}\\`");
        check("`a\\\nb`");
        check(r"`$${a}\$`");
    }

    #[test]
    fn js_string_is_a_strict_mode_string_literal() {
        assert_eq!(
            JsString("a\x001'\"\\\n\u{1}é").to_string(),
            r#""a\x001'\"\\\n\u{1}é""#
        );
    }

    #[test]
    fn style_names_of_object_properties() {
        let allocator = Allocator::default();
        let code = "({ Card, 'my-card': 1, $el: 1, 'Input': 1, 'a b': 1, '-1': 1, 1: 1, ['Computed']: 1 })";
        let program = Parser::new(&allocator, code, SourceType::tsx())
            .parse()
            .program;
        let Statement::ExpressionStatement(statement) = &program.body[0] else {
            panic!()
        };
        let Expression::ObjectExpression(object) = statement.expression.without_parentheses()
        else {
            panic!()
        };
        let names = |outer| {
            let properties = object.properties.iter();
            properties
                .map(|property| object_property_style_name(property.as_property().unwrap(), outer))
                .collect::<Vec<_>>()
        };

        assert_eq!(
            names(Some("ui")).into_iter().flatten().collect::<Vec<_>>(),
            [
                "ui-Card",
                "ui-my-card",
                "ui-$el",
                "ui-Input",
                "ui",
                "ui",
                "ui",
                "ui"
            ]
        );
        assert_eq!(names(None)[0].as_deref(), Some("Card"));
        assert_eq!(names(None)[7], None);
    }
}
