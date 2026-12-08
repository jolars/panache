//! Recognition and continuation of definition lists and footnote bodies.

use super::{
    ContainerPrefix, FOOTNOTE_INDENT_COLUMNS, Frame, ParserOptions, PrefixCursor, StripOp,
    StrippedLines, byte_index_at_column, container_ops, count_blockquote_markers, is_blank_line,
    leading_indent, list_tail, pandoc_list_continues, quote_prefix, try_parse_definition_marker,
};
use crate::parser::blocks::definition_lists::next_line_is_definition_marker;
use crate::parser::blocks::reference_links::try_parse_footnote_marker;
use crate::parser::blocks::tables::caption_opens_table;
use crate::parser::inlines::inline_footnotes::try_parse_footnote_reference;

pub(super) fn starts_footnote_reference(line: &str) -> bool {
    try_parse_footnote_reference(line.trim_start_matches(' '))
        .is_some_and(|(_, label)| !label.contains([' ', '\t']))
}

pub(in crate::parser::core) fn footnote_marker(
    line: &str,
    options: &ParserOptions,
) -> Option<(usize, String, usize)> {
    if !options.extensions.footnotes || !line.trim_start_matches(' ').starts_with("[^") {
        return None;
    }
    let indent = line.bytes().take_while(|&byte| byte == b' ').count();
    if indent > 3 {
        return None;
    }
    let (id, end) = try_parse_footnote_marker(&line[indent..])?;
    Some((indent, id, indent + end))
}

pub(in crate::parser::core) fn root_definition_term(
    lines: &[&str],
    pos: usize,
    options: &ParserOptions,
) -> bool {
    definition_term(lines, pos, &[], options).is_some()
}

pub(super) fn definition_term(
    lines: &[&str],
    pos: usize,
    frames: &[Frame],
    options: &ParserOptions,
) -> Option<usize> {
    if !options.extensions.definition_lists {
        return None;
    }
    let next = *lines.get(pos + 1)?;
    let candidate = next.trim_start_matches([' ', '\t', '>', '\r', '\n']);
    if !candidate.starts_with([':', '~']) && !candidate.is_empty() {
        return None;
    }
    let prefix = ContainerPrefix::from_ops(&container_ops(frames), true);
    if options.dialect == crate::Dialect::Pandoc
        && !frames.is_empty()
        && frames.iter().all(|frame| matches!(frame, Frame::Quote(_)))
        && leading_indent(next).0 >= 4
        && try_parse_definition_marker(next.trim_start_matches([' ', '\t'])).is_some_and(
            |(marker, ..)| {
                marker != ':'
                    || !caption_opens_table(&StrippedLines::new(lines, pos + 1, &prefix), options)
            },
        )
    {
        return Some(0);
    }
    let blanks =
        next_line_is_definition_marker(&StrippedLines::new(lines, pos, &prefix), pos, options)?;
    let marker_line = lines[pos + 1 + blanks];
    let quote_depth = prefix.bq_depth();
    if options.dialect == crate::Dialect::Pandoc && quote_depth > 0 {
        let matched = ContainerPrefix::match_required_ops(marker_line, prefix.ops());
        let missing = &prefix.ops()[matched.matched_ops..];
        if matches!(missing.first(), Some(StripOp::BlockQuoteMarker))
            && matches!(
                missing
                    .iter()
                    .find(|op| !matches!(op, StripOp::BlockQuoteMarker)),
                Some(StripOp::ListAdvance(_))
            )
        {
            // A lazy marker ends the quoted list instead of turning its
            // last item into a definition term.
            return None;
        }
    }
    if (blanks > 0
        && quote_depth > 0
        && lines[pos + 1..=pos + 1 + blanks].iter().any(|line| {
            if ContainerPrefix::strip_required_ops(line, prefix.ops()).is_some() {
                return false;
            }
            let (depth, tail) = count_blockquote_markers(line);
            !(options.dialect == crate::Dialect::Pandoc
                && depth == quote_depth
                && is_blank_line(tail))
        }))
        || (frames.iter().any(|frame| body_column(frame).is_some())
            && !prefix.resolve(marker_line).reaches_frame())
    {
        return None;
    }
    Some(blanks)
}

pub(super) fn definition_marker(
    line: &str,
    lines: &[&str],
    pos: usize,
    frames: &[Frame],
    options: &ParserOptions,
) -> Option<(char, usize, usize, usize)> {
    let marker = try_parse_definition_marker(line)?;
    if marker.0 == ':' && options.extensions.table_captions {
        let prefix = ContainerPrefix::from_ops(&container_ops(frames), true);
        if caption_opens_table(&StrippedLines::new(lines, pos, &prefix), options) {
            return None;
        }
    }
    Some(marker)
}

pub(super) fn body_column(frame: &Frame) -> Option<usize> {
    match frame {
        Frame::Definition { column, .. } | Frame::Admonition { column } => Some(*column),
        Frame::Footnote => Some(FOOTNOTE_INDENT_COLUMNS),
        _ => None,
    }
}

pub(super) fn body_blank_depth(
    frames: &[Frame],
    matched: usize,
    lines: &[&str],
    next: usize,
    options: &ParserOptions,
) -> usize {
    let Some(mut tail) = lines.get(next).copied() else {
        return 0;
    };
    let mut keep = 0;
    for (index, frame) in frames.iter().enumerate() {
        match frame {
            Frame::Quote(_) => {
                if index >= matched {
                    break;
                }
                let Some((_, content)) = quote_prefix(tail) else {
                    break;
                };
                tail = content;
                keep = index + 1;
            }
            Frame::Item { column, .. } => {
                let Some(content) = list_tail(tail, *column) else {
                    break;
                };
                tail = content;
                keep = index + 1;
            }
            Frame::List { marker, indent } => {
                if pandoc_list_continues(PrefixCursor::new(tail), marker, *indent, options) {
                    keep = index + 1;
                }
            }
            Frame::DefinitionList => {
                if try_parse_definition_marker(tail).is_some()
                    || definition_term(lines, next, &frames[..index], options).is_some()
                {
                    keep = index + 1;
                }
            }
            Frame::DefinitionItem => {
                if try_parse_definition_marker(tail).is_some() {
                    keep = index + 1;
                }
            }
            Frame::Div { .. } | Frame::MystDirective { .. } | Frame::VitePress { .. } => {
                keep = index + 1;
            }
            Frame::Alert => {}
            Frame::Definition { .. } | Frame::Footnote | Frame::Admonition { .. } => {
                let column = body_column(frame).unwrap();
                let minimum = if matches!(frame, Frame::Definition { .. })
                    && options.effective_pandoc_compat() == crate::options::PandocCompat::V3_7
                {
                    column.max(4)
                } else {
                    column
                };
                let indent_probe = if matches!(frame, Frame::Definition { .. }) {
                    count_blockquote_markers(tail).1
                } else {
                    tail
                };
                if leading_indent(indent_probe).0 < minimum {
                    break;
                }
                tail = &tail[byte_index_at_column(tail, column)..];
                keep = index + 1;
            }
        }
    }
    keep
}
