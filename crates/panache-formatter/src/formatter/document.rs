use crate::formatter::Formatter;
use crate::syntax::{AstNode, SyntaxKind, SyntaxNode, YamlMetadata};
use panache_parser::parser::blocks::headings::try_parse_setext_heading;
use panache_parser::parser::blocks::horizontal_rules::try_parse_horizontal_rule;
use rowan::NodeOrToken;

use super::code_blocks::list_ends_in_unclosed_fence;
use super::preserve::has_indented_quoted_code_in_list;
use super::utils::is_block_element;

impl Formatter {
    pub(super) fn format_document(&mut self, node: &SyntaxNode, indent: usize) {
        for element in node.children_with_tokens() {
            match element {
                NodeOrToken::Node(child) if self.should_process_top_level_node(&child) => {
                    if self.config.wrap == Some(crate::config::WrapMode::Preserve)
                        && self.config.dialect() == panache_parser::Dialect::CommonMark
                        && matches!(child.kind(), SyntaxKind::BLOCK_QUOTE | SyntaxKind::LIST)
                        && has_indented_quoted_code_in_list(&child)
                    {
                        self.consecutive_blank_lines = 0;
                        self.output.push_str(&child.text().to_string());
                        if !self.output.ends_with('\n') {
                            self.output.push('\n');
                        }
                        for directive in child.descendants().filter_map(|node| {
                            crate::directives::extract_directive_from_node(&node)
                        }) {
                            self.directive_tracker.process_directive(&directive);
                        }
                    } else {
                        self.format_node_sync(&child, indent);
                    }
                }
                NodeOrToken::Token(token) => match token.kind() {
                    SyntaxKind::WHITESPACE | SyntaxKind::NEWLINE => {}
                    SyntaxKind::BLANK_LINE if !self.output.is_empty() => self.output.push('\n'),
                    SyntaxKind::NONBREAKING_SPACE => self.output.push_str(r"\ "),
                    _ => self.output.push_str(token.text()),
                },
                _ => {}
            }
        }
    }

    pub(super) fn format_heading_block(&mut self, node: &SyntaxNode, indent: usize) {
        log::trace!("Formatting heading");
        let previous = node.prev_sibling();
        let follows_line_block_in_list_div = previous
            .as_ref()
            .is_some_and(super::blocks::line_block_in_list_div);
        let preserve_ordered_setext = super::headings::preserve_ordered_setext(node, &self.config);
        if !follows_line_block_in_list_div
            && !preserve_ordered_setext
            && !previous.as_ref().is_some_and(|previous| {
                super::headings::preserve_ordered_setext(previous, &self.config)
            })
            && previous.is_some_and(|previous| is_block_element(previous.kind()))
            && !self.output.is_empty()
            && self.output.ends_with('\n')
            && !self.output.ends_with("\n\n")
        {
            self.output.push('\n');
        }

        self.output.push_str(&" ".repeat(indent));
        self.output.push_str(&self.format_heading(node, indent));
        self.output.push('\n');

        if !follows_line_block_in_list_div
            && !preserve_ordered_setext
            && let Some(next) = node.next_sibling()
            && !super::headings::preserve_ordered_setext(&next, &self.config)
            && (is_block_element(next.kind()) || next.kind() == SyntaxKind::HEADING)
            && !(self.config.formatter_extensions.blank_before_header
                && self.paragraph_starts_with_atx_heading_candidate(&next))
            && !self.output.ends_with("\n\n")
        {
            self.output.push('\n');
        }
    }

