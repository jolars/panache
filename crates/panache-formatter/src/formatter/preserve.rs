//! Line emission for `wrap = preserve`.
//!
//! Preserve mode emits source tokens to keep authored line breaks intact,
//! while normalizing emphasis markers and hard breaks and removing trailing
//! prose whitespace. Verbatim content retains its original bytes.

use super::FormatContext;
use crate::config::Dialect;
use crate::syntax::{
    BlockQuote, CodeBlock, CodeSpan, LinkDestUrl, ListItem, SyntaxKind, SyntaxNode, SyntaxToken,
    text_without_line_prefixes,
};
use rowan::NodeOrToken;
use rowan::ast::AstNode;

/// Split a block into the lines `wrap = preserve` should emit, with trailing
/// whitespace removed and emphasis markers and hard breaks normalized.
///
/// Only `NEWLINE` and `HARD_LINE_BREAK` tokens end a line. Newlines inside
/// verbatim constructs never reach us as either kind -- a code span keeps its
/// whole body in one `INLINE_CODE_CONTENT` token, math uses `MATH_NEWLINE`, and
/// inline HTML uses `WHITESPACE` -- so their bytes are copied untouched and
/// this stays a prose-only trim. When callers rebuild container prefixes,
/// every physical literal line is exposed without trimming its contents.
///
/// A trailing run that genuinely *is* a hard break becomes `\` when
/// `escaped_line_breaks` is on, matching what the inline formatter emits for
/// every other wrap mode. Otherwise the original whitespace run is kept, since
/// it is the only thing carrying the break.
///
/// Container `LINE_PREFIX` tokens are kept, since most callers emit the
/// block's own source indentation. Callers that rebuild the prefix themselves
/// want [`preserve_lines_unprefixed`] instead.
pub(super) fn preserve_lines(node: &SyntaxNode, config: &FormatContext) -> Vec<String> {
    lines_with_prefix(node, config, LinePrefix::Keep, false)
}

/// Normalize prose punctuation while preserving executable source bytes.
pub(super) fn preserve_lines_normalized(node: &SyntaxNode, config: &FormatContext) -> Vec<String> {
    lines_with_prefix(node, config, LinePrefix::Keep, true)
}

/// Like [`preserve_lines`], but drops container prefixes and leading prose
/// padding. Callers rebuild that spacing, while literal tokens retain their
/// leading whitespace.
pub(super) fn preserve_lines_unprefixed(node: &SyntaxNode, config: &FormatContext) -> Vec<String> {
    lines_with_prefix(node, config, LinePrefix::Drop, false)
}

/// Return source prefixes on lazy physical lines inside code spans, indexed by
/// their line within the paragraph. Adding a missing marker makes CommonMark
/// discard indentation it otherwise includes in the code span.
pub(super) fn lazy_code_quote_prefixes(node: &SyntaxNode, depth: usize) -> Vec<(usize, String)> {
    code_span_continuations(node)
        .into_iter()
        .filter(|continuation| continuation.quote_depth() < depth)
        .map(|continuation| (continuation.line, continuation.prefix))
        .collect()
}

struct CodeSpanContinuation {
    line: usize,
    prefix: String,
    starts_with_padding: bool,
}

impl CodeSpanContinuation {
    fn quote_depth(&self) -> usize {
        self.prefix.bytes().filter(|&byte| byte == b'>').count()
    }
}

fn code_span_continuations(node: &SyntaxNode) -> Vec<CodeSpanContinuation> {
    let mut prefixes = Vec::new();
    let mut line = 0;
    let mut source_prefix = String::new();
    let mut in_code_continuation = false;
    for token in node
        .descendants_with_tokens()
        .filter_map(NodeOrToken::into_token)
    {
        if token.kind() == SyntaxKind::LINE_PREFIX {
            if in_code_continuation {
                source_prefix.push_str(token.text());
            }
            continue;
        }
        for part in token.text().split_inclusive('\n') {
            if in_code_continuation {
                prefixes.push(CodeSpanContinuation {
                    line,
                    prefix: std::mem::take(&mut source_prefix),
                    starts_with_padding: part.starts_with([' ', '\t']),
                });
            }
            let ends_line = part.ends_with('\n');
            in_code_continuation = ends_line && token.kind() == SyntaxKind::INLINE_CODE_CONTENT;
            line += usize::from(ends_line);
        }
    }
    prefixes
}

