use super::core::parse_inline_text_recursive;
use super::raw_inline::is_raw_inline;
use super::sink::InlineSink;
use crate::options::ParserOptions;
use crate::parser::utils::helpers::backtick_run;
/// Parsing for inline code spans (`code`)
use crate::syntax::SyntaxKind;

use crate::parser::utils::attributes::{
    AttributeBlock, emit_attribute_node, try_parse_trailing_attributes,
};

type CodeSpanAttributes<'a> = (AttributeBlock, &'a str);

/// Byte lengths relative to the opening backtick. The IR retains this match
/// so emission can slice the original source without scanning for a closer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CodeSpanMatch {
    pub(super) len: usize,
    pub(super) delimiter_len: usize,
    pub(super) close_end: usize,
    pub(super) raw: bool,
}

impl CodeSpanMatch {
    pub(super) fn recognize(text: &str) -> Option<Self> {
        let (len, content, delimiter_len, attributes) = try_parse_code_span(text)?;
        Some(Self {
            len,
            delimiter_len,
            close_end: 2 * delimiter_len + content.len(),
            raw: attributes.is_some_and(|(attrs, _)| is_raw_inline(&attrs).is_some()),
        })
    }

    pub(super) fn content(self, text: &str) -> &str {
        &text[self.delimiter_len..self.close_end - self.delimiter_len]
    }

    pub(super) fn attributes(self, text: &str) -> Option<&str> {
        (self.close_end < self.len).then(|| &text[self.close_end..self.len])
    }
}

/// Try to parse a code span starting at the current position.
/// Returns `(total_len, code_content, backtick_count, attributes)` if
/// successful. When trailing attributes are present, `attributes` carries both
/// the parsed [`AttributeBlock`] (for raw-inline / extension-gating decisions)
/// and the raw `{...}` source slice (for lossless structured emission).
pub fn try_parse_code_span(
    text: &str,
) -> Option<(usize, &str, usize, Option<CodeSpanAttributes<'_>>)> {
    let opening_backticks = text.bytes().take_while(|&b| b == b'`').count();
    if opening_backticks == 0 {
        return None;
    }

    let rest = &text[opening_backticks..];
    let rest_bytes = rest.as_bytes();

    let mut pos = 0;
    while pos < rest_bytes.len() {
        let next_tick = match rest_bytes[pos..].iter().position(|&b| b == b'`') {
            Some(off) => pos + off,
            None => break,
        };
        let mut closing_backticks = 0;
        while next_tick + closing_backticks < rest_bytes.len()
            && rest_bytes[next_tick + closing_backticks] == b'`'
        {
            closing_backticks += 1;
        }

        if closing_backticks == opening_backticks {
            let code_content = &rest[..next_tick];
            let after_close = opening_backticks + next_tick + closing_backticks;

            let remaining = &text[after_close..];
            if remaining.starts_with('{')
                && let Some(close_brace_pos) = remaining.find('}')
            {
                let attr_text = &remaining[..=close_brace_pos];
                if let Some((attrs, _)) = try_parse_trailing_attributes(attr_text) {
                    let total_len = after_close + close_brace_pos + 1;
                    return Some((
                        total_len,
                        code_content,
                        opening_backticks,
                        Some((attrs, attr_text)),
                    ));
                }
            }

            return Some((after_close, code_content, opening_backticks, None));
        }
        pos = next_tick + closing_backticks;
    }

    None
}

/// The delimiter length on a bare backtick fence candidate.
pub(crate) fn bare_backtick_run(line: &str) -> Option<usize> {
    let content = line.trim_start_matches([' ', '\t']);
    if !content.starts_with("```") {
        return None;
    }
    let trimmed = content.trim_end();
    trimmed
        .bytes()
        .all(|byte| byte == b'`')
        .then_some(trimmed.len())
}

/// Backtick-run lengths in `text` that are still waiting for a closer.
///
/// A run only becomes a code-span opener once a matching run turns up, and
/// pandoc reaches `endline` — where a block start can interrupt a paragraph —
/// only *between* inlines, never from inside a code span. So a run left open at
/// the end of the buffered text makes whatever later line closes it code-span
/// content rather than a block start: ```` b ```r\nc\n``` ```` is one
/// `Para [Str "b", Code "r c"]`, not a paragraph plus a fenced code block.
/// This scans raw runs without interpreting other inline constructs.
///
/// Runs are reported in source order; a run whose closer is already in `text`
/// is consumed along with its span and not reported.
pub fn pending_code_span_openers(text: &str) -> Vec<usize> {
    pending_runs(text).collect()
}

