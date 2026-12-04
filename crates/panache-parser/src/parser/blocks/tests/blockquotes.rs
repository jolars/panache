use super::helpers::{
    parse_blocks, parse_blocks_gfm, parse_blocks_pandoc_3_9, parse_blocks_with_config,
};
use crate::options::ParserOptions;
use crate::syntax::SyntaxKind;

fn count_nodes_of_type(root: &crate::syntax::SyntaxNode, kind: SyntaxKind) -> usize {
    let mut count = 0;

    fn walk_tree(node: &crate::syntax::SyntaxNode, target_kind: SyntaxKind, count: &mut usize) {
        if node.kind() == target_kind {
            *count += 1;
        }
        for child in node.children() {
            walk_tree(&child, target_kind, count);
        }
    }

    walk_tree(root, kind, &mut count);
    count
}

fn find_nodes_of_type(
    root: &crate::syntax::SyntaxNode,
    kind: SyntaxKind,
) -> Vec<crate::syntax::SyntaxNode> {
    let mut nodes = Vec::new();

    fn walk_tree(
        node: &crate::syntax::SyntaxNode,
        target_kind: SyntaxKind,
        nodes: &mut Vec<crate::syntax::SyntaxNode>,
    ) {
        if node.kind() == target_kind {
            nodes.push(node.clone());
        }
        for child in node.children() {
            walk_tree(&child, target_kind, nodes);
        }
    }

    walk_tree(root, kind, &mut nodes);
    nodes
}

#[test]
fn single_blockquote_paragraph() {
    let input = "> This is a simple blockquote.";
    let tree = parse_blocks(input);

    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE), 1);
    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::PARAGRAPH), 1);

    let blockquotes = find_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE);
    let blockquote = &blockquotes[0];

    assert_eq!(count_nodes_of_type(blockquote, SyntaxKind::PARAGRAPH), 1);
}

#[test]
fn multi_line_blockquote() {
    let input = "> This is line one.\n> This is line two.";
    let tree = parse_blocks(input);

    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE), 1);
    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::PARAGRAPH), 1);
}

#[test]
fn nested_blockquotes() {
    let input = "> Outer quote\n>\n> > Inner quote\n>\n> Back to outer";
    let tree = parse_blocks(input);

    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE), 2);

    let blockquotes = find_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE);

    let outer = &blockquotes[0]; // First one should be the outer

    let inner_found_in_outer = !find_nodes_of_type(outer, SyntaxKind::BLOCK_QUOTE).is_empty();
    assert!(
        inner_found_in_outer,
        "Inner blockquote should be nested inside outer"
    );
}

#[test]
fn triple_nested_blockquotes() {
    let input = "> Level 1\n>\n> > Level 2\n> >\n> > > Level 3";
    let tree = parse_blocks(input);

    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE), 3);
}

#[test]
fn blockquote_with_blank_lines() {
    let input = "> First paragraph\n>\n> Second paragraph";
    let tree = parse_blocks(input);

    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE), 1);

    let blockquotes = find_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE);
    let blockquote = &blockquotes[0];
    assert_eq!(count_nodes_of_type(blockquote, SyntaxKind::PARAGRAPH), 2);
}

#[test]
fn multiline_strong_across_blockquote_markers() {
    let input = "> **bold\n> text**\n";
    let tree = parse_blocks(input);

    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::STRONG), 1);

    assert_eq!(tree.text().to_string(), input);
}

fn count_tokens_in(node: &crate::syntax::SyntaxNode, kind: SyntaxKind) -> usize {
    node.descendants_with_tokens()
        .filter(|el| el.kind() == kind)
        .count()
}

#[test]
fn blockquote_marker_lands_inside_multiline_strong() {
    let input = "> **bold\n> text**\n";
    let tree = parse_blocks(input);

    let strongs = find_nodes_of_type(&tree, SyntaxKind::STRONG);
    assert_eq!(strongs.len(), 1);
    let strong = &strongs[0];

    assert_eq!(
        count_tokens_in(strong, SyntaxKind::LINE_PREFIX),
        2,
        "the continuation prefix must be nested inside STRONG"
    );

    let tokens: Vec<_> = strong
        .descendants_with_tokens()
        .filter_map(|el| el.into_token())
        .collect();
    let marker_idx = tokens
        .iter()
        .position(|t| t.kind() == SyntaxKind::LINE_PREFIX && t.text() == ">")
        .expect("marker present");
    let text_idx = tokens
        .iter()
        .position(|t| t.kind() == SyntaxKind::TEXT && t.text() == "text")
        .expect("continuation text present");
    assert!(
        marker_idx < text_idx,
        "marker must precede continuation text"
    );

    assert_eq!(tree.text().to_string(), input);
}

#[test]
fn blockquote_marker_at_node_boundary_stays_outside() {
    let input = "> a\n> *b*";
    let tree = parse_blocks(input);

    let emphs = find_nodes_of_type(&tree, SyntaxKind::EMPHASIS);
    assert_eq!(emphs.len(), 1);
    assert_eq!(
        count_tokens_in(&emphs[0], SyntaxKind::LINE_PREFIX),
        0,
        "a boundary-coincident marker must not be nested inside EMPHASIS"
    );

    let paragraphs = find_nodes_of_type(&tree, SyntaxKind::PARAGRAPH);
    assert_eq!(paragraphs.len(), 1);
    let para = &paragraphs[0];
    let positions: Vec<_> = para
        .children_with_tokens()
        .enumerate()
        .filter_map(|(i, el)| match el {
            crate::syntax::SyntaxElement::Token(t)
                if t.kind() == SyntaxKind::LINE_PREFIX && t.text() == ">" =>
            {
                Some(i)
            }
            crate::syntax::SyntaxElement::Node(n) if n.kind() == SyntaxKind::EMPHASIS => Some(i),
            _ => None,
        })
        .collect();
    assert_eq!(
        positions.len(),
        2,
        "marker and emphasis are paragraph children"
    );
    assert!(
        positions[0] < positions[1],
        "marker precedes (is outside) emphasis"
    );

    assert_eq!(tree.text().to_string(), input);
}

