use super::FormatContext;
use panache_parser::parser::blocks::headings::content_reads_as_decoration;
use rowan::NodeOrToken;

use super::core::normalize_attribute_text;
use super::inline::{collapse_spaces, format_inline_node_with_spacing};
use super::smart::smart_token_text;
use crate::config::Flavor;
use crate::syntax::{AstNode, Heading, SyntaxKind, SyntaxNode, text_without_line_prefixes};

/// An ordered-marker Setext heading can touch other blocks in Pandoc list
/// and definition bodies. Adding a blank for ATX syntax can loosen the list.
pub(super) fn preserve_ordered_setext(node: &SyntaxNode, config: &FormatContext) -> bool {
    config.dialect() == panache_parser::Dialect::Pandoc
        && node.kind() == SyntaxKind::HEADING
        && node.parent().is_some_and(|parent| {
            matches!(
                parent.kind(),
                SyntaxKind::LIST_ITEM | SyntaxKind::DEFINITION
            )
        })
        && [node.prev_sibling(), node.next_sibling()]
            .into_iter()
            .flatten()
            .any(|sibling| sibling.kind() != SyntaxKind::BLANK_LINE)
        && node
            .children()
            .any(|child| child.kind() == SyntaxKind::SETEXT_HEADING_UNDERLINE)
        && Heading::cast(node.clone())
            .and_then(|heading| heading.content())
            .is_some_and(|content| {
                panache_parser::parser::blocks::lists::starts_with_ordered_list_marker(
                    &content.syntax().text().to_string(),
                    &config.parser_options(),
                )
            })
}

/// Render a heading, keeping Setext syntax where line breaks or spacing matter.
/// Surrounding blank lines and the trailing newline are the caller's
/// responsibility.
///
/// This is the single source of truth for heading content: both the
/// document-body `HEADING` branch and the list-nested heading path call it, so
/// inline content (code spans, links, emphasis) and attributes are reformatted
/// identically regardless of where the heading appears.
pub(super) fn format_heading(node: &SyntaxNode, config: &FormatContext) -> String {
    let vitepress_heading =
        (config.flavor == Flavor::VitePress).then(|| Heading::cast(node.clone()).expect("heading"));
    if node
        .children()
        .any(|child| child.kind() == SyntaxKind::SETEXT_HEADING_UNDERLINE)
        && (preserve_ordered_setext(node, config)
            || vitepress_heading
                .as_ref()
                .and_then(Heading::content)
                .is_some_and(|content| content.syntax().text().contains_char('\n'))
            || node
                .descendants_with_tokens()
                .filter_map(NodeOrToken::into_token)
                .any(|token| {
                    (token.kind() == SyntaxKind::HARD_LINE_BREAK && token.text().contains('\n'))
                        || (token.kind() == SyntaxKind::NEWLINE
                            && token.parent().is_some_and(|parent| {
                                matches!(parent.kind(), SyntaxKind::EMPHASIS | SyntaxKind::STRONG)
                            }))
                }))
    {
        // A line break inside emphasis would end an ATX heading. VitePress
        // also omits soft breaks from the anchor text.
        let text = text_without_line_prefixes(node);
        let text = text.trim_end_matches(['\r', '\n']);
        if let Some((content, underline)) = text.rsplit_once('\n') {
            let content = if config.dialect() == panache_parser::Dialect::CommonMark
                && node
                    .descendants_with_tokens()
                    .filter_map(NodeOrToken::into_token)
                    .any(|token| crate::syntax::quote_tab_indent(&token).is_some())
            {
                // Rebuilding the quote prefix can move a source tab to a
                // different column and turn the heading into indented code.
                std::borrow::Cow::Owned(
                    content
                        .split('\n')
                        .map(|line| {
                            let trimmed = line.trim_start_matches([' ', '\t']);
                            if line[..line.len() - trimmed.len()].contains('\t') {
                                trimmed
                            } else {
                                line
                            }
                        })
                        .collect::<Vec<_>>()
                        .join("\n"),
                )
            } else {
                std::borrow::Cow::Borrowed(content)
            };
            let content = if node
                .parent()
                .is_some_and(|parent| parent.kind() == SyntaxKind::LIST_ITEM)
            {
                content.trim_start_matches([' ', '\t'])
            } else {
                &content
            };
            return format!("{content}\n{}", underline.trim_start_matches([' ', '\t']));
        }
        return text.to_owned();
    }
    // These flavors derive anchors from each source space, so collapsing them can break links.
    let collapse_ws = !matches!(config.flavor, Flavor::Gfm | Flavor::Hugo | Flavor::Jupyter);
    let mut level = 1;
    let mut attributes = String::new();
    let mut content = String::new();

    for child in node.children() {
        match child.kind() {
            SyntaxKind::ATX_HEADING_MARKER => {
                let t = child.text().to_string();
                level = t.chars().take_while(|&c| c == '#').count().clamp(1, 6);
            }
            SyntaxKind::SETEXT_HEADING_UNDERLINE => {
                let t = child.text().to_string();
                level = if t.trim().starts_with('=') { 1 } else { 2 };
            }
            SyntaxKind::HEADING_CONTENT => {
                let mut after_break = false;
                for element in child.children_with_tokens() {
                    match element {
                        NodeOrToken::Token(t) if t.kind() == SyntaxKind::LINE_PREFIX => {}
                        NodeOrToken::Token(t) => {
                            if t.kind() == SyntaxKind::NEWLINE {
                                after_break = true;
                                if !content.ends_with(' ') {
                                    content.push(' ');
                                }
                            } else {
                                let text = smart_token_text(&t, config);
                                let text = if collapse_ws && t.kind() == SyntaxKind::TEXT {
                                    std::borrow::Cow::Owned(collapse_spaces(&text))
                                } else {
                                    text
                                };
                                if after_break && collapse_ws {
                                    content.push_str(text.trim_start_matches([' ', '\t']));
                                } else {
                                    content.push_str(&text);
                                }
                                after_break = false;
                            }
                        }
                        NodeOrToken::Node(n) => {
                            after_break = false;
                            content.push_str(&format_inline_node_with_spacing(
                                &n,
                                config,
                                collapse_ws,
                            ));
                        }
                    }
                }
            }
            SyntaxKind::ATTRIBUTE if vitepress_heading.is_some() => {
                attributes = child.text().to_string();
            }
            SyntaxKind::ATTRIBUTE => {
                attributes = normalize_attribute_text(
                    &child.text().to_string(),
                    matches!(
                        config.flavor,
                        Flavor::Pandoc | Flavor::Quarto | Flavor::RMarkdown
                    ),
                );
            }
            _ => {}
        }
    }

    let content = content.trim();

    let mut out = "#".repeat(level);
    if !content.is_empty() {
        out.push(' ');
        out.push_str(content);
    }
    if !(vitepress_heading.is_some() && !attributes.is_empty())
        && content_reads_as_decoration(content, &config.parser_options())
    {
        out.push_str(" #");
    }
    if !attributes.is_empty() {
        if !vitepress_heading.is_some_and(|heading| heading.vitepress_attributes_attach_inline()) {
            out.push(' ');
        }
        out.push_str(&attributes);
    }
    out
}
