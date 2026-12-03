//! Match the prefixes of open frames before dispatching a block.

use super::{
    Event, Frame, ListMarkerMatch, OpenListHint, Planner, Prefix, absorb_quote_indent, alpha_hint,
    body_column, commonmark_list_indent, commonmark_quote_fence_padding, gobbled_indent_prefix_len,
    is_blank_line, is_directive_closing_fence, leading_indent, markers_match,
    pandoc_quote_dispatch_tail, quote_prefix, quote_prefix_with_indent, raw_blocks,
    restore_trailing_indent, try_parse_atx_heading, try_parse_horizontal_rule,
    try_parse_list_marker, try_parse_list_marker_at_indent, vitepress,
};
use crate::options::Dialect;
use crate::parser::utils::container_stack::match_indent;

use super::{
    ListMarker, PrefixCursor, advance_list_indent, marker, pandoc_list_continues, quote_tail,
};

pub(super) struct FrameMatch<'a> {
    pub remaining: &'a str,
    pub prefixes: Vec<Prefix<'a>>,
    pub matched: usize,
    pub sibling: Option<ListMarkerMatch>,
    pub list_columns: usize,
    pub list_frame_start: &'a str,
    pub indented_quote_tail: Option<&'a str>,
    pub tabbed_definition_indent: Option<usize>,
    pub myst_close: Option<(usize, &'a str, usize, u8)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum QuoteBlock {
    Heading,
    RawTex,
}

pub(super) fn follows_closed_fence(previous: Option<&Event<'_>>) -> bool {
    match previous {
        Some(
            Event::Fence(_, _, _, _, body)
            | Event::PlannedFence(_, _, _, _, body, _)
            | Event::BodyFence(_, _, _, _, _, body, false),
        ) => body.closed(),
        _ => false,
    }
}

