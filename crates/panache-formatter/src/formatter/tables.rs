use super::FormatContext;
use super::smart::smart_token_text;
use crate::config::{Config, Dialect, WrapMode};
use crate::formatter::Formatter;
use crate::formatter::inline::{collapse_spaces, format_inline_node_with_spacing};
use crate::formatter::inline_layout::{byte_index_at_column, expand_tabs_from_column};
use crate::formatter::sentence_wrap::{ResolvedProfile, SentenceProfileCache, split_sentence_text};
use crate::syntax::{
    AstNode, GridTable, List, PipeTable, SyntaxKind, SyntaxNode, SyntaxToken, TableAlignment,
    TableCaption, TableCell, TableRowNode, text_without_line_prefixes,
};
use panache_parser::analyze_grid;
use panache_parser::grid_layout::{grid_char_width, grid_column_slice, grid_display_width};
use panache_parser::parser::blocks::tables::is_table_caption_start;
use panache_parser::parser::inlines::core::parse_inline_text_recursive;
use panache_parser::parser::inlines::sink::InlineSink;
use rowan::{GreenNodeBuilder, NodeOrToken};
use std::collections::BTreeSet;
use unicode_width::UnicodeWidthStr;

impl Formatter {
    pub(super) fn format_table(&mut self, node: &SyntaxNode, indent: usize) {
        match node.kind() {
            SyntaxKind::SIMPLE_TABLE => {
                log::trace!("Formatting simple table");
                self.output.push_str(&format_simple_table(
                    node,
                    &self.config,
                    &self.sentence_profile,
                    indent,
                ));

                if let Some(next) = node.next_sibling()
                    && super::utils::is_block_element(next.kind())
                    && !self.output.ends_with("\n\n")
                {
                    self.output.push('\n');
                }
            }
            SyntaxKind::MULTILINE_TABLE => self.output.push_str(&format_multiline_table(
                node,
                &self.config,
                &self.sentence_profile,
                indent,
            )),
            SyntaxKind::PIPE_TABLE => self.output.push_str(&format_pipe_table(
                node,
                &self.config,
                &self.sentence_profile,
                indent,
            )),
            SyntaxKind::GRID_TABLE => {
                if let Some(next) = node.next_sibling()
                    && self.is_grid_table_continuation_paragraph(&next)
                {
                    self.output.push_str(&node.text().to_string());
                    if !self.output.ends_with('\n') {
                        self.output.push('\n');
                    }
                    return;
                }
                self.output.push_str(&format_grid_table(
                    node,
                    &self.config,
                    &self.sentence_profile,
                    indent,
                ));
            }
            _ => unreachable!("format_table received a non-table node"),
        }
    }
}

/// Indent (in columns) assumed for table types that self-indent at the top
/// level (pipe, simple, multiline) when budgeting caption wrap width. The
/// actual block indent is `config.table_indent` (default 2, range 0--3); grid
/// tables instead honor the container indent threaded from the dispatcher so a
/// top-level grid sits at column 0 -- pandoc rejects an indented `+---+`
/// border. See `format_grid_table`.
const TABLE_BLOCK_INDENT: usize = 2;

/// Use the configured indent unless it would move the table into the last list item.
fn top_level_table_indent(node: &SyntaxNode, config: &FormatContext) -> usize {
    let mut prev = node.prev_sibling_or_token();
    while let Some(element) = &prev {
        if element.kind() == SyntaxKind::BLANK_LINE {
            prev = element.prev_sibling_or_token();
        } else {
            break;
        }
    }
    let Some(list) = prev.and_then(NodeOrToken::into_node).and_then(List::cast) else {
        return config.table_indent;
    };
    let Some(last_item) = list.items().last() else {
        return config.table_indent;
    };
    let continuation_indent = Formatter::calculate_list_item_content_indent(
        last_item.syntax(),
        Formatter::calculate_max_marker_width(list.syntax()),
        config.parser_extensions.four_space_rule,
        config.tab_width,
    );
    if config.table_indent >= continuation_indent {
        0
    } else {
        config.table_indent
    }
}

fn indent_simple_or_multiline_table(
    block: &str,
    node: &SyntaxNode,
    config: &FormatContext,
    indent: usize,
) -> String {
    let mut block_indent = if indent == 0 {
        top_level_table_indent(node, config)
    } else {
        config.table_indent + indent
    };

    // One leading space keeps a three-dash opening border from starting YAML metadata.
    if block_indent == 0
        && config.parser_extensions.yaml_metadata_block
        && block
            .lines()
            .next()
            .is_some_and(|line| line.trim_end() == "---")
    {
        block_indent = 1;
    }
    indent_table_block(block, block_indent)
}

fn table_lines_have_prefix(block: &str, prefix: &str) -> bool {
    block
        .lines()
        .filter(|line| !line.is_empty())
        .all(|line| line.starts_with(prefix))
}

fn indent_table_block(block: &str, indent: usize) -> String {
    if indent == 0 {
        return block.to_string();
    }
    let prefix = " ".repeat(indent);
    if table_lines_have_prefix(block, &prefix) {
        return block.to_string();
    }

    let mut output = String::with_capacity(block.len() + indent + 32);
    let mut line_start = 0;

    for (idx, ch) in block.char_indices() {
        if ch == '\n' {
            let line = &block[line_start..idx];
            if !line.is_empty() {
                output.push_str(&prefix);
            }
            output.push_str(line);
            output.push('\n');
            line_start = idx + 1;
        }
    }

    if line_start < block.len() {
        let line = &block[line_start..];
        if !line.is_empty() {
            output.push_str(&prefix);
        }
        output.push_str(line);
    }

    output
}

fn normalize_table_caption(caption_body: &str) -> String {
    let normalized_body = caption_body
        .lines()
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string();

    if normalized_body.is_empty() {
        ":".to_string()
    } else {
        format!(": {normalized_body}")
    }
}

fn collapse_ascii_whitespace(text: &str) -> String {
    text.split_ascii_whitespace().collect::<Vec<_>>().join(" ")
}

fn wrap_words_with_widths(words: &[&str], first_width: usize, rest_width: usize) -> Vec<String> {
    if words.is_empty() {
        return Vec::new();
    }

    let mut out = Vec::new();
    let mut current = String::new();
    let mut current_width = 0usize;
    let mut line_width = first_width.max(1);

    for word in words {
        let word_width = word.width();
        if current.is_empty() {
            current.push_str(word);
            current_width = word_width;
            continue;
        }

        if current_width + 1 + word_width > line_width {
            out.push(current);
            current = (*word).to_string();
            current_width = word_width;
            line_width = rest_width.max(1);
            continue;
        }

        current.push(' ');
        current.push_str(word);
        current_width += 1 + word_width;
    }

    if !current.is_empty() {
        out.push(current);
    }

    out
}

fn format_grid_cell_paragraph(text: &str, config: &FormatContext) -> String {
    let tree = crate::parser::parse(text, Some(config.parser_options()));
    let mut context = config.clone();
    context.punctuation = std::sync::Arc::new(super::smart::smart_text_map(&tree, config));
    let config = &context;
    let mut blocks = tree.children();
    let Some(paragraph) = blocks.next() else {
        return text.to_string();
    };
    if paragraph.kind() != SyntaxKind::PARAGRAPH || blocks.next().is_some() {
        return text.to_string();
    }

    let formatted = format_cell_content(&paragraph, config, false);
    if formatted.contains('\n') {
        text.to_string()
    } else {
        formatted
    }
}

fn grid_cell_is_reflowable(lines: &[String]) -> bool {
    let mut has_content = false;
    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        has_content = true;
        if trimmed.ends_with('\\') {
            return false;
        }
        if grid_cell_line_is_block_marker(trimmed) {
            return false;
        }
    }
    has_content
}

/// Detect a leading block-level marker that must not be reflowed into a
/// paragraph: a list bullet/number, blockquote, ATX heading, code fence, or a
/// nested pipe/grid line. `trimmed` must already be whitespace-trimmed.
fn grid_cell_line_is_block_marker(trimmed: &str) -> bool {
    let first = trimmed.split_whitespace().next().unwrap_or("");

    if matches!(first, "-" | "*" | "+") && trimmed.len() > first.len() {
        return true;
    }
    if is_ordered_list_marker(first) && trimmed.len() > first.len() {
        return true;
    }

    trimmed.starts_with('>')
        || trimmed.starts_with('#')
        || trimmed.starts_with("```")
        || trimmed.starts_with("~~~")
        || trimmed.starts_with('|')
        || trimmed.starts_with('+')
}

fn is_ordered_list_marker(token: &str) -> bool {
    let bytes = token.as_bytes();
    let Some((last, digits)) = bytes.split_last() else {
        return false;
    };
    !digits.is_empty() && digits.iter().all(u8::is_ascii_digit) && matches!(last, b'.' | b')')
}

/// Reflow a single grid cell (its lines across one row group) to `width`, or --
/// when the content carries block structure -- keep it verbatim after dropping
/// leading/trailing blank lines. Column widths are load-bearing, so `width` is
/// the target for multiline prose; normalized single lines may widen later.
fn reflow_or_trim_grid_cell(lines: &[String], width: usize, config: &FormatContext) -> Vec<String> {
    let first = lines.iter().position(|l| !l.trim().is_empty());
    let last = lines.iter().rposition(|l| !l.trim().is_empty());
    let original = match (first, last) {
        (Some(f), Some(l)) => lines[f..=l].to_vec(),
        _ => return Vec::new(),
    };
    if width > 0 && grid_cell_is_reflowable(lines) {
        let options = config.parser_options();
        let text = original.join("\n");
        let tree = panache_parser::parser::Parser::new_fragment(&text, &options).parse();
        let paragraphs: Vec<_> = tree
            .children()
            .filter(|node| node.kind() != SyntaxKind::BLANK_LINE)
            .collect();
        if paragraphs
            .iter()
            .any(|node| node.kind() != SyntaxKind::PARAGRAPH)
        {
            return original;
        }
        let mut out = Vec::new();
        for paragraph in &paragraphs {
            let raw = paragraph.text().to_string();
            let lines: Vec<_> = raw
                .trim_end_matches('\n')
                .lines()
                .map(str::to_string)
                .collect();
            // A literal spanning source lines cannot safely be flattened.
            if super::table_conversion::reflow_inline_cell(
                &lines,
                width,
                config,
                grid_display_width,
            )
            .is_none()
            {
                return original;
            }
            let normalized = format_grid_cell_paragraph(&lines.join(" "), config);
            let wrapped = if lines.len() == 1 {
                vec![normalized]
            } else {
                let Some(wrapped) = super::table_conversion::reflow_inline_cell(
                    &[normalized],
                    width,
                    config,
                    grid_display_width,
                ) else {
                    return original;
                };
                wrapped
            };
            if !out.is_empty() {
                out.push(String::new());
            }
            out.extend(wrapped);
        }
        // Wrapping may place a block marker at the beginning of a line.
        let candidate = out.join("\n");
        let parsed = panache_parser::parser::Parser::new_fragment(&candidate, &options).parse();
        let blocks: Vec<_> = parsed
            .children()
            .filter(|node| node.kind() != SyntaxKind::BLANK_LINE)
            .collect();
        if blocks.len() == paragraphs.len()
            && blocks
                .iter()
                .all(|node| node.kind() == SyntaxKind::PARAGRAPH)
        {
            return out;
        }
    }
    original
}

