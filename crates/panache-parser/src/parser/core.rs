//! Plan Markdown blocks, then emit the lossless CST.

mod containers;
pub(super) mod html;
mod inline;

use std::{
    borrow::Cow,
    cell::{LazyCell, RefCell},
    collections::HashSet,
    ops::Range,
    sync::Arc,
};

use rowan::GreenNodeBuilder;

use crate::options::{Dialect, Flavor, ParserOptions};
use crate::syntax::{SyntaxKind as K, SyntaxNode};

use super::SyntaxError;
use super::blocks::blockquotes::{count_blockquote_markers, try_parse_blockquote_marker};
use super::blocks::code_blocks::fence_enabled;
use super::blocks::code_blocks::{
    FenceBody, FenceInfo, emit_planned_fenced_code_block, emit_planned_fenced_math_block,
    is_gfm_math_fence, plan_fence_body, try_parse_fence_open,
};
use super::blocks::container_prefix::{ContainerPrefix, StrippedLines};
use super::blocks::fenced_divs::{DivFenceInfo, is_div_closing_fence, try_parse_div_fence_open};
use super::blocks::fenced_divs::{emit_div_fence_close_with_prefix, emit_div_fence_open};
use super::blocks::figures::paragraph_is_standalone_image;
use super::blocks::headings::{
    HeadingInlineLookahead, emit_atx_heading, emit_setext_heading_body, prepare_jupyter_heading,
    try_parse_atx_heading, try_parse_setext_heading,
};
use super::blocks::horizontal_rules::{emit_horizontal_rule, try_parse_horizontal_rule};
use super::blocks::html_blocks::{
    HtmlBlockContext, HtmlBlockType, ListItemHtmlCloser, PreparedCommonMarkHtml, SoftbreakFusion,
    html_block_cannot_interrupt, prepare_commonmark_html_block, try_parse_html_block_start,
};
use super::blocks::hugo::{self, PreparedShortcode};
use super::blocks::indented_code::{
    emit_planned_indented_code_block, emit_vitepress_indented_code, vitepress_indented_code_end,
};
use super::blocks::line_blocks::{PreparedLineBlock, is_bare_marker, try_parse_line_block_start};
use super::blocks::lists::{ListMarker, OpenListHint, try_parse_list_marker};
use super::blocks::metadata::{
    YamlContentOutcome, collect_yaml_content, emit_mmd_title_block, emit_pandoc_title_block,
    emit_yaml_block, find_yaml_block_closing_pos, is_metadata_open_delim, mmd_title_block_end,
    pandoc_title_block_end, prepare_yaml_content,
};
use super::blocks::myst_directives::try_parse_directive_open;
use super::blocks::myst_targets::Leaf as MystLeaf;
use super::blocks::paragraphs::{
    JupyterMathLookahead, update_display_math_state, update_inline_math_environments,
};
use super::blocks::raw_blocks::{self, emit_raw_tex_block};
use super::blocks::reference_links::emit_reference_definition_lines;
use super::blocks::reference_links::{
    ReferenceSpans, line_is_mmd_link_attribute_continuation, reference_definition_spans,
};
use super::blocks::svelte::SvelteBlockInfo;
use super::blocks::tables::{
    DashTableKind, PreparedDashTable, PreparedGridTable, PreparedPipeTable, is_table_caption_start,
    prepare_dash_table_at, prepare_grid_table, prepare_pipe_table,
};
use super::blocks::vitepress_containers::{Leaf as VitePressLeaf, OpenContainer};
use super::diagnostics::Diagnostics;
use super::inlines::code_spans::{bare_backtick_run, bare_backticks_close_code_span};
use super::inlines::inline_html::parse_close_tag;
use super::inlines::math::try_parse_display_math;
use super::inlines::refdef_map::{RefdefMap, normalize_label};
use super::utils::container_stack::{OpenDisplayMath, leading_indent};
use super::utils::helpers::{is_blank_line, split_lines_inclusive, trim_end_newlines};
use super::utils::inline_emission::emit_inlines;
use super::utils::text_buffer::ParagraphBuffer;

/// Whether a parse covers a whole document or a fragment lifted out of one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ParseOrigin {
    #[default]
    Document,
    Fragment,
}

/// A Markdown document or a fragment with its enclosing parse options.
pub struct Parser<'a> {
    input: &'a str,
    options: &'a ParserOptions,
    origin: ParseOrigin,
}

impl<'a> Parser<'a> {
    pub fn new(input: &'a str, options: &'a ParserOptions) -> Self {
        Self {
            input,
            options,
            origin: ParseOrigin::Document,
        }
    }

    /// Parse a slice that does not begin at the document's byte zero.
    pub fn new_fragment(input: &'a str, options: &'a ParserOptions) -> Self {
        Self {
            input,
            options,
            origin: ParseOrigin::Fragment,
        }
    }

    pub fn parse(self) -> SyntaxNode {
        self.parse_with_errors().0
    }

    /// Parse the CST and return host-ranged embedded-language errors.
    pub fn parse_with_errors(self) -> (SyntaxNode, Vec<SyntaxError>) {
        parse_with_origin(self.input, self.options, self.origin)
    }
}

pub(super) fn parse_with_origin(
    input: &str,
    options: &ParserOptions,
    origin: ParseOrigin,
) -> (SyntaxNode, Vec<SyntaxError>) {
    let (tree, errors, _) = parse_at(
        input,
        options,
        origin,
        html::ContinuationProbe::Anywhere,
        None,
    );
    (tree, errors)
}