/// A list can change the source columns of its descendants. Copy the enclosing
/// layout when those columns determine the literal whitespace of quoted code.
pub(super) fn has_indented_quoted_code_in_list(node: &SyntaxNode) -> bool {
    node.descendants().filter_map(CodeSpan::cast).any(|code| {
        let span = code.syntax();
        let quote_depth = span
            .ancestors()
            .filter(|ancestor| BlockQuote::can_cast(ancestor.kind()))
            .count();
        if quote_depth == 0
            || !span
                .ancestors()
                .any(|ancestor| ListItem::can_cast(ancestor.kind()))
        {
            return false;
        }
        let ends_in_list = span
            .ancestors()
            .find(|ancestor| {
                BlockQuote::can_cast(ancestor.kind()) || ListItem::can_cast(ancestor.kind())
            })
            .is_some_and(|ancestor| ListItem::can_cast(ancestor.kind()));
        code_span_continuations(span).iter().any(|continuation| {
            let missing_quote = continuation.quote_depth() < quote_depth;
            (missing_quote && !continuation.prefix.is_empty())
                || (continuation.starts_with_padding && (missing_quote || ends_in_list))
                || continuation.prefix.contains('\t')
        })
    })
}

/// Containers rebuild their own prefixes while literal content keeps its
/// internal whitespace and prose receives the configured punctuation style.
pub(super) fn preserve_lines_unprefixed_normalized(
    node: &SyntaxNode,
    config: &FormatContext,
) -> Vec<String> {
    lines_with_prefix(node, config, LinePrefix::Drop, true)
}

#[derive(Clone, Copy, PartialEq)]
enum LinePrefix {
    Keep,
    Drop,
}

fn lines_with_prefix(
    node: &SyntaxNode,
    config: &FormatContext,
    prefix: LinePrefix,
    smart: bool,
) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    collect(node, config, prefix, smart, &mut lines, &mut current);

    if !current.is_empty() {
        lines.push(trim_padding(&current, node.last_token()));
    }
    lines
}

fn collect(
    node: &SyntaxNode,
    config: &FormatContext,
    prefix: LinePrefix,
    smart: bool,
    lines: &mut Vec<String>,
    current: &mut String,
) {
    let normalize_emphasis = can_normalize_emphasis_markers(node);
    for item in node.children_with_tokens() {
        match item {
            NodeOrToken::Node(child) => {
                if LinkDestUrl::can_cast(child.kind())
                    || super::inline::has_implicit_reference_label(&child)
                {
                    let text = if prefix == LinePrefix::Drop {
                        text_without_line_prefixes(&child)
                    } else {
                        child.text().to_string()
                    };
                    append_verbatim_lines(&text, lines, current);
                    continue;
                }
                // `smart_token_text` only converts prose tokens, so code/raw/etc. pass through untouched.
                collect(&child, config, prefix, smart, lines, current)
            }
            NodeOrToken::Token(token) => match token.kind() {
                SyntaxKind::LINE_PREFIX if prefix == LinePrefix::Drop => {}
                SyntaxKind::EMPHASIS_MARKER if normalize_emphasis => current.push('*'),
                SyntaxKind::STRONG_MARKER if normalize_emphasis => current.push_str("**"),
                SyntaxKind::NEWLINE => {
                    lines.push(trim_padding(current, token.prev_token()));
                    current.clear();
                }
                SyntaxKind::HARD_LINE_BREAK => {
                    current.push_str(crate::utils::formatted_hard_break_marker(
                        &token,
                        config.formatter_extensions.escaped_line_breaks,
                    ));
                    lines.push(std::mem::take(current));
                }
                SyntaxKind::INLINE_EXEC_CONTENT | SyntaxKind::HUGO_SHORTCODE_TEXT => {
                    append_verbatim_lines(token.text(), lines, current);
                }
                _ => {
                    let source = if smart {
                        super::smart::smart_token_text(&token, config)
                    } else {
                        std::borrow::Cow::Borrowed(token.text())
                    };
                    let source = if token.kind() == SyntaxKind::TEXT {
                        super::paragraphs::escape_prose_block_marker(&token, source, config)
                    } else {
                        source
                    };
                    let mut text = if prefix == LinePrefix::Drop
                        && current.is_empty()
                        && matches!(token.kind(), SyntaxKind::TEXT | SyntaxKind::WHITESPACE)
                        && !(config.dialect() == Dialect::Pandoc
                            && !lines.is_empty()
                            && retains_inline_fence_padding(&token))
                    {
                        source.trim_start()
                    } else {
                        &source
                    };
                    let marker = text.trim_matches([' ', '\t']);
                    if config.dialect() == Dialect::Pandoc
                        && token.kind() == SyntaxKind::TEXT
                        && current.trim().is_empty()
                        && is_bare_fence_before_indented_code(node, &token, marker)
                    {
                        // The emitted fence could close this literal opener.
                        current.push_str(&text[..text.len() - text.trim_start().len()]);
                        current.push_str(&"\\`".repeat(marker.len()));
                        continue;
                    }
                    if prefix == LinePrefix::Drop {
                        if current.is_empty()
                            && !lines.is_empty()
                            && token.kind() == SyntaxKind::TEXT
                            && config.dialect() == Dialect::CommonMark
                            && let Some(offset) = list_marker_escape_offset(&token, text)
                        {
                            // Rebuilding the container can expose a list marker in prose.
                            current.push_str(&text[..offset]);
                            current.push('\\');
                            text = &text[offset..];
                        }
                        append_verbatim_lines(text, lines, current);
                    } else {
                        current.push_str(text);
                    }
                }
            },
        }
    }
}

