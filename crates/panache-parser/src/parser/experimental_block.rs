//! Experimental block planning followed by lossless CST emission.
//!
//! The implementation uses resolved extension settings for CommonMark, Pandoc,
//! Quarto, R Markdown, MultiMarkdown, GFM, Jupyter, Hugo, mdsvex, MyST, and
//! VitePress. Compare the result with the incumbent parser before using a
//! document as a benchmark workload.

mod containers;
mod html;
mod inline;

use std::{borrow::Cow, cell::RefCell, collections::HashSet, ops::Range, sync::Arc};

use rowan::{GreenNode, GreenNodeBuilder};

use crate::options::{Dialect, Flavor, ParserOptions};
use crate::syntax::{AstNode, ReferenceDefinition, SyntaxKind as K, SyntaxNode};

use super::block_dispatcher::{
    SvelteBlockInfo, emit_div_fence_close, emit_div_fence_open, emit_reference_definition_lines,
    fence_enabled,
};
use super::blocks::blockquotes::count_blockquote_markers;
use super::blocks::code_blocks::{
    FenceInfo, emit_planned_fenced_code_block, emit_planned_fenced_math_block, is_closing_fence,
    is_gfm_math_fence, try_parse_fence_open,
};
use super::blocks::container_prefix::{ContainerPrefix, StrippedLines};
use super::blocks::fenced_divs::{DivFenceInfo, is_div_closing_fence, try_parse_div_fence_open};
use super::blocks::figures::paragraph_is_standalone_image;
use super::blocks::headings::{
    emit_atx_heading, emit_setext_heading_body, prepare_jupyter_heading, try_parse_atx_heading,
    try_parse_setext_heading,
};
use super::blocks::horizontal_rules::{emit_horizontal_rule, try_parse_horizontal_rule};
use super::blocks::html_blocks::{
    HtmlBlockContext, HtmlBlockType, ListItemHtmlCloser, PreparedCommonMarkHtml, SoftbreakFusion,
    is_closing_marker, prepare_commonmark_html_block, try_parse_html_block_start,
};
use super::blocks::hugo::{self, PreparedShortcode};
use super::blocks::indented_code::{
    emit_planned_indented_code_block, emit_vitepress_indented_code, vitepress_indented_code_end,
};
use super::blocks::line_blocks::{PreparedLineBlock, is_bare_marker, try_parse_line_block_start};
use super::blocks::lists::{ListMarker, OpenListHint, marker_start_number, try_parse_list_marker};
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
use super::blocks::reference_links::{
    ReferenceSpans, line_is_mmd_link_attribute_continuation, reference_definition_spans,
};
use super::blocks::tables::{
    DashTableKind, PreparedDashTable, PreparedGridTable, PreparedPipeTable, is_table_caption_start,
    prepare_dash_table_at, prepare_grid_table, prepare_pipe_table,
};
use super::blocks::vitepress_containers::{Leaf as VitePressLeaf, OpenContainer};
use super::core::ParseOrigin;
use super::diagnostics::Diagnostics;
use super::inlines::code_spans::{bare_backtick_run, has_pending_code_span_opener};
use super::inlines::refdef_map::{RefdefMap, normalize_label};
use super::utils::container_stack::{OpenDisplayMath, leading_indent};
use super::utils::helpers::{is_blank_line, split_lines_inclusive, trim_end_newlines};
use super::utils::inline_emission::emit_inlines;
use super::utils::text_buffer::ParagraphBuffer;
use super::{CostGuards, Edit, ReparseStrategy, Reparsed, SyntaxError, reparse::reparse_using};

/// A block feature that the experimental parser has yet to implement.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Unsupported {
    pub offset: usize,
    pub construct: &'static str,
}

enum Block<'a> {
    Blank(usize),
    Paragraph(Range<usize>, K),
    Atx(usize, usize),
    JupyterAtx(ParagraphBuffer, usize),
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
    Code(Range<usize>, FenceInfo, bool),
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

fn plain_container_text(text: &str) -> bool {
    let body = text.trim_start();
    !body.starts_with(['#', '>', ':', '-', '+', '<'])
        && !body.starts_with("```")
        && !body.starts_with("~~~")
}

