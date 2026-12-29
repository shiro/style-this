use crate::error_mapping::get_pos_from_offset;
use oxc_parser::ParserReturn;
use thiserror::Error;
use wasm_bindgen::prelude::*;

#[derive(Error, Debug)]
pub enum TransformError {
    #[error("failed to parse program: {message}")]
    RawParseFailed {
        message: String,
        filepath: String,
        row: usize,
        column: usize,
    },
    #[error("failed to determine program type from extension '{filepath}'")]
    UnknownExtension {
        filepath: String,
        row: usize,
        column: usize,
    },
    #[error("failed to run program '{filepath}'{}", program.as_ref().map(|p| format!("\n{p}")).unwrap_or_default())]
    EvaluationFailed {
        filepath: String,
        program: Option<String>,
        cause: JsValue,
    },
    #[error("failed to read file '{filepath}'")]
    ReadFileError { filepath: String, cause: JsValue },
    #[error("failed to resolve the virtual module imports of '{filepath}'")]
    ResolveVirtualImportFailed { filepath: String, cause: JsValue },
    #[error("failed to resolve a url in the styles of '{filepath}'")]
    ResolveCssUrlFailed { filepath: String, cause: JsValue },
    #[error("failed to evaluate import '{filepath}', '?raw' is the only supported query")]
    UnsupportedImportQuery { filepath: String },
    #[error("tried to access dynamic variable '{variable}'")]
    AccessDynamicVariableError {
        variable: String,
        filepath: String,
        row: usize,
        column: usize,
    },
    #[error("'{tag}' templates can't be destructured")]
    DestructuredTemplateError {
        tag: String,
        filepath: String,
        row: usize,
        column: usize,
    },
    #[error("'{target}' can only be assigned a 'css' template in a top level statement")]
    GlobalCssError {
        target: String,
        filepath: String,
        row: usize,
        column: usize,
    },
    #[error(
        "styles can't use '{name}' of 'import {name} = require(\"{module}\")', write 'import {name} from \"{module}\"'{} instead",
        if module.ends_with(".json") { String::new() } else { format!(" (or 'import * as {name} from \"{module}\"' for a module without a default export)") }
    )]
    ImportRequireError {
        name: String,
        module: String,
        filepath: String,
        row: usize,
        column: usize,
    },
    #[error("'@style-this/react' and '@style-this/solid' can't be imported in the same file")]
    MixedFrameworkImportError {
        filepath: String,
        row: usize,
        column: usize,
    },
    /// Located at the template, the CSS is only known after evaluating it.
    #[error(
        "'{property}' can't override the '{earlier}' before it in atomic mode, declare it first and set only what's needed after it{}",
        narrower.as_ref().map(|property| format!(", e.g. with '{property}'")).unwrap_or_default()
    )]
    AtomicOrderError {
        property: String,
        earlier: String,
        narrower: Option<String>,
        filepath: String,
        row: usize,
        column: usize,
    },
    #[error("invalid option '{option}', expected {expected}")]
    InvalidOption {
        option: &'static str,
        expected: &'static str,
    },
    #[error("invalid option 'cacheRegistry', `initializeRefs` failed: {message}")]
    InitializeRefsFailed { message: String, cause: JsValue },
}

/// Reported through the transform's `onWarning`, it doesn't fail the transform.
#[derive(Error, Debug)]
pub enum TransformWarning {
    #[error(
        "'{variable}' is assigned more than once, styles may be evaluated with a different value than at runtime"
    )]
    ReassignedVariable {
        variable: String,
        filepath: String,
        row: usize,
        column: usize,
    },
    /// Located at the template, the CSS is only known after evaluating it.
    #[error("this CSS has a '}}' without a '{{', {effect}")]
    StrayBrace {
        effect: &'static str,
        filepath: String,
        row: usize,
        column: usize,
    },
}

