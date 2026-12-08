//! Continuation-indent gobbling for the *content containers* — footnote
//! definitions and admonitions, whose bodies are indented rather than
//! marker-prefixed.
//!
//! Pandoc re-reads such a body from its content column, so those columns are
//! held out of the text handed to the inline parser and re-injected as
//! `WHITESPACE` at emission. A construct that preserves interior whitespace
//! (a code span, inline math) therefore measures from the content column, not
//! from column 0, while the parse stays byte-lossless.
//!
//! The footnote side has a pandoc oracle and is pinned end-to-end by the
//! `footnote_continuation_*` parser fixtures. Admonitions are python-markdown,
//! so there is no pandoc ground truth for them — hence these unit tests.

use super::helpers::{find_first, parse_blocks, parse_blocks_with_config};
use crate::options::{Extensions, ParserOptions};
use crate::syntax::{SyntaxKind, SyntaxNode};

fn first_code_payload(tree: &SyntaxNode) -> String {
    let code = find_first(tree, SyntaxKind::INLINE_CODE).expect("should find inline code");
    code.children_with_tokens()
        .filter_map(|el| el.into_token())
        .filter(|t| t.kind() == SyntaxKind::INLINE_CODE_CONTENT)
        .map(|t| t.text().to_string())
        .collect()
}

fn admonition_config() -> ParserOptions {
    let mut config = ParserOptions::default();
    config.extensions = Extensions {
        python_markdown_admonitions: true,
        ..config.extensions
    };
    config
}

#[test]
fn footnote_continuation_indent_is_stripped_from_inline_code_content() {
    let input = "a[^1]\n\n[^1]: d\n    `x\n    y`\n";
    let tree = parse_blocks(input);
    assert_eq!(first_code_payload(&tree), "x\ny");
    assert_eq!(tree.text().to_string(), input, "parse must stay lossless");
}

#[test]
fn footnote_continuation_keeps_surplus_indent_as_payload() {
    let input = "a[^1]\n\n[^1]: d\n      `x\n      y`\n";
    let tree = parse_blocks(input);
    assert_eq!(first_code_payload(&tree), "x\n  y");
    assert_eq!(tree.text().to_string(), input, "parse must stay lossless");
}

#[test]
fn footnote_lazy_continuation_keeps_its_whitespace() {
    let input = "a[^1]\n\n[^1]: d\n  `x\n  y`\n";
    let tree = parse_blocks(input);
    assert_eq!(first_code_payload(&tree), "x\n  y");
    assert_eq!(tree.text().to_string(), input, "parse must stay lossless");
}

#[test]
fn footnote_continuation_indent_is_held_out_as_line_prefix() {
    let input = "a[^1]\n\n[^1]: d\n    text\n";
    let tree = parse_blocks(input);
    let definition =
        find_first(&tree, SyntaxKind::FOOTNOTE_DEFINITION).expect("should find footnote body");
    let paragraph =
        find_first(&definition, SyntaxKind::PARAGRAPH).expect("should find body paragraph");
    let held: Vec<String> = paragraph
        .children_with_tokens()
        .filter_map(|el| el.into_token())
        .filter(|t| t.kind() == SyntaxKind::LINE_PREFIX)
        .map(|t| t.text().to_string())
        .collect();
    assert_eq!(held, vec!["    ".to_string()]);
    assert_eq!(tree.text().to_string(), input, "parse must stay lossless");
}

#[test]
fn pandoc_footnote_marker_does_not_interrupt_prose() {
    for input in [
        "Text [^x].\n[^x]: note\n",
        "- - Text [^x].\n    [^x]: note\n",
    ] {
        let tree = parse_blocks(input);
        assert!(find_first(&tree, SyntaxKind::FOOTNOTE_DEFINITION).is_none());
        assert_eq!(tree.text().to_string(), input);
    }
}

#[test]
fn pandoc_footnote_fence_can_follow_lazy_prose() {
    for indent in ["", "    "] {
        let input =
            format!("Text [^x].\n\n[^x]: note\n\n    more\nlazy\n{indent}```text\nabc\n```\n");
        let tree = parse_blocks(&input);
        let note = find_first(&tree, SyntaxKind::FOOTNOTE_DEFINITION).unwrap();
        assert!(find_first(&note, SyntaxKind::CODE_BLOCK).is_some());
        assert_eq!(tree.text().to_string(), input);
    }
}

#[test]
fn pandoc_footnote_fence_respects_the_note_boundary_after_a_blank() {
    for (indent, inside_note) in [("", false), ("    ", true)] {
        let input = format!("Text [^x].\n\n[^x]: note\nlazy\n```text\n\n{indent}abc\n```\n");
        let tree = parse_blocks(&input);
        let note = find_first(&tree, SyntaxKind::FOOTNOTE_DEFINITION).unwrap();
        assert_eq!(
            find_first(&note, SyntaxKind::CODE_BLOCK).is_some(),
            inside_note
        );
        assert_eq!(tree.text().to_string(), input);
    }
}

#[test]
fn pandoc_footnote_lazy_pipe_table_follows_code() {
    let input = "Text [^x].\n\n[^x]: note\n    ```text\n    abc\n    ```\na | b\n--|--\nc | d\n";
    let tree = parse_blocks(input);
    let note = find_first(&tree, SyntaxKind::FOOTNOTE_DEFINITION).unwrap();
    assert!(find_first(&note, SyntaxKind::PIPE_TABLE).is_some());
    assert_eq!(tree.text().to_string(), input);
}

#[test]
fn admonition_continuation_indent_is_stripped_from_inline_code_content() {
    let input = "!!! note \"T\"\n    d\n    `x\n    y`\n";
    let tree = parse_blocks_with_config(input, &admonition_config());
    assert!(
        find_first(&tree, SyntaxKind::ADMONITION).is_some(),
        "admonition extension should be active"
    );
    assert_eq!(first_code_payload(&tree), "x\ny");
    assert_eq!(tree.text().to_string(), input, "parse must stay lossless");
}

#[test]
fn admonition_continuation_keeps_surplus_indent_as_payload() {
    let input = "!!! note \"T\"\n    d\n      `x\n      y`\n";
    let tree = parse_blocks_with_config(input, &admonition_config());
    assert_eq!(first_code_payload(&tree), "x\n  y");
    assert_eq!(tree.text().to_string(), input, "parse must stay lossless");
}
