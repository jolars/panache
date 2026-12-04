use crate::parser::{
    inlines::svelte::{SvelteKind, emit_svelte_template, try_parse_svelte_template},
    utils::helpers::strip_newline,
};
use rowan::GreenNodeBuilder;

pub(crate) struct SvelteBlockInfo {
    /// Leading-space count (≤3) before the opening `{`.
    indent_len: usize,
    /// Byte length of the balanced `{...}` span.
    span_len: usize,
    /// Span category (block logic / tag / expression).
    kind: SvelteKind,
    /// Verbatim content between the outer braces.
    content: String,
}

impl SvelteBlockInfo {
    pub(crate) fn prepare(line: &str) -> Option<Self> {
        let (content, _) = strip_newline(line);

        let indent_len = content.bytes().take_while(|&b| b == b' ').count();
        if indent_len > 3 {
            return None;
        }
        let rest = &content[indent_len..];

        let (span_len, kind, span_content) = try_parse_svelte_template(rest)?;

        if !rest[span_len..].trim().is_empty() {
            return None;
        }

        Some(SvelteBlockInfo {
            indent_len,
            span_len,
            kind,
            content: span_content,
        })
    }

    pub(crate) fn emit(&self, builder: &mut GreenNodeBuilder<'static>, line: &str) {
        use crate::syntax::SyntaxKind;

        let (content, newline) = strip_newline(line);
        builder.start_node(SyntaxKind::SVELTE_BLOCK.into());
        if self.indent_len > 0 {
            builder.token(SyntaxKind::WHITESPACE.into(), &content[..self.indent_len]);
        }
        emit_svelte_template(builder, self.kind, &self.content);
        let trailing = &content[self.indent_len + self.span_len..];
        if !trailing.is_empty() {
            builder.token(SyntaxKind::WHITESPACE.into(), trailing);
        }
        if !newline.is_empty() {
            builder.token(SyntaxKind::NEWLINE.into(), newline);
        }
        builder.finish_node(); // SVELTE_BLOCK
    }
}
