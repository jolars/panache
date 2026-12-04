//! MyST directive opener/closer detection.
//!
//! MyST directives are fence-delimited blocks. Known Markdown-body directives
//! are parsed recursively, while other bodies are preserved verbatim:
//!
//! ````text
//! ```{note}
//! Body parsed as markdown.
//! ```
//! ````
//!
//! The backtick form (and its `~~~` tilde variant) is always available under
//! the `myst_directives` extension. The colon form (`:::{note}`) mirrors
//! `myst-parser`'s opt-in `colon_fence` extension and is gated separately on
//! `myst_colon_fence`.
//!
//! Only the opener line is parsed here; the body and the matching closer are
//! handled by the container machinery (see `Container::MystDirective`). The
//! closer must repeat the opener's fence character at least as many times as
//! the opener, which is why the container records the fence char and count.

use rowan::GreenNodeBuilder;

use crate::options::Extensions;
use crate::parser::utils::helpers::{strip_leading_spaces, strip_newline};
use crate::syntax::SyntaxKind;

use super::blockquotes::count_blockquote_markers;
use super::code_blocks::commonmark_quote_fence_padding;
use super::container_prefix::{
    ContainerPrefix, StrippedLines, bq_outer_of_list, strip_list_indent,
};

/// A directive's closer, checked in the frame where its opener appeared.
#[derive(PartialEq, Eq)]
pub(crate) struct DirectiveCloser {
    pub fence_char: u8,
    pub fence_count: usize,
    pub prefix: ContainerPrefix,
}

impl DirectiveCloser {
    pub(crate) fn matches(&self, source_line: &str) -> bool {
        is_directive_closing_fence(
            commonmark_quote_fence_padding(source_line, self.prefix.strip(source_line), true),
            self.fence_char,
            self.fence_count,
        )
    }
}

/// A detected MyST directive opener.
///
/// The opener line is laid out as
/// `[indent][fence][name]([space][argument])?[newline]`, so emission can slice
/// the line directly from these lengths without re-scanning.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DirectiveOpen {
    /// Fence character: `` b'`' ``, `b'~'`, or `b':'`.
    pub fence_char: u8,
    /// Number of fence characters in the opener (>= 3).
    pub fence_count: usize,
    /// Byte length of leading whitespace before the fence (0..=3).
    pub indent_len: usize,
    /// Byte length of the `{name}` token, braces included.
    pub name_len: usize,
    /// Whether the directive's body is verbatim (preserved byte-for-byte)
    /// rather than recursively-parsed markdown. See [`is_verbatim_directive`]
    /// for which directives qualify and why.
    pub is_verbatim: bool,
}

/// Only known directives that parse nested Markdown can expose block children.
/// Custom directives may interpret their bodies as any language or as
/// line-oriented data, so an unrecognized name must keep an opaque body.
fn is_verbatim_directive(name: &str) -> bool {
    !matches!(
        name,
        "admonition"
            | "attention"
            | "caution"
            | "danger"
            | "error"
            | "hint"
            | "important"
            | "note"
            | "seealso"
            | "tip"
            | "warning"
            | "figure"
            | "table"
            | "list-table"
            | "compound"
            | "container"
            | "topic"
            | "sidebar"
            | "epigraph"
            | "highlights"
            | "pull-quote"
    )
}

fn is_name_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-' | '+' | ':' | '.')
}

/// Try to detect a MyST directive opener from a block's first line.
///
/// Returns `None` when the extension is off, when the line is not a
/// `{name}`-tagged fence, or when the directive name is empty/invalid (so the
/// line falls through to the ordinary fenced-code parser).
pub(crate) fn try_parse_directive_open(content: &str, ext: &Extensions) -> Option<DirectiveOpen> {
    if !ext.myst_directives {
        return None;
    }

    let (line, _newline) = strip_newline(content);

    let indent_len = line.bytes().take_while(|&b| b == b' ').count();
    if indent_len > 3 {
        return None;
    }
    let rest = &line[indent_len..];
    let fence_char = *rest.as_bytes().first()?;
    if !matches!(fence_char, b'`' | b'~' | b':') {
        return None;
    }
    if fence_char == b':' && !ext.myst_colon_fence {
        return None;
    }

    let fence_count = rest.bytes().take_while(|&b| b == fence_char).count();
    if fence_count < 3 {
        return None;
    }

    let after_fence = &rest[fence_count..];
    if !after_fence.starts_with('{') {
        return None;
    }
    let close_brace = after_fence.find('}')?;
    let name_inner = &after_fence[1..close_brace];
    if name_inner.is_empty() || !name_inner.chars().all(is_name_char) {
        return None;
    }

    Some(DirectiveOpen {
        fence_char,
        fence_count,
        indent_len,
        name_len: close_brace + 1,
        is_verbatim: is_verbatim_directive(name_inner),
    })
}