#[test]
fn blockquote_with_heading() {
    let input = "> # This is a heading in a blockquote\n>\n> And this is a paragraph.";
    let tree = parse_blocks(input);

    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE), 1);

    let blockquotes = find_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE);
    let blockquote = &blockquotes[0];

    assert_eq!(count_nodes_of_type(blockquote, SyntaxKind::HEADING), 1);
    assert_eq!(count_nodes_of_type(blockquote, SyntaxKind::PARAGRAPH), 1);
}

#[test]
fn blockquote_requires_blank_line_before() {
    let input = "Regular paragraph\n> This should not be a blockquote";
    let tree = parse_blocks(input);

    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE), 0);
    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::PARAGRAPH), 1);
}

#[test]
fn blockquote_at_start_of_document() {
    let input = "> This is at the start of the document";
    let tree = parse_blocks(input);

    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE), 1);
}

#[test]
fn blockquote_after_blank_line() {
    let input = "Regular paragraph\n\n> This should be a blockquote";
    let tree = parse_blocks(input);

    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE), 1);
    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::PARAGRAPH), 2);
}

#[test]
fn complex_nested_structure() {
    let input = "> Outer quote with paragraph\n>\n> > Inner quote\n> >\n> > > Triple nested\n> >\n> > Back to double nested\n>\n> Back to outer";
    let tree = parse_blocks(input);

    let blockquote_count = count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE);
    assert!(
        blockquote_count >= 3,
        "Should have at least 3 blockquote levels, found {}",
        blockquote_count
    );

    let paragraph_count = count_nodes_of_type(&tree, SyntaxKind::PARAGRAPH);
    assert!(
        paragraph_count >= 3,
        "Should have multiple paragraphs, found {}",
        paragraph_count
    );
}

#[test]
fn spec_basic_blockquote() {
    let input = "> This is a block quote. This\n> paragraph has two lines.\n>\n> 1. This is a list inside a block quote.\n> 2. Second item.";
    let tree = parse_blocks(input);

    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE), 1);

    let blockquotes = find_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE);
    let blockquote = &blockquotes[0];
    assert!(count_nodes_of_type(blockquote, SyntaxKind::PARAGRAPH) >= 1);
}

#[test]
fn spec_nested_blockquote() {
    let input = "> This is a block quote.\n>\n> > A block quote within a block quote.";
    let tree = parse_blocks(input);

    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE), 2);

    let blockquotes = find_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE);
    let outer = &blockquotes[0];

    assert!(!find_nodes_of_type(outer, SyntaxKind::BLOCK_QUOTE).is_empty());
}

#[test]
fn spec_blank_before_blockquote_required() {
    let input = "> This is a block quote.\n>> Not nested, since blank_before_blockquote is enabled by default";
    let tree = parse_blocks(input);

    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE), 1);

    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::PARAGRAPH), 1);
}

#[test]
fn blockquote_can_interrupt_when_blank_before_blockquote_disabled() {
    let mut config = ParserOptions::default();
    config.extensions.blank_before_blockquote = false;
    let input = "Paragraph\n> quote\n";
    let tree = parse_blocks_with_config(input, &config);
    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE), 1);
}

#[test]
fn blockquote_can_follow_empty_atx_heading_without_blank() {
    let tree = parse_blocks("###\n> quote\n");

    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::HEADING), 1);
    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE), 1);
}

#[test]
fn list_item_lazy_blockquote_line_stays_item_text() {
    for input in [
        "- a\n  > q\n",
        "- a\n> q\n",
        "1. a\n   > q\n",
        "- a\n  > q\n  > r\n",
    ] {
        let tree = parse_blocks(input);
        assert_eq!(
            count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE),
            0,
            "{input:?}"
        );
        assert_eq!(
            count_nodes_of_type(&tree, SyntaxKind::PLAIN),
            1,
            "{input:?}"
        );
        assert_eq!(
            count_nodes_of_type(&tree, SyntaxKind::PARAGRAPH),
            0,
            "{input:?}"
        );
    }
}

#[test]
fn list_item_blockquote_after_blank_line_opens_quote() {
    let tree = parse_blocks("- a\n\n  > q\n");
    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE), 1);
}

#[test]
fn list_item_blockquote_interrupts_when_extension_disabled() {
    let mut config = ParserOptions::default();
    config.extensions.blank_before_blockquote = false;
    let tree = parse_blocks_with_config("- a\n  > q\n", &config);
    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE), 1);
}

#[test]
fn footnote_continuation_blockquote_requires_blank_before_by_default() {
    let input = "[^1]: A long note line\n    continues here\n    >quoted without blank\n";
    let tree = parse_blocks(input);
    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE), 0);
}

#[test]
fn footnote_continuation_blockquote_can_interrupt_when_extension_disabled() {
    let mut config = ParserOptions::default();
    config.extensions.blank_before_blockquote = false;
    let input = "[^1]: A long note line\n    continues here\n    >quoted without blank\n";
    let tree = parse_blocks_with_config(input, &config);
    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE), 1);
}

#[test]
fn nested_blockquote_without_blank_when_extension_disabled() {
    let mut config = ParserOptions::default();
    config.extensions.blank_before_blockquote = false;
    let input = "> outer\n>> inner\n";
    let tree = parse_blocks_with_config(input, &config);
    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE), 2);
}

