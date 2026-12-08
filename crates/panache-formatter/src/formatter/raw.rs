use crate::directives::extract_directive_from_node;
use crate::formatter::Formatter;
use crate::syntax::{
    AstNode, MystDirective, SyntaxKind, SyntaxNode, TexBlock, TomlMetadata, quote_tab_indent,
    text_without_line_prefixes,
};
use rowan::NodeOrToken;

use super::code_blocks::{determine_fence_length, strip_leading_spaces_budget};
use super::math;

impl Formatter {
    pub(super) fn html_starts_on_marker_line(&self, node: &SyntaxNode) -> bool {
        let mut previous = node.first_token().and_then(|token| token.prev_token());
        // A continuation can have prefix tokens immediately before the
        // opener. The preceding newline still starts a new line.
        while let Some(prefix) = previous.as_ref().filter(|token| {
            matches!(
                token.kind(),
                SyntaxKind::LINE_PREFIX | SyntaxKind::WHITESPACE
            )
        }) {
            previous = prefix.prev_token();
        }
        previous.is_some_and(|token| !token.text().ends_with('\n'))
    }

    pub(super) fn format_pandoc_raw_html_after_list_marker(
        &mut self,
        node: &SyntaxNode,
        indent: usize,
    ) {
        let text = node.text().to_string();
        let text = text.trim_end_matches('\n');
        let from = node
            .first_token()
            .as_ref()
            .map_or(indent, crate::syntax::source_column);
        if from == indent {
            self.output.push_str(text);
        } else {
            let mut lines = text.split('\n');
            self.output.push_str(lines.next().unwrap_or_default());
            for line in lines {
                self.output.push('\n');
                let content = line.trim_start_matches([' ', '\t']);
                let columns = Self::advance_col(0, &line[..line.len() - content.len()]);
                // Pandoc strips the list indent only when the line reaches
                // that column. A shorter nonblank indent is all raw content.
                if columns >= from || !content.trim_matches('\r').is_empty() {
                    let payload_indent = columns.checked_sub(from).unwrap_or(columns);
                    self.output
                        .extend(std::iter::repeat_n(' ', indent + payload_indent));
                }
                self.output.push_str(content);
            }
        }
        self.output.push('\n');
    }