/// Re-pack grid table cells within each row group: drop blank padding lines and
/// reflow plain-prose cells to their fixed column width.
///
/// The line-per-row grid model stores each physical `| ... |` line as its own
/// logical row, so a multi-line cell is spread across several rows sharing one
/// `row_groups` id. Here we regroup those physical lines into per-column cells,
/// reflow/trim each cell, then redistribute the result back into physical lines.
/// Column widths never shrink (pandoc maps grid widths to relative output
/// widths), but inline normalization may grow them. Cells with block content or
/// hard line breaks stay verbatim.
fn reflow_grid_table_cells(table_data: &mut GridTableData, config: &FormatContext) {
    let num_cols = table_data
        .column_widths
        .len()
        .max(table_data.rows.iter().map(Vec::len).max().unwrap_or(0));
    if num_cols == 0 {
        return;
    }

    let content_widths = calculate_grid_column_widths(&table_data.rows);
    let targets: Vec<usize> = (0..num_cols)
        .map(|col| {
            content_widths
                .get(col)
                .copied()
                .unwrap_or(0)
                .max(table_data.column_widths.get(col).copied().unwrap_or(0))
        })
        .collect();

    let mut new_rows: Vec<Vec<String>> = Vec::new();
    let mut new_sections: Vec<GridRowSection> = Vec::new();
    let mut new_groups: Vec<usize> = Vec::new();

    let mut start = 0;
    while start < table_data.rows.len() {
        let group = table_data.row_groups.get(start).copied();
        let section = table_data
            .row_sections
            .get(start)
            .copied()
            .unwrap_or(GridRowSection::Body);
        let mut end = start;
        while end < table_data.rows.len() && table_data.row_groups.get(end).copied() == group {
            end += 1;
        }

        let mut cols: Vec<Vec<String>> = Vec::with_capacity(num_cols);
        for (col, &target) in targets.iter().enumerate() {
            let lines: Vec<String> = (start..end)
                .map(|r| table_data.rows[r].get(col).cloned().unwrap_or_default())
                .collect();
            cols.push(reflow_or_trim_grid_cell(&lines, target, config));
        }

        let line_count = cols.iter().map(Vec::len).max().unwrap_or(0).max(1);
        let group_id = group.unwrap_or(0);
        for line_idx in 0..line_count {
            let row: Vec<String> = (0..num_cols)
                .map(|col| cols[col].get(line_idx).cloned().unwrap_or_default())
                .collect();
            new_rows.push(row);
            new_sections.push(section);
            new_groups.push(group_id);
        }

        start = end;
    }

    table_data.rows = new_rows;
    table_data.row_sections = new_sections;
    table_data.row_groups = new_groups;
}

fn split_sentences(text: &str, profile: ResolvedProfile<'_>) -> Vec<String> {
    split_sentence_text(text, profile)
}

fn format_table_caption_with_language(
    caption_text: &str,
    config: &FormatContext,
    profile: ResolvedProfile<'_>,
    indent: usize,
) -> String {
    const CAPTION_PREFIX: &str = ": ";
    const CAPTION_HANGING_INDENT: &str = "  ";

    let Some(rest) = caption_text
        .strip_prefix(':')
        .or_else(|| caption_text.strip_prefix("Table:"))
        .or_else(|| caption_text.strip_prefix("table:"))
    else {
        return caption_text.to_string();
    };
    let body = rest.trim();
    if body.is_empty() {
        return ":".to_string();
    }

    let wrap_mode = config.wrap.clone().unwrap_or(WrapMode::Reflow);
    let available_width = config.line_width.saturating_sub(TABLE_BLOCK_INDENT).max(1);

    match wrap_mode {
        WrapMode::Preserve => format!(": {body}"),
        WrapMode::Reflow => {
            let normalized = collapse_ascii_whitespace(body);
            let words: Vec<&str> = normalized.split_ascii_whitespace().collect();
            let first_width = available_width
                .saturating_sub(CAPTION_PREFIX.width())
                .max(1);
            let rest_width = available_width
                .saturating_sub(CAPTION_HANGING_INDENT.width())
                .max(1);
            let wrapped = wrap_words_with_widths(&words, first_width, rest_width);
            if wrapped.is_empty() {
                ":".to_string()
            } else {
                let mut out = String::new();
                out.push_str(CAPTION_PREFIX);
                out.push_str(&wrapped[0]);
                for line in wrapped.iter().skip(1) {
                    out.push('\n');
                    out.push_str(CAPTION_HANGING_INDENT);
                    out.push_str(line);
                }
                out
            }
        }
        WrapMode::Sentence
        | WrapMode::SentenceWrap
        | WrapMode::Semantic
        | WrapMode::SemanticWrap => {
            let lines = if wrap_mode.wraps_sentences_to_width() {
                let width = config.line_width.saturating_sub(
                    config.table_quote_prefix.unwrap_or(indent) + CAPTION_HANGING_INDENT.width(),
                );
                let tree =
                    panache_parser::parser::Parser::new_fragment(body, &config.parser_options())
                        .parse();
                if let Some(paragraph) = tree.first_child().filter(|child| {
                    child.kind() == SyntaxKind::PARAGRAPH && child.text_range() == tree.text_range()
                }) {
                    // Caption text already carries the document punctuation edits.
                    let fragment_config = FormatContext::from(config.config.clone());
                    super::inline_layout::wrapped_lines_with_profile(
                        &fragment_config,
                        profile,
                        &paragraph,
                        &[width],
                        &|inline| super::inline::format_inline_node(inline, &fragment_config),
                        if wrap_mode == WrapMode::SemanticWrap {
                            super::inline_layout::WrapStrategy::ParagraphSemantic
                        } else {
                            super::inline_layout::WrapStrategy::ParagraphSentence
                        },
                    )
                } else {
                    body.lines().map(str::to_owned).collect()
                }
            } else {
                split_sentences(&collapse_ascii_whitespace(body), profile)
            };
            if lines.is_empty() {
                ":".to_string()
            } else {
                let mut out = String::new();
                out.push_str(CAPTION_PREFIX);
                out.push_str(&lines[0]);
                for line in lines.iter().skip(1) {
                    out.push('\n');
                    out.push_str(CAPTION_HANGING_INDENT);
                    out.push_str(line);
                }
                out
            }
        }
    }
}

fn format_table_caption(
    caption_text: &str,
    config: &FormatContext,
    node: &SyntaxNode,
    sentence_profile: &SentenceProfileCache,
    indent: usize,
) -> String {
    let profile = sentence_profile.for_wrap_mode(node, config);
    format_table_caption_with_language(caption_text, config, profile, indent)
}

fn extract_table_caption_content(caption_node: &SyntaxNode, config: &FormatContext) -> String {
    let caption_body: String = caption_node
        .descendants_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|token| {
            !matches!(
                token.kind(),
                SyntaxKind::LINE_PREFIX | SyntaxKind::TABLE_CAPTION_PREFIX
            )
        })
        .map(|token| smart_token_text(&token, config).into_owned())
        .collect();
    normalize_table_caption(&caption_body)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alignment {
    Left,
    Right,
    Center,
    Default,
}

struct TableData {
    rows: Vec<Vec<String>>,     // All rows including header
    alignments: Vec<Alignment>, // Column alignments
    caption: Option<String>,    // Optional caption text
    has_header: bool,           // True if table has a header row
}

/// Format cell content, handling both TEXT tokens and inline elements.
///
/// With `collapse_ws`, whitespace runs in prose, including nested inline
/// markup, collapse to a single space. Literal content keeps its spacing.
/// Simple and pipe tables opt in; multiline tables must retain source offsets
/// until their cells have been sliced, then reflow within the original widths.
fn format_cell_content(node: &SyntaxNode, config: &FormatContext, collapse_ws: bool) -> String {
    let mut result = String::new();

    for child in node.children_with_tokens() {
        match child {
            NodeOrToken::Token(token) => {
                if token.kind() == SyntaxKind::TEXT
                    || token.kind() == SyntaxKind::NEWLINE
                    || token.kind() == SyntaxKind::HARD_LINE_BREAK
                    || token.kind() == SyntaxKind::ESCAPED_CHAR
                    || token.kind() == SyntaxKind::NONBREAKING_SPACE
                {
                    if collapse_ws && token.kind() == SyntaxKind::TEXT {
                        result.push_str(&collapse_spaces(&smart_token_text(&token, config)));
                    } else {
                        result.push_str(&smart_token_text(&token, config));
                    }
                }
            }
            NodeOrToken::Node(node) => {
                result.push_str(&format_inline_node_with_spacing(&node, config, collapse_ws));
            }
        }
    }

    result
}

/// Extract cell contents from TABLE_CELL nodes if present, otherwise fall back to text splitting
fn extract_row_cells(
    row_node: &SyntaxNode,
    config: &FormatContext,
    collapse_ws: bool,
) -> Vec<String> {
    let mut cells = Vec::new();

    let has_table_cells = row_node
        .children()
        .any(|child| child.kind() == SyntaxKind::TABLE_CELL);

    if has_table_cells {
        for child in row_node.children() {
            if child.kind() == SyntaxKind::TABLE_CELL {
                cells.push(format_cell_content(&child, config, collapse_ws));
            }
        }
    }

    cells
}

/// Byte length of the container prefix at the start of `node` — its
/// leading run of `LINE_PREFIX` tokens.
///
/// A table nested in a container carries its own prefix on every line it
/// owns, but the *first* line's prefix belongs to the enclosing container
/// and so sits outside the table node. Column geometry excludes these
/// prefixes, so the header would otherwise be measured from a different
/// origin than the separator and rows.
fn container_prefix_len(node: &SyntaxNode) -> usize {
    node.children_with_tokens()
        .map_while(|el| {
            el.into_token()
                .filter(|t| t.kind() == SyntaxKind::LINE_PREFIX)
                .map(|t| t.text().len())
        })
        .sum()
}

fn text_without_prefixes(node: &SyntaxNode, render_node: impl Fn(&SyntaxNode) -> String) -> String {
    let mut out = String::new();
    for element in node.children_with_tokens() {
        match element {
            NodeOrToken::Token(token) => {
                if token.kind() != SyntaxKind::LINE_PREFIX {
                    out.push_str(token.text());
                }
            }
            NodeOrToken::Node(child) => {
                out.push_str(&render_node(&child));
            }
        }
    }
    out
}

fn raw_text_without_prefixes(node: &SyntaxNode) -> String {
    text_without_prefixes(node, |child| child.text().to_string())
}

fn separator_marker_tokens(separator: &SyntaxNode) -> impl Iterator<Item = SyntaxToken> {
    separator
        .children_with_tokens()
        .filter_map(|el| el.into_token())
        .filter(|t| {
            matches!(
                t.kind(),
                SyntaxKind::TABLE_SEP_DELIM
                    | SyntaxKind::TABLE_SEP_DASHES
                    | SyntaxKind::TABLE_SEP_EQUALS
                    | SyntaxKind::TABLE_SEP_COLON
                    | SyntaxKind::TABLE_SEP_WHITESPACE
            )
        })
}

fn separator_segments(separator: &SyntaxNode) -> Vec<Vec<SyntaxToken>> {
    let mut segs: Vec<Vec<SyntaxToken>> = vec![Vec::new()];
    for t in separator_marker_tokens(separator) {
        if t.kind() == SyntaxKind::TABLE_SEP_DELIM {
            segs.push(Vec::new());
        } else {
            segs.last_mut().unwrap().push(t);
        }
    }
    segs
}

