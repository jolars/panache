use crate::formatter::Formatter;
use crate::syntax::{DivFenceOpen, DivInfo, FencedDiv, HtmlBlockTag, SyntaxKind, SyntaxNode};
use rowan::{NodeOrToken, ast::AstNode};

use super::utils::is_block_element;

impl Formatter {
    pub(super) fn format_fenced_div(&mut self, node: &SyntaxNode, indent: usize) {
        let Some(div) = FencedDiv::cast(node.clone()) else {
            self.output.push_str(&node.text().to_string());
            return;
        };
        if div.opening_fence().is_some_and(opening_has_trailing_text) {
            self.output.push_str(&node.text().to_string());
            if !self.output.ends_with('\n') {
                self.output.push('\n');
            }
            return;
        }
        let has_close = div.has_closing_fence();
        let body: Vec<_> = node
            .children()
            .filter(|child| {
                !matches!(
                    child.kind(),
                    SyntaxKind::DIV_FENCE_OPEN | SyntaxKind::DIV_INFO | SyntaxKind::DIV_FENCE_CLOSE
                )
            })
            .collect();
        let has_content = body
            .iter()
            .any(|child| child.kind() != SyntaxKind::BLANK_LINE);
        // A synthesized outer closer would otherwise close this empty inner
        // div on the next parse, leaving the outer div unclosed.
        let directly_nested = node.parent().and_then(FencedDiv::cast).is_some();
        if !has_close && !has_content && !directly_nested {
            let text = div
                .opening_fence()
                .map(|open| open.syntax().text().to_string())
                .unwrap_or_else(|| node.text().to_string());
            // Pandoc can treat an indented, unclosed opener as literal text.
            let source_indent = text.len() - text.trim_start_matches(' ').len();
            if source_indent < 4
                && node
                    .ancestors()
                    .any(|ancestor| ancestor.kind() == SyntaxKind::LIST_ITEM)
            {
                self.output.push_str(&" ".repeat(indent));
                self.output
                    .push_str(text.trim_start_matches([' ', '\t']).trim_end_matches('\n'));
            } else {
                self.output.push_str(text.trim_end_matches('\n'));
            }
            if !self.output.ends_with('\n') {
                self.output.push('\n');
            }
            return;
        }
        let source_colons = div
            .opening_fence()
            .map(|open| {
                open.syntax()
                    .text()
                    .to_string()
                    .trim_start()
                    .chars()
                    .take_while(|&ch| ch == ':')
                    .count()
            })
            .unwrap_or(3)
            .max(3);
        let in_list_item = node
            .ancestors()
            .any(|ancestor| ancestor.kind() == SyntaxKind::LIST_ITEM);
        let opening_colons = if in_list_item {
            source_colons
        } else {
            3 + self.fenced_div_depth * 2
        };
        self.output.push_str(&" ".repeat(indent));
        self.output.push_str(&":".repeat(opening_colons));
        if let Some(attributes) = div
            .info()
            .map(normalize_div_info)
            .filter(|text| !text.is_empty())
        {
            self.output.push(' ');
            self.output.push_str(&attributes);
        }
        self.output.push('\n');
        self.fenced_div_depth += 1;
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
        let first_kind = body
            .iter()
            .find(|child| child.kind() != SyntaxKind::BLANK_LINE)
            .map(|child| child.kind());
        let mut previous_was_blank = false;
        for (index, child) in body[leading..end].iter().enumerate() {
            if child.kind() == SyntaxKind::BLANK_LINE {
                if index < leading
                    && matches!(first_kind, Some(SyntaxKind::LIST | SyntaxKind::LIST_ITEM))
                {
                    continue;
                }
                if !previous_was_blank {
                    self.output.push('\n');
                    previous_was_blank = true;
                }
                continue;
            }
            previous_was_blank = false;
            if child.kind() == SyntaxKind::YAML_METADATA {
                // The metadata opener needs a blank line inside the div.
                if !self.output.ends_with("\n\n") {
                    self.output.push('\n');
                }
                self.format_metadata_block(child, indent);
                if !self.output.ends_with("\n\n") {
                    self.output.push('\n');
                }
                previous_was_blank = true;
            } else if child.kind() == SyntaxKind::CODE_BLOCK
                && (indent > 0
                    || in_list_item
                        && !child
                            .children()
                            .any(|node| node.kind() == SyntaxKind::CODE_FENCE_OPEN))
            {
                let start = self.output.len();
                self.format_indented_code_block(child, indent);
                let emitted_fence = self.output[start..]
                    .strip_prefix(&" ".repeat(indent))
                    .is_some_and(|text| text.starts_with("```") || text.starts_with("~~~"));
                if let Some(next) = body[leading..end].get(index + 1)
                    && (next.kind() == SyntaxKind::FENCED_DIV
                        || matches!(next.kind(), SyntaxKind::PARAGRAPH | SyntaxKind::PLAIN)
                            && (emitted_fence
                                || next.text().to_string().trim_start().starts_with(":::")))
                    && !self.output.ends_with("\n\n")
                {
                    self.output.push('\n');
                }
            } else if in_list_item
                && matches!(
                    child.kind(),
                    SyntaxKind::HTML_BLOCK
                        | SyntaxKind::HTML_BLOCK_RAW
                        | SyntaxKind::HTML_BLOCK_DIV
                )
            {
                let outer_div = node
                    .ancestors()
                    .take_while(|ancestor| ancestor.kind() == SyntaxKind::FENCED_DIV)
                    .last()
                    .expect("the starting node is a fenced div");
                let from = self.container_content_offset(&outer_div);
                self.format_html_block_reindented(
                    child,
                    (from != indent).then_some((from, indent)),
                );
            } else if in_list_item
                && matches!(child.kind(), SyntaxKind::PARAGRAPH | SyntaxKind::PLAIN)
            {
                let start = self.output.len();
                self.format_node_sync(child, indent);
                let paragraph = self.output.split_off(start);
                let literal_heading = self.paragraph_starts_with_atx_heading_candidate(child);
                for (line_index, line) in paragraph.split_inclusive('\n').enumerate() {
                    let line = if indent == 0 && !line.trim().is_empty() {
                        super::paragraphs::trim_prose_indent(child, line, &self.config)
                    } else {
                        line
                    };
                    let content = line.trim();
                    if (content.len() >= 3 && content.bytes().all(|byte| byte == b':'))
                        || (line_index == 0 && literal_heading && content.starts_with('#'))
                    {
                        // These lines rely on additional indentation to remain
                        // text inside the div after the list prefix is removed.
                        self.output.push(' ');
                    }
                    self.output.push_str(line);
                }
            } else {
                self.format_node_sync(child, indent);
            }
        }
        self.fenced_div_depth -= 1;
        if body
            .iter()
            .rev()
            .find(|child| child.kind() != SyntaxKind::BLANK_LINE)
            .is_some_and(|child| {
                child.kind() == SyntaxKind::HORIZONTAL_RULE
                    && !child
                        .prev_sibling()
                        .as_ref()
                        .is_some_and(super::blocks::line_block_in_list_div)
            })
            && self.output.ends_with('\n')
            && !self.output.ends_with("\n\n")
        {
            self.output.push('\n');
        }
        if !self.output.ends_with('\n') {
            self.output.push('\n');
        }
        // An open HTML div absorbs any fence added at the end of its body.
        if !has_close && in_list_item && ends_in_open_html_div(node) {
            return;
        }
        self.output.push_str(&" ".repeat(indent));
        self.output.push_str(&":".repeat(opening_colons));
        self.output.push('\n');
        self.consecutive_blank_lines = 0;
        if let Some(next) = node.next_sibling()
            && is_block_element(next.kind())
            && !self.output.ends_with("\n\n")
            && (!in_list_item
                || matches!(
                    next.kind(),
                    SyntaxKind::PARAGRAPH | SyntaxKind::PLAIN | SyntaxKind::LIST
                ))
        {
            self.output.push('\n');
            self.consecutive_blank_lines = 1;
        }
    }
}