    /// Format an HTML block, optionally moving its container indentation.
    ///
    /// An HTML block that continues a list item or definition keeps its source
    /// indentation in its text. When the formatter moves the container's content
    /// column (normalizing `-   ` to `- `, say), `reindent = Some((from, to))`
    /// swaps the source column `from` for the formatted column `to` on body
    /// lines. The first line skips this adjustment when it follows the list
    /// marker, whose indentation has already been emitted. A Pandoc HTML div
    /// inside a fenced div can have lazy lines with less than `from` columns.
    pub(super) fn format_html_block_reindented(
        &mut self,
        node: &SyntaxNode,
        reindent: Option<(usize, usize)>,
    ) {
        self.process_format_directive(node);

        let nested_div_reindent = node.kind() == SyntaxKind::HTML_BLOCK_DIV
            && reindent.is_some_and(|(from, to)| {
                from > self.container_content_offset(node)
                    || (from > to
                        && node
                            .parent()
                            .is_some_and(|parent| parent.kind() == SyntaxKind::FENCED_DIV))
            })
            && !self.directive_tracker.is_formatting_ignored();
        let quoted_commonmark_indent = reindent.map(|(from, _)| from).filter(|_| {
            self.config.dialect() == panache_parser::Dialect::CommonMark
                && node
                    .ancestors()
                    .any(|ancestor| ancestor.kind() == SyntaxKind::BLOCK_QUOTE)
        });
        let directly_quoted_commonmark = self.config.dialect()
            == panache_parser::Dialect::CommonMark
            && node
                .parent()
                .is_some_and(|parent| parent.kind() == SyntaxKind::BLOCK_QUOTE);
        let definition_indent = reindent
            .filter(|(from, _)| {
                *from == 0
                    && self.config.dialect() == panache_parser::Dialect::Pandoc
                    && node.kind() == SyntaxKind::HTML_BLOCK_RAW
                    && node
                        .parent()
                        .is_some_and(|parent| parent.kind() == SyntaxKind::DEFINITION)
            })
            .map(|(_, to)| to);
        let quote_depth = node
            .ancestors()
            .filter(|ancestor| ancestor.kind() == SyntaxKind::BLOCK_QUOTE)
            .count();
        let in_quote = quote_depth > 0;
        let quoted_div_indent = (in_quote
            && node.kind() == SyntaxKind::HTML_BLOCK_DIV
            && self.config.dialect() == panache_parser::Dialect::Pandoc)
            .then(|| self.html_content_offset(node));
        let keep_lifted_quote_prefixes = in_quote
            && node.kind() == SyntaxKind::HTML_BLOCK
            && node
                .parent()
                .is_some_and(|parent| parent.kind() == SyntaxKind::LIST_ITEM)
            && self.html_starts_on_marker_line(node);
        let mut text = String::new();
        let mut after_marker = false;
        let mut prefix_start = 0;
        let mut quote_markers = 0;
        for element in node.descendants_with_tokens() {
            let NodeOrToken::Token(token) = element else {
                continue;
            };
            if token.kind() == SyntaxKind::LINE_PREFIX {
                // Raw blocks have no parsed inner containers. Their entire
                // prefix belongs to the enclosing container, which emits it.
                if node.kind() == SyntaxKind::HTML_BLOCK_RAW
                    || self.config.dialect() == panache_parser::Dialect::CommonMark
                    || (nested_div_reindent
                        && token
                            .parent()
                            .is_some_and(|parent| parent.kind() == SyntaxKind::BLANK_LINE))
                {
                    continue;
                }
                if keep_lifted_quote_prefixes
                    && token
                        .parent_ancestors()
                        .take_while(|ancestor| ancestor != node)
                        .any(|ancestor| ancestor.kind() == SyntaxKind::BLOCK_QUOTE)
                {
                    // This lifted quote carries its outer markers in the
                    // source. The list formatter can emit those lines as is.
                    text.push_str(token.text());
                    continue;
                }
                if in_quote && token.text().contains('>') {
                    // The enclosing quote emits its own list indentation and
                    // marker. Keep only indentation inside the quote.
                    text.truncate(prefix_start);
                    after_marker = true;
                    quote_markers += token.text().bytes().filter(|&b| b == b'>').count();
                } else if after_marker {
                    after_marker = false;
                } else {
                    text.push_str(token.text());
                }
                continue;
            }
            if let Some(indent) = quoted_div_indent
                && quote_markers < quote_depth
                && Self::advance_col(0, &text[prefix_start..]) >= indent + 4
                && token
                    .parent_ancestors()
                    .take_while(|ancestor| ancestor != node)
                    .last()
                    .is_some_and(|child| {
                        matches!(child.kind(), SyntaxKind::PARAGRAPH | SyntaxKind::PLAIN)
                    })
            {
                // Pandoc gobbles the indentation on an unmarked line in a
                // quoted div. After restoring the marker it could become code.
                text.truncate(prefix_start);
                text.extend(std::iter::repeat_n(' ', indent));
            }
            quote_markers = 0;
            after_marker = false;
            let raw = token.text();
            if let Some(to) = definition_indent
                && (text.is_empty() || text.ends_with('\n'))
            {
                let body = raw.trim_start_matches([' ', '\t']);
                let padding = &raw[..raw.len() - body.len()];
                if padding.contains('\t') {
                    let from = crate::syntax::source_column(&token);
                    if from % 4 != to % 4 {
                        // A shifted tab stop would change the raw payload.
                        let columns = Self::advance_col(from, padding) - from;
                        text.extend(std::iter::repeat_n(' ', columns));
                        text.push_str(body);
                        prefix_start = text.len();
                        continue;
                    }
                }
            }
            if directly_quoted_commonmark && let Some(columns) = quote_tab_indent(&token) {
                // The quote consumed the first column of this tab. Once
                // the formatter emits its own space after '>', only the
                // tab's remaining source columns belong in the HTML.
                text.extend(std::iter::repeat_n(' ', columns));
                text.push_str(&raw[1..]);
                prefix_start = text.len();
                continue;
            }
            if let Some(from) = quoted_commonmark_indent
                && (text.is_empty() || text.ends_with('\n'))
            {
                let after_spaces = raw.trim_start_matches(' ');
                let spaces = raw.len() - after_spaces.len();
                if spaces < from && after_spaces.starts_with('\t') {
                    // Expand tabs that contribute to the container prefix.
                    // Tabs after that prefix belong to the raw HTML payload.
                    let start = crate::syntax::source_column(&token);
                    let quote_padding = usize::from(quote_tab_indent(&token).is_some());
                    let mut column = start + spaces;
                    let mut bytes = spaces;
                    for byte in after_spaces.bytes() {
                        if column - start >= from + quote_padding {
                            break;
                        }
                        match byte {
                            b' ' => column += 1,
                            b'\t' => column += 4 - column % 4,
                            _ => break,
                        }
                        bytes += 1;
                    }
                    text.extend(std::iter::repeat_n(' ', column - start - quote_padding));
                    text.push_str(&raw[bytes..]);
                    prefix_start = text.len();
                    continue;
                }
            }
            text.push_str(raw);
            prefix_start = text.len();
        }
        // A prefix-only final line still belongs to the raw block without a
        // source newline; the enclosing container must emit that blank line.
        if text.ends_with('\n')
            && node
                .last_token()
                .is_some_and(|token| token.kind() == SyntaxKind::LINE_PREFIX)
        {
            text.push('\n');
        }
        if !self.directive_tracker.is_formatting_ignored()
            && let Some(directive) = node.parent().and_then(MystDirective::cast)
        {
            let offset = self.myst_directive_fence_offset(directive.syntax());
            if offset > 0 {
                text = text
                    .split_inclusive('\n')
                    .map(|line| strip_leading_spaces_budget(line, offset))
                    .collect();
            }
        }
        let starts_on_marker_line = node
            .parent()
            .is_none_or(|parent| parent.kind() != SyntaxKind::VITEPRESS_CONTAINER)
            && self.html_starts_on_marker_line(node);
        if let Some((from, mut to)) = reindent
            && !self.directive_tracker.is_formatting_ignored()
        {
            // The paragraph can own a lazy raw HTML opener's indentation.
            let from = if matches!(
                node.kind(),
                SyntaxKind::HTML_BLOCK_RAW | SyntaxKind::HTML_BLOCK_DIV
            ) && !starts_on_marker_line
                && node
                    .parent()
                    .is_some_and(|parent| parent.kind() == SyntaxKind::LIST_ITEM)
                && !node
                    .ancestors()
                    .any(|ancestor| ancestor.kind() == SyntaxKind::BLOCK_QUOTE)
            {
                if let Some(prefix) = node
                    .first_token()
                    .and_then(|token| token.prev_token())
                    .filter(|token| {
                        token.kind() == SyntaxKind::LINE_PREFIX
                            && token
                                .text()
                                .bytes()
                                .all(|byte| matches!(byte, b' ' | b'\t'))
                            && token.parent() == node.prev_sibling()
                    })
                {
                    text.insert_str(0, prefix.text());
                    let column = Self::advance_col(0, prefix.text());
                    if super::fenced_divs::is_open_html_div(node) {
                        // Keep a lazy unclosed div at its opener's column.
                        // Pushing its body deeper can turn prose into code.
                        to = to.min(column);
                    }
                    column
                } else if node.kind() == SyntaxKind::HTML_BLOCK_RAW
                    || node
                        .prev_sibling()
                        .is_some_and(|prev| prev.kind() == SyntaxKind::PLAIN)
                {
                    // The opener can carry extra indentation beyond the
                    // list column. Use the shared indent of the raw lines.
                    let shared = text
                        .lines()
                        .filter(|line| !line.trim_matches([' ', '\t', '\r']).is_empty())
                        .map(|line| {
                            let bytes = line.len() - line.trim_start_matches([' ', '\t']).len();
                            Self::advance_col(0, &line[..bytes])
                        })
                        .min()
                        .unwrap_or(from);
                    if shared == 0 && node.kind() == SyntaxKind::HTML_BLOCK_DIV {
                        // Moving an outdented div would move its body into the list.
                        to = 0;
                    }
                    shared
                } else {
                    from
                }
            } else {
                from
            };
            let allow_outdent = nested_div_reindent
                && self.config.dialect() == panache_parser::Dialect::Pandoc
                && node
                    .parent()
                    .is_some_and(|parent| parent.kind() == SyntaxKind::FENCED_DIV);
            if let Some(moved) =
                reindent_container_lines(&text, from, to, starts_on_marker_line, allow_outdent)
            {
                text = moved;
            } else if !node
                .ancestors()
                .any(|ancestor| ancestor.kind() == SyntaxKind::BLOCK_QUOTE)
                && node
                    .prev_sibling()
                    .is_some_and(|prev| prev.kind() == SyntaxKind::LINE_BLOCK)
                && let Some(moved) = reindent_lines(&text, 0, to, starts_on_marker_line)
            {
                text = moved;
            }
        }
        self.output.push_str(&text);
        if !text.ends_with('\n') {
            self.output.push('\n');
        }
    }

