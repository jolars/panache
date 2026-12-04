//! Fenced div parsing utilities.

use crate::parser::utils::{attributes::emit_div_info_node, helpers::strip_newline};
use crate::parser::utils::{
    attributes::find_matching_open_brace_for_trailing_block, helpers::strip_leading_spaces,
};
use rowan::GreenNodeBuilder;

/// Information about a detected div fence opening.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DivFenceInfo {
    pub attributes: String,
    pub fence_count: usize,
    /// Indentation (in columns) of the opening fence, measured in the
    /// container-prefix-stripped frame. A closing fence more indented than
    /// this cannot close the div under Pandoc rules.
    pub open_indent_cols: usize,
}

/// Try to detect a fenced div opening from content.
/// Returns div fence info if this is a valid opening fence.
///
/// Opening fences MUST have attributes (or the fences are treated as closing).
/// Format: `::: {.class #id}` or `::: classname` or `::::: {#id} :::::`
pub(crate) fn try_parse_div_fence_open(content: &str) -> Option<DivFenceInfo> {
    let trimmed = strip_leading_spaces(content);

    if !trimmed.starts_with(':') {
        return None;
    }

    let colon_count = trimmed.chars().take_while(|&c| c == ':').count();

    if colon_count < 3 {
        return None;
    }

    let after_colons = trimmed[colon_count..].trim_start();

    let attributes = if after_colons.starts_with('{') {
        let attributes = after_colons.trim_end().trim_end_matches(':').trim_end();
        let open_brace = find_matching_open_brace_for_trailing_block(attributes)?;
        // A second attribute block or other trailing text makes the whole line prose.
        if open_brace != 0 {
            return None;
        }
        attributes.to_string()
    } else if after_colons.is_empty() {
        return None;
    } else {
        let word_end = after_colons
            .find(|c: char| c.is_whitespace() || c == ':')
            .unwrap_or(after_colons.len());
        let (first, rest) = after_colons.split_at(word_end);
        if first.is_empty() {
            return None;
        }

        let trailing = rest.trim();
        if !trailing.is_empty() {
            if trailing.chars().any(|c| c != ':') {
                return None;
            }
            if trailing.len() < 3 {
                return None;
            }
        } else {
            let trailing_colons = after_colons[first.len()..].trim();
            if !trailing_colons.is_empty() {
                if trailing_colons.chars().any(|c| c != ':') {
                    return None;
                }
                if trailing_colons.len() < 3 {
                    return None;
                }
            }
        }

        first.to_string()
    };

    Some(DivFenceInfo {
        attributes,
        fence_count: colon_count,
        open_indent_cols: 0,
    })
}

/// Check if a line is a valid closing fence for a div.
/// Closing fences have NO attributes and at least 3 colons.
pub(crate) fn is_div_closing_fence(content: &str) -> bool {
    let trimmed = strip_leading_spaces(content);

    if !trimmed.starts_with(':') {
        return false;
    }

    let colon_count = trimmed.chars().take_while(|&c| c == ':').count();

    if colon_count < 3 {
        return false;
    }

    trimmed[colon_count..].trim().is_empty()
}

pub(in crate::parser) fn emit_div_fence_open(
    builder: &mut GreenNodeBuilder<'static>,
    line_no_bq: &str,
    div_fence: &DivFenceInfo,
) {
    use crate::syntax::SyntaxKind;
    builder.start_node(SyntaxKind::DIV_FENCE_OPEN.into());

    let trimmed = line_no_bq.trim_start();

    let leading_ws_len = line_no_bq.len() - trimmed.len();
    if leading_ws_len > 0 {
        builder.token(SyntaxKind::WHITESPACE.into(), &line_no_bq[..leading_ws_len]);
    }

    let fence_str: String = ":".repeat(div_fence.fence_count);
    builder.token(SyntaxKind::TEXT.into(), &fence_str);

    let after_colons = &trimmed[div_fence.fence_count..];
    let (content_before_newline, newline_str) = strip_newline(after_colons);

    if !div_fence.attributes.is_empty() {
        let content_after_space = content_before_newline.trim_start();
        let leading_space_len = content_before_newline.len() - content_after_space.len();
        if leading_space_len > 0 {
            builder.token(
                SyntaxKind::WHITESPACE.into(),
                &content_before_newline[..leading_space_len],
            );
        }

        emit_div_info_node(builder, &div_fence.attributes);

        let after_attrs = &content_after_space[div_fence.attributes.len()..];

        if !after_attrs.is_empty() {
            let suffix_trimmed = after_attrs.trim_start();
            let ws_len = after_attrs.len() - suffix_trimmed.len();
            if ws_len > 0 {
                builder.token(SyntaxKind::WHITESPACE.into(), &after_attrs[..ws_len]);
            }
            if !suffix_trimmed.is_empty() {
                builder.token(SyntaxKind::TEXT.into(), suffix_trimmed);
            }
        }
    }

    if !newline_str.is_empty() {
        builder.token(SyntaxKind::NEWLINE.into(), newline_str);
    }

    builder.finish_node(); // DIV_FENCE_OPEN
}