enum Block<'a> {
    Blank(usize),
    Paragraph(Range<usize>, K),
    Atx(usize, usize),
    BufferedAtx(ParagraphBuffer, usize),
    HugoAtx(PreparedShortcode, usize),
    Setext(Range<usize>, usize),
    Rule(usize),
    Reference(Range<usize>, ReferenceSpans),
    GridTable(usize, PreparedGridTable),
    DashTable(usize, PreparedDashTable),
    PipeTable(usize, PreparedPipeTable),
    Containers(usize, Vec<containers::Event<'a>>),
    IndentedCode(Range<usize>),
    Html(PreparedCommonMarkHtml<'a>),
    PandocHtml(html::PreparedHtml<'a>),
    HtmlClose(usize),
    Code(usize, FenceInfo, FenceBody),
    Metadata(usize, usize, YamlContentOutcome),
    TomlMetadata(Range<usize>),
    Hugo(PreparedShortcode),
    Svelte(usize, SvelteBlockInfo),
    MystLeaf(usize, MystLeaf),
    VitePressLeaf(usize, VitePressLeaf),
    PandocTitle(usize),
    MmdTitle(usize),
    Lines(usize, PreparedLineBlock),
    RawTex(Range<usize>),
    OpenDiv(usize, DivFenceInfo),
    CloseDiv(Option<usize>),
}

fn is_quote_prose(text: &str, options: &ParserOptions, paragraph_open: bool) -> bool {
    let (columns, indent) = leading_indent(text);
    let content = &text[indent..];
    if options.dialect == Dialect::CommonMark {
        return columns < 4
            && !(options.extensions.vitepress_containers && OpenContainer::parse(text).is_some())
            && !(options.flavor == Flavor::VitePress
                && VitePressLeaf::detect(text, "", false).is_some())
            && try_parse_directive_open(text, &options.extensions).is_none()
            && !content.starts_with('>')
            && try_parse_atx_heading(text).is_none()
            && try_parse_horizontal_rule(text).is_none()
            && !try_parse_fence_open(text, options.dialect)
                .is_some_and(|fence| fence_enabled(&fence, options))
            && (!options.extensions.raw_html
                || try_parse_html_block_start(text, true)
                    .is_none_or(|kind| matches!(kind, HtmlBlockType::Type7)))
            && try_parse_list_marker(text, options, OpenListHint::None).is_none()
            && (paragraph_open
                || !(options.extensions.reference_links
                    && content.starts_with('[')
                    && reference_definition_spans(text, true, options).is_some()));
    }
    columns < 4
        && !content.starts_with(['>', ':'])
        && try_parse_atx_heading(text).is_none()
        && try_parse_horizontal_rule(text).is_none()
        && !try_parse_fence_open(text, options.dialect)
            .is_some_and(|fence| fence_enabled(&fence, options))
        && (!options.extensions.raw_html || html::detect(text, !paragraph_open).is_none())
        && try_parse_list_marker(text, options, OpenListHint::None).is_none()
        && (paragraph_open || !(content.starts_with('[') && content.contains("]:")))
}

// These lines can start either a block or a Setext heading in Pandoc.
fn pandoc_setext_block_candidate(
    line: &str,
    options: &ParserOptions,
    has_later_html_close: impl FnOnce(&str) -> bool,
) -> bool {
    let (columns, indent) = leading_indent(line);
    if columns >= 4 {
        return false;
    }
    match line.as_bytes().get(indent) {
        Some(b'<') if options.extensions.raw_html => {
            let closer = match try_parse_html_block_start(line, false) {
                Some(HtmlBlockType::Comment) => "-->",
                Some(HtmlBlockType::ProcessingInstruction) => ">",
                Some(
                    kind @ HtmlBlockType::BlockTag {
                        is_closing: true, ..
                    },
                ) if html_block_cannot_interrupt(&kind, line, true) => {
                    return true;
                }
                _ => return false,
            };
            // A complete multiline tag owns its interior, including any
            // line that looks like an underline.
            line.contains(closer) || !has_later_html_close(closer)
        }
        Some(b'\\') if options.extensions.raw_tex => raw_blocks::can_start_raw_command(line),
        Some(b'|') if options.extensions.line_blocks => try_parse_line_block_start(line).is_some(),
        _ => false,
    }
}

fn root_setext_heading(lines: &[&str], pos: usize) -> bool {
    lines
        .get(pos + 1)
        .is_some_and(|line| leading_indent(line).0 < 4)
        && try_parse_setext_heading(lines, pos).is_some()
}

fn pandoc_indented_setext_heading(text: &str, underline: &str, options: &ParserOptions) -> bool {
    let text = text.trim_start_matches([' ', '\t']);
    !underline.starts_with([' ', '\t'])
        && try_parse_setext_heading(&[text, underline], 0).is_some()
        && (!options.extensions.raw_html
            || try_parse_html_block_start(text, false)
                .is_none_or(|kind| html_block_cannot_interrupt(&kind, text, true)))
}

fn pandoc_ordered_setext(line: &str, underline: &str) -> bool {
    // Whitespace before the underline belongs to the potential list item.
    underline.starts_with(['=', '-']) && try_parse_setext_heading(&[line, underline], 0).is_some()
}

fn source_span<'a>(input: &'a str, lines: &[&str], range: Range<usize>) -> &'a str {
    let first = lines[range.start].as_ptr() as usize - input.as_ptr() as usize;
    let last = lines[range.end - 1];
    let end = last.as_ptr() as usize - input.as_ptr() as usize + last.len();
    &input[first..end]
}

#[derive(Default)]
struct ParagraphMath {
    display: Option<OpenDisplayMath>,
    environments: Vec<String>,
    jupyter_end: Option<usize>,
    lines: usize,
    closed_display: bool,
}

impl ParagraphMath {
    fn update(&mut self, line: &str, options: &ParserOptions, paragraph: bool) {
        self.lines += 1;
        let line = trim_end_newlines(line);
        let had_display = self.display.is_some();
        update_display_math_state(line, &mut self.display, options);
        self.closed_display = had_display && self.display.is_none();
        if paragraph && options.extensions.raw_tex && !options.extensions.tex_math_jupyter {
            update_inline_math_environments(line, &mut self.environments);
        }
    }

    fn clear(&mut self) {
        self.display = None;
        self.environments.clear();
        self.jupyter_end = None;
        self.lines = 0;
        self.closed_display = false;
    }

    fn jupyter_continues(
        &mut self,
        pos: usize,
        content: &str,
        closing_line: impl FnOnce() -> Option<usize>,
    ) -> bool {
        if is_blank_line(content) {
            self.clear();
            return false;
        }
        if self.jupyter_end.is_none_or(|end| end < pos) {
            self.jupyter_end = closing_line();
        }
        if self.jupyter_end.is_none() {
            self.clear();
        }
        self.jupyter_end.is_some()
    }

