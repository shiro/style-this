use crate::compiler::{evaluate_program, resolve_virtual_modules_with_error};

pub use crate::compiler::{TransformError, Transformer};
use crate::utils::transformed_source_type;
use crate::*;
use oxc_allocator::Allocator;
use oxc_parser::{ParseOptions, Parser};
use std::collections::HashSet;
use wasm_bindgen_futures::spawn_local;

#[wasm_bindgen]
impl Transformer {
    /// * `load_file` - Overrides the transformer's `loadFile` for this transform and all of its
    /// dependency evaluations, e.g. to resolve within the calling plugin context.
    /// * `on_warning` - Receives the warnings of this transform and of its dependency evaluations,
    /// the latter may come after the transform resolved.
    pub async fn transform(
        &self,
        code: String,
        filepath: String,
        skip_css_eval: bool,
        load_file: Option<js_sys::Function>,
        on_warning: Option<js_sys::Function>,
    ) -> Result<Option<JsValue>, TransformError> {
        let mut _self = self.clone();
        if let Some(load_file) = load_file {
            _self.load_file = load_file;
        }
        _self.on_warning = on_warning;
        let (tx, rx) = futures::channel::oneshot::channel();

        spawn_local(async move {
            let allocator = Allocator::default();
            let ast_builder = AstBuilder::new(&allocator);

            let report = |tx: futures::channel::oneshot::Sender<_>, err: TransformError| {
                resolve_virtual_modules_with_error(&_self, &filepath, &err);
                let _ = tx.send(Err(err));
            };

            let Some(source_type) = transformed_source_type(&filepath) else {
                report(
                    tx,
                    TransformError::UnknownExtension {
                        filepath: filepath.clone(),
                        row: 1,
                        column: 1,
                    },
                );
                return;
            };

            let mut ast = Parser::new(&allocator, &code, source_type)
                .with_options(ParseOptions {
                    parse_regular_expression: true,
                    ..ParseOptions::default()
                })
                .parse();

            if ast.fatal_error {
                report(
                    tx,
                    TransformError::parse_failed(filepath.clone(), &code, &ast),
                );
                return;
            }

            // entrypoints report errors through `tx` and their virtual modules
            let _ = evaluate_program(
                &ast_builder,
                &_self,
                true,
                &_self.cwd,
                filepath.clone(),
                None,
                &code,
                &mut ast.program,
                HashSet::new(),
                Some(tx),
                skip_css_eval,
                &[],
            )
            .await;
        });

        rx.await.unwrap()
    }
}
