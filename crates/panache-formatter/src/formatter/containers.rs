use crate::config::WrapMode;
use crate::formatter::Formatter;
use crate::formatter::paragraphs::trim_prose_indent;
use crate::formatter::preserve::preserve_lines_unprefixed_normalized;
use crate::syntax::{AstNode, CodeBlock, DisplayMath, SyntaxKind, SyntaxNode};
use rowan::NodeOrToken;

impl Formatter {
    pub(super) fn format_admonition(&mut self, node: &SyntaxNode, indent: usize) {
        let mut marker = String::new();
        let mut type_str = String::new();
        let mut title_str = String::new();
        let mut body = Vec::new();

        for element in node.children_with_tokens() {
            match element {
                NodeOrToken::Token(token) => match token.kind() {
                    SyntaxKind::ADMONITION_MARKER => marker.push_str(token.text()),
                    SyntaxKind::ADMONITION_TYPE => type_str.push_str(token.text()),
                    SyntaxKind::ADMONITION_TITLE => title_str.push_str(token.text()),
                    _ => {}
                },
                NodeOrToken::Node(child) => body.push(child),
            }
        }

        self.output.push_str(&" ".repeat(indent));
        self.output.push_str(marker.trim());
        let normalized_type = type_str.split_whitespace().collect::<Vec<_>>().join(" ");
        if !normalized_type.is_empty() {
            self.output.push(' ');
            self.output.push_str(&normalized_type);
        }
        if !title_str.trim().is_empty() {
            self.output.push(' ');
            self.output.push_str(title_str.trim());
        }
        self.output.push('\n');

        let child_indent = indent + 4;
        let wrap_mode = self.config.wrap.clone().unwrap_or(WrapMode::Reflow);
        let leading = body
            .iter()
            .take_while(|child| child.kind() == SyntaxKind::BLANK_LINE)
            .count();
        let trailing = body
            .iter()
            .rev()
            .take_while(|child| child.kind() == SyntaxKind::BLANK_LINE)
            .count();
        let end = body.len().saturating_sub(trailing).max(leading);

        let mut previous_was_blank = false;
        for child in &body[leading..end] {
            match child.kind() {
                SyntaxKind::BLANK_LINE => {
                    if !previous_was_blank {
                        self.output.push('\n');
                        previous_was_blank = true;
                    }
                    continue;
                }
                SyntaxKind::PARAGRAPH => {
                    let para_start = self.output.len();
                    let available_width = self.config.line_width.saturating_sub(child_indent);
                    let lines = match wrap_mode {
                        WrapMode::Preserve => {
                            preserve_lines_unprefixed_normalized(child, &self.config)
                                .iter()
                                .map(|line| {
                                    trim_prose_indent(child, line, &self.config).to_string()
                                })
                                .collect()
                        }
                        WrapMode::Reflow => {
                            self.wrapped_lines_for_paragraph(child, available_width)
                        }
                        WrapMode::Sentence
                        | WrapMode::SentenceWrap
                        | WrapMode::Semantic
                        | WrapMode::SemanticWrap => {
                            self.sentence_lines_for_paragraph(child, &[available_width])
                        }
                    };
                    for line in lines {
                        self.output.push_str(&" ".repeat(child_indent));
                        self.output
                            .push_str(trim_prose_indent(child, &line, &self.config));
                        self.output.push('\n');
                    }
                    self.guard_definition_marker_start(para_start, child_indent);
                }
                SyntaxKind::CODE_BLOCK => self.format_indented_code_block(child, child_indent),
                _ => self.format_node_sync(child, child_indent),
            }
            previous_was_blank = false;
        }

        if !self.output.ends_with('\n') {
            self.output.push('\n');
        }
        self.consecutive_blank_lines = 0;
    }