fn extract_alignments(separator: &SyntaxNode) -> Vec<Alignment> {
    let mut alignments = Vec::new();

    for seg in separator_segments(separator) {
        let non_ws = |t: &&SyntaxToken| t.kind() != SyntaxKind::TABLE_SEP_WHITESPACE;
        let Some(first) = seg.iter().find(non_ws) else {
            continue;
        };
        let last = seg.iter().rev().find(non_ws).unwrap();

        let starts_colon = first.kind() == SyntaxKind::TABLE_SEP_COLON;
        let ends_colon = last.kind() == SyntaxKind::TABLE_SEP_COLON;

        let alignment = match (starts_colon, ends_colon) {
            (true, true) => Alignment::Center,
            (true, false) => Alignment::Left,
            (false, true) => Alignment::Right,
            (false, false) => Alignment::Default,
        };

        alignments.push(alignment);
    }

    alignments
}

fn split_row(row_text: &str) -> Vec<String> {
    let trimmed = row_text.trim();
    let cells: Vec<&str> = trimmed.split('|').collect();

    cells
        .iter()
        .enumerate()
        .filter_map(|(i, cell)| {
            let cell = cell.trim();
            if (i == 0 || i == cells.len() - 1) && cell.is_empty() {
                None
            } else {
                Some(cell.to_string())
            }
        })
        .collect()
}

fn extract_pipe_table_data(node: &SyntaxNode, config: &FormatContext) -> TableData {
    let mut rows = Vec::new();
    let mut alignments = Vec::new();
    let mut caption = None;

    for child in node.children() {
        match child.kind() {
            SyntaxKind::TABLE_CAPTION => {
                let caption_text = extract_table_caption_content(&child, config);
                if caption.is_none() {
                    caption = Some(caption_text);
                }
            }
            SyntaxKind::TABLE_SEPARATOR => {
                alignments = extract_alignments(&child);
            }
            SyntaxKind::TABLE_HEADER | SyntaxKind::TABLE_ROW => {
                let cells = extract_row_cells(&child, config, true);
                let cells = if cells.is_empty() {
                    split_row(&format_cell_content(&child, config, true))
                } else {
                    cells
                };
                rows.push(cells);
            }
            _ => {}
        }
    }

    TableData {
        rows,
        alignments,
        caption,
        has_header: true, // Pipe tables always have headers
    }
}

fn pipe_cell_width(cell: &str) -> usize {
    cell.lines().map(UnicodeWidthStr::width).max().unwrap_or(0)
}

/// Calculate each column's width from physical lines, including opaque math
/// continuations. Summing across newlines would inflate the whole table.
pub(super) fn calculate_column_widths(rows: &[Vec<String>]) -> Vec<usize> {
    if rows.is_empty() {
        return Vec::new();
    }

    let num_cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    let mut widths = vec![3; num_cols]; // Minimum width of 3 for "---"

    for row in rows {
        for (col_idx, cell) in row.iter().enumerate() {
            if col_idx < num_cols {
                widths[col_idx] = widths[col_idx].max(pipe_cell_width(cell));
            }
        }
    }

    widths
}

/// Calculate the maximum width needed for each column (grid tables)
/// Grid tables don't have a minimum width constraint
fn calculate_grid_column_widths(rows: &[Vec<String>]) -> Vec<usize> {
    if rows.is_empty() {
        return Vec::new();
    }

    let num_cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    let mut widths = vec![0; num_cols];

    for row in rows {
        for (col_idx, cell) in row.iter().enumerate() {
            if col_idx < num_cols {
                widths[col_idx] = widths[col_idx].max(grid_display_width(cell));
            }
        }
    }

    widths
}

// Pandoc defaults to this reader limit, independently of our wrapping width.
const PANDOC_READER_COLUMNS: usize = 72;

/// Measure source fields before trimming cell padding. Pandoc uses their
/// widths to decide whether the separator proportions control rendered widths.
fn pipe_row_source_widths(row: &TableRowNode, config: &FormatContext) -> Vec<usize> {
    let mut widths = Vec::new();
    let mut source_column = 0;
    let mut field_width = 0;
    let mut in_field = false;
    let mut has_cell = false;

    for element in row.syntax().children_with_tokens() {
        match element {
            NodeOrToken::Node(node) => {
                let source = node.text().to_string();
                let expanded = expand_tabs_from_column(&source, config.tab_width, source_column);
                source_column += expanded.chars().count();
                if TableCell::can_cast(node.kind()) {
                    field_width += expanded.width();
                    in_field = true;
                    has_cell = true;
                }
            }
            NodeOrToken::Token(token) => {
                if token.kind() == SyntaxKind::NEWLINE {
                    break;
                }
                let expanded =
                    expand_tabs_from_column(token.text(), config.tab_width, source_column);
                source_column += expanded.chars().count();
                match token.kind() {
                    SyntaxKind::LINE_PREFIX => {}
                    SyntaxKind::TEXT if token.text() == "|" => {
                        if has_cell {
                            widths.push(field_width);
                        }
                        field_width = 0;
                        in_field = true;
                        has_cell = false;
                    }
                    _ if in_field => field_width += expanded.width(),
                    _ => {}
                }
            }
        }
    }
    if has_cell {
        widths.push(field_width);
    }
    widths
}

struct PipeTableLayout {
    cell_widths: Vec<usize>,
    separator_widths: Vec<usize>,
    align_columns: bool,
    explicit_widths: bool,
}

impl PipeTableLayout {
    fn new(rows: &[Vec<String>]) -> Self {
        let cell_widths = calculate_column_widths(rows);
        Self {
            separator_widths: cell_widths.clone(),
            cell_widths,
            align_columns: true,
            explicit_widths: false,
        }
    }

    fn set_explicit_widths(&mut self, separator_widths: Vec<usize>) {
        self.explicit_widths = true;
        let formatted_width = self.formatted_width_with(&separator_widths);
        self.separator_widths = separator_widths;
        for (width, marker_width) in self.cell_widths.iter_mut().zip(&self.separator_widths) {
            *width = (*width).max(*marker_width);
        }
        // Keep Pandoc's explicit-width interpretation when the new separator
        // is shorter, even if the table's cell contents would otherwise fit.
        if let Some(width) = self.cell_widths.last_mut() {
            *width += (PANDOC_READER_COLUMNS + 1).saturating_sub(formatted_width);
        }
    }

    fn formatted_width_with(&self, markers: &[usize]) -> usize {
        self.cell_widths
            .iter()
            .zip(markers)
            .map(|(cell, marker)| (*cell).max(*marker))
            .sum::<usize>()
            + 3 * markers.len()
            + 1
    }
}

fn pipe_table_source_widths<'a>(
    table: &'a PipeTable,
    config: &'a FormatContext,
    markers: &[usize],
) -> impl Iterator<Item = usize> + 'a {
    let delimiters = markers.len() + 1;
    std::iter::once(markers.iter().sum::<usize>())
        .chain(
            table
                .all_rows()
                .map(|row| pipe_row_source_widths(&row, config).iter().sum()),
        )
        .map(move |width| width + delimiters)
}

fn pipe_table_layout(
    node: &SyntaxNode,
    config: &FormatContext,
    rows: &[Vec<String>],
) -> Option<PipeTableLayout> {
    let mut layout = PipeTableLayout::new(rows);
    if config.dialect() != Dialect::Pandoc {
        return Some(layout);
    }
    let table = PipeTable::cast(node.clone())?;
    let separator = table.separator()?;
    let marker_widths: Vec<usize> = crate::syntax::separator_column_segments(&separator)
        .into_iter()
        .map(|segment| {
            segment
                .iter()
                .filter(|token| token.kind() != SyntaxKind::TABLE_SEP_WHITESPACE)
                .map(|token| token.text().len())
                .sum()
        })
        .collect();
    let cols = marker_widths.len();
    let wide_source = pipe_table_source_widths(&table, config, &marker_widths)
        .any(|width| width > PANDOC_READER_COLUMNS);

    if wide_source {
        // Padding may change, but the dash/colon counts encode the proportions.
        layout.set_explicit_widths(marker_widths);
    } else if layout.cell_widths.iter().sum::<usize>() + 3 * cols + 1 > PANDOC_READER_COLUMNS {
        // Aligning individually narrow rows can introduce explicit widths.
        // Even without padding, growing literal content might not fit safely.
        if rows.iter().any(|row| {
            row.iter().map(|cell| pipe_cell_width(cell)).sum::<usize>() + cols + 1
                > PANDOC_READER_COLUMNS
        }) {
            return None;
        }
        layout.align_columns = false;
        layout.separator_widths = marker_widths;
    }
    Some(layout)
}

