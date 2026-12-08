//! Plan mixed container transitions before writing any CST nodes.

mod bodies;
mod continuation;
mod fences;

use bodies::{body_blank_depth, body_column, definition_marker, definition_term};
pub(super) use bodies::{footnote_marker, root_definition_term};
pub(super) use continuation::DisplayMathClosers;
use continuation::{FrameMatch, ListTransition, QuoteBlock, follows_closed_fence};
pub(super) use fences::FenceLookahead;
use fences::{PandocFenceOwner, myst_closer, plan_pandoc_lazy_quote_fence};

use std::{borrow::Cow, cell::RefCell, ops::Range};

use rowan::GreenNodeBuilder;

use super::super::blocks::admonitions::emit_admonition_marker_line;
use super::super::blocks::admonitions::{AdmonitionOpen, try_parse_admonition_open};
use super::super::blocks::blockquotes::{
    emit_alert_header, emit_one_blockquote_marker, emit_one_line_prefix_marker,
    github_alert_marker_len, strip_n_blockquote_markers,
};
use super::super::blocks::code_blocks::{
    FenceBody, FenceInfo, commonmark_quote_fence_padding, emit_planned_fenced_code_block,
    emit_planned_fenced_math_block, has_bare_fence_closer_at_quote_depth, is_closing_fence,
    is_gfm_math_fence, pandoc_quote_tab_padding, plan_fence_body, plan_fence_run,
    try_parse_fence_open,
};
use super::super::blocks::container_prefix::{
    ContainerPrefix, PrefixCursor, StripOp, StrippedLines, lazy_gobble_trim, match_quote_prefix,
};
use super::super::blocks::definition_lists::{
    emit_definition_marker, emit_term, try_parse_definition_marker,
};
use super::super::blocks::fenced_divs::{
    DivFenceInfo, is_div_closing_fence, try_parse_div_fence_open,
};
use super::super::blocks::fenced_divs::{emit_div_fence_close_with_prefix, emit_div_fence_open};
use super::super::blocks::headings::{
    HeadingInlineLookahead, emit_atx_heading, emit_setext_underline, prepare_jupyter_heading,
    try_parse_atx_heading, try_parse_setext_heading,
};
use super::super::blocks::horizontal_rules::{
    emit_horizontal_rule_with_prefix, try_parse_horizontal_rule,
};
use super::super::blocks::html_blocks::{
    PreparedCommonMarkHtml, ends_at_blank_line, is_closing_marker, prepare_commonmark_html_block,
};
use super::super::blocks::hugo::{self, PreparedShortcode};
use super::super::blocks::indented_code::{
    emit_indented_code_line, emit_planned_indented_code_block, emit_vitepress_indented_code,
    indented_code_quote_tail, vitepress_indented_code_end,
};
use super::super::blocks::jupyter::LookaheadCache;
use super::super::blocks::line_blocks::{PreparedLineBlock, try_parse_line_block_start};
use super::super::blocks::lists::{
    ListMarker, ListMarkerMatch, OpenListHint, OrderedMarker, emit_list_item_with_checkbox,
    is_task_checkbox, list_item_content_col, marker_spaces_after, marker_start_number,
    markers_match, try_parse_list_marker, try_parse_list_marker_at_indent,
};
use super::super::blocks::metadata::prepare_container_yaml_content;
use super::super::blocks::myst_directives::{
    DirectiveCloser, DirectiveOpen, PreparedDirective, emit_directive_close,
    is_directive_closing_fence, try_parse_directive_open,
};
use super::super::blocks::myst_targets::Leaf as MystLeaf;
use super::super::blocks::raw_blocks::{self, emit_raw_tex_block};
use super::super::blocks::reference_links::emit_reference_definition_spans;
use super::super::blocks::reference_links::{
    can_start_reference_definition, emit_footnote_marker, line_is_mmd_link_attribute_continuation,
    probe_reference_definition,
};
use super::super::blocks::svelte::SvelteBlockInfo;
use super::super::blocks::tables::{
    DashTableKind, LineView, PreparedDashTable, PreparedGridTable, PreparedPipeTable,
    is_table_caption_start, prepare_dash_table_at, prepare_grid_table, prepare_pipe_table,
    try_parse_pipe_separator,
};
use super::super::blocks::vitepress_containers::{
    self as vitepress, Boundary, Leaf as VitePressLeaf, OpenContainer,
};
use super::super::diagnostics::Diagnostics;
use super::super::inlines::math::pending_jupyter_math;
use super::super::inlines::sink::{InjectedMarker, MarkerInjectingSink};
use super::super::utils::container_stack::{
    FOOTNOTE_INDENT_COLUMNS, OpenDisplayMath, byte_index_at_column, gobbled_indent_prefix_len,
    leading_indent, leading_indent_from,
};
use super::super::utils::helpers::{is_blank_line, strip_newline};
use super::super::utils::marker_utils::count_blockquote_markers;
use super::super::utils::text_buffer::ParagraphBuffer;
use super::{
    HtmlBlockType, ParagraphMath, ReferenceSpans, SoftbreakFusion, bare_backtick_run, emit_blank,
    fence_enabled, html, inline::InlineContent, is_quote_prose, paragraph_is_standalone_image,
    reference_definition_spans, try_parse_html_block_start,
};
use crate::options::{Dialect, Flavor, ParserOptions};
use crate::syntax::SyntaxKind as K;

