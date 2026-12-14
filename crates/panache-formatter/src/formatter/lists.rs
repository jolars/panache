use crate::config::{Flavor, WrapMode};
use crate::formatter::indent_utils::{calculate_list_item_indent, is_alignable_marker};
use crate::formatter::inline_layout::{self, WrapStrategy};
use crate::syntax::{
    AstNode, CodeBlock, DefinitionItem, FencedDiv, HtmlBlock, SyntaxKind, SyntaxNode,
    text_without_line_prefixes,
};
use panache_parser::parser::blocks::definition_lists::try_parse_definition_marker;
use panache_parser::parser::blocks::headings::try_parse_atx_heading;
use panache_parser::parser::blocks::horizontal_rules::try_parse_horizontal_rule;
use panache_parser::parser::blocks::tables::try_parse_pipe_separator;
use rowan::NodeOrToken;

use super::Formatter;
use super::paragraphs::{is_literal_setext_underline, trim_prose_indent};
use super::preserve::{preserve_lines, preserve_lines_unprefixed};
use super::utils::is_block_element;

fn is_html_comment_block(block: &SyntaxNode) -> bool {
    block.kind() == SyntaxKind::HTML_BLOCK_RAW
        && text_without_line_prefixes(block)
            .trim_start()
            .starts_with("<!--")
}

fn plain_after_leading_definition_comments(definition: &SyntaxNode) -> Option<SyntaxNode> {
    let mut blocks = definition
        .children()
        .filter(|block| block.kind() != SyntaxKind::BLANK_LINE);
    if !is_html_comment_block(&blocks.next()?) {
        return None;
    }
    blocks
        .find(|block| !is_html_comment_block(block))
        .filter(|block| block.kind() == SyntaxKind::PLAIN)
}

impl Formatter {
    pub(super) fn format_definition_list(&mut self, node: &SyntaxNode, indent: usize) {
        if self.is_grid_table_caption_definition_list(node) {
            self.output.push_str(&node.text().to_string());
            if !self.output.ends_with('\n') {
                self.output.push('\n');
            }
            return;
        }
        if indent == 0 && !self.output.is_empty() && !self.output.ends_with("\n\n") {
            self.output.push('\n');
        }
        let mut saw_item = false;
        for child in node.children() {
            if child.kind() == SyntaxKind::BLANK_LINE {
                continue;
            }
            if child.kind() == SyntaxKind::DEFINITION_ITEM {
                if saw_item && !self.output.ends_with("\n\n") {
                    self.output.push('\n');
                }
                saw_item = true;
            }
            self.format_node_sync(&child, indent);
        }
        if !self.output.ends_with('\n') {
            self.output.push('\n');
        }
    }

    fn continues_tight_definition(&self, block: &SyntaxNode) -> bool {
        if self.has_prefixed_definition_html(block)
            || (self.config.flavor == Flavor::Hugo
                && block.kind() == SyntaxKind::HTML_BLOCK
                && block
                    .children()
                    .any(|part| part.kind() == SyntaxKind::HTML_BLOCK_CONTENT))
        {
            return block
                .siblings(rowan::Direction::Prev)
                .skip(1)
                .find(|previous| previous.kind() != SyntaxKind::BLANK_LINE)
                .is_some_and(|previous| previous.kind() == SyntaxKind::PLAIN);
        }
        self.config.dialect() == panache_parser::Dialect::Pandoc
            && match block.kind() {
                SyntaxKind::CODE_BLOCK => {
                    block
                        .prev_sibling()
                        .is_some_and(|block| block.kind() == SyntaxKind::PLAIN)
                        && block
                            .children()
                            .any(|child| child.kind() == SyntaxKind::CODE_FENCE_OPEN)
                }
                SyntaxKind::FENCED_DIV => block.prev_sibling().is_some_and(|html| {
                    HtmlBlock::can_cast(html.kind())
                        && html
                            .prev_sibling()
                            .is_some_and(|previous| previous.kind() == SyntaxKind::PLAIN)
                }),
                _ => false,
            }
    }

    pub(super) fn format_definition_item(&mut self, node: &SyntaxNode, indent: usize) {
        let is_compact_by_structure = DefinitionItem::cast(node.clone()).is_none_or(|item| {
            item.is_compact()
                || (self.config.dialect() == panache_parser::Dialect::Pandoc
                    && item.definitions().any(|definition| {
                        plain_after_leading_definition_comments(definition.syntax()).is_some()
                    }))
                || {
                    let mut definitions = item.definitions();
                    definitions.next().is_some_and(|definition| {
                        definitions.next().is_none()
                            && definition.syntax().children().any(|block| {
                                self.continues_tight_definition(&block)
                                    || super::headings::preserve_ordered_setext(
                                        &block,
                                        &self.config,
                                    )
                            })
                    })
                }
        });
        let mut has_blank_between_term_and_first_definition = false;
        let mut seen_term = false;
        let mut seen_definition = false;

        for child in node.children() {
            match child.kind() {
                SyntaxKind::TERM => {
                    seen_term = true;
                }
                SyntaxKind::BLANK_LINE => {
                    if seen_term && !seen_definition {
                        has_blank_between_term_and_first_definition = true;
                    }
                }
                SyntaxKind::DEFINITION => {
                    seen_definition = true;
                }
                _ => {}
            }
        }

        let is_compact = is_compact_by_structure && !has_blank_between_term_and_first_definition;
        let mut saw_term = false;

        for child in node.children() {
            match child.kind() {
                SyntaxKind::BLANK_LINE => {}
                SyntaxKind::TERM => {
                    self.format_node_sync(&child, indent);
                    saw_term = true;
                }
                SyntaxKind::DEFINITION => {
                    if saw_term {
                        if is_compact {
                            if !self.output.ends_with('\n') {
                                self.output.push('\n');
                            }
                        } else if !self.output.ends_with("\n\n") {
                            self.output.push('\n');
                        }
                    } else if !self.output.is_empty() && !self.output.ends_with('\n') {
                        self.output.push('\n');
                    }
                    self.format_node_sync(&child, indent);
                }
                _ => self.format_node_sync(&child, indent),
            }
        }
    }

    pub(super) fn format_term(&mut self, node: &SyntaxNode, indent: usize) {
        if indent > 0 && (self.output.is_empty() || self.output.ends_with('\n')) {
            self.output.push_str(&" ".repeat(indent));
        }
        let term_start = self.output.len();
        for child in node.children_with_tokens() {
            match child {
                NodeOrToken::Token(tok) if tok.kind() == SyntaxKind::TEXT => {
                    self.output
                        .push_str(&super::smart::smart_token_text(&tok, &self.config));
                }
                NodeOrToken::Token(tok)
                    if tok.kind() == SyntaxKind::ESCAPED_CHAR && tok.text() == r"\|" =>
                {
                    self.output.push_str(tok.text());
                }
                NodeOrToken::Token(tok) if tok.kind() == SyntaxKind::NEWLINE => {
                    self.output.push('\n');
                }
                NodeOrToken::Node(n) => {
                    self.output.push_str(&self.format_inline_node(&n));
                }
                _ => {}
            }
        }
        if self.config.parser_extensions.line_blocks && self.output[term_start..].trim_end() == "|"
        {
            self.output.insert(term_start, '\\');
        }
        self.guard_dash_block_marker(term_start, node, indent);
    }