/// A detected MyST directive option line (`:key: value` or bare `:key:`).
///
/// The line is laid out as `[indent]:[name]:([ws][value])?[newline]`, so
/// emission can slice the colons, name, and value directly from these lengths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DirectiveOption {
    /// Byte length of leading whitespace before the first colon (0..=3).
    pub indent_len: usize,
    /// Byte length of the option key between the two colons (>= 1).
    pub name_len: usize,
}

fn is_option_name_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-')
}

/// Try to detect a MyST directive option line.
///
/// Returns `None` when the line is not a well-formed `:key:` option. We require
/// a non-empty identifier key terminated by a closing colon, which is slightly
/// stricter than `myst-parser`'s "lstripped line starts with `:`" rule but
/// avoids mis-capturing colon-fence closers (`:::`), nested directive openers
/// (`:::{note}` has an empty key), and stray colon text as options. Leading
/// indent is capped at 3 spaces to match the opener and closer.
pub(crate) fn try_parse_directive_option(content: &str) -> Option<DirectiveOption> {
    let (line, _newline) = strip_newline(content);

    let indent_len = line.bytes().take_while(|&b| b == b' ').count();
    if indent_len > 3 {
        return None;
    }
    let rest = &line[indent_len..];
    if !rest.starts_with(':') {
        return None;
    }
    let after_colon = &rest[1..];
    let name_len = after_colon
        .chars()
        .take_while(|&c| is_option_name_char(c))
        .map(char::len_utf8)
        .sum();
    if name_len == 0 || !after_colon[name_len..].starts_with(':') {
        return None;
    }

    Some(DirectiveOption {
        indent_len,
        name_len,
    })
}

/// Whether `content` closes a MyST directive opened with `fence_char` repeated
/// `open_count` times.
///
/// A closer is a line of at least `open_count` repeats of `fence_char` (after
/// up to 3 leading spaces) followed only by trailing whitespace.
///
/// Closing on a *longer* fence run is intentional and matches the markdown-it
/// fence rule used by both `myst-parser` and `mystmd`: a 4-backtick line closes
/// a 3-backtick directive. To embed a longer fence run in a verbatim body, open
/// with a still-longer fence (the outer fence must be the longest).
pub(crate) fn is_directive_closing_fence(content: &str, fence_char: u8, open_count: usize) -> bool {
    let trimmed = strip_leading_spaces(content);
    let count = trimmed.bytes().take_while(|&b| b == fence_char).count();
    if count < open_count {
        return false;
    }
    trimmed[count..].trim().is_empty()
}

/// Lines consumed with an opener, including the body for verbatim directives.
pub(crate) struct PreparedDirective {
    options: Vec<DirectiveOption>,
    body_lines: usize,
    closed: bool,
}

impl PreparedDirective {
    pub(crate) fn new(lines: &StrippedLines<'_, '_>, open: &DirectiveOpen) -> Self {
        let mut options = Vec::new();
        for idx in 1..lines.remaining() {
            let index = lines.pos() + idx;
            let raw = lines.raw()[index];
            let line = commonmark_quote_fence_padding(raw, lines.peek_prefix_at(index), true);
            if is_directive_closing_fence(line, open.fence_char, open.fence_count) {
                break;
            }
            let Some(option) = try_parse_directive_option(line) else {
                break;
            };
            options.push(option);
        }

        let mut prepared = Self {
            options,
            body_lines: 0,
            closed: false,
        };
        if open.is_verbatim {
            let prefix = lines.prefix();
            let bq_outer = bq_outer_of_list(prefix);
            for i in lines.pos() + prepared.line_count()..lines.raw().len() {
                let raw = lines.raw()[i];
                let probe = if bq_outer {
                    raw
                } else {
                    strip_list_indent(raw, prefix.list_content_col())
                };
                if count_blockquote_markers(probe).0 < prefix.bq_depth() {
                    break;
                }
                let tail = commonmark_quote_fence_padding(raw, lines.peek_prefix_at(i), true);
                if is_directive_closing_fence(tail, open.fence_char, open.fence_count) {
                    prepared.closed = true;
                    break;
                }
                prepared.body_lines += 1;
            }
        }
        prepared
    }