impl<'a> Planner<'a, '_> {
    /// Pandoc collects a quote's unmarked lines before parsing its blocks.
    /// A completed block can therefore be followed immediately by another
    /// block even when the new line supplies fewer quote markers.
    pub(super) fn unmarked_quote_block(
        &self,
        line: &'a str,
        matched: usize,
        previous_line: Option<&str>,
    ) -> Option<(QuoteBlock, &'a str, &'a str)> {
        let previous = self.events.last();
        let after_reference = matches!(previous, Some(Event::Reference(..)));
        let after_fence = self.options.extensions.raw_tex && follows_closed_fence(previous);
        if self.options.dialect != Dialect::Pandoc
            || !(after_reference || after_fence)
            || !self.paragraph.is_empty()
            || !previous_line.is_some_and(|line| !is_blank_line(line))
            || !self.frames[matched..]
                .iter()
                .all(|frame| matches!(frame, Frame::Quote(_)))
        {
            return None;
        }
        let (_, indent) = leading_indent(line);
        let (prefix, content) = line.split_at(indent);
        let block = if after_reference && try_parse_atx_heading(content).is_some() {
            QuoteBlock::Heading
        } else if after_fence && raw_blocks::raw_tex_environment(content).is_some() {
            QuoteBlock::RawTex
        } else {
            return None;
        };
        Some((block, prefix, content))
    }

    pub(super) fn commonmark_blank_depth(
        &self,
        next_line: Option<&str>,
        matched: usize,
        marked_list_blank: bool,
    ) -> usize {
        let options = self.options;
        let raw = next_line.unwrap_or_default();
        let mut cursor = next_line.map(PrefixCursor::new);
        let mut depth = 0;
        for frame in &self.frames {
            if matches!(frame, Frame::MystDirective { .. } | Frame::VitePress { .. }) {
                depth += 1;
                continue;
            }
            let Some(mut prefix) = cursor else { break };
            let next = prefix.tail;
            match frame {
                Frame::Quote(_) if marked_list_blank && depth < matched => {
                    let Some(inner) = quote_tail(next, 1) else {
                        break;
                    };
                    cursor = Some(PrefixCursor::after_prefix(raw, inner));
                }
                Frame::Quote(_) => break,
                Frame::Div { .. } => {}
                Frame::List { marker: first, .. } => {
                    let Some(Frame::Item {
                        column,
                        empty_opener,
                    }) = self.frames.get(depth + 1)
                    else {
                        if marker(next, options)
                            .is_some_and(|next| markers_match(first, &next.marker, options.dialect))
                        {
                            depth += 1;
                        }
                        break;
                    };
                    let next_indent = prefix.indent();
                    if next_indent < *column || *empty_opener {
                        if next_indent < 4
                            && let Some(next) = try_parse_list_marker_at_indent(
                                next,
                                next_indent,
                                options,
                                super::OpenListHint::None,
                            )
                            && markers_match(first, &next.marker, options.dialect)
                        {
                            // Keep the blank in an ordered sublist
                            // when the next marker also matches
                            // that list within its indentation tolerance.
                            depth += if matches!(
                                self.frames.get(depth + 2),
                                Some(Frame::List { marker: inner @ ListMarker::Ordered(_), indent })
                                    if (*column + indent).abs_diff(next_indent) <= 3
                                        && markers_match(inner, &next.marker, options.dialect)
                            ) {
                                3
                            } else {
                                1
                            };
                        }
                        break;
                    }
                }
                Frame::Item { column, .. } => {
                    if !prefix.advance(*column) {
                        break;
                    }
                    cursor = Some(prefix);
                }
                _ => unreachable!("Pandoc body in CommonMark planner"),
            }
            depth += 1;
        }
        if marked_list_blank {
            let explicit = self.frames[..matched]
                .iter()
                .rposition(|frame| matches!(frame, Frame::Quote(_)));
            depth = depth.max(explicit.map_or(0, |index| index + 1));
        }
        depth
    }

    pub(super) fn list_depth_after_blank(
        &self,
        next: Option<&str>,
        matched: usize,
        quote_depth: usize,
    ) -> Option<usize> {
        let options = self.options;
        let commonmark = options.dialect == Dialect::CommonMark;
        let raw = next?;
        let mut cursor = Some(PrefixCursor::new(raw));
        let mut inside_item = false;
        for frame in &self.frames[..matched] {
            cursor = match frame {
                Frame::Quote(_) => {
                    cursor.and_then(|prefix| {
                        let line = prefix.tail;
                        quote_prefix(line)
                            .map(|(_, tail)| tail)
                            .or_else(|| {
                                // An unmarked sibling can continue a
                                // Pandoc list inside this marked quote.
                                (!commonmark && !inside_item && quote_depth > 0)
                                    .then(|| line.trim_start_matches([' ', '\t']))
                            })
                            .map(|tail| PrefixCursor::after_prefix(raw, tail))
                    })
                }
                Frame::Item { column, .. } => {
                    inside_item = true;
                    cursor.and_then(|prefix| advance_list_indent(prefix, *column))
                }
                _ => cursor,
            };
        }
        if let Some(Frame::Item { column, .. }) = self.frames.get(matched)
            && let Some(mut prefix) = cursor.and_then(|prefix| {
                (!commonmark || prefix.indent() >= *column)
                    .then(|| advance_list_indent(prefix, *column))
                    .flatten()
            })
        {
            let mut depth = matched + 1;
            while let Some(frame) = self.frames.get(depth) {
                match frame {
                    Frame::List { marker, indent } => {
                        if !pandoc_list_continues(prefix, marker, *indent, options)
                            && !matches!(self.frames.get(depth + 1),
                                Some(Frame::Item { column, .. }) if advance_list_indent(prefix, *column).is_some())
                        {
                            break;
                        }
                    }
                    Frame::Item { column, .. } => {
                        let Some(content) = advance_list_indent(prefix, *column) else {
                            break;
                        };
                        prefix = content;
                    }
                    Frame::Quote(_) => break,
                    _ => {}
                }
                depth += 1;
            }
            return Some(depth);
        }
        if let Some(Frame::List {
            marker: first,
            indent,
        }) = self.frames.get(matched.wrapping_sub(1))
            && cursor.is_some_and(|prefix| pandoc_list_continues(prefix, first, *indent, options))
        {
            return Some(matched);
        }
        None
    }

    pub(super) fn match_frames(
        &mut self,
        line: &'a str,
        after_marked_blank: bool,
    ) -> FrameMatch<'a> {
        let options = self.options;
        let commonmark = options.dialect == Dialect::CommonMark;
        let mut remaining = line;
        let mut prefixes = Vec::new();
        let mut matched = 0;
        let mut sibling = None;
        let mut list_columns = 0;
        let mut list_frame_start = line;
        let mut indented_quote_tail = None;
        let mut tabbed_definition_indent = None;
        let mut myst_close = None;
        while let Some(frame) = self.frames.get(matched) {
            let (indent, indent_bytes) = leading_indent(remaining);
            let indent =
                if commonmark && (list_columns > 0 || remaining[..indent_bytes].contains('\t')) {
                    commonmark_list_indent(line, list_frame_start, list_columns)
                } else if list_columns > 0
                    && prefixes.iter().all(|p| matches!(p, Prefix::Indent(_)))
                    && remaining[..indent_bytes].contains('\t')
                {
                    leading_indent(line).0.saturating_sub(list_columns)
                } else {
                    indent
                };
            match frame {
                Frame::Quote(_) => {
                    let quote = if commonmark
                        || (list_columns > 0 && remaining[..indent_bytes].contains('\t'))
                    {
                        quote_prefix_with_indent(remaining, indent, &mut prefixes)
                    } else {
                        quote_prefix(remaining)
                    };
                    let Some((mut prefix, tail)) = quote else {
                        if !commonmark
                            && !matches!(self.frames[..matched].last(), Some(Frame::Item { .. }))
                            && let Some(list_index) =
                                (matched + 1..self.frames.len()).find(|&index| {
                                    !matches!(
                                        self.frames[index],
                                        Frame::Quote(_) | Frame::Div { .. }
                                    )
                                })
                            && let Frame::List {
                                marker: first,
                                indent: base,
                            } = &self.frames[list_index]
                        {
                            // Pandoc can gobble indentation on an unmarked
                            // quote line before recognizing a sibling item.
                            let lazy_sibling = (after_marked_blank || indent >= 4)
                                && !self.frames[..matched]
                                    .iter()
                                    .any(|frame| matches!(frame, Frame::Item { .. }));
                            let (candidate, columns) = if lazy_sibling {
                                (&remaining[indent_bytes..], 0)
                            } else {
                                (remaining, indent)
                            };
                            let hint = if columns == *base {
                                alpha_hint(first)
                            } else {
                                OpenListHint::None
                            };
                            let next = (columns.abs_diff(*base) <= 3
                                && (indent < 4 || try_parse_horizontal_rule(candidate).is_none()))
                            .then(|| try_parse_list_marker(candidate, options, hint))
                            .flatten();
                            if let Some(next) = next {
                                let continues_list =
                                    markers_match(first, &next.marker, options.dialect);
                                if continues_list {
                                    sibling = Some(next);
                                    matched = list_index + 1;
                                } else if lazy_sibling {
                                    matched = list_index;
                                } else {
                                    break;
                                }
                                if lazy_sibling && indent_bytes > 0 {
                                    prefixes.push(Prefix::Indent(&remaining[..indent_bytes]));
                                    remaining = candidate;
                                }
                            }
                        }
                        break;
                    };
                    if commonmark {
                        absorb_quote_indent(&mut prefix, &mut prefixes);
                        list_frame_start = tail;
                        list_columns = 0;
                    } else if matches!(
                        prefixes.as_slice(),
                        [.., Prefix::Indent(_), Prefix::Indent(_)]
                    ) && self.frames[..matched]
                        .iter()
                        .any(|frame| body_column(frame).is_some())
                    {
                        let first = restore_trailing_indent(line, remaining, &mut prefixes);
                        prefixes.push(Prefix::Indent(&first[..first.len() - remaining.len()]));
                    }
                    prefixes.push(prefix);
                    remaining = tail;
                    indented_quote_tail = Some(tail);
                    if !commonmark
                        && let Some(content) =
                            pandoc_quote_dispatch_tail(line, tail).or_else(|| {
                                let column = self.frames.get(matched + 1).and_then(body_column)?;
                                let content = tail.strip_prefix('\t')?;
                                (line[..line.len() - tail.len()].ends_with('>')
                                    && leading_indent(content).0 >= column)
                                    .then_some(content)
                            })
                    {
                        prefixes.push(Prefix::Indent(&tail[..1]));
                        remaining = content;
                    }
                }
                Frame::MystDirective {
                    fence_char,
                    fence_count,
                } => {
                    let tail = commonmark_quote_fence_padding(line, remaining, true);
                    if is_directive_closing_fence(tail, *fence_char, *fence_count) {
                        myst_close = Some((matched, remaining, prefixes.len(), *fence_char));
                    }
                }
                Frame::Alert
                | Frame::DefinitionList
                | Frame::DefinitionItem
                | Frame::Div { .. }
                | Frame::VitePress { .. } => {}
                Frame::Definition { .. } | Frame::Footnote | Frame::Admonition { .. } => {
                    let column = body_column(frame).unwrap();
                    if indent < column || is_blank_line(remaining) {
                        break;
                    }
                    let prefix_len = line.len() - remaining.len();
                    let bytes = if !commonmark
                        && matches!(frame, Frame::Definition { .. })
                        && prefixes
                            .iter()
                            .all(|part| matches!(part, Prefix::Indent(_)))
                        && remaining[..indent_bytes].contains('\t')
                        && vitepress::prefix_column(&line[..prefix_len]) < list_columns
                    {
                        // A single tab can span both the item and definition
                        // prefixes. Measure both from the physical line.
                        let content_column = list_columns + column;
                        tabbed_definition_indent =
                            Some(leading_indent(line).0.saturating_sub(content_column));
                        gobbled_indent_prefix_len(line, content_column) - prefix_len
                    } else {
                        gobbled_indent_prefix_len(remaining, column)
                    };
                    let (indent, tail) = remaining.split_at(bytes);
                    prefixes.push(Prefix::Indent(indent));
                    remaining = tail;
                    if commonmark {
                        list_frame_start = tail;
                        list_columns = 0;
                    }
                }
                Frame::List {
                    marker: first,
                    indent: list_indent,
                } => {
                    let hint = if indent == *list_indent {
                        alpha_hint(first)
                    } else {
                        OpenListHint::None
                    };
                    let item_column = match self.frames.get(matched + 1) {
                        Some(Frame::Item { column, .. }) => *column,
                        _ => 4,
                    };
                    sibling = (indent < item_column && indent < 4)
                        .then(|| try_parse_list_marker(remaining, options, hint))
                        .flatten()
                        .filter(|next| markers_match(first, &next.marker, options.dialect));
                    if sibling.is_some() {
                        matched += 1;
                        break;
                    }
                }
                Frame::Item {
                    column,
                    empty_opener,
                } => {
                    // The marker's padding was measured at the source tab
                    // stop. A continuation after a quote can reach the same
                    // column without the tab straddling the item indent.
                    let quoted_tab_indent = (!commonmark
                        && remaining[..indent_bytes].contains('\t')
                        && prefixes
                            .iter()
                            .any(|prefix| matches!(prefix, Prefix::Quote(_, true))))
                    .then(|| {
                        let start = vitepress::prefix_column(&line[..line.len() - remaining.len()]);
                        match_indent(remaining, start, *column)
                    })
                    .filter(|indent| indent.columns == *column);
                    if !commonmark
                        && indent < *column
                        && matches!(self.frames.get(matched + 1), Some(Frame::Quote(_)))
                        && quote_prefix(remaining).is_some_and(|(_, tail)| {
                            is_blank_line(tail)
                                || (matches!(self.events.last(), Some(Event::PandocHtml(_)))
                                    && try_parse_horizontal_rule(tail).is_some())
                        })
                    {
                        matched += 1;
                        continue;
                    }
                    if (indent < *column && quoted_tab_indent.is_none())
                        || (!commonmark && is_blank_line(remaining))
                    {
                        break;
                    }
                    let bytes = quoted_tab_indent.map_or_else(
                        || gobbled_indent_prefix_len(remaining, *column),
                        |indent| indent.bytes,
                    );
                    let (indent, tail) = remaining.split_at(bytes);
                    list_columns += column;
                    prefixes.push(Prefix::Indent(indent));
                    remaining = tail;
                    if commonmark
                        && *empty_opener
                        && !is_blank_line(remaining)
                        && let Frame::Item { empty_opener, .. } = &mut self.frames[matched]
                    {
                        *empty_opener = false;
                    }
                }
            }
            matched += 1;
        }
        FrameMatch {
            remaining,
            prefixes,
            matched,
            sibling,
            list_columns,
            list_frame_start,
            indented_quote_tail,
            tabbed_definition_indent,
            myst_close,
        }
    }
}