fn retains_inline_fence_padding(token: &SyntaxToken) -> bool {
    // At the content margin, a multiline backtick span can open a block.
    token
        .text()
        .bytes()
        .all(|byte| matches!(byte, b' ' | b'\t'))
        && token
            .next_sibling_or_token()
            .and_then(NodeOrToken::into_node)
            .and_then(CodeSpan::cast)
            .is_some_and(|span| {
                span.marker().is_some_and(|marker| marker.len() >= 3)
                    && span.content().contains('\n')
            })
}

fn is_bare_fence_before_indented_code(
    node: &SyntaxNode,
    token: &SyntaxToken,
    marker: &str,
) -> bool {
    marker.starts_with("```")
        && marker.bytes().all(|byte| byte == b'`')
        && matches!(node.kind(), SyntaxKind::PARAGRAPH | SyntaxKind::PLAIN)
        && token
            .next_token()
            .is_none_or(|next| next.kind() == SyntaxKind::NEWLINE)
        && std::iter::successors(node.next_sibling(), SyntaxNode::next_sibling)
            .find(|next| !matches!(next.kind(), SyntaxKind::BLANK_LINE | SyntaxKind::HTML_BLOCK))
            .and_then(CodeBlock::cast)
            .is_some_and(|code| code.opening_fence().is_none())
}

fn list_marker_escape_offset(token: &SyntaxToken, text: &str) -> Option<usize> {
    let (marker, rest) = text.split_once([' ', '\t'])?;
    let starts_ordered_list = marker
        .strip_suffix(['.', ')'])
        .is_some_and(|number| number.len() <= 9 && number.trim_start_matches('0') == "1");
    if !matches!(marker, "-" | "+" | "*") && !starts_ordered_list {
        return None;
    }

    // An empty item cannot interrupt the paragraph. Its text can start in a
    // separate token, for example when it begins with emphasis or a link.
    let has_content = !rest.trim_matches([' ', '\t']).is_empty()
        || std::iter::successors(token.next_token(), SyntaxToken::next_token)
            .find(|next| next.kind() != SyntaxKind::WHITESPACE)
            .is_some_and(|next| {
                !matches!(
                    next.kind(),
                    SyntaxKind::NEWLINE | SyntaxKind::HARD_LINE_BREAK | SyntaxKind::BLANK_LINE
                )
            });
    has_content.then_some(marker.len() - 1)
}

fn append_verbatim_lines(text: &str, lines: &mut Vec<String>, current: &mut String) {
    for part in text.split_inclusive('\n') {
        if let Some(line) = part.strip_suffix('\n') {
            current.push_str(line);
            lines.push(std::mem::take(current));
        } else {
            current.push_str(part);
        }
    }
}

pub(super) fn can_normalize_emphasis_markers(node: &SyntaxNode) -> bool {
    // Merging delimiter runs can change which characters receive emphasis.
    // Keep mixed delimiters where adjacent emphasis or literal stars would
    // make replacing underscores ambiguous.
    node.children_with_tokens()
        .filter_map(|item| item.into_token())
        .all(|token| match token.kind() {
            SyntaxKind::TEXT => !token.text().contains('*'),
            SyntaxKind::EMPHASIS_MARKER | SyntaxKind::STRONG_MARKER => {
                let adjacent_marker =
                    |neighbor: &crate::syntax::SyntaxToken| neighbor.kind() == token.kind();
                let ambiguous_before = token.prev_token().is_some_and(|previous| {
                    adjacent_marker(&previous)
                        || (previous.kind() == SyntaxKind::TEXT && previous.text().ends_with('*'))
                });
                let ambiguous_after = token.next_token().is_some_and(|next| {
                    adjacent_marker(&next)
                        || (next.kind() == SyntaxKind::TEXT && next.text().starts_with('*'))
                });
                !ambiguous_before && !ambiguous_after
            }
            _ => true,
        })
}

fn trim_padding(line: &str, mut previous: Option<SyntaxToken>) -> String {
    let trimmed = line.trim_end_matches([' ', '\t']);
    if trimmed.len() < line.len() {
        while let Some(token) = previous {
            // The space in a backslash escape carries content. Removing it
            // would leave a backslash that escapes the newline instead.
            if token.kind() == SyntaxKind::NONBREAKING_SPACE {
                return line[..trimmed.len() + 1].to_owned();
            }
            if !token
                .text()
                .bytes()
                .all(|byte| matches!(byte, b' ' | b'\t'))
            {
                break;
            }
            previous = token.prev_token();
        }
    }
    trimmed.to_owned()
}
