//! Reference label normalization and collection for inline link resolution.

use crate::options::{Dialect, ParserOptions};
use std::collections::HashSet;
use std::sync::Arc;

/// Set of normalised refdef labels collected from the document. Wrapped
/// in `Arc` so the (immutable) set can be cheaply cloned into every
/// inline parsing call.
pub type RefdefMap = Arc<HashSet<String>>;

/// Normalise a refdef label per CommonMark §4.7.
///
/// 1. Strip leading and trailing whitespace.
/// 2. Collapse internal whitespace runs (any mixture of spaces, tabs,
///    line endings) to a single space.
/// 3. Case-fold. CommonMark mandates Unicode case folding rather than
///    plain lowercasing; the two differ for characters whose folded
///    form is longer than the lowercased form, most notably the German
///    sharp S (`ẞ` lowercases to `ß` but folds to `ss`). We approximate
///    by lowercasing and then expanding any remaining `ß` to `ss` —
///    that matches the test renderer's `normalize_label` and is the
///    only multi-character fold spec.txt exercises beyond ASCII (spec
///    example #540).
pub fn normalize_label(label: &str) -> String {
    let trimmed = label.trim();
    let mut out = String::with_capacity(trimmed.len());
    let mut prev_ws = false;
    for ch in trimmed.chars() {
        if ch.is_whitespace() {
            if !prev_ws {
                out.push(' ');
                prev_ws = true;
            }
        } else {
            for low in ch.to_lowercase() {
                out.push(low);
            }
            prev_ws = false;
        }
    }
    out.replace('ß', "ss")
}

/// Collect recognized definitions using the given dialect and default extensions.
pub fn collect_refdef_labels(input: &str, dialect: Dialect) -> RefdefMap {
    collect_refdef_labels_with_options(
        input,
        &ParserOptions {
            dialect,
            ..ParserOptions::default()
        },
    )
}

/// Collect labels from reference definitions recognized under the given options.
pub fn collect_refdef_labels_with_options(input: &str, config: &ParserOptions) -> RefdefMap {
    crate::parser::core::collect_document_labels(input, config)
}

pub(in crate::parser) fn definition_labels(
    root: crate::syntax::SyntaxNode,
) -> impl Iterator<Item = String> {
    use crate::syntax::{AstNode, ReferenceDefinition};
    root.descendants()
        .filter_map(ReferenceDefinition::cast)
        .map(|definition| normalize_label(&definition.label()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collects_simple_refdef() {
        let map = collect_refdef_labels("[foo]: /url\n", Dialect::CommonMark);
        assert!(map.contains("foo"));
    }

    #[test]
    fn collects_multiple_refdefs() {
        let input = "[foo]: /a\n[bar]: /b\n[baz]: /c\n";
        let map = collect_refdef_labels(input, Dialect::CommonMark);
        assert!(map.contains("foo"));
        assert!(map.contains("bar"));
        assert!(map.contains("baz"));
    }

    #[test]
    fn does_not_collect_non_refdef_lines() {
        let input = "Just a paragraph.\n\nAnother one.\n";
        let map = collect_refdef_labels(input, Dialect::CommonMark);
        assert!(map.is_empty());
    }

    #[test]
    fn collects_after_paragraph() {
        let input = "Some paragraph.\n\n[foo]: /url\n";
        let map = collect_refdef_labels(input, Dialect::CommonMark);
        assert!(map.contains("foo"));
    }

    #[test]
    fn case_folded_label() {
        let map = collect_refdef_labels("[FOO Bar]: /url\n", Dialect::CommonMark);
        assert!(map.contains("foo bar"));
    }

    #[test]
    fn collapses_internal_whitespace() {
        assert_eq!(normalize_label("  foo   bar\tbaz  "), "foo bar baz");
    }

    #[test]
    fn collects_blockquote_wrapped_refdef() {
        let input = "> [foo]: /url\n>\n> [foo]\n";
        let map = collect_refdef_labels(input, Dialect::CommonMark);
        assert!(map.contains("foo"));
    }

    #[test]
    fn collects_blockquote_refdef_with_wrapped_title() {
        let input = "> [foo]:\n>   /url\n>   \"the title\"\n";
        let map = collect_refdef_labels(input, Dialect::CommonMark);
        assert!(map.contains("foo"));
    }

    #[test]
    fn collects_refdef_in_multiparagraph_blockquote() {
        let input =
            "> [foo]: /url\n>\n> first paragraph\n>\n> second paragraph\n>\n> [bar]: /url2\n";
        let map = collect_refdef_labels(input, Dialect::CommonMark);
        assert!(map.contains("foo"));
        assert!(map.contains("bar"));
    }

    #[test]
    fn ignores_non_refdef_blockquote_lines() {
        let input = "> just some quoted text\n> more text\n";
        let map = collect_refdef_labels(input, Dialect::CommonMark);
        assert!(map.is_empty());
    }

    #[test]
    fn label_523_is_not_collected() {
        let map = collect_refdef_labels("*foo [bar* baz]\n", Dialect::CommonMark);
        assert!(map.is_empty());
    }
}
