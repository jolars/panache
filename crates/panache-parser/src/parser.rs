//! Parser module for Pandoc/Quarto documents.
//!
//! This module implements a single-pass parser that constructs a lossless syntax tree (CST) for
//! Quarto documents.

use crate::options::ParserOptions;
use crate::parser::inlines::refdef_map::RefdefMap;
use crate::syntax::{AstNode, Document, SyntaxNode};

pub mod blocks;
pub mod diagnostics;
pub mod inlines;
pub mod math;
pub mod reparse;
pub mod utils;
pub mod yaml;

mod core;
mod verify;

pub use core::Parser;
pub use diagnostics::{Diagnostics, SyntaxError, SyntaxErrorSource};
pub use reparse::{
    CostGuards, Edit, ReparseStrategy, Reparsed, diff_edit, reparse, reparse_with_cost_guards,
};
pub use verify::fingerprint;

/// A typed document and the embedded-language errors found while parsing it.
#[derive(Debug, Clone)]
pub struct ParsedDocument {
    document: Document,
    errors: Vec<SyntaxError>,
}

impl ParsedDocument {
    pub fn document(&self) -> &Document {
        &self.document
    }

    pub fn errors(&self) -> &[SyntaxError] {
        &self.errors
    }

    pub fn into_parts(self) -> (Document, Vec<SyntaxError>) {
        (self.document, self.errors)
    }
}

/// Parses a Quarto document string into a syntax tree.
///
/// Single-pass architecture: blocks emit inline structure during parsing.
///
/// Resolves inline references against the definitions recognized in the document.
/// # Examples
///
/// ```rust
/// use panache_parser::parser::parse;
///
/// let input = "# Heading\n\nParagraph text.";
/// let tree = parse(input, None);
/// println!("{:#?}", tree);
/// ```
///
/// # Arguments
///
/// * `input` - The Quarto document content to parse
/// * `config` - Optional configuration. If None, uses default config.
pub fn parse(input: &str, config: Option<ParserOptions>) -> SyntaxNode {
    parse_with_errors(input, config).0
}

/// Parse into the typed downstream-consumer root while retaining errors.
pub fn parse_document(input: &str, config: Option<ParserOptions>) -> ParsedDocument {
    let (tree, errors) = parse_with_errors(input, config);
    let document = Document::cast(tree).expect("the parser root is always a document");
    ParsedDocument { document, errors }
}

/// Like [`parse`], but also returns the syntax errors the parser found in
/// embedded sublanguages (currently malformed frontmatter / hashpipe YAML).
///
/// The errors carry host-aligned ranges, so consumers (the linter) can turn
/// them straight into diagnostics without re-parsing the region or remapping
/// offsets. For pure Markdown the error list is empty.
pub fn parse_with_errors(
    input: &str,
    config: Option<ParserOptions>,
) -> (SyntaxNode, Vec<SyntaxError>) {
    let (tree, errors, _) = parse_and_collect_refdefs(input, config);
    (tree, errors)
}

/// Parse a document and return the same reference labels used to resolve its
/// inlines. Hosts can keep this set with the tree for incremental parsing.
pub fn parse_and_collect_refdefs(
    input: &str,
    config: Option<ParserOptions>,
) -> (SyntaxNode, Vec<SyntaxError>, RefdefMap) {
    core::parse_and_collect_refdefs(input, &config.unwrap_or_default())
}

/// Parse with a caller-supplied refdef set.
///
/// Reuses reference labels already known to the caller.
///
/// The supplied `refdefs` becomes the parser's refdef set, overriding
/// any value previously set on `options.refdef_labels`.
pub fn parse_with_refdefs(
    input: &str,
    options: Option<ParserOptions>,
    refdefs: RefdefMap,
) -> SyntaxNode {
    parse_with_refdefs_and_errors(input, options, refdefs).0
}

/// Like [`parse_with_refdefs`], but also returns embedded-sublanguage syntax
/// errors (see [`parse_with_errors`]).
pub fn parse_with_refdefs_and_errors(
    input: &str,
    options: Option<ParserOptions>,
    refdefs: RefdefMap,
) -> (SyntaxNode, Vec<SyntaxError>) {
    let mut options = options.unwrap_or_default();
    options.refdef_labels = Some(refdefs);
    Parser::new(input, &options).parse_with_errors()
}
