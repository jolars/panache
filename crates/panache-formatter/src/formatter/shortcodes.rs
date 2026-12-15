//! Formatting for Quarto shortcodes.
//!
//! Normalizes shortcode spacing to a consistent format:
//! - Normal: `{{< name arg1 arg2 >}}`
//! - Escaped: `{{{< name arg1 arg2 >}}}`

use crate::syntax::{Paragraph, Plain, Shortcode, SyntaxKind, SyntaxNode, SyntaxToken};
use rowan::{Direction, NodeOrToken, ast::AstNode};

/// Quarto processes include directives one source line at a time.
pub(super) fn break_borders_include(token: &SyntaxToken, direction: Direction) -> bool {
    if !token
        .parent()
        .is_some_and(|parent| Paragraph::can_cast(parent.kind()) || Plain::can_cast(parent.kind()))
    {
        return false;
    }

    let is_content = |kind| !matches!(kind, SyntaxKind::WHITESPACE | SyntaxKind::LINE_PREFIX);
    let Some(shortcode) = token
        .siblings_with_tokens(direction)
        .skip(1)
        .find(|element| is_content(element.kind()))
        .and_then(NodeOrToken::into_node)
        .and_then(Shortcode::cast)
    else {
        return false;
    };
    if shortcode.is_escaped() || shortcode.name().as_deref() != Some("include") {
        return false;
    }

    shortcode
        .syntax()
        .siblings_with_tokens(direction)
        .skip(1)
        .find(|element| is_content(element.kind()))
        .is_none_or(|element| match element.into_token() {
            Some(edge) if edge.kind() == SyntaxKind::HARD_LINE_BREAK => {
                direction == Direction::Prev || edge.text().trim().is_empty()
            }
            Some(edge) => edge.kind() == SyntaxKind::NEWLINE,
            None => false,
        })
}

/// Format a shortcode node with normalized spacing.
///
/// Input examples:
/// - `{{<meta title>}}` → `{{< meta title >}}`
/// - `{{<  meta  title  >}}` → `{{< meta title >}}`
/// - `{{{< var version >}}}` → `{{{< var version >}}}`
pub(crate) fn format_shortcode(node: &SyntaxNode) -> String {
    let mut content = String::new();
    let mut is_escaped = false;

    for child in node.children_with_tokens() {
        match child {
            NodeOrToken::Token(t) => {
                if t.kind() == SyntaxKind::SHORTCODE_MARKER_OPEN {
                    is_escaped = t.text() == "{{{<";
                }
            }
            NodeOrToken::Node(n) if n.kind() == SyntaxKind::SHORTCODE_CONTENT => {
                content = normalize_shortcode_content(&n.text().to_string());
            }
            _ => {}
        }
    }

    if is_escaped {
        format!("{{{{{{< {} >}}}}}}", content)
    } else {
        format!("{{{{< {} >}}}}", content)
    }
}

fn normalize_shortcode_content(text: &str) -> String {
    let mut result = String::new();
    let mut in_quotes = false;
    let mut prev_was_space = false;
    let mut quote_char = None;

    for ch in text.trim().chars() {
        match ch {
            '"' | '\'' if !in_quotes => {
                in_quotes = true;
                quote_char = Some(ch);
                result.push(ch);
                prev_was_space = false;
            }
            c if Some(c) == quote_char && in_quotes => {
                in_quotes = false;
                quote_char = None;
                result.push(c);
                prev_was_space = false;
            }
            c if c.is_whitespace() && !in_quotes => {
                if !prev_was_space && !result.is_empty() {
                    result.push(' ');
                    prev_was_space = true;
                }
            }
            c => {
                result.push(c);
                prev_was_space = false;
            }
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_simple_content() {
        assert_eq!(normalize_shortcode_content("meta title"), "meta title");
    }

    #[test]
    fn trims_whitespace() {
        assert_eq!(normalize_shortcode_content("  meta title  "), "meta title");
    }

    #[test]
    fn collapses_multiple_spaces() {
        assert_eq!(
            normalize_shortcode_content("meta  title   test"),
            "meta title test"
        );
    }

    #[test]
    fn preserves_quoted_strings() {
        assert_eq!(
            normalize_shortcode_content("video src=\"url with  spaces\""),
            "video src=\"url with  spaces\""
        );
    }

    #[test]
    fn preserves_single_quotes() {
        assert_eq!(
            normalize_shortcode_content("env VAR 'default  value'"),
            "env VAR 'default  value'"
        );
    }

    #[test]
    fn handles_multiple_arguments() {
        assert_eq!(
            normalize_shortcode_content("video  src=\"url\"  width=\"100%\""),
            "video src=\"url\" width=\"100%\""
        );
    }

    #[test]
    fn preserves_dots_and_escapes() {
        assert_eq!(
            normalize_shortcode_content(r"meta field\\.with\\.dots"),
            r"meta field\\.with\\.dots"
        );
    }

    #[test]
    fn preserves_braces() {
        assert_eq!(
            normalize_shortcode_content("meta key={nested}"),
            "meta key={nested}"
        );
    }

    #[test]
    fn end_to_end_formatting_with_quotes() {
        use crate::config::{Flavor, FormatterExtensions, ParserExtensions};
        use crate::{Config, format};

        let input = "{{< video src=\"https://example.com/video.mp4\" >}}";
        let flavor = Flavor::Quarto;
        let config = Config {
            flavor,
            parser_extensions: ParserExtensions::for_flavor(flavor),
            formatter_extensions: FormatterExtensions::for_flavor(flavor),
            ..Default::default()
        };

        let output = format(input, Some(config), None);
        assert_eq!(
            output.trim(),
            "{{< video src=\"https://example.com/video.mp4\" >}}"
        );
    }

    #[test]
    fn end_to_end_formatting_without_spaces() {
        use crate::config::{Flavor, FormatterExtensions, ParserExtensions};
        use crate::{Config, format};

        let input = "{{<meta title>}}";
        let flavor = Flavor::Quarto;
        let config = Config {
            flavor,
            parser_extensions: ParserExtensions::for_flavor(flavor),
            formatter_extensions: FormatterExtensions::for_flavor(flavor),
            ..Default::default()
        };

        let output = format(input, Some(config), None);
        assert_eq!(output.trim(), "{{< meta title >}}");
    }
}