/// A list marker line opens one quote per `>` in the run that follows it,
/// exactly as the same run does at the top level. `pandoc -f markdown` and
/// `-f commonmark -t native` agree on every shape here, e.g. `- > > a` is
/// `BulletList [[BlockQuote [BlockQuote [Para [Str "a"]]]]]`.
#[test]
fn list_item_opens_every_quote_marker_on_the_marker_line() {
    for (input, depth) in [
        ("- > > a\n", 2),
        ("- >> a\n", 2),
        ("- > >a\n", 2),
        ("- >>x\n", 2),
        ("- >>> a\n", 3),
        ("- > >> a\n", 3),
    ] {
        let tree = parse_blocks(input);
        assert_eq!(
            tree.text().to_string(),
            input,
            "parser must remain lossless: {input:?}"
        );
        assert_eq!(
            count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE),
            depth,
            "{input:?}"
        );
        assert!(
            !find_nodes_of_type(&tree, SyntaxKind::TEXT)
                .iter()
                .any(|t| t.text().to_string().contains('>')),
            "no quote marker survives as text: {input:?}"
        );
    }
}

/// A marker-only quote still has to account for the line's newline. The
/// quote's content is empty (`pandoc -f markdown -t native` on `- >`:
/// `BulletList [[BlockQuote []]]`), so the newline lands in a `BLANK_LINE`
/// inside the innermost quote --- the shape a bare `>` gets at the top level.
#[test]
fn list_item_marker_only_quote_keeps_its_newline() {
    for input in ["- >\n", "- > >\n", "- >>\n", "- >\n\nx\n"] {
        let tree = parse_blocks(input);
        assert_eq!(
            tree.text().to_string(),
            input,
            "parser must remain lossless: {input:?}"
        );
    }
}

/// The run reaches a list marker on the same line too: `pandoc -f markdown
/// -t native` on `- > > - a` is
/// `BulletList [[BlockQuote [BlockQuote [BulletList [[Plain [Str "a"]]]]]]]`.
#[test]
fn list_item_quote_run_still_opens_an_inner_list() {
    let input = "- > > - a\n";
    let tree = parse_blocks(input);

    assert_eq!(
        tree.text().to_string(),
        input,
        "parser must remain lossless"
    );
    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE), 2);
    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::LIST), 2);
}

#[test]
fn spec_blockquote_with_indented_code() {
    let input = ">     code";
    let tree = parse_blocks(input);

    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE), 1);

    let blockquotes = find_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE);
    let blockquote = &blockquotes[0];
    let text = blockquote.text().to_string();
    assert!(
        text.contains("    code"),
        "Should preserve 4-space indentation for code"
    );
}

#[test]
fn blockquote_indented_code_preserves_markers_on_all_lines() {
    let input =
        "> Code in a block quote:\n>\n>     sub status {\n>         print \"working\";\n>     }\n";
    let tree = parse_blocks(input);

    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE), 1);
    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::CODE_BLOCK), 1);
    assert_eq!(tree.text().to_string(), input);
}

#[test]
fn spec_blockquote_optional_space_after_marker() {
    let input1 = "> With space";
    let input2 = ">Without space";

    let tree1 = parse_blocks(input1);

    let tree2 = parse_blocks(input2);

    assert_eq!(count_nodes_of_type(&tree1, SyntaxKind::BLOCK_QUOTE), 1);
    assert_eq!(count_nodes_of_type(&tree2, SyntaxKind::BLOCK_QUOTE), 1);
}

#[test]
fn spec_blockquote_max_three_space_indent() {
    let input1 = "   > Three spaces should work";
    let input2 = "    > Four spaces should not work"; // This should be treated as code block

    let tree1 = parse_blocks(input1);

    let tree2 = parse_blocks(input2);

    assert_eq!(count_nodes_of_type(&tree1, SyntaxKind::BLOCK_QUOTE), 1);

    assert_eq!(count_nodes_of_type(&tree2, SyntaxKind::BLOCK_QUOTE), 0);
    assert_eq!(count_nodes_of_type(&tree2, SyntaxKind::CODE_BLOCK), 1);
}

#[test]
fn spec_lazy_blockquote_form() {
    let input = "> This is a block quote. This\nparagraph has two lines.";
    let tree = parse_blocks(input);

    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE), 1);

    let blockquotes = find_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE);
    let blockquote = &blockquotes[0];
    let text = blockquote.text().to_string();

    assert!(
        text.contains("This is a block quote"),
        "Should contain first line"
    );
    assert!(
        text.contains("paragraph has two lines"),
        "Should contain lazy continuation"
    );
}

#[test]
fn blockquote_with_code_block() {
    let input = "> ```python\n> print(\"hello\")\n> ```\n";
    let tree = parse_blocks(input);

    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE), 1);
    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::CODE_BLOCK), 1);

    let blockquotes = find_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE);
    let blockquote = &blockquotes[0];

    assert_eq!(count_nodes_of_type(blockquote, SyntaxKind::CODE_BLOCK), 1);
}

#[test]
fn blockquote_depth_change_regression() {
    let input = "# Test: Changing blockquote depth mid-list

> - First item at depth 1
> - Second item at depth 1

> > - Nested item at depth 2
> > - Another at depth 2

> - Back to depth 1

How should the list structure be interpreted?
";
    let tree = parse_blocks(input);

    let blockquotes = find_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE);
    assert!(blockquotes.len() >= 3, "Expected nested blockquotes");

    let outer = &blockquotes[0];
    assert!(
        !find_nodes_of_type(outer, SyntaxKind::BLOCK_QUOTE).is_empty(),
        "Expected nested blockquote inside outer"
    );

    assert!(
        count_nodes_of_type(&tree, SyntaxKind::LIST) >= 2,
        "Expected lists inside blockquotes"
    );
}

