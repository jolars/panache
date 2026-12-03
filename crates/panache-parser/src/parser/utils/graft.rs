//! Copy parsed blocks while restoring their container prefixes.

use crate::parser::blocks::container_prefix::{
    ContainerPrefixState, emit_grafted_prefix, emit_grafted_token,
};
use crate::syntax::{SyntaxKind, SyntaxNode};
use rowan::{GreenNodeBuilder, TextSize};

pub(crate) fn graft_html_block_lift(
    builder: &mut GreenNodeBuilder<'static>,
    inner_root: &SyntaxNode,
    source_len: TextSize,
    mut prefix_state: Option<ContainerPrefixState>,
    use_paragraph: bool,
    allow_unclosed_div: bool,
) -> bool {
    let children: Vec<SyntaxNode> = inner_root.children().collect();
    if children.is_empty() {
        return false;
    }
    let first = &children[0];
    if !matches!(
        first.kind(),
        SyntaxKind::HTML_BLOCK | SyntaxKind::HTML_BLOCK_RAW | SyntaxKind::HTML_BLOCK_DIV
    ) {
        return false;
    }
    let total_end = children.last().unwrap().text_range().end();
    if total_end != source_len {
        return false;
    }

    let trailing = &children[1..];
    match trailing {
        [] => {}
        [block] if matches!(block.kind(), SyntaxKind::PARAGRAPH | SyntaxKind::HEADING) => {}
        [line_block, ..] if line_block.kind() == SyntaxKind::LINE_BLOCK => {}
        _ => return false,
    }

    if first.kind() == SyntaxKind::HTML_BLOCK_DIV {
        let html_block_tag_count = first
            .children()
            .filter(|c| c.kind() == SyntaxKind::HTML_BLOCK_TAG)
            .count();
        let ok = html_block_tag_count >= 2
            || (allow_unclosed_div
                && html_block_tag_count == 1
                && !first
                    .children()
                    .any(|c| c.kind() == SyntaxKind::HTML_BLOCK_CONTENT));
        if !ok {
            return false;
        }
    }

    graft_node(builder, first, &mut prefix_state);
    for block in trailing {
        if !use_paragraph && block.kind() == SyntaxKind::PARAGRAPH {
            graft_node_retag_root(builder, block, &mut prefix_state, SyntaxKind::PLAIN);
        } else {
            graft_node(builder, block, &mut prefix_state);
        }
    }
    true
}

fn graft_node_retag_root(
    builder: &mut GreenNodeBuilder<'static>,
    node: &SyntaxNode,
    prefix: &mut Option<ContainerPrefixState>,
    new_kind: SyntaxKind,
) {
    builder.start_node(new_kind.into());
    for child in node.children_with_tokens() {
        match child {
            rowan::NodeOrToken::Node(n) => graft_node(builder, &n, prefix),
            rowan::NodeOrToken::Token(t) => {
                emit_grafted_token(builder, t.kind(), t.text(), prefix);
            }
        }
    }
    builder.finish_node();
}

pub(crate) fn graft_node(
    builder: &mut GreenNodeBuilder<'static>,
    node: &SyntaxNode,
    prefix: &mut Option<ContainerPrefixState>,
) {
    builder.start_node(node.kind().into());
    if let Some(state) = prefix.as_mut()
        && state.keep_dash_table_prefixes
        && matches!(
            node.kind(),
            SyntaxKind::TABLE_HEADER | SyntaxKind::TABLE_ROW
        )
        && node
            .parent()
            .is_some_and(|parent| parent.kind() == SyntaxKind::SIMPLE_TABLE)
    {
        // Keep container indent separate from the cells' alignment ranges.
        emit_grafted_prefix(builder, state);
    }
    for child in node.children_with_tokens() {
        match child {
            rowan::NodeOrToken::Node(n) => graft_node(builder, &n, prefix),
            rowan::NodeOrToken::Token(t) => {
                emit_grafted_token(builder, t.kind(), t.text(), prefix);
            }
        }
    }
    builder.finish_node();
}