impl From<&TransformWarning> for JsValue {
    fn from(from: &TransformWarning) -> Self {
        let (TransformWarning::ReassignedVariable {
            filepath,
            row,
            column,
            ..
        }
        | TransformWarning::StrayBrace {
            filepath,
            row,
            column,
            ..
        }) = from;
        located_error(&from.to_string(), filepath, *row, *column).into()
    }
}

/// Error located at `filepath:row:column` by its stack, like the ones thrown by evaluated code.
fn located_error(message: &str, filepath: &str, row: usize, column: usize) -> js_sys::Error {
    let err = js_sys::Error::new(message);
    let stack = format!("{message}\n    at <anonymous> ({filepath}:{row}:{column})");
    js_sys::Reflect::set(
        &err,
        &JsValue::from_str("stack"),
        &JsValue::from_str(&stack),
    )
    .unwrap();
    err
}

impl TransformError {
    /// `cause` is what `initializeRefs` threw, not necessarily an `Error`.
    pub fn initialize_refs_failed(cause: JsValue) -> Self {
        let message = js_sys::Reflect::get(&cause, &JsValue::from_str("message"))
            .ok()
            .and_then(|message| message.as_string())
            .or_else(|| cause.as_string())
            .unwrap_or_else(|| format!("{cause:?}"));
        Self::InitializeRefsFailed { message, cause }
    }

    /// Located at the first error of the failed parse of `code`.
    pub fn parse_failed(filepath: String, code: &str, ast: &ParserReturn) -> Self {
        let error = ast.diagnostics.first();
        let offset = error
            .and_then(|error| error.labels.first())
            .map_or(0, |label| label.offset() as usize);
        let (row, column) = get_pos_from_offset(code, offset);
        Self::RawParseFailed {
            filepath,
            message: error.map_or_else(
                || "failed to parse".to_string(),
                |error| error.message.to_string(),
            ),
            row,
            column,
        }
    }
}

impl From<TransformError> for JsValue {
    fn from(from: TransformError) -> Self {
        (&from).into()
    }
}

impl From<&TransformError> for JsValue {
    fn from(from: &TransformError) -> Self {
        let err = js_sys::Error::new(&from.to_string());

        // stack trace points to wasm wrapper, delete it
        js_sys::Reflect::set(&err, &JsValue::from_str("stack"), &JsValue::UNDEFINED).unwrap();

        // set cause property for variants that have one
        match from {
            TransformError::EvaluationFailed {
                filepath, cause, ..
            } => {
                js_sys::Reflect::set(&err, &JsValue::from_str("cause"), cause).unwrap();
                // errors of the evaluated code without a location are located in the evaluated file
                js_sys::Reflect::set(
                    &err,
                    &JsValue::from_str("filepath"),
                    &JsValue::from_str(filepath),
                )
                .unwrap();
            }
            TransformError::ReadFileError { cause, .. }
            | TransformError::ResolveVirtualImportFailed { cause, .. }
            | TransformError::ResolveCssUrlFailed { cause, .. }
            | TransformError::InitializeRefsFailed { cause, .. } => {
                js_sys::Reflect::set(&err, &JsValue::from_str("cause"), cause).unwrap();
            }
            TransformError::RawParseFailed {
                filepath,
                row,
                column,
                ..
            }
            | TransformError::UnknownExtension {
                filepath,
                row,
                column,
            }
            | TransformError::AccessDynamicVariableError {
                filepath,
                row,
                column,
                ..
            }
            | TransformError::DestructuredTemplateError {
                filepath,
                row,
                column,
                ..
            }
            | TransformError::GlobalCssError {
                filepath,
                row,
                column,
                ..
            }
            | TransformError::ImportRequireError {
                filepath,
                row,
                column,
                ..
            }
            | TransformError::MixedFrameworkImportError {
                filepath,
                row,
                column,
            }
            | TransformError::AtomicOrderError {
                filepath,
                row,
                column,
                ..
            } => return located_error(&from.to_string(), filepath, *row, *column).into(),
            TransformError::UnsupportedImportQuery { .. }
            | TransformError::InvalidOption { .. } => {}
        };

        err.into()
    }
}