#[test]
fn definition_list_list_blockquote_continuation_stays_structural() {
    let input = "Term\n\n:   - List\n    with lazy continuation\n    - > a\n      > b\n      > c\n";
    let tree = parse_blocks(input);

    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE), 1);

    let blockquote = find_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE)
        .into_iter()
        .next()
        .expect("expected blockquote node");
    let structural_marker_count = blockquote
        .descendants_with_tokens()
        .filter_map(|el| el.into_token())
        .filter(|token| token.kind() == SyntaxKind::BLOCK_QUOTE_MARKER)
        .count();
    assert_eq!(structural_marker_count, 1);
    let prefix_marker_count = blockquote
        .descendants_with_tokens()
        .filter_map(|el| el.into_token())
        .filter(|token| token.kind() == SyntaxKind::LINE_PREFIX && token.text() == ">")
        .count();
    assert_eq!(prefix_marker_count, 2);

    let has_text_with_raw_marker = blockquote
        .descendants_with_tokens()
        .filter_map(|el| el.into_token())
        .filter(|token| token.kind() == SyntaxKind::TEXT)
        .any(|token| token.text().trim_start().starts_with('>'));

    assert!(
        !has_text_with_raw_marker,
        "blockquote should not keep continuation markers as TEXT"
    );
}

#[test]
fn github_alerts_parse_as_alert_nodes_in_gfm() {
    let input = "> [!TIP]\n> Helpful advice for doing things better or more easily.\n";
    let tree = parse_blocks_gfm(input);

    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::ALERT), 1);
    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::LINK), 0);
}

#[test]
fn github_alerts_disabled_by_default_in_pandoc_parser() {
    let input = "> [!TIP]\n> Helpful advice.\n";
    let tree = parse_blocks(input);

    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::ALERT), 0);
}

/// Pandoc's blockquote reader folds every non-blank line into the quote's
/// raw content, whatever block is open: `> # h` / ` b |` is one quote
/// holding a header and a paragraph.
#[test]
fn pandoc_lazy_line_after_a_heading_stays_in_the_quote() {
    let input = "> # h\n b |\n";
    let tree = parse_blocks(input);

    let quotes = find_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE);
    assert_eq!(quotes.len(), 1);
    assert_eq!(count_nodes_of_type(&quotes[0], SyntaxKind::HEADING), 1);
    assert_eq!(count_nodes_of_type(&quotes[0], SyntaxKind::PARAGRAPH), 1);
    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::PARAGRAPH), 1);
}

/// The fold drops the lazy line's indentation, so the line cannot continue
/// the line block above it: pandoc reads `LineBlock [[a]]` plus `Para`.
#[test]
fn pandoc_lazy_line_cannot_continue_a_quoted_line_block() {
    let input = "> | a\n b |\n";
    let tree = parse_blocks(input);

    let quotes = find_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE);
    assert_eq!(quotes.len(), 1);
    let lines = find_nodes_of_type(&quotes[0], SyntaxKind::LINE_BLOCK_LINE);
    assert_eq!(lines.len(), 1, "the lazy line is not a line-block line");
    assert_eq!(count_nodes_of_type(&quotes[0], SyntaxKind::PARAGRAPH), 1);
}

#[test]
fn pandoc_lazy_line_folds_into_the_innermost_quote() {
    let input = ">> # h\n> b |\n";
    let tree = parse_blocks(input);

    let quotes = find_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE);
    assert_eq!(quotes.len(), 2);
    assert_eq!(count_nodes_of_type(&quotes[1], SyntaxKind::PARAGRAPH), 1);
    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::PARAGRAPH), 1);
}

/// CommonMark laziness is paragraph-only (spec 5.1), so the same line ends
/// the quote and opens a top-level paragraph.
#[test]
fn commonmark_lazy_line_after_a_heading_ends_the_quote() {
    let input = "> # h\n b |\n";
    let tree = parse_blocks_gfm(input);

    let quotes = find_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE);
    assert_eq!(quotes.len(), 1);
    assert_eq!(count_nodes_of_type(&quotes[0], SyntaxKind::PARAGRAPH), 0);
    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::PARAGRAPH), 1);
}

/// Pandoc's `endline` guards run against the raw lazy line, so a backtick
/// fence at byte 0 ends the gobble and the code block forms at the outer
/// level.
#[test]
fn backtick_fence_on_a_lazy_line_ends_the_quote() {
    let input = "> para\n```\ncode\n```\n";
    let tree = parse_blocks(input);

    assert_eq!(tree.text().to_string(), input, "parser must be lossless");
    assert_eq!(
        tree.children().map(|node| node.kind()).collect::<Vec<_>>(),
        vec![SyntaxKind::BLOCK_QUOTE, SyntaxKind::CODE_BLOCK]
    );
}

#[test]
fn tilde_fence_on_a_lazy_line_folds_into_the_quote() {
    let input = "> # h\n~~~\ncode\n~~~\n";
    let tree = parse_blocks(input);

    assert_eq!(tree.text().to_string(), input, "parser must be lossless");
    assert_eq!(
        tree.children().map(|node| node.kind()).collect::<Vec<_>>(),
        vec![SyntaxKind::BLOCK_QUOTE]
    );
    let quotes = find_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE);
    assert_eq!(count_nodes_of_type(&quotes[0], SyntaxKind::CODE_BLOCK), 1);
}

/// Pandoc stops the quoted paragraph at a strict-block HTML tag on a lazy
/// line: `> a` / `<hr>` is `BlockQuote [Plain "a", RawBlock "<hr>"]`. The
/// tag folds into the quote as its own block and the interrupted
/// paragraph demotes to Plain, mirroring the top-level `a` / `<hr>` shape.
#[test]
fn pandoc_lazy_html_block_interrupts_the_quoted_paragraph() {
    let input = "> a\n<hr>\n";
    let tree = parse_blocks(input);

    assert_eq!(tree.text().to_string(), input, "parser must be lossless");
    assert_eq!(
        tree.children().map(|node| node.kind()).collect::<Vec<_>>(),
        vec![SyntaxKind::BLOCK_QUOTE]
    );
    let quotes = find_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE);
    assert_eq!(count_nodes_of_type(&quotes[0], SyntaxKind::PLAIN), 1);
    assert_eq!(count_nodes_of_type(&quotes[0], SyntaxKind::PARAGRAPH), 0);
    assert_eq!(count_nodes_of_type(&quotes[0], SyntaxKind::HTML_BLOCK), 1);
}