    pub(crate) fn line_count(&self) -> usize {
        1 + self.options.len() + self.body_lines + usize::from(self.closed)
    }

    pub(crate) fn emit(
        &self,
        builder: &mut GreenNodeBuilder<'static>,
        lines: &StrippedLines<'_, '_>,
        first: &str,
        open: &DirectiveOpen,
    ) {
        emit_directive_open(builder, first, open);
        for (i, option) in self.options.iter().enumerate() {
            let index = lines.pos() + i + 1;
            let tail = lines.emit_prefix_at(builder, index);
            let option_line = commonmark_quote_fence_padding(lines.raw()[index], tail, true);
            if option_line != tail {
                builder.token(SyntaxKind::LINE_PREFIX.into(), &tail[..1]);
            }
            emit_directive_option(builder, option_line, option);
        }
        let body_start = lines.pos() + 1 + self.options.len();
        let body_end = body_start + self.body_lines;
        if self.body_lines != 0 {
            builder.start_node(SyntaxKind::MYST_DIRECTIVE_BODY.into());
            for i in body_start..body_end {
                let tail = lines.emit_prefix_at(builder, i);
                let content = commonmark_quote_fence_padding(lines.raw()[i], tail, false);
                if content != tail {
                    builder.token(SyntaxKind::LINE_PREFIX.into(), &tail[..1]);
                }
                let (text, newline) = strip_newline(content);
                if !text.is_empty() {
                    builder.token(SyntaxKind::TEXT.into(), text);
                }
                if !newline.is_empty() {
                    builder.token(SyntaxKind::NEWLINE.into(), newline);
                }
            }
            builder.finish_node();
        }
        if self.closed {
            let tail = lines.emit_prefix_at(builder, body_end);
            let content = commonmark_quote_fence_padding(lines.raw()[body_end], tail, true);
            emit_directive_close(
                builder,
                content,
                open.fence_char,
                &tail[..tail.len() - content.len()],
            );
        }
        if open.is_verbatim {
            builder.finish_node();
        }
    }
}

pub(crate) fn emit_directive_open(
    builder: &mut GreenNodeBuilder<'static>,
    line: &str,
    open: &DirectiveOpen,
) {
    builder.start_node(SyntaxKind::MYST_DIRECTIVE.into());
    builder.start_node(SyntaxKind::MYST_DIRECTIVE_OPEN.into());

    let (content, newline) = strip_newline(line);

    let mut cursor = 0;
    if open.indent_len > 0 {
        builder.token(SyntaxKind::WHITESPACE.into(), &content[..open.indent_len]);
        cursor = open.indent_len;
    }

    let fence_end = cursor + open.fence_count;
    builder.token(
        SyntaxKind::MYST_DIRECTIVE_FENCE.into(),
        &content[cursor..fence_end],
    );

    let name_end = fence_end + open.name_len;
    builder.token(
        SyntaxKind::MYST_DIRECTIVE_NAME.into(),
        &content[fence_end..name_end],
    );

    let rest = &content[name_end..];
    if !rest.is_empty() {
        let trimmed = rest.trim_start();
        let lead_ws = rest.len() - trimmed.len();
        if lead_ws > 0 {
            builder.token(SyntaxKind::WHITESPACE.into(), &rest[..lead_ws]);
        }
        let arg = trimmed.trim_end();
        if arg.is_empty() {
            if !trimmed.is_empty() {
                builder.token(SyntaxKind::WHITESPACE.into(), trimmed);
            }
        } else {
            builder.token(SyntaxKind::MYST_DIRECTIVE_ARG.into(), arg);
            let trail = &trimmed[arg.len()..];
            if !trail.is_empty() {
                builder.token(SyntaxKind::WHITESPACE.into(), trail);
            }
        }
    }

    if !newline.is_empty() {
        builder.token(SyntaxKind::NEWLINE.into(), newline);
    }

    builder.finish_node(); // MYST_DIRECTIVE_OPEN
}