    pub(super) fn format_footnote_definition(&mut self, node: &SyntaxNode, indent: usize) {
        let mut marker = String::new();
        let mut children = Vec::new();
        for element in node.children_with_tokens() {
            match element {
                NodeOrToken::Token(token)
                    if matches!(
                        token.kind(),
                        SyntaxKind::FOOTNOTE_REFERENCE
                            | SyntaxKind::FOOTNOTE_LABEL_START
                            | SyntaxKind::FOOTNOTE_LABEL_ID
                            | SyntaxKind::FOOTNOTE_LABEL_END
                            | SyntaxKind::FOOTNOTE_LABEL_COLON
                    ) =>
                {
                    marker.push_str(token.text());
                }
                NodeOrToken::Node(child) => children.push(child),
                _ => {}
            }
        }

        self.output.push_str(&" ".repeat(indent));
        self.output.push_str(marker.trim_end());
        let child_indent = indent + 4;
        let wrap_mode = self.config.wrap.clone().unwrap_or(WrapMode::Reflow);
        let mut first = true;
        let mut pending_blank_lines = 0usize;

        for child in &children {
            if child.kind() == SyntaxKind::BLANK_LINE {
                pending_blank_lines = pending_blank_lines.saturating_add(1);
                continue;
            }
            let raw_html_on_own_line = child.kind() == SyntaxKind::HTML_BLOCK_RAW
                && !self.html_starts_on_marker_line(child);
            let keep_opening_blank = first
                && pending_blank_lines > 0
                && (raw_html_on_own_line || child.kind() == SyntaxKind::TEX_BLOCK);
            if !first && pending_blank_lines > 0 && !self.output.ends_with("\n\n") {
                self.output.push('\n');
            }
            pending_blank_lines = 0;

            if first {
                first = false;
                if child.kind() == SyntaxKind::PARAGRAPH {
                    let first_width = self
                        .config
                        .line_width
                        .saturating_sub(indent + marker.len() + 1);
                    let rest_width = self.config.line_width.saturating_sub(child_indent);
                    let widths = [first_width, rest_width];
                    let lines = match wrap_mode {
                        WrapMode::Preserve => {
                            preserve_lines_unprefixed_normalized(child, &self.config)
                        }
                        WrapMode::Reflow => {
                            self.wrapped_lines_for_paragraph_with_widths(child, &widths)
                        }
                        WrapMode::Sentence
                        | WrapMode::SentenceWrap
                        | WrapMode::Semantic
                        | WrapMode::SemanticWrap => {
                            self.sentence_lines_for_paragraph(child, &widths)
                        }
                    };
                    if !lines.is_empty() {
                        self.output.push(' ');
                        self.output
                            .push_str(trim_prose_indent(child, &lines[0], &self.config));
                        self.output.push('\n');
                        for line in lines.iter().skip(1) {
                            self.output.push_str(&" ".repeat(child_indent));
                            self.output
                                .push_str(trim_prose_indent(child, line, &self.config));
                            self.output.push('\n');
                        }
                        continue;
                    }
                } else if child.kind() == SyntaxKind::YAML_METADATA {
                    self.output.push(' ');
                    let start = self.output.len();
                    self.format_node_sync(child, child_indent);
                    if self.output[start..].starts_with(&" ".repeat(child_indent)) {
                        self.output.drain(start..start + child_indent);
                    }
                    continue;
                } else if !raw_html_on_own_line
                    && matches!(
                        child.kind(),
                        SyntaxKind::DEFINITION_LIST
                            | SyntaxKind::HTML_BLOCK
                            | SyntaxKind::HTML_BLOCK_RAW
                            | SyntaxKind::HTML_BLOCK_DIV
                    )
                {
                    self.output.push(' ');
                    self.format_node_sync(child, child_indent);
                    continue;
                }
                self.output.push('\n');
                if keep_opening_blank {
                    self.output.push('\n');
                }
            }

            match child.kind() {
                SyntaxKind::PARAGRAPH => {
                    let start = self.output.len();
                    let available_width = self.config.line_width.saturating_sub(child_indent);
                    match wrap_mode {
                        WrapMode::Preserve => {
                            for line in preserve_lines_unprefixed_normalized(child, &self.config) {
                                self.output.push_str(&" ".repeat(child_indent));
                                self.output
                                    .push_str(trim_prose_indent(child, &line, &self.config));
                                self.output.push('\n');
                            }
                        }
                        WrapMode::Reflow => {
                            for line in self.wrapped_lines_for_paragraph(child, available_width) {
                                self.output.push_str(&" ".repeat(child_indent));
                                self.output
                                    .push_str(trim_prose_indent(child, &line, &self.config));
                                self.output.push('\n');
                            }
                        }
                        WrapMode::Sentence
                        | WrapMode::SentenceWrap
                        | WrapMode::Semantic
                        | WrapMode::SemanticWrap => {
                            let lines =
                                self.sentence_lines_for_paragraph(child, &[available_width]);
                            for line in lines {
                                self.output.push_str(&" ".repeat(child_indent));
                                self.output
                                    .push_str(trim_prose_indent(child, &line, &self.config));
                                self.output.push('\n');
                            }
                        }
                    }
                    self.guard_definition_marker_start(start, child_indent);
                }
                SyntaxKind::BLANK_LINE => self.output.push('\n'),
                SyntaxKind::CODE_BLOCK => self.format_footnote_code_block(child, child_indent),
                SyntaxKind::DISPLAY_MATH => self.format_indented_display_math(child, child_indent),
                SyntaxKind::HTML_BLOCK_RAW if raw_html_on_own_line => {
                    let from = child
                        .first_token()
                        .filter(|token| token.kind() == SyntaxKind::WHITESPACE)
                        .map_or(0, |token| Self::advance_col(0, token.text()));
                    let lazy_pre = from < 4
                        && child
                            .first_child()
                            .and_then(|tag| tag.first_token())
                            .is_some_and(|token| {
                                let text = token.text().trim_start().as_bytes();
                                token.kind() != SyntaxKind::LINE_PREFIX
                                    && text
                                        .get(..4)
                                        .is_some_and(|name| name.eq_ignore_ascii_case(b"<pre"))
                                    && text.get(4).is_none_or(|byte| {
                                        byte.is_ascii_whitespace() || *byte == b'>'
                                    })
                            });
                    // A lazy pre block can mix tab-indented and outdented payload
                    // lines. Let Pandoc apply the footnote indent at their source columns.
                    self.format_html_block_reindented(
                        child,
                        (!lazy_pre).then_some((from, child_indent)),
                    );
                }
                _ => {
                    if child.kind() == SyntaxKind::HORIZONTAL_RULE
                        && child
                            .prev_sibling()
                            .is_some_and(|prev| prev.kind() == SyntaxKind::TEX_BLOCK)
                        && !self.output.ends_with("\n\n")
                    {
                        self.output.push('\n');
                    }
                    let saved_output = self.output.clone();
                    self.output.clear();
                    self.format_node_sync(child, child_indent);
                    let formatted = self.output.clone();
                    self.output = saved_output;
                    self.output.push_str(&formatted);
                }
            }
        }

        if children.is_empty() {
            self.output.push('\n');
        }
        if node.next_sibling().is_some_and(|next| {
            next.kind() == SyntaxKind::FOOTNOTE_DEFINITION
                || (next.kind() != SyntaxKind::BLANK_LINE
                    && self.config.dialect() == panache_parser::Dialect::CommonMark
                    && children
                        .iter()
                        .rev()
                        .find(|child| child.kind() != SyntaxKind::BLANK_LINE)
                        .is_some_and(|child| {
                            super::code_blocks::is_unclosed_fenced_code_block(child)
                                || ends_in_unclosed_math_fence(child.clone())
                        }))
        }) && !self.output.ends_with("\n\n")
        {
            self.output.push('\n');
        }
        // Paragraphs rendered directly above do not update this counter.
        self.consecutive_blank_lines = usize::from(self.output.ends_with("\n\n"));
    }

