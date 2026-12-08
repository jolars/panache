//! Indented code block parsing utilities.
//!
//! A block of text indented four spaces (or one tab) is treated as verbatim text.
//! The initial (four space or one tab) indentation is not considered part of the
//! verbatim text and is removed in the output.
//!
//! Note: blank lines in the verbatim text need not begin with four spaces.

use crate::syntax::SyntaxKind;
use rowan::GreenNodeBuilder;

use super::{container_prefix::StrippedLines, vitepress_containers::frame_indent};
use crate::parser::utils::helpers::{is_blank_line, strip_newline};

/// Keep the final quote's padding in the code indent while peeling tabs
/// between quote markers the same way the Pandoc planner does.
pub(crate) fn indented_code_quote_tail(
    line: &str,
    count: usize,
    dialect: crate::Dialect,
) -> Option<&str> {
    let mut tail = line;
    for index in 0..count {
        let (_, start) = crate::parser::utils::marker_utils::try_parse_blockquote_marker(tail)?;
        tail = &tail[start..];
        if index + 1 < count {
            if dialect == crate::Dialect::Pandoc {
                tail = super::code_blocks::pandoc_quote_tab_padding(line, tail).unwrap_or(tail);
            } else {
                tail = &tail[super::container_prefix::tabbed_quote_indent(line, tail)..];
            }
        }
    }
    Some(tail)
}

pub(crate) fn vitepress_indented_code_end(lines: &StrippedLines<'_, '_>) -> usize {
    let start = lines.pos();
    let prefix = lines.prefix();
    let mut end = start + 1;
    for index in start + 1..lines.raw().len() {
        let raw = lines.raw()[index];
        let tail = lines.peek_prefix_at(index);
        let consumed = &raw[..raw.len() - tail.len()];
        if consumed.bytes().filter(|&byte| byte == b'>').count() < prefix.bq_depth() {
            break;
        }
        if is_blank_line(tail) {
            continue;
        }
        if !prefix.resolve(raw).reaches_frame() || frame_indent(tail, consumed).0 < 4 {
            break;
        }
        end = index + 1;
    }

    end
}

pub(crate) fn emit_vitepress_indented_code(
    builder: &mut GreenNodeBuilder<'static>,
    lines: &StrippedLines<'_, '_>,
    end: usize,
) {
    builder.start_node(SyntaxKind::CODE_BLOCK.into());
    builder.start_node(SyntaxKind::CODE_CONTENT.into());
    for index in lines.pos()..end {
        let line = lines.emit_or_dispatch_tail(builder, index);
        let (content, newline) = strip_newline(line);
        let text = content.trim_start_matches([' ', '\t']);
        if content.len() > text.len() {
            builder.token(
                SyntaxKind::WHITESPACE.into(),
                &content[..content.len() - text.len()],
            );
        }
        if !text.is_empty() {
            builder.token(SyntaxKind::TEXT.into(), text);
        }
        if !newline.is_empty() {
            builder.token(SyntaxKind::NEWLINE.into(), newline);
        }
    }
    builder.finish_node();
    builder.finish_node();
}

pub(crate) fn emit_planned_indented_code_block(
    builder: &mut GreenNodeBuilder<'static>,
    lines: &[&str],
    bq_depth: usize,
    first: Option<&str>,
    dialect: crate::Dialect,
) {
    builder.start_node(SyntaxKind::CODE_BLOCK.into());
    builder.start_node(SyntaxKind::CODE_CONTENT.into());
    for (index, &line) in lines.iter().enumerate() {
        let inner = first
            .filter(|_| index == 0)
            .unwrap_or_else(|| indented_code_quote_tail(line, bq_depth, dialect).unwrap_or(line));
        emit_indented_code_line_with_prefix(builder, line, inner, bq_depth, index == 0);
    }
    builder.finish_node();
    builder.finish_node();
}

fn emit_indented_code_line_with_prefix(
    builder: &mut GreenNodeBuilder<'static>,
    line: &str,
    inner: &str,
    bq_depth: usize,
    first_line: bool,
) {
    if bq_depth > 0 && !first_line {
        use super::blockquotes::emit_one_line_prefix_marker;
        use crate::parser::utils::marker_utils::try_parse_blockquote_marker;

        let prefix = &line[..line.len() - inner.len()];
        if prefix.contains(['\t', '\r']) {
            builder.token(SyntaxKind::LINE_PREFIX.into(), prefix);
        } else {
            let mut prefix = prefix;
            while let Some((marker_end, content)) = try_parse_blockquote_marker(prefix) {
                emit_one_line_prefix_marker(builder, marker_end - 1, &prefix[marker_end..content]);
                prefix = &prefix[content..];
            }
        }
    }
    emit_indented_code_line(builder, inner);
}

pub(crate) fn emit_indented_code_line(builder: &mut GreenNodeBuilder<'static>, line: &str) {
    let (content, newline) = strip_newline(line);
    let indent = leading_indent(content).1;
    if indent > 0 {
        builder.token(SyntaxKind::WHITESPACE.into(), &content[..indent]);
    }
    if indent < content.len() || is_blank_line(content) {
        builder.token(SyntaxKind::TEXT.into(), &content[indent..]);
    }
    if !newline.is_empty() {
        builder.token(SyntaxKind::NEWLINE.into(), newline);
    }
}

use crate::parser::utils::container_stack::leading_indent;

#[cfg(test)]
mod tests {}