fn emit_directive_option(
    builder: &mut GreenNodeBuilder<'static>,
    line: &str,
    opt: &DirectiveOption,
) {
    let (content, newline) = strip_newline(line);

    builder.start_node(SyntaxKind::MYST_DIRECTIVE_OPTION.into());

    let mut cursor = 0;
    if opt.indent_len > 0 {
        builder.token(SyntaxKind::WHITESPACE.into(), &content[..opt.indent_len]);
        cursor = opt.indent_len;
    }

    builder.token(
        SyntaxKind::MYST_DIRECTIVE_OPTION_MARKER.into(),
        &content[cursor..cursor + 1],
    );
    cursor += 1;
    let name_end = cursor + opt.name_len;
    builder.token(
        SyntaxKind::MYST_DIRECTIVE_OPTION_NAME.into(),
        &content[cursor..name_end],
    );
    builder.token(
        SyntaxKind::MYST_DIRECTIVE_OPTION_MARKER.into(),
        &content[name_end..name_end + 1],
    );

    let rest = &content[name_end + 1..];
    if !rest.is_empty() {
        let trimmed = rest.trim_start();
        let lead_ws = rest.len() - trimmed.len();
        if lead_ws > 0 {
            builder.token(SyntaxKind::WHITESPACE.into(), &rest[..lead_ws]);
        }
        let value = trimmed.trim_end();
        if value.is_empty() {
            if !trimmed.is_empty() {
                builder.token(SyntaxKind::WHITESPACE.into(), trimmed);
            }
        } else {
            builder.token(SyntaxKind::MYST_DIRECTIVE_OPTION_VALUE.into(), value);
            let trail = &trimmed[value.len()..];
            if !trail.is_empty() {
                builder.token(SyntaxKind::WHITESPACE.into(), trail);
            }
        }
    }

    if !newline.is_empty() {
        builder.token(SyntaxKind::NEWLINE.into(), newline);
    }

    builder.finish_node(); // MYST_DIRECTIVE_OPTION
}

