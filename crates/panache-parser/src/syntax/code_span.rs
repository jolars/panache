//! Column-aware code-span payload extraction.
//!
//! A code span's bytes are not its content: pandoc's `tabFilter` expands every
//! tab *before* the reader runs, so a tab inside a code span is worth however
//! many columns it takes to reach the next tab stop **from its column in the
//! original line**. Reading the `INLINE_CODE_CONTENT` tokens on their own
//! therefore loses information, which is why both the pandoc-native projector
//! and the formatter go through [`code_span_payload`] instead.

use crate::parser::utils::container_stack::{
    FOOTNOTE_INDENT_COLUMNS, leading_indent_from, match_indent,
};
use crate::syntax::{AstNode, ListItem, SyntaxKind, SyntaxNode, SyntaxToken};
use rowan::NodeOrToken;

/// The content of the `INLINE_CODE` node `node`, with tabs expanded the way
/// pandoc's `tabFilter` does — from each tab's column in the source line,
/// counting any container prefix, since none of it has been stripped yet.
///
/// A code span therefore cannot be read token-text-wise: `` a`x\ty`b `` is
/// `Code "x y"` (the tab starts at column 3) while `` `x\n\ty` `` is
/// `Code "x     y"` (it starts at column 0). Internal line endings are kept as
/// `\n`; collapsing them to spaces is the caller's job, because the projector
/// and the formatter disagree about the surrounding padding.
///
/// The gobble closes the one gap the CST cannot express. Pandoc's `listLine`
/// takes an item's content column off every continuation line, and the parser
/// mirrors that by holding those bytes out of the span as `WHITESPACE`. A tab
/// straddling the content column has no byte boundary to split on — the CST is
/// byte-lossless, so the parser must leave it whole in the payload — and the
/// columns it loses to the gobble are subtracted here instead.
pub fn code_span_payload(node: &SyntaxNode, tab_width: usize) -> String {
    let tab_width = tab_width.max(1);
    let Some(first) = node.first_token() else {
        return String::new();
    };
    let (mut col, mut in_indent) = token_line_context(&first, tab_width);
    let gobble = list_gobble_columns(node, tab_width);
    let mut out = String::new();
    for el in node.children_with_tokens() {
        match el {
            NodeOrToken::Token(t) => {
                let expanded =
                    expand_span_tabs(t.text(), &mut col, &mut in_indent, gobble, tab_width);
                if t.kind() == SyntaxKind::INLINE_CODE_CONTENT {
                    out.push_str(&expanded);
                }
                if t.kind() == SyntaxKind::LINE_PREFIX {
                    in_indent = true;
                }
            }
            NodeOrToken::Node(n) => {
                expand_span_tabs(
                    &n.text().to_string(),
                    &mut col,
                    &mut in_indent,
                    gobble,
                    tab_width,
                );
            }
        }
    }
    out
}

/// Copy literal code tabs while applying CommonMark's continuation indentation.
pub fn commonmark_code_span_payload(node: &SyntaxNode) -> String {
    let ancestors: Vec<_> = node.ancestors().collect();
    let mut list_columns = Vec::new();
    let mut quote_depth = 0;
    for ancestor in ancestors.into_iter().rev() {
        if ancestor.kind() == SyntaxKind::BLOCK_QUOTE {
            quote_depth += 1;
        } else if let Some(column) =
            ListItem::cast(ancestor).and_then(|item| item.source_content_column(false))
        {
            list_columns.push((quote_depth, column));
        }
    }

    let mut output = String::new();
    let mut prefix = String::new();
    let mut continuation = false;
    for token in node
        .children_with_tokens()
        .filter_map(NodeOrToken::into_token)
    {
        if token.kind() == SyntaxKind::LINE_PREFIX {
            prefix.push_str(token.text());
        } else if token.kind() == SyntaxKind::INLINE_CODE_CONTENT {
            for mut line in token.text().split_inclusive('\n') {
                if continuation {
                    let column = advance_columns(&prefix, 0, 4);
                    let (indent, bytes) = leading_indent_from(line, column);
                    if line[..bytes].contains('\t') {
                        let marked_quotes = prefix.bytes().filter(|&b| b == b'>').count();
                        let list_column = list_columns
                            .iter()
                            .rev()
                            .find(|&&(depth, _)| depth <= marked_quotes)
                            .map_or(0, |&(_, column)| column);
                        if marked_quotes == quote_depth && column + indent >= list_column {
                            line = &line[bytes..];
                        } else if column < list_column && column + indent >= list_column {
                            // A tab crossing the list indent leaves spaces on a lazy quote line.
                            let width = list_column - column;
                            let matched = match_indent(line, column, width);
                            let leftover = matched.columns + matched.straddling_tab_width - width;
                            output.extend(std::iter::repeat_n(' ', leftover));
                            line = &line[matched.bytes_through_tab()..];
                        } else if prefix.ends_with('>') && line.starts_with('\t') {
                            // A present quote marker takes one column of padding
                            // even when an inner quote marker is missing.
                            output.extend(std::iter::repeat_n(' ', 3 - column % 4));
                            line = &line[1..];
                        }
                    }
                    prefix.clear();
                }
                output.push_str(line);
                continuation = line.ends_with('\n');
            }
        }
    }
    output
}