    fn holds(&self, content: &str, options: &ParserOptions) -> bool {
        !options.extensions.tex_math_jupyter
            && (!self.environments.is_empty() || self.display.is_some() && !is_blank_line(content))
    }

    fn ends_standalone_gfm_display<'a>(
        &self,
        options: &ParserOptions,
        text: impl FnOnce() -> &'a str,
    ) -> bool {
        if !options.extensions.tex_math_gfm
            || !options.extensions.tex_math_dollars
            || (!self.closed_display && self.lines != 1)
        {
            return false;
        }
        let text = text().trim();
        try_parse_display_math(text).is_some_and(|(len, _)| len == text.len())
    }
}

/// A bare run can close a code span in an open Pandoc paragraph. Only
/// inspect the buffered text when the current line could supply a closer.
fn closes_inline_code<'a>(
    line: &str,
    options: &ParserOptions,
    paragraph: impl FnOnce() -> &'a str,
) -> bool {
    bare_backtick_run(line)
        .is_some_and(|length| bare_backticks_close_code_span(paragraph(), length, options))
}

fn push_paragraph(blocks: &mut Vec<Block<'_>>, pos: usize) {
    if let Some(Block::Paragraph(range, _)) = blocks.last_mut() {
        range.end = pos + 1;
    } else {
        blocks.push(Block::Paragraph(pos..pos + 1, K::PARAGRAPH));
    }
}