pub(crate) fn emit_directive_close(
    builder: &mut GreenNodeBuilder<'static>,
    line: &str,
    fence_char: u8,
    container_indent: &str,
) {
    let (content, newline) = strip_newline(line);

    builder.start_node(SyntaxKind::MYST_DIRECTIVE_CLOSE.into());
    if !container_indent.is_empty() {
        builder.token(SyntaxKind::LINE_PREFIX.into(), container_indent);
    }

    let lead_ws = content.bytes().take(3).take_while(|&b| b == b' ').count();
    if lead_ws > 0 {
        builder.token(SyntaxKind::WHITESPACE.into(), &content[..lead_ws]);
    }
    let after = &content[lead_ws..];
    let fence_len = after.bytes().take_while(|&b| b == fence_char).count();
    builder.token(SyntaxKind::MYST_DIRECTIVE_FENCE.into(), &after[..fence_len]);
    let trail = &after[fence_len..];
    if !trail.is_empty() {
        builder.token(SyntaxKind::WHITESPACE.into(), trail);
    }
    if !newline.is_empty() {
        builder.token(SyntaxKind::NEWLINE.into(), newline);
    }

    builder.finish_node(); // MYST_DIRECTIVE_CLOSE
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ext_backtick() -> Extensions {
        Extensions {
            myst_directives: true,
            ..Extensions::for_flavor(crate::options::Flavor::Myst)
        }
    }

    fn ext_colon() -> Extensions {
        Extensions {
            myst_directives: true,
            myst_colon_fence: true,
            ..Extensions::for_flavor(crate::options::Flavor::Myst)
        }
    }

    #[test]
    fn basic_backtick_directive() {
        let d = try_parse_directive_open("```{note}\n", &ext_backtick()).unwrap();
        assert_eq!(d.fence_char, b'`');
        assert_eq!(d.fence_count, 3);
        assert_eq!(d.indent_len, 0);
        assert_eq!(d.name_len, "{note}".len());
    }

    #[test]
    fn verbatim_directive_names() {
        for name in ["code", "code-block", "code-cell", "math"] {
            let line = format!("```{{{name}}}\n");
            let d = try_parse_directive_open(&line, &ext_backtick()).unwrap();
            assert!(d.is_verbatim, "{name} should have a verbatim body");
        }
        let d = try_parse_directive_open("```{code-block} python\n", &ext_backtick()).unwrap();
        assert!(d.is_verbatim);
    }

    #[test]
    fn toctree_body_is_verbatim() {
        let d = try_parse_directive_open("```{toctree}\n", &ext_backtick()).unwrap();
        assert!(d.is_verbatim, "toctree body is a line-oriented entry list");
    }

    #[test]
    fn prose_directive_names_are_not_verbatim() {
        for name in ["note", "figure", "warning", "admonition"] {
            let line = format!("```{{{name}}}\n");
            let d = try_parse_directive_open(&line, &ext_backtick()).unwrap();
            assert!(!d.is_verbatim, "{name} body is markdown, not verbatim");
        }
    }

    #[test]
    fn unknown_and_non_markdown_directives_are_verbatim() {
        for name in [
            "custom-directive",
            "domain:custom",
            "raw",
            "csv-table",
            "parsed-literal",
        ] {
            let line = format!("```{{{name}}}\n");
            let d = try_parse_directive_open(&line, &ext_backtick()).unwrap();
            assert!(d.is_verbatim, "{name} body must be preserved");
        }
    }

    #[test]
    fn domain_qualified_name() {
        let d = try_parse_directive_open("````{py:function}\n", &ext_backtick()).unwrap();
        assert_eq!(d.fence_count, 4);
        assert_eq!(d.name_len, "{py:function}".len());
    }

    #[test]
    fn plain_code_fence_is_not_a_directive() {
        assert!(try_parse_directive_open("```python\n", &ext_backtick()).is_none());
        assert!(try_parse_directive_open("```\n", &ext_backtick()).is_none());
        assert!(try_parse_directive_open("```{=html}\n", &ext_backtick()).is_none());
        assert!(try_parse_directive_open("```{}\n", &ext_backtick()).is_none());
    }

    #[test]
    fn colon_fence_gated_on_extension() {
        assert!(try_parse_directive_open(":::{note}\n", &ext_backtick()).is_none());
        let d = try_parse_directive_open(":::{note}\n", &ext_colon()).unwrap();
        assert_eq!(d.fence_char, b':');
        assert_eq!(d.fence_count, 3);
    }

    #[test]
    fn gated_on_directives_extension() {
        let off = Extensions::for_flavor(crate::options::Flavor::CommonMark);
        assert!(try_parse_directive_open("```{note}\n", &off).is_none());
    }

    #[test]
    fn indented_four_spaces_is_not_a_directive() {
        assert!(try_parse_directive_open("    ```{note}\n", &ext_backtick()).is_none());
        let d = try_parse_directive_open("   ```{note}\n", &ext_backtick()).unwrap();
        assert_eq!(d.indent_len, 3);
    }

    #[test]
    fn basic_option() {
        let o = try_parse_directive_option(":alt: An image\n").unwrap();
        assert_eq!(o.indent_len, 0);
        assert_eq!(o.name_len, "alt".len());
    }

    #[test]
    fn valueless_option() {
        let o = try_parse_directive_option(":nofigs:\n").unwrap();
        assert_eq!(o.name_len, "nofigs".len());
    }

    #[test]
    fn hyphenated_option_key() {
        let o = try_parse_directive_option(":number-lines: 1\n").unwrap();
        assert_eq!(o.name_len, "number-lines".len());
    }

    #[test]
    fn indented_option() {
        let o = try_parse_directive_option("  :width: 200px\n").unwrap();
        assert_eq!(o.indent_len, 2);
        assert_eq!(o.name_len, "width".len());
        assert!(try_parse_directive_option("    :width: 200px\n").is_none());
    }

    #[test]
    fn not_an_option_no_closing_colon() {
        assert!(try_parse_directive_option(":not an option just text\n").is_none());
        assert!(try_parse_directive_option("def five(): return 5\n").is_none());
    }

    #[test]
    fn colon_fence_is_not_option() {
        assert!(try_parse_directive_option(":::\n").is_none());
        assert!(try_parse_directive_option(":::{note}\n").is_none());
    }

    #[test]
    fn closing_fence_matches_char_and_count() {
        assert!(is_directive_closing_fence("```\n", b'`', 3));
        assert!(is_directive_closing_fence("````\n", b'`', 3));
        assert!(is_directive_closing_fence("   ```  \n", b'`', 3));
        assert!(!is_directive_closing_fence("```\n", b'`', 4));
        assert!(!is_directive_closing_fence("```python\n", b'`', 3));
        assert!(!is_directive_closing_fence(":::\n", b'`', 3));
        assert!(is_directive_closing_fence(":::\n", b':', 3));
    }
}
