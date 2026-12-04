#![doc = include_str!("../README.md")]

use crate::{
    config::FormatOptions,
    printer::{Ctx, DocGen},
};
use tiny_pretty::{IndentKind, PrintOptions, print};
pub use yaml_parser::Arena;
use yaml_parser::{AstNode, SyntaxError, ast::Root};

pub mod config;
mod printer;

/// Format the given source input.
///
/// Its syntax tree is parsed into `arena`, which is reset first, so keep one arena around to
/// reuse its memory for every file, and drop it to free that memory.
pub fn format_text(
    input: &str,
    options: &FormatOptions,
    arena: &mut Arena,
) -> Result<String, SyntaxError> {
    arena.reset();
    let syntax = yaml_parser::parse(input, arena)?;
    let root = Root::cast(syntax).expect("expected root node");
    Ok(print_tree(&root, options))
}

/// Print the given concrete syntax tree.
/// You may use this when you already have the parsed CST.
pub fn print_tree(root: &Root<'_>, options: &FormatOptions) -> String {
    let ctx = Ctx {
        indent_width: options.layout.indent_width,
        options: &options.language,
    };
    print(
        &root.doc(&ctx),
        &PrintOptions {
            indent_kind: IndentKind::Space,
            line_break: options.layout.line_break.clone().into(),
            width: options.layout.print_width,
            tab_size: options.layout.indent_width,
        },
    )
}