    pub(super) fn format_comment(&mut self, node: &SyntaxNode) {
        self.process_format_directive(node);
        let text = node.text().to_string();
        self.output.push_str(&text);
        if !text.ends_with('\n') {
            self.output.push('\n');
        }
    }

    pub(super) fn format_latex_command(&mut self, node: &SyntaxNode) {
        let formatted = math::format_latex_math_environment(node, &self.config)
            .unwrap_or_else(|| text_without_line_prefixes(node));
        self.output.push_str(&formatted);
    }

    pub(super) fn format_tex_block(&mut self, node: &SyntaxNode, indent: usize) {
        log::trace!("Formatting TeX block");
        let block = TexBlock::cast(node.clone()).expect("TeX block");
        let text = block.content(self.config.parser_extensions.four_space_rule);
        if block.list_item().is_some() {
            if node
                .prev_sibling()
                .is_some_and(|prev| prev.kind() == SyntaxKind::LINE_BLOCK)
                && !self.output.ends_with("\n\n")
            {
                self.output.push('\n');
            }
            self.append_indented_literal(&text, &" ".repeat(indent), indent);
        } else {
            self.output.push_str(&text);
        }
        if !self.output.ends_with('\n') {
            self.output.push('\n');
        }
    }

    fn process_format_directive(&mut self, node: &SyntaxNode) {
        let Some(directive) = extract_directive_from_node(node) else {
            return;
        };
        self.directive_tracker.process_directive(&directive);
        if matches!(directive, crate::directives::Directive::Start(_))
            && self.directive_tracker.is_formatting_ignored()
            && self.ignore_region_start.is_none()
        {
            self.ignore_region_start = Some(self.output.len());
        }
    }
}

