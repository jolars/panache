use super::FormatContext;
use crate::config::{Dialect, WrapMode};
use crate::syntax::{
    AstNode, HugoShortcode, InlineExecutable, LinkDestUrl, SyntaxKind, SyntaxNode, SyntaxToken,
};
use panache_parser::parser::blocks::headings::{try_parse_atx_heading, try_parse_setext_heading};
use panache_parser::parser::blocks::html_blocks::pandoc_html_needs_inline_indent;
use panache_parser::parser::blocks::lists::starts_with_ordered_list_marker;
use std::borrow::Cow;

pub(super) fn formatted_hard_break_marker(token: &SyntaxToken, escaped_line_breaks: bool) -> &str {
    let marker = crate::utils::hard_break_marker(token.text());
    // Quarto permits padding after an include, but a backslash would
    // cause it to stop recognizing the directive.
    if !escaped_line_breaks
        || marker == "\\"
        || super::shortcodes::break_borders_include(token, rowan::Direction::Prev)
    {
        return marker;
    }
    // Paired backslashes are escape tokens. A trailing backslash in a text
    // token needs its own escape before the backslash that marks the break.
    if token.prev_token().is_some_and(|previous| {
        previous.kind() == SyntaxKind::TEXT && previous.text().ends_with('\\')
    }) {
        "\\\\"
    } else {
        "\\"
    }
}

pub(super) fn needs_inline_html_indent(
    node: &SyntaxNode,
    rendered: &str,
    config: &FormatContext,
) -> bool {
    config.dialect() == Dialect::Pandoc
        && config.parser_extensions.raw_html
        && rendered.starts_with('<')
        && node
            .first_token()
            .is_some_and(|token| token.text().starts_with([' ', '\t']))
        && pandoc_html_needs_inline_indent(rendered)
}

pub(super) fn escape_prose_block_marker<'a>(
    token: &SyntaxToken,
    text: Cow<'a, str>,
    config: &FormatContext,
) -> Cow<'a, str> {
    let trimmed = text.trim_start_matches([' ', '\t']);
    if config.dialect() != Dialect::CommonMark {
        return text;
    }
    let digits = trimmed.bytes().take_while(u8::is_ascii_digit).count();
    if digits > 0 && ordered_marker_after_reference(token, trimmed, digits, config) {
        let delimiter = text.len() - trimmed.len() + digits;
        let mut escaped = text.into_owned();
        escaped.insert(delimiter, '\\');
        return Cow::Owned(escaped);
    }
    // A blank line after the definition exposes a literal underline as a rule.
    let dashes = trimmed.trim_end_matches([' ', '\t', '\r', '\n']);
    if dashes.starts_with("---")
        && dashes.bytes().all(|byte| byte == b'-')
        && std::iter::successors(token.next_token(), SyntaxToken::next_token)
            .find(|next| next.kind() != SyntaxKind::WHITESPACE)
            .is_none_or(|next| next.kind() == SyntaxKind::NEWLINE)
        && starts_paragraph_after_reference(token)
    {
        let offset = text.len() - trimmed.len();
        let mut escaped = text.into_owned();
        escaped.insert(offset, '\\');
        return Cow::Owned(escaped);
    }
    if !trimmed.starts_with(['#', '>']) {
        return text;
    }

    // Dropping prose padding can expose a block marker after a hard break
    // or a heading marker immediately after a reference definition.
    let follows_hard_break = std::iter::successors(token.prev_token(), SyntaxToken::prev_token)
        .find(|previous| {
            !matches!(
                previous.kind(),
                SyntaxKind::LINE_PREFIX | SyntaxKind::WHITESPACE
            )
        })
        .is_some_and(|previous| previous.kind() == SyntaxKind::HARD_LINE_BREAK);
    let heading_after_reference =
        trimmed.starts_with('#') && starts_paragraph_after_reference(token);
    if !follows_hard_break && !heading_after_reference {
        return text;
    }

    if trimmed.starts_with('#') {
        let Some(level) = try_parse_atx_heading(trimmed) else {
            return text;
        };
        // A hash run immediately followed by inline syntax cannot open a heading.
        if trimmed.len() == level
            && token
                .next_token()
                .is_some_and(|next| !next.text().starts_with([' ', '\t', '\r', '\n']))
        {
            return text;
        }
    }

    let offset = text.len() - trimmed.len();
    let mut escaped = text.into_owned();
    escaped.insert(offset, '\\');
    Cow::Owned(escaped)
}

fn ordered_marker_after_reference(
    token: &SyntaxToken,
    text: &str,
    digits: usize,
    config: &FormatContext,
) -> bool {
    if !matches!(text.as_bytes().get(digits), Some(b'.' | b')')) {
        return false;
    }
    // A delimiter immediately followed by inline syntax cannot open a list.
    if text.len() == digits + 1
        && token
            .next_token()
            .is_some_and(|next| !next.text().starts_with([' ', '\t', '\r', '\n']))
    {
        return false;
    }
    // A blank line after the definition can turn this prose into a list.
    // Escape before wrapping so the extra character counts toward line width.
    starts_paragraph_after_reference(token)
        && starts_with_ordered_list_marker(text, &config.parser_options())
}

fn starts_paragraph_after_reference(token: &SyntaxToken) -> bool {
    token.parent().is_some_and(|paragraph| {
        matches!(paragraph.kind(), SyntaxKind::PARAGRAPH | SyntaxKind::PLAIN)
            && paragraph.first_token().as_ref() == Some(token)
            && paragraph
                .prev_sibling()
                .is_some_and(|previous| previous.kind() == SyntaxKind::REFERENCE_DEFINITION)
    })
}

/// Container indentation is separate from whitespace inside opaque content.
/// Layout already removes `LINE_PREFIX` tokens, so trimming continuation
/// lines can change string values, language syntax, or template input.
pub(super) fn trim_prose_indent<'a>(
    node: &SyntaxNode,
    line: &'a str,
    config: &FormatContext,
) -> &'a str {
    if config
        .wrap
        .as_ref()
        .is_some_and(WrapMode::preserves_sentence_line_breaks)
        && config.dialect() == Dialect::Pandoc
        && line
            .strip_prefix("    ")
            .is_some_and(is_literal_setext_underline)
    {
        // Semantic wrapping pads literal underlines relative to the content column.
        return line;
    }
    if line.starts_with(char::is_whitespace)
        && (node
            .descendants()
            .filter_map(InlineExecutable::cast)
            .any(|inline| inline.code_source().contains('\n'))
            || node
                .descendants()
                .filter_map(HugoShortcode::cast)
                .any(|shortcode| shortcode.syntax().text().to_string().contains('\n'))
            || node
                .descendants()
                .filter_map(LinkDestUrl::cast)
                .any(|url| url.syntax().text().to_string().contains('\n')))
    {
        line
    } else {
        line.trim_start()
    }
}

pub(super) fn is_literal_setext_underline(line: &str) -> bool {
    line.starts_with(['=', '-']) && try_parse_setext_heading(&["text\n", line], 0).is_some()
}

pub(super) fn contains_latex_command(node: &SyntaxNode) -> bool {
    node.descendants()
        .any(|child| child.kind() == SyntaxKind::LATEX_COMMAND)
}

pub(super) fn is_bookdown_text_reference(node: &SyntaxNode) -> bool {
    let text = node.text().to_string();
    let trimmed = text.trim_end_matches(['\r', '\n']);
    if !trimmed.starts_with("(ref:") || !trimmed.contains(") ") {
        return false;
    }
    !trimmed[trimmed.find(") ").unwrap() + 2..].contains('\n')
}