    pub(super) fn format_definition(&mut self, node: &SyntaxNode, indent: usize) {
        let def_indent = indent + 4;
        let plain_after_comments = (self.config.dialect() == panache_parser::Dialect::Pandoc)
            .then(|| plain_after_leading_definition_comments(node))
            .flatten();
        let saved_wrap = Self::reflow_would_promote_a_definition_term(node)
            .then(|| self.config.wrap.replace(WrapMode::Preserve));
        let wrap_mode = self.config.wrap.clone().unwrap_or(WrapMode::Reflow);

        if indent > 0 {
            self.output.push_str(&" ".repeat(indent));
        }
        self.output.push_str(":   ");

        let children: Vec<_> = node.children_with_tokens().collect();
        let mut first_para_idx = None;

        let mut text_idx = None;
        for (i, child) in children.iter().enumerate() {
            if let NodeOrToken::Token(tok) = child
                && tok.kind() == SyntaxKind::TEXT
            {
                text_idx = Some(i);
            }
        }

        if let Some(tidx) = text_idx {
            for (i, child) in children.iter().enumerate().skip(tidx + 1) {
                if let NodeOrToken::Node(n) = child {
                    match n.kind() {
                        SyntaxKind::PARAGRAPH => {
                            first_para_idx = Some(i);
                            break;
                        }
                        SyntaxKind::BLANK_LINE => {
                            break;
                        }
                        _ => {}
                    }
                }
            }
        }

        for (i, child) in children.iter().enumerate() {
            match child {
                NodeOrToken::Token(tok) if tok.kind() == SyntaxKind::TEXT => {
                    self.output.push_str(tok.text());
                }
                NodeOrToken::Token(tok) if tok.kind() == SyntaxKind::NEWLINE => {
                    let next_block = children.iter().skip(i + 1).find(|next| {
                        !matches!(
                            next,
                            NodeOrToken::Token(t)
                                if matches!(
                                    t.kind(),
                                    SyntaxKind::BLOCK_QUOTE_MARKER | SyntaxKind::WHITESPACE
                                )
                        )
                    });
                    let bare_marker_pull_up = self.output.ends_with(":   ")
                        && next_block.is_some_and(|next| match next {
                            NodeOrToken::Node(n) if n.kind() == SyntaxKind::PLAIN => {
                                let first_line = n
                                    .text()
                                    .to_string()
                                    .lines()
                                    .next()
                                    .unwrap_or_default()
                                    .trim_start_matches([' ', '\t'])
                                    .to_string();
                                try_parse_atx_heading(&first_line).is_none()
                            }
                            NodeOrToken::Node(n) => is_block_element(n.kind()),
                            _ => false,
                        });
                    if first_para_idx.is_some_and(|idx| i + 1 == idx) {
                        self.output.push(' ');
                    } else if !bare_marker_pull_up {
                        if self.output.ends_with(":   ") {
                            self.output.truncate(self.output.len() - 3);
                        }
                        self.output.push('\n');
                    }
                }
                NodeOrToken::Token(tok) if tok.kind() == SyntaxKind::DEFINITION_MARKER => {}
                NodeOrToken::Token(tok) if tok.kind() == SyntaxKind::WHITESPACE => {}
                NodeOrToken::Node(n) => match n.kind() {
                    SyntaxKind::HTML_BLOCK_RAW if self.has_prefixed_definition_html(n) => {
                        // The emitter drops these prefixes before applying
                        // the formatted definition's content column.
                        self.format_html_block_reindented(n, Some((0, def_indent)));
                    }
                    SyntaxKind::HTML_BLOCK_RAW
                        if plain_after_comments.as_ref().is_some_and(|plain| {
                            n.text_range().start() < plain.text_range().start()
                        }) =>
                    {
                        // The raw emitter removes the source's container prefixes.
                        self.format_html_block_reindented(n, Some((0, def_indent)));
                    }
                    SyntaxKind::CODE_BLOCK => {
                        if self.output.ends_with(":   ") {
                            let code =
                                crate::syntax::CodeBlock::cast(n.clone()).expect("code block");
                            let extra = code
                                .opening_fence()
                                .is_none()
                                .then(|| self.container_content_offset(n));
                            self.format_container_code_block(n, "", def_indent, true, extra, false);
                        } else {
                            if !self.output.ends_with("\n\n") && !self.continues_tight_definition(n)
                            {
                                self.output.push('\n');
                            }
                            self.format_indented_code_block(n, def_indent);
                        }
                    }
                    SyntaxKind::HEADING => {
                        let preserve_ordered_setext =
                            super::headings::preserve_ordered_setext(n, &self.config);
                        if preserve_ordered_setext && self.output.ends_with('\n') {
                            self.output.push_str(&" ".repeat(def_indent));
                        }
                        self.output.push_str(&self.format_heading(n, def_indent));
                        self.output.push('\n');

                        let has_following_blocks =
                            children.iter().skip(i + 1).any(|sib| match sib {
                                NodeOrToken::Node(sn) => sn.kind() != SyntaxKind::BLANK_LINE,
                                _ => false,
                            });
                        let next_is_blank_line = children.get(i + 1).is_some_and(|sib| {
                            matches!(
                                sib,
                                NodeOrToken::Node(sn) if sn.kind() == SyntaxKind::BLANK_LINE
                            )
                        });
                        if has_following_blocks && !next_is_blank_line && !preserve_ordered_setext {
                            self.output.push('\n');
                        }
                    }
                    SyntaxKind::PLAIN => {
                        if plain_after_comments.as_ref() == Some(n)
                            && !self.directive_tracker.is_formatting_ignored()
                            && crate::directives::collect_inline_directives(n).is_empty()
                        {
                            let text = text_without_line_prefixes(n);
                            if text.trim_start().starts_with("<!--") {
                                // Keep the relative indent so the inline comment
                                // does not become a second raw block.
                                self.append_indented_literal(
                                    &text,
                                    &" ".repeat(def_indent),
                                    def_indent,
                                );
                                continue;
                            }
                        }
                        if let Some((heading_line, remainder)) =
                            self.leading_atx_heading_with_remainder(n)
                        {
                            self.output.push_str(&heading_line);
                            self.output.push('\n');
                            self.output.push('\n');
                            for line in self.wrap_text_for_indent(n, &remainder, def_indent) {
                                self.output.push_str(&" ".repeat(def_indent));
                                self.output.push_str(line.trim_start());
                                self.output.push('\n');
                            }
                        } else {
                            self.format_node_sync(n, def_indent);
                        }
                    }
                    SyntaxKind::PARAGRAPH => {
                        if first_para_idx == Some(i) {
                            let marker_len = ":   ".len();
                            let first_line_space =
                                self.config.line_width.saturating_sub(indent + marker_len);
                            let available_width = self.config.line_width.saturating_sub(def_indent);
                            let widths = [first_line_space, available_width];

                            let lines = match wrap_mode {
                                WrapMode::Preserve => preserve_lines(n, &self.config),
                                WrapMode::Reflow => {
                                    self.wrapped_lines_for_paragraph_with_widths(n, &widths)
                                }
                                WrapMode::Sentence
                                | WrapMode::SentenceWrap
                                | WrapMode::Semantic
                                | WrapMode::SemanticWrap => {
                                    self.sentence_lines_for_paragraph(n, &widths)
                                }
                            };

                            if !lines.is_empty() {
                                self.output.push_str(&lines[0]);
                                self.output.push('\n');
                                for line in lines.iter().skip(1) {
                                    self.output.push_str(&" ".repeat(def_indent));
                                    self.output
                                        .push_str(trim_prose_indent(n, line, &self.config));
                                    self.output.push('\n');
                                }
                            }
                        } else {
                            if !self.output.ends_with("\n\n") {
                                self.output.push('\n');
                            }
                            self.format_list_continuation_paragraph(n, def_indent);
                        }
                    }
                    SyntaxKind::BLANK_LINE => {
                        let is_before_first_para = first_para_idx.is_some_and(|idx| i < idx);

                        if !is_before_first_para {
                            self.output.push('\n');
                        }
                    }
                    SyntaxKind::LIST | SyntaxKind::FENCED_DIV | SyntaxKind::PIPE_TABLE => {
                        let start = self.output.len();
                        self.format_node_sync(n, def_indent);

                        if self.output[..start].ends_with(":   ")
                            && self.output[start..].starts_with(&" ".repeat(def_indent))
                        {
                            self.output.drain(start..start + def_indent);
                        }
                    }
                    SyntaxKind::BLOCK_QUOTE if self.output.ends_with(":   ") => {
                        let mut pieces: Vec<String> = Vec::new();
                        let block_text = n.text().to_string();
                        for line in block_text.lines() {
                            let trimmed = line.trim_start();
                            let content = if let Some(rest) = trimmed.strip_prefix('>') {
                                rest.trim_start()
                            } else {
                                trimmed
                            };
                            if !content.is_empty() {
                                pieces.push(content.to_string());
                            }
                        }

                        self.output.push_str("> ");
                        self.output.push_str(&pieces.join(" "));
                        self.output.push('\n');

                        if let Some(next_non_blank) = node
                            .children()
                            .skip(i + 1)
                            .find(|sibling| sibling.kind() != SyntaxKind::BLANK_LINE)
                            && is_block_element(next_non_blank.kind())
                            && !self.output.ends_with("\n\n")
                        {
                            self.output.push('\n');
                        }
                    }
                    SyntaxKind::BLOCK_QUOTE => self.format_node_sync(n, def_indent),
                    _ => {
                        self.format_node_sync(n, def_indent);
                    }
                },
                _ => {}
            }
        }
        if !self.output.ends_with('\n') {
            self.output.push('\n');
        }
        if let Some(saved) = saved_wrap {
            self.config.wrap = saved;
        }
    }

    fn has_prefixed_definition_html(&self, node: &SyntaxNode) -> bool {
        self.config.dialect() == panache_parser::Dialect::Pandoc
            && node.kind() == SyntaxKind::HTML_BLOCK_RAW
            && node
                .first_token()
                .is_some_and(|token| token.kind() == SyntaxKind::LINE_PREFIX)
    }
}

impl Formatter {
    fn is_marker_only_blockquote_continuation(node: &SyntaxNode) -> bool {
        if !matches!(node.kind(), SyntaxKind::PLAIN | SyntaxKind::PARAGRAPH) {
            return false;
        }

        let mut has_blockquote_marker = false;
        let mut has_meaningful_content = false;

        for element in node.children_with_tokens() {
            match element {
                NodeOrToken::Token(token) => match token.kind() {
                    SyntaxKind::LINE_PREFIX => {
                        if token.text().contains('>') {
                            has_blockquote_marker = true;
                        }
                    }
                    SyntaxKind::WHITESPACE | SyntaxKind::NEWLINE => {}
                    _ => {
                        if !token.text().trim().is_empty() {
                            has_meaningful_content = true;
                        }
                    }
                },
                NodeOrToken::Node(child) => {
                    if child.kind() != SyntaxKind::WHITESPACE && child.kind() != SyntaxKind::NEWLINE
                    {
                        has_meaningful_content = true;
                    }
                }
            }
        }

        has_blockquote_marker && !has_meaningful_content
    }

    fn has_open_only_fenced_div(item: &SyntaxNode) -> bool {
        item.descendants().any(|node| {
            let Some(fenced_div) = FencedDiv::cast(node) else {
                return false;
            };

            !fenced_div.has_closing_fence()
                && !fenced_div
                    .body_blocks()
                    .any(|body_child| body_child.kind() != SyntaxKind::BLANK_LINE)
        })
    }

    fn has_continuation_eligible_predecessor(node: &SyntaxNode) -> bool {
        let mut prev = node.prev_sibling();
        while let Some(sibling) = prev {
            match sibling.kind() {
                SyntaxKind::BLANK_LINE => prev = sibling.prev_sibling(),
                SyntaxKind::LIST_ITEM | SyntaxKind::PARAGRAPH | SyntaxKind::CODE_BLOCK => {
                    return true;
                }
                _ => return false,
            }
        }
        false
    }

    fn normalize_task_checkbox(checkbox: &str) -> String {
        if checkbox == "[X]" {
            "[x]".to_string()
        } else {
            checkbox.to_string()
        }
    }

