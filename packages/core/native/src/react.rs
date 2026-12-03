use crate::library_references::{LibraryExport, LibraryReferences};
use crate::{styled_component_transformer::*, *};
use oxc_ast::ast::{
    Argument, ArrowFunctionBody, BindingPattern, BindingProperty, BindingRestElement,
    JSXAttributeItem, JSXAttributeName, JSXAttributeValue, JSXElementName, JSXExpression,
};

const FORWARD_REF_LOCAL_NAME: &str = "__styleThis__forwardRef";
const REF_LOCAL_NAME: &str = "__styleThis__ref";

struct React;

impl<'alloc> StyledFramework<'alloc> for React {
    const STYLED: LibraryExport = LibraryExport::ReactStyled;
    const CLASS_PROP_NAME: &'static str = "className";

    fn build_component(
        &mut self,
        base: &StyledComponentTransformer<'_, 'alloc>,
        span: oxc_span::Span,
        name: JSXElementName<'alloc>,
        filter_props: bool,
        style_attribute: Option<JSXAttributeItem<'alloc>>,
    ) -> Expression<'alloc> {
        let ast_builder = base.ast_builder;
        let spread_identifier = spread_props_identifier(filter_props);

        let mut attributes = vec![
            base.build_spread_attribute(span, spread_identifier),
            // ref={ref}
            JSXAttributeItem::new_attribute(
                span,
                JSXAttributeName::new_identifier(span, "ref", ast_builder),
                Some(JSXAttributeValue::new_expression_container(
                    span,
                    JSXExpression::new_identifier(span, REF_LOCAL_NAME, ast_builder),
                    ast_builder,
                )),
                ast_builder,
            ),
            base.build_class_attribute(span, spread_identifier),
        ];
        attributes.extend(style_attribute);

        let jsx_element_expression = base.build_jsx_element(span, name, attributes);

        // the component has a block body when filtering props
        let component_body = if filter_props {
            // const { styleProps: __styleThis__styleProps, ...__styleThis__rest } = __styleThis__props;
            let destructure_statement = Statement::new_variable_declaration(
                span,
                VariableDeclarationKind::Const,
                [ast::build_variable_declarator_pattern(
                    ast_builder,
                    span,
                    BindingPattern::new_object_pattern(
                        span,
                        [BindingProperty::new(
                            span,
                            PropertyKey::new_static_identifier(span, "styleProps", ast_builder),
                            BindingPattern::new_binding_identifier(
                                span,
                                "__styleThis__styleProps",
                                ast_builder,
                            ),
                            false,
                            ast_builder,
                        )],
                        Some(BindingRestElement::boxed(
                            span,
                            BindingPattern::new_binding_identifier(
                                span,
                                REST_PROPS_LOCAL_NAME,
                                ast_builder,
                            ),
                            ast_builder,
                        )),
                        ast_builder,
                    ),
                    Expression::new_identifier(span, PROPS_LOCAL_NAME, ast_builder),
                )],
                false,
                ast_builder,
            );
            ArrowFunctionBody::new_function_body(
                span,
                ArenaVec::new_in(ast_builder),
                ArenaVec::from_array_in(
                    [
                        destructure_statement,
                        Statement::new_return_statement(
                            span,
                            Some(jsx_element_expression),
                            ast_builder,
                        ),
                    ],
                    ast_builder,
                ),
                ast_builder,
            )
        } else {
            ArrowFunctionBody::from(jsx_element_expression)
        };

        // forwardRef((props, ref) => ...)
        Expression::new_call_expression(
            span,
            Expression::new_identifier(span, FORWARD_REF_LOCAL_NAME, ast_builder),
            None,
            [Argument::new_arrow_function_expression(
                span,
                false,
                None,
                base.build_arrow_params(span, &[PROPS_LOCAL_NAME, REF_LOCAL_NAME]),
                None,
                component_body,
                ast_builder,
            )],
            false,
            ast_builder,
        )
    }

    fn insert_imports(
        &self,
        ast_builder: &AstBuilder<'alloc>,
        program: &mut Program<'alloc>,
        component_count: usize,
    ) {
        if component_count > 0 {
            insert_named_import(
                ast_builder,
                program,
                "forwardRef",
                FORWARD_REF_LOCAL_NAME,
                "react",
            );
        }
    }
}

pub fn react_prepass<'alloc>(
    ast_builder: &AstBuilder<'alloc>,
    references: &LibraryReferences,
    filepath: String,
    program: &mut Program<'alloc>,
) -> ClassDisplayNames {
    styled_prepass(React, ast_builder, references, filepath, program)
}
