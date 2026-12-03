use crate::library_references::{LibraryExport, LibraryReferences};
use crate::{styled_component_transformer::*, *};
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, ArrowFunctionBody, BindingPattern, JSXAttributeItem,
    JSXElementName,
};

const SPLIT_PROPS_LOCAL_NAME: &str = "__styleThis__splitProps";

#[derive(Default)]
struct SolidJs {
    uses_split_props: bool,
}

impl<'alloc> StyledFramework<'alloc> for SolidJs {
    const STYLED: LibraryExport = LibraryExport::SolidStyled;
    const CLASS_PROP_NAME: &'static str = "class";

    fn build_component(
        &mut self,
        base: &StyledComponentTransformer<'_, 'alloc>,
        span: oxc_span::Span,
        name: JSXElementName<'alloc>,
        filter_props: bool,
        style_attribute: Option<JSXAttributeItem<'alloc>>,
    ) -> Expression<'alloc> {
        let ast_builder = base.ast_builder;
        self.uses_split_props |= filter_props;

        // const [, __styleThis__rest] = __styleThis__splitProps(__styleThis__props, ["styleProps"]);
        let split_props_statement = filter_props.then(|| {
            Statement::new_variable_declaration(
                span,
                VariableDeclarationKind::Const,
                [ast::build_variable_declarator_pattern(
                    ast_builder,
                    span,
                    BindingPattern::new_array_pattern(
                        span,
                        [
                            None,
                            Some(BindingPattern::new_binding_identifier(
                                span,
                                REST_PROPS_LOCAL_NAME,
                                ast_builder,
                            )),
                        ],
                        None,
                        ast_builder,
                    ),
                    Expression::new_call_expression(
                        span,
                        Expression::new_identifier(span, SPLIT_PROPS_LOCAL_NAME, ast_builder),
                        None,
                        [
                            Argument::new_identifier(span, PROPS_LOCAL_NAME, ast_builder),
                            Argument::new_array_expression(
                                span,
                                [ArrayExpressionElement::new_string_literal(
                                    span,
                                    "styleProps",
                                    None,
                                    ast_builder,
                                )],
                                ast_builder,
                            ),
                        ],
                        false,
                        ast_builder,
                    ),
                )],
                false,
                ast_builder,
            )
        });

        let mut attributes = vec![
            base.build_spread_attribute(span, spread_props_identifier(filter_props)),
            base.build_class_attribute(span, PROPS_LOCAL_NAME),
        ];
        attributes.extend(style_attribute);

        let jsx_element_expression = base.build_jsx_element(span, name, attributes);

        let mut component_body_statements = Vec::from_iter(split_props_statement);
        component_body_statements.push(Statement::new_return_statement(
            span,
            Some(jsx_element_expression),
            ast_builder,
        ));

        Expression::new_arrow_function_expression(
            span,
            false,
            None,
            base.build_arrow_params(span, &[PROPS_LOCAL_NAME]),
            None,
            ArrowFunctionBody::new_function_body(
                span,
                ArenaVec::new_in(ast_builder),
                ArenaVec::from_iter_in(component_body_statements, ast_builder),
                ast_builder,
            ),
            ast_builder,
        )
    }

    fn insert_imports(
        &self,
        ast_builder: &AstBuilder<'alloc>,
        program: &mut Program<'alloc>,
        _component_count: usize,
    ) {
        if self.uses_split_props {
            insert_named_import(
                ast_builder,
                program,
                "splitProps",
                SPLIT_PROPS_LOCAL_NAME,
                "solid-js",
            );
        }
    }
}

pub fn solid_js_prepass<'alloc>(
    ast_builder: &AstBuilder<'alloc>,
    references: &LibraryReferences,
    filepath: String,
    program: &mut Program<'alloc>,
) -> ClassDisplayNames {
    styled_prepass(
        SolidJs::default(),
        ast_builder,
        references,
        filepath,
        program,
    )
}