pub(super) enum Event<'a> {
    Open(K),
    Close,
    QuoteMarker(usize, &'a str),
    QuoteLinePrefix(usize, &'a str),
    Alert(&'a str, &'a str, &'a str, usize),
    Item(&'a str, ListMarkerMatch, bool),
    Paragraph(K, InlineContent<'a>, bool, bool),
    Term(&'a str),
    DefinitionMarker(&'a str, char, &'a str),
    FootnoteMarker(&'a str, String, &'a str),
    Blank(&'a str),
    Newline(&'a str),
    Whitespace(&'a str),
    LinePrefix(&'a str),
    Fence(
        usize,
        FenceInfo,
        ContainerPrefix,
        Option<&'a str>,
        FenceBody,
    ),
    PlannedFence(
        usize,
        FenceInfo,
        ContainerPrefix,
        Option<&'a str>,
        FenceBody,
        bool,
    ),
    VitePressIndentedCode(Range<usize>, ContainerPrefix, &'a str, &'a str),
    BodyFence(
        usize,
        FenceInfo,
        ContainerPrefix,
        &'a str,
        &'a str,
        FenceBody,
        bool,
    ),
    IndentedCode(Range<usize>, usize, Option<&'a str>),
    PlannedIndentedCode(Vec<(&'a str, &'a str)>),
    OpenDiv(&'a str, DivFenceInfo),
    OpenAdmonition(&'a str, &'a str, AdmonitionOpen),
    CloseDiv(&'a str, &'a str),
    Atx(&'a str, usize),
    BufferedAtx(ParagraphBuffer, usize),
    HugoAtx(PreparedShortcode, usize),
    Hugo(PreparedShortcode, bool),
    Svelte(&'a str, SvelteBlockInfo),
    MystDirective(
        usize,
        &'a str,
        ContainerPrefix,
        DirectiveOpen,
        PreparedDirective,
    ),
    MystClose(&'a str, &'a str, u8),
    MystLeaf(&'a str, MystLeaf),
    VitePressOpen(&'a str, OpenContainer),
    VitePressClose(usize, ContainerPrefix),
    VitePressLeaf(&'a str, usize, VitePressLeaf),
    AtxWithPrefix(&'a str, usize, &'a str),
    Rule(&'a str, &'a str),
    Metadata(usize, usize, &'a str, super::YamlContentOutcome),
    Setext(InlineContent<'a>, Vec<Prefix<'a>>, &'a str),
    HeldSetext(InlineContent<'a>, usize, ContainerPrefix),
    GridTable(usize, ContainerPrefix, PreparedGridTable, &'a str, &'a str),
    DashTable(
        usize,
        ContainerPrefix,
        PreparedDashTable,
        Option<(&'a str, &'a str)>,
    ),
    PipeTable(usize, ContainerPrefix, PreparedPipeTable, bool),
    BodyPipeTable(
        Range<usize>,
        ContainerPrefix,
        PreparedPipeTable,
        &'a str,
        &'a str,
    ),
    Reference(Vec<Prefix<'a>>, PlannedReference<'a>),
    Html(PreparedCommonMarkHtml<'a>),
    PandocHtml(html::PreparedHtml<'a>),
    LineBlock(usize, ContainerPrefix, PreparedLineBlock, &'a str, &'a str),
    RawTex(
        Range<usize>,
        ContainerPrefix,
        Option<(&'a str, &'a str)>,
        bool,
    ),
}

enum Frame {
    DefinitionList,
    DefinitionItem,
    Definition {
        column: usize,
        continued: bool,
    },
    Footnote,
    Admonition {
        column: usize,
    },
    // Next unchecked VitePress alert preamble line, if still eligible.
    Quote(Option<usize>),
    Alert,
    Div {
        indent: usize,
        source: DivSource,
    },
    MystDirective {
        fence_char: u8,
        fence_count: usize,
    },
    VitePress {
        parent_limit: usize,
        boundary: Boundary,
    },
    List {
        marker: ListMarker,
        indent: usize,
    },
    Item {
        column: usize,
        empty_opener: bool,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DivSource {
    Ordinary,
    // Restore continuation prefixes at token boundaries.
    BufferedListItem,
    // The div opens directly after a bare item marker.
    ListItem { lazy_quote: bool },
}

pub(super) enum Prefix<'a> {
    Quote(usize, &'a str),
    Indent(&'a str),
}

struct Planner<'a, 'o> {
    options: &'o ParserOptions,
    math: ParagraphMath,
    frames: Vec<Frame>,
    events: Vec<Event<'a>>,
    paragraph: InlineContent<'a>,
    jupyter_math: Option<Box<super::JupyterMathLookahead>>,
    paragraph_kind: K,
    line_limit: usize,
}

impl<'a> Planner<'a, '_> {
    fn flush(&mut self) {
        self.math.clear();
        self.jupyter_math = None;
        if !self.paragraph.is_empty() {
            let kind = if paragraph_is_standalone_image(self.paragraph.text(), self.options) {
                K::FIGURE
            } else {
                self.paragraph_kind
            };
            self.events.push(Event::Paragraph(
                kind,
                std::mem::take(&mut self.paragraph),
                self.frames
                    .iter()
                    .any(|frame| matches!(frame, Frame::Footnote)),
                self.div_source() == DivSource::BufferedListItem,
            ));
        }
    }

    fn div_source(&self) -> DivSource {
        match self.frames.last() {
            Some(Frame::Div { source, .. }) => *source,
            _ => DivSource::Ordinary,
        }
    }

    fn myst_closer(&self) -> Option<DirectiveCloser> {
        myst_closer(&self.frames, self.options)
    }

    fn vitepress_boundary(&self, open: &OpenContainer, window: &StrippedLines<'_, '_>) -> Boundary {
        // An enclosing scan with the same prefix already ruled out large
        // enough closers. Reuse it for runs of unclosed nested containers.
        if let Some((index, Frame::VitePress { boundary, .. })) = self
            .frames
            .iter()
            .enumerate()
            .rev()
            .find(|(_, frame)| matches!(frame, Frame::VitePress { .. }))
            && boundary.max_body_fence_len < open.fence_len
            && container_ops(&self.frames[..index]) == window.prefix().ops()
        {
            return Boundary {
                line: self.line_limit,
                explicit_close: false,
                max_body_fence_len: boundary.max_body_fence_len,
            };
        }
        open.boundary(window)
    }

    fn vitepress_alert_preamble(&mut self, lines: &[&str], pos: usize) -> Option<usize> {
        let (index, Frame::Quote(Some(start))) =
            self.frames.iter().enumerate().rev().find(|(_, frame)| {
                !matches!(
                    frame,
                    Frame::VitePress { .. } | Frame::List { .. } | Frame::Item { .. }
                )
            })?
        else {
            return None;
        };
        let depth = self.frames[..=index]
            .iter()
            .filter(|frame| matches!(frame, Frame::Quote(_)))
            .count();
        let eligible = lines[*start..pos]
            .iter()
            .all(|line| is_blank_line(strip_n_blockquote_markers(line, depth)));
        self.frames[index] = Frame::Quote(eligible.then_some(pos));
        eligible.then_some(index)
    }

    fn advance_vitepress_preamble(&mut self, lines: &[&str], pos: usize, end: usize) {
        if self.options.flavor == Flavor::VitePress
            && let Some(index) = self.vitepress_alert_preamble(lines, pos)
            && let Frame::Quote(preamble) = &mut self.frames[index]
        {
            *preamble = Some(end);
        }
    }

    fn close_to(&mut self, depth: usize) {
        self.flush();
        while self.frames.len() > depth {
            if let Some(Frame::VitePress { parent_limit, .. }) = self.frames.pop() {
                self.line_limit = parent_limit;
            }
            self.events.push(Event::Close);
        }
    }

    fn structural_prefixes(&mut self, prefixes: Vec<Prefix<'a>>) {
        for prefix in prefixes {
            match prefix {
                Prefix::Quote(indent, padding) => {
                    self.events.push(Event::QuoteMarker(indent, padding))
                }
                Prefix::Indent(indent) => self.events.push(Event::Whitespace(indent)),
            }
        }
    }

    fn push_block_prefixes(&mut self, prefixes: Vec<Prefix<'a>>) {
        let in_list_item = matches!(self.frames.last(), Some(Frame::Item { .. }));
        for prefix in prefixes {
            let event = match prefix {
                Prefix::Quote(indent, padding) if in_list_item => {
                    Event::QuoteLinePrefix(indent, padding)
                }
                Prefix::Quote(indent, padding) => Event::QuoteMarker(indent, padding),
                Prefix::Indent(indent) => Event::Whitespace(indent),
            };
            self.events.push(event);
        }
    }

    fn push_dash_table(
        &mut self,
        window: StrippedLines<'a, '_>,
        table: PreparedDashTable,
        mut prefixes: Vec<Prefix<'a>>,
        task_body: bool,
    ) -> usize {
        if task_body && let Some(Event::Item(_, _, claim_task_checkbox)) = self.events.last_mut() {
            *claim_task_checkbox = false;
        }
        if window
            .dispatch_override()
            .is_some_and(|(_, indent)| !indent.is_empty())
        {
            while matches!(prefixes.last(), Some(Prefix::Indent(_))) {
                prefixes.pop();
            }
        }
        self.structural_prefixes(prefixes);
        let consumed = table.lines_consumed;
        self.events.push(Event::DashTable(
            window.pos(),
            window.prefix().clone(),
            table,
            window.dispatch_override(),
        ));
        consumed
    }

    fn interrupt_commonmark(
        &mut self,
        line: &'a str,
        remaining: &'a str,
        mut prefixes: Vec<Prefix<'a>>,
    ) -> &'a str {
        let content = restore_trailing_indent(line, remaining, &mut prefixes);
        if self.paragraph.is_empty() {
            self.structural_prefixes(prefixes);
        } else if self.paragraph_kind == K::PARAGRAPH {
            self.push_text("", prefixes);
            self.flush();
        } else {
            self.flush();
            for prefix in prefixes {
                match prefix {
                    Prefix::Quote(indent, padding) => {
                        self.events.push(Event::QuoteLinePrefix(indent, padding))
                    }
                    Prefix::Indent(indent) => self.events.push(Event::Whitespace(indent)),
                }
            }
        }
        content
    }

    fn push_lazy_text(
        &mut self,
        mut remaining: &'a str,
        mut prefixes: Vec<Prefix<'a>>,
        matched_frames: usize,
    ) {
        if self.options.dialect == Dialect::Pandoc
            && remaining.starts_with([' ', '\t'])
            && self.frames[matched_frames..]
                .iter()
                .any(|frame| matches!(frame, Frame::Quote(_)))
        {
            // Keep the padding Pandoc skips as a prefix for lossless emission.
            let content = lazy_gobble_trim(remaining);
            if content.len() < remaining.len() {
                prefixes.push(Prefix::Indent(
                    &remaining[..remaining.len() - content.len()],
                ));
            }
            remaining = content;
        }
        self.push_text(remaining, prefixes);
    }

    fn push_text(&mut self, remaining: &'a str, prefixes: Vec<Prefix<'a>>) {
        if self.paragraph.is_empty() {
            self.paragraph_kind = if matches!(
                self.frames.last(),
                Some(Frame::Item { .. } | Frame::Definition { .. })
            ) {
                K::PLAIN
            } else {
                K::PARAGRAPH
            };
        }
        for prefix in prefixes {
            match prefix {
                Prefix::Quote(indent, padding) => self.paragraph.push_marker(indent, padding),
                Prefix::Indent(indent) => self.paragraph.push_indent(indent),
            }
        }
        self.paragraph.push_text(remaining);
        if !remaining.is_empty() {
            let loose_definition = matches!(self.frames.last(), Some(Frame::Definition { .. }))
                && matches!(self.events.last(), Some(Event::Blank(_)));
            self.math.update(
                remaining,
                self.options,
                self.paragraph_kind == K::PARAGRAPH || loose_definition,
            );
            if loose_definition && !self.math.environments.is_empty() {
                self.paragraph_kind = K::PARAGRAPH;
            }
        }
    }
}

fn quote_prefix(line: &str) -> Option<(Prefix<'_>, &str)> {
    let matched = match_quote_prefix(line, None)?;
    Some((
        Prefix::Quote(matched.leading_spaces, matched.padding),
        matched.tail,
    ))
}

fn quote_prefix_with_indent<'a>(
    line: &'a str,
    indent: usize,
    prefixes: &mut Vec<Prefix<'a>>,
) -> Option<(Prefix<'a>, &'a str)> {
    let matched = match_quote_prefix(line, Some(indent))?;
    if !matched.indent.is_empty() {
        prefixes.push(Prefix::Indent(matched.indent));
    }
    Some((
        Prefix::Quote(matched.leading_spaces, matched.padding),
        matched.tail,
    ))
}

fn has_quote_tab_indent(line: &str, tail: &str) -> bool {
    let prefix = &line[..line.len() - tail.len()];
    tail.starts_with('\t') && prefix.ends_with('>') && vitepress::frame_indent(tail, prefix).0 > 0
}

// Keep significant tab padding for Setext underlines, divs, and line blocks.
fn pandoc_quote_dispatch_tail<'a>(line: &str, tail: &'a str) -> Option<&'a str> {
    let content = pandoc_quote_tab_padding(line, tail)?;
    let keeps_indent = has_quote_tab_indent(line, tail)
        && (content.trim_start().starts_with(":::")
            || try_parse_setext_heading(&["text\n", content], 0).is_some()
            || try_parse_line_block_start(content).is_some());
    (!keeps_indent).then_some(content)
}

fn pandoc_list_setext_indent(line: &str, list_columns: usize) -> bool {
    let tail = count_blockquote_markers(line).1;
    let columns = vitepress::frame_indent(tail, &line[..line.len() - tail.len()]).0;
    columns < 4 || columns == list_columns
}

fn commonmark_list_indent(line: &str, frame_start: &str, list_columns: usize) -> usize {
    PrefixCursor::after_prefix(line, frame_start)
        .indent()
        .saturating_sub(list_columns)
}

fn alpha_hint(marker: &ListMarker) -> OpenListHint {
    match marker {
        ListMarker::Ordered(OrderedMarker::LowerAlpha { .. }) => OpenListHint::LowerAlpha,
        ListMarker::Ordered(OrderedMarker::UpperAlpha { .. }) => OpenListHint::UpperAlpha,
        _ => OpenListHint::None,
    }
}

fn marker(line: &str, options: &ParserOptions) -> Option<ListMarkerMatch> {
    (leading_indent(line).0 < 4)
        .then(|| try_parse_list_marker(line, options, OpenListHint::None))
        .flatten()
}

fn pandoc_list_continues(
    prefix: PrefixCursor<'_>,
    first: &ListMarker,
    base_indent: usize,
    options: &ParserOptions,
) -> bool {
    let indent = prefix.indent();
    let hint = if indent == base_indent {
        alpha_hint(first)
    } else {
        OpenListHint::None
    };
    indent < 4
        && try_parse_list_marker_at_indent(prefix.tail, indent, options, hint)
            .is_some_and(|next| markers_match(first, &next.marker, options.dialect))
}

pub(super) fn list_interrupts_paragraph(
    marker: &ListMarkerMatch,
    tail: &str,
    options: &ParserOptions,
) -> bool {
    if options.dialect == Dialect::CommonMark {
        marker_start_number(&marker.marker).is_none_or(|start| start == 1) && !is_blank_line(tail)
    } else {
        options.extensions.lists_without_preceding_blankline
    }
}

fn owns_body_frame(frames: &[Frame]) -> bool {
    matches!(
        frames.last(),
        Some(
            Frame::Item { .. }
                | Frame::Definition { .. }
                | Frame::Footnote
                | Frame::Admonition { .. }
        )
    )
}

fn can_start_body_block(frames: &[Frame], lines: &[&str], pos: usize) -> bool {
    !owns_body_frame(frames)
        || pos == 0
        || is_blank_line(lines[pos - 1])
        || (frames.iter().any(|frame| matches!(frame, Frame::Quote(_))) && {
            let (depth, tail) = count_blockquote_markers(lines[pos - 1]);
            depth > 0 && is_blank_line(tail)
        })
}

fn quote_tail(mut line: &str, depth: usize) -> Option<&str> {
    for _ in 0..depth {
        line = quote_prefix(line)?.1;
    }
    Some(line)
}

fn restore_trailing_indent<'a>(
    line: &'a str,
    remaining: &'a str,
    prefixes: &mut Vec<Prefix<'a>>,
) -> &'a str {
    let mut bytes = 0;
    while let Some(Prefix::Indent(indent)) = prefixes.last() {
        bytes += indent.len();
        prefixes.pop();
    }
    &line[line.len() - remaining.len() - bytes..]
}

fn absorb_quote_indent(prefix: &mut Prefix<'_>, prefixes: &mut Vec<Prefix<'_>>) {
    if let Prefix::Quote(indent, _) = prefix {
        while let Some(Prefix::Indent(prior)) = prefixes.last()
            && prior.bytes().all(|byte| byte == b' ')
        {
            *indent += prior.len();
            prefixes.pop();
        }
    }
}

fn list_tail(line: &str, column: usize) -> Option<&str> {
    advance_list_indent(PrefixCursor::new(line), column).map(|cursor| cursor.tail)
}

fn advance_list_indent(mut cursor: PrefixCursor<'_>, column: usize) -> Option<PrefixCursor<'_>> {
    if cursor.advance(column) {
        return Some(cursor);
    }
    is_blank_line(cursor.tail).then(|| {
        cursor.advance(cursor.indent());
        cursor
    })
}

/// Each Pandoc list frame strips its full content indent when present.
/// A short line continues lazily until a blank or a sibling list marker
/// ends the owning item.
fn pandoc_metadata_tail<'a>(
    mut tail: &'a str,
    frames: &[Frame],
    after_blank: bool,
    options: &ParserOptions,
) -> Option<&'a str> {
    for frame in frames {
        if let Frame::Item { column, .. } = frame {
            if let Some(inner) = list_tail(tail, *column) {
                tail = inner;
            } else if after_blank || marker(tail, options).is_some() {
                return None;
            }
        } else if let Some(column) = body_column(frame) {
            tail = list_tail(tail, column)?;
        } else if let Frame::Div { indent, .. } = frame
            && leading_indent(tail).0 <= *indent
            && is_div_closing_fence(tail)
        {
            return None;
        }
    }
    Some(tail)
}

fn opens_inline_comment(line: &str) -> bool {
    line.trim_start().strip_prefix("<!--").is_some_and(|tail| {
        !tail.starts_with('>') && !tail.starts_with("->") && !tail.contains("-->")
    })
}

fn straddling_tab_prefix(line: &str, tail: &str) -> bool {
    line.strip_suffix(tail).is_some_and(|indent| {
        indent.contains('\t') && indent.bytes().all(|byte| matches!(byte, b' ' | b'\t'))
    })
}

fn quote_and_list_columns(frames: &[Frame]) -> Option<(usize, usize)> {
    let mut quotes = 0;
    let mut column = 0;
    for frame in frames {
        match frame {
            Frame::Quote(_) if column == 0 => quotes += 1,
            Frame::Alert
            | Frame::List { .. }
            | Frame::Div { .. }
            | Frame::MystDirective { .. }
            | Frame::VitePress { .. } => {}
            Frame::Item { column: indent, .. } => column += indent,
            _ => return None,
        }
    }
    Some((quotes, column))
}

fn container_ops(frames: &[Frame]) -> Vec<StripOp> {
    container_ops_with_lists(frames, true)
}

fn container_ops_with_lists(frames: &[Frame], merge_lists: bool) -> Vec<StripOp> {
    let mut ops = Vec::new();
    for frame in frames {
        match frame {
            Frame::Quote(_) => ops.push(StripOp::BlockQuoteMarker),
            Frame::Item { column, .. } => {
                if merge_lists && let Some(StripOp::ListAdvance(previous)) = ops.last_mut() {
                    *previous += *column as u32;
                } else {
                    ops.push(StripOp::ListAdvance(*column as u32));
                }
            }
            Frame::Definition { column, .. } | Frame::Admonition { column } => {
                ops.push(StripOp::ContentIndent(*column as u32))
            }
            Frame::Footnote => ops.push(StripOp::ContentIndent(FOOTNOTE_INDENT_COLUMNS as u32)),
            _ => {}
        }
    }
    ops
}

fn pandoc_ordered_setext_prefix(
    text: &str,
    underline: &str,
    frames: &[Frame],
) -> Option<ContainerPrefix> {
    if !underline
        .trim_start_matches([' ', '\t', '>'])
        .starts_with(['=', '-'])
    {
        return None;
    }
    let ops = container_ops_with_lists(frames, false);
    let matched = ContainerPrefix::match_required_ops(underline, &ops);
    let (present, missing) = ops.split_at(matched.matched_ops);
    // A lazy underline can omit list indentation. A bare dash at the
    // omitted item's depth can open a sibling instead.
    if !super::pandoc_ordered_setext(text, matched.tail)
        || missing
            .iter()
            .any(|op| !matches!(op, StripOp::ListAdvance(_)))
        || (matched.tail.trim_end() == "-"
            && frames
                .iter()
                .rev()
                .filter_map(|frame| match frame {
                    Frame::List { marker, .. } => Some(marker),
                    _ => None,
                })
                .take(missing.len())
                .any(|marker| matches!(marker, ListMarker::Bullet(_))))
    {
        return None;
    }
    Some(ContainerPrefix::from_ops(present, false))
}

fn block_prefix(
    ops: &[StripOp],
    frames: &[Frame],
    marker_consumed: bool,
    outer_div_indent: Option<usize>,
    options: &ParserOptions,
) -> ContainerPrefix {
    let div = frames
        .iter()
        .rposition(|frame| matches!(frame, Frame::Div { .. }));
    let div_indent = div
        .and_then(|i| match frames[i] {
            Frame::Div { indent, .. } => Some(indent),
            _ => None,
        })
        .or(outer_div_indent);
    let inside_div = &frames[div.map_or(0, |index| index + 1)..];
    let collects = inside_div
        .iter()
        .any(|frame| matches!(frame, Frame::Item { .. } | Frame::Definition { .. }));
    let appends_blank = inside_div
        .iter()
        .any(|frame| matches!(frame, Frame::Quote(_) | Frame::Footnote));
    let section = frames
        .iter()
        .rposition(|frame| matches!(frame, Frame::Quote(_)) || body_column(frame).is_some());
    let columns = frames[section.map_or(0, |index| index + 1)..]
        .iter()
        .filter_map(|frame| match frame {
            Frame::Item { column, .. } => Some(*column as u32),
            _ => None,
        });
    ContainerPrefix::from_ops(ops, marker_consumed)
        .with_div_closer_boundary(div_indent, !collects || appends_blank)
        .with_list_start_boundary(options, columns)
}

fn trailing_prefix_indent<'a>(line: &'a str, tail: &str, prefixes: &[Prefix<'_>]) -> &'a str {
    let bytes = prefixes
        .iter()
        .rev()
        .map_while(|part| match part {
            Prefix::Indent(indent) => Some(indent.len()),
            _ => None,
        })
        .sum::<usize>();
    let start = line.len() - tail.len();
    &line[start - bytes..start]
}

fn opaque_block_columns(frames: &[Frame], allow_list_first: bool) -> Option<(usize, usize, bool)> {
    if let Some((quotes, column)) = quote_and_list_columns(frames) {
        return Some((quotes, column, quotes > 0));
    }
    if !allow_list_first {
        return None;
    }
    let first_quote = frames
        .iter()
        .position(|frame| matches!(frame, Frame::Quote(_)))?;
    let (_, column) = quote_and_list_columns(&frames[..first_quote])?;
    let (quotes, trailing_column) = quote_and_list_columns(&frames[first_quote..])?;
    (trailing_column == 0).then_some((quotes, column, false))
}

pub(super) struct PlannedReference<'a> {
    pub(super) source: Cow<'a, str>,
    pub(super) spans: ReferenceSpans,
    markers: Vec<(usize, InjectedMarker<'a>)>,
    consumed_lines: usize,
}

fn plan_reference<'a>(
    first: &'a str,
    following: &[&'a str],
    frames: &[Frame],
    options: &ParserOptions,
) -> Option<PlannedReference<'a>> {
    if !can_start_reference_definition(first, options) {
        return None;
    }
    let ops = container_ops(frames);
    let quoted = ops.contains(&StripOp::BlockQuoteMarker);
    let in_list = matches!(
        frames
            .iter()
            .rev()
            .find(|frame| !matches!(frame, Frame::Div { .. })),
        Some(Frame::Item { .. })
    );
    let strip_prefix = quoted || in_list;
    let commonmark_container = strip_prefix && options.dialect == Dialect::CommonMark;
    let strict_eol = !options.extensions.mmd_link_attributes;
    let spans_for = |text: &str| reference_definition_spans(text, strict_eol, options);
    let starts_title = |tail: &str| {
        tail.trim_start_matches([' ', '\t'])
            .starts_with(['"', '\'', '('])
    };
    let first_spans = spans_for(first);
    let continuation = |raw: &'a str, allow_lazy: bool| -> Option<&'a str> {
        let matched = ContainerPrefix::match_required_ops(raw, &ops);
        let tail = matched.tail;
        if matched.matched_ops != ops.len()
            && !(allow_lazy
            // A reference definition starts as paragraph text in CommonMark.
                && (is_quote_prose(tail, options, true) || leading_indent(tail).0 >= 4)
                && footnote_marker(tail, options).is_none())
        {
            return None;
        }
        if commonmark_container && first_spans.is_none() {
            let (columns, bytes) = vitepress::frame_indent(tail, &raw[..raw.len() - tail.len()]);
            let content = &tail[bytes..];
            if columns < 4
                && (try_parse_horizontal_rule(content).is_some()
                    || options.extensions.raw_html
                        && try_parse_html_block_start(content, true)
                            .is_some_and(|kind| !matches!(kind, HtmlBlockType::Type7)))
            {
                return None;
            }
        }
        (!is_blank_line(tail)
            && (options.dialect != Dialect::CommonMark
                || (quote_prefix(tail).is_none()
                    && !try_parse_fence_open(tail, options.dialect)
                        .is_some_and(|fence| fence_enabled(&fence, options)))))
        .then_some(if strip_prefix { tail } else { raw })
    };
    let mut lazy_title = commonmark_container
        && first_spans
            .as_ref()
            .is_some_and(|spans| spans.title.is_none())
        && following
            .first()
            .and_then(|raw| continuation(raw, true))
            .is_some_and(starts_title);
    // A complete first line can extend only with a title on the next line.
    // Pandoc requires the destination on the opener in a quote, but it
    // accepts a title on the next marked line.
    let single_line = quoted
        && (options.flavor == Flavor::VitePress
            || (options.dialect == Dialect::Pandoc && first_spans.is_none()));
    if let Some(spans) = &first_spans
        && (single_line
            || (spans.title.is_some()
                || following
                    .first()
                    .and_then(|raw| continuation(raw, lazy_title))
                    .is_none_or(|tail| !starts_title(tail)))
                && (strict_eol
                    || following.first().is_none_or(|raw| {
                        continuation(raw, lazy_title).is_none()
                            || !line_is_mmd_link_attribute_continuation(raw)
                    })))
    {
        return Some(PlannedReference {
            source: Cow::Borrowed(first),
            spans: spans.clone(),
            markers: Vec::new(),
            consumed_lines: 1,
        });
    }
    if single_line
        || (options.dialect == Dialect::CommonMark
            && first_spans.is_none()
            && following.first().is_some_and(|raw| {
                continuation(raw, lazy_title).is_some_and(|tail| {
                    vitepress::frame_indent(tail, &raw[..raw.len() - tail.len()]).0 < 4
                        && try_parse_setext_heading(
                            &[first, tail.trim_start_matches([' ', '\t'])],
                            0,
                        )
                        .is_some()
                })
            }))
    {
        return None;
    }

    let mut source = first.to_owned();
    let mut markers = Vec::new();
    let mut starts = vec![0];
    for (index, &raw) in following.iter().enumerate() {
        let lazy_destination = commonmark_container && index == 0 && first_spans.is_none();
        let tail = continuation(raw, lazy_title || lazy_destination).or_else(|| {
            if commonmark_container && !lazy_title && first_spans.is_none() {
                // A destination can start on a marked continuation line.
                // Its title may then start (or finish) on a lazy line.
                let (spans, unclosed_inline_title) =
                    probe_reference_definition(&source, strict_eol, options);
                lazy_title = unclosed_inline_title
                    || spans
                        .filter(|spans| spans.title.is_none())
                        .is_some_and(|spans| {
                            let pending = source[spans.consumed..].trim_start();
                            if pending.is_empty() {
                                continuation(raw, true).is_some_and(starts_title)
                            } else {
                                starts_title(pending)
                            }
                        });
            }
            continuation(raw, lazy_title)
        });
        let Some(tail) = tail else { break };
        starts.push(source.len());
        let prefix = &raw[..raw.len() - tail.len()];
        if !prefix.is_empty() {
            markers.push((source.len(), InjectedMarker::Indent(prefix)));
        }
        source.push_str(tail);
        // Check geometrically while the label or title is incomplete. Once
        // the destination is known, only a title can extend the definition.
        if starts.len().is_power_of_two() {
            if !can_start_reference_definition(&source, options) {
                return None;
            }
            if !strict_eol {
                continue;
            }
            let Some(spans) = spans_for(&source) else {
                continue;
            };
            let next_line = starts.partition_point(|&start| start < spans.consumed);
            let next = starts
                .get(next_line)
                .map(|&start| &source[start..])
                .or_else(|| {
                    following
                        .get(index + 1)
                        .and_then(|raw| continuation(raw, commonmark_container))
                });
            if spans.title.is_some() || next.is_none_or(|tail| !starts_title(tail)) {
                break;
            }
        }
    }
    let spans = spans_for(&source)?;
    let mut consumed_lines = starts.partition_point(|&start| start < spans.consumed);
    if !strict_eol {
        consumed_lines += following[consumed_lines - 1..starts.len() - 1]
            .iter()
            .take_while(|raw| line_is_mmd_link_attribute_continuation(raw))
            .count();
    }
    let end = starts.get(consumed_lines).copied().unwrap_or(source.len());
    source.truncate(end);
    markers.retain(|&(offset, _)| offset < end);
    Some(PlannedReference {
        source: Cow::Owned(source),
        spans,
        markers,
        consumed_lines,
    })
}

pub(super) struct Scope<'c> {
    pub(super) outer_div_indent: Option<usize>,
    pub(super) html_closer_line: Option<usize>,
    pub(super) fence_lookahead: &'c mut FenceLookahead,
    pub(super) display_closers: &'c mut DisplayMathClosers,
    pub(super) heading_inlines: &'c HeadingInlineLookahead,
    /// The MyST opener recognized by document dispatch on the first input line.
    pub(super) first_directive_open: Option<DirectiveOpen>,
}

pub(super) fn plan<'a>(
    source_lines: &'a [&'a str],
    start: usize,
    options: &ParserOptions,
    jupyter_lines: &RefCell<LookaheadCache>,
    mut scope: Scope<'_>,
    html_probe: html::ContinuationProbe,
) -> Option<(usize, Vec<Event<'a>>)> {
    let lines = &source_lines[start..];
    if lines.is_empty() {
        return None;
    }
    let outer_div_indent = scope.outer_div_indent;
    let html_closer = scope
        .html_closer_line
        .filter(|&line| lines[line].starts_with("</"));
    let mut planner = Planner {
        options,
        math: ParagraphMath::default(),
        frames: Vec::new(),
        events: Vec::new(),
        paragraph: InlineContent::default(),
        jupyter_math: None,
        paragraph_kind: K::PARAGRAPH,
        line_limit: lines.len(),
    };
    let commonmark = options.dialect == Dialect::CommonMark;
    let vitepress_flavor = options.flavor == Flavor::VitePress;
    let vitepress_containers = options.extensions.vitepress_containers;
    let myst_directives = options.extensions.myst_directives;
    let myst_leaf = options.extensions.myst_targets
        || options.extensions.myst_comments
        || options.extensions.myst_block_breaks;
    let mut pos = 0;
    let hugo_lookahead = RefCell::default();
    let mut next_nonblank = 0;
    let mut blank_lookahead = (0, 0);
    let mut div_closed_by_list = false;
    let mut body_quote_run = false;
    let mut after_item_html = false;
    let mut after_bare_item_marker = false;
    let mut next_lazy_quote_fence = None::<fences::PendingLazyQuoteFence>;
    let mut inline_comment_end = None;
    let mut html_closers = html::MultilineClosers::default();
    let prepare_heading_inlines =
        |planner: &Planner<'_, '_>, pos, heading: &str, level, opened_item| {
            if commonmark || !HeadingInlineLookahead::has_opener(heading) {
                return None;
            }
            let ops = container_ops(&planner.frames);
            let mut prefix = block_prefix(
                &ops,
                &planner.frames,
                opened_item,
                outer_div_indent,
                options,
            );
            prefix.lazy_blockquote_gobble = true;
            let definition = matches!(planner.frames.last(), Some(Frame::Definition { .. }));
            scope.heading_inlines.prepare(
                &StrippedLines::new(source_lines, start + pos, &prefix),
                heading,
                level,
                start + planner.line_limit,
                options,
                |tail| {
                    definition
                        && (try_parse_definition_marker(tail).is_some()
                            || marker(tail, options).is_some())
                },
            )
        };
    'lines: loop {
        if pos == planner.line_limit
            && let Some((depth, Frame::VitePress { boundary, .. })) = planner
                .frames
                .iter()
                .enumerate()
                .rev()
                .find(|(_, frame)| matches!(frame, Frame::VitePress { .. }))
        {
            let explicit_close = boundary.explicit_close;
            planner.close_to(depth + 1);
            if explicit_close {
                let prefix =
                    ContainerPrefix::from_ops(&container_ops(&planner.frames[..depth]), false);
                planner.events.push(Event::VitePressClose(pos, prefix));
                planner.advance_vitepress_preamble(lines, pos, pos + 1);
                pos += 1;
            }
            planner.close_to(depth);
            if depth == 0 {
                break;
            }
            continue;
        }
        let lines = &lines[..planner.line_limit];
        let fence_lines = &source_lines[..start + lines.len()];
        let fence_pos = start + pos;
        let mut parent_fence_closes = |opener, frames: &[Frame], fence: &FenceInfo, probe| {
            let math = options.extensions.tex_math_gfm && is_gfm_math_fence(fence);
            let owner = PandocFenceOwner::new(
                frames,
                myst_closer(frames, options),
                math,
                outer_div_indent,
                options,
            );
            scope
                .fence_lookahead
                .closes(fence_lines, opener, fence, owner, options, probe)
        };
        let Some(&line) = lines.get(pos) else { break };
        if html_closer == Some(pos) {
            break;
        }
        let after_held_math = planner.math.jupyter_end.is_some_and(|end| end + 1 == pos);
        if matches!(planner.math.display, Some(OpenDisplayMath::Jupyter))
            && !matches!(planner.frames.last(), Some(Frame::Definition { .. }))
        {
            let ops = container_ops(&planner.frames);
            let mut prefix = ContainerPrefix::from_ops(&ops, false);
            prefix.lazy_blockquote_gobble = !commonmark && prefix.bq_depth() > 0;
            let (held, content) = prefix.split_pieces(line);
            if planner.math.jupyter_continues(pos, content, || {
                if planner
                    .jupyter_math
                    .as_ref()
                    .is_none_or(|lookahead| !lookahead.contains(pos, &prefix))
                {
                    planner.jupyter_math = Some(Box::new(super::JupyterMathLookahead::new(
                        planner.paragraph.text().to_owned(),
                        pos,
                        &prefix,
                        lines[pos..].iter().copied(),
                    )));
                }
                planner.jupyter_math.as_mut()?.closing_line(pos)
            }) {
                let mut raw = line;
                for text in held.token_texts() {
                    let (source, tail) = raw.split_at(text.len());
                    debug_assert_eq!(source, text);
                    planner.paragraph.push_indent(source);
                    raw = tail;
                }
                planner.push_text(content, Vec::new());
                pos += 1;
                continue;
            }
        }

        let in_body_quote_run = std::mem::take(&mut body_quote_run);
        let continues_item_html = std::mem::take(&mut after_item_html);
        let bare_item_block = std::mem::take(&mut after_bare_item_marker);
        let after_marked_blank = !commonmark
            && matches!(planner.events.last(), Some(Event::Blank(_)))
            && pos > 0
            && !is_blank_line(lines[pos - 1]);
        let after_html = !commonmark && matches!(planner.events.last(), Some(Event::PandocHtml(_)));
        let after_pandoc_heading = !commonmark
            && matches!(
                planner.events.last(),
                Some(
                    Event::Atx(..)
                        | Event::BufferedAtx(..)
                        | Event::Setext(..)
                        | Event::HeldSetext(..)
                )
            );
        let after_line_or_tex_block = !commonmark
            && matches!(planner.events.last(), Some(Event::LineBlock(..)))
            || !commonmark
                && pos > 0
                && !is_blank_line(lines[pos - 1])
                && matches!(planner.events.last(), Some(Event::RawTex(..)))
            || !commonmark
                && options.extensions.tex_math_gfm
                && match planner.events.last() {
                    Some(
                        Event::Fence(_, fence, _, None, _)
                        | Event::PlannedFence(_, fence, _, _, _, true)
                        | Event::BodyFence(_, fence, _, _, _, _, true),
                    ) => is_gfm_math_fence(fence),
                    _ => false,
                };
        let mut lazy_html_opener = false;
        let mut lazy_reference = None;
        let mut lazy_tex_environment = false;
        let FrameMatch {
            mut remaining,
            mut prefixes,
            mut matched,
            list_transition,
            mut list_columns,
            mut list_frame_start,
            mut indented_quote_tail,
            tabbed_definition_indent,
            myst_close,
        } = planner.match_frames(line, after_marked_blank);
        let (mut sibling, mut new_list) = match list_transition {
            Some(ListTransition::Sibling(marker)) => (Some(marker), None),
            Some(ListTransition::Start(marker)) => (None, Some((remaining, marker))),
            None => (None, None),
        };

        if inline_comment_end.is_some_and(|end| pos <= end) {
            planner.push_text(remaining, prefixes);
            pos += 1;
            continue;
        }
        if !commonmark
            && matches!(planner.frames.get(matched), Some(Frame::Quote(_)))
            && remaining.trim_start_matches([' ', '\t']).starts_with('>')
            && vitepress::frame_indent(remaining, &line[..line.len() - remaining.len()]).0 >= 4
        {
            // Pandoc ends the quote at a marker indented to the code
            // column. Dispatch the line in the last matched container.
            planner.close_to(matched);
            if matched == 0 {
                break;
            }
        }
        let standalone_display = planner
            .math
            .ends_standalone_gfm_display(options, || planner.paragraph.text());
        if standalone_display && try_parse_setext_heading(&["text\n", remaining], 0).is_none() {
            planner.flush();
        }
        if vitepress_containers
            && is_blank_line(remaining)
            && let Some(owner) = planner
                .frames
                .iter()
                .rposition(|frame| matches!(frame, Frame::VitePress { .. }))
            && matched <= owner + 1
        {
            // The boundary scan keeps blanks in the container even when the
            // next nonblank line is its closer or the first line outside it.
            planner.close_to(owner + 1);
            let blank = restore_trailing_indent(line, remaining, &mut prefixes);
            planner.structural_prefixes(prefixes);
            planner.events.push(Event::Blank(blank));
            pos += 1;
            continue;
        }

        if let Some((depth, unstripped_tail, prefix_count, fence_char)) = myst_close {
            prefixes.truncate(prefix_count);
            let tail = commonmark_quote_fence_padding(line, unstripped_tail, true);
            if tail != unstripped_tail {
                prefixes.push(Prefix::Indent(&unstripped_tail[..1]));
            }
            let first = if planner.frames[..depth]
                .iter()
                .any(|frame| matches!(frame, Frame::Footnote))
            {
                tail
            } else {
                restore_trailing_indent(line, tail, &mut prefixes)
            };
            let indent = &first[..first.len() - tail.len()];
            if !planner.paragraph.is_empty() && depth + 1 == planner.frames.len() {
                planner.push_text("", std::mem::take(&mut prefixes));
            }
            planner.close_to(depth + 1);
            planner.structural_prefixes(prefixes);
            planner
                .events
                .push(Event::MystClose(tail, indent, fence_char));
            planner.close_to(depth);
            pos += 1;
            if depth == 0 {
                break;
            }
            continue;
        }

        if commonmark
            && options.extensions.tex_math_gfm
            && let Some(display @ OpenDisplayMath::Dollars(2)) = planner.math.display
            && planner
                .paragraph
                .text()
                .trim_end_matches(['\r', '\n'])
                .rsplit('\n')
                .next()
                .is_some_and(|line| line.trim_start().starts_with("$$"))
            && let Some(end) = scope
                .display_closers
                .next(source_lines, start + pos, display)
                .map(|end| end - start)
            && end < html_closer.unwrap_or(lines.len()).min(lines.len())
            && let Some(tail) = planner.plan_display_tail(&lines[pos..=end], outer_div_indent)
        {
            // A closed GFM display owns its body, including text that would
            // otherwise open a list or quote. Every line must match the host.
            for (content, prefix) in tail {
                planner.push_text(content, prefix);
            }
            pos = end + 1;
            continue;
        }

        if sibling.is_none()
            && new_list.is_none()
            && planner.math.holds(remaining, options)
            && planner.math_can_hold_line(line, remaining, matched, outer_div_indent, false)
            && !(try_parse_setext_heading(&["text\n", remaining], 0).is_some()
                && (commonmark
                    || (planner.math.lines == 1 && planner.paragraph_kind == K::PARAGRAPH)))
        {
            let candidate = marker(remaining, options);
            let interrupts = candidate.as_ref().is_some_and(|next| {
                if commonmark {
                    let (_, indent) = leading_indent(remaining);
                    let tail = &remaining[indent + next.marker_len..];
                    list_interrupts_paragraph(next, tail, options)
                } else {
                    matches!(planner.frames.get(matched), Some(Frame::Item { .. }))
                }
            });
            if !commonmark
                && !interrupts
                && let Some(display) = planner.math.display
                && matched == planner.frames.len()
                && let Some(next) = candidate
                && planner
                    .frames
                    .iter()
                    .any(|frame| matches!(frame, Frame::Item { .. }))
            {
                // A child list marker can be literal in a display, but
                // only when the closer belongs to the same paragraph.
                if let Some(end) = scope
                    .display_closers
                    .next(source_lines, start + pos, display)
                    .map(|end| end - start)
                    && end < html_closer.unwrap_or(lines.len()).min(lines.len())
                    && let Some(tail) =
                        planner.plan_display_tail(&lines[pos + 1..end + 1], outer_div_indent)
                {
                    planner.push_text(remaining, prefixes);
                    for (content, prefix) in tail {
                        planner.push_text(content, prefix);
                    }
                    pos = end + 1;
                    continue;
                }
                new_list = Some((remaining, next));
            } else if !interrupts {
                if !commonmark && options.extensions.raw_html && opens_inline_comment(remaining) {
                    let ops = container_ops(&planner.frames);
                    let mut prefix =
                        block_prefix(&ops, &planner.frames, false, outer_div_indent, options);
                    prefix.lazy_blockquote_gobble = true;
                    inline_comment_end =
                        html_closers.find(&StrippedLines::new(lines, pos, &prefix), "-->");
                }
                if commonmark
                    && planner.paragraph_kind == K::PLAIN
                    && matches!(planner.frames.last(), Some(Frame::Item { .. }))
                    && prefixes
                        .iter()
                        .any(|part| matches!(part, Prefix::Quote(..)))
                {
                    remaining = restore_trailing_indent(line, remaining, &mut prefixes);
                }
                planner.push_text(remaining, prefixes);
                pos += 1;
                continue;
            }
        }

        let in_body = planner
            .frames
            .iter()
            .any(|frame| body_column(frame).is_some() || matches!(frame, Frame::DefinitionList));
        if (in_body || in_body_quote_run) && is_blank_line(remaining) {
            let quote_depth = prefixes
                .iter()
                .filter(|part| matches!(part, Prefix::Quote(..)))
                .count();
            if blank_lookahead.0 <= pos || blank_lookahead.1 != quote_depth {
                let mut next = pos + 1;
                while lines.get(next).is_some_and(|line| {
                    is_blank_line(line) || quote_tail(line, quote_depth).is_some_and(is_blank_line)
                }) {
                    next += 1;
                }
                blank_lookahead = (next, quote_depth);
            }
            let depth =
                if is_blank_line(line) && matches!(planner.frames.first(), Some(Frame::Quote(_))) {
                    0
                } else {
                    body_blank_depth(&planner.frames, matched, lines, blank_lookahead.0, options)
                };
            // A marked blank belongs to the quote even when the next
            // nonblank line will continue it without a marker.
            let explicit_quote_depth = planner.frames[..matched]
                .iter()
                .rposition(|frame| matches!(frame, Frame::Quote(_)))
                .map_or(0, |index| index + 1);
            let depth = depth.max(explicit_quote_depth);
            body_quote_run =
                !commonmark && explicit_quote_depth > 0 && depth == explicit_quote_depth;
            planner.close_to(depth);
            if depth == 0 && prefixes.is_empty() {
                break;
            }
            if let Some(Frame::Definition { continued, .. }) = planner.frames.last_mut() {
                *continued = true;
            }
            planner.structural_prefixes(prefixes);
            planner.events.push(Event::Blank(remaining));
            pos += 1;
            continue;
        }

        let marked_list_blank = commonmark
            && is_blank_line(remaining)
            && prefixes
                .iter()
                .any(|prefix| matches!(prefix, Prefix::Quote(..)))
            && planner
                .frames
                .iter()
                .any(|frame| matches!(frame, Frame::Item { .. }))
            && planner.frames.iter().all(|frame| {
                matches!(
                    frame,
                    Frame::Quote(_) | Frame::List { .. } | Frame::Item { .. }
                )
            });
        if commonmark && (is_blank_line(line) || marked_list_blank) {
            // A blank belongs to the deepest container that can continue
            // on the next nonblank line.
            let quote_depth = if marked_list_blank {
                prefixes
                    .iter()
                    .filter(|part| matches!(part, Prefix::Quote(..)))
                    .count()
            } else {
                0
            };
            if marked_list_blank {
                if blank_lookahead.0 <= pos || blank_lookahead.1 != quote_depth {
                    let mut next = pos + 1;
                    let quote_end = planner.frames[..matched]
                        .iter()
                        .rposition(|frame| matches!(frame, Frame::Quote(_)))
                        .unwrap()
                        + 1;
                    let ops = container_ops(&planner.frames[..quote_end]);
                    while lines.get(next).is_some_and(|raw| {
                        ContainerPrefix::strip_required_ops(raw, &ops).is_some_and(is_blank_line)
                    }) {
                        next += 1;
                    }
                    blank_lookahead = (next, quote_depth);
                }
            } else if next_nonblank <= pos {
                next_nonblank = pos + 1;
                while lines
                    .get(next_nonblank)
                    .is_some_and(|line| is_blank_line(line))
                {
                    next_nonblank += 1;
                }
            }
            let next = if marked_list_blank {
                blank_lookahead.0
            } else {
                next_nonblank
            };
            let depth = planner.commonmark_blank_depth(
                lines.get(next).copied(),
                matched,
                marked_list_blank,
            );
            if depth == 0 {
                break;
            }
            planner.close_to(depth);
            planner.structural_prefixes(prefixes);
            planner.events.push(Event::Blank(remaining));
            pos += 1;
            continue;
        }

        if !commonmark
            && sibling.is_none()
            && pos > 0
            && !is_blank_line(lines[pos - 1])
            && matches!(
                planner.frames.get(matched),
                Some(Frame::Item { .. } | Frame::Definition { .. })
            )
            && let Some(div_offset) = planner.frames[matched..].iter().position(|frame| {
                !matches!(
                    frame,
                    Frame::List { .. } | Frame::Item { .. } | Frame::Definition { .. }
                )
            })
            && let [Frame::Div { .. }, quotes @ ..] = &planner.frames[matched + div_offset..]
            && quotes.iter().all(|frame| matches!(frame, Frame::Quote(_)))
            && !is_blank_line(remaining)
            && marker(remaining, options).is_none()
            && !(matches!(planner.frames[matched], Frame::Definition { .. })
                && try_parse_definition_marker(remaining).is_some())
            && !(outer_div_indent.is_some() && is_div_closing_fence(remaining))
        {
            // The enclosing items or definition can be lazy while quotes in the div
            // carry all of their markers.
            let prefix_start = prefixes.len();
            let mut tail = remaining;
            for _ in quotes {
                let Some((prefix, inner)) = quote_prefix(tail) else {
                    break;
                };
                prefixes.push(prefix);
                tail = inner;
            }
            if prefixes.len() - prefix_start == quotes.len() && !is_blank_line(tail) {
                if !quotes.is_empty() {
                    remaining = tail;
                    indented_quote_tail = Some(tail);
                }
                matched = planner.frames.len();
            } else {
                prefixes.truncate(prefix_start);
            }
        }

        let lazy_quoted_item_div = !commonmark
            && options.extensions.fenced_divs
            && sibling.is_none()
            && matches!(planner.frames.get(matched), Some(Frame::Quote(_)))
            && !is_blank_line(remaining);
        let lazy_div_opener = lazy_quoted_item_div
            && bare_item_block
            && matches!(
                &planner.frames[matched..],
                [quotes @ .., Frame::List { .. }, Frame::Item { .. }]
                    if quotes.iter().all(|frame| matches!(frame, Frame::Quote(_)))
            )
            && try_parse_div_fence_open(remaining.trim_start_matches([' ', '\t'])).is_some();
        let lazy_div_continuation = lazy_quoted_item_div
            && matches!(
                &planner.frames[matched..],
                [quotes @ .., Frame::List { .. }, Frame::Item { .. }, Frame::Div {
                    source: DivSource::ListItem { lazy_quote: true },
                    ..
                }] if quotes.iter().all(|frame| matches!(frame, Frame::Quote(_)))
            );
        if lazy_div_opener || lazy_div_continuation {
            // Pandoc collects these unmarked lines into the quoted list.
            let (indent, tail) = remaining.split_at(leading_indent(remaining).1);
            if !indent.is_empty() {
                prefixes.push(Prefix::Indent(indent));
            }
            remaining = tail;
            matched = planner.frames.len();
        }

        if options.extensions.fenced_divs
            && remaining.trim_start_matches([' ', '\t']).starts_with(':')
            && let Some((depth, closing)) = (0..planner.frames.len()).rev().find_map(|depth| {
                let Frame::Div { indent, .. } = planner.frames[depth] else {
                    return None;
                };
                let lazy_quote = depth > matched
                    && sibling.is_none()
                    && (depth == matched + 1 || !commonmark)
                    && planner.frames[matched..depth]
                        .iter()
                        .all(|frame| matches!(frame, Frame::Quote(_)));
                if depth >= matched && !lazy_quote {
                    return None;
                }
                // Pandoc strips space and tabs on an unmarked quote line
                // before testing the div closer against the opener's column.
                let closing = if lazy_quote && !commonmark {
                    remaining.trim_start_matches([' ', '\t'])
                } else {
                    remaining
                };
                (leading_indent(closing).0 <= indent && is_div_closing_fence(closing))
                    .then_some((depth, closing))
            })
        {
            let unstripped = restore_trailing_indent(line, remaining, &mut prefixes);
            let indent = &unstripped[..unstripped.len() - closing.len()];
            if planner.paragraph.is_empty()
                || matches!(planner.frames.last(), Some(Frame::Quote(_)))
                || depth < matched
                    && prefixes
                        .iter()
                        .any(|prefix| matches!(prefix, Prefix::Quote(..)))
            {
                planner.flush();
                planner.structural_prefixes(prefixes);
            } else {
                planner.push_text("", prefixes);
            }
            planner.close_to(depth + 1);
            let source = planner.div_source();
            planner.frames.pop();
            if matches!(source, DivSource::ListItem { .. })
                || planner
                    .frames
                    .last()
                    .is_some_and(|frame| body_column(frame).is_some())
            {
                planner.events.push(Event::CloseDiv(unstripped, ""));
            } else {
                planner.events.push(Event::CloseDiv(closing, indent));
            }
            pos += 1;
            continue;
        }

        if (in_body || after_marked_blank)
            && remaining.len() == line.len()
            && outer_div_indent.is_some_and(|indent| leading_indent(line).0 <= indent)
            && is_div_closing_fence(line)
        {
            break;
        }

        if !commonmark
            && matches!(
                planner.frames.get(matched..),
                Some([Frame::Definition { .. }])
            )
            && matches!(
                planner.events.as_slice(),
                [.., Event::DefinitionMarker(..), Event::Newline(_)]
            )
            && quote_prefix(remaining).is_some_and(|(_, tail)| is_blank_line(tail))
        {
            // A bare, unindented quote marker after an empty definition
            // starts lazy prose in that definition.
            planner.push_text(remaining, prefixes);
            planner.paragraph_kind = K::PARAGRAPH;
            pos += 1;
            continue;
        }

        if matches!(planner.frames.get(matched), Some(Frame::Definition { .. }))
            && planner.frames[matched + 1..]
                .iter()
                .any(|frame| matches!(frame, Frame::Quote(_)))
            && !planner.paragraph.is_empty()
            && try_parse_definition_marker(remaining).is_some()
        {
            // A definition marker does not interrupt lazy prose in a quote
            // that started inside the current definition.
            planner.push_text(remaining, prefixes);
            pos += 1;
            continue;
        }

        if matches!(planner.frames.get(matched), Some(Frame::Quote(_)))
            && options.extensions.definition_lists
            && let candidate = if !commonmark && leading_indent(remaining).0 >= 4 {
                remaining.trim_start_matches([' ', '\t'])
            } else {
                remaining
            }
            && try_parse_definition_marker(candidate).is_some()
            && let Some(item) = planner
                .frames
                .iter()
                .enumerate()
                .skip(matched)
                .take_while(|(_, frame)| !matches!(frame, Frame::Item { .. } | Frame::Footnote))
                .find_map(|(depth, frame)| matches!(frame, Frame::DefinitionItem).then_some(depth))
        {
            let indent = &remaining[..remaining.len() - candidate.len()];
            if !indent.is_empty() {
                prefixes.push(Prefix::Indent(indent));
            }
            remaining = candidate;
            matched = item + 1;
        }

        if !planner.paragraph.is_empty()
            && !prefixes.is_empty()
            && prefixes
                .iter()
                .all(|prefix| matches!(prefix, Prefix::Quote(..)))
        {
            match planner.frames.get(matched) {
                Some(Frame::Footnote) if footnote_marker(remaining, options).is_some() => {
                    planner.push_text("", std::mem::take(&mut prefixes));
                }
                Some(Frame::Definition { .. })
                    if definition_marker(
                        remaining,
                        lines,
                        pos,
                        &planner.frames[..matched],
                        options,
                    )
                    .is_some() =>
                {
                    planner.flush();
                    for prefix in prefixes.drain(..) {
                        if let Prefix::Quote(indent, padding) = prefix {
                            planner.events.push(Event::QuoteLinePrefix(indent, padding));
                        }
                    }
                }
                _ => {}
            }
        }

        if !commonmark
            && sibling.is_none()
            && !planner.paragraph.is_empty()
            && let Some(count) = bare_backtick_run(remaining)
            && super::bare_backticks_close_code_span(planner.paragraph.text(), count, options)
            && !(options.extensions.backtick_code_blocks
                && planner.frames[matched..]
                    .iter()
                    .any(|frame| matches!(frame, Frame::Quote(_)))
                && has_bare_fence_closer_at_quote_depth(
                    &lines[pos + 1..],
                    count_blockquote_markers(line).0,
                    count,
                ))
        {
            // Preserve indentation that a lazy paragraph keeps as text.
            if matched < planner.frames.len() && planner.paragraph_kind == K::PARAGRAPH {
                remaining = restore_trailing_indent(line, remaining, &mut prefixes);
            }
            planner.push_lazy_text(remaining, prefixes, matched);
            pos += 1;
            continue;
        }

        if !commonmark
            && sibling.is_none()
            && matches!(planner.frames.get(matched), Some(Frame::Quote(_)))
            && try_parse_definition_marker(remaining.trim_start_matches([' ', '\t'])).is_some()
        {
            let quote_end = matched
                + planner.frames[matched..]
                    .iter()
                    .take_while(|frame| matches!(frame, Frame::Quote(_)))
                    .count();
            if matches!(planner.frames.get(quote_end), Some(Frame::List { .. })) {
                // Pandoc ends the list at a lazy definition marker but keeps
                // the marker as prose in the enclosing quote.
                planner.close_to(quote_end);
                planner.push_lazy_text(remaining, prefixes, matched);
                pos += 1;
                continue;
            }
        }

        if (after_html || after_marked_blank)
            && planner.paragraph.is_empty()
            && sibling.is_none()
            && matches!(planner.frames.last(), Some(Frame::Quote(_)))
            && planner.frames[matched..]
                .iter()
                .all(|frame| matches!(frame, Frame::Quote(_)))
            && options.extensions.pipe_tables
            && remaining.contains('|')
            && let Some(next) = lines.get(pos + 1)
        {
            let ops = container_ops(&planner.frames);
            let lazy_quotes = (planner.frames.len() - matched).max(1);
            let parents = &ops[..ops.len() - lazy_quotes];
            let mut prefix = block_prefix(&ops, &planner.frames, false, outer_div_indent, options);
            prefix.lazy_blockquote_gobble = true;
            let content = prefix.strip_dispatch_line(line);
            let bullet = marker(content, options)
                .filter(|marker| matches!(marker.marker, ListMarker::Bullet(_)));
            let header = if let Some(marker) = &bullet {
                let (_, indent) = leading_indent(content);
                &content[indent + marker.marker_len + marker.spaces_after_bytes..]
            } else {
                content
            };
            if (after_html
                || ContainerPrefix::strip_required_ops(lines[pos - 1], &ops)
                    .is_some_and(is_blank_line))
                && (matched < planner.frames.len()
                    || ContainerPrefix::strip_required_ops(next, &ops).is_none())
                && ContainerPrefix::strip_required_ops(next, parents).is_some()
                && try_parse_pipe_separator(prefix.strip(next)).is_some()
                && try_parse_atx_heading(header).is_none()
                && !try_parse_fence_open(header, options.dialect)
                    .is_some_and(|fence| fence_enabled(&fence, options))
                && !header.trim_start().starts_with(':')
                && (!options.extensions.raw_html || html::detect(header, true).is_none())
                && let Some(indent) = remaining.strip_suffix(content)
            {
                // Pandoc admits a lazy table after a block or a marked blank
                // in the quote. Enclosing containers still need their prefixes.
                let end = pos
                    + 2
                    + lines[pos + 2..]
                        .iter()
                        .take_while(|raw| {
                            ContainerPrefix::strip_required_ops(raw, parents).is_some()
                                && prefix.strip(raw).contains('|')
                        })
                        .count();
                let window = StrippedLines::new(&lines[..end], pos, &prefix)
                    .with_dispatch_tail(header, if bullet.is_some() { "" } else { indent })
                    .with_jupyter_lookahead(jupyter_lines);
                if let Some(table) = prepare_pipe_table(&window, options) {
                    planner.structural_prefixes(prefixes);
                    let in_list = bullet.is_some();
                    if let Some(bullet) = bullet {
                        planner.events.push(Event::Open(K::LIST));
                        if !indent.is_empty() {
                            planner.events.push(Event::Whitespace(indent));
                        }
                        let (marker_indent, _) = leading_indent(content);
                        let column = list_item_content_col(
                            marker_indent,
                            bullet.marker_len,
                            bullet.spaces_after_cols,
                            options,
                        );
                        planner.frames.push(Frame::List {
                            marker: bullet.marker.clone(),
                            indent: marker_indent,
                        });
                        planner.frames.push(Frame::Item {
                            column,
                            empty_opener: false,
                        });
                        planner.events.push(Event::Item(content, bullet, false));
                    }
                    let end = pos + table.lines_consumed;
                    planner.events.push(Event::BodyPipeTable(
                        pos..end,
                        prefix,
                        table,
                        header,
                        if in_list { "" } else { indent },
                    ));
                    pos = end;
                    continue;
                }
            }
        }
        if sibling.is_none()
            && bare_item_block
            && !commonmark
            && (matches!(planner.frames[matched..], [Frame::Item { .. }])
                || (try_parse_atx_heading(remaining).is_some()
                    && matches!(planner.frames.last(), Some(Frame::Item { .. }))
                    && planner.frames[matched..].iter().all(|frame| {
                        matches!(
                            frame,
                            Frame::Quote(_) | Frame::List { .. } | Frame::Item { .. }
                        )
                    })))
        {
            // The first block can start on a lazy line after a bare marker.
            matched = planner.frames.len();
        }
        let lazy_list_setext = !commonmark
            && sibling.is_none()
            && new_list.is_none()
            && matched < planner.frames.len()
            && remaining.starts_with(['=', '-'])
            && matches!(planner.frames.last(), Some(Frame::Item { .. }))
            && planner.frames[matched..]
                .iter()
                .all(|frame| matches!(frame, Frame::List { .. } | Frame::Item { .. }))
            && planner.paragraph.text().trim_start().lines().count() == 1
            && try_parse_setext_heading(&["text\n", remaining], 0).is_some()
            && marker(remaining, options).is_none();
        if lazy_list_setext {
            // The newline after an empty list marker can precede the heading text.
            matched = planner.frames.len();
        }
        if !commonmark
            && sibling.is_none()
            && let Some(Frame::List {
                marker: first,
                indent,
            }) = planner.frames.get(matched.wrapping_sub(1))
            && let [Frame::Item { column, .. }, Frame::Quote(_)] = &planner.frames[matched..]
            && let Some((prefix, tail)) = quote_prefix(remaining)
            && is_blank_line(tail)
            && let Some(next) = lines.get(pos + 1).and_then(|next| {
                ContainerPrefix::strip_required_ops(
                    next,
                    &container_ops(&planner.frames[..matched]),
                )
            })
            && try_parse_horizontal_rule(next).is_none()
            && let inside_item = leading_indent(next).0 >= *column
            && let same_list = (!inside_item
                && pandoc_list_continues(PrefixCursor::new(next), first, *indent, options))
            && (same_list || marker(next, options).is_some())
        {
            planner.flush();
            prefixes.push(prefix);
            planner.structural_prefixes(prefixes);
            planner.events.push(Event::Blank(tail));
            if inside_item {
                planner.close_to(matched + 1);
            } else if !same_list {
                planner.close_to(matched - 1);
            }
            pos += 1;
            continue;
        }
        let mut lazy_fence_body = None;
        let mut definition_fence_parent = None;
        if sibling.is_none() && new_list.is_none() && matched < planner.frames.len() {
            if is_blank_line(remaining) {
                if !commonmark
                    && matches!(planner.frames[..matched].last(), Some(Frame::Quote(_)))
                    && matches!(planner.frames[matched], Frame::Quote(_))
                {
                    // A marked blank ends the inner quote and stays with
                    // the quote whose marker is present on this line.
                    planner.close_to(matched);
                    planner.structural_prefixes(prefixes);
                    planner.events.push(Event::Blank(remaining));
                    body_quote_run = true;
                    pos += 1;
                    continue;
                }
                let quote_depth = prefixes
                    .iter()
                    .filter(|prefix| matches!(prefix, Prefix::Quote(..)))
                    .count();
                if blank_lookahead.0 <= pos || blank_lookahead.1 != quote_depth {
                    let mut next = pos + 1;
                    while lines.get(next).is_some_and(|line| {
                        is_blank_line(line)
                            || quote_tail(line, quote_depth).is_some_and(is_blank_line)
                    }) {
                        next += 1;
                    }
                    blank_lookahead = (next, quote_depth);
                }
                let next = lines.get(blank_lookahead.0);
                if let Some(depth) =
                    planner.list_depth_after_blank(next.copied(), matched, quote_depth)
                {
                    planner.close_to(depth);
                    planner.structural_prefixes(prefixes);
                    planner.events.push(Event::Blank(remaining));
                    pos += 1;
                    continue;
                }
                if is_blank_line(line) {
                    if let [
                        Frame::List {
                            marker: first,
                            indent,
                        },
                        Frame::Item { .. },
                        ..,
                    ] = planner.frames.as_slice()
                        && let Some(next) = next
                        && pandoc_list_continues(PrefixCursor::new(next), first, *indent, options)
                    {
                        planner.close_to(1);
                        planner.events.push(Event::Blank(line));
                        pos += 1;
                        continue;
                    }
                    break;
                } else if !commonmark
                    && matches!(
                        planner.frames.get(matched.wrapping_sub(1)),
                        Some(Frame::List { .. })
                    )
                {
                    planner.close_to(matched - 1);
                    planner.structural_prefixes(prefixes);
                    planner.events.push(Event::Blank(remaining));
                    pos += 1;
                    continue;
                }
            }
            if !commonmark && matches!(planner.frames[matched], Frame::Quote(_)) {
                let first = remaining.trim_start_matches([' ', '\t']);
                let (_, bytes) = leading_indent(remaining);
                let quote_end = matched
                    + planner.frames[matched..]
                        .iter()
                        .take_while(|frame| matches!(frame, Frame::Quote(_)))
                        .count();
                if bytes == 0
                    && quote_end == planner.frames.len()
                    && !planner.paragraph.is_empty()
                    && bare_backtick_run(first).is_some()
                    && let Some(fence) = try_parse_fence_open(first, options.dialect)
                        .filter(|fence| fence_enabled(fence, options))
                    && !parent_fence_closes(
                        fence_pos,
                        &planner.frames[..matched],
                        &fence,
                        fences::ParentProbe::Ordinary,
                    )
                    && !parent_fence_closes(
                        fence_pos,
                        &planner.frames[..quote_end],
                        &fence,
                        fences::ParentProbe::Ordinary,
                    )
                {
                    // A bare run with no closer stays in the lazy paragraph.
                    planner.push_text(remaining, prefixes);
                    pos += 1;
                    continue;
                }
                let bare_quoted_item = planner.paragraph.is_empty()
                    && matches!(
                        planner.frames[quote_end..],
                        [
                            Frame::List { .. },
                            Frame::Item {
                                empty_opener: true,
                                ..
                            }
                        ]
                    );
                if let Some(fence) = try_parse_fence_open(first, options.dialect)
                    .filter(|fence| fence_enabled(fence, options))
                    && (bytes > 0 || fence.fence_char == '~' || bare_quoted_item)
                {
                    let needs_marked_closer = fence.fence_char == '`'
                        && bytes == 0
                        && !fences::tab_indents_lazy_quote(
                            line,
                            remaining,
                            &planner.frames[..matched],
                        );
                    let math_fence = options.extensions.tex_math_gfm && is_gfm_math_fence(&fence);
                    let plan = next_lazy_quote_fence
                        .take()
                        .filter(|pending| {
                            pending.matches(pos, matched, quote_end, &fence, needs_marked_closer)
                        })
                        .map_or_else(
                            || {
                                plan_pandoc_lazy_quote_fence(
                                    lines,
                                    pos,
                                    &fence,
                                    &planner.frames[..quote_end],
                                    matched,
                                    needs_marked_closer,
                                    math_fence,
                                )
                            },
                            |pending| pending.plan,
                        );
                    if let Some((body, owner_depth, prefix)) = plan
                        && (fence.fence_char != '~'
                            || planner.paragraph.is_empty()
                            || matches!(planner.frames.get(quote_end), Some(Frame::List { .. })))
                    {
                        planner.close_to(owner_depth);
                        planner.structural_prefixes(prefixes);
                        if bytes > 0 {
                            planner.events.push(Event::Whitespace(&remaining[..bytes]));
                        }
                        let end = body.end;
                        planner.events.push(Event::PlannedFence(
                            pos,
                            fence,
                            prefix,
                            Some(first),
                            body,
                            math_fence,
                        ));
                        pos = end;
                        continue;
                    }
                    if !needs_marked_closer && !planner.paragraph.is_empty() {
                        planner.push_lazy_text(remaining, prefixes, matched);
                        pos += 1;
                        continue;
                    }
                }
            }
            let mut lazy_note_fence = false;
            if !commonmark
                && matches!(planner.frames[matched..], [Frame::Footnote])
                && let Some(fence) = try_parse_fence_open(remaining, options.dialect)
                    .filter(|fence| fence_enabled(fence, options))
                && !(options.extensions.tex_math_gfm && is_gfm_math_fence(&fence))
            {
                // Pandoc collects a note's raw lines before parsing its blocks.
                // In prose, only a backtick fence at the content margin interrupts.
                lazy_note_fence = (planner.paragraph.is_empty()
                    || (fence.fence_char == '`' && !remaining.starts_with(' ')))
                    && parent_fence_closes(
                        fence_pos,
                        &planner.frames,
                        &fence,
                        fences::ParentProbe::Ordinary,
                    );
                if !lazy_note_fence {
                    planner.push_text(remaining, prefixes);
                    pos += 1;
                    continue;
                }
            }
            if !commonmark
                && let [Frame::Definition { continued, .. }] = &planner.frames[matched..]
                && let [outer @ .., Frame::DefinitionList, Frame::DefinitionItem] =
                    &planner.frames[..matched]
                && let Some(fence) = try_parse_fence_open(remaining, options.dialect)
                    .filter(|fence| fence_enabled(fence, options))
            {
                // A fence ends the initial raw definition run. A later
                // indented continuation can collect an outdented fence.
                if !continued
                    && parent_fence_closes(fence_pos, outer, &fence, fences::ParentProbe::Ordinary)
                {
                    definition_fence_parent = Some(outer.len());
                } else if *continued && (planner.paragraph.is_empty() || remaining.starts_with('`'))
                {
                    let math = options.extensions.tex_math_gfm && is_gfm_math_fence(&fence);
                    let owner = PandocFenceOwner::new(
                        &planner.frames,
                        planner.myst_closer(),
                        math,
                        outer_div_indent,
                        options,
                    );
                    let boundary =
                        fences::LazyBodyBoundary::new(&planner.frames, outer_div_indent, options);
                    lazy_fence_body = owner.plan_lazy_body(lines, pos, &fence, options, &boundary);
                }
                if definition_fence_parent.is_none() && lazy_fence_body.is_none() {
                    planner.push_text(remaining, prefixes);
                    pos += 1;
                    continue;
                }
            }
            if !commonmark
                && !lazy_note_fence
                && matches!(planner.frames[matched..], [Frame::Footnote])
                && !planner.paragraph.is_empty()
                && remaining.trim_start_matches(' ').starts_with('`')
                && pos.checked_sub(1).is_some_and(|previous| {
                    ContainerPrefix::strip_required_ops(
                        lines[previous],
                        &container_ops(&planner.frames),
                    )
                    .is_some()
                        || ContainerPrefix::strip_required_ops(
                            lines[previous],
                            &container_ops(&planner.frames[..matched]),
                        )
                        .is_some_and(|tail| footnote_marker(tail, options).is_some())
                })
                && let Some(fence) = try_parse_fence_open(remaining, options.dialect)
                    .filter(|fence| fence.fence_char == '`' && fence_enabled(fence, options))
            {
                if remaining.starts_with(' ') {
                    // A partially indented fence cannot interrupt prose in a note.
                    planner.push_text(remaining, prefixes);
                    pos += 1;
                    continue;
                }
                let math = options.extensions.tex_math_gfm && is_gfm_math_fence(&fence);
                let owner = PandocFenceOwner::new(
                    &planner.frames,
                    planner.myst_closer(),
                    math,
                    outer_div_indent,
                    options,
                );
                let body_boundary =
                    fences::LazyBodyBoundary::new(&planner.frames, outer_div_indent, options);
                lazy_fence_body = owner.plan_lazy_body(lines, pos, &fence, options, &body_boundary);
                if lazy_fence_body.is_none() {
                    // The note's raw lines include the unmatched opener as prose.
                    planner.push_text(remaining, prefixes);
                    pos += 1;
                    continue;
                }
            }
            if !commonmark
                && !lazy_note_fence
                && definition_fence_parent.is_none()
                && lazy_fence_body.is_none()
                && matches!(
                    planner.frames.get(matched),
                    Some(Frame::Item { .. } | Frame::Footnote)
                )
                && !planner.paragraph.is_empty()
                && let Some(fence) = try_parse_fence_open(remaining, options.dialect)
                && fence_enabled(&fence, options)
                && ((matches!(planner.frames.get(matched), Some(Frame::Footnote))
                    && fence.fence_char == '~')
                    || !parent_fence_closes(
                        fence_pos,
                        &planner.frames[..matched],
                        &fence,
                        fences::ParentProbe::Ordinary,
                    ))
            {
                planner.push_text(remaining, prefixes);
                pos += 1;
                continue;
            }
            if vitepress_flavor
                && matches!(
                    planner.events.as_slice(),
                    [.., Event::Alert(..), Event::Close]
                )
                && matches!(planner.frames.last(), Some(Frame::Item { .. }))
                && matches!(planner.frames.get(matched), Some(Frame::Quote(_)))
                && is_quote_prose(remaining, options, false)
            {
                // The marker-line alert has no body node of its own. Lazy
                // content after the alert still belongs to the list item.
                planner.push_text(remaining, prefixes);
                pos += 1;
                continue;
            }
            let unmatched = planner.frames.get(matched);
            let hugo_list_after_definition = options.flavor == Flavor::Hugo
                && matches!(unmatched, Some(Frame::Definition { .. }))
                && marker(remaining, options).is_some();
            let after_commonmark_reference =
                commonmark && matches!(planner.events.last(), Some(Event::Reference(..)));
            if after_commonmark_reference && remaining.starts_with('[') {
                lazy_reference =
                    plan_reference(remaining, &lines[pos + 1..], &planner.frames, options);
            }
            let (mut quote_indent, indent_bytes) = leading_indent(remaining);
            let mut quote_content = remaining;
            if commonmark && remaining[..indent_bytes].contains('\t') {
                quote_indent = if list_columns > 0 {
                    commonmark_list_indent(line, list_frame_start, list_columns)
                } else {
                    vitepress::frame_indent(remaining, &line[..line.len() - remaining.len()]).0
                };
                if quote_indent < 4 {
                    quote_content = &remaining[indent_bytes..];
                }
            }
            let lazy_footnote_underline = !commonmark
                && matches!(planner.frames[matched..], [Frame::Footnote])
                && !planner.paragraph.is_empty()
                && remaining
                    .trim_start_matches([' ', '\t'])
                    .starts_with(['=', '-'])
                && planner.paragraph.text().lines().nth(1).is_none()
                && try_parse_setext_heading(&[planner.paragraph.text(), remaining], 0).is_some();
            let active_body = matches!(unmatched, Some(Frame::Definition { .. } | Frame::Footnote));
            // Pandoc ends a lazy footnote body at a line starting with a
            // reference label. An indented line has matched the footnote frame.
            let starts_note_reference = !commonmark
                && matches!(unmatched, Some(Frame::Footnote))
                && bodies::starts_footnote_reference(remaining);
            let open_commonmark_definition = commonmark
                && matched + 1 == planner.frames.len()
                && matches!(unmatched, Some(Frame::Definition { .. }))
                && !planner.paragraph.is_empty();
            let note_quote = matches!(unmatched, Some(Frame::Quote(_)))
                && planner.frames[..matched]
                    .iter()
                    .any(|frame| matches!(frame, Frame::Footnote));
            let after_list_metadata = !commonmark
                && matches!(unmatched, Some(Frame::Item { .. }))
                && matches!(planner.events.last(), Some(Event::Metadata(..)));
            let empty_footnote = matches!(
                planner.events.as_slice(),
                [.., Event::FootnoteMarker(..), Event::Newline(_)]
            );
            let after_body_block = (active_body || after_list_metadata)
                && !(commonmark && empty_footnote && matches!(unmatched, Some(Frame::Footnote)))
                && !(commonmark
                    && matches!(unmatched, Some(Frame::Definition { .. }))
                    && matches!(planner.events.last(), Some(Event::Html(_))))
                && pos > 0
                && !is_blank_line(lines[pos - 1])
                && planner.paragraph.is_empty();
            let lazy_quote_line = in_body_quote_run
                && matched + 1 == planner.frames.len()
                && matches!(unmatched, Some(Frame::Quote(_)));
            let lazy_atx_heading = !commonmark
                && !options.extensions.blank_before_header
                && !planner.paragraph.is_empty()
                && matches!(unmatched, Some(Frame::Quote(_)))
                && leading_indent(remaining).0 > 0;
            let lazy_html = !commonmark
                && options.extensions.raw_html
                && (!planner.paragraph.is_empty()
                    || after_line_or_tex_block
                    || (matches!(unmatched, Some(Frame::Quote(_))) && after_pandoc_heading)
                    || (matches!(unmatched, Some(Frame::Quote(_) | Frame::Item { .. }))
                        && matches!(planner.events.last(), Some(Event::Rule(..)))))
                && matches!(
                    unmatched,
                    Some(
                        Frame::Quote(_)
                            | Frame::Item { .. }
                            | Frame::Footnote
                            | Frame::Definition { .. }
                    )
                )
                && remaining.trim_start().starts_with('<');
            // A comment in lazy prose may contain block-looking lines.
            if lazy_html
                && sibling.is_none()
                && matches!(
                    &planner.frames[matched..],
                    [Frame::Item { .. } | Frame::Quote(_)]
                )
                && !planner.paragraph.is_empty()
                && opens_inline_comment(remaining)
            {
                let parent_ops = container_ops(&planner.frames[..matched]);
                let close = lines[pos + 1..]
                    .iter()
                    .map_while(|raw| ContainerPrefix::strip_required_ops(raw, &parent_ops))
                    .take_while(|tail| {
                        !is_blank_line(tail)
                            && match unmatched {
                                Some(Frame::Item { column, .. }) => {
                                    leading_indent(tail).0 >= *column
                                        || marker(tail, options).is_none()
                                }
                                _ => true,
                            }
                    })
                    .position(|tail| tail.contains("-->"));
                if let Some(close) = close {
                    inline_comment_end = Some(pos + 1 + close);
                    planner.push_text(remaining, prefixes);
                    pos += 1;
                    continue;
                }
            }
            let lazy_html_interrupts = lazy_html
                && html::detect(remaining.trim_start(), false).is_some_and(|kind| {
                    let ops = container_ops(&planner.frames);
                    let mut prefix = ContainerPrefix::from_ops(&ops, false);
                    prefix.lazy_blockquote_gobble = true;
                    html::valid_start(
                        lines,
                        pos,
                        &prefix.without_innermost_list_advance(),
                        &kind,
                        None,
                    )
                });
            let continues_after_html = after_html
                && sibling.is_none()
                && matches!(unmatched, Some(Frame::Quote(_) | Frame::Item { .. }));
            let continues_bare_item_quote = after_marked_blank
                && matches!(unmatched, Some(Frame::Item { .. }))
                && matches!(planner.frames.last(), Some(Frame::Quote(_)))
                && planner.frames[matched + 1..]
                    .iter()
                    .all(|frame| matches!(frame, Frame::Quote(_)));
            let continues_after_marked_blank = after_marked_blank
                && matches!(unmatched, Some(Frame::Quote(_)))
                && planner.frames[matched..]
                    .iter()
                    .all(|frame| matches!(frame, Frame::Quote(_)))
                && !is_blank_line(remaining)
                && footnote_marker(remaining.trim_start_matches([' ', '\t']), options).is_none()
                && !(remaining.starts_with('`')
                    && try_parse_fence_open(remaining, options.dialect)
                        .filter(|fence| fence_enabled(fence, options))
                        .is_some_and(|fence| {
                            parent_fence_closes(
                                fence_pos,
                                &planner.frames[..matched],
                                &fence,
                                fences::ParentProbe::Marked,
                            )
                        }));
            let lazy_rule_in_item_quote = continues_bare_item_quote
                && leading_indent(remaining).0 < 4
                && try_parse_horizontal_rule(remaining).is_some();
            let starts_empty_footnote_block = !commonmark
                && sibling.is_none()
                && matches!(planner.frames.last(), Some(Frame::Footnote))
                && planner.frames[matched..]
                    .iter()
                    .all(|frame| matches!(frame, Frame::Quote(_) | Frame::Footnote))
                && empty_footnote
                && (marker(remaining, options).is_some()
                    || try_parse_horizontal_rule(remaining).is_some()
                    || options.extensions.line_blocks
                        && try_parse_line_block_start(remaining).is_some());
            let after_quote_block = matches!(planner.frames.last(), Some(Frame::Quote(_)))
                && matches!(
                    planner.events.last(),
                    Some(
                        Event::Reference(..)
                            | Event::Rule(..)
                            | Event::IndentedCode(..)
                            | Event::PlannedIndentedCode(..)
                    )
                );
            let after_item_block = matches!(planner.frames[matched..], [Frame::Item { .. }])
                && matches!(
                    planner.events.last(),
                    Some(
                        Event::Reference(..)
                            | Event::CloseDiv(..)
                            | Event::Rule(..)
                            | Event::IndentedCode(..)
                            | Event::PlannedIndentedCode(..)
                    )
                );
            let unmatched_quoted_item = matches!(
                &planner.frames[matched..],
                [quotes @ .., Frame::List { .. }, Frame::Item { .. }]
                    if !quotes.is_empty() && quotes.iter().all(|frame| matches!(frame, Frame::Quote(_)))
            );
            let quoted_item_after_code = !commonmark
                && unmatched_quoted_item
                && matches!(
                    planner.events.last(),
                    Some(Event::IndentedCode(..) | Event::PlannedIndentedCode(..))
                );
            let after_footnote_reference = !commonmark
                && pos > 0
                && !is_blank_line(lines[pos - 1])
                && matches!(planner.events.last(), Some(Event::Reference(..)))
                && matches!(planner.frames[matched..], [.., Frame::Footnote])
                && planner.frames[matched..]
                    .iter()
                    .all(|frame| matches!(frame, Frame::Quote(_) | Frame::Footnote));
            let after_quote_table = matches!(planner.frames.last(), Some(Frame::Quote(_)))
                && matches!(
                    planner.events.last(),
                    Some(Event::PipeTable(..) | Event::BodyPipeTable(..))
                );
            let after_fence = matches!(unmatched, Some(Frame::Quote(_) | Frame::Item { .. }))
                && follows_closed_fence(planner.events.last());
            let after_pandoc_block = !commonmark
                && pos > 0
                && !is_blank_line(lines[pos - 1])
                && (after_fence || after_quote_block || after_item_block);
            let only_unmatched_quotes = planner.frames[matched..]
                .iter()
                .all(|frame| matches!(frame, Frame::Quote(_)));
            let after_quote_div =
                !commonmark && matches!(planner.events.last(), Some(Event::CloseDiv(..)));
            let lazy_quote_after_block = (after_pandoc_block
                || after_html
                || !commonmark && after_quote_table
                || after_quote_div)
                && only_unmatched_quotes
                && {
                    let tail = remaining.trim_start_matches([' ', '\t']);
                    (marker(tail, options).is_some() && try_parse_horizontal_rule(tail).is_none())
                        || (options.extensions.line_blocks
                            && try_parse_line_block_start(tail).is_some())
                        || (after_html
                            && planner.paragraph.is_empty()
                            && definition_term(lines, pos, &planner.frames, options).is_some_and(
                                |blanks| {
                                    // Inside a list item, the marker needs its quote prefix.
                                    !planner.frames[..matched]
                                        .iter()
                                        .any(|frame| matches!(frame, Frame::Item { .. }))
                                        || ContainerPrefix::strip_required_ops(
                                            lines[pos + 1 + blanks],
                                            &container_ops(&planner.frames),
                                        )
                                        .is_some()
                                },
                            ))
                        || (after_quote_table && try_parse_atx_heading(tail).is_some())
                        || (after_quote_div && is_quote_prose(tail, options, false))
                };
            let lazy_div_body = !commonmark
                && !is_blank_line(remaining)
                && matches!(
                    planner.frames[matched..],
                    [Frame::Quote(_), .., Frame::Div { .. }]
                )
                && planner.frames[matched..]
                    .iter()
                    .all(|frame| matches!(frame, Frame::Quote(_) | Frame::Div { .. }));
            let continues_after_pandoc_block = after_pandoc_block
                && ((quote_indent >= 4
                    && only_unmatched_quotes
                    && (planner.frames.len() == 1
                        || is_quote_prose(
                            remaining.trim_start_matches([' ', '\t']),
                            options,
                            false,
                        )))
                    || is_quote_prose(remaining, options, false));
            let continues_after_special_block = after_line_or_tex_block
                && matches!(unmatched, Some(Frame::Quote(_) | Frame::Item { .. }));
            let myst_leaf_interrupts = myst_leaf
                && matches!(unmatched, Some(Frame::Item { .. }))
                && MystLeaf::detect(remaining, &options.extensions).is_some();
            let svelte_block = options.extensions.svelte_template
                && matches!(unmatched, Some(Frame::Item { .. }))
                && SvelteBlockInfo::prepare(remaining).is_some();
            let hugo_block = options.extensions.hugo_shortcodes
                && matches!(unmatched, Some(Frame::Item { .. }))
                && remaining.trim_start().starts_with("{{")
                && {
                    let ops = container_ops(&planner.frames[..matched]);
                    let prefix = ContainerPrefix::from_ops(&ops, false);
                    let window = StrippedLines::new(lines, pos, &prefix)
                        .with_hugo_lookahead(&hugo_lookahead);
                    hugo::prepare(&window, false, Some(remaining))
                        .is_some_and(|block| block.start <= 3 && block.is_standalone())
                };
            if !commonmark
                && matched > 0
                && matches!(planner.frames[..matched].last(), Some(Frame::Quote(_)))
                && matches!(planner.frames[matched..], [Frame::Quote(_)])
                && planner.paragraph.text().lines().count() == 1
                && let (_, bytes) = leading_indent(remaining)
                && try_parse_setext_heading(&[planner.paragraph.text(), &remaining[bytes..]], 0)
                    .is_some()
            {
                if bytes > 0 {
                    prefixes.push(Prefix::Indent(&remaining[..bytes]));
                }
                let buffer = std::mem::take(&mut planner.paragraph);
                planner.math.clear();
                planner.jupyter_math = None;
                planner
                    .events
                    .push(Event::Setext(buffer, prefixes, &remaining[bytes..]));
                pos += 1;
                continue;
            }
            let atx_after_quoted_list_heading = after_pandoc_heading
                && matches!(
                    planner.frames[matched..],
                    [Frame::Quote(_), Frame::List { .. }, Frame::Item { .. }]
                )
                && leading_indent(remaining).0 >= 4;
            if let Some(parent) = definition_fence_parent {
                matched = parent;
            } else if let Some((block, indent, content)) = planner.unmarked_quote_block(
                remaining,
                matched,
                pos.checked_sub(1).map(|pos| lines[pos]),
            ) {
                if !indent.is_empty() {
                    prefixes.push(Prefix::Indent(indent));
                }
                remaining = content;
                matched = planner.frames.len();
                lazy_tex_environment = block == QuoteBlock::RawTex;
            } else if (lazy_atx_heading || atx_after_quoted_list_heading)
                && let Some(level) =
                    try_parse_atx_heading(remaining.trim_start_matches([' ', '\t']))
            {
                planner.flush();
                let (_, indent) = leading_indent(remaining);
                planner.structural_prefixes(prefixes);
                planner.events.push(Event::Whitespace(&remaining[..indent]));
                if let Some((heading, consumed)) =
                    prepare_heading_inlines(&planner, pos, &remaining[indent..], level, false)
                {
                    planner.events.push(Event::BufferedAtx(heading, level));
                    pos += consumed;
                    continue;
                }
                planner.events.push(Event::Atx(&remaining[indent..], level));
                pos += 1;
                continue;
            } else if starts_empty_footnote_block
                || (after_html
                    && matches!(planner.frames[matched..], [Frame::Definition { .. }])
                    && try_parse_atx_heading(remaining).is_some())
                || lazy_note_fence
                || lazy_fence_body.is_some()
                || (!commonmark
                    && after_body_block
                    && !starts_note_reference
                    && matches!(planner.frames[matched..], [Frame::Footnote])
                    && matches!(planner.events.last(), Some(Event::BodyFence(.., false)))
                    && options.extensions.pipe_tables
                    && remaining.contains('|')
                    && lines.get(pos + 1).is_some_and(|next| {
                        ContainerPrefix::strip_required_ops(
                            next,
                            &container_ops(&planner.frames[..matched]),
                        )
                        .is_some_and(|tail| try_parse_pipe_separator(tail).is_some())
                    }))
                || lazy_rule_in_item_quote
                || (after_quote_block
                    && matches!(planner.events.last(), Some(Event::Reference(..)))
                    && planner.paragraph.is_empty()
                    && definition_term(lines, pos, &planner.frames, options).is_some())
                || (!commonmark
                    && sibling.is_none()
                    && matches!(planner.frames[matched..], [Frame::Footnote])
                    && (after_pandoc_heading
                        || matches!(
                            planner.events.last(),
                            Some(Event::Rule(..) | Event::BodyPipeTable(..))
                        )
                        || matches!(
                            planner.events.last(),
                            Some(Event::BodyFence(_, _, _, _, _, body, false)) if body.closed()
                        ))
                    && marker(remaining, options).is_some()
                    && try_parse_horizontal_rule(remaining).is_none())
                || lazy_footnote_underline
                || ((after_html
                    && matches!(
                        unmatched,
                        Some(Frame::Quote(_) | Frame::Definition { .. } | Frame::Item { .. })
                    )
                    || !commonmark && after_quote_table && only_unmatched_quotes)
                    && planner.paragraph.is_empty()
                    && try_parse_horizontal_rule(remaining).is_some())
                || ((after_footnote_reference || quoted_item_after_code)
                    && try_parse_atx_heading(remaining).is_some())
                || (after_pandoc_block
                    && planner.paragraph.is_empty()
                    && (try_parse_atx_heading(remaining).is_some()
                        || try_parse_horizontal_rule(remaining).is_some()
                        || matches!(unmatched, Some(Frame::Item { .. }))
                            && matches!(planner.events.last(), Some(Event::Rule(..)))
                            && options.extensions.line_blocks
                            && try_parse_line_block_start(remaining).is_some()))
                || ((continues_after_html || continues_after_special_block)
                    && try_parse_atx_heading(remaining).is_some())
                || (after_html
                    && sibling.is_none()
                    && matches!(
                        planner.frames[matched..],
                        [Frame::Item { .. } | Frame::Definition { .. }]
                    )
                    && planner.paragraph.is_empty()
                    && options.extensions.fenced_divs
                    && remaining.starts_with(':')
                    && try_parse_div_fence_open(remaining).is_some())
                || (continues_after_special_block
                    && (try_parse_horizontal_rule(remaining).is_some()
                        || only_unmatched_quotes && marker(remaining, options).is_some()
                        || (options.extensions.line_blocks
                            && try_parse_line_block_start(remaining).is_some())
                        || (matches!(unmatched, Some(Frame::Item { .. }))
                            && options.extensions.fenced_divs
                            && try_parse_div_fence_open(remaining).is_some())))
                || (open_commonmark_definition
                    && options.extensions.raw_html
                    && try_parse_html_block_start(remaining, true)
                        .is_some_and(|kind| !matches!(kind, HtmlBlockType::Type7)))
                || lazy_reference.is_some()
            {
                // Dispatch the interrupting block inside the active container.
                matched = planner.frames.len();
            } else if lazy_html_interrupts {
                lazy_html_opener = true;
                let content = remaining.trim_start_matches([' ', '\t']);
                let indent = &remaining[..remaining.len() - content.len()];
                remaining = content;
                if !indent.is_empty() {
                    prefixes.push(Prefix::Indent(indent));
                }
                matched = planner.frames.len();
            } else if !commonmark
                && options.extensions.raw_tex
                && sibling.is_none()
                && (matches!(
                    planner.frames[matched..],
                    [Frame::Definition { .. } | Frame::Footnote]
                ) || (matches!(planner.frames.last(), Some(Frame::Item { .. }))
                    && planner.frames[matched..]
                        .iter()
                        .all(|frame| matches!(frame, Frame::List { .. } | Frame::Item { .. }))))
                && !planner.paragraph.is_empty()
                && raw_blocks::raw_tex_environment(remaining).is_some()
            {
                lazy_tex_environment = true;
                matched = planner.frames.len();
            } else if lazy_quote_line {
                // The marked blank can be followed by an unmarked line run.
                // Dispatch those lines inside the quote, including new blocks.
                matched += 1;
                body_quote_run = true;
            } else if continues_after_marked_blank || lazy_div_body || lazy_quote_after_block {
                // Pandoc strips the indent on an unmarked quote line
                // before parsing the next block in that quote.
                let (indent, tail) = remaining.split_at(leading_indent(remaining).1);
                if !indent.is_empty() {
                    prefixes.push(Prefix::Indent(indent));
                }
                remaining = tail;
                matched = planner.frames.len();
            } else if after_pandoc_heading
                && ((only_unmatched_quotes
                    && (marker(remaining, options).is_some()
                        || try_parse_atx_heading(remaining).is_some()
                        || try_parse_horizontal_rule(remaining).is_some()))
                    || (matches!(planner.frames[matched..], [Frame::Item { .. }])
                        && try_parse_horizontal_rule(remaining).is_some())
                    || (matches!(
                        planner.frames[matched..],
                        [Frame::Item { .. } | Frame::Quote(_)]
                            | [Frame::Item { .. }, Frame::Quote(_)]
                    ) || unmatched_quoted_item)
                        && try_parse_atx_heading(remaining).is_some()
                    || (matches!(unmatched, Some(Frame::Quote(_)))
                        && options.extensions.line_blocks
                        && try_parse_line_block_start(remaining).is_some()))
            {
                matched = planner.frames.len();
            } else if continues_after_special_block
                && matches!(unmatched, Some(Frame::Quote(_)))
                && planner.paragraph.is_empty()
                && is_quote_prose(remaining, options, false)
                && let (_, indent @ 1..) = leading_indent(remaining)
            {
                planner.structural_prefixes(prefixes);
                planner.events.push(Event::Whitespace(&remaining[..indent]));
                planner.push_text(&remaining[indent..], Vec::new());
                pos += 1;
                continue;
            } else if after_pandoc_heading
                && matches!(unmatched, Some(Frame::Quote(_) | Frame::Item { .. }))
                && let (columns, indent) = leading_indent(remaining)
                && ((columns >= 4 && matches!(unmatched, Some(Frame::Quote(_))))
                    || is_quote_prose(remaining, options, false)
                    || matches!(planner.frames.last(), Some(Frame::Quote(_)))
                        && !planner
                            .frames
                            .iter()
                            .any(|frame| matches!(frame, Frame::Div { .. }))
                        && outer_div_indent.is_none()
                        && options.extensions.fenced_divs
                        && is_div_closing_fence(remaining))
            {
                if indent > 0 {
                    prefixes.push(Prefix::Indent(&remaining[..indent]));
                }
                planner.push_text(&remaining[indent..], prefixes);
                pos += 1;
                continue;
            } else if !hugo_list_after_definition
                && (!planner.paragraph.is_empty()
                    || after_commonmark_reference
                    || after_body_block
                    || continues_after_html
                    || continues_bare_item_quote
                    || continues_after_special_block
                    || continues_after_pandoc_block)
                && !is_blank_line(remaining)
                && !starts_note_reference
                && !planner.frames[matched..]
                    .iter()
                    .any(|frame| matches!(frame, Frame::Admonition { .. }))
                && !(in_body
                    && options.extensions.fenced_divs
                    && is_div_closing_fence(remaining)
                    && (outer_div_indent.is_some()
                        || planner
                            .frames
                            .iter()
                            .any(|frame| matches!(frame, Frame::Div { .. }))))
                && !((commonmark || (in_body && !note_quote))
                    && footnote_marker(remaining, options).is_some())
                && !(in_body
                    && try_parse_definition_marker(remaining).is_some()
                    && matches!(planner.frames.get(matched), Some(Frame::Definition { .. })))
                && !svelte_block
                && !myst_leaf_interrupts
                && !hugo_block
                && (is_quote_prose(
                    quote_content,
                    options,
                    !planner.paragraph.is_empty() || after_commonmark_reference,
                ) || (!commonmark
                    && !planner.paragraph.is_empty()
                    && remaining.trim_start().starts_with(':')
                    && leading_indent(remaining).0 < 4
                    && (matches!(unmatched, Some(Frame::Quote(_)))
                        || try_parse_definition_marker(remaining).is_none())
                    && outer_div_indent.is_none()
                    && !planner
                        .frames
                        .iter()
                        .any(|frame| matches!(frame, Frame::Div { .. })))
                    || (!commonmark
                        && !planner.paragraph.is_empty()
                        && matches!(unmatched, Some(Frame::Footnote))
                        && try_parse_definition_marker(remaining).is_some())
                    || (open_commonmark_definition
                        && !planner.frames[..matched]
                            .iter()
                            .any(|frame| matches!(frame, Frame::Item { .. }))
                        && try_parse_horizontal_rule(remaining).is_none()
                        && marker(remaining, options).is_some())
                    || lazy_html
                    || (!commonmark
                        && matches!(unmatched, Some(Frame::Quote(_)))
                        && options.extensions.fenced_divs
                        && !planner.paragraph.is_empty()
                        && (try_parse_div_fence_open(remaining).is_some()
                            || (outer_div_indent.is_none()
                                && !planner
                                    .frames
                                    .iter()
                                    .any(|frame| matches!(frame, Frame::Div { .. }))
                                && is_div_closing_fence(remaining))))
                    || (note_quote && footnote_marker(remaining, options).is_some())
                    || (!commonmark
                        && matches!(unmatched, Some(Frame::Definition { .. }))
                        && try_parse_fence_open(remaining, options.dialect)
                            .is_some_and(|fence| fence.info_string.trim().is_empty()))
                    || (!commonmark
                        && matches!(unmatched, Some(Frame::Footnote))
                        && !planner.paragraph.is_empty()
                        && (marker(remaining, options).is_some()
                            || try_parse_horizontal_rule(remaining).is_some()
                            || quote_prefix(remaining).is_some()))
                    || (matches!(unmatched, Some(Frame::Footnote))
                        && options.extensions.blank_before_header
                        && try_parse_atx_heading(remaining).is_some())
                    || (div_closed_by_list && is_div_closing_fence(remaining))
                    || (!commonmark
                        && matches!(unmatched, Some(Frame::Item { .. }))
                        && planner.paragraph_kind == K::PLAIN
                        && (options.extensions.fenced_divs
                            && try_parse_div_fence_open(remaining).is_some()
                            || options.extensions.reference_links
                                && remaining.trim_start().starts_with('[')
                                && reference_definition_spans(
                                    remaining,
                                    !options.extensions.mmd_link_attributes,
                                    options,
                                )
                                .is_some()))
                    || (!commonmark
                        && matches!(planner.frames.last(), Some(Frame::Quote(_)))
                        && try_parse_horizontal_rule(remaining).is_some())
                    || (!commonmark
                        && (planner.paragraph_kind == K::PLAIN
                            || matches!(unmatched, Some(Frame::Quote(_))))
                        && (try_parse_horizontal_rule(remaining).is_some()
                            || (options.extensions.blank_before_header
                                && try_parse_atx_heading(remaining).is_some())
                            || (options.extensions.blank_before_blockquote
                                && quote_prefix(remaining).is_some())))
                    || (!commonmark
                        && matches!(planner.frames.last(), Some(Frame::Quote(_)))
                        && options.extensions.blank_before_header
                        && try_parse_atx_heading(remaining).is_some())
                    || quote_indent >= 4
                    || (!commonmark
                        && matches!(planner.frames.get(matched), Some(Frame::Quote(_)))
                        && !(matches!(planner.frames[..matched].last(), Some(Frame::Quote(_)))
                            && planner.frames[..matched]
                                .iter()
                                .any(|frame| matches!(frame, Frame::Item { .. })))
                        && marker(remaining, options).is_some_and(|next| {
                            let (_, indent) = leading_indent(remaining);
                            let tail = &remaining[indent + next.marker_len..];
                            !list_interrupts_paragraph(&next, tail, options)
                        })))
            {
                // Missing quote markers do not erase the indent of an
                // enclosing list item on the same lazy continuation.
                let matched_prefixes = prefixes.len();
                for frame in &planner.frames[matched..] {
                    if let Frame::Item { column, .. } = frame
                        && leading_indent(remaining).0 >= *column
                    {
                        let bytes = byte_index_at_column(remaining, *column);
                        let (indent, tail) = remaining.split_at(bytes);
                        prefixes.push(Prefix::Indent(indent));
                        remaining = tail;
                    }
                }
                if div_closed_by_list && is_div_closing_fence(remaining) {
                    div_closed_by_list = false;
                }
                if (!commonmark
                    && (planner.paragraph_kind == K::PARAGRAPH
                        || (matches!(unmatched, Some(Frame::Definition { .. }))
                            && prefixes.len() == matched_prefixes)))
                    || (vitepress_flavor
                        && planner
                            .frames
                            .iter()
                            .skip(1)
                            .any(|frame| matches!(frame, Frame::VitePress { .. })))
                {
                    if vitepress_flavor
                        && prefixes.len() > matched_prefixes
                        && prefixes[..matched_prefixes]
                            .iter()
                            .all(|part| matches!(part, Prefix::Indent(_)))
                    {
                        let mut lazy_indent = prefixes.split_off(matched_prefixes);
                        remaining = restore_trailing_indent(line, remaining, &mut lazy_indent);
                        let first = restore_trailing_indent(line, remaining, &mut prefixes);
                        let indent = &first[..first.len() - remaining.len()];
                        if !indent.is_empty() {
                            prefixes.push(Prefix::Indent(indent));
                        }
                    } else {
                        remaining = restore_trailing_indent(line, remaining, &mut prefixes);
                    }
                }
                planner.push_lazy_text(remaining, prefixes, matched);
                pos += 1;
                continue;
            }
            if svelte_block {
                planner.flush();
                for part in prefixes.drain(..) {
                    match part {
                        Prefix::Quote(indent, padding) => {
                            planner.events.push(Event::QuoteLinePrefix(indent, padding));
                        }
                        Prefix::Indent(indent) => planner.events.push(Event::Whitespace(indent)),
                    }
                }
            }
            if matches!(
                planner.frames.get(matched.wrapping_sub(1)),
                Some(Frame::List { .. })
            ) {
                if !commonmark
                    && matches!(planner.frames.get(matched), Some(Frame::Item { .. }))
                    && try_parse_list_marker(remaining, options, OpenListHint::None)
                        .is_some_and(|next| matches!(next.marker, ListMarker::Bullet(_)))
                    && let Some(index) = prefixes
                        .iter()
                        .rposition(|prefix| matches!(prefix, Prefix::Quote(..)))
                {
                    planner.flush();
                    for prefix in prefixes.drain(..=index) {
                        match prefix {
                            Prefix::Quote(indent, padding) => {
                                planner.events.push(Event::QuoteLinePrefix(indent, padding));
                            }
                            Prefix::Indent(indent) => {
                                planner.events.push(Event::Whitespace(indent));
                            }
                        }
                    }
                }
                matched -= 1;
            }
        }

        if vitepress_flavor
            && sibling.is_some()
            && planner.paragraph_kind == K::PARAGRAPH
            && !planner.paragraph.is_empty()
            && matches!(planner.frames.get(matched), Some(Frame::Item { .. }))
            && planner.frames[matched + 1..]
                .iter()
                .any(|frame| matches!(frame, Frame::Quote(_)))
            && try_parse_horizontal_rule(remaining).is_none()
        {
            // The quote still owns lazy paragraph text even when that text
            // starts with a marker from its enclosing list.
            planner.push_text(remaining, prefixes);
            pos += 1;
            continue;
        }

        if sibling.is_some() || matched < planner.frames.len() {
            if matches!(planner.frames.get(matched), Some(Frame::Definition { .. }))
                && let [outer @ .., Frame::DefinitionList, Frame::DefinitionItem] =
                    &planner.frames[..matched]
                && definition_marker(remaining, lines, pos, &planner.frames[..matched], options)
                    .is_none()
            {
                // Only another definition or term keeps the list open.
                matched = outer.len()
                    + usize::from(definition_term(lines, pos, outer, options).is_some());
            }
            if (!commonmark || vitepress_flavor)
                && sibling.is_some()
                && matches!(planner.frames.get(matched), Some(Frame::Item { .. }))
                && planner.frames[matched + 1..]
                    .iter()
                    .any(|frame| matches!(frame, Frame::Quote(_)))
            {
                planner.close_to(matched + 1);
                for prefix in prefixes.drain(..) {
                    match prefix {
                        Prefix::Quote(indent, padding) => {
                            planner.events.push(Event::QuoteLinePrefix(indent, padding))
                        }
                        Prefix::Indent(indent) => planner.events.push(Event::Whitespace(indent)),
                    }
                }
            }
            planner.close_to(matched);
            if planner.frames.is_empty() {
                break;
            }
        }

        if matches!(planner.frames.last(), Some(Frame::Footnote))
            && footnote_marker(remaining, options).is_some()
        {
            planner.close_to(planner.frames.len() - 1);
            planner.structural_prefixes(std::mem::take(&mut prefixes));
        }
        if !commonmark
            && options.extensions.definition_lists
            && !planner.paragraph.is_empty()
            && matches!(
                planner.frames.last(),
                Some(Frame::Definition { .. } | Frame::Item { .. })
            )
            && definition_marker(remaining, lines, pos, &planner.frames, options).is_some()
        {
            planner.flush();
        }

        let mut opened_item = false;
        let mut tabbed_pipe_header = false;
        let mut nested_item_on_marker_line = false;
        let mut opened_body = false;
        let mut note_opener = false;
        let mut task_body = false;
        let mut opener_as_text = false;
        let next_line = lines.get(pos + 1);
        let is_quoted_pipe_table_header = |planner: &Planner<'_, '_>, remaining: &str| {
            !commonmark
                && options.extensions.pipe_tables
                && (matches!(planner.frames.last(), Some(Frame::Quote(_))) || bare_item_block)
                && planner.paragraph.is_empty()
                && remaining.contains('|')
                && next_line
                    .and_then(|raw| {
                        ContainerPrefix::strip_required_ops(raw, &container_ops(&planner.frames))
                            .or_else(|| bare_item_block.then_some(*raw))
                    })
                    .is_some_and(|tail| {
                        leading_indent(tail).0 < 4 && try_parse_pipe_separator(tail).is_some()
                    })
        };
        loop {
            let first_directive_open = scope.first_directive_open.take_if(|_| pos == 0);
            // List and footnote marker bodies have their own dispatch rules.
            let myst_line = if (myst_directives || myst_leaf)
                && first_directive_open.is_none()
                && !note_opener
                && !(opened_item && matches!(planner.frames.last(), Some(Frame::Item { .. })))
            {
                let tail = commonmark_quote_fence_padding(line, remaining, true);
                let marker = tail.trim_start_matches(' ').as_bytes().first();
                let can_start = match marker {
                    Some(b'`' | b'~' | b':') => myst_directives,
                    Some(b'(' | b'%' | b'+') => myst_leaf && tail == remaining,
                    _ => false,
                };
                can_start.then(|| {
                    if tail != remaining || matches!(planner.frames.last(), Some(Frame::Footnote)) {
                        tail
                    } else {
                        let indent = trailing_prefix_indent(line, remaining, &prefixes);
                        &line[line.len() - remaining.len() - indent.len()..]
                    }
                })
            } else {
                None
            };
            if let Some(open) = first_directive_open.or_else(|| {
                myst_line.and_then(|content| try_parse_directive_open(content, &options.extensions))
            }) {
                let ops = container_ops(&planner.frames);
                let prefix = ContainerPrefix::from_ops(&ops, opened_item);
                let window = StrippedLines::new(lines, pos, &prefix);
                let prepared = PreparedDirective::new(&window, &open);
                let first = if matches!(planner.frames.last(), Some(Frame::Footnote)) {
                    planner.flush();
                    planner.structural_prefixes(prefixes);
                    remaining
                } else {
                    let first = planner.interrupt_commonmark(line, remaining, prefixes);
                    let tail = commonmark_quote_fence_padding(line, first, true);
                    if tail != first {
                        planner.events.push(Event::LinePrefix(&first[..1]));
                    }
                    tail
                };
                if !open.is_verbatim {
                    planner.frames.push(Frame::MystDirective {
                        fence_char: open.fence_char,
                        fence_count: open.fence_count,
                    });
                }
                let consumed = prepared.line_count();
                planner
                    .events
                    .push(Event::MystDirective(pos, first, prefix, open, prepared));
                pos += consumed;
                if planner.frames.is_empty() {
                    break 'lines;
                }
                continue 'lines;
            }
            if let Some(leaf) =
                myst_line.and_then(|content| MystLeaf::detect(content, &options.extensions))
            {
                let content = planner.interrupt_commonmark(line, remaining, prefixes);
                planner.events.push(Event::MystLeaf(content, leaf));
                pos += 1;
                continue 'lines;
            }
            if (vitepress_containers || vitepress_flavor) && !note_opener {
                let raw_prefix = &line[..line.len() - remaining.len()];
                let marker = remaining.trim_start_matches([' ', '\t']).as_bytes().first();
                let item_opener =
                    opened_item && matches!(planner.frames.last(), Some(Frame::Item { .. }));
                let detection_prefix = if item_opener { "" } else { raw_prefix };
                if vitepress_containers
                    && marker == Some(&b':')
                    && let Some(mut open) =
                        OpenContainer::parse_in_frame(remaining, detection_prefix)
                {
                    let ops = container_ops(&planner.frames);
                    let prefix = ContainerPrefix::from_ops(&ops, opened_item);
                    let window = StrippedLines::new(lines, pos, &prefix);
                    let boundary = planner.vitepress_boundary(&open, &window);
                    planner.advance_vitepress_preamble(lines, pos, pos + 1);
                    let first = restore_trailing_indent(line, remaining, &mut prefixes);
                    planner.interrupt_commonmark(line, remaining, prefixes);
                    open.list_prefix_bytes = first.len() - remaining.len();
                    planner.events.push(Event::VitePressOpen(first, open));
                    let parent_limit = planner.line_limit;
                    planner.line_limit = boundary.line;
                    planner.frames.push(Frame::VitePress {
                        parent_limit,
                        boundary,
                    });
                    pos += 1;
                    continue 'lines;
                }
                if vitepress_flavor
                    && let Some(leaf) = VitePressLeaf::detect(
                        remaining,
                        detection_prefix,
                        planner.paragraph.is_empty(),
                    )
                {
                    if !item_opener {
                        planner.advance_vitepress_preamble(lines, pos, pos + 1);
                    }
                    let first = restore_trailing_indent(line, remaining, &mut prefixes);
                    planner.interrupt_commonmark(line, remaining, prefixes);
                    planner.events.push(Event::VitePressLeaf(
                        first,
                        first.len() - remaining.len(),
                        leaf,
                    ));
                    pos += 1;
                    if planner.frames.is_empty() {
                        break 'lines;
                    }
                    continue 'lines;
                }
            }
            let (mut indent, bytes) = leading_indent(remaining);
            if commonmark && (list_columns > 0 || remaining[..bytes].contains('\t')) {
                indent = commonmark_list_indent(line, list_frame_start, list_columns);
            } else if list_columns > 0
                && prefixes
                    .iter()
                    .all(|prefix| matches!(prefix, Prefix::Indent(_)))
                && remaining[..bytes].contains('\t')
            {
                indent = leading_indent(line).0.saturating_sub(list_columns);
            }
            let quote = if commonmark {
                quote_prefix_with_indent(remaining, indent, &mut prefixes)
            } else {
                quote_prefix(remaining)
            };
            if let Some((mut prefix, tail)) = quote {
                if !commonmark
                    && planner.paragraph.is_empty()
                    && !planner.frames.is_empty()
                    && planner
                        .frames
                        .iter()
                        .all(|frame| matches!(frame, Frame::Quote(_)))
                    && (pos == 0
                        || is_blank_line(count_blockquote_markers(lines[pos - 1]).1)
                        || matches!(
                            planner.events.last(),
                            Some(Event::Atx(..) | Event::BufferedAtx(..) | Event::Setext(..))
                        ))
                    && let Some(&next) = lines.get(pos + 1)
                    && let (depth, underline) = count_blockquote_markers(next)
                    && depth == planner.frames.len()
                    && vitepress::frame_indent(underline, &next[..next.len() - underline.len()]).0
                        == 0
                    && try_parse_setext_heading(&[remaining, underline], 0).is_some()
                {
                    planner.structural_prefixes(prefixes);
                    let mut text = InlineContent::default();
                    text.push_text(remaining);
                    let mut underline_prefixes = Vec::with_capacity(depth);
                    let mut raw = next;
                    while let Some((marker, tail)) = quote_prefix(raw) {
                        underline_prefixes.push(marker);
                        raw = tail;
                    }
                    planner
                        .events
                        .push(Event::Setext(text, underline_prefixes, underline));
                    pos += 2;
                    continue 'lines;
                }
                if is_quoted_pipe_table_header(&planner, remaining) {
                    break;
                }
                if options.extensions.blank_before_blockquote && !planner.paragraph.is_empty() {
                    opener_as_text = true;
                    break;
                }
                let had_paragraph = !planner.paragraph.is_empty();
                planner.flush();
                if commonmark {
                    absorb_quote_indent(&mut prefix, &mut prefixes);
                    let empty_item_quote = is_blank_line(tail)
                        && matches!(planner.frames.last(), Some(Frame::Item { .. }))
                        && matches!(
                            planner.events.as_slice(),
                            [.., Event::Item(..), Event::Paragraph(K::PLAIN, content, ..)]
                                if is_blank_line(content.text())
                        );
                    if (!had_paragraph || try_parse_horizontal_rule(tail).is_some())
                        && !(is_blank_line(tail) && vitepress_flavor)
                        && !empty_item_quote
                    {
                        planner.structural_prefixes(std::mem::take(&mut prefixes));
                    }
                } else if matches!(planner.frames.last(), Some(Frame::Quote(_)))
                    || (!had_paragraph && matches!(planner.frames.last(), Some(Frame::Div { .. })))
                {
                    planner.structural_prefixes(std::mem::take(&mut prefixes));
                }
                if !commonmark
                    && matches!(
                        planner.frames.last(),
                        Some(Frame::Item { .. } | Frame::Definition { .. })
                    )
                {
                    let indent_start = prefixes
                        .iter()
                        .rposition(|prefix| matches!(prefix, Prefix::Quote(..)))
                        .map_or(0, |index| index + 1);
                    let indent = prefixes.split_off(indent_start);
                    planner.structural_prefixes(std::mem::replace(&mut prefixes, indent));
                }
                planner.events.push(Event::Open(K::BLOCK_QUOTE));
                planner.structural_prefixes(std::mem::take(&mut prefixes));
                planner.structural_prefixes(vec![prefix]);
                planner
                    .frames
                    .push(Frame::Quote(vitepress_flavor.then_some(pos)));
                list_frame_start = tail;
                list_columns = 0;
                remaining = tail;
                indented_quote_tail = Some(tail);
                if !commonmark && let Some(content) = pandoc_quote_dispatch_tail(line, tail) {
                    planner.events.push(Event::Whitespace(&tail[..1]));
                    remaining = content;
                }
                continue;
            }
            let continues_existing_list = sibling.is_some();
            if let Some(mut next) = sibling.take().or_else(|| {
                new_list
                    .take()
                    .filter(|(tail, _)| tail.len() == remaining.len())
                    .map(|(_, marker)| marker)
                    .or_else(|| {
                        (indent < 4)
                            .then(|| try_parse_list_marker(remaining, options, OpenListHint::None))
                            .flatten()
                    })
            }) {
                if matches!(next.marker, ListMarker::Ordered(_))
                    && is_quoted_pipe_table_header(&planner, remaining)
                {
                    break;
                }
                if !commonmark
                    && !continues_existing_list
                    && matches!(next.marker, ListMarker::Ordered(_))
                    && !planner.frames.is_empty()
                    && (planner.paragraph.is_empty()
                        || options.extensions.lists_without_preceding_blankline
                        || !matches!(planner.frames.last(), Some(Frame::Quote(_))))
                    && let Some(prefix) = lines.get(pos + 1).and_then(|underline| {
                        pandoc_ordered_setext_prefix(remaining, underline, &planner.frames)
                    })
                {
                    planner.flush();
                    planner.structural_prefixes(prefixes);
                    let mut text = InlineContent::default();
                    text.push_text(remaining);
                    planner
                        .events
                        .push(Event::HeldSetext(text, pos + 1, prefix));
                    pos += 2;
                    continue 'lines;
                }
                let marker_end = bytes + next.marker_len;
                if remaining.len() < line.len()
                    && remaining.as_bytes()[marker_end..]
                        .iter()
                        .take_while(|&&byte| matches!(byte, b' ' | b'\t'))
                        .any(|&byte| byte == b'\t')
                {
                    let source_end = line.len() - remaining.len() + marker_end;
                    let marker_end_column = line[..source_end].chars().fold(0, |column, ch| {
                        if ch == '\t' {
                            (column / 4 + 1) * 4
                        } else {
                            column + 1
                        }
                    });
                    (next.spaces_after_cols, next.spaces_after_bytes) = marker_spaces_after(
                        strip_newline(&remaining[marker_end..]).0,
                        marker_end_column,
                    );
                }
                let tail = &remaining[marker_end + next.spaces_after_bytes..];
                if !commonmark
                    && !continues_existing_list
                    && matches!(next.marker, ListMarker::Ordered(_))
                    && is_blank_line(tail)
                    && matches!(planner.frames.last(), Some(Frame::Item { .. }))
                    && let Some(next_line) = lines.get(pos + 1)
                    && let Some(underline) = ContainerPrefix::strip_required_ops(
                        next_line,
                        &container_ops(&planner.frames),
                    )
                    && try_parse_setext_heading(&[remaining, underline], 0).is_some()
                {
                    break;
                }
                if !commonmark
                    && match planner.frames.last() {
                        Some(Frame::Item { .. }) => {
                            list_columns > 0 && pandoc_list_setext_indent(line, list_columns)
                        }
                        Some(Frame::Quote(_)) => {
                            options.extensions.lists_without_preceding_blankline && indent == 0
                        }
                        _ => false,
                    }
                    && try_parse_setext_heading(&["text\n", remaining], 0).is_some()
                    && planner.paragraph.text().lines().count() == 1
                    && !planner.paragraph.text().trim().is_empty()
                {
                    break;
                }
                if !planner.paragraph.is_empty()
                    && !commonmark
                    && matches!(planner.frames.last(), Some(Frame::Footnote))
                {
                    opener_as_text = true;
                    break;
                }
                let in_quote = matches!(
                    planner
                        .frames
                        .iter()
                        .rev()
                        .find(|frame| !matches!(frame, Frame::Div { .. })),
                    Some(Frame::Quote(_))
                );
                let marked_quote_in_item = in_quote
                    && prefixes
                        .iter()
                        .any(|prefix| matches!(prefix, Prefix::Quote(..)))
                    && planner
                        .frames
                        .iter()
                        .any(|frame| matches!(frame, Frame::Item { .. }));
                let after_reference = commonmark
                    && !continues_existing_list
                    && matches!(planner.events.last(), Some(Event::Reference(..)));
                if (!planner.paragraph.is_empty() || after_reference)
                    && (commonmark || (in_quote && !marked_quote_in_item))
                    && !list_interrupts_paragraph(&next, tail, options)
                {
                    opener_as_text = true;
                    break;
                }
                if !commonmark
                    && matches!(planner.frames.last(), Some(Frame::Div { .. }))
                    && planner.div_source() == DivSource::Ordinary
                    && planner
                        .frames
                        .iter()
                        .any(|frame| matches!(frame, Frame::Item { .. }))
                {
                    planner.close_to(planner.frames.len() - 1);
                    div_closed_by_list = true;
                }
                let nested_start_restricted = !commonmark
                    && !matches!(planner.frames.last(), Some(Frame::List { .. }))
                    && planner
                        .frames
                        .iter()
                        .any(|frame| matches!(frame, Frame::Item { .. }))
                    && options.pandoc_compat.restricts_ordered_sublist_start()
                    && marker_start_number(&next.marker).is_some_and(|start| start != 1);
                if nested_start_restricted {
                    opener_as_text = true;
                    planner.flush();
                    if prefixes
                        .iter()
                        .all(|prefix| matches!(prefix, Prefix::Indent(_)))
                    {
                        remaining = restore_trailing_indent(line, remaining, &mut prefixes);
                    }
                    break;
                }
                if commonmark
                    && planner.paragraph_kind == K::PARAGRAPH
                    && !planner.paragraph.is_empty()
                    && matches!(planner.frames.last(), Some(Frame::Quote(_)))
                {
                    planner.push_text("", std::mem::take(&mut prefixes));
                }
                if matches!(
                    planner.frames.as_slice(),
                    [.., Frame::DefinitionList, Frame::DefinitionItem]
                ) {
                    // The preceding definition body has already ended.
                    planner.close_to(planner.frames.len() - 2);
                } else {
                    planner.flush();
                }
                let mut item_line = remaining;
                let continuing_list = matches!(planner.frames.last(), Some(Frame::List { .. }));
                let body_owns_indent = planner.frames.iter().any(|frame| {
                    matches!(frame, Frame::Definition { .. })
                        || (!commonmark && body_column(frame).is_some())
                });
                let item_owns_indent = (continuing_list && !body_owns_indent)
                    || matches!(planner.div_source(), DivSource::ListItem { .. })
                    || matches!(
                        planner.frames.last(),
                        Some(Frame::Item { .. } | Frame::VitePress { .. })
                    );
                if item_owns_indent
                    && matches!(prefixes.last(), Some(Prefix::Indent(_)))
                    && let Some(Prefix::Indent(indent)) = prefixes.pop()
                {
                    let mut bytes = indent.len();
                    while let Some(Prefix::Indent(indent)) = prefixes.last() {
                        bytes += indent.len();
                        prefixes.pop();
                    }
                    item_line = &line[line.len() - remaining.len() - bytes..];
                    for prefix in prefixes.drain(..) {
                        match prefix {
                            Prefix::Quote(indent, padding) => {
                                let event = if (continuing_list && !commonmark)
                                    || matches!(
                                        planner.frames.last(),
                                        Some(Frame::VitePress { .. })
                                    ) {
                                    Event::QuoteMarker(indent, padding)
                                } else {
                                    Event::QuoteLinePrefix(indent, padding)
                                };
                                planner.events.push(event);
                            }
                            Prefix::Indent(indent) => {
                                planner.events.push(Event::Whitespace(indent))
                            }
                        }
                    }
                }
                if body_owns_indent {
                    let start = restore_trailing_indent(line, remaining, &mut prefixes);
                    let indent = &start[..start.len() - remaining.len()];
                    if !indent.is_empty() {
                        prefixes.push(Prefix::Indent(indent));
                    }
                }
                let open_list = !matches!(planner.frames.last(), Some(Frame::List { .. }));
                let prefix_in_list = open_list
                    && planner
                        .frames
                        .iter()
                        .rev()
                        .find(|frame| !matches!(frame, Frame::Div { .. }))
                        .and_then(body_column)
                        .is_some();
                if prefix_in_list {
                    planner.events.push(Event::Open(K::LIST));
                }
                planner.structural_prefixes(std::mem::take(&mut prefixes));
                if open_list {
                    if !prefix_in_list {
                        planner.events.push(Event::Open(K::LIST));
                    }
                    planner.frames.push(Frame::List {
                        marker: next.marker.clone(),
                        indent,
                    });
                }
                let padding = if is_blank_line(tail) && (commonmark || next.spaces_after_cols > 4) {
                    1
                } else {
                    next.spaces_after_cols
                };
                let mut column = list_item_content_col(indent, next.marker_len, padding, options);
                tabbed_pipe_header = false;
                // A tab in Pandoc list-marker padding can separate a pipe header
                // from the marker even when the separator reaches only the byte column.
                if !commonmark
                    && options.extensions.pipe_tables
                    && !options.extensions.four_space_rule
                    && remaining[marker_end..marker_end + next.spaces_after_bytes].contains('\t')
                    && tail.contains('|')
                    && let Some(next_line) = lines.get(pos + 1)
                {
                    let parent_ops = container_ops(&planner.frames);
                    let byte_column = indent + next.marker_len + next.spaces_after_bytes;
                    if let Some(next_tail) =
                        ContainerPrefix::strip_required_ops(next_line, &parent_ops)
                        && leading_indent(next_tail).0 <= column
                        && list_tail(next_tail, byte_column)
                            .is_some_and(|separator| try_parse_pipe_separator(separator).is_some())
                    {
                        column = byte_column;
                        tabbed_pipe_header = true;
                    }
                }
                nested_item_on_marker_line = opened_item;
                planner.frames.push(Frame::Item {
                    column,
                    empty_opener: is_blank_line(tail),
                });
                let checkbox = is_task_checkbox(tail);
                let checkbox_in_term = checkbox
                    && !commonmark
                    && definition_term(lines, pos, &planner.frames, options).is_some();
                let checkbox_in_table = checkbox
                    && !commonmark
                    && options.extensions.pipe_tables
                    && tail.contains('|')
                    && next_line.is_some_and(|line| {
                        ContainerPrefix::strip_required_ops(line, &container_ops(&planner.frames))
                            .is_some_and(|separator| try_parse_pipe_separator(separator).is_some())
                    });
                task_body = checkbox && !checkbox_in_term && !checkbox_in_table;
                planner.events.push(Event::Item(item_line, next, task_body));
                remaining = tail;
                list_frame_start = tail;
                list_columns = 0;
                opened_item = true;
                if task_body {
                    let content = tail[3..].trim_start_matches([' ', '\t']);
                    if vitepress_containers && OpenContainer::parse_in_frame(content, "").is_some()
                    {
                        planner
                            .events
                            .push(Event::Whitespace(&tail[3..tail.len() - content.len()]));
                        remaining = content;
                        task_body = false;
                    } else {
                        break;
                    }
                }
                continue;
            }
            if options.extensions.definition_lists && !is_blank_line(remaining) {
                let mut straddled_marker_indent = 0;
                if matches!(planner.frames.last(), Some(Frame::DefinitionItem))
                    && matches!(prefixes.last(), Some(Prefix::Indent(_)))
                    && let Some(tail) = remaining.strip_prefix('\t')
                    && try_parse_definition_marker(tail).is_some()
                {
                    let prefix = &line[..line.len() - remaining.len()];
                    if !commonmark
                        && prefixes
                            .iter()
                            .all(|part| matches!(part, Prefix::Indent(_)))
                        && vitepress::prefix_column(prefix) < list_columns
                    {
                        let tab_end = vitepress::prefix_column(&line[..prefix.len() + 1]);
                        straddled_marker_indent = tab_end.saturating_sub(list_columns);
                    }
                    prefixes.push(Prefix::Indent(&remaining[..1]));
                    remaining = tail;
                }
                if matches!(planner.frames.last(), Some(Frame::DefinitionItem))
                    && let Some((marker, indent, spaces, bytes)) =
                        definition_marker(remaining, lines, pos, &planner.frames, options)
                {
                    planner.flush();
                    let start = byte_index_at_column(remaining, indent);
                    let end = start + 1 + bytes;
                    let marker_line = restore_trailing_indent(line, remaining, &mut prefixes);
                    planner.structural_prefixes(std::mem::take(&mut prefixes));
                    planner.events.push(Event::Open(K::DEFINITION));
                    let parent_indent = &marker_line[..marker_line.len() - remaining.len()];
                    if !parent_indent.is_empty() {
                        planner.events.push(Event::Whitespace(parent_indent));
                    }
                    planner.events.push(Event::DefinitionMarker(
                        &remaining[..start],
                        marker,
                        &remaining[start + 1..end],
                    ));
                    let spaces = if straddled_marker_indent > 0 {
                        let marker_column = list_columns + straddled_marker_indent + indent;
                        leading_indent_from(&remaining[start + 1..end], marker_column + 1).0
                    } else {
                        spaces
                    };
                    planner.frames.push(Frame::Definition {
                        column: straddled_marker_indent + indent + 1 + spaces,
                        continued: false,
                    });
                    remaining = &remaining[end..];
                    opened_body = true;
                    continue;
                }
                if planner.paragraph.is_empty()
                    && indent < 4
                    && try_parse_atx_heading(remaining).is_none()
                    && try_parse_horizontal_rule(remaining).is_none()
                    && !(options.extensions.raw_html
                        && html::detect(remaining, true).is_some_and(|kind| {
                            let ops = container_ops(&planner.frames);
                            let prefix = block_prefix(
                                &ops,
                                &planner.frames,
                                opened_item,
                                outer_div_indent,
                                options,
                            );
                            html::valid_start(
                                lines, pos, &prefix, &kind, opened_item.then_some(remaining),
                            )
                        }))
                    && (opened_body
                        || !options.extensions.line_blocks
                        || try_parse_line_block_start(remaining).is_none())
                    && !(options.extensions.fenced_divs
                        && try_parse_div_fence_open(remaining).is_some())
                    && !raw_blocks::can_start_raw_block(remaining, options)
                    && let Some(blanks) = definition_term(lines, pos, &planner.frames, options)
                    // A fence-shaped term can start a definition list if no
                    // closing fence claims the following lines.
                    && (bare_item_block
                        || (pos == 0 && planner.frames.is_empty())
                        || !try_parse_fence_open(remaining, options.dialect)
                            .filter(|fence| fence_enabled(fence, options))
                            .is_some_and(|fence| {
                                parent_fence_closes(fence_pos, &planner.frames, &fence, fences::ParentProbe::Ordinary)
                            }))
                {
                    let term = restore_trailing_indent(line, remaining, &mut prefixes);
                    planner.structural_prefixes(std::mem::take(&mut prefixes));
                    if !matches!(planner.frames.last(), Some(Frame::DefinitionList)) {
                        planner.events.push(Event::Open(K::DEFINITION_LIST));
                        planner.frames.push(Frame::DefinitionList);
                    }
                    planner.events.push(Event::Open(K::DEFINITION_ITEM));
                    planner.frames.push(Frame::DefinitionItem);
                    planner.events.push(Event::Term(term));
                    for &raw in &lines[pos + 1..pos + 1 + blanks] {
                        let mut tail = raw;
                        while let Some((prefix, rest)) = quote_prefix(tail) {
                            planner.structural_prefixes(vec![prefix]);
                            tail = rest;
                        }
                        planner.events.push(Event::Blank(tail));
                    }
                    pos += 1 + blanks;
                    continue 'lines;
                }
            }
            if !is_blank_line(remaining)
                && !opened_body
                && (planner.paragraph.is_empty()
                    || commonmark
                    || options.flavor == Flavor::MultiMarkdown)
                && !(opened_item && matches!(planner.frames.last(), Some(Frame::Item { .. })))
                && !planner
                    .frames
                    .iter()
                    .any(|frame| matches!(frame, Frame::Footnote))
                && let Some((indent, id, end)) = footnote_marker(remaining, options).or_else(|| {
                    // A physical tab stop can be within three columns of
                    // the quote or item content column.
                    if !commonmark || !options.extensions.footnotes {
                        return None;
                    }
                    let (columns, bytes) = leading_indent(remaining);
                    if columns < 4
                        || commonmark_list_indent(line, list_frame_start, list_columns) >= 4
                    {
                        return None;
                    }
                    let (_, id, end) = footnote_marker(&remaining[bytes..], options)?;
                    Some((bytes, id, end + bytes))
                })
            {
                if !commonmark
                    && planner.paragraph.is_empty()
                    && planner
                        .frames
                        .iter()
                        .any(|frame| matches!(frame, Frame::Quote(_)))
                    && let Some(next) = lines.get(pos + 1)
                {
                    let ops = container_ops(&planner.frames);
                    if let Some(underline) = ContainerPrefix::strip_required_ops(next, &ops)
                        && leading_indent(underline).0 < 4
                        && try_parse_setext_heading(&[remaining, underline], 0).is_some()
                    {
                        planner.structural_prefixes(prefixes);
                        let mut text = InlineContent::default();
                        text.push_text(remaining);
                        planner.events.push(Event::HeldSetext(
                            text,
                            pos + 1,
                            ContainerPrefix::from_ops(&ops, false),
                        ));
                        pos += 2;
                        continue 'lines;
                    }
                }
                if !planner.paragraph.is_empty()
                    && planner.paragraph_kind == K::PARAGRAPH
                    && matches!(planner.frames.last(), Some(Frame::Quote(_)))
                {
                    planner.push_text("", std::mem::take(&mut prefixes));
                }
                planner.flush();
                let marker_line = if matches!(planner.frames.last(), Some(Frame::Definition { .. }))
                {
                    remaining
                } else {
                    restore_trailing_indent(line, remaining, &mut prefixes)
                };
                planner.structural_prefixes(std::mem::take(&mut prefixes));
                let padding = indent + id.len() + 4;
                planner.events.push(Event::Open(K::FOOTNOTE_DEFINITION));
                planner.events.push(Event::FootnoteMarker(
                    &marker_line[..marker_line.len() - remaining.len() + indent],
                    id,
                    &remaining[padding..end],
                ));
                planner.frames.push(Frame::Footnote);
                remaining = &remaining[end..];
                if commonmark && !options.extensions.hugo_shortcodes && !is_blank_line(remaining) {
                    planner.push_text(remaining, Vec::new());
                    pos += 1;
                    continue 'lines;
                }
                opened_body = true;
                note_opener = true;
                continue;
            }
            break;
        }

        if options.extensions.alerts
            && (vitepress_flavor
                || !(opened_item && matches!(planner.frames.last(), Some(Frame::Item { .. }))))
            && planner.paragraph.is_empty()
            && planner
                .frames
                .iter()
                .any(|frame| matches!(frame, Frame::Quote(_)))
            && !planner
                .frames
                .iter()
                .any(|frame| matches!(frame, Frame::Alert))
            && let (header, newline) = strip_newline(remaining)
            && let Some(marker_len) = (if vitepress_flavor {
                vitepress::alert_marker_len(remaining, &line[..line.len() - remaining.len()])
            } else {
                github_alert_marker_len(header.trim_start())
            })
            && (!vitepress_flavor || planner.vitepress_alert_preamble(lines, pos).is_some())
        {
            let indent = trailing_prefix_indent(line, remaining, &prefixes);
            while matches!(prefixes.last(), Some(Prefix::Indent(_))) {
                prefixes.pop();
            }
            planner.structural_prefixes(prefixes);
            planner
                .events
                .push(Event::Alert(header, newline, indent, marker_len));
            if opened_item && matches!(planner.frames.last(), Some(Frame::Item { .. })) {
                planner.events.push(Event::Close);
            } else {
                planner.frames.push(Frame::Alert);
            }
            pos += 1;
            continue;
        }

        if !opened_item
            && remaining.trim_start_matches(' ').starts_with(['!', '?'])
            && let Some(open) = try_parse_admonition_open(remaining, &options.extensions)
        {
            planner.flush();
            let opener = restore_trailing_indent(line, remaining, &mut prefixes);
            let indent = &opener[..opener.len() - remaining.len()];
            planner.structural_prefixes(prefixes);
            planner
                .events
                .push(Event::OpenAdmonition(indent, remaining, open));
            // Count list indentation toward the four-column body indent.
            planner.frames.push(Frame::Admonition {
                column: 4usize.saturating_sub(list_columns),
            });
            pos += 1;
            continue;
        }

        if planner.frames.is_empty() {
            return None;
        }
        if !commonmark
            && options.extensions.yaml_metadata_block
            && super::is_metadata_open_delim(remaining)
            && (!opened_item
                || matches!(
                    planner.frames.as_slice(),
                    [
                        ..,
                        Frame::List {
                            marker: ListMarker::Ordered(_),
                            ..
                        },
                        Frame::Item { .. }
                    ]
                ))
            && planner.paragraph.is_empty()
            && matches!(
                planner
                    .frames
                    .iter()
                    .rev()
                    .find(|frame| !matches!(frame, Frame::Div { .. })),
                Some(Frame::Item { .. } | Frame::Footnote)
            )
            && !planner
                .frames
                .iter()
                .any(|frame| matches!(frame, Frame::Quote(_)))
        {
            let mut body = Vec::new();
            if let Some(close) = super::find_yaml_block_closing_pos(lines, pos, false, |i| {
                if i == pos {
                    return Some(remaining);
                }
                if html_closer == Some(i)
                    || outer_div_indent.is_some_and(|indent| {
                        leading_indent(lines[i]).0 <= indent && is_div_closing_fence(lines[i])
                    })
                {
                    return None;
                }
                let tail = pandoc_metadata_tail(
                    lines[i],
                    &planner.frames,
                    is_blank_line(lines[i - 1]),
                    options,
                )?;
                body.push((lines[i], tail));
                Some(tail)
            }) {
                body.pop(); // The closer is outside the YAML stream.
                if let Some(outcome) = prepare_container_yaml_content(&body, options.flavor) {
                    let opener = if opened_item || opened_body {
                        remaining
                    } else {
                        line
                    };
                    planner
                        .events
                        .push(Event::Metadata(pos, close, opener, outcome));
                    pos = close + 1;
                    continue;
                }
            }
        }

        let quote_inside_list = commonmark
            && matches!(planner.frames.last(), Some(Frame::Quote(_)))
            && planner
                .frames
                .iter()
                .any(|frame| matches!(frame, Frame::Item { .. }));
        let in_body = planner
            .frames
            .iter()
            .any(|frame| body_column(frame).is_some() || matches!(frame, Frame::DefinitionList));
        let definition_opener = opened_body
            && !note_opener
            && matches!(planner.frames.last(), Some(Frame::Definition { .. }));
        let note_opener = note_opener && matches!(planner.frames.last(), Some(Frame::Footnote));
        let task_content = if task_body {
            &remaining[3..]
        } else {
            remaining
        };
        let html_content = if task_body {
            task_content.trim_start_matches([' ', '\t'])
        } else {
            task_content
        };
        let reference_content = if commonmark
            && remaining.trim_start_matches(' ').starts_with('\t')
            && ((!vitepress_flavor
                && list_columns > 0
                && commonmark_list_indent(line, list_frame_start, list_columns) < 4)
                || (matches!(planner.frames.last(), Some(Frame::Quote(_)))
                    && vitepress::frame_indent(remaining, &line[..line.len() - remaining.len()]).0
                        < 4))
        {
            remaining.trim_start_matches([' ', '\t'])
        } else {
            remaining
        };
        let reference_indented =
            vitepress_flavor && remaining.trim_start_matches([' ', '\t']).starts_with('[') && {
                let indent = trailing_prefix_indent(line, remaining, &prefixes);
                let (_, bytes) = leading_indent(remaining);
                indent.len() + bytes >= 4
                    || indent.contains('\t')
                    || remaining[..bytes].contains('\t')
            };
        if !commonmark
            && !opener_as_text
            && !task_body
            && planner.paragraph.is_empty()
            && (pos == 0
                || opened_item
                || opened_body
                || matches!(
                    planner.events.last(),
                    Some(
                        Event::QuoteMarker(..)
                            | Event::Blank(..)
                            | Event::Setext(..)
                            | Event::HeldSetext(..)
                            | Event::OpenDiv(..)
                    )
                ))
            && let Some(next) = lines.get(pos + 1)
            && next
                .trim_start_matches([' ', '\t', '>'])
                .starts_with(['=', '-'])
        {
            let ops = container_ops(&planner.frames);
            let underline_indent_limit = if matches!(planner.frames.last(), Some(Frame::Quote(_))) {
                1
            } else {
                4
            };
            let indented_text = !opened_item && leading_indent(remaining).0 >= 4;
            if let Some(tail) = ContainerPrefix::strip_required_ops(next, &ops)
                && vitepress::frame_indent(tail, &next[..next.len() - tail.len()]).0
                    < underline_indent_limit
                && if indented_text {
                    super::pandoc_indented_setext_heading(remaining, tail, options)
                } else {
                    try_parse_setext_heading(&[remaining, tail], 0).is_some()
                }
                && !(opened_item
                    && leading_indent(tail).0 > 0
                    && try_parse_horizontal_rule(tail).is_some()
                    && (remaining.trim_start().starts_with("</")
                        || (remaining.trim_start().starts_with("<!--")
                            && remaining.trim_end().ends_with("-->"))))
                && (super::pandoc_setext_block_candidate(remaining, options, |closer| {
                    let mut prefix = block_prefix(
                        &ops,
                        &planner.frames,
                        opened_item,
                        outer_div_indent,
                        options,
                    );
                    prefix.lazy_blockquote_gobble = true;
                    html_closers
                        .find(&StrippedLines::new(lines, pos, &prefix), closer)
                        .is_some()
                }) || try_parse_atx_heading(remaining).is_some()
                    || try_parse_horizontal_rule(remaining).is_some()
                    || indented_text)
            {
                planner.structural_prefixes(prefixes);
                if let Some(level) = try_parse_atx_heading(remaining)
                    && let Some((heading, consumed)) =
                        prepare_heading_inlines(&planner, pos, remaining, level, opened_item)
                {
                    planner.events.push(Event::BufferedAtx(heading, level));
                    pos += consumed;
                    continue;
                }
                let mut text = InlineContent::default();
                text.push_text(remaining);
                let prefix = ContainerPrefix::from_ops(&ops, false);
                planner
                    .events
                    .push(Event::HeldSetext(text, pos + 1, prefix));
                pos += 2;
                continue;
            }
        }
        if !commonmark
            && !opener_as_text
            && options.extensions.raw_html
            && html_content.trim_start().starts_with('<')
        {
            let ops = container_ops(&planner.frames);
            let in_list = ops.iter().any(|op| matches!(op, StripOp::ListAdvance(_)));
            let quote_depth = ops
                .iter()
                .filter(|op| matches!(op, StripOp::BlockQuoteMarker))
                .count();
            let bare_item_comment = bare_item_block && html_content.starts_with("<!--");
            let after_blank = planner.paragraph.is_empty()
                && (!owns_body_frame(&planner.frames)
                    || opened_item
                    || opened_body
                    || bare_item_comment
                    || matches!(planner.events.last(), Some(Event::PandocHtml(_)))
                    || (matches!(planner.frames.last(), Some(Frame::Footnote))
                        && (after_pandoc_heading
                            || matches!(planner.events.last(), Some(Event::Rule(..)))))
                    || pos == 0
                    || is_blank_line(lines[pos - 1])
                    || quote_tail(lines[pos - 1], quote_depth).is_some_and(is_blank_line));
            if let Some(kind) = html::detect(html_content, after_blank && !task_body)
                && (!note_opener
                    || !super::super::blocks::html_blocks::html_block_cannot_interrupt(
                        &kind,
                        html_content,
                        true,
                    ))
            {
                let mut prefix = block_prefix(
                    &ops,
                    &planner.frames,
                    opened_item,
                    outer_div_indent,
                    options,
                )
                .with_note_boundary(
                    planner
                        .frames
                        .iter()
                        .position(|frame| matches!(frame, Frame::Footnote))
                        .map(|i| container_ops(&planner.frames[..i]).len()),
                );
                prefix.lazy_blockquote_gobble = quote_depth > 0;
                let in_div = outer_div_indent.is_some()
                    || planner
                        .frames
                        .iter()
                        .any(|frame| matches!(frame, Frame::Div { .. }));
                if in_div
                    && matches!(kind, HtmlBlockType::Comment)
                    && !html_content.contains("-->")
                    && html_closers
                        .find(
                            &StrippedLines::new(
                                lines,
                                pos,
                                &prefix.clone().with_div_closer_boundary(None, false),
                            ),
                            "-->",
                        )
                        .is_none()
                {
                    planner.push_text(remaining, prefixes);
                    pos += 1;
                    continue;
                }
                // The continuation's indent belongs to the item, outside the comment.
                let owns_indent = !lazy_html_opener
                    && !bare_item_comment
                    && matches!(
                        ops.last(),
                        Some(StripOp::ListAdvance(_) | StripOp::ContentIndent(_))
                    );
                let indent = if owns_indent {
                    trailing_prefix_indent(line, remaining, &prefixes)
                } else {
                    ""
                };
                let mode = if (opened_item && owns_indent) || bare_item_comment {
                    Some(html::BodyHtml::ListItem)
                } else if note_opener {
                    Some(html::BodyHtml::FootnoteStart)
                } else if definition_opener {
                    Some(html::BodyHtml::DefinitionStart)
                } else if matches!(ops.last(), Some(StripOp::ContentIndent(_)))
                    && (!matches!(planner.frames.last(), Some(Frame::Footnote))
                        || quote_depth > 0
                        || after_blank)
                {
                    Some(html::BodyHtml::Indented)
                } else {
                    None
                };
                let probe = html_probe.at(pos);
                let block = if let Some(mode) = mode {
                    html::prepare_body(
                        StrippedLines::new(lines, pos, &prefix),
                        html_content,
                        indent,
                        mode,
                        in_body && pos > 0 && is_blank_line(lines[pos - 1]),
                        options,
                        probe,
                    )
                } else {
                    let fusion = if in_body {
                        SoftbreakFusion::None
                    } else if matches!(ops.last(), Some(StripOp::BlockQuoteMarker)) {
                        SoftbreakFusion::ToBlockquoteEnd
                    } else if in_list {
                        SoftbreakFusion::None
                    } else if in_div {
                        SoftbreakFusion::ToFencedDivClose
                    } else {
                        SoftbreakFusion::ToDocEnd
                    };
                    html::prepare(
                        StrippedLines::new(lines, pos, &prefix),
                        kind,
                        options,
                        probe.limit(fusion),
                        (!owns_indent).then_some(html_content),
                    )
                };
                if let Some(block) = block {
                    let interrupted = !planner.paragraph.is_empty();
                    if interrupted {
                        if scope.html_closer_line != Some(pos) {
                            planner.paragraph_kind = K::PLAIN;
                        }
                        if !in_body && (!in_list || !owns_indent) {
                            planner.push_text("", std::mem::take(&mut prefixes));
                        }
                    }
                    planner.flush();
                    if owns_indent {
                        while matches!(prefixes.last(), Some(Prefix::Indent(_))) {
                            prefixes.pop();
                        }
                    }
                    if in_list && (owns_indent || interrupted || after_line_or_tex_block) {
                        for prefix in prefixes {
                            match prefix {
                                Prefix::Quote(indent, padding) => {
                                    planner.events.push(Event::QuoteLinePrefix(indent, padding));
                                }
                                Prefix::Indent(indent) => {
                                    planner.events.push(Event::LinePrefix(indent));
                                }
                            }
                        }
                    } else {
                        planner.structural_prefixes(prefixes);
                    }
                    if task_body {
                        let padding = &task_content[..task_content.len() - html_content.len()];
                        planner.events.push(Event::Whitespace(padding));
                    }
                    pos = block.end;
                    after_item_html = opened_item && owns_indent;
                    planner.events.push(Event::PandocHtml(block));
                    continue;
                }
            }
        }
        let marker_body =
            note_opener || opened_item && matches!(planner.frames.last(), Some(Frame::Item { .. }));
        if !marker_body
            && options.extensions.svelte_template
            && remaining.trim_start_matches(' ').starts_with('{')
        {
            let indent = trailing_prefix_indent(line, remaining, &prefixes);
            let content = &line[line.len() - remaining.len() - indent.len()..];
            if let Some(block) = SvelteBlockInfo::prepare(content)
                && !lines.get(pos + 1).is_some_and(|next| {
                    let ops = container_ops(&planner.frames);
                    ContainerPrefix::strip_required_ops(next, &ops).is_some_and(|tail| {
                        try_parse_setext_heading(&[remaining, tail], 0).is_some()
                    })
                })
            {
                planner.interrupt_commonmark(line, remaining, prefixes);
                planner.events.push(Event::Svelte(content, block));
                pos += 1;
                continue;
            }
        }
        if options.extensions.hugo_shortcodes
            && task_content.contains("{{")
            && (task_body || try_parse_atx_heading(remaining).is_none())
            && (!marker_body || leading_indent(task_content).0 < 4)
            && (task_body
                || !try_parse_fence_open(remaining, options.dialect)
                    .is_some_and(|fence| fence_enabled(&fence, options)))
            && (!options.extensions.raw_html
                || try_parse_html_block_start(remaining, commonmark).is_none_or(|kind| {
                    !planner.paragraph.is_empty() && matches!(kind, HtmlBlockType::Type7)
                }))
            && !(planner.paragraph.is_empty()
                && options.extensions.reference_links
                && !opened_body
                && !task_body
                && remaining.trim_start().starts_with('[')
                && plan_reference(remaining, &lines[pos + 1..], &planner.frames, options).is_some())
        {
            let ops = container_ops(&planner.frames);
            let prefix = ContainerPrefix::from_ops(&ops, opened_item);
            let window =
                StrippedLines::new(lines, pos, &prefix).with_hugo_lookahead(&hugo_lookahead);
            let first = (marker_body
                || opened_body
                || task_body
                || window.first_unconditional() != task_content)
                .then_some(task_content);
            if let Some(mut block) = hugo::prepare(&window, false, first) {
                let setext = !marker_body
                    && block.line_count == 1
                    && lines.get(pos + 1).is_some_and(|next| {
                        ContainerPrefix::strip_required_ops(next, &ops).is_some_and(|tail| {
                            try_parse_setext_heading(&[remaining, tail], 0).is_some()
                        })
                    });
                if !definition_opener && block.start <= 3 && block.is_standalone() && !setext {
                    if first.is_none() {
                        while matches!(prefixes.last(), Some(Prefix::Indent(_))) {
                            prefixes.pop();
                        }
                    }
                    let quote_prefix_into_paragraph =
                        !planner.paragraph.is_empty() && planner.paragraph_kind == K::PARAGRAPH;
                    if quote_prefix_into_paragraph {
                        planner.push_text("", std::mem::take(&mut prefixes));
                    }
                    planner.flush();
                    if matches!(planner.frames.last(), Some(Frame::Definition { .. })) {
                        block.join_dispatch_indent();
                        for part in prefixes {
                            match part {
                                Prefix::Quote(indent, padding) => {
                                    planner.events.push(Event::QuoteLinePrefix(indent, padding));
                                }
                                Prefix::Indent(indent) => {
                                    planner.events.push(Event::Whitespace(indent))
                                }
                            }
                        }
                    } else {
                        planner.push_block_prefixes(prefixes);
                    }
                    pos += block.line_count;
                    planner.events.push(Event::Hugo(block, marker_body));
                    continue;
                }
                if block.line_count > 1 {
                    if planner.paragraph.is_empty()
                        && !matches!(planner.frames.last(), Some(Frame::Item { .. }))
                        && let Some(index) = prefixes
                            .iter()
                            .rposition(|prefix| matches!(prefix, Prefix::Quote(..)))
                    {
                        planner.structural_prefixes(prefixes.drain(..=index).collect());
                    }
                    if matches!(planner.frames.last(), Some(Frame::Definition { .. }))
                        && let [Prefix::Indent(first), Prefix::Indent(second)] = prefixes.as_slice()
                    {
                        let end = line.len() - task_content.len();
                        prefixes =
                            vec![Prefix::Indent(&line[end - first.len() - second.len()..end])];
                    }
                    planner.push_text(task_content, prefixes);
                    for i in 1..block.line_count {
                        let raw = window.raw_at(i);
                        let tail = window.peek_prefix_at(pos + i);
                        planner
                            .paragraph
                            .push_indent(&raw[..raw.len() - tail.len()]);
                        planner.push_text(tail, Vec::new());
                    }
                    pos += block.line_count;
                    if commonmark
                        && !options.extensions.blank_before_header
                        && !matches!(planner.frames.last(), Some(Frame::Definition { .. }))
                        && lines
                            .get(pos)
                            .is_some_and(|raw| prefix.resolve(raw).reaches_frame())
                        && let underline = window.peek_prefix_at(pos)
                        && underline.trim_start().starts_with(['=', '-'])
                        && try_parse_setext_heading(&[planner.paragraph.text(), underline], 0)
                            .is_some()
                    {
                        let buffer = std::mem::take(&mut planner.paragraph);
                        planner.math.clear();
                        planner.jupyter_math = None;
                        planner.events.push(Event::HeldSetext(buffer, pos, prefix));
                        pos += 1;
                    }
                    continue;
                }
            }
        }
        let after_code_block = options.extensions.table_captions
            && !opened_item
            && !opened_body
            && match planner.events.last() {
                Some(Event::IndentedCode(..) | Event::PlannedIndentedCode(..)) => true,
                Some(
                    Event::Fence(_, _, _, _, body)
                    | Event::PlannedFence(_, _, _, _, body, false)
                    | Event::BodyFence(_, _, _, _, _, body, false),
                ) => body.closed(),
                _ => false,
            };
        if !task_body
            && !opener_as_text
            && !definition_opener
            && options.extensions.grid_tables
            && planner.paragraph.is_empty()
            && (remaining.starts_with('+')
                || (options.extensions.table_captions && is_table_caption_start(remaining)))
        {
            let ops = container_ops(&planner.frames);
            let prefix = block_prefix(
                &ops,
                &planner.frames,
                in_body || opened_item,
                outer_div_indent,
                options,
            );
            let takes_indent = in_body || matches!(ops.last(), Some(StripOp::ListAdvance(_)));
            let indent = if takes_indent {
                trailing_prefix_indent(line, remaining, &prefixes)
            } else {
                ""
            };
            let mut window =
                StrippedLines::new(lines, pos, &prefix).with_preceding_code_block(after_code_block);
            if !task_body && (in_body || opened_item) {
                window = window.with_dispatch_override(remaining, indent);
            }
            if window.detect_at(pos) == remaining
                && let Some(table) = prepare_grid_table(&window)
                && (!opened_item || table.can_open_on_list_marker(&window))
            {
                if takes_indent {
                    while matches!(prefixes.last(), Some(Prefix::Indent(_))) {
                        prefixes.pop();
                    }
                }
                planner.structural_prefixes(prefixes);
                let consumed = table.lines_consumed;
                planner
                    .events
                    .push(Event::GridTable(pos, prefix, table, remaining, indent));
                pos += consumed;
                continue;
            }
        }
        let dash_prefix = (!opener_as_text
            && !definition_opener
            && planner.paragraph.is_empty()
            && (options.extensions.multiline_tables || options.extensions.simple_tables)
            && (remaining.trim_start().starts_with('-')
                || (options.extensions.table_captions && is_table_caption_start(remaining))
                || (options.extensions.simple_tables
                    && lines.get(pos + 1).is_some_and(|next| {
                        next.trim_start_matches([' ', '\t', '>']).starts_with('-')
                    })))
            && try_parse_atx_heading(remaining).is_none()
            && !try_parse_fence_open(remaining, options.dialect)
                .is_some_and(|fence| fence_enabled(&fence, options))
            && (!options.extensions.fenced_divs || try_parse_div_fence_open(remaining).is_none())
            && (!options.extensions.raw_html
                || try_parse_html_block_start(remaining, commonmark).is_none()))
        .then(|| {
            block_prefix(
                &container_ops(&planner.frames),
                &planner.frames,
                in_body || opened_item,
                outer_div_indent,
                options,
            )
            .with_note_boundary(
                planner
                    .frames
                    .iter()
                    .position(|frame| matches!(frame, Frame::Footnote))
                    .map(|i| container_ops(&planner.frames[..i]).len()),
            )
        });
        let dash_window = dash_prefix.as_ref().map(|prefix| {
            let indent = if in_body || matches!(prefix.ops().last(), Some(StripOp::ListAdvance(_)))
            {
                trailing_prefix_indent(line, remaining, &prefixes)
            } else {
                ""
            };
            let blank_at_closer = planner
                .frames
                .iter()
                .any(|frame| matches!(frame, Frame::Quote(_) | Frame::Footnote));
            let uniform = prefix.strip(line);
            let (tail, indent) = if straddling_tab_prefix(remaining, uniform)
                && matches!(prefix.ops().last(), Some(StripOp::ListAdvance(_)))
            {
                let start = line.len() - remaining.len() - indent.len();
                (uniform, &line[start..line.len() - uniform.len()])
            } else {
                (remaining, indent)
            };
            StrippedLines::new(lines, pos, prefix)
                .with_dispatch_tail(tail, indent)
                .with_preceding_code_block(after_code_block)
                .with_run_end(html_closer.map(|line| (line, blank_at_closer)))
        });
        let on_list_marker =
            opened_item && matches!(planner.frames.last(), Some(Frame::Item { .. }));
        if let Some(window) = dash_window
            && let Some(table) = prepare_dash_table_at(&window, options, DashTableKind::Multiline)
            && (!on_list_marker || (options.extensions.table_captions && table.has_caption()))
        {
            pos += planner.push_dash_table(window, table, prefixes, task_body);
            continue;
        }
        if options.extensions.pipe_tables
            && planner.paragraph.is_empty()
            && if commonmark {
                !task_body
                    && !opener_as_text
                    && (remaining.contains('|')
                        || (options.extensions.tex_math_jupyter && pending_jupyter_math(remaining)))
            } else {
                (in_body
                    || opened_item
                        && (tabbed_pipe_header
                            || matches!(
                                planner.frames.as_slice(),
                                [outer @ .., Frame::Quote(_), Frame::List { .. }, Frame::Item { .. }]
                                    if outer.iter().any(|frame| matches!(frame, Frame::Item { .. }))
                            )))
                    && !definition_opener
                    && (remaining.contains('|')
                        || (options.extensions.table_captions && is_table_caption_start(remaining)))
            }
        {
            let ops = container_ops(&planner.frames);
            let direct_pandoc_note =
                !commonmark && matches!(planner.frames.last(), Some(Frame::Footnote));
            let prefix = if commonmark || !in_body {
                ContainerPrefix::from_ops(&ops, opened_item)
            } else {
                block_prefix(&ops, &planner.frames, true, outer_div_indent, options)
                    .with_note_boundary((direct_pandoc_note && !note_opener).then(|| ops.len() - 1))
            };
            let indent = trailing_prefix_indent(line, remaining, &prefixes);
            // A definition item can supply the frame for a table whose
            // nested list rows omit their own continuation indent.
            let required_ops = if direct_pandoc_note
                || (!commonmark
                    && matches!(ops.last(), Some(StripOp::ListAdvance(_)))
                    && planner
                        .frames
                        .iter()
                        .any(|frame| matches!(frame, Frame::Definition { .. })))
            {
                ops.len() - 1
            } else {
                ops.len()
            };
            let tail = prefix.strip_dispatch_line(line);
            let (remaining, indent) = if commonmark
                && !opened_item
                && matches!(ops.last(), Some(StripOp::ListAdvance(_)))
                && commonmark_list_indent(line, list_frame_start, list_columns) < 4
                && straddling_tab_prefix(remaining, tail)
            {
                let start = line.len() - remaining.len() - indent.len();
                (tail, &line[start..line.len() - tail.len()])
            } else {
                (remaining, indent)
            };
            let window = StrippedLines::new(lines, pos, &prefix)
                .with_dispatch_tail(remaining, indent)
                .with_required_continuation_ops(required_ops)
                .with_preceding_code_block(after_code_block)
                .with_jupyter_lookahead(jupyter_lines);
            if let Some(table) = prepare_pipe_table(&window, options) {
                while matches!(prefixes.last(), Some(Prefix::Indent(_))) {
                    prefixes.pop();
                }
                planner.structural_prefixes(prefixes);
                let end = pos + table.lines_consumed;
                planner.events.push(Event::BodyPipeTable(
                    pos..end,
                    prefix,
                    table,
                    remaining,
                    indent,
                ));
                pos = end;
                continue;
            }
        }
        if !task_body
            && !in_body
            && !commonmark
            && options.extensions.pipe_tables
            && planner.paragraph.is_empty()
            && (remaining.contains('|')
                || (options.extensions.table_captions && is_table_caption_start(remaining)))
            && let Some(next) = lines.get(pos + 1)
        {
            let ops = container_ops(&planner.frames);
            let prefix = block_prefix(
                &ops,
                &planner.frames,
                opened_item,
                outer_div_indent,
                options,
            );
            let dispatch = prefix.strip_dispatch_line(line);
            let in_list = ops.iter().any(|op| matches!(op, StripOp::ListAdvance(_)));
            let in_quote = ops.contains(&StripOp::BlockQuoteMarker);
            // A marked header after a blank opens a continuation that can
            // collect subsequent rows without the item's indentation.
            let lazy_list_rows = in_list
                && !in_quote
                && (opened_item
                    || bare_item_block
                    || planner.div_source() != DivSource::Ordinary
                    || (pos > 0
                        && is_blank_line(lines[pos - 1])
                        && prefix.resolve(line).reaches_frame()));
            let lazy_quoted_pipe_row = |raw: &str| {
                if !in_list || !in_quote {
                    return false;
                }
                let tail = prefix.strip(raw);
                let consumed = &raw[..raw.len() - tail.len()];
                tail.contains('|')
                    && consumed.bytes().filter(|&b| b == b'>').count() == prefix.bq_depth()
            };
            let strict_separator = ContainerPrefix::strip_required_ops(next, &ops);
            // A quote can keep its table when a marked separator omits
            // the enclosing list indent and supplies padding with a tab.
            let lazy_quote_separator = strict_separator.is_none()
                && lazy_quoted_pipe_row(next)
                && prefix.strip(next).starts_with('\t');
            // Pandoc leaves an underindented separator at its original
            // column. A lazy separator still needs fewer than four spaces
            // of indent when the list cannot consume them.
            let lazy_separator = |raw: &str| lazy_list_rows && leading_indent(raw).0 < 4;
            if (dispatch == remaining
                || bare_item_block
                || (!opened_item && straddling_tab_prefix(remaining, dispatch)))
                && ((options.extensions.table_captions && is_table_caption_start(dispatch))
                    || strict_separator
                        .or_else(|| {
                            (lazy_separator(next) || lazy_quote_separator)
                                .then(|| prefix.strip(next))
                        })
                        .is_some_and(|tail| try_parse_pipe_separator(tail).is_some()))
            {
                let mut end = pos + 1;
                let mut separator_seen = false;
                let mut caption_seen = false;
                let full_window = StrippedLines::new(lines, pos, &prefix);
                while let Some(raw) = lines.get(end) {
                    let tail = ContainerPrefix::strip_required_ops(raw, &ops);
                    let blank = is_blank_line(raw) || tail.is_some_and(is_blank_line);
                    if caption_seen {
                        if blank || full_window.ends_container_lines(end) {
                            break;
                        }
                        end += 1;
                        continue;
                    }
                    if blank {
                        let mut after_blank = end + 1;
                        while lines.get(after_blank).is_some_and(|line| {
                            is_blank_line(line)
                                || ContainerPrefix::strip_required_ops(line, &ops)
                                    .is_some_and(is_blank_line)
                        }) {
                            after_blank += 1;
                        }
                        if !separator_seen
                            || (options.extensions.table_captions
                                && lines
                                    .get(after_blank)
                                    .and_then(|line| {
                                        ContainerPrefix::strip_required_ops(line, &ops)
                                    })
                                    .is_some_and(is_table_caption_start))
                        {
                            end = after_blank;
                            continue;
                        }
                        break;
                    }
                    let Some(tail) = tail.or_else(|| {
                        let lazy_row = if !in_quote {
                            separator_seen || lazy_separator(raw)
                        } else if separator_seen {
                            raw.trim_start_matches([' ', '\t']).starts_with('|')
                                || lazy_quote_separator && lazy_quoted_pipe_row(raw)
                        } else {
                            end == pos + 1 && lazy_quote_separator
                        };
                        (in_list && lazy_row && !prefix.list_start_ends_line(raw))
                            .then(|| prefix.strip(raw))
                    }) else {
                        break;
                    };
                    let separator = try_parse_pipe_separator(tail).is_some();
                    caption_seen = separator_seen
                        && options.extensions.table_captions
                        && is_table_caption_start(tail);
                    if separator_seen && !tail.contains('|') && !caption_seen {
                        break;
                    }
                    separator_seen |= separator;
                    end += 1;
                }
                let window = StrippedLines::new(&lines[..end], pos, &prefix)
                    .with_preceding_code_block(after_code_block);
                if let Some(table) =
                    prepare_pipe_table(&window.with_jupyter_lookahead(jupyter_lines), options)
                {
                    if matches!(ops.last(), Some(StripOp::ListAdvance(_))) {
                        while matches!(prefixes.last(), Some(Prefix::Indent(_))) {
                            prefixes.pop();
                        }
                    }
                    planner.structural_prefixes(prefixes);
                    let consumed = table.lines_consumed;
                    planner
                        .events
                        .push(Event::PipeTable(pos, prefix, table, opened_item));
                    pos += consumed;
                    continue;
                }
            }
        }
        if let Some(window) = dash_window
            && let Some(table) = prepare_dash_table_at(&window, options, DashTableKind::Simple)
            && (!on_list_marker || (options.extensions.table_captions && table.has_caption()))
        {
            pos += planner.push_dash_table(window, table, prefixes, task_body);
            continue;
        }
        if task_body {
            if !commonmark && options.extensions.raw_html && opens_inline_comment(task_content) {
                let ops = container_ops(&planner.frames);
                let mut prefix =
                    block_prefix(&ops, &planner.frames, true, outer_div_indent, options);
                prefix.lazy_blockquote_gobble = true;
                inline_comment_end =
                    html_closers.find(&StrippedLines::new(lines, pos, &prefix), "-->");
            }
            planner.push_text(task_content, prefixes);
            pos += 1;
            continue;
        }
        if is_blank_line(remaining) {
            planner.flush();
            if matches!(planner.frames.last(), Some(Frame::Alert)) {
                planner.close_to(planner.frames.len() - 1);
            }
            if opened_body && (!opened_item || note_opener) {
                if !remaining.is_empty() {
                    planner.events.push(Event::Newline(remaining));
                }
                pos += 1;
                continue;
            }
            if !opened_item || matches!(planner.frames.last(), Some(Frame::Quote(_))) {
                planner.structural_prefixes(prefixes);
                planner.events.push(Event::Blank(remaining));
            } else if !remaining.is_empty() {
                let ops = container_ops(&planner.frames);
                let continuation = lines.get(pos + 1).and_then(|line| {
                    if commonmark
                        && let [parents @ .., Frame::List { .. }, Frame::Item { column, .. }] =
                            planner.frames.as_slice()
                        && let Some(tail) =
                            ContainerPrefix::strip_required_ops(line, &container_ops(parents))
                        && vitepress::frame_indent(tail, &line[..line.len() - tail.len()]).0
                            >= column + 4
                    {
                        return None;
                    }
                    if commonmark {
                        return ContainerPrefix::from_ops(&ops, false)
                            .strip_required_fence_prefix(line);
                    }
                    ContainerPrefix::strip_required_ops(line, &ops).or_else(|| {
                        let [parents @ .., Frame::List { .. }, Frame::Item { .. }] =
                            planner.frames.as_slice()
                        else {
                            return None;
                        };
                        let parent_ops = container_ops(parents);
                        ContainerPrefix::strip_required_ops(line, &parent_ops).or_else(|| {
                            if parents.iter().all(|frame| matches!(frame, Frame::Quote(_))) {
                                Some(count_blockquote_markers(line).1)
                            } else if parents.iter().all(|frame| {
                                matches!(
                                    frame,
                                    Frame::Quote(_) | Frame::List { .. } | Frame::Item { .. }
                                )
                            }) {
                                // Pandoc collects lazy prose all the way through nested items.
                                Some(ContainerPrefix::from_ops(&ops, false).strip(line))
                            } else {
                                None
                            }
                        })
                    })
                });
                let reference_after_marker = commonmark
                    && options.extensions.reference_links
                    && continuation.is_some_and(|tail| {
                        plan_reference(tail, &lines[pos + 2..], &planner.frames, options).is_some()
                    });
                let pandoc_fence = (!commonmark)
                    .then(|| {
                        continuation.and_then(|tail| {
                            try_parse_fence_open(tail, options.dialect)
                                .filter(|fence| fence_enabled(fence, options))
                        })
                    })
                    .flatten();
                let fence_has_closer = pandoc_fence.as_ref().is_some_and(|fence| {
                    if let [
                        parent @ ..,
                        Frame::Quote(_),
                        Frame::List { .. },
                        Frame::Item { .. },
                    ] = planner.frames.as_slice()
                    {
                        let quote_end = parent.len() + 1;
                        let outer_ops = container_ops(parent);
                        if let Some(tail) =
                            ContainerPrefix::strip_required_ops(lines[pos + 1], &outer_ops)
                            && quote_prefix(tail).is_none()
                        {
                            let indented = leading_indent(tail).1 > 0
                                || fences::tab_indents_lazy_quote(lines[pos + 1], tail, parent);
                            let needs_marked_closer = !indented && fence.fence_char == '`';
                            let math = options.extensions.tex_math_gfm && is_gfm_math_fence(fence);
                            let plan = plan_pandoc_lazy_quote_fence(
                                lines,
                                pos + 1,
                                fence,
                                &planner.frames[..quote_end],
                                parent.len(),
                                needs_marked_closer,
                                math,
                            );
                            let closes = plan.is_some();
                            next_lazy_quote_fence = Some(fences::PendingLazyQuoteFence {
                                pos: pos + 1,
                                matched: parent.len(),
                                quote_end,
                                fence: fence.clone(),
                                needs_marked_closer,
                                plan,
                            });
                            if closes {
                                return true;
                            }
                        }
                    }
                    parent_fence_closes(
                        fence_pos + 1,
                        &planner.frames,
                        fence,
                        fences::ParentProbe::Ordinary,
                    )
                });
                let div_after_marker = !commonmark
                    && options.extensions.fenced_divs
                    && continuation.is_some_and(|tail| try_parse_div_fence_open(tail).is_some());
                let unindented_div =
                    div_after_marker && continuation.is_some_and(|tail| tail.starts_with(':'));
                let lazy_quoted_div = !commonmark
                    && options.extensions.fenced_divs
                    && next_line.is_some_and(|next| {
                        let matched = ContainerPrefix::match_required_ops(next, &ops);
                        ops.get(matched.matched_ops) == Some(&StripOp::BlockQuoteMarker)
                            && try_parse_div_fence_open(
                                matched.tail.trim_start_matches([' ', '\t']),
                            )
                            .is_some()
                    });
                let starts_block = continuation.is_some_and(|tail| {
                    (options.extensions.pipe_tables
                        && tail.contains('|')
                        && lines
                            .get(pos + 2)
                            .and_then(|line| {
                                ContainerPrefix::strip_required_ops(line, &ops).or_else(|| {
                                    (!commonmark && !ops.contains(&StripOp::BlockQuoteMarker))
                                        .then_some(*line)
                                })
                            })
                            .is_some_and(|line| try_parse_pipe_separator(line).is_some()))
                        || (!commonmark
                            && (quote_prefix(tail).is_some()
                                || unindented_div
                                || lazy_quoted_div
                                || try_parse_horizontal_rule(tail).is_some()
                                || (!tail.starts_with([' ', '\t'])
                                    && try_parse_atx_heading(tail).is_some())
                                || (!is_blank_line(tail)
                                    && !fence_has_closer
                                    && definition_term(lines, pos + 1, &planner.frames, options)
                                        .is_some())))
                });
                // A closed comment can lead the item at its stripped content column.
                let comment_after_marker = !commonmark
                    && options.extensions.raw_html
                    && continuation.is_some_and(|tail| {
                        if !tail.starts_with("<!--") {
                            return false;
                        }
                        if tail.contains("-->") {
                            return true;
                        }
                        let mut prefix =
                            block_prefix(&ops, &planner.frames, false, outer_div_indent, options);
                        prefix.lazy_blockquote_gobble = true;
                        html_closers
                            .find(&StrippedLines::new(lines, pos + 1, &prefix), "-->")
                            .is_some()
                    });
                if reference_after_marker || starts_block || comment_after_marker {
                    planner.structural_prefixes(prefixes);
                    planner.events.push(Event::Newline(remaining));
                    after_bare_item_marker = true;
                } else {
                    let continues_prose = continuation.is_some_and(|tail| {
                        let prose = if commonmark && tail.trim_start_matches(' ').starts_with('\t')
                        {
                            let raw = lines[pos + 1];
                            let (columns, bytes) =
                                vitepress::frame_indent(tail, &raw[..raw.len() - tail.len()]);
                            if columns < 4 { &tail[bytes..] } else { tail }
                        } else {
                            tail
                        };
                        !is_blank_line(tail)
                            && (div_after_marker
                                || is_quote_prose(prose, options, false)
                                || (!commonmark
                                    && (options.extensions.fenced_divs
                                        && is_div_closing_fence(tail)
                                        || pandoc_fence.is_some() && !fence_has_closer))
                                || (!commonmark
                                    && options.extensions.raw_html
                                    && html::detect(tail, true).is_some_and(|kind| {
                                        let mut prefix = block_prefix(
                                            &ops,
                                            &planner.frames,
                                            false,
                                            outer_div_indent,
                                            options,
                                        );
                                        prefix.lazy_blockquote_gobble = true;
                                        !html::valid_start(lines, pos + 1, &prefix, &kind, None)
                                    }))
                                || (!commonmark
                                    && leading_indent(tail).0 >= 4
                                    && planner
                                        .frames
                                        .iter()
                                        .any(|frame| matches!(frame, Frame::Quote(_))))
                                || (!commonmark
                                    && options.extensions.blank_before_header
                                    && try_parse_atx_heading(tail).is_some()))
                    });
                    if !commonmark && nested_item_on_marker_line && !continues_prose {
                        planner.structural_prefixes(prefixes);
                        planner.events.push(Event::Newline(remaining));
                    } else {
                        planner.push_text(remaining, prefixes);
                        if !continues_prose {
                            planner.flush();
                        }
                    }
                }
            }
        } else if !note_opener
            && options.extensions.fenced_divs
            && planner.paragraph.is_empty()
            && remaining.trim_start_matches(' ').starts_with(':')
            && let Some(fence) = try_parse_div_fence_open(remaining)
        {
            let parent_source = planner.div_source();
            let source = if opened_item
                && !planner
                    .frames
                    .iter()
                    .any(|frame| matches!(frame, Frame::Quote(_)))
            {
                if lines.get(pos + 1).is_some_and(|line| is_blank_line(line)) {
                    DivSource::ListItem { lazy_quote: false }
                } else {
                    DivSource::BufferedListItem
                }
            } else if matches!(planner.frames.last(), Some(Frame::Item { .. }))
                && (bare_item_block || pos > 0 && is_blank_line(lines[pos - 1]))
            {
                DivSource::ListItem {
                    lazy_quote: lazy_div_opener,
                }
            } else {
                parent_source
            };
            let opener = if (!opened_item && matches!(source, DivSource::ListItem { .. }))
                || planner
                    .frames
                    .last()
                    .is_some_and(|frame| body_column(frame).is_some())
            {
                restore_trailing_indent(line, remaining, &mut prefixes)
            } else {
                remaining
            };
            planner.structural_prefixes(prefixes);
            planner.events.push(Event::OpenDiv(opener, fence));
            planner.frames.push(Frame::Div {
                indent: leading_indent(remaining).0,
                source,
            });
        } else if vitepress_flavor
            && !opener_as_text
            && planner.paragraph.is_empty()
            && (if list_columns > 0
                && straddling_tab_prefix(remaining, remaining.trim_start_matches([' ', '\t']))
            {
                leading_indent_from(remaining, list_columns).0
            } else {
                vitepress::frame_indent(remaining, &line[..line.len() - remaining.len()]).0
            }) >= 4
        {
            let ops = container_ops(&planner.frames);
            let prefix = ContainerPrefix::from_ops(&ops, opened_item);
            let indent = trailing_prefix_indent(line, remaining, &prefixes);
            while matches!(prefixes.last(), Some(Prefix::Indent(_))) {
                prefixes.pop();
            }
            let window = StrippedLines::new(lines, pos, &prefix);
            let end = vitepress_indented_code_end(&window);
            planner.advance_vitepress_preamble(lines, pos, end);
            planner.structural_prefixes(prefixes);
            planner.events.push(Event::VitePressIndentedCode(
                pos..end,
                prefix,
                remaining,
                indent,
            ));
            pos = end;
            continue;
        } else if !opener_as_text
            && planner.paragraph.is_empty()
            && !vitepress_flavor
            && (!after_html
                || matches!(planner.events.last(), Some(Event::PandocHtml(block)) if block.ends_with_native_div())
                || (matches!(planner.frames.last(), Some(Frame::Footnote))
                    && pos > 0
                    && lines[pos - 1].trim_end().ends_with("-->")))
            && !(matches!(planner.events.last(), Some(Event::RawTex(..)))
                && matches!(planner.frames.last(), Some(Frame::Quote(_))))
            && !lazy_tex_environment
            && (if let Some(indent) = tabbed_definition_indent {
                indent
            } else if commonmark && list_columns > 0 && !in_body {
                commonmark_list_indent(line, list_frame_start, list_columns)
            } else if !commonmark
                && list_columns > 0
                && !opened_item
                && !in_body
                && prefixes
                    .iter()
                    .all(|part| matches!(part, Prefix::Indent(_)))
            {
                leading_indent(line).0.saturating_sub(list_columns)
            } else if (commonmark && in_body)
                || matches!(
                    planner
                        .frames
                        .iter()
                        .rev()
                        .find(|frame| !matches!(frame, Frame::Div { .. })),
                    Some(Frame::Quote(_))
                )
            {
                vitepress::frame_indent(remaining, &line[..line.len() - remaining.len()]).0
            } else {
                let prefix_column = vitepress::prefix_column(&line[..line.len() - remaining.len()]);
                let columns = leading_indent_from(remaining, prefix_column).0;
                if !commonmark
                    && !in_body
                    && list_columns > prefix_column
                    && remaining.starts_with('\t')
                {
                    (prefix_column + columns).saturating_sub(list_columns)
                } else {
                    columns
                }
            }) >= 4
            && (commonmark
                || in_body
                || opened_item
                || matches!(
                    planner
                        .frames
                        .iter()
                        .rev()
                        .find(|frame| !matches!(frame, Frame::Div { .. })),
                    Some(Frame::Item { .. } | Frame::Quote(_))
                ))
            && !(commonmark && matches!(planner.events.last(), Some(Event::Reference(..))))
        {
            let columns = if in_body {
                None
            } else {
                opaque_block_columns(&planner.frames, commonmark).filter(|_| !quote_inside_list)
            };
            let Some((quote_depth, column, _)) = columns else {
                let ops = container_ops(&planner.frames);
                let prefix = ContainerPrefix::from_ops(&ops, false);
                let first = restore_trailing_indent(line, remaining, &mut prefixes);
                planner.structural_prefixes(prefixes);
                let mut code = vec![("", first)];
                let mut end = pos + 1;
                for raw in &lines[end..] {
                    let Some(tail) = ContainerPrefix::strip_required_ops(raw, &ops) else {
                        break;
                    };
                    let body = prefix.strip_through_last_quote(raw).unwrap_or(raw);
                    let indent = if commonmark {
                        vitepress::frame_indent(tail, &raw[..raw.len() - tail.len()]).0
                    } else {
                        leading_indent(tail).0
                    };
                    if !is_blank_line(tail) && indent < 4 {
                        break;
                    }
                    code.push((&raw[..raw.len() - body.len()], body));
                    if !is_blank_line(tail) {
                        end = pos + code.len();
                    }
                }
                code.truncate(end - pos);
                planner.events.push(Event::PlannedIndentedCode(code));
                pos = end;
                continue;
            };
            let mut end = pos + 1;
            for (index, raw) in lines.iter().enumerate().skip(end) {
                let Some(tail) = indented_code_quote_tail(raw, quote_depth, options.dialect) else {
                    break;
                };
                if !is_blank_line(tail) {
                    if vitepress::frame_indent(tail, &raw[..raw.len() - tail.len()]).0 < column + 4
                    {
                        break;
                    }
                    end = index + 1;
                }
            }
            if !opened_item
                && let Some(last_quote) = prefixes
                    .iter()
                    .rposition(|prefix| matches!(prefix, Prefix::Quote(..)))
            {
                for prefix in prefixes.into_iter().take(last_quote + 1) {
                    match prefix {
                        Prefix::Quote(indent, padding) => {
                            planner.events.push(Event::QuoteMarker(indent, padding))
                        }
                        Prefix::Indent(indent) => planner.events.push(Event::Whitespace(indent)),
                    }
                }
            }
            let first = if opened_item {
                Some(remaining)
            } else if quote_depth > 0 {
                indented_quote_tail
            } else {
                None
            };
            planner
                .events
                .push(Event::IndentedCode(pos..end, quote_depth, first));
            pos = end;
            continue;
        } else if let Some((fence_line, fence)) = {
            let ordinary = try_parse_fence_open(remaining, options.dialect);
            ordinary.map(|fence| (remaining, fence)).or_else(|| {
                if commonmark && matches!(planner.frames.last(), Some(Frame::Quote(_))) {
                    let tail = commonmark_quote_fence_padding(line, remaining, true);
                    if tail.len() != remaining.len() {
                        return try_parse_fence_open(tail, options.dialect)
                            .map(|fence| (tail, fence));
                    }
                }
                if in_body || opened_item || list_columns == 0 || !remaining.starts_with('\t') {
                    return None;
                }
                let ops = container_ops(&planner.frames);
                let tail = ContainerPrefix::strip_required_ops(line, &ops)?;
                if !straddling_tab_prefix(remaining, tail) {
                    return None;
                }
                try_parse_fence_open(tail, options.dialect).map(|fence| (tail, fence))
            })
        } && fence_enabled(&fence, options)
        {
            let opener_prefix = &line[..line.len() - fence_line.len()];
            if !commonmark
                && !planner.paragraph.is_empty()
                && (fence.fence_char == '~'
                    || leading_indent(fence_line).0 > 0
                    || opener_prefix.strip_suffix('\t').is_some_and(|before_tab| {
                        before_tab.ends_with('>')
                            && vitepress::frame_indent(&line[before_tab.len()..], before_tab).0 > 0
                    }))
            {
                planner.push_text(remaining, prefixes);
                pos += 1;
                continue;
            }
            let direct_item =
                opened_item && matches!(planner.frames.last(), Some(Frame::Item { .. }));
            let math_info = options.extensions.tex_math_gfm && is_gfm_math_fence(&fence);
            let math_fence = math_info && !direct_item;
            let myst_closer = planner.myst_closer().filter(|_| !math_fence);
            let mut opening_indent = leading_indent(fence_line).0;
            if fence_line != remaining {
                let columns = if list_columns == 0 {
                    vitepress::frame_indent(remaining, &line[..line.len() - remaining.len()]).0
                } else {
                    commonmark_list_indent(line, list_frame_start, list_columns)
                };
                opening_indent = if commonmark {
                    // cmark counts the remaining opener bytes, including one
                    // byte for a tab that still has columns after the prefix.
                    opening_indent + usize::from(columns > opening_indent)
                } else {
                    columns
                };
            } else if !commonmark
                && let Some(before_tab) = opener_prefix.strip_suffix('\t')
                && before_tab.ends_with('>')
            {
                opening_indent = vitepress::frame_indent(&line[before_tab.len()..], before_tab).0;
            }
            if !commonmark
                && note_opener
                && let Some(Event::FootnoteMarker(_, _, padding)) = planner.events.last()
            {
                let start = opener_prefix.len() - padding.len();
                opening_indent +=
                    leading_indent_from(padding, vitepress::prefix_column(&line[..start])).0;
            }
            if vitepress_flavor && !math_info {
                let ops = container_ops(&planner.frames);
                let mut prefix = ContainerPrefix::from_ops(&ops, opened_item);
                prefix.allow_tabbed_quote_indent = true;
                let window = StrippedLines::new(lines, pos, &prefix);
                let Some(body) = plan_fence_body(
                    &window,
                    &fence,
                    options.dialect,
                    myst_closer.as_ref(),
                    |_, projected, _| projected.matched_ops == ops.len(),
                ) else {
                    planner.push_text(remaining, prefixes);
                    pos += 1;
                    continue;
                };
                let end = body.end;
                let body = body.with_opening_indent(opening_indent);
                let retained = trailing_prefix_indent(line, remaining, &prefixes);
                if !direct_item && fence_line == remaining {
                    while matches!(prefixes.last(), Some(Prefix::Indent(_))) {
                        prefixes.pop();
                    }
                }
                let first = planner.interrupt_commonmark(line, remaining, prefixes);
                planner.advance_vitepress_preamble(lines, pos, end);
                if fence_line != remaining {
                    let indent = &first[..first.len() - fence_line.len()];
                    planner.events.push(Event::BodyFence(
                        pos, fence, prefix, fence_line, indent, body, false,
                    ));
                } else {
                    let tabbed_quote = prefix.bq_depth() > 0
                        && line[..line.len() - remaining.len()].contains('\t')
                        && prefix.strip_line_0_for_emission(line) != first;
                    if tabbed_quote && !direct_item {
                        planner.events.push(Event::BodyFence(
                            pos, fence, prefix, remaining, retained, body, false,
                        ));
                    } else {
                        planner.events.push(Event::PlannedFence(
                            pos,
                            fence,
                            prefix,
                            opened_item.then_some(first),
                            body,
                            false,
                        ));
                    }
                }
                pos = end;
                continue;
            }
            if math_info
                && direct_item
                && (in_body || opaque_block_columns(&planner.frames, true).is_none())
            {
                let ops = container_ops(&planner.frames);
                let mut prefix = ContainerPrefix::from_ops(&ops, true);
                prefix.allow_tabbed_quote_indent = commonmark;
                prefix.lazy_blockquote_gobble = !commonmark;
                let depth = prefix.bq_depth();
                // A fence on the marker line is code, even with a math info string.
                let body = plan_fence_run(
                    &StrippedLines::new(lines, pos, &prefix),
                    &fence,
                    options.dialect,
                    myst_closer.as_ref(),
                    |raw, projected, _| {
                        if commonmark {
                            projected.matched_ops == ops.len()
                        } else {
                            !is_blank_line(raw) || count_blockquote_markers(raw).0 >= depth
                        }
                    },
                )
                .with_opening_indent(opening_indent);
                let end = body.end;
                planner.flush();
                planner.structural_prefixes(prefixes);
                planner
                    .events
                    .push(Event::Fence(pos, fence, prefix, Some(remaining), body));
                pos = end;
                continue;
            }
            let mut pandoc_body = if !commonmark {
                Some(lazy_fence_body.or_else(|| {
                    let owner = PandocFenceOwner::new(
                        &planner.frames,
                        planner.myst_closer(),
                        math_fence,
                        outer_div_indent,
                        options,
                    );
                    scope
                        .fence_lookahead
                        .take(fence_lines, fence_pos, &fence, owner, options)
                        .map(|body| body.relative_to(start))
                }))
            } else {
                None
            };
            if in_body {
                let ops = container_ops_with_lists(&planner.frames, commonmark || math_fence);
                let mut prefix = ContainerPrefix::from_ops(&ops, true);
                prefix.allow_tabbed_quote_indent = commonmark;
                prefix.preserve_lazy_note_indent =
                    !commonmark && matches!(planner.frames.last(), Some(Frame::Footnote));
                let note = matches!(planner.frames.last(), Some(Frame::Footnote));
                let plan = pandoc_body.take().unwrap_or_else(|| {
                    let mut blank_before = false;
                    plan_fence_body(
                        &StrippedLines::new(lines, pos, &prefix),
                        &fence,
                        options.dialect,
                        myst_closer.as_ref(),
                        |raw, projected, closes| {
                            let continues = projected.matched_ops == ops.len()
                                || note
                                    && closes
                                    && (!math_fence || !blank_before)
                                    && projected.matched_ops + 1 == ops.len();
                            if note && math_fence {
                                blank_before = is_blank_line(projected.tail(raw));
                            }
                            continues
                        },
                    )
                });
                let Some(mut body) = plan else {
                    planner.push_text(remaining, prefixes);
                    pos += 1;
                    continue;
                };
                if !commonmark
                    && !definition_opener
                    && let Some(Frame::Definition { column, continued }) = planner.frames.last_mut()
                    && *column + opening_indent < 4
                {
                    // This fence can open in the outer frame, so Pandoc
                    // starts a new indented continuation here.
                    *continued = true;
                }
                if !body.closed() && body.end < lines.len() && note {
                    // Keep the separator outside the fence, while preserving
                    // blank lines that carry the footnote body's indentation.
                    let outer = &ops[..ops.len() - 1];
                    while body.end > pos + 1
                        && ContainerPrefix::strip_required_ops(lines[body.end - 1], outer)
                            .is_some_and(|tail| {
                                is_blank_line(tail)
                                    && leading_indent(tail).0 < FOOTNOTE_INDENT_COLUMNS
                            })
                    {
                        body.end -= 1;
                    }
                }
                let end = body.end;
                planner.flush();
                let first = restore_trailing_indent(line, remaining, &mut prefixes);
                let indent = &first[..first.len() - fence_line.len()];
                planner.structural_prefixes(prefixes);
                planner.events.push(Event::BodyFence(
                    pos,
                    fence,
                    prefix,
                    fence_line,
                    indent,
                    body.with_opening_indent(opening_indent),
                    math_fence,
                ));
                pos = end;
                continue;
            }
            let Some((quote_depth, column, quotes_first)) =
                opaque_block_columns(&planner.frames, true)
            else {
                // Alternating lists and quotes need to be stripped in frame order.
                let ops = container_ops_with_lists(&planner.frames, commonmark || math_fence);
                let mut prefix = ContainerPrefix::from_ops(&ops, true);
                prefix.allow_tabbed_quote_indent = commonmark;
                let body = pandoc_body.take().unwrap_or_else(|| {
                    plan_fence_body(
                        &StrippedLines::new(lines, pos, &prefix),
                        &fence,
                        options.dialect,
                        myst_closer.as_ref(),
                        |_, projected, _| projected.matched_ops == ops.len(),
                    )
                });
                let Some(body) = body else {
                    if planner.paragraph.is_empty()
                        && matches!(planner.frames.last(), Some(Frame::Quote(_)))
                    {
                        planner.structural_prefixes(std::mem::take(&mut prefixes));
                    }
                    planner.push_text(remaining, prefixes);
                    pos += 1;
                    continue;
                };
                let end = body.end;
                let body = body.with_opening_indent(opening_indent);
                let first = planner.interrupt_commonmark(line, remaining, prefixes);
                if fence_line != first {
                    let indent = &first[..first.len() - fence_line.len()];
                    planner.events.push(Event::BodyFence(
                        pos, fence, prefix, fence_line, indent, body, math_fence,
                    ));
                } else {
                    planner.events.push(Event::PlannedFence(
                        pos,
                        fence,
                        prefix,
                        Some(first),
                        body,
                        math_fence,
                    ));
                }
                pos = end;
                continue;
            };
            let mut prefix = ContainerPrefix::from_scalars(
                quote_depth,
                column,
                quotes_first,
                0,
                opened_item,
                options.dialect,
            );
            prefix.allow_tabbed_quote_indent = commonmark && quote_depth > 0;
            let body = pandoc_body.unwrap_or_else(|| {
                plan_fence_body(
                    &StrippedLines::new(lines, pos, &prefix),
                    &fence,
                    options.dialect,
                    myst_closer.as_ref(),
                    |_, projected, _| projected.matched_ops == prefix.ops().len(),
                )
            });
            let Some(body) = body else {
                if fence_line != remaining
                    && planner.paragraph.is_empty()
                    && matches!(planner.frames.last(), Some(Frame::Item { .. }))
                    && prefixes
                        .iter()
                        .all(|prefix| matches!(prefix, Prefix::Indent(_)))
                {
                    remaining = restore_trailing_indent(line, remaining, &mut prefixes);
                }
                if planner.paragraph.is_empty()
                    && matches!(planner.frames.last(), Some(Frame::Quote(_)))
                {
                    planner.structural_prefixes(std::mem::take(&mut prefixes));
                }
                planner.push_text(remaining, prefixes);
                pos += 1;
                continue;
            };
            let end = body.end;
            let body = body.with_opening_indent(opening_indent);
            if commonmark && quote_depth > 0 && fence_line != remaining {
                let first = planner.interrupt_commonmark(line, remaining, prefixes);
                let indent = &first[..first.len() - fence_line.len()];
                planner.events.push(Event::BodyFence(
                    pos, fence, prefix, fence_line, indent, body, math_fence,
                ));
                pos = end;
                continue;
            }
            if quote_depth > 0 && !quotes_first {
                let first = planner.interrupt_commonmark(line, remaining, prefixes);
                let mut prefix = prefix;
                prefix.list_marker_consumed_on_line_0 = true;
                if fence_line != first {
                    let indent = &first[..first.len() - fence_line.len()];
                    planner.events.push(Event::BodyFence(
                        pos, fence, prefix, fence_line, indent, body, math_fence,
                    ));
                } else {
                    planner.events.push(Event::PlannedFence(
                        pos,
                        fence,
                        prefix,
                        Some(first),
                        body,
                        math_fence,
                    ));
                }
                pos = end;
                continue;
            }
            let use_planned_fence = column == 0
                && (prefix.strip_line_0_for_emission(line) != remaining
                    || (!commonmark && matches!(prefixes.last(), Some(Prefix::Indent(_)))));
            if column == 0 {
                if planner.paragraph.is_empty() {
                    planner.structural_prefixes(prefixes);
                } else if use_planned_fence {
                    planner.push_text("", prefixes);
                } else {
                    for part in prefixes {
                        if let Prefix::Quote(indent, padding) = part {
                            planner.paragraph.push_marker(indent, padding);
                        }
                    }
                }
                planner.flush();
            } else {
                planner.flush();
                for part in prefixes {
                    if let Prefix::Quote(indent, padding) = part {
                        planner.events.push(Event::QuoteLinePrefix(indent, padding));
                    }
                }
            }
            if use_planned_fence {
                // The planner owns padding that the fence emitter would
                // otherwise read as part of the opening fence.
                planner.events.push(Event::PlannedFence(
                    pos,
                    fence,
                    prefix,
                    Some(fence_line),
                    body,
                    math_fence,
                ));
            } else {
                planner.events.push(Event::Fence(
                    pos,
                    fence,
                    prefix,
                    opened_item.then_some(remaining),
                    body,
                ));
            }
            pos = end;
            continue;
        } else if !note_opener
            && (!commonmark || commonmark_list_indent(line, list_frame_start, list_columns) < 4)
            && (commonmark
                || planner.div_source() == DivSource::Ordinary
                || !remaining.starts_with([' ', '\t']))
            && (commonmark
                || opened_item
                || !matches!(planner.frames.last(), Some(Frame::Item { .. }))
                || !remaining.starts_with([' ', '\t'])
                || (matches!(
                    planner.events.last(),
                    Some(Event::Atx(..) | Event::BufferedAtx(..))
                ) && planner
                    .frames
                    .iter()
                    .any(|frame| matches!(frame, Frame::Quote(_)))
                    && !prefixes
                        .iter()
                        .any(|prefix| matches!(prefix, Prefix::Quote(..)))))
            && (!matches!(planner.frames.last(), Some(Frame::Definition { .. }))
                || opened_body
                || !options.extensions.blank_before_header
                || matches!(planner.math.display, Some(OpenDisplayMath::Jupyter))
                || leading_indent(line).0 < 4
                || (pos > 0 && is_blank_line(lines[pos - 1])))
            && let Some(level) = try_parse_atx_heading(remaining)
        {
            if !planner.paragraph.is_empty() && options.extensions.blank_before_header {
                planner.push_text(remaining, prefixes);
            } else if after_line_or_tex_block
                && (continues_item_html
                    || matches!(
                        planner.frames.as_slice(),
                        [.., Frame::Item { .. }, Frame::Div { .. }]
                    ))
            {
                let indent = trailing_prefix_indent(line, remaining, &prefixes);
                while matches!(prefixes.last(), Some(Prefix::Indent(_))) {
                    prefixes.pop();
                }
                planner.push_block_prefixes(prefixes);
                if let Some((heading, consumed)) = prepare_heading_inlines(
                    &planner,
                    pos,
                    &format!("{indent}{remaining}"),
                    level,
                    opened_item,
                ) {
                    planner.events.push(Event::BufferedAtx(heading, level));
                    pos += consumed;
                    continue;
                }
                planner
                    .events
                    .push(Event::AtxWithPrefix(remaining, level, indent));
            } else {
                let heading = if commonmark {
                    planner.interrupt_commonmark(line, remaining, prefixes)
                } else {
                    let after_jupyter_definition =
                        matches!(planner.math.display, Some(OpenDisplayMath::Jupyter))
                            && matches!(planner.frames.last(), Some(Frame::Definition { .. }));
                    planner.flush();
                    let heading = if after_jupyter_definition
                        || matches!(planner.frames.last(), Some(Frame::Footnote))
                        || (matches!(planner.frames.last(), Some(Frame::Definition { .. }))
                            && pos > 0
                            && is_blank_line(lines[pos - 1]))
                    {
                        remaining
                    } else {
                        restore_trailing_indent(line, remaining, &mut prefixes)
                    };
                    if after_line_or_tex_block {
                        planner.push_block_prefixes(prefixes);
                    } else {
                        planner.structural_prefixes(prefixes);
                    }
                    heading
                };
                if options.extensions.hugo_shortcodes && heading.contains("{{") {
                    let ops = container_ops(&planner.frames);
                    let prefix = ContainerPrefix::from_ops(&ops, opened_item);
                    let window = StrippedLines::new(lines, pos, &prefix)
                        .with_hugo_lookahead(&hugo_lookahead);
                    if let Some(block) = hugo::prepare(&window, true, Some(heading)) {
                        pos += block.line_count;
                        planner.events.push(Event::HugoAtx(block, level));
                        continue;
                    }
                }
                if options.extensions.tex_math_jupyter {
                    let ops = container_ops(&planner.frames);
                    let prefix = ContainerPrefix::from_ops(&ops, opened_item);
                    let window = StrippedLines::new(lines, pos, &prefix)
                        .with_dispatch_tail(heading, "")
                        .with_jupyter_lookahead(jupyter_lines);
                    let buffered_list_item =
                        opened_item && matches!(planner.frames.last(), Some(Frame::Item { .. }));
                    if let Some((math, consumed)) =
                        prepare_jupyter_heading(&window, buffered_list_item)
                    {
                        planner.events.push(Event::BufferedAtx(math, level));
                        pos += consumed;
                        continue;
                    }
                }
                if let Some((heading, consumed)) =
                    prepare_heading_inlines(&planner, pos, heading, level, opened_item)
                {
                    planner.events.push(Event::BufferedAtx(heading, level));
                    pos += consumed;
                    continue;
                }
                planner.events.push(Event::Atx(heading, level));
            }
        } else if !planner.paragraph.is_empty()
            && !standalone_display
            && !(options.extensions.tex_math_gfm && planner.math.closed_display)
            && (commonmark
                || ((list_columns == 0 || pandoc_list_setext_indent(line, list_columns))
                    && !has_quote_tab_indent(line, remaining)
                    && (!matches!(planner.frames.last(), Some(Frame::Quote(_)))
                        || indented_quote_tail.is_none_or(|tail| {
                            vitepress::frame_indent(tail, &line[..line.len() - tail.len()]).0 == 0
                        }))))
            && try_parse_setext_heading(&["text\n", remaining], 0).is_some()
            && (!commonmark || {
                let (columns, bytes) = leading_indent(remaining);
                if remaining[..bytes].contains('\t') {
                    commonmark_list_indent(line, list_frame_start, list_columns) < 4
                } else {
                    columns < 4
                }
            })
            && (commonmark
                || !matches!(planner.frames.last(), Some(Frame::Definition { .. }))
                || leading_indent(count_blockquote_markers(line).1).0 < list_columns + 4)
            && !(options.extensions.mmd_link_attributes
                && matches!(planner.frames.last(), Some(Frame::Quote(_)))
                && count_blockquote_markers(line).1.starts_with('\t'))
            && (!vitepress_flavor || {
                let (depth, tail) = count_blockquote_markers(line);
                depth
                    == planner
                        .frames
                        .iter()
                        .filter(|frame| matches!(frame, Frame::Quote(_)))
                        .count()
                    && tail.trim_start_matches([' ', '\t']).starts_with(['=', '-'])
                    && ContainerPrefix::strip_required_ops(line, &container_ops(&planner.frames))
                        .is_some_and(|tail| {
                            vitepress::frame_indent(tail, &line[..line.len() - tail.len()]).0 < 4
                        })
            })
            && (commonmark || lazy_list_setext || planner.paragraph.text().lines().count() == 1)
            && !planner.paragraph.text().trim().is_empty()
        {
            let mut buffer = std::mem::take(&mut planner.paragraph);
            let underline = if commonmark
                && planner.math.lines > 1
                && planner.math.holds(remaining, options)
                && matches!(planner.frames.last(), Some(Frame::Quote(_)))
            {
                buffer = buffer.into_raw();
                prefixes.clear();
                line
            } else if after_held_math
                || !commonmark
                    && matches!(planner.frames.last(), Some(Frame::Item { .. }))
                    && matches!(planner.events.last(), Some(Event::Setext(..)))
            {
                remaining
            } else {
                restore_trailing_indent(line, remaining, &mut prefixes)
            };
            planner.math.clear();
            planner.jupyter_math = None;
            if vitepress_flavor
                && (buffer.text().lines().count() > 1
                    || matches!(planner.frames.last(), Some(Frame::VitePress { .. })))
            {
                let prefix = ContainerPrefix::from_ops(&container_ops(&planner.frames), false);
                planner.events.push(Event::HeldSetext(buffer, pos, prefix));
            } else {
                planner
                    .events
                    .push(Event::Setext(buffer, prefixes, underline));
            }
        } else if !definition_opener
            && (!commonmark || commonmark_list_indent(line, list_frame_start, list_columns) < 4)
            && try_parse_horizontal_rule(remaining).is_some()
            // Removing a reference definition can leave an underline as
            // paragraph text. VitePress consumes definitions as standalone blocks.
            && !(commonmark
                && !vitepress_flavor
                && matches!(planner.events.last(), Some(Event::Reference(..)))
                && try_parse_setext_heading(&["text\n", remaining], 0).is_some())
        {
            if !commonmark && !opened_item && !opened_body && !planner.paragraph.is_empty() {
                if prefixes.len() > 1
                    && prefixes
                        .iter()
                        .all(|prefix| matches!(prefix, Prefix::Indent(_)))
                {
                    let unstripped = restore_trailing_indent(line, remaining, &mut prefixes);
                    prefixes.push(Prefix::Indent(
                        &unstripped[..unstripped.len() - remaining.len()],
                    ));
                }
                planner.push_text(remaining, prefixes);
                pos += 1;
                continue;
            }
            let mut rule_prefix = "";
            let rule = if commonmark {
                planner.interrupt_commonmark(line, remaining, prefixes)
            } else {
                planner.flush();
                if matches!(planner.frames.last(), Some(Frame::Item { .. })) {
                    let rule = restore_trailing_indent(line, remaining, &mut prefixes);
                    planner.push_block_prefixes(prefixes);
                    rule
                } else if after_line_or_tex_block
                    && matches!(
                        planner.frames.as_slice(),
                        [.., Frame::Item { .. }, Frame::Div { .. }]
                    )
                {
                    let unstripped = restore_trailing_indent(line, remaining, &mut prefixes);
                    rule_prefix = &unstripped[..unstripped.len() - remaining.len()];
                    planner.push_block_prefixes(prefixes);
                    remaining
                } else {
                    planner.structural_prefixes(prefixes);
                    remaining
                }
            };
            planner.advance_vitepress_preamble(lines, pos, pos + 1);
            planner.events.push(Event::Rule(rule, rule_prefix));
        } else if !commonmark
            && !note_opener
            && !definition_opener
            && options.extensions.reference_links
            && planner.paragraph.is_empty()
            && matches!(planner.frames.last(), Some(Frame::Item { .. }))
            && remaining.trim_start().starts_with('[')
            && !remaining.trim_start().starts_with("[^")
            && let Some(next) = next_line
            && let ops = container_ops(&planner.frames)
            && let Some((&StripOp::ListAdvance(_), parent_ops)) = ops.split_last()
            && ContainerPrefix::strip_required_ops(next, &ops).is_none()
            && let Some(underline) = ContainerPrefix::strip_required_ops(next, parent_ops)
            && !underline.starts_with([' ', '\t'])
            && !matches!(
                planner.frames.as_slice(),
                [.., Frame::List { marker: first, indent }, Frame::Item { .. }]
                    if pandoc_list_continues(PrefixCursor::new(underline), first, *indent, options)
            )
            && try_parse_setext_heading(&[remaining, underline], 0).is_some()
        {
            planner.structural_prefixes(prefixes);
            let mut text = InlineContent::default();
            text.push_text(remaining);
            planner.events.push(Event::HeldSetext(
                text,
                pos + 1,
                ContainerPrefix::from_ops(parent_ops, false),
            ));
            pos += 2;
            continue;
        } else if !note_opener
            && !definition_opener
            && options.extensions.reference_links
            && planner.paragraph.is_empty()
            && remaining.trim_start().starts_with('[')
            && (commonmark
                || !matches!(
                    planner.frames.last(),
                    Some(Frame::Quote(_) | Frame::Item { .. })
                )
                || next_line.is_none_or(|next| {
                    ContainerPrefix::strip_required_ops(next, &container_ops(&planner.frames))
                        .is_none_or(|underline| {
                            let prefix = &next[..next.len() - underline.len()];
                            has_quote_tab_indent(next, underline)
                                || (prefix.ends_with("> ")
                                    && underline.starts_with('\t')
                                    && vitepress::frame_indent(underline, prefix).0 > 0)
                                || (list_columns > 0
                                    && !pandoc_list_setext_indent(next, list_columns))
                                || try_parse_setext_heading(&[remaining, underline], 0).is_none()
                        })
                }))
            && !reference_indented
            && let Some(reference) = lazy_reference.or_else(|| {
                plan_reference(
                    reference_content,
                    &lines[pos + 1..],
                    &planner.frames,
                    options,
                )
            })
        {
            let indent_start = prefixes
                .iter()
                .rposition(|prefix| matches!(prefix, Prefix::Quote(..)))
                .map_or(0, |i| i + 1);
            let mut indent = prefixes.split_off(indent_start);
            planner.structural_prefixes(prefixes);
            if matches!(planner.frames.last(), Some(Frame::Item { .. }))
                || reference_content != remaining
            {
                planner.structural_prefixes(std::mem::take(&mut indent));
            }
            if reference_content != remaining {
                planner.events.push(Event::Whitespace(
                    &remaining[..remaining.len() - reference_content.len()],
                ));
            }
            let end = pos + reference.consumed_lines;
            planner.advance_vitepress_preamble(lines, pos, end);
            planner.events.push(Event::Reference(indent, reference));
            pos = end;
            continue;
        } else if commonmark
            && options.extensions.raw_html
            && let Some(kind) = try_parse_html_block_start(
                commonmark_quote_fence_padding(line, remaining, false), true,
            ).or_else(|| {
                let (columns, bytes) = leading_indent(line);
                let quote_tab = remaining.starts_with('\t')
                    && (prefixes.iter().any(|part| matches!(part, Prefix::Quote(..)))
                        || (matches!(planner.frames.last(), Some(Frame::Quote(_)))
                            && line[..line.len() - remaining.len()].ends_with('>')))
                    && (if list_columns > 0 {
                        commonmark_list_indent(line, list_frame_start, list_columns)
                    } else {
                        vitepress::frame_indent(remaining, &line[..line.len() - remaining.len()]).0
                    }) < 4;
                if quote_tab {
                    return try_parse_html_block_start(
                        remaining.trim_start_matches([' ', '\t']),
                        true,
                    );
                }
                (list_columns > 0
                    && columns >= list_columns
                    && columns - list_columns < 4
                    && prefixes
                        .iter()
                        .all(|part| matches!(part, Prefix::Indent(_)))
                    && remaining.starts_with('\t'))
                .then(|| try_parse_html_block_start(&line[bytes..], true))
                .flatten()
            })
            // References are removed from the paragraph after block recognition.
            && (!matches!(kind, HtmlBlockType::Type7)
                || (planner.paragraph.is_empty()
                    && !matches!(planner.events.last(), Some(Event::Reference(..)))))
        {
            let ops = container_ops(&planner.frames);
            let mut prefix = ContainerPrefix::from_ops(&ops, false);
            prefix.allow_tabbed_quote_indent = true;
            let first = if definition_opener {
                // Only single-line HTML blocks start on a definition marker
                // line. A multiline opener remains part of the definition's
                // inline content.
                if !is_closing_marker(remaining, &kind)
                    && lines.get(pos + 1).is_some_and(|next| {
                        !ends_at_blank_line(&kind) || !is_blank_line(prefix.strip(next))
                    })
                {
                    planner.push_text(remaining, prefixes);
                    pos += 1;
                    continue;
                }
                Some(planner.interrupt_commonmark(line, remaining, prefixes))
            } else if matches!(planner.frames.last(), Some(Frame::Definition { .. })) {
                while matches!(prefixes.last(), Some(Prefix::Indent(_))) {
                    prefixes.pop();
                }
                planner.interrupt_commonmark(line, remaining, prefixes);
                None
            } else if !opened_item
                && planner.paragraph.is_empty()
                && matches!(planner.frames.last(), Some(Frame::Item { .. }))
                && (vitepress_flavor
                    || prefixes
                        .iter()
                        .any(|prefix| matches!(prefix, Prefix::Quote(..))))
            {
                let first = restore_trailing_indent(line, remaining, &mut prefixes);
                for part in prefixes {
                    let event = match part {
                        Prefix::Quote(indent, padding) => Event::QuoteLinePrefix(indent, padding),
                        Prefix::Indent(indent) => Event::LinePrefix(indent),
                    };
                    planner.events.push(event);
                }
                Some(first)
            } else {
                Some(planner.interrupt_commonmark(line, remaining, prefixes))
            };
            let first = first.map(|first| {
                let content = commonmark_quote_fence_padding(line, first, false);
                if content != first {
                    planner.events.push(Event::LinePrefix(&first[..1]));
                }
                content
            });
            let closer = planner.myst_closer();
            let block =
                prepare_commonmark_html_block(lines, pos, &kind, &prefix, first, closer.as_ref());
            planner.advance_vitepress_preamble(lines, pos, block.end);
            pos = block.end;
            planner.events.push(Event::Html(block));
            continue;
        } else if !opener_as_text
            && options.extensions.raw_tex
            && remaining.trim_start().starts_with('\\')
            && !note_opener
            && !definition_opener
            && (!opened_item || matches!(planner.frames.last(), Some(Frame::Quote(_))))
            && let Some((end, prefix, mut first)) = {
                let after_blank = planner.paragraph.is_empty()
                    && (continues_item_html || can_start_body_block(&planner.frames, lines, pos));
                let ops = container_ops(&planner.frames);
                let mut prefix =
                    block_prefix(&ops, &planner.frames, false, outer_div_indent, options);
                if lazy_tex_environment && matches!(planner.frames.last(), Some(Frame::Footnote)) {
                    prefix = prefix.with_note_boundary(Some(ops.len() - 1));
                }
                let window = StrippedLines::new(lines, pos, &prefix);
                let list_body = matches!(ops.last(), Some(StripOp::ListAdvance(_)));
                let indent = trailing_prefix_indent(line, remaining, &prefixes);
                let first = if continues_item_html || list_body || lazy_tex_environment {
                    Some((remaining, indent))
                } else {
                    (opened_item
                        || opened_body
                        || raw_blocks::raw_tex_first(&window).len()
                            != remaining.len() + indent.len())
                    .then_some((remaining, ""))
                };
                let window = match first {
                    Some((tail, indent)) if continues_item_html => {
                        window.with_dispatch_override(tail, indent)
                    }
                    Some((tail, indent)) => window.with_dispatch_tail(tail, indent),
                    None => window,
                };
                if let Some(env) = raw_blocks::raw_tex_environment(remaining) {
                    Some((
                        raw_blocks::raw_tex_environment_end(&window, env),
                        prefix,
                        first,
                    ))
                } else if after_blank && raw_blocks::can_start_raw_command(remaining) {
                    Some((raw_blocks::raw_tex_commands_end(&window), prefix, first))
                } else {
                    None
                }
            }
        {
            // Keep any columns past the quote's padding in the TeX payload.
            if prefixes.is_empty()
                && let Some(Event::Whitespace(tab)) = planner.events.last()
                && *tab == "\t"
                && tab.as_ptr().wrapping_add(1) == remaining.as_ptr()
                && has_quote_tab_indent(line, &line[line.len() - remaining.len() - 1..])
            {
                planner.events.pop();
                first = Some((&line[line.len() - remaining.len() - 1..], ""));
            }
            if first.is_none_or(|(_, indent)| !indent.is_empty()) {
                while matches!(prefixes.last(), Some(Prefix::Indent(_))) {
                    prefixes.pop();
                }
            }
            if !planner.paragraph.is_empty() && planner.paragraph_kind == K::PARAGRAPH {
                planner.push_text("", std::mem::take(&mut prefixes));
            }
            planner.flush();
            planner.push_block_prefixes(prefixes);
            after_item_html = continues_item_html;
            planner
                .events
                .push(Event::RawTex(pos..end, prefix, first, continues_item_html));
            pos = end;
            continue;
        } else if !opener_as_text
            && options.extensions.line_blocks
            && !note_opener
            && !definition_opener
            && planner.paragraph.is_empty()
            && (commonmark || !has_quote_tab_indent(line, remaining))
            && try_parse_line_block_start(remaining).is_some()
            && !(!commonmark
                && matches!(
                    planner.frames.as_slice(),
                    [.., Frame::Item { .. }, Frame::Div { .. }]
                )
                && next_line.is_some_and(|next| {
                    let ops = container_ops(&planner.frames);
                    ContainerPrefix::strip_required_ops(next, &ops).is_none()
                        && try_parse_setext_heading(&[remaining, next], 0).is_some()
                }))
            && (opened_item || list_columns == 0 || remaining.starts_with('|'))
            && (remaining.starts_with('|')
                || !matches!(planner.events.last(), Some(Event::LineBlock(..))))
            && (opened_item
                || after_html
                || after_line_or_tex_block
                || (!commonmark
                    && matches!(planner.frames.last(), Some(Frame::Item { .. }))
                    && matches!(planner.events.last(), Some(Event::Rule(..))))
                || matches!(
                    planner.events.as_slice(),
                    [.., Event::FootnoteMarker(..), Event::Newline(_)]
                )
                || can_start_body_block(&planner.frames, lines, pos))
        {
            let ops = container_ops(&planner.frames);
            let mut prefix = block_prefix(
                &ops,
                &planner.frames,
                opened_item,
                outer_div_indent,
                options,
            );
            prefix.lazy_blockquote_gobble = !commonmark;
            let indent = trailing_prefix_indent(line, remaining, &prefixes);
            let window =
                StrippedLines::new(lines, pos, &prefix).with_dispatch_tail(remaining, indent);
            let block = PreparedLineBlock::new(&window);
            while matches!(prefixes.last(), Some(Prefix::Indent(_))) {
                prefixes.pop();
            }
            planner.push_block_prefixes(prefixes);
            after_item_html = continues_item_html;
            let end = block.end(pos);
            planner
                .events
                .push(Event::LineBlock(pos, prefix, block, remaining, indent));
            pos = end;
            continue;
        } else {
            let after_item_heading = !commonmark
                && matches!(planner.frames.last(), Some(Frame::Item { .. }))
                && matches!(
                    planner.events.as_slice(),
                    [.., Event::Item(..), Event::Atx(..) | Event::BufferedAtx(..)]
                );
            let after_definition_separator = planner.paragraph.is_empty()
                && matches!(planner.frames.last(), Some(Frame::Definition { .. }))
                && matches!(planner.events.last(), Some(Event::Blank(_)))
                && try_parse_setext_heading(&["text\n", remaining], 0).is_some();
            if (!continues_item_html || try_parse_definition_marker(remaining).is_some())
                && (after_item_heading
                    || planner.paragraph.is_empty()
                        && !vitepress_flavor
                        && ((commonmark
                            && !matches!(
                                planner.frames.last(),
                                Some(Frame::Footnote | Frame::Definition { .. })
                            ))
                            || matches!(planner.frames.last(), Some(Frame::Item { .. }))))
                && prefixes
                    .iter()
                    .all(|prefix| matches!(prefix, Prefix::Indent(_)))
            {
                let bytes = prefixes
                    .iter()
                    .map(|prefix| match prefix {
                        Prefix::Indent(indent) => indent.len(),
                        Prefix::Quote(..) => 0,
                    })
                    .sum::<usize>();
                remaining = &line[line.len() - remaining.len() - bytes..];
                prefixes.clear();
            } else if !continues_item_html
                && (!vitepress_flavor
                    || prefixes
                        .iter()
                        .any(|prefix| matches!(prefix, Prefix::Quote(..))))
                && matches!(planner.frames.last(), Some(Frame::Item { .. }))
                && matches!(prefixes.last(), Some(Prefix::Indent(_)))
                && (planner.paragraph.is_empty()
                    || !commonmark
                        && matches!(
                            planner.frames.as_slice(),
                            [outer @ .., Frame::Quote(_), Frame::List { .. }, Frame::Item { .. }]
                                if outer.iter().any(|frame| matches!(frame, Frame::Item { .. }))
                        )
                        // Keep the list padding outside multi-line TeX
                        // arguments in the inline paragraph.
                        && !(options.extensions.raw_tex
                            && planner.paragraph.text().lines().next().is_some_and(|first| {
                                raw_blocks::can_start_raw_command(first)
                                    && super::super::inlines::latex::try_parse_latex_command(first).is_none()
                            })))
                && let Some(Prefix::Indent(indent)) = prefixes.pop()
            {
                remaining = &line[line.len() - remaining.len() - indent.len()..];
            }
            if matches!(planner.div_source(), DivSource::ListItem { .. }) {
                remaining = restore_trailing_indent(line, remaining, &mut prefixes);
            }
            if matches!(
                prefixes.as_slice(),
                [Prefix::Indent(_), Prefix::Indent(_), ..]
            ) {
                let unstripped = restore_trailing_indent(line, remaining, &mut prefixes);
                prefixes.push(Prefix::Indent(
                    &unstripped[..unstripped.len() - remaining.len()],
                ));
            }
            if planner.paragraph.is_empty()
                && matches!(
                    planner.frames.last(),
                    Some(Frame::Definition { .. } | Frame::Footnote | Frame::Admonition { .. })
                )
                && let Some(index) = prefixes
                    .iter()
                    .rposition(|part| matches!(part, Prefix::Quote(..)))
                && !planner
                    .frames
                    .iter()
                    .rev()
                    .take_while(|part| body_column(part).is_none())
                    .any(|part| matches!(part, Frame::Quote(_)))
            {
                planner.structural_prefixes(prefixes.drain(..=index).collect());
            }
            if planner.paragraph.is_empty()
                && (matches!(planner.frames.last(), Some(Frame::Quote(_) | Frame::Alert))
                    || matches!(
                        (planner.frames.last(), prefixes.first()),
                        (
                            Some(
                                Frame::Div { .. }
                                    | Frame::MystDirective { .. }
                                    | Frame::VitePress { .. }
                            ),
                            Some(Prefix::Quote(..))
                        )
                    )
                    || (matches!(planner.frames.last(), Some(Frame::Div { .. }))
                        && matches!(planner.events.last(), Some(Event::OpenDiv(..)))
                        && prefixes
                            .iter()
                            .any(|prefix| matches!(prefix, Prefix::Quote(..)))))
            {
                planner.structural_prefixes(std::mem::take(&mut prefixes));
            }
            planner.push_text(remaining, prefixes);
            if after_definition_separator {
                planner.paragraph_kind = K::PARAGRAPH;
            }
        }
        pos += 1;
    }
    planner.close_to(0);
    Some((pos, planner.events))
}

pub(super) fn emit(
    builder: &mut GreenNodeBuilder<'static>,
    events: Vec<Event<'_>>,
    lines: &[&str],
    start: usize,
    diagnostics: &Diagnostics,
    options: &ParserOptions,
) {
    for event in events {
        match event {
            Event::Open(kind) => builder.start_node(kind.into()),
            Event::Close => builder.finish_node(),
            Event::QuoteMarker(indent, padding) => {
                emit_one_blockquote_marker(builder, indent, padding)
            }
            Event::QuoteLinePrefix(indent, padding) => {
                emit_one_line_prefix_marker(builder, indent, padding)
            }
            Event::Alert(header, newline, indent, marker_len) => {
                emit_alert_header(builder, header, newline, indent, marker_len);
            }
            Event::Item(line, marker, claim_task_checkbox) => {
                emit_list_item_with_checkbox(builder, line, &marker, claim_task_checkbox);
            }
            Event::Paragraph(kind, buffer, suppress_footnote_refs, markers_at_tokens) => {
                builder.start_node(kind.into());
                buffer.emit(builder, options, suppress_footnote_refs, markers_at_tokens);
                builder.finish_node();
            }
            Event::Term(line) => emit_term(builder, line, None, options),
            Event::DefinitionMarker(indent, marker, padding) => {
                emit_definition_marker(builder, marker, indent);
                if !padding.is_empty() {
                    builder.token(K::WHITESPACE.into(), padding);
                }
            }
            Event::FootnoteMarker(indent, id, padding) => {
                emit_footnote_marker(builder, indent, &id, padding);
            }
            Event::Blank(line) => emit_blank(builder, line),
            Event::Newline(line) => builder.token(K::NEWLINE.into(), line),
            Event::Whitespace(indent) => builder.token(K::WHITESPACE.into(), indent),
            Event::LinePrefix(indent) => builder.token(K::LINE_PREFIX.into(), indent),
            Event::Fence(opener, fence, prefix, first, body) => {
                let window =
                    StrippedLines::new(&lines[..start + body.end], start + opener, &prefix);
                // Fences on the list marker line emit ordinary code.
                if first.is_none() && options.extensions.tex_math_gfm && is_gfm_math_fence(&fence) {
                    emit_planned_fenced_math_block(
                        builder,
                        &window,
                        &fence,
                        first,
                        &body,
                        options.dialect,
                    );
                } else {
                    let window = if let Some(first) = first {
                        window.with_dispatch_override(first, "")
                    } else {
                        window
                    };
                    emit_planned_fenced_code_block(
                        builder,
                        &window,
                        fence,
                        first,
                        diagnostics,
                        options,
                        &body,
                    );
                }
            }
            Event::PlannedFence(opener, fence, prefix, first, body, math_fence) => {
                let window =
                    StrippedLines::new(&lines[..start + body.end], start + opener, &prefix);
                let window = if let Some(first) = first {
                    window.with_dispatch_override(first, "")
                } else {
                    window
                };
                if math_fence {
                    emit_planned_fenced_math_block(
                        builder,
                        &window,
                        &fence,
                        None,
                        &body,
                        options.dialect,
                    );
                } else {
                    emit_planned_fenced_code_block(
                        builder,
                        &window,
                        fence,
                        first,
                        diagnostics,
                        options,
                        &body,
                    );
                }
            }
            Event::BodyFence(opener, fence, prefix, tail, indent, body, math_fence) => {
                let window =
                    StrippedLines::new(&lines[..start + body.end], start + opener, &prefix)
                        .with_dispatch_override(tail, indent);
                if math_fence {
                    emit_planned_fenced_math_block(
                        builder,
                        &window,
                        &fence,
                        Some(tail),
                        &body,
                        options.dialect,
                    );
                } else {
                    emit_planned_fenced_code_block(
                        builder,
                        &window,
                        fence,
                        Some(tail),
                        diagnostics,
                        options,
                        &body,
                    );
                }
            }
            Event::VitePressIndentedCode(range, prefix, tail, indent) => {
                let window = StrippedLines::new(&lines[start..], range.start, &prefix)
                    .with_dispatch_override(tail, indent);
                emit_vitepress_indented_code(builder, &window, range.end);
            }
            Event::IndentedCode(range, quotes, first) => {
                emit_planned_indented_code_block(
                    builder,
                    &lines[start + range.start..start + range.end],
                    quotes,
                    first,
                    options.dialect,
                );
            }
            Event::PlannedIndentedCode(code) => {
                builder.start_node(K::CODE_BLOCK.into());
                builder.start_node(K::CODE_CONTENT.into());
                for (prefix, body) in code {
                    if !prefix.is_empty() {
                        builder.token(K::LINE_PREFIX.into(), prefix);
                    }
                    emit_indented_code_line(builder, body);
                }
                builder.finish_node();
                builder.finish_node();
            }
            Event::OpenDiv(line, fence) => {
                builder.start_node(K::FENCED_DIV.into());
                emit_div_fence_open(builder, line, &fence);
            }
            Event::OpenAdmonition(indent, line, open) => {
                builder.start_node(K::ADMONITION.into());
                if !indent.is_empty() {
                    builder.token(K::WHITESPACE.into(), indent);
                }
                emit_admonition_marker_line(builder, line, &open);
            }
            Event::CloseDiv(line, indent) => {
                emit_div_fence_close_with_prefix(builder, line, indent);
                builder.finish_node();
            }
            Event::Atx(line, level) => emit_atx_heading(builder, line, level, options),
            Event::BufferedAtx(heading, level) => {
                heading.emit_atx_heading(builder, level, options);
            }
            Event::HugoAtx(heading, level) => heading.emit_heading(builder, level, options),
            Event::Hugo(block, true) => hugo::emit_prepared_after_marker(builder, &block),
            Event::Hugo(block, false) => hugo::emit_prepared(builder, &block),
            Event::Svelte(line, block) => block.emit(builder, line),
            Event::MystDirective(pos, first, prefix, open, directive) => directive.emit(
                builder,
                &StrippedLines::new(lines, start + pos, &prefix),
                first,
                &open,
            ),
            Event::MystClose(content, indent, fence_char) => {
                emit_directive_close(builder, content, fence_char, indent)
            }
            Event::MystLeaf(line, leaf) => leaf.emit(builder, line),
            Event::VitePressOpen(line, open) => open.emit(builder, line, options.flavor),
            Event::VitePressClose(pos, prefix) => {
                builder.start_node(K::VITEPRESS_CONTAINER_CLOSE.into());
                let window = StrippedLines::new(&lines[start..], pos, &prefix);
                let tail = window.emit_prefix_at(builder, pos);
                vitepress::emit_close(builder, tail);
                builder.finish_node();
            }
            Event::VitePressLeaf(line, prefix_bytes, leaf) => {
                leaf.emit(builder, line, prefix_bytes)
            }
            Event::AtxWithPrefix(line, level, indent) => {
                emit_atx_heading(builder, &format!("{indent}{line}"), level, options);
            }
            Event::Rule(line, prefix) => emit_horizontal_rule_with_prefix(builder, line, prefix),
            Event::Metadata(pos, close, opener, outcome) => {
                super::emit_yaml_block(
                    lines,
                    (start + pos, opener),
                    start + close,
                    builder,
                    diagnostics,
                    &outcome,
                );
            }
            Event::Setext(buffer, prefixes, underline) => {
                builder.start_node(K::HEADING.into());
                buffer.emit_setext_heading_text(builder, options);
                for prefix in prefixes {
                    match prefix {
                        Prefix::Quote(indent, padding) => {
                            emit_one_line_prefix_marker(builder, indent, padding)
                        }
                        Prefix::Indent(indent) => builder.token(K::LINE_PREFIX.into(), indent),
                    }
                }
                emit_setext_underline(builder, underline);
                builder.finish_node();
            }
            Event::HeldSetext(buffer, pos, prefix) => {
                builder.start_node(K::HEADING.into());
                buffer.emit_setext_heading_text(builder, options);
                let window = StrippedLines::new(lines, start + pos, &prefix);
                let underline = window.emit_prefix_at(builder, start + pos);
                emit_setext_underline(builder, underline);
                builder.finish_node();
            }
            Event::GridTable(pos, prefix, table, tail, indent) => {
                let window = StrippedLines::new(&lines[start..], pos, &prefix)
                    .with_dispatch_override(tail, indent);
                table.emit(builder, &window, options);
            }
            Event::DashTable(pos, prefix, table, dispatch_override) => {
                let mut window = StrippedLines::new(&lines[start..], pos, &prefix);
                if let Some((tail, indent)) = dispatch_override {
                    window = window.with_dispatch_tail(tail, indent);
                }
                table.emit(builder, &window, options);
            }
            Event::PipeTable(pos, prefix, table, inject_list_indent) => {
                let window = StrippedLines::new(&lines[start..], pos, &prefix);
                table.emit_with_row_prefix(builder, &window, options, inject_list_indent);
            }
            Event::BodyPipeTable(range, prefix, table, tail, indent) => {
                let window =
                    StrippedLines::new(&lines[start..start + range.end], range.start, &prefix)
                        .with_dispatch_override(tail, indent);
                table.emit(builder, &window, options);
            }
            Event::Reference(prefixes, reference) => {
                builder.start_node(K::REFERENCE_DEFINITION.into());
                for prefix in prefixes {
                    if let Prefix::Indent(indent) = prefix {
                        builder.token(K::WHITESPACE.into(), indent);
                    }
                }
                let mut sink = MarkerInjectingSink::new(builder, &reference.markers);
                emit_reference_definition_spans(&mut sink, &reference.source, reference.spans);
                sink.finish();
                builder.finish_node();
            }
            Event::LineBlock(pos, prefix, block, first, indent) => {
                let window = StrippedLines::new(lines, start + pos, &prefix)
                    .with_dispatch_tail(first, indent);
                block.emit(&window, builder, options);
            }
            Event::RawTex(range, prefix, first, grafted) => {
                let window = StrippedLines::new(lines, start + range.start, &prefix);
                let window = match first {
                    Some((tail, indent)) if grafted => window.with_dispatch_override(tail, indent),
                    Some((tail, indent)) => window.with_dispatch_tail(tail, indent),
                    None => window,
                };
                emit_raw_tex_block(builder, &window, start + range.end);
            }
            Event::PandocHtml(block) => block.emit(builder, options, lines[0], diagnostics),
            Event::Html(block) => block.emit(builder),
        }
    }
}