fn plan<'a>(
    input: &str,
    lines: &'a [&'a str],
    options: &ParserOptions,
    origin: ParseOrigin,
    html_probe: html::ContinuationProbe,
    list_item_html_closer: Option<ListItemHtmlCloser>,
    jupyter_lines: &RefCell<super::blocks::jupyter::LookaheadCache>,
) -> Vec<Block<'a>> {
    let prefix = ContainerPrefix::from_ops(&[], false);
    let hugo_lookahead = RefCell::default();
    let heading_inlines = HeadingInlineLookahead::default();
    let last_comment_close = LazyCell::new(|| lines.iter().rposition(|line| line.contains("-->")));
    let last_pi_close = LazyCell::new(|| lines.iter().rposition(|line| line.contains('>')));
    let mut blocks = Vec::new();
    let mut divs = Vec::new();
    let mut math = ParagraphMath::default();
    let mut fence_lookahead = containers::FenceLookahead::default();
    let mut display_closers = containers::DisplayMathClosers::default();
    let mut jupyter_math = None::<JupyterMathLookahead>;
    let mut pos = 0;
    let commonmark = options.dialect == Dialect::CommonMark;
    let html_closer_line = list_item_html_closer.map(|closer| closer.line);
    let table_run_end = list_item_html_closer
        .filter(|closer| !closer.supplies_blank)
        .map(|closer| (closer.line, false));
    while let Some(&line) = lines.get(pos) {
        let standalone_display = matches!(blocks.last(), Some(Block::Paragraph(range, _))
            if math.ends_standalone_gfm_display(options, || source_span(input, lines, range.clone())));
        let after_display =
            standalone_display && try_parse_setext_heading(&["text\n", line], 0).is_none();
        let paragraph = !after_display && matches!(blocks.last(), Some(Block::Paragraph(..)));
        let fresh = !paragraph;
        // CommonMark removes reference definitions from the open paragraph.
        let after_reference = commonmark && matches!(blocks.last(), Some(Block::Reference(..)));
        if fresh {
            math.clear();
            jupyter_math = None;
        }
        let at_start = pos == 0 && origin == ParseOrigin::Document;
        let (indent, indent_bytes) = leading_indent(line);
        let content = &line[indent_bytes..];
        let marker = content.as_bytes().first().copied();
        let div_prefix = divs
            .last()
            .map(|&indent| prefix.clone().with_div_closer_boundary(Some(indent), true));
        let table_prefix = div_prefix.as_ref().unwrap_or(&prefix);
        let after_code_block = match blocks.last() {
            Some(Block::IndentedCode(_)) => true,
            Some(Block::Code(_, _, body)) => body.closed(),
            _ => false,
        };
        let table_window = |pos| {
            StrippedLines::new(lines, pos, table_prefix).with_preceding_code_block(after_code_block)
        };
        let dash_candidate = |pos: usize| {
            (content.starts_with('-')
                || lines
                    .get(pos + 1)
                    .is_some_and(|next| next.trim_start().starts_with('-'))
                || (options.extensions.table_captions && is_table_caption_start(line)))
                && !try_parse_blockquote_marker(line)
                    .is_some_and(|(_, tail)| is_blank_line(&line[tail..]))
                && (!options.extensions.raw_html
                    || marker != Some(b'<')
                    || try_parse_html_block_start(line, commonmark).is_none())
                // Pandoc can use a bare ordered marker as a table header.
                && (indent >= 4
                    || try_parse_list_marker(line, options, OpenListHint::None).is_none_or(
                        |list| {
                            !commonmark
                                && matches!(list.marker, ListMarker::Ordered(_))
                                && is_blank_line(&content[list.marker_len..])
                        },
                    ))
        };

        let jupyter_continuation = if matches!(math.display, Some(OpenDisplayMath::Jupyter))
            && let Some(Block::Paragraph(range, _)) = blocks.last()
        {
            math.jupyter_continues(pos, line, || {
                if jupyter_math
                    .as_ref()
                    .is_none_or(|lookahead| !lookahead.contains(pos, &prefix))
                {
                    jupyter_math = Some(JupyterMathLookahead::new(
                        source_span(input, lines, range.clone()).to_string(),
                        pos,
                        &prefix,
                        lines[pos..].iter().copied(),
                    ));
                }
                jupyter_math.as_mut()?.closing_line(pos)
            })
        } else {
            false
        };

        if html_closer_line == Some(pos) {
            // A closer indented relative to the list item's content terminates
            // adjacent prose as Plain, just like an inline closing tag.
            if indent > 0
                && let Some(Block::Paragraph(_, kind)) = blocks.last_mut()
            {
                *kind = K::PLAIN;
            }
            blocks.push(Block::HtmlClose(pos));
            break;
        }
        if jupyter_continuation
            || math.holds(line, options)
                && !(matches!(blocks.last(), Some(Block::Paragraph(range, _)) if commonmark || range.len() == 1)
                    && root_setext_heading(lines, pos - 1))
                && (marker != Some(b'>') || options.extensions.blank_before_blockquote)
        {
            push_paragraph(&mut blocks, pos);
            math.update(line, options, true);
        } else if is_blank_line(line) {
            blocks.push(Block::Blank(pos));
        } else if at_start
            && options.extensions.pandoc_title_block
            && let Some(end) = pandoc_title_block_end(lines)
        {
            blocks.push(Block::PandocTitle(end));
            pos = end;
            continue;
        } else if at_start
            && options.extensions.mmd_title_block
            && let Some(end) = mmd_title_block_end(lines)
        {
            blocks.push(Block::MmdTitle(end));
            pos = end;
            continue;
        } else if options.extensions.yaml_metadata_block
            && is_metadata_open_delim(line)
            && (at_start || (!commonmark && fresh))
            && let Some(close) =
                find_yaml_block_closing_pos(lines, pos, at_start, |i| Some(lines[i]))
            && let Some(outcome) =
                prepare_yaml_content(&collect_yaml_content(lines, pos, close), options.flavor)
        {
            blocks.push(Block::Metadata(pos, close, outcome));
            pos = close + 1;
            continue;
        } else if origin == ParseOrigin::Document
            && options.extensions.toml_metadata_block
            && line.trim_start_matches('\u{feff}').trim() == "+++"
            && lines[..pos]
                .iter()
                .all(|line| line.trim_start_matches('\u{feff}').trim().is_empty())
            && let Some(count) =
                hugo::prepare_toml_metadata(&StrippedLines::new(lines, pos, &prefix))
        {
            blocks.push(Block::TomlMetadata(pos..pos + count));
            pos += count;
            continue;
        } else if matches!(marker, Some(b'`' | b'~' | b':')) && {
            let first_directive_open = try_parse_directive_open(line, &options.extensions);
            (first_directive_open.is_some()
                || (options.extensions.vitepress_containers
                    && marker == Some(b':')
                    && OpenContainer::parse(line).is_some()))
                && plan_containers(
                    lines,
                    &mut pos,
                    options,
                    html_probe,
                    jupyter_lines,
                    containers::Scope {
                        outer_div_indent: divs.last().copied(),
                        html_closer_line,
                        display_closers: &mut display_closers,
                        fence_lookahead: &mut fence_lookahead,
                        heading_inlines: &heading_inlines,
                        first_directive_open,
                    },
                    &mut blocks,
                )
        } {
            continue;
        } else if matches!(marker, Some(b'(' | b'%' | b'+'))
            && let Some(leaf) = MystLeaf::detect(line, &options.extensions)
        {
            blocks.push(Block::MystLeaf(pos, leaf));
        } else if options.flavor == Flavor::VitePress
            && let Some(leaf) = VitePressLeaf::detect(line, "", fresh)
        {
            blocks.push(Block::VitePressLeaf(pos, leaf));
        } else if !commonmark
            && marker == Some(b'`')
            && let Some(Block::Paragraph(range, _)) = blocks.last()
            && closes_inline_code(line, options, || source_span(input, lines, range.clone()))
        {
            push_paragraph(&mut blocks, pos);
            math.update(line, options, true);
        } else if indent < 4
            && matches!(marker, Some(b'`' | b'~'))
            && let Some(fence) = try_parse_fence_open(line, options.dialect)
            && fence_enabled(&fence, options)
            && (commonmark || fresh || (fence.fence_char != '~' && indent == 0))
            && let Some(body) = if commonmark {
                plan_fence_body(
                    &StrippedLines::new(lines, pos, &prefix),
                    &fence,
                    options.dialect,
                    None,
                    |_, _, _| true,
                )
            } else {
                fence_lookahead.take_root(lines, pos, &fence, options)
            }
        {
            let start = pos;
            pos = body.end;
            blocks.push(Block::Code(start, fence, body.with_opening_indent(indent)));
            continue;
        } else if options.extensions.fenced_divs
            && marker == Some(b':')
            && divs.last().is_some_and(|open| indent <= *open)
            && is_div_closing_fence(line)
        {
            divs.pop();
            blocks.push(Block::CloseDiv(Some(pos)));
        } else if fresh
            && options.extensions.fenced_divs
            && indent < 4
            && marker == Some(b':')
            && let Some(fence) = try_parse_div_fence_open(line)
        {
            divs.push(indent);
            blocks.push(Block::OpenDiv(pos, fence));
        } else if indent < 4
            && paragraph
            && !standalone_display
            && !(options.extensions.tex_math_gfm && math.closed_display)
            && matches!(marker, Some(b'=' | b'-'))
            && let Some(Block::Paragraph(range, _)) = blocks.last_mut()
            && (commonmark || range.len() == 1)
            && !(options.extensions.tex_math_jupyter
                && options.extensions.blank_before_header
                && range.start > 0
                && !is_blank_line(lines[range.start - 1]))
            // CommonMark can underline a paragraph whose last text line is indented.
            && try_parse_setext_heading(
                &[if commonmark { "text\n" } else { lines[pos - 1] }, line],
                0,
            )
            .is_some()
        {
            let range = range.clone();
            *blocks.last_mut().unwrap() = Block::Setext(range, pos);
        } else if indent < 4
            && marker == Some(b'#')
            && (fresh || !options.extensions.blank_before_header)
            && let Some(level) = try_parse_atx_heading(line)
        {
            if options.extensions.hugo_shortcodes
                && let Some(heading) = hugo::prepare(
                    &StrippedLines::new(lines, pos, table_prefix)
                        .with_hugo_lookahead(&hugo_lookahead),
                    true,
                    None,
                )
            {
                pos += heading.line_count;
                blocks.push(Block::HugoAtx(heading, level));
                continue;
            }
            if options.extensions.tex_math_jupyter
                && let Some((heading, consumed)) = prepare_jupyter_heading(
                    &StrippedLines::new(lines, pos, &prefix).with_jupyter_lookahead(jupyter_lines),
                    false,
                )
            {
                blocks.push(Block::BufferedAtx(heading, level));
                pos += consumed;
                continue;
            }
            if let Some((heading, consumed)) = heading_inlines.prepare(
                &StrippedLines::new(lines, pos, &prefix),
                line,
                level,
                lines.len(),
                options,
                |_| false,
            ) {
                blocks.push(Block::BufferedAtx(heading, level));
                pos += consumed;
                continue;
            }
            if !commonmark
                && (pos == 0
                    || matches!(
                        blocks.last(),
                        Some(
                            Block::Blank(_)
                                | Block::Setext(..)
                                | Block::OpenDiv(..)
                                | Block::Rule(_)
                        )
                    ))
                && root_setext_heading(lines, pos)
            {
                blocks.push(Block::Setext(pos..pos + 1, pos + 1));
                pos += 2;
                continue;
            }
            blocks.push(Block::Atx(pos, level));
        } else if fresh
            && indent < 4
            && options.extensions.reference_links
            && marker == Some(b'[')
            && (commonmark || !containers::root_definition_term(lines, pos, options))
            && let Some(spans) = reference_definition_spans(
                source_span(
                    input,
                    lines,
                    pos..pos
                        + lines[pos..]
                            .iter()
                            .take_while(|line| {
                                !is_blank_line(line)
                                    && (!commonmark
                                        || (count_blockquote_markers(line).0 == 0
                                            && !try_parse_fence_open(line, options.dialect)
                                                .is_some_and(|fence| {
                                                    fence_enabled(&fence, options)
                                                })))
                            })
                            .count(),
                ),
                !options.extensions.mmd_link_attributes,
                options,
            )
        {
            let setext_takes_precedence = !commonmark
                || (spans.url.start >= line.len() && leading_indent(lines[pos + 1]).0 < 4);
            if setext_takes_precedence && root_setext_heading(lines, pos) {
                blocks.push(Block::Setext(pos..pos + 1, pos + 1));
                pos += 2;
                continue;
            }
            let mut end = pos;
            let mut bytes = 0;
            while bytes < spans.consumed {
                bytes += lines[end].len();
                end += 1;
            }
            if options.extensions.mmd_link_attributes {
                end += lines[end..]
                    .iter()
                    .take_while(|line| line_is_mmd_link_attribute_continuation(line))
                    .count();
            }
            blocks.push(Block::Reference(pos..end, spans));
            pos = end;
            continue;
        } else if !commonmark
            && (pos == 0
                || matches!(
                    blocks.last(),
                    Some(
                        Block::Blank(_)
                            | Block::Atx(..)
                            | Block::BufferedAtx(..)
                            | Block::Setext(..)
                            | Block::OpenDiv(..)
                            | Block::PandocHtml(_)
                    )
                ))
            && matches!(marker, Some(b'<' | b'\\' | b'|'))
            && root_setext_heading(lines, pos)
            && pandoc_setext_block_candidate(line, options, |closer| {
                let last = if closer == "-->" {
                    *last_comment_close
                } else {
                    *last_pi_close
                };
                last.is_some_and(|end| end > pos)
            })
        {
            blocks.push(Block::Setext(pos..pos + 1, pos + 1));
            pos += 2;
            continue;
        } else if !commonmark
            && options.extensions.raw_html
            && marker == Some(b'<')
            && let Some(kind) = html::detect(line, fresh)
            && (!matches!(kind, HtmlBlockType::Comment)
                || divs.is_empty()
                || last_comment_close.is_some_and(|end| end >= pos))
            && let Some(block) = html::prepare(
                StrippedLines::new(lines, pos, &prefix),
                kind,
                options,
                html_probe.at(pos).limit(if divs.is_empty() {
                    SoftbreakFusion::ToDocEnd
                } else {
                    SoftbreakFusion::ToFencedDivClose
                }),
                None,
            )
        {
            if let Some(Block::Paragraph(_, kind)) = blocks.last_mut() {
                *kind = K::PLAIN;
            }
            pos = block.end;
            blocks.push(Block::PandocHtml(block));
            continue;
        } else if marker == Some(b'{')
            && options.extensions.svelte_template
            && let Some(block) = SvelteBlockInfo::prepare(line)
            && !root_setext_heading(lines, pos)
        {
            blocks.push(Block::Svelte(pos, block));
        } else if marker == Some(b'{')
            && options.extensions.hugo_shortcodes
            && indent < 4
            && let Some(block) = hugo::prepare(
                &StrippedLines::new(lines, pos, table_prefix).with_hugo_lookahead(&hugo_lookahead),
                false,
                None,
            )
            && block.is_standalone()
            && (block.line_count > 1 || !root_setext_heading(lines, pos))
        {
            pos += block.line_count;
            blocks.push(Block::Hugo(block));
            continue;
        } else if fresh
            && options.extensions.grid_tables
            && (line.starts_with('+')
                || (options.extensions.table_captions && is_table_caption_start(line)))
            && let Some(table) = prepare_grid_table(&table_window(pos))
        {
            let consumed = table.lines_consumed;
            blocks.push(Block::GridTable(pos, table));
            pos += consumed;
            continue;
        } else if fresh
            && options.extensions.multiline_tables
            && dash_candidate(pos)
            && let Some(table) = prepare_dash_table_at(
                &table_window(pos).with_run_end(table_run_end),
                options,
                DashTableKind::Multiline,
            )
        {
            let consumed = table.lines_consumed;
            blocks.push(Block::DashTable(pos, table));
            pos += consumed;
            continue;
        } else if fresh
            && indent < 4
            && options.extensions.pipe_tables
            && (content.contains('|')
                || is_table_caption_start(line)
                || (options.extensions.tex_math_jupyter
                    && super::inlines::math::pending_jupyter_math(line)))
            && (!matches!(marker, Some(b'-' | b'+' | b'*'))
                || !try_parse_list_marker(line, options, OpenListHint::None)
                    .is_some_and(|marker| matches!(marker.marker, ListMarker::Bullet(_))))
            && let Some(table) = prepare_pipe_table(
                &table_window(pos).with_jupyter_lookahead(jupyter_lines),
                options,
            )
        {
            let consumed = table.lines_consumed;
            blocks.push(Block::PipeTable(pos, table));
            pos += consumed;
            continue;
        } else if fresh
            && options.extensions.simple_tables
            && dash_candidate(pos)
            && let Some(table) = prepare_dash_table_at(
                &table_window(pos).with_run_end(table_run_end),
                options,
                DashTableKind::Simple,
            )
        {
            let consumed = table.lines_consumed;
            let table = table.with_html_closer_row(
                html_closer_line.filter(|&closer| (pos..pos + consumed).contains(&closer)),
            );
            blocks.push(Block::DashTable(pos, table));
            pos += consumed;
            continue;
        } else if (indent < 4
            || (!commonmark
                && line[..indent_bytes].contains('\t')
                && matches!(blocks.last(), Some(Block::PandocHtml(block)) if !block.ends_with_native_div())))
            && matches!(marker, Some(b'*' | b'-' | b'_'))
            && (commonmark || fresh)
            && try_parse_horizontal_rule(line).is_some()
            // VitePress consumes reference definitions as standalone blocks.
            && !(options.flavor != Flavor::VitePress
                && after_reference
                && try_parse_setext_heading(&["text\n", line], 0).is_some())
        {
            if !commonmark && root_setext_heading(lines, pos) {
                blocks.push(Block::Setext(pos..pos + 1, pos + 1));
                pos += 2;
                continue;
            }
            blocks.push(Block::Rule(pos));
        } else if !commonmark
            && fresh
            && indent >= 4
            && lines
                .get(pos + 1)
                .is_some_and(|underline| pandoc_indented_setext_heading(line, underline, options))
        {
            blocks.push(Block::Setext(pos..pos + 1, pos + 1));
            pos += 2;
            continue;
        } else if indent >= 4
            && fresh
            && (commonmark
                || (!matches!(blocks.last(), Some(Block::RawTex(_)))
                    && !matches!(blocks.last(), Some(Block::PandocHtml(block))
                    if !block.ends_with_native_div()
                        && !pos.checked_sub(1).is_some_and(|previous| {
                            let tag = lines[previous].trim();
                            parse_close_tag(tag) == Some(tag.len())
                        }))))
            && !after_reference
            && !is_blank_line(line)
        {
            if options.flavor == Flavor::VitePress {
                let end = vitepress_indented_code_end(&StrippedLines::new(lines, pos, &prefix));
                blocks.push(Block::IndentedCode(pos..end));
                pos = end;
                continue;
            }
            let mut end = pos + 1;
            let mut cursor = end;
            while let Some(line) = lines.get(cursor) {
                if !is_blank_line(line) {
                    if leading_indent(line).0 < 4 {
                        break;
                    }
                    end = cursor + 1;
                }
                cursor += 1;
            }
            blocks.push(Block::IndentedCode(pos..end));
            pos = end;
            continue;
        } else if !commonmark
            && marker == Some(b'>')
            && fresh
            && lines
                .get(pos + 1)
                .is_some_and(|next| count_blockquote_markers(next).0 == 0)
            && root_setext_heading(lines, pos)
        {
            blocks.push(Block::Setext(pos..pos + 1, pos + 1));
            pos += 2;
            continue;
        } else if indent < 4
            && marker == Some(b'>')
            && (fresh || !options.extensions.blank_before_blockquote)
            && plan_containers(
                lines,
                &mut pos,
                options,
                html_probe,
                jupyter_lines,
                containers::Scope {
                    outer_div_indent: divs.last().copied(),
                    html_closer_line,
                    display_closers: &mut display_closers,
                    fence_lookahead: &mut fence_lookahead,
                    heading_inlines: &heading_inlines,
                    first_directive_open: None,
                },
                &mut blocks,
            )
        {
            continue;
        } else if !commonmark
            && (fresh || options.extensions.lists_without_preceding_blankline)
            && indent < 4
            && lines
                .get(pos + 1)
                .is_some_and(|underline| pandoc_ordered_setext(line, underline))
            && super::blocks::lists::starts_with_ordered_list_marker(line, options)
        {
            blocks.push(Block::Setext(pos..pos + 1, pos + 1));
            pos += 2;
            continue;
        } else if indent < 4
            && (fresh || commonmark || options.extensions.lists_without_preceding_blankline)
            && (matches!(marker, Some(b'-' | b'+' | b'*' | b'0'..=b'9'))
                || options.extensions.fancy_lists
                    && matches!(marker, Some(b'#' | b'(' | b'a'..=b'z' | b'A'..=b'Z'))
                || options.extensions.example_lists && matches!(marker, Some(b'(' | b'@')))
            && let Some(first) = try_parse_list_marker(line, options, OpenListHint::None)
            && ((fresh && !(after_reference && matches!(first.marker, ListMarker::Ordered(_))))
                || containers::list_interrupts_paragraph(
                    &first,
                    &content[first.marker_len..],
                    options,
                ))
            && plan_containers(
                lines,
                &mut pos,
                options,
                html_probe,
                jupyter_lines,
                containers::Scope {
                    outer_div_indent: divs.last().copied(),
                    html_closer_line,
                    display_closers: &mut display_closers,
                    fence_lookahead: &mut fence_lookahead,
                    heading_inlines: &heading_inlines,
                    first_directive_open: None,
                },
                &mut blocks,
            )
        {
            continue;
        } else if commonmark
            && options.extensions.raw_html
            && marker == Some(b'<')
            && indent < 4
            && let Some(kind) = try_parse_html_block_start(line, true)
            && (fresh || !matches!(kind, HtmlBlockType::Type7))
        {
            let block = prepare_commonmark_html_block(lines, pos, &kind, &prefix, None, None);
            pos = block.end;
            blocks.push(Block::Html(block));
            continue;
        } else if marker == Some(b'\\')
            && options.extensions.raw_tex
            && let Some(end) = {
                let window = StrippedLines::new(lines, pos, table_prefix);
                if let Some(env) = raw_blocks::raw_tex_environment(line) {
                    Some(raw_blocks::raw_tex_environment_end(&window, env))
                } else if fresh && raw_blocks::can_start_raw_command(line) {
                    Some(raw_blocks::raw_tex_commands_end(&window))
                } else {
                    None
                }
            }
        {
            blocks.push(Block::RawTex(pos..end));
            pos = end;
            continue;
        } else if options.extensions.line_blocks
            && fresh
            && marker == Some(b'|')
            && try_parse_line_block_start(line).is_some()
            && (indent_bytes == 0 || pos == 0 || !is_bare_marker(lines[pos - 1]))
        {
            let block = PreparedLineBlock::new(&StrippedLines::new(lines, pos, &prefix));
            let end = block.end(pos);
            blocks.push(Block::Lines(pos, block));
            pos = end;
            continue;
        } else if !commonmark
            && fresh
            && marker == Some(b'[')
            && containers::footnote_marker(line, options).is_some()
            && root_setext_heading(lines, pos)
        {
            blocks.push(Block::Setext(pos..pos + 1, pos + 1));
            pos += 2;
            continue;
        } else if (matches!(marker, Some(b'!' | b'?'))
            && super::blocks::admonitions::try_parse_admonition_open(line, &options.extensions)
                .is_some()
            || ((fresh || commonmark || options.flavor == Flavor::MultiMarkdown)
                && containers::footnote_marker(line, options).is_some())
            || (fresh && containers::root_definition_term(lines, pos, options)))
            && plan_containers(
                lines,
                &mut pos,
                options,
                html_probe,
                jupyter_lines,
                containers::Scope {
                    outer_div_indent: divs.last().copied(),
                    html_closer_line,
                    display_closers: &mut display_closers,
                    fence_lookahead: &mut fence_lookahead,
                    heading_inlines: &heading_inlines,
                    first_directive_open: None,
                },
                &mut blocks,
            )
        {
            continue;
        } else {
            let count = if options.extensions.hugo_shortcodes {
                let window = StrippedLines::new(lines, pos, table_prefix)
                    .with_hugo_lookahead(&hugo_lookahead);
                hugo::prepare(&window, true, None).map_or(1, |span| span.line_count)
            } else {
                1
            };
            for (i, line) in (pos..).zip(&lines[pos..pos + count]) {
                if after_display && i == pos {
                    blocks.push(Block::Paragraph(i..i + 1, K::PARAGRAPH));
                } else {
                    push_paragraph(&mut blocks, i);
                }
                math.update(line, options, true);
            }
            pos += count;
            continue;
        }
        pos += 1;
    }
    blocks.extend(divs.into_iter().map(|_| Block::CloseDiv(None)));
    if options.extensions.implicit_figures {
        for block in &mut blocks {
            if let Block::Paragraph(range, kind @ K::PARAGRAPH) = block
                && paragraph_is_standalone_image(source_span(input, lines, range.clone()), options)
            {
                *kind = K::FIGURE;
            }
        }
    }
    blocks
}