#[test]
fn pandoc_indented_lazy_html_block_still_interrupts() {
    let input = "> a\n  <hr>\n";
    let tree = parse_blocks(input);

    assert_eq!(tree.text().to_string(), input, "parser must be lossless");
    let quotes = find_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE);
    assert_eq!(count_nodes_of_type(&quotes[0], SyntaxKind::PLAIN), 1);
    assert_eq!(count_nodes_of_type(&quotes[0], SyntaxKind::PARAGRAPH), 0);
    assert_eq!(count_nodes_of_type(&quotes[0], SyntaxKind::HTML_BLOCK), 1);
}

#[test]
fn pandoc_lazy_html_closer_becomes_the_quotes_raw_block() {
    let input = "> a\n</div>\n";
    let tree = parse_blocks(input);

    assert_eq!(tree.text().to_string(), input, "parser must be lossless");
    assert_eq!(
        tree.children().map(|node| node.kind()).collect::<Vec<_>>(),
        vec![SyntaxKind::BLOCK_QUOTE]
    );
    let quotes = find_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE);
    assert_eq!(count_nodes_of_type(&quotes[0], SyntaxKind::PLAIN), 1);
    assert_eq!(count_nodes_of_type(&quotes[0], SyntaxKind::PARAGRAPH), 0);
    assert_eq!(count_nodes_of_type(&quotes[0], SyntaxKind::HTML_BLOCK), 1);
}

#[test]
fn pandoc_lazy_html_block_folds_into_the_innermost_quote() {
    let input = "> > a\n> <hr>\n";
    let tree = parse_blocks(input);

    assert_eq!(tree.text().to_string(), input, "parser must be lossless");
    let quotes = find_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE);
    assert_eq!(quotes.len(), 2);
    assert_eq!(count_nodes_of_type(&quotes[1], SyntaxKind::PLAIN), 1);
    assert_eq!(count_nodes_of_type(&quotes[1], SyntaxKind::HTML_BLOCK), 1);
}

/// Pandoc's `isInlineTag` set does NOT interrupt: an inline-block tag or
/// an HTML comment on the lazy line stays paragraph text (`RawInline`).
#[test]
fn pandoc_lazy_inline_tags_stay_quoted_paragraph_text() {
    for input in ["> a\n<button>\n", "> a\n<!-- c -->\n"] {
        let tree = parse_blocks(input);
        let quotes = find_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE);
        assert_eq!(
            count_nodes_of_type(&quotes[0], SyntaxKind::PARAGRAPH),
            1,
            "{input:?} must keep the paragraph"
        );
        assert_eq!(
            count_nodes_of_type(&quotes[0], SyntaxKind::HTML_BLOCK),
            0,
            "{input:?} must not open an HTML block"
        );
    }
}

/// Declarations and CDATA are not raw HTML to pandoc-markdown; the lazy
/// line stays paragraph text. So does an open tag with no `>` anywhere
/// ahead (pandoc's `htmlTag` never matches an unclosed tag).
#[test]
fn pandoc_lazy_non_tag_html_shapes_stay_paragraph_text() {
    for input in [
        "> a\n<!DOCTYPE html>\n",
        "> a\n<![CDATA[x]]>\n",
        "> a\n<div\n",
    ] {
        let tree = parse_blocks(input);
        let quotes = find_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE);
        assert_eq!(
            count_nodes_of_type(&quotes[0], SyntaxKind::PARAGRAPH),
            1,
            "{input:?} must keep the paragraph"
        );
        assert_eq!(
            count_nodes_of_type(&quotes[0], SyntaxKind::HTML_BLOCK),
            0,
            "{input:?} must not open an HTML block"
        );
    }
}

#[test]
fn pandoc_lazy_html_block_interrupts_the_quoted_list_item() {
    let input = "> - a\n<hr>\n";
    let tree = parse_blocks(input);

    assert_eq!(tree.text().to_string(), input, "parser must be lossless");
    let items = find_nodes_of_type(&tree, SyntaxKind::LIST_ITEM);
    assert_eq!(items.len(), 1);
    assert_eq!(count_nodes_of_type(&items[0], SyntaxKind::HTML_BLOCK), 1);
}

/// CommonMark: a type-6 HTML block start is not paragraph-continuation
/// text, so laziness does not fire — the quote closes and the HTML block
/// forms at the outer level (and the quote's paragraph stays a Para).
#[test]
fn commonmark_lazy_html_block_line_ends_the_quote() {
    let input = "> a\n<hr>\n";
    let tree = parse_blocks_gfm(input);

    assert_eq!(tree.text().to_string(), input, "parser must be lossless");
    assert_eq!(
        tree.children().map(|node| node.kind()).collect::<Vec<_>>(),
        vec![SyntaxKind::BLOCK_QUOTE, SyntaxKind::HTML_BLOCK]
    );
    let quotes = find_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE);
    assert_eq!(count_nodes_of_type(&quotes[0], SyntaxKind::PARAGRAPH), 1);
    assert_eq!(count_nodes_of_type(&quotes[0], SyntaxKind::HTML_BLOCK), 0);
}

#[test]
fn list_marker_ends_the_gobble_only_for_a_quote_inside_a_list_item() {
    let quoted_list = parse_blocks("> - a\n- b\n");
    let quotes = find_nodes_of_type(&quoted_list, SyntaxKind::BLOCK_QUOTE);
    assert_eq!(count_nodes_of_type(&quotes[0], SyntaxKind::LIST_ITEM), 2);

    let quote_in_item = parse_blocks("- > # h\n- item\n");
    assert_eq!(
        count_nodes_of_type(&quote_in_item, SyntaxKind::LIST_ITEM),
        2,
        "the second marker opens a sibling item, not quote content"
    );
    let quotes = find_nodes_of_type(&quote_in_item, SyntaxKind::BLOCK_QUOTE);
    assert_eq!(count_nodes_of_type(&quotes[0], SyntaxKind::LIST_ITEM), 0);
}