    /// Extract the marker text from a ListItem node
    /// Standardizes bullet list markers to "-" for consistency.
    ///
    /// This helper is used for *width* and *indent* calculations, where
    /// all three bullet characters (`-`, `+`, `*`) are interchangeable
    /// (single byte each), so normalizing here is harmless across dialects.
    /// The marker actually pushed to output goes through dialect-aware
    /// normalization (see `normalize_bullet_for_output`).
    pub(super) fn extract_list_marker(node: &SyntaxNode) -> Option<String> {
        for el in node.children_with_tokens() {
            if let NodeOrToken::Token(t) = el
                && t.kind() == SyntaxKind::LIST_MARKER
            {
                let marker = t.text().to_string();
                if marker.len() == 1 && matches!(marker.as_str(), "-" | "*" | "+") {
                    return Some("-".to_string());
                }
                return Some(marker);
            }
        }
        None
    }

    /// Decide whether to normalize a raw bullet character (`-`/`+`/`*`)
    /// when emitting it. Pandoc-markdown treats them as interchangeable, so
    /// we standardize for visual consistency. CommonMark §5.3 makes the
    /// bullet character semantically meaningful — a list whose marker
    /// changes from `-` to `+` becomes two separate lists (spec example
    /// #301) — so we preserve the source character to keep that grouping
    /// intent intact across re-formats.
    fn normalize_bullet_for_output(&self, raw: &str) -> String {
        let preserve = panache_parser::Dialect::for_flavor(self.config.flavor)
            == panache_parser::Dialect::CommonMark;
        if !preserve && raw.len() == 1 && matches!(raw, "-" | "+" | "*") {
            "-".to_string()
        } else {
            raw.to_string()
        }
    }

    /// Block kinds that carry a list item's inline content on the marker line.
    ///
    /// `FIGURE` sits alongside `PLAIN`/`PARAGRAPH` because pandoc's
    /// `implicit_figures` promotes an image-only item body to a figure, but it
    /// lays out exactly like the plain it replaces.
    fn is_item_content_block(kind: SyntaxKind) -> bool {
        matches!(
            kind,
            SyntaxKind::PLAIN | SyntaxKind::PARAGRAPH | SyntaxKind::FIGURE
        )
    }

    /// Block-level kinds that participate in CMark looseness detection inside
    /// a list item. HTML_BLOCK is intentionally excluded — pandoc treats raw
    /// HTML comments inline, so panache's ignore-directive comments inside an
    /// otherwise-tight item must not flip the list to loose.
    fn is_loose_trigger_block(kind: SyntaxKind) -> bool {
        matches!(
            kind,
            SyntaxKind::PLAIN
                | SyntaxKind::PARAGRAPH
                | SyntaxKind::FIGURE
                | SyntaxKind::HEADING
                | SyntaxKind::CODE_BLOCK
                | SyntaxKind::BLOCK_QUOTE
                | SyntaxKind::HORIZONTAL_RULE
                | SyntaxKind::LIST
        )
    }

    fn is_empty_nested_list(list_node: &SyntaxNode) -> bool {
        let items: Vec<_> = list_node
            .children()
            .filter(|c| c.kind() == SyntaxKind::LIST_ITEM)
            .collect();

        if items.len() != 1 {
            return false;
        }

        let item = &items[0];

        for child in item.children_with_tokens() {
            match child {
                NodeOrToken::Token(t) => {
                    if matches!(t.kind(), SyntaxKind::TEXT | SyntaxKind::ESCAPED_CHAR) {
                        return false;
                    }
                }
                NodeOrToken::Node(n) => {
                    let marker_trivia = matches!(
                        n.kind(),
                        SyntaxKind::LIST_MARKER | SyntaxKind::WHITESPACE | SyntaxKind::NEWLINE
                    );
                    // A marker with a terminating newline can have an empty PLAIN.
                    if !marker_trivia
                        && !(n.kind() == SyntaxKind::PLAIN
                            && n.text()
                                .to_string()
                                .trim_matches([' ', '\t', '\r', '\n'])
                                .is_empty())
                    {
                        return false;
                    }
                }
            }
        }

        true
    }

    /// Calculate the maximum marker width for all direct ListItem children of a List
    /// Returns 0 if markers shouldn't be aligned
    pub(super) fn calculate_max_marker_width(list_node: &SyntaxNode) -> usize {
        let markers: Vec<String> = list_node
            .children()
            .filter(|child| child.kind() == SyntaxKind::LIST_ITEM)
            .filter_map(|item| Self::extract_list_marker(&item))
            .collect();

        if !markers.iter().any(|m| is_alignable_marker(m)) {
            return 0;
        }

        markers
            .iter()
            .filter(|m| is_alignable_marker(m))
            .map(|m| m.len())
            .max()
            .unwrap_or(0)
    }

    /// Calculate the content indentation offset for a list item (marker + padding + space)
    /// This is the column where the list item's content starts relative to the list's base indent
    pub(super) fn calculate_list_item_content_indent(
        item_node: &SyntaxNode,
        max_marker_width: usize,
        four_space_rule: bool,
        tab_width: usize,
    ) -> usize {
        let marker = Self::extract_list_marker(item_node).unwrap_or_default();

        let has_checkbox = item_node.children_with_tokens().any(|el| {
            if let NodeOrToken::Token(t) = el {
                t.kind() == SyntaxKind::TASK_CHECKBOX
            } else {
                false
            }
        });

        let indent = calculate_list_item_indent(
            &marker,
            max_marker_width,
            has_checkbox,
            four_space_rule,
            tab_width,
        );
        indent.continuation_offset()
    }

    /// Format a paragraph that is a continuation of a list item.
    /// Strips existing indentation from the text and applies the correct list item indentation.
    pub(super) fn format_list_continuation_paragraph(&mut self, node: &SyntaxNode, indent: usize) {
        let line_width = self.config.line_width.saturating_sub(indent);
        let wrap_mode = self.config.wrap.clone().unwrap_or(WrapMode::Reflow);
        let para_start = self.output.len();

        let mut lines = match wrap_mode {
            WrapMode::Preserve => preserve_lines_unprefixed(node, &self.config),
            WrapMode::Reflow => self.wrapped_lines_for_paragraph(node, line_width),
            WrapMode::Sentence
            | WrapMode::SentenceWrap
            | WrapMode::Semantic
            | WrapMode::SemanticWrap => self.sentence_lines_for_paragraph(node, &[line_width]),
        };
        self.guard_reference_definition_start(&mut lines);
        let prefix = " ".repeat(indent);
        for (index, line) in lines.iter().enumerate() {
            self.output.push_str(&prefix);
            if matches!(wrap_mode, WrapMode::Preserve)
                && self.config.dialect() == panache_parser::Dialect::CommonMark
                && index > 0
                && is_literal_setext_underline(line)
            {
                self.output.push('\\');
            }
            self.output.push_str(line);
            self.output.push('\n');
        }

        let content_start = para_start + indent;
        self.guard_inline_html_indent(node, content_start);
        // A paragraph following a block can start with an indented literal
        // pipe. Normalizing the indent would let Pandoc read it as a line block.
        if self.config.parser_extensions.line_blocks
            && self
                .output
                .get(content_start..)
                .is_some_and(|text| text.starts_with("| ") || text.starts_with("|\n"))
        {
            self.output.insert(content_start, '\\');
        }
        if self.config.dialect() == panache_parser::Dialect::Pandoc
            && self
                .output
                .get(content_start..)
                .and_then(|text| text.lines().next())
                .is_some_and(|line| try_parse_atx_heading(line).is_some())
        {
            self.output.insert(content_start, '\\');
        }
        self.guard_definition_marker_start(para_start, indent);
    }

