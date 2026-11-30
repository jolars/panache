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
) {
    use super::blockquotes::strip_n_blockquote_markers;

    builder.start_node(SyntaxKind::CODE_BLOCK.into());
    builder.start_node(SyntaxKind::CODE_CONTENT.into());
    for (index, &line) in lines.iter().enumerate() {
        let inner = first
            .filter(|_| index == 0)
            .unwrap_or_else(|| strip_n_blockquote_markers(line, bq_depth));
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
        use crate::parser::utils::marker_utils::parse_blockquote_marker_info;

        for info in parse_blockquote_marker_info(line)
            .into_iter()
            .take(bq_depth)
        {
            emit_one_line_prefix_marker(builder, info.leading_spaces, info.has_trailing_space);
        }
    }
    emit_indented_code_line(builder, inner);
}

pub(crate) fn emit_indented_code_line(builder: &mut GreenNodeBuilder<'static>, line: &str) {
    let (content, newline) = strip_newline(line);
    let blank = line.trim().is_empty();
    let indent = if blank {
        content.len()
    } else {
        leading_indent(content).1
    };
    if indent > 0 {
        builder.token(SyntaxKind::WHITESPACE.into(), &content[..indent]);
    }
    if blank || indent < content.len() {
        builder.token(SyntaxKind::TEXT.into(), &content[indent..]);
    }
    if !newline.is_empty() || blank {
        builder.token(
            SyntaxKind::NEWLINE.into(),
            if newline.is_empty() { "\n" } else { newline },
        );
    }
}

use crate::parser::utils::container_stack::leading_indent;

#[cfg(test)]
mod tests {}