    pub(super) fn format_horizontal_rule(&mut self, node: &SyntaxNode, indent: usize) {
        let previous = node.prev_sibling();
        let follows_line_block_in_list_div = previous
            .as_ref()
            .is_some_and(super::blocks::line_block_in_list_div);
        if !follows_line_block_in_list_div
            // A blank before the outdented rule would become code payload.
            && !(self.config.dialect() == panache_parser::Dialect::CommonMark
                && previous.is_some_and(|prev| prev.kind() == SyntaxKind::LIST
                    && list_ends_in_unclosed_fence(prev)))
            && !self.output.is_empty()
            && self.output.ends_with('\n')
            && !self.output.ends_with("\n\n")
        {
            self.output.push('\n');
        }
        self.output.push_str(&" ".repeat(indent));
        let rule = self.horizontal_rule_text(self.config.line_width.saturating_sub(indent));
        // These rules may touch preceding text and become a Setext underline.
        let follows_footnote_text = self.config.dialect() == panache_parser::Dialect::CommonMark
            && node
                .parent()
                .is_some_and(|parent| parent.kind() == SyntaxKind::FOOTNOTE_DEFINITION)
            && node.prev_sibling().is_some_and(|prev| {
                matches!(
                    prev.kind(),
                    SyntaxKind::PLAIN | SyntaxKind::PARAGRAPH | SyntaxKind::HUGO_SHORTCODE_BLOCK
                )
            });
        self.output.push_str(
            if (follows_line_block_in_list_div || follows_footnote_text) && rule.starts_with('-') {
                "* * *"
            } else {
                &rule
            },
        );
        self.output.push('\n');

        if !follows_line_block_in_list_div
            && let Some(next) = node.next_sibling()
            && is_block_element(next.kind())
            && !self.output.ends_with("\n\n")
        {
            self.output.push('\n');
            self.consecutive_blank_lines = 1;
        }
    }

    pub(super) fn format_reference_definition(&mut self, node: &SyntaxNode, indent: usize) {
        let mut text = crate::syntax::text_without_line_prefixes(node);
        let parent = node.parent().map(|parent| parent.kind());
        if self.config.dialect() == panache_parser::Dialect::CommonMark
            && matches!(
                parent,
                Some(SyntaxKind::LIST_ITEM | SyntaxKind::BLOCK_QUOTE)
            )
            && let Some((label, rest)) = text.split_once('\n')
            && label.trim_end().ends_with(':')
            && rest.lines().next().is_some_and(|line| {
                let line = line.trim_start_matches([' ', '\t']);
                try_parse_setext_heading(&["text\n", line], 0).is_some()
                    || try_parse_horizontal_rule(line).is_some()
                    || self.config.parser_extensions.raw_html && line.starts_with('<')
            })
        {
            text = format!(
                "{} {}",
                label.trim_end(),
                rest.trim_start_matches([' ', '\t'])
            );
        }
        let text = match parent {
            Some(SyntaxKind::VITEPRESS_CONTAINER) => {
                let source_indent = self.container_content_offset(node);
                super::raw::reindent_lines(&text, source_indent, indent, false).unwrap_or(text)
            }
            Some(SyntaxKind::FENCED_DIV) if self.container_content_offset(node) > 0 => {
                // The first line retains its source indent as WHITESPACE.
                // Continuation lines already lost their LINE_PREFIX tokens.
                let first = text.split_inclusive('\n').next().unwrap_or_default();
                let source_indent = self.container_content_offset(node);
                let mut adjusted = super::raw::reindent_lines(first, source_indent, indent, false)
                    .unwrap_or_else(|| first.to_string());
                let continuation = &text[first.len()..];
                if let Some(continuation) =
                    super::raw::reindent_lines(continuation, 0, indent, false)
                {
                    adjusted.push_str(&continuation);
                }
                adjusted
            }
            Some(SyntaxKind::BLOCK_QUOTE)
                if self.config.dialect() == panache_parser::Dialect::Pandoc =>
            {
                // A lazy definition may start with code-level indentation.
                // Once the quote marker is explicit, this indent makes code.
                text.trim_start_matches([' ', '\t']).to_owned()
            }
            Some(SyntaxKind::FOOTNOTE_DEFINITION) => {
                if node
                    .descendants_with_tokens()
                    .any(|element| element.kind() == SyntaxKind::LINE_PREFIX)
                {
                    let text = text.trim_start_matches([' ', '\t']);
                    super::raw::reindent_lines(text, 0, indent, false)
                        .unwrap_or_else(|| text.to_owned())
                } else {
                    let bytes = text.len() - text.trim_start_matches([' ', '\t']).len();
                    let source_indent = Self::advance_col(0, &text[..bytes]);
                    super::raw::reindent_lines(&text, source_indent, indent, false).unwrap_or(text)
                }
            }
            Some(SyntaxKind::LIST_ITEM) if indent > 0 => {
                // The first line can still carry source indentation when
                // the parser accepts a definition in a list item.
                let text = text.trim_start_matches([' ', '\t']);
                super::raw::reindent_lines(text, 0, indent, false)
                    .unwrap_or_else(|| text.to_owned())
            }
            Some(SyntaxKind::DOCUMENT)
                if text.starts_with(' ')
                    && self.config.dialect() == panache_parser::Dialect::CommonMark
                    && node
                        .siblings(rowan::Direction::Prev)
                        .skip(1)
                        .find(|prev| prev.kind() != SyntaxKind::BLANK_LINE)
                        .is_some_and(|prev| prev.kind() == SyntaxKind::LIST) =>
            {
                // The preceding list can have a smaller indent after formatting.
                text.trim_start_matches(' ').to_owned()
            }
            _ => text,
        };
        self.output.push_str(text.trim_end());
        if !self.output.ends_with('\n') {
            self.output.push('\n');
        }

        if let Some(next) = node.next_sibling()
            && is_block_element(next.kind())
            && next.kind() != SyntaxKind::REFERENCE_DEFINITION
            && next.kind() != SyntaxKind::FOOTNOTE_DEFINITION
            // A blank would let a standalone tag start a raw HTML block.
            && !(self.config.dialect() == panache_parser::Dialect::CommonMark
                && matches!(next.kind(), SyntaxKind::PARAGRAPH | SyntaxKind::PLAIN)
                && (next.first_child()
                    .is_some_and(|child| child.kind() == SyntaxKind::INLINE_HTML)
                    && parent == Some(SyntaxKind::BLOCK_QUOTE)
                    || parent != Some(SyntaxKind::BLOCK_QUOTE)
                        && self.config.wrap == Some(crate::config::WrapMode::Preserve)
                        && next.first_token().is_some_and(|token| {
                            token.text().starts_with("    ")
                                || token.text().trim_start_matches(' ').starts_with('\t')
                        })))
            && !self.output.ends_with("\n\n")
        {
            self.output.push('\n');
        }
    }

