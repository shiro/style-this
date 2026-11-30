mod utils;
// not used directly, only enables the wasm backend of lightningcss' getrandom
use getrandom as _;
use oxc_ast::ast::JSXExpression;
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

use std::collections::HashSet;
use std::path::Path;

use oxc_allocator::Allocator;
use oxc_allocator::CloneIn;
use oxc_allocator::{ArenaVec, GetAllocator};
use oxc_ast::ast::{Ident, Str};
use oxc_ast::ast::ClassBody;
use oxc_ast::ast::ExportDefaultDeclarationKind;
use oxc_ast::ast::Expression;
use oxc_ast::ast::Program;
use oxc_ast::ast::PropertyKey;
use oxc_ast::ast::TaggedTemplateExpression;
use oxc_ast::ast::TemplateElement;
use oxc_ast::ast::VariableDeclarationKind;
use oxc_ast::ast::VariableDeclarator;
use oxc_ast::{ast::Statement, builder::AstBuilder};
use oxc_ast_visit::{Visit, VisitMut};
use oxc_parser::{ParseOptions, Parser};
use oxc_span::GetSpan;
use oxc_span::SourceType;
use oxc_span::Span;

mod ast;
mod compiler;
mod error_mapping;
mod library_references;
mod react;
mod solid_js;
mod styled_component_transformer;

const PREFIX: &str = "__styleThis";
const LIBRARY_CORE_IMPORT_NAME: &str = "@style-this/core";
const LIBRARY_REACT_IMPORT_NAME: &str = "@style-this/react";
const LIBRARY_SOLID_JS_IMPORT_NAME: &str = "@style-this/solid";

pub use compiler::Transformer;

#[wasm_bindgen]
pub fn initialize() {
    utils::set_panic_hook();
}