#[test]
fn div_closer_inside_the_quote_closes_only_the_div() {
    let input = "> ::: a\n> x\n:::\n";
    let tree = parse_blocks(input);

    assert_eq!(tree.text().to_string(), input, "parser must be lossless");
    assert_eq!(
        tree.children().map(|node| node.kind()).collect::<Vec<_>>(),
        vec![SyntaxKind::BLOCK_QUOTE]
    );
    let quotes = find_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE);
    assert_eq!(count_nodes_of_type(&quotes[0], SyntaxKind::FENCED_DIV), 1);
}

fn fenced_code_text(root: &crate::syntax::SyntaxNode) -> String {
    find_nodes_of_type(root, SyntaxKind::CODE_CONTENT)
        .first()
        .map(|content| {
            content
                .children_with_tokens()
                .filter_map(|element| element.into_token())
                .filter(|token| matches!(token.kind(), SyntaxKind::TEXT | SyntaxKind::NEWLINE))
                .map(|token| token.text().to_string())
                .collect()
        })
        .unwrap_or_default()
}

/// Assert a quoted fence's body, after checking losslessness. `expected` is
/// the `CodeBlock` payload `pandoc -f markdown -t native` reports, plus the
/// trailing newline the CST keeps and pandoc drops.
fn assert_quoted_fence_body(input: &str, expected: &str) {
    let tree = parse_blocks(input);
    assert_eq!(
        tree.text().to_string(),
        input,
        "parser must remain lossless"
    );
    assert_eq!(
        fenced_code_text(&tree),
        expected,
        "fence body for {input:?}"
    );
}

/// Pandoc's quote reader drops the leading whitespace of *every* lazy line
/// while extracting the raw content, not just the one that opened a block.
/// A fence opened on a lazy line therefore holds de-indented body lines:
/// `CodeBlock "code"`, not `CodeBlock " code"`.
#[test]
fn lazy_fence_opened_by_a_fold_deindents_its_body() {
    assert_quoted_fence_body("> # h\n ```\n code\n ```\n", "code\n");
}

#[test]
fn lazy_body_line_deindents_inside_a_quoted_fence() {
    assert_quoted_fence_body("> ```\n code\n> ```\n", "code\n");
}

#[test]
fn lazy_body_line_deindent_is_unbounded() {
    assert_quoted_fence_body("> ```\n         deep\n> ```\n", "deep\n");
}

#[test]
fn lazy_body_line_deindent_skips_tabs() {
    assert_quoted_fence_body("> ```\n\t code\n> ```\n", "code\n");
}

#[test]
fn lazy_closing_fence_closes_the_quoted_code_block() {
    let input = "> ```\n code\n ```\n> after\n";
    assert_quoted_fence_body(input, "code\n");

    let tree = parse_blocks(input);
    let quotes = find_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE);
    assert_eq!(quotes.len(), 1);
    assert_eq!(
        quotes[0]
            .children()
            .map(|node| node.kind())
            .collect::<Vec<_>>(),
        vec![SyntaxKind::CODE_BLOCK, SyntaxKind::PARAGRAPH]
    );
}

#[test]
fn lazy_body_line_deindents_at_each_quote_level() {
    let input = ">> ```\n> code\n>> ```\n";
    assert_quoted_fence_body(input, "code\n");

    let tree = parse_blocks(input);
    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE), 2);
}

#[test]
fn lazy_body_line_keeps_list_content_indent_when_the_list_is_outer() {
    assert_quoted_fence_body("- > ```\n  code\n  > ```\n", "code\n");
}

/// CommonMark laziness is paragraph-only, so the lazy line ends the quote and
/// the fence forms at the top level with its own indent rules. The gobble must
/// stay off in that dialect.
#[test]
fn commonmark_lazy_line_ends_the_quote_before_a_fence() {
    let input = "> # h\n ```\n code\n ```\n";
    let tree = parse_blocks_gfm(input);

    assert_eq!(
        tree.text().to_string(),
        input,
        "parser must remain lossless"
    );
    assert_eq!(
        tree.children().map(|node| node.kind()).collect::<Vec<_>>(),
        vec![SyntaxKind::BLOCK_QUOTE, SyntaxKind::CODE_BLOCK]
    );
}

fn quote_block_kinds(input: &str) -> Vec<SyntaxKind> {
    let tree = parse_blocks(input);
    assert_eq!(tree.text().to_string(), input, "parser must be lossless");
    let quotes = find_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE);
    assert_eq!(quotes.len(), 1, "expected exactly one quote for {input:?}");
    quotes[0].children().map(|node| node.kind()).collect()
}

/// Corpus 513. The gobble drops the lazy line's indent, so from the quote's
/// view the fence opens at column 0 and cannot continue an item whose content
/// column is 2 — the code block is the *list's* sibling.
#[test]
fn lazy_fence_after_a_quoted_list_item_is_the_lists_sibling() {
    let input = "> - a\n   ```\n   c\n   ```\n";
    assert_eq!(
        quote_block_kinds(input),
        vec![SyntaxKind::LIST, SyntaxKind::CODE_BLOCK]
    );
    assert_quoted_fence_body(input, "c\n");

    let tree = parse_blocks(input);
    let items = find_nodes_of_type(&tree, SyntaxKind::LIST_ITEM);
    assert_eq!(items.len(), 1);
    assert_eq!(count_nodes_of_type(&items[0], SyntaxKind::PLAIN), 1);
    assert_eq!(
        count_nodes_of_type(&items[0], SyntaxKind::CODE_BLOCK),
        0,
        "the fence left the item, it did not stay in it"
    );
}