/// Swap `from` columns of leading whitespace for `to` spaces on every
/// non-blank line of `text`, keeping any columns left by a partial tab.
/// `None` when a non-blank line doesn't reach `from`, so the caller keeps
/// the text as is.
pub(super) fn reindent_lines(
    text: &str,
    from: usize,
    to: usize,
    skip_first_line: bool,
) -> Option<String> {
    reindent_container_lines(text, from, to, skip_first_line, false)
}

fn reindent_container_lines(
    text: &str,
    from: usize,
    to: usize,
    skip_first_line: bool,
    allow_outdent: bool,
) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    for (i, line) in text.split_inclusive('\n').enumerate() {
        if i == 0 && skip_first_line {
            out.push_str(line);
            continue;
        }
        let body = line.trim_end_matches(['\n', '\r']);
        let newline = &line[body.len()..];
        if body.trim().is_empty() {
            out.push_str(line);
            continue;
        }
        let mut col = 0usize;
        let mut bytes = 0usize;
        for b in body.bytes() {
            if col >= from {
                break;
            }
            match b {
                b' ' => col += 1,
                b'\t' => col = (col / 4 + 1) * 4,
                _ => break,
            }
            bytes += 1;
        }
        if col < from {
            if !allow_outdent {
                return None;
            }
            // Pandoc retains a short line's leading space in the HTML body.
            out.push_str(&" ".repeat(to));
            out.push_str(line);
            continue;
        }
        out.push_str(&" ".repeat(to + col - from));
        out.push_str(&body[bytes..]);
        out.push_str(newline);
    }
    Some(out)
}