fn expand_span_tabs(
    text: &str,
    col: &mut usize,
    in_indent: &mut bool,
    gobble: usize,
    tab_width: usize,
) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\t' => {
                let next = (*col / tab_width + 1) * tab_width;
                let from = if *in_indent { (*col).max(gobble) } else { *col };
                for _ in from..next {
                    out.push(' ');
                }
                *col = next;
            }
            '\n' => {
                out.push(c);
                *col = 0;
                *in_indent = true;
            }
            '\r' if chars.peek() == Some(&'\n') => {}
            '\r' => out.push(c),
            ' ' => {
                out.push(c);
                *col += 1;
            }
            _ => {
                out.push(c);
                *col += 1;
                *in_indent = false;
            }
        }
    }
    out
}

fn token_line_context(token: &SyntaxToken, tab_width: usize) -> (usize, bool) {
    let mut pieces: Vec<String> = Vec::new();
    let mut in_indent = true;
    let mut cur = token.prev_token();
    while let Some(t) = cur {
        let text = t.text();
        if let Some(idx) = text.rfind('\n') {
            let tail = &text[idx + 1..];
            if !is_indent_run(tail) {
                in_indent = false;
            }
            pieces.push(tail.to_string());
            break;
        }
        if !matches!(
            t.kind(),
            SyntaxKind::BLOCK_QUOTE_MARKER | SyntaxKind::LINE_PREFIX
        ) && !is_indent_run(text)
        {
            in_indent = false;
        }
        pieces.push(text.to_string());
        cur = t.prev_token();
    }
    let col = pieces
        .iter()
        .rev()
        .fold(0usize, |col, piece| advance_columns(piece, col, tab_width));
    (col, in_indent)
}

fn is_indent_run(s: &str) -> bool {
    s.chars().all(|c| c == ' ' || c == '\t')
}

fn advance_columns(text: &str, mut col: usize, tab_width: usize) -> usize {
    for c in text.chars() {
        match c {
            '\t' => col = (col / tab_width + 1) * tab_width,
            '\n' => col = 0,
            '\r' => {}
            _ => col += 1,
        }
    }
    col
}

/// Columns pandoc gobbles off every continuation line of the innermost
/// marker-introduced container holding `node` — that container's content
/// column, measured in the source line so nesting and blockquote prefixes are
/// already counted. Zero when no such container encloses `node`.
///
/// A list item (`listLine`) and a definition body share the rule and the
/// shape: a marker token, optionally its trailing spaces, then the content
/// column. The innermost one wins, and because the column is absolute, an
/// enclosing container's own gobble is already folded into it.
///
/// A footnote definition gobbles by the same rule but computes its column
/// differently: `noteBlock` strips a fixed `indentSpaces` (4) from every
/// continuation line regardless of how wide the `[^label]:` marker is, so the
/// column is the definition's own start column plus 4 — not the marker width.
fn list_gobble_columns(node: &SyntaxNode, tab_width: usize) -> usize {
    let Some(item) = node.ancestors().find(|a| {
        matches!(
            a.kind(),
            SyntaxKind::LIST_ITEM | SyntaxKind::DEFINITION | SyntaxKind::FOOTNOTE_DEFINITION
        )
    }) else {
        return 0;
    };
    if item.kind() == SyntaxKind::FOOTNOTE_DEFINITION {
        let Some(first) = item.first_token() else {
            return 0;
        };
        return token_line_context(&first, tab_width).0 + FOOTNOTE_INDENT_COLUMNS;
    }
    let marker_kind = if item.kind() == SyntaxKind::DEFINITION {
        SyntaxKind::DEFINITION_MARKER
    } else {
        SyntaxKind::LIST_MARKER
    };
    let tokens: Vec<SyntaxToken> = item
        .children_with_tokens()
        .filter_map(|el| el.into_token())
        .collect();
    let Some(i) = tokens.iter().position(|t| t.kind() == marker_kind) else {
        return 0;
    };
    let marker = &tokens[i];
    let mut col = advance_columns(
        marker.text(),
        token_line_context(marker, tab_width).0,
        tab_width,
    );
    if let Some(ws) = tokens.get(i + 1)
        && ws.kind() == SyntaxKind::WHITESPACE
        && !ws.text().contains('\n')
    {
        col = advance_columns(ws.text(), col, tab_width);
    }
    col
}