    fn format_footnote_code_block(&mut self, node: &SyntaxNode, indent: usize) {
        let code = CodeBlock::cast(node.clone()).expect("code block");
        let fenced = super::code_blocks::fenced_content(&code, &self.config);
        let preserve_code_blanks = fenced.is_some();
        let content = fenced.unwrap_or_else(|| {
            node.children()
                .filter(|child| child.kind() == SyntaxKind::CODE_CONTENT)
                .flat_map(|child| child.children_with_tokens())
                .filter_map(NodeOrToken::into_token)
                .filter(|token| matches!(token.kind(), SyntaxKind::TEXT | SyntaxKind::NEWLINE))
                .map(|token| token.text().to_owned())
                .collect()
        });
        let mut lines: Vec<_> = content.lines().collect();
        if !preserve_code_blanks {
            while lines.last() == Some(&"") {
                lines.pop();
            }
        }
        let info = code
            .info()
            .map(|info| info.syntax().text().to_string())
            .unwrap_or_default();
        let fence_char = if info.contains('`') { '~' } else { '`' };
        let mut fence_length = 3;
        for line in &lines {
            fence_length =
                fence_length.max(super::code_blocks::determine_fence_length(line, fence_char));
        }
        let fence = fence_char.to_string().repeat(fence_length);
        self.output.push_str(&" ".repeat(indent));
        self.output.push_str(&fence);
        self.output.push_str(&info);
        self.output.push('\n');
        for line in lines {
            if !line.is_empty() {
                self.output.push_str(&" ".repeat(indent));
                self.output.push_str(line);
            }
            self.output.push('\n');
        }
        self.output.push_str(&" ".repeat(indent));
        self.output.push_str(&fence);
        self.output.push('\n');
    }
}

fn ends_in_unclosed_math_fence(mut node: SyntaxNode) -> bool {
    while matches!(node.kind(), SyntaxKind::LIST | SyntaxKind::LIST_ITEM) {
        let Some(last) = node.last_child().and_then(|last| {
            last.siblings(rowan::Direction::Prev)
                .find(|child| child.kind() != SyntaxKind::BLANK_LINE)
        }) else {
            return false;
        };
        node = last;
    }
    DisplayMath::cast(node).is_some_and(|math| math.closing_marker().is_none())
}