/// Check whether the candidate is emitted as a code span's closing marker.
pub(crate) fn bare_backticks_close_code_span(
    paragraph: &str,
    length: usize,
    options: &ParserOptions,
) -> bool {
    let marker = backtick_run(length);
    if !paragraph.contains(marker.as_ref()) {
        return false;
    }

    // Probe the same inline parser used for paragraph emission so escapes and
    // opaque constructs consume their backticks before they can open a span.
    let mut text = String::with_capacity(paragraph.len() + 1 + length);
    text.push_str(paragraph);
    if !paragraph.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(&marker);

    let mut probe = CodeSpanCloserProbe::default();
    parse_inline_text_recursive(&mut probe, &text, options, false);
    probe.ends_with_marker
}

#[derive(Default)]
struct CodeSpanCloserProbe {
    ends_with_marker: bool,
}

impl InlineSink for CodeSpanCloserProbe {
    fn token(&mut self, kind: rowan::SyntaxKind, text: &str) {
        if !text.is_empty() {
            self.ends_with_marker = kind == SyntaxKind::INLINE_CODE_MARKER.into();
        }
    }

    fn start_node(&mut self, _: rowan::SyntaxKind) {}

    fn finish_node(&mut self) {}
}

fn pending_runs(mut rest: &str) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        while let Some(offset) = rest.find('`') {
            rest = &rest[offset..];
            if let Some((consumed, ..)) = try_parse_code_span(rest) {
                rest = &rest[consumed..];
                continue;
            }
            let run = rest.bytes().take_while(|&b| b == b'`').count();
            rest = &rest[run..];
            return Some(run);
        }
        None
    })
}

/// Emit a code span node to the builder.
pub fn emit_code_span(
    builder: &mut impl InlineSink,
    content: &str,
    backtick_count: usize,
    attr_text: Option<&str>,
) {
    builder.start_node(SyntaxKind::INLINE_CODE.into());

    builder.token(
        SyntaxKind::INLINE_CODE_MARKER.into(),
        &backtick_run(backtick_count),
    );

    builder.token(SyntaxKind::INLINE_CODE_CONTENT.into(), content);

    builder.token(
        SyntaxKind::INLINE_CODE_MARKER.into(),
        &backtick_run(backtick_count),
    );

    if let Some(raw) = attr_text {
        emit_attribute_node(builder, raw);
    }

    builder.finish_node();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_code_span() {
        let result = try_parse_code_span("`code`");
        assert_eq!(result, Some((6, "code", 1, None)));
    }

    #[test]
    fn test_parse_code_span_with_backticks() {
        let result = try_parse_code_span("`` `backtick` ``");
        assert_eq!(result, Some((16, " `backtick` ", 2, None)));
    }

    #[test]
    fn test_parse_code_span_triple_backticks() {
        let result = try_parse_code_span("``` `` ```");
        assert_eq!(result, Some((10, " `` ", 3, None)));
    }

    #[test]
    fn test_parse_code_span_no_close() {
        let result = try_parse_code_span("`no close");
        assert_eq!(result, None);
    }

    #[test]
    fn test_parse_code_span_mismatched_close() {
        let result = try_parse_code_span("`single``");
        assert_eq!(result, None);
    }

    #[test]
    fn test_not_code_span() {
        let result = try_parse_code_span("no backticks");
        assert_eq!(result, None);
    }

    #[test]
    fn test_code_span_with_trailing_text() {
        let result = try_parse_code_span("`code` and more");
        assert_eq!(result, Some((6, "code", 1, None)));
    }

    #[test]
    fn test_code_span_with_simple_class() {
        let result = try_parse_code_span("`code`{.python}");
        let (len, content, backticks, attrs) = result.unwrap();
        assert_eq!(len, 15);
        assert_eq!(content, "code");
        assert_eq!(backticks, 1);
        assert!(attrs.is_some());
        let (attrs, raw) = attrs.unwrap();
        assert_eq!(attrs.classes, vec!["python"]);
        assert_eq!(raw, "{.python}");
    }

    #[test]
    fn test_code_span_with_id() {
        let result = try_parse_code_span("`code`{#mycode}");
        let (len, content, backticks, attrs) = result.unwrap();
        assert_eq!(len, 15);
        assert_eq!(content, "code");
        assert_eq!(backticks, 1);
        assert!(attrs.is_some());
        let (attrs, _raw) = attrs.unwrap();
        assert_eq!(attrs.identifier, Some("mycode".to_string()));
    }

    #[test]
    fn test_code_span_with_full_attributes() {
        let result = try_parse_code_span("`x + y`{#calc .haskell .eval}");
        let (len, content, backticks, attrs) = result.unwrap();
        assert_eq!(len, 29);
        assert_eq!(content, "x + y");
        assert_eq!(backticks, 1);
        assert!(attrs.is_some());
        let (attrs, _raw) = attrs.unwrap();
        assert_eq!(attrs.identifier, Some("calc".to_string()));
        assert_eq!(attrs.classes, vec!["haskell", "eval"]);
    }

    #[test]
    fn test_code_span_attributes_must_be_adjacent() {
        let result = try_parse_code_span("`code` {.python}");
        assert_eq!(result, Some((6, "code", 1, None)));
    }
}