    pub(super) fn format_metadata_block(&mut self, node: &SyntaxNode, indent: usize) {
        let body = YamlMetadata::cast(node.clone()).and_then(|yaml| yaml.content_node());
        let prefix = " ".repeat(indent);
        let reindent = node.first_token().is_some_and(|delimiter| {
            let text = delimiter.text();
            let stripped = text.trim_start_matches([' ', '\t']);
            text[..text.len() - stripped.len()] != prefix
        }) && body.is_some_and(|body| {
            // Invalid YAML is emitted as opaque text.
            !body
                .children_with_tokens()
                .any(|el| el.kind() == SyntaxKind::TEXT)
        });
        if reindent {
            // Lazy continuation lines have different source indents. Reuse
            // the parser's per-line prefixes so YAML columns stay unchanged.
            let mut stripped = String::new();
            for token in node
                .descendants_with_tokens()
                .filter_map(|el| el.into_token())
            {
                match token.kind() {
                    SyntaxKind::YAML_LINE_PREFIX => {}
                    SyntaxKind::YAML_METADATA_DELIM => {
                        stripped.push_str(token.text().trim_start_matches([' ', '\t']));
                    }
                    _ => stripped.push_str(token.text()),
                }
            }
            for line in stripped.split_inclusive('\n') {
                if !matches!(line, "\n" | "\r\n") {
                    self.output.push_str(&prefix);
                }
                self.output.push_str(line);
            }
        } else {
            self.output.push_str(&node.text().to_string());
        }
        if !self.output.ends_with('\n') {
            self.output.push('\n');
        }
        if let Some(next) = node.next_sibling()
            && is_block_element(next.kind())
            && !self.output.ends_with("\n\n")
        {
            self.output.push('\n');
            self.consecutive_blank_lines = 1;
        }
    }

    pub(super) fn format_blank_line(&mut self) {
        if !self.output.is_empty() && self.consecutive_blank_lines < 1 {
            self.output.push('\n');
            self.consecutive_blank_lines += 1;
        }
    }
}