    /// Format a List node
    pub(super) fn format_list(&mut self, node: &SyntaxNode, indent: usize) {
        if indent == 0
            && self.fenced_div_depth == 0
            && !self.output.is_empty()
            && !self.output.ends_with("\n\n")
            // Pandoc treats a blank after a tight definition as part of the list.
            && !(self.config.dialect() == panache_parser::Dialect::Pandoc
                && node.prev_sibling().is_some_and(|previous| {
                    previous.kind() == SyntaxKind::DEFINITION_LIST
                }))
            && !(self.config.dialect() == panache_parser::Dialect::CommonMark
                && node.prev_sibling().is_some_and(|previous| {
                    previous.kind() == SyntaxKind::LIST
                        && super::code_blocks::list_ends_in_unclosed_fence(previous)
                }))
        {
            self.output.push('\n');
        }

        let max_marker_width = Self::calculate_max_marker_width(node);
        self.max_marker_widths.push(max_marker_width);

        let list_children: Vec<_> = node.children().collect();
        let mut previous_item_has_content = false;
        let mut saw_blank = false;
        let has_blank_between_items = list_children.iter().any(|child| {
            if child.kind() == SyntaxKind::BLANK_LINE {
                saw_blank = true;
                return false;
            }
            let is_item = child.kind() == SyntaxKind::LIST_ITEM;
            let separates_items = saw_blank && previous_item_has_content && is_item;
            previous_item_has_content = is_item
                && (self.config.dialect() == panache_parser::Dialect::CommonMark
                    || child
                        .children()
                        .any(|block| block.kind() != SyntaxKind::BLANK_LINE));
            saw_blank = false;
            separates_items
        });
        let has_nested_lists = list_children.iter().any(|child| {
            child.kind() == SyntaxKind::LIST_ITEM
                && child
                    .children()
                    .any(|item_child| item_child.kind() == SyntaxKind::LIST)
        });
        // In CommonMark, a blank between items changes how their paragraphs render.
        let loosen_for_blockquote = self.config.dialect() == panache_parser::Dialect::Pandoc
            && list_children.iter().any(|child| {
                child.kind() == SyntaxKind::LIST_ITEM
                    && child.children().any(|item_child| {
                        item_child.kind() == SyntaxKind::BLOCK_QUOTE
                            // Keep tight lists around quoted VitePress containers.
                            && (!self.config.parser_extensions.vitepress_containers
                                || !item_child
                                    .descendants()
                                    .any(|node| node.kind() == SyntaxKind::VITEPRESS_CONTAINER))
                    })
            });
        let has_blank_within_item = list_children.iter().any(|child| {
            if child.kind() != SyntaxKind::LIST_ITEM {
                return false;
            }
            let mut saw_block = false;
            for item_child in child.children() {
                let kind = item_child.kind();
                if matches!(kind, SyntaxKind::BLANK_LINE) {
                    if saw_block
                        && item_child
                            .next_sibling()
                            .is_some_and(|s| Self::is_loose_trigger_block(s.kind()))
                    {
                        return true;
                    }
                } else if Self::is_loose_trigger_block(kind) {
                    saw_block = true;
                }
            }
            false
        });
        let has_structural_multi_block = list_children.iter().any(|child| {
            if child.kind() != SyntaxKind::LIST_ITEM {
                return false;
            }
            let block_children: Vec<_> = child
                .children()
                .filter(|c| Self::is_loose_trigger_block(c.kind()))
                .collect();
            if block_children.len() < 2 {
                return false;
            }
            block_children.into_iter().any(|block| match block.kind() {
                SyntaxKind::CODE_BLOCK => {
                    // A fence can interrupt a paragraph without loosening a CommonMark list.
                    self.config.dialect() == panache_parser::Dialect::Pandoc
                        || CodeBlock::cast(block).is_some_and(|code| code.opening_fence().is_none())
                }
                SyntaxKind::HORIZONTAL_RULE => true,
                SyntaxKind::HEADING => {
                    !super::headings::preserve_ordered_setext(&block, &self.config)
                }
                _ => false,
            })
        });
        let has_trailing_blank_in_nested_list = list_children.iter().any(|child| {
            if child.kind() != SyntaxKind::LIST_ITEM {
                return false;
            }
            child.children().any(|item_child| {
                item_child.kind() == SyntaxKind::LIST
                    && item_child
                        .children()
                        .last()
                        .is_some_and(|c| c.kind() == SyntaxKind::BLANK_LINE)
            })
        });
        let is_loose = has_blank_between_items
            || loosen_for_blockquote
            || has_blank_within_item
            || has_structural_multi_block
            || has_trailing_blank_in_nested_list;
        let _ = has_nested_lists;

        log::trace!("Formatting list: is_loose={}", is_loose);

        let mut item_count = 0;
        let total_items = node
            .children()
            .filter(|c| c.kind() == SyntaxKind::LIST_ITEM)
            .count();

        let mut last_item_content_indent = 0;

        for child in node.children() {
            if child.kind() == SyntaxKind::LIST_ITEM {
                let prev_is_fenced_div = child
                    .prev_sibling()
                    .map(|n| n.kind() == SyntaxKind::FENCED_DIV)
                    .unwrap_or(false);
                if prev_is_fenced_div && self.output.ends_with("\n\n") {
                    self.output.pop();
                }
                item_count += 1;

                last_item_content_indent = indent
                    + Self::calculate_list_item_content_indent(
                        &child,
                        max_marker_width,
                        self.config.parser_extensions.four_space_rule,
                        self.config.tab_width,
                    );

                self.format_node_sync(&child, indent);

                if is_loose
                    && item_count < total_items
                    && !self.output.ends_with("\n\n")
                    && !Self::has_open_only_fenced_div(&child)
                    // A blank before the next marker would become code payload.
                    && !(self.config.dialect() == panache_parser::Dialect::CommonMark
                        && super::code_blocks::list_ends_in_unclosed_fence(child.clone()))
                {
                    let mut next = child.next_sibling();
                    while let Some(sibling) = next.clone() {
                        if sibling.kind() == SyntaxKind::BLANK_LINE {
                            next = sibling.next_sibling();
                        } else {
                            break;
                        }
                    }
                    let next_non_blank_is_list_item = next
                        .map(|n| n.kind() == SyntaxKind::LIST_ITEM)
                        .unwrap_or(false);
                    if next_non_blank_is_list_item {
                        self.output.push('\n');
                    }
                }
            } else if child.kind() == SyntaxKind::BLANK_LINE {
                let prev_is_item = child
                    .prev_sibling()
                    .map(|n| n.kind() == SyntaxKind::LIST_ITEM)
                    .unwrap_or(false);
                let next_is_item = child
                    .next_sibling()
                    .map(|n| n.kind() == SyntaxKind::LIST_ITEM)
                    .unwrap_or(false);
                let next_is_continuation_list = child
                    .next_sibling()
                    .map(|n| {
                        n.kind() == SyntaxKind::LIST
                            && Self::has_continuation_eligible_predecessor(&n)
                    })
                    .unwrap_or(false);
                if prev_is_item
                    && (next_is_item || next_is_continuation_list)
                    && !self.output.ends_with("\n\n")
                    && (!is_loose || next_is_continuation_list)
                {
                    self.output.push('\n');
                }
                continue;
            } else if child.kind() == SyntaxKind::PARAGRAPH {
                if Self::has_continuation_eligible_predecessor(&child) {
                    self.format_list_continuation_paragraph(&child, last_item_content_indent);
                } else {
                    self.format_node_sync(&child, indent);
                }
            } else if child.kind() == SyntaxKind::CODE_BLOCK {
                if Self::has_continuation_eligible_predecessor(&child) {
                    self.format_indented_code_block(&child, last_item_content_indent);
                } else {
                    self.format_node_sync(&child, indent);
                }
            } else if child.kind() == SyntaxKind::LIST {
                if Self::has_continuation_eligible_predecessor(&child) {
                    self.format_node_sync(&child, last_item_content_indent);
                } else {
                    self.format_node_sync(&child, indent);
                }
            } else {
                self.format_node_sync(&child, indent);
            }
        }

        self.max_marker_widths.pop();

        if !self.output.ends_with('\n') {
            self.output.push('\n');
        }
    }

    /// Find Plain or PARAGRAPH child in a ListItem node.
    /// These nodes wrap the text content in Pandoc-style AST.
    /// For nested lists, skip Plain nodes that appear before the ListMarker
    /// (these contain only indentation whitespace).
    fn find_content_node(node: &SyntaxNode) -> Option<SyntaxNode> {
        let mut seen_marker = false;
        let mut seen_leading_html_block = false;
        for el in node.children_with_tokens() {
            match el {
                rowan::NodeOrToken::Token(t) if t.kind() == SyntaxKind::LIST_MARKER => {
                    seen_marker = true;
                }
                rowan::NodeOrToken::Node(n) if seen_marker => match n.kind() {
                    k if Self::is_item_content_block(k) => {
                        if seen_leading_html_block {
                            return None;
                        }
                        return Some(n);
                    }
                    SyntaxKind::HTML_BLOCK
                    | SyntaxKind::HTML_BLOCK_RAW
                    | SyntaxKind::HTML_BLOCK_DIV => {
                        seen_leading_html_block = true;
                    }
                    SyntaxKind::BLANK_LINE => {}
                    _ => return None,
                },
                _ => {}
            }
        }
        None
    }

    /// Emit a list item's remaining blocks after a leading block that was
    /// rendered abutting the marker (nested list, blockquote, fenced div, code
    /// block, line block), at `hanging` indent.
    ///
    /// A single blank-line separator is preserved between loose blocks. The
    /// blank is structural, not cosmetic: without it two sibling divs glue
    /// together (`:::` immediately followed by `:::  other`, issue #439), and a
    /// paragraph after a nested list or blockquote gets lazily folded back into
    /// that leading block on re-parse (`- - x\n\n  b` -> `- - x b`). Either way
    /// the output re-parses to a different shape and idempotency breaks.
    fn format_item_blocks_after_leading(
        &mut self,
        node: &SyntaxNode,
        leading: &SyntaxNode,
        hanging: usize,
    ) {
        let mut reached_leading = false;
        let mut pending_blank = false;
        for child in node.children() {
            if &child == leading {
                reached_leading = true;
                continue;
            }
            if !reached_leading {
                continue;
            }
            if child.kind() == SyntaxKind::BLANK_LINE {
                pending_blank = true;
                continue;
            }
            if pending_blank {
                if !self.output.ends_with("\n\n") {
                    self.output.push('\n');
                }
                pending_blank = false;
            }
            if Self::is_item_content_block(child.kind()) {
                self.format_list_continuation_paragraph(&child, hanging);
            } else if child.kind() == SyntaxKind::CODE_BLOCK {
                self.format_indented_code_block(&child, hanging);
            } else {
                self.format_node_sync(&child, hanging);
            }
        }
    }

    /// Whether reflowing this container's content would manufacture a
    /// definition term out of it.
    ///
    /// Two adjacent plain blocks where the second starts with a `:` or `~`
    /// marker only stay two blocks while the first one is longer than a line:
    /// a one-line block above a marker *is* a term, so wrapping `a\nb` down to
    /// `a b` turns `[Plain, Plain]` into a `DefinitionList` on reparse. A tight
    /// list item or definition body has no blank line to separate the two
    /// with, so the only rendering that survives a round-trip is the source's
    /// own line breaks.
    ///
    /// A definition list already nested in the body is the same hazard seen
    /// from the other side: its term was promoted out of a one-line block, so
    /// collapsing the block above it hands the nested marker *that* line
    /// instead and swallows the term as a definition.
    pub(super) fn reflow_would_promote_a_definition_term(item: &SyntaxNode) -> bool {
        item.children()
            .filter(|child| matches!(child.kind(), SyntaxKind::PLAIN | SyntaxKind::PARAGRAPH))
            .filter_map(|child| child.next_sibling())
            .any(|next| match next.kind() {
                SyntaxKind::PLAIN | SyntaxKind::PARAGRAPH => {
                    crate::syntax::text_without_line_prefixes(&next)
                        .lines()
                        .next()
                        .and_then(|line| try_parse_definition_marker(line.trim_start()))
                        .is_some()
                }
                SyntaxKind::DEFINITION_LIST => true,
                _ => false,
            })
    }