#[test]
fn lazy_fence_after_a_quoted_list_item_is_indent_agnostic() {
    for indent in [" ", "    ", "\t"] {
        let input = format!("> - a\n{indent}```\n{indent}c\n{indent}```\n");
        assert_eq!(
            quote_block_kinds(&input),
            vec![SyntaxKind::LIST, SyntaxKind::CODE_BLOCK],
            "for indent {indent:?}"
        );
        assert_quoted_fence_body(&input, "c\n");
    }
}

#[test]
fn lazy_tilde_fence_after_a_quoted_list_item_is_the_lists_sibling() {
    let input = "> - a\n   ~~~\n   c\n   ~~~\n";
    assert_eq!(
        quote_block_kinds(input),
        vec![SyntaxKind::LIST, SyntaxKind::CODE_BLOCK]
    );
    assert_quoted_fence_body(input, "c\n");
}

#[test]
fn lazy_fence_without_a_closer_stays_one_plain() {
    let input = "> - a\n   ```\n   c\n";
    assert_eq!(quote_block_kinds(input), vec![SyntaxKind::LIST]);

    let tree = parse_blocks(input);
    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::PLAIN), 1);
    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::CODE_BLOCK), 0);
}

#[test]
fn a_closer_past_a_blank_line_does_not_complete_the_lazy_fence() {
    let input = "> - a\n   ```\n\n   ```\n";
    let tree = parse_blocks(input);

    assert_eq!(tree.text().to_string(), input, "parser must be lossless");
    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::CODE_BLOCK), 0);
    assert_eq!(
        tree.children()
            .map(|node| node.kind())
            .collect::<Vec<_>>()
            .first(),
        Some(&SyntaxKind::BLOCK_QUOTE)
    );
}

/// A heading is *not* a fence: pandoc's `rawListItem` swallows it as item
/// content, so it stays inside the item the fence would have left. This is the
/// asymmetry the fence-only close has to preserve.
#[test]
fn lazy_heading_stays_in_the_quoted_list_item() {
    let mut config = ParserOptions::default();
    config.extensions.blank_before_header = false;
    let input = "> - item\n # head\n";
    let tree = parse_blocks_with_config(input, &config);

    assert_eq!(tree.text().to_string(), input, "parser must be lossless");
    let items = find_nodes_of_type(&tree, SyntaxKind::LIST_ITEM);
    assert_eq!(items.len(), 1);
    assert_eq!(count_nodes_of_type(&items[0], SyntaxKind::HEADING), 1);
}

#[test]
fn indented_lazy_backtick_fence_breaks_the_quoted_paragraph() {
    let input = "> a\n   ```\n   c\n   ```\n";
    assert_eq!(
        quote_block_kinds(input),
        vec![SyntaxKind::PARAGRAPH, SyntaxKind::CODE_BLOCK]
    );
    assert_quoted_fence_body(input, "c\n");
}

#[test]
fn indented_lazy_tilde_fence_keeps_continuing_the_quoted_paragraph() {
    let input = "> a\n   ~~~\n   c\n   ~~~\n";
    assert_eq!(quote_block_kinds(input), vec![SyntaxKind::PARAGRAPH]);
    assert_eq!(
        count_nodes_of_type(&parse_blocks(input), SyntaxKind::CODE_BLOCK),
        0
    );
}

#[test]
fn indented_lazy_fence_without_a_closer_keeps_continuing_the_paragraph() {
    let input = "> a\n   ```\n   c\n";
    assert_eq!(quote_block_kinds(input), vec![SyntaxKind::PARAGRAPH]);
}

/// The first child of a fenced div may be a blockquote even without a blank
/// line before it, and that holds when the div is itself inside a quote:
/// pandoc treats the line after a `:::` opener like the start of the
/// document at any nesting depth (issue #310, one level deeper).
#[test]
fn nested_quote_opens_as_first_child_of_a_quoted_div() {
    let input = "> ::: note\n> > inner\n> :::\n";
    let tree = parse_blocks(input);

    assert_eq!(
        count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE),
        2,
        "expected an inner blockquote inside the quoted div, got:\n{tree:#?}"
    );
    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::PARAGRAPH), 1);
}

#[test]
fn nested_quote_opens_after_a_quoted_blank_line_in_a_div() {
    let input = "> ::: note\n>\n> > inner\n>\n> :::\n";
    let tree = parse_blocks(input);

    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE), 2);
    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::PARAGRAPH), 1);
}

/// A fenced div opened *outside* the quote still terminates it: pandoc's
/// extraction runs inside the div body, where the closer is not quote
/// content (issue #310).
#[test]
fn div_closer_outside_the_quote_still_ends_it() {
    let input = "::: a\n> text\n:::\n";
    let tree = parse_blocks(input);

    let quotes = find_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE);
    assert_eq!(quotes.len(), 1);
    assert_eq!(count_nodes_of_type(&quotes[0], SyntaxKind::PARAGRAPH), 1);
    assert_eq!(count_nodes_of_type(&tree, SyntaxKind::PARAGRAPH), 1);
}