/// A single space after the closing colon makes valued MyST options reparse to
/// the same CST, while valueless options remain compact.
fn format_directive_option(node: &SyntaxNode) -> String {
    let mut name = String::new();
    let mut value = String::new();
    for element in node.children_with_tokens() {
        if let NodeOrToken::Token(token) = element {
            match token.kind() {
                SyntaxKind::MYST_DIRECTIVE_OPTION_NAME => name = token.text().to_string(),
                SyntaxKind::MYST_DIRECTIVE_OPTION_VALUE => value = token.text().to_string(),
                _ => {}
            }
        }
    }
    if value.is_empty() {
        format!(":{name}:")
    } else {
        format!(":{name}: {value}")
    }
}

fn format_directive_fence(node: &SyntaxNode, minimum_length: usize) -> String {
    let mut text = String::new();
    for element in node.children_with_tokens() {
        if let NodeOrToken::Token(token) = element {
            match token.kind() {
                SyntaxKind::MYST_DIRECTIVE_FENCE => {
                    let fence_char = token.text().chars().next().expect("directive fence");
                    text.push_str(
                        &fence_char
                            .to_string()
                            .repeat(minimum_length.max(token.text().len())),
                    );
                }
                SyntaxKind::NEWLINE | SyntaxKind::LINE_PREFIX => {}
                SyntaxKind::WHITESPACE if text.is_empty() => {}
                _ => text.push_str(token.text()),
            }
        }
    }
    text
}

impl Formatter {
    pub(super) fn myst_directive_fence_offset(&self, node: &SyntaxNode) -> usize {
        let quote_indent = node
            .first_token()
            .and_then(|token| token.prev_token())
            .filter(|token| token.kind() == SyntaxKind::LINE_PREFIX)
            .as_ref()
            .and_then(quote_tab_indent)
            .unwrap_or_default();
        node.children()
            .find(|child| child.kind() == SyntaxKind::MYST_DIRECTIVE_OPEN)
            .map_or(0, |open| {
                open.children_with_tokens()
                    .filter_map(NodeOrToken::into_token)
                    .take_while(|token| token.kind() != SyntaxKind::MYST_DIRECTIVE_FENCE)
                    .filter(|token| token.kind() == SyntaxKind::WHITESPACE)
                    .map(|token| token.text().len())
                    .sum::<usize>()
                    .saturating_sub(self.container_content_offset(node))
            })
            + quote_indent
    }