pub(super) fn ends_in_open_html_div(node: &SyntaxNode) -> bool {
    let mut tail = node.clone();
    while matches!(
        tail.kind(),
        SyntaxKind::FENCED_DIV | SyntaxKind::LIST | SyntaxKind::LIST_ITEM
    ) {
        let Some(last) = std::iter::successors(tail.last_child(), SyntaxNode::prev_sibling)
            .find(|child| child.kind() != SyntaxKind::BLANK_LINE)
        else {
            return false;
        };
        tail = last;
    }
    is_open_html_div(&tail)
}

pub(super) fn is_open_html_div(node: &SyntaxNode) -> bool {
    if node.kind() != SyntaxKind::HTML_BLOCK_DIV {
        return false;
    }
    let mut tags = node.children().filter_map(HtmlBlockTag::cast);
    tags.next()
        .is_some_and(|tag| !tag.contains_literal_close("div"))
        && tags.next().is_none()
}

fn normalize_div_info(info: DivInfo) -> String {
    let text = info.text();
    if !text.starts_with('{') || !text.ends_with('}') {
        return text;
    }

    // Only the gaps are whitespace tokens; quoted values retain their source bytes.
    let mut output = String::new();
    let mut pending_space = false;
    for child in info.syntax().children_with_tokens() {
        if child.kind() == SyntaxKind::WHITESPACE {
            pending_space = true;
            continue;
        }
        let text = child.to_string();
        if pending_space && output != "{" && text != "}" && !output.is_empty() {
            output.push(' ');
        }
        output.push_str(&text);
        pending_space = false;
    }
    output
}

fn opening_has_trailing_text(open: DivFenceOpen) -> bool {
    let mut saw_info = false;
    for child in open.syntax().children_with_tokens() {
        match child {
            NodeOrToken::Node(node) if node.kind() == SyntaxKind::DIV_INFO => saw_info = true,
            NodeOrToken::Token(token) if saw_info && token.kind() == SyntaxKind::TEXT => {
                let trimmed = token.text().trim();
                if !trimmed.is_empty() && !trimmed.chars().all(|ch| ch == ':') {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}