/// Align a pipe table that ordinary formatting keeps compact to preserve
/// Pandoc's automatic widths. The aligned output assigns explicit widths.
/// Returns only the rows and separator, with LF endings and no container
/// prefixes. The caller preserves the caption and surrounding content.
pub fn align_pipe_table(table: &PipeTable, config: &Config) -> Option<String> {
    let config = FormatContext::from(config.clone());
    let node = table.syntax();
    let (data, layout) = pipe_table_rewrite_data(node, &config)?;
    if layout.align_columns {
        return None;
    }
    let layout = PipeTableLayout::new(&data.rows);
    Some(write_pipe_table_rewrite(node, &config, &data, &layout))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnWidthDistribution {
    Even,
    VisibleContent,
}

/// Return the changed width distributions for a pipe table that already has
/// explicit Pandoc widths. The output follows the same contract as
/// [`align_pipe_table`], so the caller can replace only the table rows.
pub fn redistribute_pipe_table_widths(
    table: &PipeTable,
    config: &Config,
) -> Vec<(ColumnWidthDistribution, String)> {
    let config = FormatContext::from(config.clone());
    let node = table.syntax();
    let Some((data, layout)) = pipe_table_rewrite_data(node, &config) else {
        return Vec::new();
    };
    let cols = data.alignments.len();
    if !layout.explicit_widths || cols < 2 {
        return Vec::new();
    }
    let source_width = pipe_table_source_widths(table, &config, &layout.separator_widths)
        .max()
        .unwrap_or_default();
    let mut visible_widths = vec![1; cols]; // Give empty columns a share too.
    for row in table.all_rows() {
        for (width, cell) in visible_widths.iter_mut().zip(row.cells()) {
            *width = (*width).max(cell.visible_text().trim().width());
        }
    }
    [
        (ColumnWidthDistribution::Even, vec![3; cols]),
        (ColumnWidthDistribution::VisibleContent, visible_widths),
    ]
    .into_iter()
    .filter_map(|(distribution, mut widths)| {
        // Multiplying all marker lengths by the same factor preserves the ratio.
        let previous = &layout.separator_widths;
        if widths
            .iter()
            .zip(previous)
            .all(|(&new, &old)| new as u64 * previous[0] as u64 == old as u64 * widths[0] as u64)
        {
            return None;
        }
        let mut layout = PipeTableLayout::new(&data.rows);
        // A center separator needs at least three characters. Scale all
        // weights together so the smallest cells keep their proportions.
        let minimum = widths.iter().copied().min().unwrap_or(1);
        let scale = 3usize.div_ceil(minimum);
        for width in &mut widths {
            *width *= scale;
        }
        // Keep the table wide enough for Pandoc invocations using a larger
        // reader width. Encode this in the markers so a later format pass
        // retains it even when the cells themselves are short.
        if source_width > (PANDOC_READER_COLUMNS + 1).max(layout.formatted_width_with(&widths)) {
            let marker_budget = source_width.saturating_sub(3 * cols + 1);
            let scale = marker_budget.div_ceil(widths.iter().sum());
            for width in &mut widths {
                *width *= scale;
            }
        }
        layout.set_explicit_widths(widths);
        Some((
            distribution,
            write_pipe_table_rewrite(node, &config, &data, &layout),
        ))
    })
    .collect()
}

fn pipe_table_rewrite_data(
    node: &SyntaxNode,
    config: &FormatContext,
) -> Option<(TableData, PipeTableLayout)> {
    if config.dialect() != Dialect::Pandoc {
        return None;
    }
    let mut data = extract_pipe_table_data(node, config);
    if !pad_pipe_rows(&mut data) {
        return None;
    }
    let layout = pipe_table_layout(node, config, &data.rows)?;
    Some((data, layout))
}

fn pad_pipe_rows(data: &mut TableData) -> bool {
    let cols = data.alignments.len();
    if cols > 0 {
        if data.rows.iter().any(|row| row.len() > cols) {
            return false;
        }
        for row in &mut data.rows {
            row.resize(cols, String::new());
        }
    }
    true
}

fn write_pipe_table_rewrite(
    node: &SyntaxNode,
    config: &FormatContext,
    data: &TableData,
    layout: &PipeTableLayout,
) -> String {
    let mut rows = String::new();
    write_pipe_table_rows(&mut rows, data, layout);
    if node
        .parent()
        .is_some_and(|parent| parent.kind() == SyntaxKind::DOCUMENT)
    {
        rows = indent_table_block(&rows, top_level_table_indent(node, config));
    }
    rows
}

/// Format a pipe table with consistent alignment and padding
pub(super) fn format_pipe_table(
    node: &SyntaxNode,
    config: &FormatContext,
    sentence_profile: &SentenceProfileCache,
    indent: usize,
) -> String {
    let mut table_data = extract_pipe_table_data(node, config);
    let mut output = String::new();

    if table_data.rows.is_empty() {
        return indent_table_block(&text_without_line_prefixes(node), indent);
    }

    if !pad_pipe_rows(&mut table_data) {
        return indent_table_block(&text_without_line_prefixes(node), indent);
    }

    let Some(layout) = pipe_table_layout(node, config, &table_data.rows) else {
        return indent_table_block(&text_without_line_prefixes(node), indent);
    };

    write_pipe_table_rows(&mut output, &table_data, &layout);
    if let Some(ref caption_text) = table_data.caption {
        let formatted_caption = format_table_caption(
            caption_text,
            config,
            node,
            sentence_profile,
            if indent == 0 {
                top_level_table_indent(node, config)
            } else {
                indent
            },
        );
        place_table_caption(&mut output, &formatted_caption, node);
    }
    let block_indent = if indent == 0 {
        top_level_table_indent(node, config)
    } else {
        indent
    };
    indent_table_block(&output, block_indent)
}

fn write_pipe_table_rows(output: &mut String, table_data: &TableData, layout: &PipeTableLayout) {
    for (row_idx, row) in table_data.rows.iter().enumerate() {
        let padding = if !layout.align_columns
            && row.iter().map(|cell| pipe_cell_width(cell)).sum::<usize>() + 3 * row.len() + 1
                > PANDOC_READER_COLUMNS
        {
            ""
        } else {
            " "
        };
        output.push('|');
        let mut column = 1;

        for (col_idx, cell) in row.iter().enumerate() {
            let cell_width = pipe_cell_width(cell);
            let width = if layout.align_columns {
                layout.cell_widths.get(col_idx).copied().unwrap_or(3)
            } else {
                cell_width
            };
            let alignment = table_data
                .alignments
                .get(col_idx)
                .copied()
                .unwrap_or(Alignment::Default);

            output.push_str(padding);
            column += padding.len();
            let cell_start = column;

            let total_padding = width.saturating_sub(cell_width);

            let leading_padding = if row_idx == 0 {
                0
            } else {
                match alignment {
                    Alignment::Left | Alignment::Default => 0,
                    Alignment::Right => total_padding,
                    Alignment::Center => total_padding / 2,
                }
            };

            output.extend(std::iter::repeat_n(' ', leading_padding));
            output.push_str(cell);
            column = cell
                .rsplit_once('\n')
                .map_or(column + leading_padding + cell_width, |(_, last)| {
                    last.width()
                });
            // A math newline resets the physical column. Align the delimiter
            // from that final line without inserting padding into the body.
            let trailing_padding = (cell_start + width).saturating_sub(column);
            output.extend(std::iter::repeat_n(' ', trailing_padding));
            output.push_str(padding);
            output.push('|');
            column += trailing_padding + padding.len() + 1;
        }

        output.push('\n');

        if row_idx == 0 {
            output.push('|');

            for (col_idx, width) in layout.separator_widths.iter().enumerate() {
                let alignment = table_data
                    .alignments
                    .get(col_idx)
                    .copied()
                    .unwrap_or(Alignment::Default);

                output.push(' ');

                let separator = match alignment {
                    Alignment::Left => format!(":{:-<width$}", "", width = width - 1),
                    Alignment::Right => format!("{:->width$}:", "", width = width - 1),
                    Alignment::Center => format!(":{:-<width$}:", "", width = width - 2),
                    Alignment::Default => format!("{:-<width$}", "", width = width),
                };

                output.push_str(&separator);
                if layout.align_columns {
                    let padding = layout.cell_widths[col_idx].saturating_sub(*width);
                    output.extend(std::iter::repeat_n(' ', padding));
                }
                output.push_str(" |");
            }

            output.push('\n');
        }
    }
}

/// Format a grid table with row spans and/or column spans in one canonical
/// layout pass. Replaces both the old rowspan passthrough (which emitted
/// separators verbatim and *guessed* alignment with data-specific hacks) and
/// the line-by-line colspan engine.
///
/// The canonical column/row grid comes from the shared `analyze_grid` pass —
/// the same one the pandoc-native projector uses, so both agree on where the
/// boundaries are. Each source line is then re-emitted on that grid: its marker
/// skeleton (`+`/`|` per boundary) and each segment's role (a `-`/`=`/`:` cell
/// edge, a rowspan-interior blank, or a content cell) are read from the source
/// and only the lengths/padding are recomputed from `widths`. Reading the
/// skeleton from the source — rather than reconstructing it from the cell
/// tiling — keeps colspan dash runs continuous, rowspan interiors blank, and
/// `|` vertical edges intact, and it handles hybrid lines that carry
/// rowspan-cell text alongside a sub-row separator. Column widths floor to the
/// source border widths (preserved, not shrunk to content -- grid widths carry
/// relative-width meaning, see #323) and grow only to fit content, and alignment
/// is read from the alignment-bearing separator's colons rather than guessed.
fn format_unified_spanning_grid_table(
    raw_table: &str,
    node: &SyntaxNode,
    config: &FormatContext,
    profile: ResolvedProfile<'_>,
    indent: usize,
) -> String {
    let mut raw_lines: Vec<&str> = raw_table.lines().collect();
    while raw_lines.last().is_some_and(|l| l.trim().is_empty()) {
        raw_lines.pop();
    }

    let mut caption: Option<String> = None;
    let take_caption = |line: &str| -> Option<String> {
        let t = line.trim_start();
        t.strip_prefix(':')
            .or_else(|| t.strip_prefix("Table:"))
            .or_else(|| t.strip_prefix("table:"))
            .map(|rest| format!(": {}", rest.trim()))
    };
    if let Some(first) = raw_lines.first().copied()
        && let Some(cap) = take_caption(first)
    {
        caption = Some(cap);
        raw_lines.remove(0);
        while raw_lines.first().is_some_and(|l| l.trim().is_empty()) {
            raw_lines.remove(0);
        }
    }
    if caption.is_none()
        && let Some(last) = raw_lines.last().copied()
        && let Some(cap) = take_caption(last)
    {
        caption = Some(cap);
        raw_lines.pop();
        while raw_lines.last().is_some_and(|l| l.trim().is_empty()) {
            raw_lines.pop();
        }
    }

    if raw_lines.is_empty() {
        return indent_table_block(raw_table, indent);
    }

    let common_indent = raw_lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .map(|line| line.chars().take_while(|c| *c == ' ').count())
        .min()
        .unwrap_or(0);
    let lines: Vec<&str> = raw_lines
        .iter()
        .map(|l| dedent_line(l, common_indent))
        .collect();

    let Some(layout) = analyze_grid(&lines) else {
        return colspan_verbatim(&raw_lines, common_indent, indent);
    };
    let cols_pos = &layout.cols_pos;
    let row_seps = &layout.row_seps;
    let ncols = cols_pos.len() - 1;
    let nrows = row_seps.len() - 1;
    if ncols == 0 || nrows == 0 {
        return colspan_verbatim(&raw_lines, common_indent, indent);
    }
    let idx_of = |pos: usize| -> Option<usize> { cols_pos.iter().position(|&b| b == pos) };

    let sep_lines: BTreeSet<usize> = layout.full_seps.iter().copied().collect();

    let line_markers = |line: &str| -> Option<Vec<(usize, char)>> {
        let mut markers = Vec::new();
        let mut column = 0;
        for ch in line.chars() {
            if (ch == '+' || ch == '|')
                && let Some(index) = idx_of(column)
            {
                markers.push((index, ch));
            }
            column += grid_char_width(ch);
        }
        if markers.first().map(|&(k, _)| k) != Some(0)
            || markers.last().map(|&(k, _)| k) != Some(ncols)
        {
            return None;
        }
        Some(markers)
    };

    enum Seg {
        Dash(char),
        Blank,
        Content,
    }
    let seg_role = |seg: &str, left: char, right: char| -> Seg {
        // Cell punctuation is content unless it forms an unbroken edge
        // between corners, including on hybrid rowspan separator lines.
        if left == '+'
            && right == '+'
            && !seg.is_empty()
            && seg.chars().all(|c| matches!(c, '-' | '=' | ':'))
        {
            Seg::Dash(if seg.contains('=') { '=' } else { '-' })
        } else if seg.chars().all(|c| c == ' ') {
            Seg::Blank
        } else {
            Seg::Content
        }
    };

    let mut widths: Vec<usize> = (0..ncols)
        .map(|c| {
            cols_pos[c + 1]
                .saturating_sub(cols_pos[c])
                .saturating_sub(3)
        })
        .collect();
    let mut spanning: Vec<(usize, usize, usize)> = Vec::new();
    for line in &lines {
        let Some(markers) = line_markers(line) else {
            return colspan_verbatim(&raw_lines, common_indent, indent);
        };
        for win in markers.windows(2) {
            let (ka, ca) = win[0];
            let (kb, cb) = win[1];
            let seg = grid_column_slice(line, cols_pos[ka] + 1, cols_pos[kb]);
            if !matches!(seg_role(seg, ca, cb), Seg::Content) {
                continue;
            }
            let content = seg.strip_prefix(' ').unwrap_or(seg).trim_end();
            let w = grid_display_width(content);
            if kb - ka == 1 {
                widths[ka] = widths[ka].max(w);
            } else {
                spanning.push((ka, kb, w));
            }
        }
    }
    spanning.sort_by_key(|&(s, e, _)| e - s);
    for (s, e, need) in spanning {
        let span = e - s;
        let cap = colspan_interior(&widths[s..e]);
        if need > cap {
            let deficit = need - cap;
            let per = deficit / span;
            let rem = deficit % span;
            for (k, w) in widths[s..e].iter_mut().enumerate() {
                *w += per + usize::from(k < rem);
            }
        }
    }

    let align_phys = lines
        .iter()
        .enumerate()
        .find(|(p, l)| sep_lines.contains(p) && l.contains('='))
        .or_else(|| {
            lines
                .iter()
                .enumerate()
                .find(|(p, _)| sep_lines.contains(p))
        })
        .map(|(p, _)| p);
    let mut alignments = vec![Alignment::Default; ncols];
    if let Some(p) = align_phys {
        let body = lines[p];
        let segs = colspan_separator_segments(body);
        let marker_idx: Vec<usize> = body
            .chars()
            .enumerate()
            .filter(|&(_, c)| c == '+')
            .filter_map(|(i, _)| idx_of(i))
            .collect();
        for (seg, win) in segs.iter().zip(marker_idx.windows(2)) {
            for slot in &mut alignments[win[0]..win[1]] {
                *slot = *seg;
            }
        }
    }

    let mut out = String::new();
    for (p, line) in lines.iter().enumerate() {
        let Some(markers) = line_markers(line) else {
            return colspan_verbatim(&raw_lines, common_indent, indent);
        };
        let emit_align = align_phys == Some(p);
        out.push(markers[0].1);
        for win in markers.windows(2) {
            let (ka, ca) = win[0];
            let (kb, cb) = win[1];
            let interior = colspan_interior(&widths[ka..kb]);
            let seg = grid_column_slice(line, cols_pos[ka] + 1, cols_pos[kb]);
            match seg_role(seg, ca, cb) {
                Seg::Dash(fill) => out.push_str(&render_separator_segment(
                    interior,
                    fill,
                    alignments[ka],
                    emit_align,
                )),
                Seg::Blank => out.push_str(&" ".repeat(interior + 2)),
                Seg::Content => {
                    // Only the first space belongs to the grid margin. Keep
                    // cell indentation and encode alignment in the border.
                    let content = seg.strip_prefix(' ').unwrap_or(seg).trim_end();
                    out.push(' ');
                    out.push_str(content);
                    out.push_str(&" ".repeat(interior.saturating_sub(grid_display_width(content))));
                    out.push(' ');
                }
            }
            out.push(cb);
        }
        out.push('\n');
    }

    if let Some(caption) = caption {
        let caption = format_table_caption_with_language(&caption, config, profile, indent);
        place_table_caption(&mut out, &caption, node);
    }
    indent_table_block(&out, indent)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GridRowSection {
    Header,
    Body,
    Footer,
}

struct GridTableData {
    rows: Vec<Vec<String>>,
    row_sections: Vec<GridRowSection>,
    row_groups: Vec<usize>,
    alignments: Vec<Alignment>,
    caption: Option<String>,
    /// Per-column content widths derived from the source `+---+` separators.
    /// Grid column widths are load-bearing (pandoc maps them to relative output
    /// widths), so they are preserved as a floor rather than recomputed from
    /// content. See `format_grid_table`.
    column_widths: Vec<usize>,
}

fn extract_grid_table_data(
    node: &SyntaxNode,
    layout: &panache_parser::GridLayout,
    config: &FormatContext,
) -> Option<GridTableData> {
    let grid = GridTable::cast(node.clone())?;
    let sections: Vec<_> = node
        .children()
        .filter_map(|child| match child.kind() {
            SyntaxKind::TABLE_HEADER => Some(GridRowSection::Header),
            SyntaxKind::TABLE_ROW => Some(GridRowSection::Body),
            SyntaxKind::TABLE_FOOTER => Some(GridRowSection::Footer),
            _ => None,
        })
        .collect();
    let count = layout.cols_pos.len() - 1;
    if sections.len() + 1 != layout.row_seps.len() || layout.cells.len() != sections.len() * count {
        return None;
    }
    let mut cells = vec![vec![Vec::new(); count]; sections.len()];
    for cell in &layout.cells {
        cells[cell.start_row][cell.start_col] = cell.content.lines().map(str::to_string).collect();
    }
    let mut rows = Vec::new();
    let mut row_sections = Vec::new();
    let mut row_groups = Vec::new();
    for (group, cells) in cells.into_iter().enumerate() {
        for line in 0..cells.iter().map(Vec::len).max().unwrap_or(0).max(1) {
            rows.push(
                cells
                    .iter()
                    .map(|cell| cell.get(line).cloned().unwrap_or_default())
                    .collect(),
            );
            row_sections.push(sections[group]);
            row_groups.push(group);
        }
    }
    Some(GridTableData {
        rows,
        row_sections,
        row_groups,
        alignments: grid
            .alignments()
            .into_iter()
            .map(|alignment| match alignment {
                TableAlignment::Default => Alignment::Default,
                TableAlignment::Left => Alignment::Left,
                TableAlignment::Center => Alignment::Center,
                TableAlignment::Right => Alignment::Right,
            })
            .collect(),
        caption: grid
            .caption()
            .map(|caption| extract_table_caption_content(caption.syntax(), config)),
        column_widths: layout
            .cols_pos
            .windows(2)
            .map(|cols| (cols[1] - cols[0]).saturating_sub(3))
            .collect(),
    })
}

/// Interior width (excluding the single padding space on each side) of a cell
/// occupying `span` fine columns whose individual content widths are `widths`.
/// Merging n columns reclaims the n-1 internal `+`/`|` markers and their
/// flanking padding: `sum(widths) + 3*(n-1)`.
fn colspan_interior(widths: &[usize]) -> usize {
    let sum: usize = widths.iter().sum();
    sum + 3 * widths.len().saturating_sub(1)
}

fn render_separator_segment(
    interior: usize,
    fill: char,
    align: Alignment,
    on_align_line: bool,
) -> String {
    let mut seg: Vec<char> = std::iter::repeat_n(fill, interior + 2).collect();
    if on_align_line && seg.len() >= 2 {
        match align {
            Alignment::Center => {
                *seg.first_mut().unwrap() = ':';
                *seg.last_mut().unwrap() = ':';
            }
            Alignment::Left => *seg.first_mut().unwrap() = ':',
            Alignment::Right => *seg.last_mut().unwrap() = ':',
            Alignment::Default => {}
        }
    }
    seg.into_iter().collect()
}

/// Lossless fallback: re-emit the (already de-captioned) table lines with only
/// the common block indent stripped, then re-apply `indent`. Used when a table
/// doesn't fit the colspan model we can lay out cleanly.
fn colspan_verbatim(lines: &[&str], common_indent: usize, indent: usize) -> String {
    let mut out = String::new();
    for line in lines {
        out.push_str(dedent_line(line, common_indent));
        out.push('\n');
    }
    indent_table_block(&out, indent)
}

fn dedent_line(line: &str, common_indent: usize) -> &str {
    line.char_indices()
        .nth(common_indent)
        .map(|(i, _)| &line[i..])
        .unwrap_or("")
        .trim_end()
}

/// A partial (rowspan) row separator: a `+`-leading boundary line where at
/// least one column's segment is blank because its cell continues into the
/// next row (`+   +---+`, `+---+   |`). The structured path would rebuild
/// it as a full separator, destroying the span, so such a table must take
/// the span-aware canonical-grid path.
pub(crate) fn is_partial_grid_separator(line: &str) -> bool {
    let trimmed = line.trim();
    if !trimmed.starts_with('+') || !trimmed.ends_with(['+', '|']) {
        return false;
    }
    let mut has_dashes = false;
    let mut has_blank = false;
    for segment in trimmed.split(['+', '|']) {
        if segment.is_empty() {
            continue;
        }
        if segment.chars().all(|c| c == ' ') {
            has_blank = true;
        } else if segment.chars().all(|c| matches!(c, '-' | '=' | ':')) {
            has_dashes = true;
        } else {
            return false;
        }
    }
    has_dashes && has_blank
}

fn colspan_separator_segments(separator: &str) -> Vec<Alignment> {
    let trimmed = separator.trim();
    trimmed
        .split('+')
        .skip(1)
        .take(trimmed.matches('+').count().saturating_sub(1))
        .map(|seg| {
            let starts = seg.starts_with(':');
            let ends = seg.ends_with(':');
            match (starts, ends) {
                (true, true) => Alignment::Center,
                (true, false) => Alignment::Left,
                (false, true) => Alignment::Right,
                (false, false) => Alignment::Default,
            }
        })
        .collect()
}

/// Format a grid table with consistent alignment and padding
pub(super) fn format_grid_table(
    node: &SyntaxNode,
    config: &FormatContext,
    sentence_profile: &SentenceProfileCache,
    indent: usize,
) -> String {
    let raw_table = text_without_line_prefixes(node);
    let profile = sentence_profile.for_wrap_mode(node, config);

    let Some(layout) = GridTable::cast(node.clone()).and_then(|grid| grid.layout()) else {
        return indent_table_block(&raw_table, indent);
    };
    if layout
        .cells
        .iter()
        .any(|cell| cell.row_span > 1 || cell.col_span > 1)
    {
        return format_unified_spanning_grid_table(&raw_table, node, config, profile, indent);
    }

    let Some(mut table_data) = extract_grid_table_data(node, &layout, config) else {
        return indent_table_block(&raw_table, indent);
    };
    let mut output = String::new();

    if table_data.rows.is_empty() {
        return raw_table;
    }

    let wrap_mode = config.wrap.clone().unwrap_or(WrapMode::Reflow);
    if wrap_mode != WrapMode::Preserve {
        reflow_grid_table_cells(&mut table_data, config);
    }

    let mut widths = calculate_grid_column_widths(&table_data.rows);
    for (col_idx, width) in widths.iter_mut().enumerate() {
        *width = (*width).max(table_data.column_widths.get(col_idx).copied().unwrap_or(0));
    }

    let make_separator = |fill_char: char, with_alignment_markers: bool| -> String {
        let mut line = String::from("+");

        for (col_idx, width) in widths.iter().enumerate() {
            let alignment = table_data
                .alignments
                .get(col_idx)
                .copied()
                .unwrap_or(Alignment::Default);

            let segment = if with_alignment_markers {
                match alignment {
                    Alignment::Left => {
                        let mut s = String::from(":");
                        s.push_str(&fill_char.to_string().repeat(width + 1));
                        s
                    }
                    Alignment::Right => {
                        let mut s = String::new();
                        s.push_str(&fill_char.to_string().repeat(width + 1));
                        s.push(':');
                        s
                    }
                    Alignment::Center => {
                        let mut s = String::from(":");
                        s.push_str(&fill_char.to_string().repeat(*width));
                        s.push(':');
                        s
                    }
                    Alignment::Default => fill_char.to_string().repeat(width + 2),
                }
            } else {
                fill_char.to_string().repeat(width + 2)
            };

            line.push_str(&segment);
            line.push('+');
        }

        line.push('\n');
        line
    };

    let has_header_rows = table_data.row_sections.contains(&GridRowSection::Header);
    output.push_str(&make_separator('-', !has_header_rows));

    for (row_idx, row) in table_data.rows.iter().enumerate() {
        let current_section = table_data
            .row_sections
            .get(row_idx)
            .copied()
            .unwrap_or(GridRowSection::Body);
        output.push('|');

        for (col_idx, _) in widths.iter().enumerate() {
            let cell = row.get(col_idx).map_or("", String::as_str);
            let width = widths.get(col_idx).copied().unwrap_or(3);
            // Grid alignment lives in the border. Leading alignment padding
            // can turn a paragraph into indented code inside the cell.
            output.push(' ');
            output.push_str(cell);
            output.push_str(&" ".repeat(width.saturating_sub(grid_display_width(cell))));
            output.push_str(" |");
        }

        output.push('\n');

        let next_section = table_data.row_sections.get(row_idx + 1).copied();
        let current_group = table_data.row_groups.get(row_idx).copied();
        let next_group = table_data.row_groups.get(row_idx + 1).copied();

        if current_group.is_some() && current_group == next_group {
            continue;
        }

        let separator = match (current_section, next_section) {
            (GridRowSection::Header, Some(GridRowSection::Header)) => make_separator('-', false),
            (GridRowSection::Header, _) => make_separator('=', true),
            (GridRowSection::Body, Some(GridRowSection::Footer)) => make_separator('=', false),
            (GridRowSection::Footer, _) => make_separator('=', false),
            (_, _) => make_separator('-', false),
        };
        output.push_str(&separator);
    }

    if let Some(ref caption_text) = table_data.caption {
        let formatted_caption =
            format_table_caption(caption_text, config, node, sentence_profile, indent);
        place_table_caption(&mut output, &formatted_caption, node);
    }
    indent_table_block(&output, indent)
}

#[derive(Debug, Clone)]
struct SimpleColumn {
    /// Start position (byte index) in the line
    start: usize,
    /// End position (byte index) in the line
    end: usize,
    /// Column alignment
    alignment: Alignment,
}

fn extract_simple_table_columns(separator: &SyntaxNode) -> Vec<SimpleColumn> {
    let node_start =
        u32::from(separator.text_range().start()) + container_prefix_len(separator) as u32;
    separator_marker_tokens(separator)
        .filter(|t| t.kind() == SyntaxKind::TABLE_SEP_DASHES)
        .map(|t| {
            let start = (u32::from(t.text_range().start()) - node_start) as usize;
            SimpleColumn {
                start,
                end: start + t.text().len(),
                alignment: Alignment::Default,
            }
        })
        .collect()
}

/// Determine column alignments from a reference line's text position relative
/// to the separator dash runs. The reference line is the header when present,
/// or (for headerless tables) the first data row — both sit against the dash
/// runs, so the same flushness rule applies.
///
/// This restates pandoc's `alignType` (`Readers/Markdown.hs`), which slices the
/// line at the *column starts* — a cell owns the gap to the next column, and
/// the last one owns the rest of the line — then asks two questions of the
/// right-trimmed slice: does it begin past the dash run's first character
/// (`leftSpace`), and does it stop strictly before the run's last one
/// (`rightSpace`)? The same rule lives in the pandoc-AST projector
/// (`simple_table_aligns`), which is what the conformance suite pins.
///
/// Both bounds matter for idempotency, because the emitted dash run is
/// `content width + 2` of the *widest* cell in the column, which may sit in a
/// body row well past the end of the header line. Truncating the slice at the
/// dash-run end, or bailing to `Default` once the run outran the header, made
/// the verdict depend on the emitted line width, so a centered column flipped
/// to `Default` on the second pass and the table wobbled between two layouts.
fn determine_simple_alignments(
    columns: &mut [SimpleColumn],
    _separator_line: &str,
    header_line: Option<&str>,
) {
    let Some(header) = header_line else {
        return;
    };
    let header = header.trim_end_matches(['\n', '\r']);
    let starts: Vec<usize> = columns.iter().map(|col| col.start).collect();

    for (idx, col) in columns.iter_mut().enumerate() {
        let slice_end = starts
            .get(idx + 1)
            .copied()
            .unwrap_or(header.len())
            .min(header.len());
        let slice = header.get(col.start..slice_end).unwrap_or("");
        let right_trimmed = slice.trim_end_matches([' ', '\t']);
        if right_trimmed.is_empty() {
            col.alignment = Alignment::Default;
            continue;
        }

        let leading = right_trimmed.len() - right_trimmed.trim_start_matches([' ', '\t']).len();
        let col_width = col.end - col.start;
        let left_space = leading > 0;
        let right_space = right_trimmed.len() < col_width;

        col.alignment = match (left_space, right_space) {
            (false, false) => Alignment::Default,
            (false, true) => Alignment::Left,
            (true, false) => Alignment::Right,
            (true, true) => Alignment::Center,
        };
    }
}

fn split_simple_table_row(row_text: &str, columns: &[SimpleColumn]) -> Vec<String> {
    let mut cells = Vec::new();

    let row = if let Some(stripped) = row_text.strip_suffix("\r\n") {
        stripped
    } else if let Some(stripped) = row_text.strip_suffix('\n') {
        stripped
    } else {
        row_text
    };

    for (i, col) in columns.iter().enumerate() {
        let end = columns
            .get(i + 1)
            .map_or(row.len(), |next| next.start.min(row.len()));
        let cell_text = if col.start < end {
            row[col.start..end].trim()
        } else {
            ""
        };
        cells.push(collapse_spaces(cell_text));
    }

    cells
}

fn extract_simple_table_data(node: &SyntaxNode, config: &FormatContext) -> TableData {
    let mut rows = Vec::new();
    let mut columns: Vec<SimpleColumn> = Vec::new();
    let mut caption = None;
    let mut separator_line = String::new();
    let mut header_line: Option<String> = None;
    let mut header_cells: Option<Vec<String>> = None;
    let mut first_data_row_line: Option<String> = None;

    for child in node.children() {
        match child.kind() {
            SyntaxKind::TABLE_CAPTION => {
                let caption_text = extract_table_caption_content(&child, config);
                if caption.is_none() {
                    caption = Some(caption_text);
                }
            }
            SyntaxKind::TABLE_SEPARATOR => {
                if columns.is_empty() {
                    separator_line = raw_text_without_prefixes(&child);

                    columns = extract_simple_table_columns(&child);
                }
            }
            SyntaxKind::TABLE_HEADER => {
                header_line = Some(raw_text_without_prefixes(&child));

                let cells = extract_row_cells(&child, config, true);
                if !cells.is_empty() {
                    header_cells = Some(cells);
                } else {
                    header_cells = None;
                }
            }
            SyntaxKind::TABLE_ROW if !columns.is_empty() => {
                if first_data_row_line.is_none() {
                    first_data_row_line = Some(raw_text_without_prefixes(&child));
                }

                let cells = extract_row_cells(&child, config, true);

                if !cells.is_empty() {
                    rows.push(cells);
                } else {
                    let row_content = format_cell_content(&child, config, false);
                    let cells = split_simple_table_row(&row_content, &columns);
                    rows.push(cells);
                }
            }
            _ => {}
        }
    }

    if !columns.is_empty() {
        let alignment_line = header_line.as_deref().or(first_data_row_line.as_deref());
        determine_simple_alignments(&mut columns, &separator_line, alignment_line);
    }

    let has_header = header_line.is_some() || header_cells.is_some();

    if let Some(cells) = header_cells {
        rows.insert(0, cells);
    } else if let Some(header) = header_line {
        let header_cells = split_simple_table_row(&header, &columns);
        rows.insert(0, header_cells);
    }

    let alignments = columns.iter().map(|c| c.alignment).collect();

    TableData {
        rows,
        alignments,
        caption,
        has_header, // Simple tables may or may not have headers
    }
}

/// Pad a single simple-table cell to `width` according to its alignment.
pub(super) fn pad_simple_cell(cell: &str, width: usize, alignment: Alignment) -> String {
    let total_padding = width.saturating_sub(cell.width());
    match alignment {
        Alignment::Left | Alignment::Default => format!("{cell}{}", " ".repeat(total_padding)),
        Alignment::Right => format!("{}{cell}", " ".repeat(total_padding)),
        Alignment::Center => {
            let left = total_padding / 2;
            let right = total_padding - left;
            format!("{}{cell}{}", " ".repeat(left), " ".repeat(right))
        }
    }
}

fn place_table_caption(block: &mut String, caption: &str, table: &SyntaxNode) {
    // A dash border on the marker line can turn the line into a rule.
    let on_list_marker = matches!(
        table.kind(),
        SyntaxKind::SIMPLE_TABLE | SyntaxKind::MULTILINE_TABLE
    ) && table.prev_sibling().is_none()
        && table
            .parent()
            .is_some_and(|parent| parent.kind() == SyntaxKind::LIST_ITEM);
    let followed_by_reference = table.kind() == SyntaxKind::PIPE_TABLE
        && table
            .next_sibling()
            .is_some_and(|next| next.kind() == SyntaxKind::REFERENCE_DEFINITION);
    let preserve_leading_caption = table
        .first_child()
        .is_some_and(|child| TableCaption::can_cast(child.kind()))
        && (followed_by_reference
            || std::iter::successors(table.prev_sibling(), SyntaxNode::prev_sibling)
                .find(|previous| previous.kind() != SyntaxKind::BLANK_LINE)
                .filter(|previous| {
                    matches!(previous.kind(), SyntaxKind::PARAGRAPH | SyntaxKind::PLAIN)
                })
                .is_some_and(|previous| {
                    let text = text_without_line_prefixes(&previous);
                    let text = text.trim_start();
                    // The definition-list guard can escape a colon on the first pass.
                    is_table_caption_start(text)
                        || (text.starts_with("\\:") && is_table_caption_start(&text[1..]))
                }));
    if on_list_marker || preserve_leading_caption {
        let caption = caption.strip_prefix(':').unwrap_or(caption);
        block.insert_str(0, &format!("Table:{caption}\n\n"));
    } else {
        block.push('\n');
        block.push_str(caption);
        block.push('\n');
    }
}

/// Format a simple table the way pandoc normalizes them.
///
/// Output geometry is recomputed purely from cell content: each column's dash
/// run (and field width) is `max-content-width + 2`, columns are separated by a
/// single space, and cell text is aligned within its field. This makes the
/// result independent of the incoming column spacing, so two documents that
/// parse to the same table format identically and the output is idempotent.
fn format_simple_table(
    node: &SyntaxNode,
    config: &FormatContext,
    sentence_profile: &SentenceProfileCache,
    indent: usize,
) -> String {
    let raw_table = text_without_line_prefixes(node);
    if !raw_table.is_ascii() {
        return indent_table_block(&raw_table, indent);
    }

    let table_data = extract_simple_table_data(node, config);

    if table_data.rows.is_empty() {
        return indent_table_block(&raw_table, indent);
    }

    let has_header = table_data.has_header;
    let alignments = &table_data.alignments;

    let num_cols = table_data.rows.iter().map(|r| r.len()).max().unwrap_or(0);
    let mut content_widths = vec![0usize; num_cols];
    for row in &table_data.rows {
        for (col_idx, cell) in row.iter().enumerate() {
            content_widths[col_idx] = content_widths[col_idx].max(cell.width());
        }
    }
    let field_widths: Vec<usize> = content_widths.iter().map(|w| w + 2).collect();

    let push_separator = |output: &mut String| {
        for (col_idx, width) in field_widths.iter().enumerate() {
            if col_idx > 0 {
                output.push(' ');
            }
            output.push_str(&"-".repeat(*width));
        }
        output.push('\n');
    };

    let push_row = |output: &mut String, cells: &[String]| {
        let mut line = String::new();
        for (col_idx, width) in field_widths.iter().enumerate() {
            if col_idx > 0 {
                line.push(' ');
            }
            let cell = cells.get(col_idx).map(String::as_str).unwrap_or("");
            let alignment = alignments
                .get(col_idx)
                .copied()
                .unwrap_or(Alignment::Default);
            line.push_str(&pad_simple_cell(cell, *width, alignment));
        }
        output.push_str(line.trim_end());
        output.push('\n');
    };

    let mut output = String::new();

    if has_header {
        push_row(&mut output, &table_data.rows[0]);
        push_separator(&mut output);
        for row in table_data.rows.iter().skip(1) {
            push_row(&mut output, row);
        }
        let has_closer = node
            .children()
            .filter(|c| c.kind() == SyntaxKind::TABLE_SEPARATOR)
            .count()
            >= 2;
        let blank_follows = match node.next_sibling() {
            Some(next) => next.kind() == SyntaxKind::BLANK_LINE,
            None => node
                .parent()
                .is_none_or(|p| p.kind() == SyntaxKind::DOCUMENT),
        };
        if has_closer && !blank_follows {
            push_separator(&mut output);
        }
    } else {
        push_separator(&mut output);
        for row in &table_data.rows {
            push_row(&mut output, row);
        }
        push_separator(&mut output);
    }

    if let Some(ref caption_text) = table_data.caption {
        let caption = format_table_caption(
            caption_text,
            config,
            node,
            sentence_profile,
            if indent == 0 {
                top_level_table_indent(node, config)
            } else {
                indent + config.table_indent
            },
        );
        place_table_caption(&mut output, &caption, node);
    }
    indent_simple_or_multiline_table(&output, node, config, indent)
}

fn extract_multiline_columns(separator: &SyntaxNode) -> Vec<(usize, usize)> {
    let node_start =
        u32::from(separator.text_range().start()) + container_prefix_len(separator) as u32;
    separator_marker_tokens(separator)
        .filter(|t| t.kind() == SyntaxKind::TABLE_SEP_DASHES)
        .map(|t| {
            let start = (u32::from(t.text_range().start()) - node_start) as usize;
            (start, start + t.text().len())
        })
        .collect()
}

/// Column geometry for a multiline table, derived from the separator dash runs.
///
/// Pandoc spans a column from the start of its dash run to the start of the
/// *next* run (the inter-run gap belongs to the left column); the last column
/// runs to end-of-line. We therefore slice cell content on the wider `slice`
/// span (so gap text is never truncated) but render each non-last column one
/// space narrower than its span, reserving a single-space gutter so the
/// re-emitted separator and rows keep columns separated. Keeping every column
/// *start* fixed preserves the relative widths pandoc derives from the dash
/// geometry, so the table renders identically.
struct MultilineColumns {
    /// `(start, exclusive end)` used to slice cell text. The last column's end
    /// is `usize::MAX` so it captures everything to end-of-line.
    slice: Vec<(usize, usize)>,
    /// `(start, exclusive end)` used for rendering: dash runs, padding, reflow.
    render: Vec<(usize, usize)>,
}

fn multiline_columns(raw: &[(usize, usize)]) -> MultilineColumns {
    let n = raw.len();
    let mut slice = Vec::with_capacity(n);
    let mut render = Vec::with_capacity(n);
    for (i, &(start, dash_end)) in raw.iter().enumerate() {
        if i + 1 < n {
            let next = raw[i + 1].0;
            slice.push((start, next));
            let width = next.saturating_sub(start).saturating_sub(1);
            render.push((start, start + width));
        } else {
            slice.push((start, usize::MAX));
            render.push((start, dash_end));
        }
    }
    MultilineColumns { slice, render }
}

fn determine_multiline_alignment(header_text: &str, col_start: usize, col_end: usize) -> Alignment {
    if header_text.is_empty() {
        return Alignment::Default;
    }

    let first_line = header_text
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("");

    let header_in_col = if col_end <= first_line.len() {
        &first_line[col_start..col_end]
    } else if col_start < first_line.len() {
        &first_line[col_start..]
    } else {
        return Alignment::Default;
    };

    let text_start = header_in_col.len() - header_in_col.trim_start().len();
    let trimmed_text = header_in_col.trim();
    let text_end = text_start + trimmed_text.len();

    let col_width = col_end - col_start;
    let flush_left = text_start == 0;
    let flush_right = text_end == col_width;

    match (flush_left, flush_right) {
        (true, true) => Alignment::Default,
        (true, false) => Alignment::Left,
        (false, true) => Alignment::Right,
        (false, false) => Alignment::Center,
    }
}

struct MultilineTableData {
    /// Rows of cells, where each cell is a vector of lines
    rows: Vec<Vec<Vec<String>>>,
    alignments: Vec<Alignment>,
    caption: Option<String>,
    column_positions: Vec<(usize, usize)>,
    has_header: bool,
}

fn extract_multiline_cells(text: &str, column_positions: &[(usize, usize)]) -> Vec<Vec<String>> {
    let lines: Vec<&str> = text.lines().collect();
    let num_cols = column_positions.len();

    let mut cells: Vec<Vec<String>> = vec![Vec::new(); num_cols];

    for line in lines {
        for (col_idx, &(col_start, col_end)) in column_positions.iter().enumerate() {
            let cell_line = if col_end <= line.len() {
                &line[col_start..col_end]
            } else if col_start < line.len() {
                &line[col_start..]
            } else {
                ""
            };
            cells[col_idx].push(cell_line.trim().to_string());
        }
    }

    cells
}

struct MultilineCellSink<'a, 'b> {
    builder: &'a mut GreenNodeBuilder<'static>,
    prefixes: std::vec::IntoIter<&'b str>,
    column: usize,
    tab_width: usize,
    offset: u32,
    code_offset: u32,
    payloads: std::collections::HashMap<u32, String>,
}

impl InlineSink for MultilineCellSink<'_, '_> {
    fn token(&mut self, kind: rowan::SyntaxKind, text: &str) {
        for line in text.split_inclusive('\n') {
            let expanded = expand_tabs_from_column(line, self.tab_width, self.column);
            if kind == SyntaxKind::INLINE_CODE_CONTENT.into() {
                self.payloads
                    .entry(self.code_offset)
                    .or_default()
                    .push_str(&expanded);
            }
            self.column = if line.ends_with('\n') {
                expand_tabs_from_column(self.prefixes.next().unwrap_or_default(), self.tab_width, 0)
                    .chars()
                    .count()
            } else {
                self.column + expanded.chars().count()
            };
        }
        self.builder.token(kind, text);
        self.offset += text.len() as u32;
    }

    fn start_node(&mut self, kind: rowan::SyntaxKind) {
        if kind == SyntaxKind::INLINE_CODE.into() {
            self.code_offset = self.offset;
        }
        self.builder.start_node(kind);
    }

    fn finish_node(&mut self) {
        self.builder.finish_node();
    }
}

fn extract_formatted_multiline_cells(
    row: &SyntaxNode,
    config: &FormatContext,
    column_positions: &[(usize, usize)],
) -> Vec<Vec<String>> {
    // Separator columns describe tab-expanded source positions. Slice before
    // inline normalization can move content across those boundaries.
    let raw_text = raw_text_without_prefixes(row);
    let source_text = row.text().to_string();
    let options = config.parser_options();
    let mut context = config.clone();
    let tab_width = config.tab_width.max(1);
    column_positions
        .iter()
        .map(|&(col_start, col_end)| {
            let (cell, prefixes): (Vec<_>, Vec<_>) = raw_text
                .lines()
                .zip(source_text.lines())
                .map(|(line, source)| {
                    let prefix_len = source.len() - line.len();
                    let source_column =
                        expand_tabs_from_column(&source[..prefix_len], tab_width, 0)
                            .chars()
                            .count();
                    let start = byte_index_at_column(line, col_start, tab_width, source_column);
                    let end = byte_index_at_column(line, col_end, tab_width, source_column);
                    let cell = &line[start..end];
                    let leading = cell.len() - cell.trim_start().len();
                    let prefix_len = prefix_len + start + leading;
                    (cell.trim(), &source[..prefix_len])
                })
                .unzip();
            // Continuations live outside TABLE_CELL in the source CST. Parse
            // the full sliced cell so quote pairing and normalization see
            // every line before reflow.
            let mut builder = GreenNodeBuilder::new();
            builder.start_node(SyntaxKind::TABLE_CELL.into());
            // Expand code payloads while their source columns are still known.
            // Keep that context outside the fragment so other literal content
            // cannot accidentally emit excluded cells or container prefixes.
            let mut prefixes = prefixes.into_iter();
            let column = expand_tabs_from_column(prefixes.next().unwrap_or_default(), tab_width, 0)
                .chars()
                .count();
            let mut sink = MultilineCellSink {
                builder: &mut builder,
                prefixes,
                column,
                tab_width,
                offset: 0,
                code_offset: 0,
                payloads: Default::default(),
            };
            parse_inline_text_recursive(&mut sink, &cell.join("\n"), &options, false);
            context.code_span_payloads = sink.payloads;
            builder.finish_node();
            let node = SyntaxNode::new_root(builder.finish());
            context.punctuation = std::sync::Arc::new(super::smart::smart_text_map(&node, config));
            format_cell_content(&node, &context, false)
                .split('\n')
                .map(|line| line.trim().to_string())
                .collect()
        })
        .collect()
}

fn extract_multiline_table_data(node: &SyntaxNode, config: &FormatContext) -> MultilineTableData {
    let mut rows: Vec<Vec<Vec<String>>> = Vec::new();
    let mut raw_columns: Vec<(usize, usize)> = Vec::new();
    let mut alignments = Vec::new();
    let mut caption = None;
    let mut has_header = false;
    let mut header_text = String::new();
    let mut separator_count = 0;

    for child in node.children() {
        match child.kind() {
            SyntaxKind::TABLE_CAPTION => {
                let caption_text = extract_table_caption_content(&child, config);
                if caption.is_none() {
                    caption = Some(caption_text);
                }
            }
            SyntaxKind::TABLE_SEPARATOR => {
                separator_count += 1;

                if separator_count == 1 || (separator_count == 2 && has_header) {
                    raw_columns = extract_multiline_columns(&child);
                }
            }
            SyntaxKind::TABLE_HEADER => {
                has_header = true;
                header_text = raw_text_without_prefixes(&child);
            }
            SyntaxKind::TABLE_ROW => {
                let slice = multiline_columns(&raw_columns).slice;
                rows.push(extract_formatted_multiline_cells(&child, config, &slice));
            }
            _ => {}
        }
    }

    let slice = multiline_columns(&raw_columns).slice;

    if has_header && !raw_columns.is_empty() {
        let header_node = node
            .children()
            .find(|c| c.kind() == SyntaxKind::TABLE_HEADER);

        let header_cells = if let Some(hdr) = header_node {
            extract_formatted_multiline_cells(&hdr, config, &slice)
        } else {
            extract_multiline_cells(&header_text, &slice)
        };

        rows.insert(0, header_cells);
    }

    let column_positions = multiline_columns(&raw_columns).render;

    if has_header && !column_positions.is_empty() {
        for &(col_start, col_end) in &column_positions {
            alignments.push(determine_multiline_alignment(
                &header_text,
                col_start,
                col_end,
            ));
        }
    } else if !rows.is_empty() && !column_positions.is_empty() {
        let first_row_node = node
            .children()
            .find(|c| c.kind() == SyntaxKind::TABLE_ROW)
            .unwrap();
        let first_row_text = raw_text_without_prefixes(&first_row_node);
        for &(col_start, col_end) in &column_positions {
            alignments.push(determine_multiline_alignment(
                &first_row_text,
                col_start,
                col_end,
            ));
        }
    } else {
        alignments = vec![Alignment::Default; column_positions.len()];
    }

    MultilineTableData {
        rows,
        alignments,
        caption,
        column_positions,
        has_header,
    }
}

/// Format a multiline table preserving column widths and structure
fn format_multiline_table(
    node: &SyntaxNode,
    config: &FormatContext,
    sentence_profile: &SentenceProfileCache,
    indent: usize,
) -> String {
    let raw_table = text_without_line_prefixes(node);
    if !raw_table.is_ascii() {
        return indent_table_block(&raw_table, indent);
    }

    let mut table_data = extract_multiline_table_data(node, config);
    let mut output = String::new();

    if table_data.rows.is_empty() || table_data.column_positions.is_empty() {
        return indent_table_block(&raw_table, indent);
    }

    let columns = &table_data.column_positions;
    let last_column = columns.len() - 1;
    let wrap_mode = config.wrap.clone().unwrap_or(WrapMode::Reflow);
    if wrap_mode != WrapMode::Preserve {
        let col_widths: Vec<usize> = columns
            .iter()
            .map(|(start, end)| end.saturating_sub(*start))
            .collect();
        let body_start = usize::from(table_data.has_header);
        for (row_index, row) in table_data.rows.iter_mut().enumerate().skip(body_start) {
            for (col_idx, cell) in row.iter_mut().enumerate() {
                let width = col_widths.get(col_idx).copied().unwrap_or(0);
                let Some(lines) =
                    super::table_conversion::reflow_inline_cell(cell, width, config, str::width)
                else {
                    continue;
                };
                // A dash-only line can be read as a table border.
                if lines.iter().any(|line| {
                    line.starts_with('-') && line.bytes().all(|byte| matches!(byte, b'-' | b' '))
                }) {
                    continue;
                }
                // Preserve line breaks in an overflowing last cell.
                if row_index > 0
                    && col_idx == last_column
                    && lines.iter().any(|line| line.trim_end().width() > width)
                {
                    continue;
                }
                *cell = lines;
            }
        }
    }

    // The last column runs to the end of the line, so it can exceed its dash
    // width in later rows. The first row's padding determines alignment.
    if table_data.rows.iter().enumerate().any(|(row_index, row)| {
        let fixed_columns = if row_index == 0 {
            columns.as_slice()
        } else {
            &columns[..last_column]
        };
        row.iter().zip(fixed_columns).any(|(cell, &(start, end))| {
            cell.iter()
                .any(|line| line.trim_end().width() > end.saturating_sub(start))
        })
    }) {
        // A top-level caption can start at column zero while its table is
        // already indented. Inside a container, the caption needs its prefix.
        if indent == 0
            && node
                .parent()
                .is_some_and(|parent| parent.kind() == SyntaxKind::DOCUMENT)
            && node
                .children()
                .any(|child| TableCaption::can_cast(child.kind()))
        {
            let table_body: String = node
                .children_with_tokens()
                .filter(|child| {
                    child.kind() != SyntaxKind::BLANK_LINE && !TableCaption::can_cast(child.kind())
                })
                .map(|child| child.to_string())
                .collect();
            let prefix = " ".repeat(top_level_table_indent(node, config));
            if !prefix.is_empty() && table_lines_have_prefix(&table_body, &prefix) {
                return raw_table;
            }
        }
        return indent_simple_or_multiline_table(&raw_table, node, config, indent);
    }

    let base_offset = table_data
        .column_positions
        .first()
        .map(|(start, _)| *start)
        .unwrap_or(0);
    let positions: Vec<(usize, usize)> = table_data
        .column_positions
        .iter()
        .map(|(start, end)| {
            (
                start.saturating_sub(base_offset),
                end.saturating_sub(base_offset),
            )
        })
        .collect();

    let last_col_end = positions.last().map(|(_, end)| *end).unwrap_or(0);

    if table_data.has_header {
        output.push_str(&"-".repeat(last_col_end));
        output.push('\n');
    } else {
        let mut sep_chars: Vec<char> = vec![' '; last_col_end];
        for &(col_start, col_end) in &positions {
            for item in sep_chars.iter_mut().take(col_end).skip(col_start) {
                *item = '-';
            }
        }
        output.push_str(&sep_chars.iter().collect::<String>());
        output.push('\n');
    }

    if table_data.has_header && !table_data.rows.is_empty() {
        let header_row = &table_data.rows[0];

        let max_lines = header_row.iter().map(|cell| cell.len()).max().unwrap_or(0);

        for line_idx in 0..max_lines {
            if header_row
                .iter()
                .all(|cell| cell.get(line_idx).is_none_or(String::is_empty))
            {
                continue;
            }
            let mut line_chars: Vec<char> = vec![' '; last_col_end];

            for (col_idx, cell_lines) in header_row.iter().enumerate() {
                if let Some(&(col_start, col_end)) = positions.get(col_idx) {
                    let cell_text = cell_lines.get(line_idx).map(|s| s.as_str()).unwrap_or("");
                    let alignment = table_data
                        .alignments
                        .get(col_idx)
                        .copied()
                        .unwrap_or(Alignment::Default);

                    let col_width = col_end - col_start;
                    let cell_width = cell_text.trim_end().width();
                    let total_padding = col_width.saturating_sub(cell_width);

                    let text_start_in_col = match alignment {
                        Alignment::Left | Alignment::Default => 0,
                        Alignment::Right => total_padding,
                        Alignment::Center => total_padding / 2,
                    };

                    for (i, ch) in cell_text.trim_end().chars().enumerate() {
                        let target_pos = col_start + text_start_in_col + i;
                        if target_pos < line_chars.len() {
                            line_chars[target_pos] = ch;
                        }
                    }
                }
            }

            output.push_str(line_chars.iter().collect::<String>().trim_end());
            output.push('\n');
        }

        let mut sep_chars: Vec<char> = vec![' '; last_col_end];
        for &(col_start, col_end) in &positions {
            for item in sep_chars.iter_mut().take(col_end).skip(col_start) {
                *item = '-';
            }
        }
        output.push_str(&sep_chars.iter().collect::<String>());
        output.push('\n');
    }

    let start_row = if table_data.has_header { 1 } else { 0 };
    for (row_idx, row) in table_data.rows.iter().enumerate().skip(start_row) {
        let max_lines = row.iter().map(|cell| cell.len()).max().unwrap_or(0);

        for line_idx in 0..max_lines {
            // An inline can vacate a physical line without ending the logical row.
            if row
                .iter()
                .all(|cell| cell.get(line_idx).is_none_or(String::is_empty))
            {
                continue;
            }
            let mut line_chars: Vec<char> = vec![' '; last_col_end];

            for (col_idx, cell_lines) in row.iter().enumerate() {
                if let Some(&(col_start, col_end)) = positions.get(col_idx) {
                    let cell_text = cell_lines.get(line_idx).map(|s| s.as_str()).unwrap_or("");
                    let alignment = table_data
                        .alignments
                        .get(col_idx)
                        .copied()
                        .unwrap_or(Alignment::Default);

                    let col_width = col_end - col_start;
                    let cell_width = cell_text.trim_end().width();
                    let total_padding = col_width.saturating_sub(cell_width);

                    let text_start_in_col = match alignment {
                        Alignment::Left | Alignment::Default => 0,
                        Alignment::Right => total_padding,
                        Alignment::Center => total_padding / 2,
                    };

                    for (i, ch) in cell_text.trim_end().chars().enumerate() {
                        let target_pos = col_start + text_start_in_col + i;
                        if let Some(slot) = line_chars.get_mut(target_pos) {
                            *slot = ch;
                        } else {
                            line_chars.push(ch);
                        }
                    }
                }
            }

            output.push_str(line_chars.iter().collect::<String>().trim_end());
            output.push('\n');
        }

        if row_idx < table_data.rows.len() - 1
            || (!table_data.has_header && table_data.rows.len() == 1)
        {
            output.push('\n');
        }
    }

    if table_data.has_header {
        output.push_str(&"-".repeat(last_col_end));
        output.push('\n');
    } else {
        let mut sep_chars: Vec<char> = vec![' '; last_col_end];
        for &(col_start, col_end) in &positions {
            for item in sep_chars.iter_mut().take(col_end).skip(col_start) {
                *item = '-';
            }
        }
        output.push_str(&sep_chars.iter().collect::<String>());
        output.push('\n');
    }

    if let Some(ref caption_text) = table_data.caption {
        let caption = format_table_caption(
            caption_text,
            config,
            node,
            sentence_profile,
            if indent == 0 {
                top_level_table_indent(node, config)
            } else {
                indent + config.table_indent
            },
        );
        place_table_caption(&mut output, &caption, node);
    }
    indent_simple_or_multiline_table(&output, node, config, indent)
}

#[cfg(test)]
mod grid_reflow_tests {
    use super::*;

    fn lines(text: &str) -> Vec<String> {
        text.lines().map(str::to_string).collect()
    }

    #[test]
    fn ordered_list_marker_distinguishes_numbers_from_markers() {
        assert!(is_ordered_list_marker("1."));
        assert!(is_ordered_list_marker("2)"));
        assert!(is_ordered_list_marker("42."));
        assert!(!is_ordered_list_marker("1,234"));
        assert!(!is_ordered_list_marker("v2.0"));
        assert!(!is_ordered_list_marker("1"));
        assert!(!is_ordered_list_marker("."));
    }

    #[test]
    fn plain_prose_cells_are_reflowable() {
        assert!(grid_cell_is_reflowable(&lines("Lorem ipsum\ndolor sit")));
        assert!(grid_cell_is_reflowable(&lines(
            "A fairly long\ndescription"
        )));
    }

    #[test]
    fn block_and_hard_break_cells_are_not_reflowable() {
        assert!(!grid_cell_is_reflowable(&lines("- item one\n- item two")));
        assert!(!grid_cell_is_reflowable(&lines("1. first\n2. second")));
        assert!(!grid_cell_is_reflowable(&lines("> quote")));
        assert!(!grid_cell_is_reflowable(&lines("# heading")));
        assert!(!grid_cell_is_reflowable(&lines("```\ncode\n```")));
        assert!(!grid_cell_is_reflowable(&lines("Population\\\n(in 2018)")));
    }

    #[test]
    fn empty_or_blank_only_cells_are_not_reflowable() {
        assert!(!grid_cell_is_reflowable(&[]));
        assert!(!grid_cell_is_reflowable(&lines("\n   \n")));
    }

    #[test]
    fn reflow_packs_prose_and_drops_trailing_blank() {
        let out = reflow_or_trim_grid_cell(
            &lines("Lorem ipsum\ndolor sit\n"),
            18,
            &FormatContext::default(),
        );
        assert_eq!(out, vec!["Lorem ipsum dolor", "sit"]);
    }

    #[test]
    fn trim_only_keeps_block_content_but_drops_blank_edges() {
        let out = reflow_or_trim_grid_cell(
            &lines("\n- item one\n- item two\n"),
            18,
            &FormatContext::default(),
        );
        assert_eq!(out, vec!["- item one", "- item two"]);
    }
}