    pub(super) fn format_myst_directive(&mut self, node: &SyntaxNode, indent: usize) {
        let mut open_node: Option<SyntaxNode> = None;
        let mut close_node: Option<SyntaxNode> = None;
        let mut options = Vec::new();
        let mut body = Vec::new();
        let mut verbatim_body: Option<SyntaxNode> = None;
        for element in node.children_with_tokens() {
            if let NodeOrToken::Node(child) = element {
                match child.kind() {
                    SyntaxKind::MYST_DIRECTIVE_OPEN => {
                        open_node = Some(child);
                    }
                    SyntaxKind::MYST_DIRECTIVE_CLOSE => {
                        close_node = Some(child);
                    }
                    SyntaxKind::MYST_DIRECTIVE_OPTION => options.push(child),
                    SyntaxKind::MYST_DIRECTIVE_BODY => verbatim_body = Some(child),
                    _ => body.push(child),
                }
            }
        }

        // Nested code blocks and directives may grow their fences while
        // formatting, so size the enclosing fence from the rendered body.
        let saved_output = std::mem::take(&mut self.output);
        // Include the opener's newline so blocks can request a separator
        // even when they are the first content in the scratch buffer.
        self.output.push('\n');
        let indent_str = " ".repeat(indent);
        // Literal content keeps the opener's offset because MyST removes that
        // offset when extracting the body, independently of container prefixes.
        let fence_offset = if verbatim_body.is_some() {
            self.myst_directive_fence_offset(node)
        } else {
            0
        };
        let fence_indent = " ".repeat(indent + fence_offset);

        for option in &options {
            self.output.push_str(&fence_indent);
            self.output.push_str(&format_directive_option(option));
            self.output.push('\n');
        }

        if let Some(body_node) = verbatim_body {
            let body_text = self
                .formatted_code
                .get(&usize::from(node.text_range().start()))
                .cloned()
                .unwrap_or_else(|| text_without_line_prefixes(&body_node));
            for line in body_text.split_inclusive('\n') {
                if line != "\n" {
                    self.output.push_str(&indent_str);
                }
                self.output.push_str(line);
            }
            if !self.output.ends_with('\n') {
                self.output.push('\n');
            }
        } else {
            let leading = body
                .iter()
                .take_while(|c| c.kind() == SyntaxKind::BLANK_LINE)
                .count();
            let trailing = body
                .iter()
                .rev()
                .take_while(|c| c.kind() == SyntaxKind::BLANK_LINE)
                .count();
            let end = body.len().saturating_sub(trailing).max(leading);

            if !options.is_empty() && leading < end {
                self.output.push('\n');
            }

            let mut prev_blank = false;
            for child in &body[leading..end] {
                if child.kind() == SyntaxKind::BLANK_LINE {
                    if !prev_blank {
                        self.output.push('\n');
                        prev_blank = true;
                    }
                    continue;
                }
                self.format_node_sync(child, indent);
                if !self.output.ends_with('\n') {
                    self.output.push('\n');
                }
                prev_blank = false;
            }
        }

        let rendered_body = std::mem::replace(&mut self.output, saved_output);
        let rendered_body = &rendered_body[1..];
        let minimum_length = open_node
            .as_ref()
            .and_then(|open| {
                open.children_with_tokens().find_map(|element| {
                    element
                        .into_token()
                        .filter(|token| token.kind() == SyntaxKind::MYST_DIRECTIVE_FENCE)
                })
            })
            .and_then(|fence| fence.text().chars().next())
            .map_or(3, |fence_char| {
                determine_fence_length(rendered_body, fence_char)
            });

        if let Some(open) = &open_node {
            self.output.push_str(&fence_indent);
            self.output
                .push_str(&format_directive_fence(open, minimum_length));
            self.output.push('\n');
        }
        self.output.push_str(rendered_body);

        if let Some(close) = &close_node {
            if !self.output.ends_with('\n') {
                self.output.push('\n');
            }
            self.output.push_str(&fence_indent);
            self.output
                .push_str(&format_directive_fence(close, minimum_length));
            self.output.push('\n');
        }
        self.consecutive_blank_lines = 0;
    }

    pub(super) fn format_raw_block(&mut self, node: &SyntaxNode) {
        let text = node.text().to_string();
        if TomlMetadata::cast(node.clone()).is_some_and(|metadata| !metadata.is_closed()) {
            self.output.push_str(&text);
        } else {
            self.output.push_str(text.trim_end_matches('\n'));
            self.output.push('\n');
        }
        self.consecutive_blank_lines = 0;
    }
}