/// A quoted band marker under a nested list terminates it and opens a
/// sibling list inside the enclosing item, exactly like the unquoted
/// band cases (pandoc: `[Plain a, OrderedList [b], BulletList [c]]`
/// inside item `a`). The blockquote continuation must leave the item
/// ladder open for dispatch's `band_fence_level`; pre-closing only the
/// inner item strands its `LIST` and the new list mis-nests as a `LIST`
/// directly inside a `LIST`, which the pandoc-ast projector drops.
///
/// Pinned to the pandoc 3.9 target: the band it exercises is opened by the
/// `10.` sublist, which 3.10 reads as paragraph text.
#[test]
fn quoted_band_marker_opens_sibling_list_in_enclosing_item() {
    for indent in ["    ", "     "] {
        let input = format!("> - a\n>   10.  b\n> {indent}- c\n");
        let tree = parse_blocks_pandoc_3_9(&input);

        for list in find_nodes_of_type(&tree, SyntaxKind::LIST) {
            assert_ne!(
                list.parent().map(|p| p.kind()),
                Some(SyntaxKind::LIST),
                "no LIST may sit directly inside a LIST, got:\n{tree:#?}"
            );
        }
        let outer_item = find_nodes_of_type(&tree, SyntaxKind::LIST_ITEM)
            .into_iter()
            .next()
            .expect("outer list item");
        assert_eq!(
            count_nodes_of_type(&tree, SyntaxKind::LIST),
            3,
            "expected outer, ordered, and sibling bullet lists, got:\n{tree:#?}"
        );
        assert_eq!(
            outer_item
                .children()
                .filter(|c| c.kind() == SyntaxKind::LIST)
                .count(),
            2,
            "ordered and bullet lists should be siblings in item `a`, got:\n{tree:#?}"
        );
    }
}

/// Past the band tolerance (enclosing item's column + 3) the quoted
/// marker is a lazy continuation of the inner item, not a fence:
/// pandoc keeps `- c` in item `b`'s paragraph
/// (`Plain [b, SoftBreak, -, Space, c]`).
///
/// Pinned to the pandoc 3.9 target for the same reason as the sibling-band
/// case above: 3.10 does not open a list on `10.` at all.
#[test]
fn quoted_band_marker_past_tolerance_is_lazy_continuation() {
    let input = "> - a\n>   10.  b\n>       - c\n";
    let tree = parse_blocks_pandoc_3_9(input);

    assert_eq!(
        count_nodes_of_type(&tree, SyntaxKind::LIST),
        2,
        "the lazy line must not open a third list, got:\n{tree:#?}"
    );
    let inner_item = find_nodes_of_type(&tree, SyntaxKind::LIST_ITEM)
        .into_iter()
        .nth(1)
        .expect("inner list item");
    assert!(
        inner_item.text().to_string().contains("- c"),
        "`- c` should be lazy text inside item `b`, got:\n{tree:#?}"
    );
}

/// A deeper `>` on a quoted item's continuation line, with no blank line
/// before it, is lazy continuation text of the item — pandoc's
/// blockquotes never interrupt a paragraph, so `> - a` / `>   > q` is
/// `Plain [a, SoftBreak, >, Space, q]`, not a nested quote. The buffered
/// item text must stay ahead of the lazy line (the reorder here was a
/// losslessness failure).
/// The blank-line variant of the case above: after a blank quote line
/// (`>`), the deeper `>` legitimately opens a `BlockQuote` nested in the
/// quoted item (pandoc: `[Para "a", BlockQuote [Para "nested quote"]]`).
/// The outer `> ` of the nested-quote line must be emitted in place,
/// before the nested `BLOCK_QUOTE` node.
#[test]
fn quoted_item_nested_quote_after_blank_keeps_marker_order() {
    let input = "> - a\n>\n>   > nested quote\n> - b\n";
    let tree = parse_blocks(input);

    assert_eq!(
        tree.text().to_string(),
        input,
        "CST must reassemble to the source bytes, got:\n{tree:#?}"
    );
    assert_eq!(
        count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE),
        2,
        "the deeper `>` after a blank quote line opens a nested quote, got:\n{tree:#?}"
    );
    let items = find_nodes_of_type(&tree, SyntaxKind::LIST_ITEM);
    assert_eq!(items.len(), 2, "two sibling items, got:\n{tree:#?}");
    let first_item = items[0].text().to_string();
    assert!(
        first_item.contains("> nested quote"),
        "the nested quote belongs to item `a`, got:\n{tree:#?}"
    );
    assert_eq!(
        items[1].text().to_string(),
        "- b\n",
        "item `b` must not absorb stray marker bytes, got:\n{tree:#?}"
    );
}

#[test]
fn quoted_item_lazy_deeper_marker_stays_in_item_text() {
    for input in [
        "> - a\n>   > nested quote\n> - b\n",
        "> - a\n> > nested quote\n> - b\n",
    ] {
        let tree = parse_blocks(input);

        assert_eq!(
            tree.text().to_string(),
            input,
            "CST must reassemble to the source bytes, got:\n{tree:#?}"
        );
        assert_eq!(
            count_nodes_of_type(&tree, SyntaxKind::BLOCK_QUOTE),
            1,
            "the lazy `>` must not open a nested quote, got:\n{tree:#?}"
        );
        assert_eq!(
            count_nodes_of_type(&tree, SyntaxKind::PARAGRAPH),
            0,
            "tight items hold PLAIN only; no paragraph may split off, got:\n{tree:#?}"
        );
        let items = find_nodes_of_type(&tree, SyntaxKind::LIST_ITEM);
        assert_eq!(items.len(), 2, "two sibling items, got:\n{tree:#?}");
        let first_item = items[0].text().to_string();
        assert!(
            first_item.contains("nested quote"),
            "the lazy line belongs to item `a`, got:\n{tree:#?}"
        );
        assert!(
            first_item.find('a').unwrap() < first_item.find("nested quote").unwrap(),
            "item text `a` must precede the lazy line, got:\n{tree:#?}"
        );
    }
}

#[test]
fn lazy_bare_bullet_starts_list_beside_ordered_list() {
    let input = "> 1. A\n2. B\n-\n";
    let tree = parse_blocks(input);
    assert_eq!(tree.text().to_string(), input);
    let quote = tree
        .children()
        .find(|node| node.kind() == SyntaxKind::BLOCK_QUOTE)
        .unwrap();
    assert_eq!(
        quote
            .children()
            .filter(|node| node.kind() == SyntaxKind::LIST)
            .count(),
        2
    );
}