    /// Format a ListItem node
    pub(super) fn format_list_item(&mut self, node: &SyntaxNode, indent: usize) {
        let preserve_before_empty_list = self.config.dialect() == panache_parser::Dialect::Pandoc
            && node.children().any(|child| {
                Self::is_item_content_block(child.kind())
                    && child.text().to_string().lines().nth(1).is_some()
                    && child
                        .next_sibling()
                        .is_some_and(|next| Self::is_empty_nested_list(&next))
            });
        if preserve_before_empty_list || Self::reflow_would_promote_a_definition_term(node) {
            let saved = self.config.wrap.clone();
            self.config.wrap = Some(WrapMode::Preserve);
            self.format_list_item_inner(node, indent);
            self.config.wrap = saved;
        } else {
            self.format_list_item_inner(node, indent);
        }
    }

    fn format_list_item_inner(&mut self, node: &SyntaxNode, indent: usize) {
        for child in node.children() {
            if matches!(
                child.kind(),
                SyntaxKind::HTML_BLOCK | SyntaxKind::HTML_BLOCK_RAW | SyntaxKind::COMMENT
            ) && let Some(directive) = crate::directives::extract_directive_from_node(&child)
            {
                self.directive_tracker.process_directive(&directive);
            }
        }

        let mut marker = String::new();
        let mut checkbox = None;

        for el in node.children_with_tokens() {
            if let NodeOrToken::Token(t) = el {
                match t.kind() {
                    SyntaxKind::WHITESPACE => {}
                    SyntaxKind::LIST_MARKER => {
                        marker = self.normalize_bullet_for_output(t.text());
                    }
                    SyntaxKind::TASK_CHECKBOX => {
                        checkbox = Some(Self::normalize_task_checkbox(t.text()));
                    }
                    _ => {}
                }
            }
        }

        let max_marker_width = self.max_marker_widths.last().copied().unwrap_or(0);

        let list_indent = calculate_list_item_indent(
            &marker,
            max_marker_width,
            checkbox.is_some(),
            self.config.parser_extensions.four_space_rule,
            self.config.tab_width,
        );

        let total_indent = indent;
        let hanging = list_indent.hanging_indent(total_indent);
        let text_continuation = total_indent + list_indent.text_continuation_offset();
        let content_indent = total_indent + list_indent.content_offset();
        let available_width = self.config.line_width.saturating_sub(content_indent);

        if node.children().next().is_none() {
            self.output
                .push_str(&" ".repeat(total_indent + list_indent.marker_padding));
            self.output.push_str(&marker);
            self.output.push('\n');
            return;
        }

        let first_non_blank_child = node
            .children()
            .find(|child| child.kind() != SyntaxKind::BLANK_LINE);
        if self.config.dialect() == panache_parser::Dialect::Pandoc
            && let Some(prose) = first_non_blank_child
                .as_ref()
                .filter(|child| child.kind() == SyntaxKind::PLAIN)
            && prose
                .first_token()
                .is_some_and(|token| token.kind() == SyntaxKind::NEWLINE)
        {
            let source = crate::syntax::text_without_line_prefixes(prose);
            if let Some((_, body)) = source.split_once('\n')
                && body.lines().next().is_some_and(|line| {
                    line.starts_with([' ', '\t']) && try_parse_atx_heading(line).is_some()
                })
            {
                // Pandoc uses the indentation after a bare marker to keep
                // this heading-shaped prose literal, including any dash run.
                self.output
                    .push_str(&" ".repeat(total_indent + list_indent.marker_padding));
                self.output.push_str(&marker);
                self.output.push('\n');
                let bare_indent = if self.config.parser_extensions.four_space_rule {
                    hanging
                } else {
                    hanging - list_indent.spaces_after
                };
                let prefix = " ".repeat(bare_indent);
                for line in body.split_inclusive('\n') {
                    self.output.push_str(&prefix);
                    self.output.push_str(line);
                }
                if !self.output.ends_with('\n') {
                    self.output.push('\n');
                }
                self.format_item_blocks_after_leading(node, prose, bare_indent);
                return;
            }
        }
        // A bare marker can be followed by a placeholder PLAIN containing
        // just its newline. Blocks below it still lead the item.
        let empty_marker_line = first_non_blank_child.as_ref().filter(|child| {
            child.kind() == SyntaxKind::PLAIN
                && child
                    .text()
                    .to_string()
                    .bytes()
                    .all(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n'))
        });
        if let Some(leading_heading) = first_non_blank_child.as_ref()
            && leading_heading.kind() == SyntaxKind::HEADING
        {
            self.output.push_str(&" ".repeat(total_indent));
            self.output
                .push_str(&" ".repeat(list_indent.marker_padding));
            self.output.push_str(&marker);
            self.output.push_str(&" ".repeat(list_indent.spaces_after));
            if let Some(ref cb) = checkbox {
                self.output.push_str(cb);
                self.output.push(' ');
            }
            self.output
                .push_str(&self.format_heading(leading_heading, text_continuation));
            self.output.push('\n');

            let has_following_blocks = node
                .children()
                .any(|child| &child != leading_heading && child.kind() != SyntaxKind::BLANK_LINE);
            if has_following_blocks
                && !super::headings::preserve_ordered_setext(leading_heading, &self.config)
            {
                self.output.push('\n');
            }

            for child in node.children() {
                if &child == leading_heading {
                    continue;
                }

                match child.kind() {
                    SyntaxKind::BLANK_LINE => {
                        // Without this separator, later paragraphs can become
                        // lazy continuations of a preceding blockquote.
                        if !self.output.ends_with("\n\n") {
                            self.output.push('\n');
                        }
                    }
                    k if Self::is_item_content_block(k) => {
                        self.format_list_continuation_paragraph(&child, hanging);
                    }
                    SyntaxKind::LIST => {
                        self.format_node_sync(&child, hanging);
                    }
                    SyntaxKind::CODE_BLOCK => {
                        self.format_indented_code_block(&child, hanging);
                    }
                    _ => {
                        self.format_node_sync(&child, hanging);
                    }
                }
            }
            return;
        }

        if let Some(leading_bq) = first_non_blank_child.as_ref()
            && leading_bq.kind() == SyntaxKind::BLOCK_QUOTE
            && Self::find_content_node(node).is_none()
        {
            self.output.push_str(&" ".repeat(total_indent));
            self.output
                .push_str(&" ".repeat(list_indent.marker_padding));
            self.output.push_str(&marker);
            self.output.push_str(&" ".repeat(list_indent.spaces_after));
            if let Some(ref cb) = checkbox {
                self.output.push_str(cb);
                self.output.push(' ');
            }
            let bq_start = self.output.len();
            self.format_node_sync(leading_bq, 0);
            if hanging > 0 {
                let bq_block = self.output.split_off(bq_start);
                let prefix = " ".repeat(hanging);
                let mut first = true;
                for line in bq_block.split_inclusive('\n') {
                    let is_blank = line.trim_end_matches('\n').is_empty();
                    if !first && !is_blank {
                        self.output.push_str(&prefix);
                    }
                    self.output.push_str(line);
                    first = false;
                }
            }

            self.format_item_blocks_after_leading(node, leading_bq, hanging);
            return;
        }

        if let Some(leading_block) = first_non_blank_child.as_ref()
            && matches!(
                leading_block.kind(),
                SyntaxKind::FENCED_DIV
                    | SyntaxKind::VITEPRESS_CONTAINER
                    | SyntaxKind::ALERT
                    | SyntaxKind::VITEPRESS_SNIPPET
                    | SyntaxKind::VITEPRESS_TOC
                    | SyntaxKind::HUGO_SHORTCODE_BLOCK
                    | SyntaxKind::CODE_BLOCK
                    | SyntaxKind::LINE_BLOCK
                    | SyntaxKind::DEFINITION_LIST
                    | SyntaxKind::REFERENCE_DEFINITION
                    | SyntaxKind::YAML_METADATA
            )
            && Self::find_content_node(node).is_none()
        {
            let unclosed_fence = leading_block.kind() == SyntaxKind::CODE_BLOCK
                && super::code_blocks::is_unclosed_fenced_code_block(leading_block);
            let mut marker_indent = total_indent + list_indent.marker_padding;
            let mut padding = list_indent.spaces_after;
            let mut hanging = hanging;
            if unclosed_fence
                && self.config.dialect() == panache_parser::Dialect::CommonMark
                && node.ancestors().skip(1).any(|ancestor| {
                    ancestor
                        .siblings(rowan::Direction::Next)
                        .skip(1)
                        .any(|sibling| sibling.kind() != SyntaxKind::BLANK_LINE)
                })
            {
                // Outdenting ends an unclosed fence. Preserve the list
                // boundary so a following block cannot become its content.
                let source_indent = node
                    .first_token()
                    .zip(leading_block.first_token())
                    .map_or_else(
                        || total_indent + self.container_content_offset(leading_block),
                        |(item, block)| {
                            let item_column = crate::syntax::source_column(&item);
                            let leading_indent = if item.kind() == SyntaxKind::WHITESPACE {
                                Self::advance_col(item_column, item.text()) - item_column
                            } else {
                                0
                            };
                            // A nested marker can carry the parent's indent in
                            // its first token. Add only the part not in that token.
                            total_indent.saturating_sub(leading_indent)
                                + crate::syntax::source_column(&block).saturating_sub(item_column)
                        },
                    );
                let extra = source_indent.saturating_sub(hanging);
                // CommonMark accepts at most four spaces of marker padding
                // before a fence. Keep any excess before the marker.
                let extra_padding = extra.min(4 - padding);
                marker_indent += extra - extra_padding;
                padding += extra_padding;
                hanging = hanging.max(source_indent);
            }
            self.output.push_str(&" ".repeat(marker_indent));
            self.output.push_str(&marker);
            self.output.push_str(&" ".repeat(padding));
            if let Some(ref cb) = checkbox {
                self.output.push_str(cb);
                self.output.push(' ');
            }
            let block_start = self.output.len();
            if unclosed_fence {
                self.format_container_code_block(leading_block, "", hanging, false, None, false);
            } else if leading_block.kind() == SyntaxKind::YAML_METADATA
                || leading_block.kind() == SyntaxKind::FENCED_DIV
                    && super::fenced_divs::ends_in_open_html_div(leading_block)
            {
                // Render the body at its final column and remove the indent
                // on the opener, which follows the list marker.
                self.format_node_sync(leading_block, hanging);
                let indent = " ".repeat(hanging);
                if self.output[block_start..].starts_with(&indent) {
                    self.output.drain(block_start..block_start + hanging);
                }
            } else if leading_block.kind() == SyntaxKind::CODE_BLOCK {
                let fenced = crate::syntax::CodeBlock::cast(leading_block.clone())
                    .and_then(|code| code.opening_fence())
                    .is_some();
                let raw = self.format_code_block_to_string(leading_block);
                let raw = raw.strip_suffix('\n').unwrap_or(&raw);
                let block_lines: Vec<&str> = raw.split('\n').collect();
                let prefix = " ".repeat(hanging);
                let last = block_lines.len().saturating_sub(1);
                let stripped_code_prefix = fenced
                    || self.config.dialect() == panache_parser::Dialect::CommonMark
                        && self.config.flavor != Flavor::VitePress;
                let content_indent = if stripped_code_prefix {
                    0
                } else {
                    block_lines
                        .get(1..last)
                        .unwrap_or(&[])
                        .iter()
                        .filter(|l| !l.trim().is_empty())
                        .map(|l| l.len() - l.trim_start().len())
                        .min()
                        .unwrap_or(0)
                };
                for (i, line) in block_lines.iter().enumerate() {
                    if i == 0 {
                        self.output.push_str(line.trim_start());
                    } else if line.is_empty() || (!fenced && line.trim().is_empty()) {
                    } else if i == last {
                        self.output.push_str(&prefix);
                        self.output.push_str(line);
                    } else {
                        self.output.push_str(&prefix);
                        let cut = content_indent.min(line.len());
                        self.output.push_str(&line[cut..]);
                    }
                    self.output.push('\n');
                }
            } else {
                self.format_node_sync(leading_block, 0);
                if leading_block.kind() == SyntaxKind::REFERENCE_DEFINITION {
                    let leading = &self.output[block_start..];
                    let bytes = leading.len() - leading.trim_start_matches([' ', '\t']).len();
                    self.output.drain(block_start..block_start + bytes);
                }
                if self.output.as_bytes().get(block_start) == Some(&b'\n') {
                    self.output.remove(block_start);
                }
                if hanging > 0 {
                    let block_text = self.output.split_off(block_start);
                    let prefix = " ".repeat(hanging);
                    let mut first = true;
                    for line in block_text.split_inclusive('\n') {
                        let is_blank = line.trim_end_matches('\n').is_empty();
                        if !first && !is_blank {
                            self.output.push_str(&prefix);
                        }
                        self.output.push_str(line);
                        first = false;
                    }
                }
            }

            self.format_item_blocks_after_leading(node, leading_block, hanging);
            return;
        }

        let leading_list = if self.config.dialect() == panache_parser::Dialect::Pandoc {
            empty_marker_line.and_then(SyntaxNode::next_sibling)
        } else {
            None
        };
        if let Some(leading_list) = leading_list.as_ref().or(first_non_blank_child.as_ref())
            && leading_list.kind() == SyntaxKind::LIST
            && !Self::is_empty_nested_list(leading_list)
            && (empty_marker_line.is_some() || Self::find_content_node(node).is_none())
        {
            let marker_start = self.output.len();
            self.output.push_str(&" ".repeat(total_indent));
            self.output
                .push_str(&" ".repeat(list_indent.marker_padding));
            self.output.push_str(&marker);
            self.output.push_str(&" ".repeat(list_indent.spaces_after));
            if let Some(ref cb) = checkbox {
                self.output.push_str(cb);
                self.output.push(' ');
            }
            let saved_len = self.output.len();
            self.format_node_sync(leading_list, 0);
            if self.output.as_bytes().get(saved_len) == Some(&b'\n') {
                self.output.remove(saved_len);
            }
            // The outer marker already supplies the content column.
            // Alignment padding from the first nested marker cannot move it.
            let prefix = &self.output[saved_len..];
            let padding = prefix.len() - prefix.trim_start_matches(' ').len();
            self.output.drain(saved_len..saved_len + padding);
            let marker_line_is_rule = try_parse_horizontal_rule(
                self.output[marker_start..]
                    .lines()
                    .next()
                    .unwrap_or("")
                    .trim_start(),
            )
            .is_some();
            if hanging > 0 || marker_line_is_rule {
                let inner_block = self.output.split_off(saved_len);
                if marker_line_is_rule {
                    self.output.truncate(saved_len - list_indent.spaces_after);
                    self.output.push('\n');
                }
                let prefix = " ".repeat(hanging);
                let mut first = true;
                for line in inner_block.split_inclusive('\n') {
                    let is_blank = line.trim_end_matches('\n').is_empty();
                    if (!first || marker_line_is_rule) && !is_blank {
                        self.output.push_str(&prefix);
                    }
                    self.output.push_str(line);
                    first = false;
                }
            }

            self.format_item_blocks_after_leading(node, leading_list, hanging);
            return;
        }

        let block_after_empty_marker =
            empty_marker_line
                .and_then(SyntaxNode::next_sibling)
                .filter(|child| {
                    matches!(
                        child.kind(),
                        SyntaxKind::HORIZONTAL_RULE
                            | SyntaxKind::HTML_BLOCK
                            | SyntaxKind::HTML_BLOCK_RAW
                            | SyntaxKind::HTML_BLOCK_DIV
                    )
                });
        let content_node = Self::find_content_node(node)
            .filter(|child| block_after_empty_marker.is_none() || Some(child) != empty_marker_line);

        let content_has_hard_breaks = content_node
            .as_ref()
            .map(|content| {
                content
                    .descendants_with_tokens()
                    .any(|el| el.kind() == SyntaxKind::HARD_LINE_BREAK)
            })
            .unwrap_or(false);

        let wrap_source = content_node.as_ref();

        let has_only_empty_nested_list = first_non_blank_child
            .as_ref()
            .is_some_and(|c| c.kind() == SyntaxKind::LIST && Self::is_empty_nested_list(c))
            && wrap_source.is_none_or(|source| source.text().to_string().trim().is_empty());

        let wrap_mode = self.config.wrap.clone().unwrap_or(WrapMode::Reflow);
        let content_starts_with_blockquote = content_node
            .as_ref()
            .map(|content| content.text().to_string().trim_start().starts_with('>'))
            .unwrap_or(false);
        let line_widths = [available_width];
        let lines = match wrap_mode {
            WrapMode::Preserve
            | WrapMode::Sentence
            | WrapMode::SentenceWrap
            | WrapMode::Semantic
            | WrapMode::SemanticWrap => Vec::new(),
            WrapMode::Reflow => wrap_source
                .map(|source| {
                    inline_layout::wrapped_lines_for_node(
                        &self.config,
                        &self.sentence_profile,
                        source,
                        &line_widths,
                        &|n| self.format_inline_node(n),
                        WrapStrategy::ListReflow,
                    )
                })
                .unwrap_or_default(),
        };
        let content_has_format_directive = content_node
            .as_ref()
            .map(|content| {
                crate::directives::collect_inline_directives(content)
                    .iter()
                    .any(|d| match d {
                        crate::directives::Directive::Start(kind)
                        | crate::directives::Directive::End(kind) => kind.affects_formatting(),
                    })
            })
            .unwrap_or(false);

        let preserve_lines = match wrap_mode {
            WrapMode::Preserve => content_node
                .as_ref()
                .map(|content| preserve_lines_unprefixed(content, &self.config)),
            _ if content_has_format_directive => {
                let source = content_node
                    .as_ref()
                    .map(|content| content.text().to_string())
                    .unwrap_or_default();
                Some(source.lines().map(ToString::to_string).collect::<Vec<_>>())
            }
            _ => None,
        };
        let sentence_lines: Option<Vec<String>> = match wrap_mode {
            WrapMode::Sentence
            | WrapMode::SentenceWrap
            | WrapMode::Semantic
            | WrapMode::SemanticWrap => {
                let strategy = if wrap_mode.preserves_sentence_line_breaks() {
                    WrapStrategy::ListSemantic
                } else {
                    WrapStrategy::ListSentence
                };
                wrap_source.map(|source| {
                    inline_layout::wrapped_lines_for_node(
                        &self.config,
                        &self.sentence_profile,
                        source,
                        &line_widths,
                        &|n| self.format_inline_node(n),
                        strategy,
                    )
                })
            }
            _ => None,
        };

        let heading_with_remainder = content_node
            .as_ref()
            .filter(|_| checkbox.is_none())
            .and_then(|content| self.leading_atx_heading_with_remainder(content));

        log::trace!(
            "ListItem wrapping: {} lines, hanging indent={}",
            lines.len(),
            hanging
        );

        let item_text_start = self.output.len();
        if let Some((heading_line, remainder)) = heading_with_remainder {
            self.output.push_str(&" ".repeat(total_indent));
            self.output
                .push_str(&" ".repeat(list_indent.marker_padding));
            self.output.push_str(&marker);
            self.output.push_str(&" ".repeat(list_indent.spaces_after));
            if let Some(ref cb) = checkbox {
                self.output.push_str(cb);
                self.output.push(' ');
            }
            self.output.push_str(&heading_line);
            self.output.push('\n');
            self.output.push('\n');

            for line in self.wrap_text_for_indent(node, &remainder, hanging) {
                self.output.push_str(&" ".repeat(hanging));
                self.output.push_str(line.trim_start());
                self.output.push('\n');
            }
        } else if let Some(preserve_lines) = &preserve_lines {
            let guard_pipe_separator = matches!(wrap_mode, WrapMode::Preserve)
                && self.config.dialect() == panache_parser::Dialect::Pandoc
                && self.config.parser_extensions.pipe_tables
                && preserve_lines
                    .first()
                    .is_some_and(|line| line.contains('|'));
            for (i, line) in preserve_lines.iter().enumerate() {
                let underline = line.trim_start_matches([' ', '\t']);
                let literal_underline = matches!(wrap_mode, WrapMode::Preserve)
                    && i > 0
                    && is_literal_setext_underline(underline);
                let lazy_underline = literal_underline
                    && self.config.dialect() == panache_parser::Dialect::Pandoc
                    && text_continuation.saturating_sub(total_indent) >= 2;
                if i == 0 {
                    self.output.push_str(&" ".repeat(total_indent));
                    self.output
                        .push_str(&" ".repeat(list_indent.marker_padding));
                    self.output.push_str(&marker);
                    self.output.push_str(&" ".repeat(list_indent.spaces_after));
                    if let Some(ref cb) = checkbox {
                        self.output.push_str(cb);
                        self.output.push(' ');
                    }
                } else if lazy_underline {
                    // Aligning a lazy underline with the list body can make it a heading.
                    self.output.push_str(&" ".repeat(text_continuation - 1));
                } else {
                    self.output.push_str(&" ".repeat(text_continuation));
                }
                if literal_underline
                    && underline == line
                    && self.config.dialect() == panache_parser::Dialect::CommonMark
                {
                    self.output.push('\\');
                }
                if guard_pipe_separator
                    && i == 1
                    && try_parse_pipe_separator(line).is_some()
                    && let Some(delimiter) = line.find(['|', '+'])
                {
                    // Reindenting a lazy separator can turn this prose
                    // into a pipe table while preserving its line breaks.
                    self.output.push_str(&line[..delimiter]);
                    self.output.push('\\');
                    self.output.push_str(&line[delimiter..]);
                } else {
                    self.output.push_str(if lazy_underline {
                        underline
                    } else if matches!(wrap_mode, WrapMode::Preserve) {
                        line
                    } else {
                        trim_prose_indent(node, line, &self.config)
                    });
                }
                if !has_only_empty_nested_list {
                    self.output.push('\n');
                }
            }
        } else if let Some(sentence_lines) = &sentence_lines {
            for (i, text) in sentence_lines.iter().enumerate() {
                log::trace!("  Line {}: sentence line", i);
                if i == 0 {
                    self.output.push_str(&" ".repeat(total_indent));
                    self.output
                        .push_str(&" ".repeat(list_indent.marker_padding));
                    self.output.push_str(&marker);
                    self.output.push_str(&" ".repeat(list_indent.spaces_after));

                    if let Some(ref cb) = checkbox {
                        self.output.push_str(cb);
                        self.output.push(' ');
                    }
                } else {
                    self.output.push_str(&" ".repeat(text_continuation));
                }
                if i > 0 {
                    self.output.push_str(text);
                } else {
                    let normalized = text
                        .replace("<summary>\n\t", "<summary>\n    ")
                        .replace("<summary>\n  ", "<summary>\n    ");
                    self.output.push_str(&normalized);
                }
                if !has_only_empty_nested_list {
                    self.output.push('\n');
                }
            }
        } else {
            for (i, line) in lines.iter().enumerate() {
                log::trace!("  Line {}: {} chars", i, line.len());
                if i == 0 {
                    self.output.push_str(&" ".repeat(total_indent));
                    self.output
                        .push_str(&" ".repeat(list_indent.marker_padding));
                    self.output.push_str(&marker);
                    self.output.push_str(&" ".repeat(list_indent.spaces_after));

                    if let Some(ref cb) = checkbox {
                        self.output.push_str(cb);
                        self.output.push(' ');
                    }
                } else {
                    self.output.push_str(&" ".repeat(text_continuation));
                }
                // Layout already removes container prefixes. Any remaining
                // indentation belongs to math or other embedded content.
                let rendered_line = line
                    .replace("<summary>\n\t", "<summary>\n    ")
                    .replace("<summary>\n  ", "<summary>\n    ");
                if rendered_line.contains('\n') {
                    for (idx, segment) in rendered_line.split('\n').enumerate() {
                        let segment = if content_has_hard_breaks {
                            segment
                        } else {
                            segment.trim_end()
                        };
                        if idx == 0 {
                            self.output.push_str(segment);
                        } else {
                            let trimmed = segment.trim_start();
                            if !trimmed.is_empty() {
                                self.output.push('\n');
                                self.output.push_str(&" ".repeat(text_continuation));
                                self.output.push_str(trimmed);
                            }
                        }
                    }
                } else {
                    self.output.push_str(&rendered_line);
                }
                if !has_only_empty_nested_list {
                    self.output.push('\n');
                }
            }
        }

        if self.config.dialect() == panache_parser::Dialect::Pandoc
            && self.config.parser_extensions.fenced_divs
            && checkbox.is_none()
            && content_node.as_ref().is_some_and(|content| {
                let text = content.text().to_string();
                text.trim_start().lines().next().is_some_and(|line| {
                    line.starts_with(":::")
                        && (text.starts_with(['\r', '\n'])
                            || line.trim_end().bytes().all(|byte| byte == b':'))
                })
            })
        {
            let after_marker =
                item_text_start + total_indent + list_indent.marker_padding + marker.len();
            if let Some(text) = self.output.get(after_marker..)
                && text.trim_start().lines().next().is_some_and(|line| {
                    line.starts_with(":::") && !line.trim_start_matches(':').trim().is_empty()
                })
            {
                // Normalizing a bare marker's padding can put an authored
                // colon run at the start of the item, where it opens a div.
                self.output
                    .insert(after_marker + text.len() - text.trim_start().len(), '\\');
            }
        }

        if lines.is_empty() && has_only_empty_nested_list {
            self.output.push_str(&" ".repeat(total_indent));
            self.output
                .push_str(&" ".repeat(list_indent.marker_padding));
            self.output.push_str(&marker);
            self.output.push(' '); // Space before nested marker
        }
        let bare_html_marker = block_after_empty_marker.as_ref().is_some_and(|block| {
            matches!(
                block.kind(),
                SyntaxKind::HTML_BLOCK | SyntaxKind::HTML_BLOCK_RAW | SyntaxKind::HTML_BLOCK_DIV
            )
        });
        let bare_html_content_indent = (bare_html_marker
            && self.config.dialect() == panache_parser::Dialect::Pandoc
            && !self.config.parser_extensions.four_space_rule)
            .then(|| hanging - list_indent.spaces_after);
        if bare_html_marker {
            self.output
                .push_str(&" ".repeat(total_indent + list_indent.marker_padding));
            self.output.push_str(&marker);
            self.output.push('\n');
        }

        for child in node.children() {
            if block_after_empty_marker.is_some() && Some(&child) == empty_marker_line {
                continue;
            }
            match child.kind() {
                k if Self::is_item_content_block(k) => {
                    if Self::is_marker_only_blockquote_continuation(&child) {
                        continue;
                    }

                    let is_content_node = content_node.as_ref() == Some(&child);
                    let in_ignore_region = self.directive_tracker.is_formatting_ignored();

                    if !is_content_node || in_ignore_region {
                        let content_indent = list_indent.hanging_indent(total_indent);
                        if in_ignore_region {
                            self.format_node_sync(&child, 0);
                        } else {
                            self.format_list_continuation_paragraph(&child, content_indent);
                        }
                    }
                }
                SyntaxKind::LIST => {
                    if Self::is_empty_nested_list(&child) {
                        if self.config.dialect() == panache_parser::Dialect::Pandoc
                            && child.prev_sibling().is_some_and(|prev| {
                                Self::is_item_content_block(prev.kind())
                                    && prev.text().to_string().lines().nth(1).is_none()
                            })
                            && !self.output.ends_with("\n\n")
                        {
                            self.output.push('\n');
                        }
                        if !has_only_empty_nested_list
                            || first_non_blank_child.as_ref() != Some(&child)
                        {
                            self.output.push_str(&" ".repeat(hanging));
                        }
                        let nested_marker = Self::extract_list_marker(
                            &child
                                .children()
                                .find(|c| c.kind() == SyntaxKind::LIST_ITEM)
                                .unwrap(),
                        )
                        .unwrap_or_else(|| "-".to_string());
                        self.output.push_str(&nested_marker);
                        self.output.push('\n');
                    } else {
                        self.format_node_sync(&child, list_indent.hanging_indent(total_indent));
                    }
                }
                SyntaxKind::CODE_BLOCK => {
                    let content_indent = list_indent.hanging_indent(total_indent);
                    self.format_indented_code_block(&child, content_indent);
                }
                SyntaxKind::FENCED_DIV => {
                    // This div needs to start at the item's actual content
                    // column, which has no padding after a bare marker.
                    self.format_node_sync(&child, bare_html_content_indent.unwrap_or(hanging));
                }
                SyntaxKind::BLOCK_QUOTE => {
                    let follows_primary_content = child
                        .prev_sibling()
                        .map(|prev| Self::is_item_content_block(prev.kind()))
                        .unwrap_or(false);

                    if content_starts_with_blockquote && follows_primary_content {
                        if self.output.ends_with('\n') {
                            self.output.pop();
                        }

                        let mut pieces: Vec<String> = Vec::new();
                        let child_text = child.text().to_string();
                        for line in child_text.lines() {
                            let trimmed = line.trim_start();
                            let content = if let Some(rest) = trimmed.strip_prefix('>') {
                                rest.trim_start()
                            } else {
                                trimmed
                            };
                            if !content.is_empty() {
                                pieces.push(content.to_string());
                            }
                        }

                        if !pieces.is_empty() {
                            self.output.push(' ');
                            self.output.push_str(&pieces.join(" "));
                        }
                        self.output.push('\n');
                    } else {
                        let content_indent = list_indent.hanging_indent(total_indent);
                        self.format_node_sync(&child, content_indent);
                    }
                }
                SyntaxKind::HORIZONTAL_RULE => {
                    let no_content_emitted = lines.is_empty()
                        && preserve_lines.is_none()
                        && sentence_lines.is_none()
                        && content_node.is_none()
                        && !has_only_empty_nested_list;
                    let prev_kind = child
                        .siblings(rowan::Direction::Prev)
                        .skip(1)
                        .find(|sibling| {
                            sibling.kind() != SyntaxKind::BLANK_LINE
                                && Some(sibling) != empty_marker_line
                        })
                        .map(|sibling| sibling.kind());
                    let is_first_real_child = !matches!(
                        prev_kind,
                        Some(SyntaxKind::PLAIN)
                            | Some(SyntaxKind::PARAGRAPH)
                            | Some(SyntaxKind::FIGURE)
                            | Some(SyntaxKind::HEADING)
                            | Some(SyntaxKind::CODE_BLOCK)
                            | Some(SyntaxKind::BLOCK_QUOTE)
                            | Some(SyntaxKind::LIST)
                            | Some(SyntaxKind::HORIZONTAL_RULE)
                            | Some(SyntaxKind::HTML_BLOCK)
                            | Some(SyntaxKind::HTML_BLOCK_RAW)
                            | Some(SyntaxKind::HTML_BLOCK_DIV)
                            | Some(SyntaxKind::PIPE_TABLE)
                            | Some(SyntaxKind::GRID_TABLE)
                            | Some(SyntaxKind::SIMPLE_TABLE)
                            | Some(SyntaxKind::MULTILINE_TABLE)
                    );
                    if no_content_emitted && is_first_real_child {
                        self.output.push_str(&" ".repeat(total_indent));
                        self.output
                            .push_str(&" ".repeat(list_indent.marker_padding));
                        self.output.push_str(&marker);
                        let hr_text: String = child
                            .children_with_tokens()
                            .filter_map(|el| el.into_token())
                            .filter(|t| t.kind() == SyntaxKind::HORIZONTAL_RULE)
                            .map(|t| t.text().to_string())
                            .collect();
                        let mut rule = hr_text.trim();
                        if self.config.dialect() == panache_parser::Dialect::Pandoc
                            && try_parse_horizontal_rule(&format!("{marker} {rule}")).is_some()
                            && child
                                .next_sibling()
                                .is_some_and(|next| next.kind() == SyntaxKind::HEADING)
                        {
                            rule = "* * *";
                        }
                        // Joining a dashed rule to a dash marker would turn
                        // the whole list item into a top-level rule.
                        if checkbox.is_none()
                            && try_parse_horizontal_rule(&format!("{marker} {rule}")).is_some()
                        {
                            self.output.push('\n');
                            self.output.push_str(&" ".repeat(hanging));
                        } else {
                            self.output.push_str(&" ".repeat(list_indent.spaces_after));
                            if let Some(ref cb) = checkbox {
                                self.output.push_str(cb);
                                self.output.push(' ');
                            }
                        }
                        self.output.push_str(rule);
                        self.output.push('\n');
                    } else {
                        let content_indent = list_indent.hanging_indent(total_indent);
                        self.format_node_sync(&child, content_indent);
                    }
                }
                SyntaxKind::BLANK_LINE => {
                    if !self.output.ends_with("\n\n") {
                        self.output.push('\n');
                    }
                }
                SyntaxKind::HTML_BLOCK
                | SyntaxKind::HTML_BLOCK_RAW
                | SyntaxKind::HTML_BLOCK_DIV => {
                    let no_content_emitted = lines.is_empty()
                        && preserve_lines.is_none()
                        && sentence_lines.is_none()
                        && content_node.is_none()
                        && !has_only_empty_nested_list;
                    let is_first_real_child = !child
                        .siblings(rowan::Direction::Prev)
                        .skip(1)
                        .any(|sibling| sibling.kind() != SyntaxKind::BLANK_LINE);
                    if no_content_emitted
                        && is_first_real_child
                        && block_after_empty_marker.as_ref() != Some(&child)
                    {
                        self.output.push_str(&" ".repeat(total_indent));
                        self.output
                            .push_str(&" ".repeat(list_indent.marker_padding));
                        self.output.push_str(&marker);
                        self.output.push_str(&" ".repeat(list_indent.spaces_after));
                        if let Some(ref cb) = checkbox {
                            self.output.push_str(cb);
                            self.output.push(' ');
                        }
                        let html_offset = self.html_content_offset(&child);
                        let quoted = child
                            .ancestors()
                            .any(|node| node.kind() == SyntaxKind::BLOCK_QUOTE);
                        let quoted_raw = child.kind() == SyntaxKind::HTML_BLOCK_RAW && quoted;
                        let content_indent = list_indent.hanging_indent(total_indent);
                        if self.config.dialect() == panache_parser::Dialect::CommonMark
                            || quoted
                            || (child.kind() == SyntaxKind::HTML_BLOCK
                                && html_offset != content_indent)
                            || (child.kind() == SyntaxKind::HTML_BLOCK_DIV
                                && (html_offset != self.container_content_offset(&child)
                                    || (html_offset != content_indent
                                        && !self.config.parser_extensions.four_space_rule)))
                        {
                            let reindent =
                                (if quoted_raw { 0 } else { html_offset }, content_indent);
                            self.format_html_block_reindented(&child, Some(reindent));
                        } else if child.kind() == SyntaxKind::HTML_BLOCK_RAW
                            && !self.config.parser_extensions.four_space_rule
                            && checkbox.is_none()
                        {
                            self.format_pandoc_raw_html_after_list_marker(&child, content_indent);
                        } else {
                            let block_text = child.text().to_string();
                            let trimmed = block_text.trim_end_matches('\n');
                            self.output.push_str(trimmed);
                            self.output.push('\n');
                        }
                    } else {
                        // A bare marker has no padding on its own line.
                        // Reindent the HTML relative to that actual column.
                        let content_indent = if let Some(content_indent) = bare_html_content_indent
                        {
                            content_indent
                        } else if bare_html_marker
                            && self.config.dialect() == panache_parser::Dialect::Pandoc
                        {
                            // The reader already used its fixed indent for
                            // this bare marker, so keep the source spacing.
                            self.html_content_offset(&child)
                        } else {
                            hanging
                        };
                        self.format_node_sync(&child, content_indent);
                    }
                }
                SyntaxKind::PIPE_TABLE
                | SyntaxKind::GRID_TABLE
                | SyntaxKind::SIMPLE_TABLE
                | SyntaxKind::MULTILINE_TABLE => {
                    let no_content_emitted = lines.is_empty()
                        && preserve_lines.is_none()
                        && sentence_lines.is_none()
                        && content_node.is_none()
                        && !has_only_empty_nested_list;
                    let prev_kind = child
                        .siblings(rowan::Direction::Prev)
                        .skip(1)
                        .find(|sibling| sibling.kind() != SyntaxKind::BLANK_LINE)
                        .map(|sibling| sibling.kind());
                    let is_first_real_child = !matches!(
                        prev_kind,
                        Some(SyntaxKind::PLAIN)
                            | Some(SyntaxKind::PARAGRAPH)
                            | Some(SyntaxKind::FIGURE)
                            | Some(SyntaxKind::HEADING)
                            | Some(SyntaxKind::CODE_BLOCK)
                            | Some(SyntaxKind::BLOCK_QUOTE)
                            | Some(SyntaxKind::LIST)
                            | Some(SyntaxKind::HORIZONTAL_RULE)
                            | Some(SyntaxKind::HTML_BLOCK)
                            | Some(SyntaxKind::HTML_BLOCK_RAW)
                            | Some(SyntaxKind::HTML_BLOCK_DIV)
                            | Some(SyntaxKind::PIPE_TABLE)
                            | Some(SyntaxKind::GRID_TABLE)
                            | Some(SyntaxKind::SIMPLE_TABLE)
                            | Some(SyntaxKind::MULTILINE_TABLE)
                    );
                    let content_indent = list_indent.hanging_indent(total_indent);
                    let prefix_width = total_indent
                        + list_indent.marker_padding
                        + marker.len()
                        + list_indent.spaces_after;
                    if no_content_emitted
                        && is_first_real_child
                        && checkbox.is_none()
                        && prefix_width == content_indent
                    {
                        let prefix = format!(
                            "{}{}{}{}",
                            " ".repeat(total_indent),
                            " ".repeat(list_indent.marker_padding),
                            marker,
                            " ".repeat(list_indent.spaces_after),
                        );
                        let table_str = self.render_to_buffer(&child, content_indent, 0);
                        let first_line_indent = " ".repeat(content_indent);
                        let table_body = table_str
                            .strip_prefix(&first_line_indent)
                            .unwrap_or(&table_str);
                        let opening_line = table_body.lines().next().unwrap_or_default();
                        // A dash marker and a dashed table separator can form a rule.
                        if self.config.dialect() == panache_parser::Dialect::Pandoc
                            && try_parse_horizontal_rule(&format!("{marker} {opening_line}"))
                                .is_some()
                        {
                            self.output.push_str(prefix.trim_end());
                            self.output.push('\n');
                            self.output.push_str(&table_str);
                        } else {
                            self.output.push_str(&prefix);
                            self.output.push_str(table_body);
                        }
                    } else {
                        self.format_node_sync(&child, content_indent);
                    }
                }
                _ => {
                    let content_indent = list_indent.hanging_indent(total_indent);
                    self.format_node_sync(&child, content_indent);
                }
            }
        }
    }
}