fn plan_containers<'a>(
    lines: &'a [&'a str],
    pos: &mut usize,
    options: &ParserOptions,
    html_probe: html::ContinuationProbe,
    jupyter_lines: &RefCell<super::blocks::jupyter::LookaheadCache>,
    mut scope: containers::Scope<'_>,
    blocks: &mut Vec<Block<'a>>,
) -> bool {
    scope.html_closer_line = scope
        .html_closer_line
        .and_then(|line| line.checked_sub(*pos));
    let Some((consumed, events)) = containers::plan(
        lines,
        *pos,
        options,
        jupyter_lines,
        scope,
        html_probe.at(*pos),
    ) else {
        return false;
    };
    blocks.push(Block::Containers(*pos, events));
    *pos += consumed;
    true
}

/// Parse a document and return its effective reference labels.
pub(super) fn parse_and_collect_refdefs(
    input: &str,
    options: &ParserOptions,
) -> (SyntaxNode, Vec<SyntaxError>, RefdefMap) {
    parse_at(
        input,
        options,
        ParseOrigin::Document,
        html::ContinuationProbe::Anywhere,
        None,
    )
}

fn parse_at(
    input: &str,
    options: &ParserOptions,
    origin: ParseOrigin,
    html_probe: html::ContinuationProbe,
    list_item_html_closer: Option<ListItemHtmlCloser>,
) -> (SyntaxNode, Vec<SyntaxError>, RefdefMap) {
    let mut options = Cow::Borrowed(options);
    if options.refdef_labels.is_none()
        && (origin == ParseOrigin::Fragment
            || !options.extensions.reference_links
            || !input.contains("]:"))
    {
        options.to_mut().refdef_labels = Some(Default::default());
    }
    let lines = split_lines_inclusive(input, options.dialect);
    let jupyter_lines = RefCell::default();
    let blocks = plan(
        input,
        &lines,
        &options,
        origin,
        html_probe,
        list_item_html_closer,
        &jupyter_lines,
    );
    if options.refdef_labels.is_none() {
        options.to_mut().refdef_labels = Some(collect_labels(input, &lines, &blocks));
    }
    let options = options.as_ref();
    let mut builder = GreenNodeBuilder::new();
    let diagnostics = Diagnostics::new();
    let prefix = ContainerPrefix::default();
    builder.start_node(K::DOCUMENT.into());
    for block in blocks {
        match block {
            Block::Blank(pos) => {
                emit_blank(&mut builder, lines[pos]);
            }
            Block::Paragraph(range, kind) => {
                let text = source_span(input, &lines, range);
                builder.start_node(kind.into());
                emit_inlines(&mut builder, text, options, false);
                builder.finish_node();
            }
            Block::Atx(pos, level) => emit_atx_heading(&mut builder, lines[pos], level, options),
            Block::BufferedAtx(heading, level) => {
                heading.emit_atx_heading(&mut builder, level, options);
            }
            Block::HugoAtx(heading, level) => heading.emit_heading(&mut builder, level, options),
            Block::Setext(range, underline) => {
                builder.start_node(K::HEADING.into());
                emit_setext_heading_body(
                    &mut builder,
                    source_span(input, &lines, range),
                    lines[underline],
                    1,
                    options,
                );
                builder.finish_node();
            }
            Block::Rule(pos) => emit_horizontal_rule(&mut builder, lines[pos]),
            Block::Reference(range, spans) => {
                builder.start_node(K::REFERENCE_DEFINITION.into());
                emit_reference_definition_lines(&mut builder, &lines[range], Some(spans));
                builder.finish_node();
            }
            Block::GridTable(pos, table) => {
                let window = StrippedLines::new(&lines, pos, &prefix);
                table.emit(&mut builder, &window, options);
            }
            Block::DashTable(pos, table) => {
                let window = StrippedLines::new(&lines, pos, &prefix);
                table.emit(&mut builder, &window, options);
            }
            Block::PipeTable(pos, table) => {
                let window = StrippedLines::new(&lines, pos, &prefix);
                table.emit(&mut builder, &window, options);
            }
            Block::Containers(start, events) => {
                containers::emit(&mut builder, events, &lines, start, &diagnostics, options)
            }
            Block::IndentedCode(range) => {
                if options.flavor == Flavor::VitePress {
                    let window = StrippedLines::new(&lines, range.start, &prefix);
                    emit_vitepress_indented_code(&mut builder, &window, range.end);
                } else {
                    emit_planned_indented_code_block(
                        &mut builder,
                        &lines[range],
                        0,
                        None,
                        options.dialect,
                    );
                }
            }
            Block::Html(block) => block.emit(&mut builder),
            Block::PandocHtml(block) => block.emit(&mut builder, options, input, &diagnostics),
            Block::HtmlClose(pos) => {
                super::blocks::html_blocks::emit_standalone_close_tag(&mut builder, lines[pos]);
            }
            Block::Code(start, fence, body) => {
                let window = StrippedLines::new(&lines[..body.end], start, &prefix);
                if options.extensions.tex_math_gfm && is_gfm_math_fence(&fence) {
                    emit_planned_fenced_math_block(
                        &mut builder,
                        &window,
                        &fence,
                        None,
                        &body,
                        options.dialect,
                    );
                } else {
                    emit_planned_fenced_code_block(
                        &mut builder,
                        &window,
                        fence,
                        None,
                        &diagnostics,
                        options,
                        &body,
                    );
                }
            }
            Block::Metadata(start, end, outcome) => {
                emit_yaml_block(
                    &lines,
                    (start, lines[start]),
                    end,
                    &mut builder,
                    &diagnostics,
                    &outcome,
                );
            }
            Block::TomlMetadata(range) => hugo::emit_toml_metadata(&mut builder, &lines[range]),
            Block::Hugo(block) => hugo::emit_prepared(&mut builder, &block),
            Block::Svelte(pos, block) => block.emit(&mut builder, lines[pos]),
            Block::MystLeaf(pos, leaf) => leaf.emit(&mut builder, lines[pos]),
            Block::VitePressLeaf(pos, leaf) => leaf.emit(&mut builder, lines[pos], 0),
            Block::PandocTitle(end) => emit_pandoc_title_block(&lines[..end], &mut builder),
            Block::MmdTitle(end) => emit_mmd_title_block(&lines[..end], &mut builder),
            Block::Lines(pos, block) => {
                block.emit(
                    &StrippedLines::new(&lines, pos, &prefix),
                    &mut builder,
                    options,
                );
            }
            Block::RawTex(range) => {
                let window = StrippedLines::new(&lines, range.start, &prefix);
                emit_raw_tex_block(&mut builder, &window, range.end);
            }
            Block::OpenDiv(pos, fence) => {
                builder.start_node(K::FENCED_DIV.into());
                emit_div_fence_open(&mut builder, lines[pos], &fence);
            }
            Block::CloseDiv(pos) => {
                if let Some(pos) = pos {
                    emit_div_fence_close_with_prefix(&mut builder, lines[pos], "");
                }
                builder.finish_node();
            }
        }
    }
    builder.finish_node();
    (
        SyntaxNode::new_root(builder.finish()),
        diagnostics.take(),
        options.refdef_labels.clone().unwrap_or_default(),
    )
}