fn is_quote_prose(text: &str, options: &ParserOptions) -> bool {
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
            && !(options.extensions.reference_links
                && content.starts_with('[')
                && reference_definition_spans(
                    text,
                    true,
                    options.dialect,
                    options.extensions.hugo_shortcodes,
                )
                .is_some());
    }
    columns < 4
        && plain_container_text(content)
        && (!content.starts_with('*') || try_parse_horizontal_rule(content).is_none())
        && try_parse_list_marker(text, options, OpenListHint::None).is_none()
        && !(content.starts_with('[') && content.contains("]:"))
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
}

impl ParagraphMath {
    fn update(&mut self, line: &str, options: &ParserOptions, paragraph: bool) {
        self.lines += 1;
        let line = trim_end_newlines(line);
        update_display_math_state(line, &mut self.display, options);
        if paragraph && options.extensions.raw_tex && !options.extensions.tex_math_jupyter {
            update_inline_math_environments(line, &mut self.environments);
        }
    }

    fn clear(&mut self) {
        self.display = None;
        self.environments.clear();
        self.jupyter_end = None;
        self.lines = 0;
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
}

/// A bare run can close a code span in an open Pandoc paragraph. Only
/// inspect the buffered text when the current line could supply a closer.
fn closes_inline_code<'a>(line: &str, paragraph: impl FnOnce() -> &'a str) -> bool {
    bare_backtick_run(line).is_some_and(|length| has_pending_code_span_opener(paragraph(), length))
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
) -> Result<Vec<Block<'a>>, Unsupported> {
    let prefix = ContainerPrefix::from_ops(&[], false);
    let hugo_lookahead = RefCell::default();
    let mut blocks = Vec::new();
    let mut divs = Vec::new();
    let mut math = ParagraphMath::default();
    let mut jupyter_math = None::<JupyterMathLookahead>;
    let mut pos = 0;
    let commonmark = options.dialect == Dialect::CommonMark;
    let html_closer_line = list_item_html_closer.map(|closer| closer.line);
    let table_run_end = list_item_html_closer
        .filter(|closer| !closer.supplies_blank)
        .map(|closer| (closer.line, false));
    while let Some(&line) = lines.get(pos) {
        let paragraph = matches!(blocks.last(), Some(Block::Paragraph(..)));
        let fresh = !paragraph;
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
        let dash_candidate = || {
            (content.starts_with('-')
                || lines
                    .get(pos + 1)
                    .is_some_and(|next| next.trim_start().starts_with('-'))
                || (options.extensions.table_captions && is_table_caption_start(line)))
                && (!options.extensions.raw_html
                    || marker != Some(b'<')
                    || try_parse_html_block_start(line, commonmark).is_none())
                && (indent >= 4
                    || try_parse_list_marker(line, options, OpenListHint::None).is_none())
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
            blocks.push(Block::HtmlClose(pos));
            break;
        }
        if jupyter_continuation
            || math.holds(line, options)
                && !(matches!(blocks.last(), Some(Block::Paragraph(range, _)) if commonmark || range.len() == 1)
                    && try_parse_setext_heading(lines, pos - 1).is_some())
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
        } else if (options.extensions.vitepress_containers
            && marker == Some(b':')
            && OpenContainer::parse(line).is_some())
            || (matches!(marker, Some(b'`' | b'~' | b':'))
                && try_parse_directive_open(line, &options.extensions).is_some())
        {
            plan_containers(
                lines,
                &mut pos,
                options,
                html_probe,
                jupyter_lines,
                containers::Scope {
                    outer_div_indent: divs.last().copied(),
                    html_closer_line,
                },
                &mut blocks,
            )?;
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
            && closes_inline_code(line, || source_span(input, lines, range.clone()))
        {
            push_paragraph(&mut blocks, pos);
            math.update(line, options, true);
        } else if indent < 4
            && matches!(marker, Some(b'`' | b'~'))
            && let Some(fence) = try_parse_fence_open(line, options.dialect)
            && fence_enabled(&fence, options)
            && (commonmark || fresh || (fence.fence_char != '~' && indent == 0))
        {
            let close = lines[pos + 1..]
                .iter()
                .position(|line| is_closing_fence(line, &fence));
            if close.is_some() || commonmark {
                let end = close.map_or(lines.len(), |close| pos + close + 2);
                blocks.push(Block::Code(pos..end, fence, close.is_some()));
                pos = end;
                continue;
            }
            push_paragraph(&mut blocks, pos);
            math.update(line, options, true);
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
        } else if matches!(marker, Some(b'=' | b'-'))
            && let Some(Block::Paragraph(range, _)) = blocks.last_mut()
            && (commonmark || range.len() == 1)
            && !(options.extensions.tex_math_jupyter
                && options.extensions.blank_before_header
                && range.start > 0
                && !is_blank_line(lines[range.start - 1]))
            && try_parse_setext_heading(lines, pos - 1).is_some()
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
                blocks.push(Block::JupyterAtx(heading, level));
                pos += consumed;
                continue;
            }
            if !commonmark
                && (at_start || matches!(blocks.last(), Some(Block::Blank(_) | Block::Setext(..))))
                && try_parse_setext_heading(lines, pos).is_some()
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
            && !content.starts_with("[^")
            && let Some(spans) = reference_definition_spans(
                source_span(
                    input,
                    lines,
                    pos..pos
                        + lines[pos..]
                            .iter()
                            .take_while(|line| !is_blank_line(line))
                            .count(),
                ),
                !options.extensions.mmd_link_attributes,
                options.dialect,
                options.extensions.hugo_shortcodes,
            )
        {
            if !commonmark && try_parse_setext_heading(lines, pos).is_some() {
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
            && options.extensions.raw_html
            && marker == Some(b'<')
            && let Some(kind) = html::detect(line, fresh)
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
            .map_err(|error| Unsupported {
                offset: line.as_ptr() as usize - input.as_ptr() as usize + indent_bytes,
                construct: error.construct,
            })?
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
            && !lines
                .get(pos + 1)
                .is_some_and(|next| try_parse_setext_heading(&[line, next], 0).is_some())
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
            && (block.line_count > 1
                || !lines
                    .get(pos + 1)
                    .is_some_and(|next| try_parse_setext_heading(&[line, next], 0).is_some()))
        {
            pos += block.line_count;
            blocks.push(Block::Hugo(block));
            continue;
        } else if fresh
            && options.extensions.grid_tables
            && (line.starts_with('+')
                || (options.extensions.table_captions && is_table_caption_start(line)))
            && let Some(table) = prepare_grid_table(&StrippedLines::new(lines, pos, table_prefix))
        {
            let consumed = table.lines_consumed;
            blocks.push(Block::GridTable(pos, table));
            pos += consumed;
            continue;
        } else if fresh
            && options.extensions.multiline_tables
            && dash_candidate()
            && let Some(table) = prepare_dash_table_at(
                &StrippedLines::new(lines, pos, table_prefix).with_run_end(table_run_end),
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
            && (commonmark
                || !matches!(marker, Some(b'-' | b'+' | b'*'))
                || !try_parse_list_marker(line, options, OpenListHint::None)
                    .is_some_and(|marker| matches!(marker.marker, ListMarker::Bullet(_))))
            && let Some(table) = prepare_pipe_table(
                &StrippedLines::new(lines, pos, table_prefix).with_jupyter_lookahead(jupyter_lines),
                options,
            )
        {
            let consumed = table.lines_consumed;
            blocks.push(Block::PipeTable(pos, table));
            pos += consumed;
            continue;
        } else if fresh
            && options.extensions.simple_tables
            && dash_candidate()
            && let Some(table) = prepare_dash_table_at(
                &StrippedLines::new(lines, pos, table_prefix).with_run_end(table_run_end),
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
        } else if indent < 4
            && matches!(marker, Some(b'*' | b'-' | b'_'))
            && (commonmark || fresh)
            && try_parse_horizontal_rule(line).is_some()
        {
            if !commonmark && try_parse_setext_heading(lines, pos).is_some() {
                blocks.push(Block::Setext(pos..pos + 1, pos + 1));
                pos += 2;
                continue;
            }
            blocks.push(Block::Rule(pos));
        } else if indent >= 4 && fresh && !line.trim().is_empty() {
            if options.flavor == Flavor::VitePress {
                let end = vitepress_indented_code_end(&StrippedLines::new(lines, pos, &prefix));
                blocks.push(Block::IndentedCode(pos..end));
                pos = end;
                continue;
            }
            let mut end = pos + 1;
            let mut cursor = end;
            while let Some(line) = lines.get(cursor) {
                if !line.trim().is_empty() {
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
            && (at_start || matches!(blocks.last(), Some(Block::Blank(_) | Block::Setext(..))))
            && lines
                .get(pos + 1)
                .is_some_and(|next| count_blockquote_markers(next).0 == 0)
            && try_parse_setext_heading(lines, pos).is_some()
        {
            blocks.push(Block::Setext(pos..pos + 1, pos + 1));
            pos += 2;
            continue;
        } else if indent < 4
            && marker == Some(b'>')
            && (fresh || !options.extensions.blank_before_blockquote)
        {
            plan_containers(
                lines,
                &mut pos,
                options,
                html_probe,
                jupyter_lines,
                containers::Scope {
                    outer_div_indent: divs.last().copied(),
                    html_closer_line,
                },
                &mut blocks,
            )?;
            continue;
        } else if indent < 4
            && (fresh || commonmark)
            && (matches!(marker, Some(b'-' | b'+' | b'*' | b'0'..=b'9'))
                || options.extensions.fancy_lists
                    && matches!(marker, Some(b'#' | b'(' | b'a'..=b'z' | b'A'..=b'Z'))
                || options.extensions.example_lists && matches!(marker, Some(b'(' | b'@')))
            && let Some(first) = try_parse_list_marker(line, options, OpenListHint::None)
            && (fresh
                || !commonmark
                || (marker_start_number(&first.marker).is_none_or(|start| start == 1)
                    && !is_blank_line(&line[indent_bytes + first.marker_len..])))
        {
            plan_containers(
                lines,
                &mut pos,
                options,
                html_probe,
                jupyter_lines,
                containers::Scope {
                    outer_div_indent: divs.last().copied(),
                    html_closer_line,
                },
                &mut blocks,
            )?;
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
            && lines
                .get(pos + 1)
                .is_some_and(|line| leading_indent(line).0 < 4)
            && try_parse_setext_heading(lines, pos).is_some()
        {
            blocks.push(Block::Setext(pos..pos + 1, pos + 1));
            pos += 2;
            continue;
        } else if matches!(marker, Some(b'!' | b'?'))
            && super::blocks::admonitions::try_parse_admonition_open(line, &options.extensions)
                .is_some()
            || containers::footnote_marker(line, options).is_some()
            || (fresh && containers::root_definition_term(lines, pos, options))
        {
            plan_containers(
                lines,
                &mut pos,
                options,
                html_probe,
                jupyter_lines,
                containers::Scope {
                    outer_div_indent: divs.last().copied(),
                    html_closer_line,
                },
                &mut blocks,
            )?;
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
                push_paragraph(&mut blocks, i);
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
    Ok(blocks)
}

fn plan_containers<'a>(
    lines: &'a [&'a str],
    pos: &mut usize,
    options: &ParserOptions,
    html_probe: html::ContinuationProbe,
    jupyter_lines: &RefCell<super::blocks::jupyter::LookaheadCache>,
    mut scope: containers::Scope,
    blocks: &mut Vec<Block<'a>>,
) -> Result<(), Unsupported> {
    scope.html_closer_line = scope
        .html_closer_line
        .and_then(|line| line.checked_sub(*pos));
    let (consumed, events) = containers::plan(
        &lines[*pos..],
        options,
        jupyter_lines,
        scope,
        html_probe.at(*pos),
    )
    .map_err(|(unhandled, construct)| Unsupported {
        offset: unhandled.as_ptr() as usize - lines[0].as_ptr() as usize,
        construct,
    })?;
    blocks.push(Block::Containers(*pos, events));
    *pos += consumed;
    Ok(())
}

/// Parse a document with the experimental engine.
pub fn try_parse_with_errors(
    input: &str,
    options: &ParserOptions,
) -> Result<(SyntaxNode, Vec<SyntaxError>), Unsupported> {
    try_parse_and_collect_refdefs(input, options).map(|(tree, errors, _)| (tree, errors))
}

/// Parse a document and return the effective label set for subsequent fragment
/// parses. An explicitly supplied set remains authoritative.
pub fn try_parse_and_collect_refdefs(
    input: &str,
    options: &ParserOptions,
) -> Result<(SyntaxNode, Vec<SyntaxError>, RefdefMap), Unsupported> {
    parse_at(
        input,
        options,
        ParseOrigin::Document,
        html::ContinuationProbe::Anywhere,
        None,
    )
}

/// Parse a slice from a nonzero document offset with the experimental engine.
///
/// As with [`super::Parser::new_fragment`], reference labels come from the
/// supplied options. A fragment cannot discover the enclosing document's labels.
pub fn try_parse_fragment_with_errors(
    input: &str,
    options: &ParserOptions,
) -> Result<(SyntaxNode, Vec<SyntaxError>), Unsupported> {
    parse_at(
        input,
        options,
        ParseOrigin::Fragment,
        html::ContinuationProbe::Anywhere,
        None,
    )
    .map(|(tree, errors, _)| (tree, errors))
}

fn parse_at(
    input: &str,
    options: &ParserOptions,
    origin: ParseOrigin,
    html_probe: html::ContinuationProbe,
    list_item_html_closer: Option<ListItemHtmlCloser>,
) -> Result<(SyntaxNode, Vec<SyntaxError>, RefdefMap), Unsupported> {
    let mut options = Cow::Borrowed(options);
    if options.refdef_labels.is_none()
        && (origin == ParseOrigin::Fragment
            || !options.extensions.reference_links
            || !input.contains("]:"))
    {
        options.to_mut().refdef_labels = Some(Default::default());
    }
    let lines = split_lines_inclusive(input);
    let jupyter_lines = RefCell::default();
    let blocks = plan(
        input,
        &lines,
        &options,
        origin,
        html_probe,
        list_item_html_closer,
        &jupyter_lines,
    )?;
    if options.refdef_labels.is_none() {
        let mut labels = HashSet::new();
        for block in &blocks {
            match block {
                Block::Reference(range, spans) => {
                    insert_label(
                        &mut labels,
                        source_span(input, &lines, range.clone()),
                        spans,
                    );
                }
                Block::Containers(_, events) => {
                    for event in events {
                        match event {
                            containers::Event::Reference(_, reference) => {
                                insert_label(&mut labels, &reference.source, &reference.spans);
                            }
                            containers::Event::PandocHtml(block) => {
                                block.collect_labels(&mut labels)
                            }
                            _ => {}
                        }
                    }
                }
                Block::PandocHtml(block) => block.collect_labels(&mut labels),
                _ => {}
            }
        }
        options.to_mut().refdef_labels = Some(Arc::new(labels));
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
            Block::JupyterAtx(heading, level) => {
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
                containers::emit(&mut builder, events, &lines, start, &diagnostics, options)?
            }
            Block::IndentedCode(range) => {
                if options.flavor == Flavor::VitePress {
                    let window = StrippedLines::new(&lines, range.start, &prefix);
                    emit_vitepress_indented_code(&mut builder, &window, range.end);
                } else {
                    emit_planned_indented_code_block(&mut builder, &lines[range], 0, None);
                }
            }
            Block::Html(block) => block.emit(&mut builder),
            Block::PandocHtml(block) => block.emit(&mut builder, options)?,
            Block::HtmlClose(pos) => {
                super::blocks::html_blocks::emit_standalone_close_tag(&mut builder, lines[pos]);
            }
            Block::Code(range, fence, closed) => {
                let window = StrippedLines::new(&lines[..range.end], range.start, &prefix);
                if options.extensions.tex_math_gfm && is_gfm_math_fence(&fence) {
                    emit_planned_fenced_math_block(
                        &mut builder,
                        &window,
                        &fence,
                        None,
                        range.end,
                        closed,
                    );
                } else {
                    emit_planned_fenced_code_block(
                        &mut builder,
                        &window,
                        fence,
                        None,
                        &diagnostics,
                        options,
                        closed,
                    );
                }
            }
            Block::Metadata(start, end, outcome) => {
                emit_yaml_block(&lines, start, end, &mut builder, &diagnostics, &outcome);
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
                    emit_div_fence_close(&mut builder, lines[pos]);
                }
                builder.finish_node();
            }
        }
    }
    builder.finish_node();
    Ok((
        SyntaxNode::new_root(builder.finish()),
        diagnostics.take(),
        options.refdef_labels.clone().unwrap_or_default(),
    ))
}

fn insert_label(labels: &mut HashSet<String>, source: &str, spans: &ReferenceSpans) {
    labels.insert(normalize_label(
        &source[spans.indent + 1..spans.label_close],
    ));
}

fn definition_labels(root: SyntaxNode) -> impl Iterator<Item = String> {
    root.descendants()
        .filter_map(ReferenceDefinition::cast)
        .map(|definition| normalize_label(&definition.label()))
}

fn emit_blank(builder: &mut GreenNodeBuilder<'static>, line: &str) {
    builder.start_node(K::BLANK_LINE.into());
    builder.token(K::BLANK_LINE.into(), line);
    builder.finish_node();
}

/// Splice an edit into a tree produced by the experimental engine.
///
/// Keep the parse options and cached reference labels from the previous
/// revision. A decline requires a new full parse and label set.
pub fn reparse(
    previous: &GreenNode,
    errors: &[SyntaxError],
    edit: &Edit,
    text: &str,
    options: &ParserOptions,
) -> Option<Reparsed> {
    reparse_with_cost_guards(previous, errors, edit, text, options, CostGuards::Enforced)
}

/// Exercise fragment correctness independently of the window-size cutoff.
#[doc(hidden)]
pub fn reparse_with_cost_guards(
    previous: &GreenNode,
    errors: &[SyntaxError],
    edit: &Edit,
    text: &str,
    options: &ParserOptions,
    cost_guards: CostGuards,
) -> Option<Reparsed> {
    reparse_with(
        previous,
        errors,
        edit,
        text,
        options,
        cost_guards,
        &parse_fragment,
    )
}

fn reparse_with(
    previous: &GreenNode,
    errors: &[SyntaxError],
    edit: &Edit,
    text: &str,
    options: &ParserOptions,
    cost_guards: CostGuards,
    parse: &impl super::reparse::BlockParse,
) -> Option<Reparsed> {
    let mut options = Cow::Borrowed(options);
    if options.refdef_labels.is_none() {
        let labels = if options.extensions.reference_links && text.contains("]:") {
            definition_labels(SyntaxNode::new_root(previous.clone())).collect()
        } else {
            HashSet::new()
        };
        options.to_mut().refdef_labels = Some(Arc::new(labels));
    }
    let result = super::reparse::reparse_attempt(
        previous,
        errors,
        edit,
        text,
        &options,
        cost_guards,
        parse,
    )?;
    // A distant edit can expose or hide a definition by changing its block
    // (for example, closing a code fence). Compare recognized definitions on
    // either side of the splice before retaining inlines with the old labels.
    let (start, new_end) = result.reparse_range;
    if options.extensions.reference_links
        && !matches!(result.strategy, ReparseStrategy::Token)
        && (text.get(start..new_end)?.contains("]:")
            || options
                .refdef_labels
                .as_ref()
                .is_some_and(|set| !set.is_empty()))
    {
        let old_end = new_end.checked_add_signed(-edit.delta())?;
        if labels_in_range(previous, start..old_end)
            != labels_in_range(&result.green, start..new_end)
        {
            return None;
        }
    }
    super::verify::assert_matches_full_parse(&result, text, &options, parse);
    Some(result)
}

fn labels_in_range(green: &GreenNode, range: Range<usize>) -> HashSet<String> {
    if range.is_empty() {
        return HashSet::new();
    }
    let root = SyntaxNode::new_root(green.clone());
    let start = rowan::TextSize::new(range.start as u32);
    root.child_or_token_at_range(rowan::TextRange::at(start, 1.into()))
        .into_iter()
        .flat_map(|first| std::iter::successors(Some(first), |child| child.next_sibling_or_token()))
        .take_while(|child| usize::from(child.text_range().start()) < range.end)
        .filter_map(rowan::NodeOrToken::into_node)
        .flat_map(definition_labels)
        .collect()
}

fn parse_fragment(
    text: &str,
    options: &ParserOptions,
    origin: ParseOrigin,
) -> Option<(SyntaxNode, Vec<SyntaxError>)> {
    parse_at(
        text,
        options,
        origin,
        html::ContinuationProbe::Anywhere,
        None,
    )
    .ok()
    .map(|(tree, errors, _)| (tree, errors))
}

/// Compare fragment work outside timed benchmark samples. The count includes
/// failed probes and excludes the full parse used by the debug oracle.
#[doc(hidden)]
pub fn measure_fragment_work(
    previous: &GreenNode,
    errors: &[SyntaxError],
    edit: &Edit,
    text: &str,
    options: &ParserOptions,
    experimental: bool,
) -> (Option<Reparsed>, usize) {
    let bytes = std::cell::Cell::new(0usize);
    let parse = |fragment: &str, options: &ParserOptions, origin| {
        bytes.set(bytes.get() + fragment.len());
        if experimental {
            parse_fragment(fragment, options, origin)
        } else {
            super::reparse::parse_current(fragment, options, origin)
        }
    };
    let run = if experimental {
        reparse_with
    } else {
        reparse_using
    };
    let result = run(
        previous,
        errors,
        edit,
        text,
        options,
        CostGuards::Enforced,
        &parse,
    );
    let oracle_bytes = if cfg!(debug_assertions) && result.is_some() {
        text.len()
    } else {
        0
    };
    (result, bytes.get() - oracle_bytes)
}
