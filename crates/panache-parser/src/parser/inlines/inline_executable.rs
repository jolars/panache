use super::code_spans::CodeSpanMatch;
use super::sink::InlineSink;
use crate::parser::utils::helpers::backtick_run;
use crate::syntax::SyntaxKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InlineExecutableVariant {
    RMarkdown,
    Quarto,
}

pub(crate) struct InlineExecutableMatch<'a> {
    pub(crate) total_len: usize,
    pub(crate) backtick_count: usize,
    pub(crate) prefix: &'a str,
    pub(crate) spacing_after_marker: &'a str,
    pub(crate) code: &'a str,
    pub(crate) variant: InlineExecutableVariant,
}

pub(super) fn try_parse_inline_executable(
    text: &str,
    span: CodeSpanMatch,
    allow_rmarkdown: bool,
    allow_quarto: bool,
) -> Option<InlineExecutableMatch<'_>> {
    if span.delimiter_len != 1 || span.close_end != span.len {
        return None;
    }

    let remaining = &text[span.len..];
    let line_len = remaining.find('\n').unwrap_or(remaining.len());
    let tail = &remaining[..line_len];
    if !tail.ends_with("``") {
        return None;
    }

    parse_tail(tail, allow_rmarkdown, allow_quarto).map(|(spacing_after_marker, code, variant)| {
        InlineExecutableMatch {
            total_len: span.len + line_len,
            backtick_count: span.delimiter_len,
            prefix: span.content(text),
            spacing_after_marker,
            code,
            variant,
        }
    })
}

fn parse_tail(
    tail: &str,
    allow_rmarkdown: bool,
    allow_quarto: bool,
) -> Option<(&str, &str, InlineExecutableVariant)> {
    if allow_rmarkdown && tail.starts_with('r') {
        return parse_marker_and_code(tail, "r", InlineExecutableVariant::RMarkdown);
    }
    if allow_quarto && tail.starts_with("{r}") {
        return parse_marker_and_code(tail, "{r}", InlineExecutableVariant::Quarto);
    }
    None
}

fn parse_marker_and_code<'a>(
    tail: &'a str,
    marker: &'a str,
    variant: InlineExecutableVariant,
) -> Option<(&'a str, &'a str, InlineExecutableVariant)> {
    let suffix = &tail[marker.len()..];
    let spacing_len = suffix
        .chars()
        .take_while(|ch| ch.is_whitespace())
        .map(char::len_utf8)
        .sum::<usize>();
    if spacing_len == 0 {
        return None;
    }
    let spacing_after_marker = &suffix[..spacing_len];
    let code = suffix[spacing_len..].strip_suffix("``")?;
    if code.trim().is_empty() {
        return None;
    }
    Some((spacing_after_marker, code, variant))
}

pub(crate) fn emit_inline_executable(builder: &mut impl InlineSink, m: &InlineExecutableMatch<'_>) {
    builder.start_node(SyntaxKind::INLINE_EXEC.into());
    builder.token(
        SyntaxKind::INLINE_EXEC_MARKER.into(),
        &backtick_run(m.backtick_count),
    );
    if !m.prefix.is_empty() {
        builder.token(SyntaxKind::TEXT.into(), m.prefix);
    }
    let lang = match m.variant {
        InlineExecutableVariant::RMarkdown => "r",
        InlineExecutableVariant::Quarto => "{r}",
    };
    builder.token(SyntaxKind::INLINE_EXEC_LANG.into(), lang);
    builder.token(SyntaxKind::WHITESPACE.into(), m.spacing_after_marker);
    builder.token(SyntaxKind::INLINE_EXEC_CONTENT.into(), m.code);
    builder.token(
        SyntaxKind::INLINE_EXEC_MARKER.into(),
        &backtick_run(m.backtick_count),
    );
    builder.finish_node();
}

pub(crate) fn emit_execution_tokens(
    builder: &mut impl InlineSink,
    marker: &str,
    spacing: &str,
    code: &str,
) {
    builder.token(SyntaxKind::INLINE_EXEC_MARKER.into(), "`");
    builder.token(SyntaxKind::INLINE_EXEC_LANG.into(), marker);
    builder.token(SyntaxKind::WHITESPACE.into(), spacing);
    builder.token(SyntaxKind::INLINE_EXEC_CONTENT.into(), code);
    builder.token(SyntaxKind::INLINE_EXEC_MARKER.into(), "`");
}

/// An executable span is one opaque TeX atom, including both backticks.
pub(crate) struct MathExecutionSpan<'a> {
    marker: &'a str,
    spacing: &'a str,
    code: &'a str,
}

impl MathExecutionSpan<'_> {
    pub(crate) fn len(&self) -> usize {
        self.marker.len() + self.spacing.len() + self.code.len() + 2
    }

    pub(crate) fn emit(&self, builder: &mut impl InlineSink) {
        emit_execution_tokens(builder, self.marker, self.spacing, self.code);
    }
}

pub(crate) fn math_execution_span<'a>(
    text: &'a str,
    pos: usize,
    extensions: Option<&crate::Extensions>,
) -> Option<MathExecutionSpan<'a>> {
    let extensions = extensions?;
    let rest = text[pos..].strip_prefix('`')?;
    if text[..pos].ends_with('`') || !rest.starts_with(['r', '{']) {
        return None;
    }
    // A missing closer must not consume a later paragraph or a TeX comment line.
    let end = rest.find(['`', '\n', '\r'])?;
    if !rest[end..].starts_with('`') || rest[end..].starts_with("``") {
        return None;
    }
    let (marker, spacing, code) = crate::syntax::inline_execution_parts(&rest[..end], extensions)?;
    Some(MathExecutionSpan {
        marker,
        spacing,
        code,
    })
}