pub(in crate::parser) fn emit_div_fence_close_with_prefix(
    builder: &mut GreenNodeBuilder<'static>,
    line_no_bq: &str,
    prefix: &str,
) {
    use crate::syntax::SyntaxKind;
    builder.start_node(SyntaxKind::DIV_FENCE_CLOSE.into());
    if !prefix.is_empty() {
        builder.token(SyntaxKind::LINE_PREFIX.into(), prefix);
    }

    let trimmed = line_no_bq.trim_start();

    let leading_ws_len = line_no_bq.len() - trimmed.len();
    if leading_ws_len > 0 {
        builder.token(SyntaxKind::WHITESPACE.into(), &line_no_bq[..leading_ws_len]);
    }

    let (content_without_newline, line_ending) = strip_newline(trimmed);
    builder.token(SyntaxKind::TEXT.into(), content_without_newline);

    if !line_ending.is_empty() {
        builder.token(SyntaxKind::NEWLINE.into(), line_ending);
    }

    builder.finish_node();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_div_fence_open_with_curly_braces() {
        let line = "::: {.callout-note}";
        let fence = try_parse_div_fence_open(line).unwrap();
        assert_eq!(fence.attributes, "{.callout-note}");
    }

    #[test]
    fn test_parse_div_fence_open_with_class_name() {
        let line = "::: Warning";
        let fence = try_parse_div_fence_open(line).unwrap();
        assert_eq!(fence.attributes, "Warning");
    }

    #[test]
    fn test_parse_div_fence_open_with_trailing_colons() {
        let line = "::::: {#special .sidebar} :::::";
        let fence = try_parse_div_fence_open(line).unwrap();
        assert_eq!(fence.attributes, "{#special .sidebar}");
    }

    #[test]
    fn test_parse_div_fence_open_with_class_name_and_trailing_colons() {
        let line = "::: Warning :::";
        let fence = try_parse_div_fence_open(line).unwrap();
        assert_eq!(fence.attributes, "Warning");
    }

    #[test]
    fn rejects_trailing_content_after_attributes() {
        for line in [
            "::: {custom-style=\"AbstractTitle\" .abstract-title}{#en_abstract}",
            "::: {.class} {#id}",
            "::: {.class} text",
            "::: {.class} ::: text",
            "::: {.class} : : :",
        ] {
            assert!(try_parse_div_fence_open(line).is_none(), "{line}");
        }
    }

    #[test]
    fn accepts_empty_attributes() {
        for line in ["::: {}", "::: { } :::"] {
            assert!(try_parse_div_fence_open(line).is_some(), "{line}");
        }
    }

    #[test]
    fn accepts_attributes_with_optional_trailing_colons() {
        for suffix in ["", " ", ":", " ::", " ::: "] {
            let line = format!("::: {{title=\"a}}b\" #id}}{suffix}");
            let fence = try_parse_div_fence_open(&line).unwrap();
            assert_eq!(fence.attributes, "{title=\"a}b\" #id}");
        }
    }

    #[test]
    fn test_opening_fence_empty_attributes() {
        let line = ":::";
        assert!(try_parse_div_fence_open(line).is_none());
        assert!(is_div_closing_fence(line));
    }

    #[test]
    fn test_opening_fence_many_colons_empty_attributes() {
        let line = "::::::::::::::";
        assert!(try_parse_div_fence_open(line).is_none());
        assert!(is_div_closing_fence(line));
    }

    #[test]
    fn test_not_a_fence_too_few_colons() {
        let line = ":: something";
        assert!(try_parse_div_fence_open(line).is_none());
        assert!(!is_div_closing_fence(line));
    }
}