pub(super) fn collect_document_labels(input: &str, options: &ParserOptions) -> RefdefMap {
    if !options.extensions.reference_links || !input.contains("]:") {
        return RefdefMap::default();
    }
    let mut options = Cow::Borrowed(options);
    if options.refdef_labels.is_some() {
        options.to_mut().refdef_labels = None;
    }
    let lines = split_lines_inclusive(input, options.dialect);
    let blocks = plan(
        input,
        &lines,
        &options,
        ParseOrigin::Document,
        html::ContinuationProbe::Anywhere,
        None,
        &RefCell::default(),
    );
    collect_labels(input, &lines, &blocks)
}

fn collect_labels(input: &str, lines: &[&str], blocks: &[Block<'_>]) -> RefdefMap {
    let mut labels = HashSet::new();
    for block in blocks {
        match block {
            Block::Reference(range, spans) => {
                insert_label(&mut labels, source_span(input, lines, range.clone()), spans);
            }
            Block::Containers(_, events) => {
                for event in events {
                    match event {
                        containers::Event::Reference(_, reference) => {
                            insert_label(&mut labels, &reference.source, &reference.spans);
                        }
                        containers::Event::PandocHtml(block) => block.collect_labels(&mut labels),
                        _ => {}
                    }
                }
            }
            Block::PandocHtml(block) => block.collect_labels(&mut labels),
            _ => {}
        }
    }
    Arc::new(labels)
}

fn insert_label(labels: &mut HashSet<String>, source: &str, spans: &ReferenceSpans) {
    labels.insert(normalize_label(
        &source[spans.indent + 1..spans.label_close],
    ));
}

fn emit_blank(builder: &mut GreenNodeBuilder<'static>, line: &str) {
    builder.start_node(K::BLANK_LINE.into());
    builder.token(K::BLANK_LINE.into(), line);
    builder.finish_node();
}
