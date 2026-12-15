use super::FormatContext;
use super::paragraphs::is_literal_setext_underline;
use super::shortcodes::break_borders_include;
use super::utils::MARKDOWN_WHITESPACE;
use crate::config::{Config, Dialect, WrapMode};
use crate::formatter::sentence_wrap::{
    ResolvedProfile, SentenceBoundaryClass, SentenceLanguage, SentenceProfileCache,
    SentenceSegment, is_sentence_boundary_segment,
};
use crate::formatter::smart::smart_token_text;
use crate::syntax::{
    ExampleListMarker, ImageAlt, LatexCommand, LinkDest, LinkRef, LinkText, ListItem, Paragraph,
    Plain, SyntaxKind, SyntaxNode, SyntaxToken, UnresolvedReference, text_without_line_prefixes,
};
use panache_parser::parser::blocks::horizontal_rules::try_parse_horizontal_rule;
use panache_parser::parser::inlines::subscript::try_parse_subscript;
use rowan::ast::AstNode;
use rowan::{Direction, NodeOrToken};
use std::borrow::Cow;
use std::fmt::Write;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

struct EscapeOptions {
    // Neighboring text tokens can make a boundary underscore intraword.
    prev_is_text: bool,
    next_is_text: bool,
    escape_underscores: bool,
    // An escaped bracket pair can reparse as display math.
    escape_square_brackets: bool,
    // Escape pipes when the flavor uses them in tables or line blocks.
    escape_pipes: bool,
    escape_tildes: bool,
}

/// Escape special characters in text to prevent ambiguous parsing.
fn escape_special_chars(text: &str, options: EscapeOptions) -> String {
    let mut result = String::with_capacity(text.len() * 2);
    let is_single_underscore = text == "_";
    let mut chars = text.char_indices().peekable();

    while let Some((byte_idx, ch)) = chars.next() {
        match ch {
            '*' => {
                result.push('\\');
                result.push(ch);
            }
            '_' => {
                let at_start = byte_idx == 0;
                let at_end = chars.peek().is_none();

                if is_single_underscore {
                    result.push('\\');
                    result.push(ch);
                    continue;
                }

                let intraword_start =
                    at_start && options.prev_is_text && !matches!(chars.peek(), Some((_, '_')));
                let intraword_end = at_end && options.next_is_text;
                let intraword_mid = !at_start
                    && !at_end
                    && text[..byte_idx]
                        .chars()
                        .next_back()
                        .is_some_and(|c| c.is_alphanumeric())
                    && chars.peek().is_some_and(|(_, c)| c.is_alphanumeric());

                let is_intraword = intraword_start || intraword_end || intraword_mid;

                if options.escape_underscores && !is_intraword {
                    result.push('\\');
                }
                result.push(ch);
            }
            '[' | ']' => {
                if options.escape_square_brackets {
                    result.push('\\');
                }
                result.push(ch);
            }
            '|' if !options.escape_pipes => {
                result.push(ch);
            }
            '~' if !options.escape_tildes => {
                result.push(ch);
            }
            '|' | '~' | '`' => {
                result.push('\\');
                result.push(ch);
            }
            '\\' => {
                result.push(ch);
            }
            _ => {
                result.push(ch);
            }
        }
    }

    result
}

fn expand_tabs_with_width<'a>(text: &'a str, tab_width: usize) -> Cow<'a, str> {
    expand_tabs_from_column(text, tab_width, 0)
}

pub(super) fn expand_tabs_from_column(
    text: &str,
    tab_width: usize,
    mut col: usize,
) -> Cow<'_, str> {
    if !text.contains('\t') {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\t' => {
                let spaces = tab_width - (col % tab_width);
                out.push_str(&" ".repeat(spaces));
                col += spaces;
            }
            '\n' => {
                out.push('\n');
                col = 0;
            }
            _ => {
                out.push(ch);
                col += 1;
            }
        }
    }
    Cow::Owned(out)
}

/// Map tab-expanded character columns back to the source's UTF-8 boundaries.
pub(super) fn byte_index_at_column(
    text: &str,
    target: usize,
    tab_width: usize,
    start_column: usize,
) -> usize {
    let mut column = 0;
    for (offset, ch) in text.char_indices() {
        if column >= target {
            return offset;
        }
        column += if ch == '\t' {
            tab_width - ((start_column + column) % tab_width)
        } else {
            1
        };
    }
    text.len()
}

pub(super) fn append_normalized_link_dest(node: &SyntaxNode, out: &mut String) {
    let dest = LinkDest::cast(node.clone()).expect("link destination");
    // Significant text outside the URL and title can be part of a Quarto
    // shortcode. Its quoted arguments are not safe to normalize as a title.
    if dest
        .syntax()
        .children_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .any(|token| {
            token.kind() != SyntaxKind::LINE_PREFIX
                && token.text().chars().any(|ch| !ch.is_ascii_whitespace())
        })
    {
        out.push_str(&text_without_line_prefixes(dest.syntax()));
        return;
    }

    // Whitespace inside a shortcode belongs to the URL, not the title gap.
    // Containers rebuild the structural prefixes outside that payload.
    if let Some(url) = dest.url_node() {
        out.push_str(&text_without_line_prefixes(url.syntax()));
    }
    if let Some(title) = dest.title_node() {
        let title = text_without_line_prefixes(title.syntax());
        let title = super::inline::collapse_internal_newlines(&title);
        out.push(' ');
        if let Some(inner) = title
            .strip_prefix('\'')
            .and_then(|title| title.strip_suffix('\''))
            && !inner.contains('"')
        {
            out.push('"');
            out.push_str(inner);
            out.push('"');
        } else {
            out.push_str(&title);
        }
    }
}

fn is_initialism_with_periods(word: &str) -> bool {
    if !word.ends_with('.') {
        return false;
    }
    let parts: Vec<&str> = word.split('.').collect();
    if parts.len() < 3 || !parts.last().is_some_and(|part| part.is_empty()) {
        return false;
    }
    parts[..parts.len() - 1]
        .iter()
        .all(|part| part.len() == 1 && part.chars().all(|c| c.is_ascii_uppercase()))
}

fn is_year_like(word: &str) -> bool {
    word.len() == 4 && word.chars().all(|c| c.is_ascii_digit())
}

fn normalize_inline_for_sentence<'a>(text: &'a str) -> Cow<'a, str> {
    if text.contains('\n') {
        Cow::Owned(text.replace('\n', " "))
    } else {
        Cow::Borrowed(text)
    }
}

fn should_merge_initialism_year(left: &str, left_ws_after: bool, right: &str) -> bool {
    left_ws_after && is_initialism_with_periods(left) && is_year_like(right)
}

#[derive(Clone, Copy)]
pub(super) enum NodeWrapMode {
    Reflow,
    Sentence,
}

#[derive(Clone, Copy)]
pub(super) enum WrapStrategy {
    ParagraphReflow,
    ParagraphSentence,
    ParagraphSemantic,
    ListReflow,
    ListSentence,
    ListSemantic,
}

#[derive(Clone, Copy, Default)]
struct LineStartPolicy {
    avoid_unsafe_line_start: bool,
    avoid_example_list_line_start: bool,
    example_list_resets: bool,
    avoid_blockquote_line_start: bool,
    avoid_definition_marker_line_start: bool,
    /// Avoid starting a wrapped line with an ATX heading (`#`) or setext/thematic
    /// (`---`/`===`) marker. Set by every mode: a `=`/`-` run pushed to its own
    /// line promotes the paragraph into a setext heading in every flavor.
    avoid_heading_line_start: bool,
    /// Avoid manufacturing a tilde code fence that interrupts a paragraph.
    avoid_tilde_fence_line_start: bool,
    avoid_hugo_shortcode_line_start: bool,
    avoid_vitepress_fence_line_start: bool,
    keep_east_asian_space: bool,
    escape_fancy_list_line_start: bool,
}

#[derive(Clone, Copy)]
pub(super) struct NodeWrapOptions<'a> {
    pub widths: &'a [usize],
    pub mode: NodeWrapMode,
    pub atomic_links_root: bool,
    line_start: LineStartPolicy,
    /// Force a line break at every existing soft break (`NEWLINE`) in addition
    /// to the breaks `mode` produces. Set by the `Semantic` wrap mode, which
    /// layers sembr break-preservation on top of the sentence-break path.
    pub preserve_newlines: bool,
}

impl<'a> NodeWrapOptions<'a> {
    pub(super) fn reflow(widths: &'a [usize]) -> Self {
        Self {
            widths,
            mode: NodeWrapMode::Reflow,
            atomic_links_root: false,
            line_start: LineStartPolicy {
                avoid_heading_line_start: true,
                ..LineStartPolicy::default()
            },
            preserve_newlines: false,
        }
    }

    pub(super) fn sentence(widths: &'a [usize]) -> Self {
        Self {
            widths,
            mode: NodeWrapMode::Sentence,
            atomic_links_root: true,
            line_start: LineStartPolicy {
                avoid_unsafe_line_start: true,
                avoid_blockquote_line_start: true,
                avoid_heading_line_start: true,
                ..LineStartPolicy::default()
            },
            preserve_newlines: false,
        }
    }
}

impl WrapStrategy {
    fn options<'a>(self, config: &Config, widths: &'a [usize]) -> NodeWrapOptions<'a> {
        let avoid_unsafe_in_paragraph_reflow =
            config.parser_extensions.lists_without_preceding_blankline
                || config.dialect() == Dialect::CommonMark;
        let avoid_blockquote_start = !config.parser_extensions.blank_before_blockquote;
        let mut options = match self {
            Self::ParagraphReflow | Self::ListReflow => {
                let mut options = NodeWrapOptions::reflow(widths);
                options.line_start.avoid_unsafe_line_start =
                    matches!(self, Self::ListReflow) || avoid_unsafe_in_paragraph_reflow;
                options.line_start.avoid_blockquote_line_start = avoid_blockquote_start;
                options
            }
            Self::ParagraphSentence
            | Self::ListSentence
            | Self::ParagraphSemantic
            | Self::ListSemantic => {
                let widths = if config
                    .wrap
                    .as_ref()
                    .is_some_and(WrapMode::wraps_sentences_to_width)
                {
                    widths
                } else {
                    &[]
                };
                let mut options = NodeWrapOptions::sentence(widths);
                options.preserve_newlines =
                    matches!(self, Self::ParagraphSemantic | Self::ListSemantic);
                options
            }
        };
        options.line_start.avoid_tilde_fence_line_start =
            config.dialect() == Dialect::CommonMark && config.parser_extensions.fenced_code_blocks;
        options.line_start.avoid_definition_marker_line_start =
            config.parser_extensions.definition_lists;
        options
    }
}

fn starts_html_block(piece: &str) -> bool {
    use panache_parser::parser::blocks::html_blocks::{
        is_html_block_tag_name, is_pandoc_block_tag_name,
    };

    let Some(tail) = piece.strip_prefix('<') else {
        return false;
    };
    if tail.starts_with(['!', '?']) {
        return true;
    }
    let tail = tail.strip_prefix('/').unwrap_or(tail);
    let name = tail
        .split(|c: char| c.is_ascii_whitespace() || matches!(c, '/' | '>'))
        .next()
        .unwrap_or("");
    is_html_block_tag_name(name)
        || is_pandoc_block_tag_name(name)
        || ["script", "style", "pre", "textarea"]
            .iter()
            .any(|tag| name.eq_ignore_ascii_case(tag))
}

fn is_unsafe_block_line_start_piece(piece: &str) -> bool {
    piece.starts_with('>')
}

fn is_example_list_marker_piece(piece: &str, allow_reset: bool) -> bool {
    (allow_reset || piece.trim_start_matches('(').starts_with('@'))
        && ExampleListMarker::parse(piece).is_some()
}

fn is_decimal_ordered_list_marker_piece(piece: &str) -> bool {
    let mut chars = piece.chars();
    let mut digit_count = 0usize;

    while let Some(ch) = chars.next() {
        if ch.is_ascii_digit() {
            digit_count += 1;
            continue;
        }

        if digit_count == 0 {
            return false;
        }

        if matches!(ch, '.' | ')') {
            return chars.next().is_none();
        }

        return false;
    }

    false
}

fn is_definition_marker_piece(piece: &str) -> bool {
    matches!(piece, ":" | "~")
}

fn is_tilde_fence_piece(piece: &str) -> bool {
    piece.bytes().take_while(|byte| *byte == b'~').count() >= 3
}

fn is_bullet_list_marker_piece(piece: &str) -> bool {
    matches!(piece, "+" | "-" | "*")
}

fn is_fancy_alpha_marker_piece(piece: &str) -> bool {
    let mut chars = piece.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    let Some(last) = chars.next_back() else {
        return false;
    };
    if chars.next().is_some() {
        return false;
    }
    first.is_ascii_alphabetic() && matches!(last, '.' | ')')
}

fn is_roman_numeral_text(text: &str) -> bool {
    !text.is_empty()
        && text.chars().all(|c| {
            matches!(
                c.to_ascii_uppercase(),
                'I' | 'V' | 'X' | 'L' | 'C' | 'D' | 'M'
            )
        })
}

fn is_fancy_roman_marker_piece(piece: &str) -> bool {
    let mut chars = piece.chars();
    let Some(last) = chars.next_back() else {
        return false;
    };
    if !matches!(last, '.' | ')') {
        return false;
    }
    let head = chars.as_str();
    !head.is_empty() && is_roman_numeral_text(head)
}

fn is_fancy_paren_decimal_marker_piece(piece: &str) -> bool {
    let Some(body) = piece
        .strip_prefix('(')
        .and_then(|rest| rest.strip_suffix(')'))
    else {
        return false;
    };
    !body.is_empty() && body.chars().all(|c| c.is_ascii_digit())
}

fn is_fancy_paren_alpha_or_roman_marker_piece(piece: &str) -> bool {
    let Some(body) = piece
        .strip_prefix('(')
        .and_then(|rest| rest.strip_suffix(')'))
    else {
        return false;
    };
    (body.len() == 1 && body.chars().all(|c| c.is_ascii_alphabetic()))
        || is_roman_numeral_text(body)
}

fn is_unsafe_list_line_start_piece(piece: &str) -> bool {
    is_decimal_ordered_list_marker_piece(piece)
        || is_fancy_alpha_marker_piece(piece)
        || is_fancy_roman_marker_piece(piece)
        || is_fancy_paren_decimal_marker_piece(piece)
        || is_fancy_paren_alpha_or_roman_marker_piece(piece)
        || is_bullet_list_marker_piece(piece)
}

fn escape_fancy_list_marker(piece: &str) -> Option<String> {
    let unescaped = match piece.rsplit_once('\\') {
        Some((head, punctuation @ ("." | ")"))) => Cow::Owned(format!("{head}{punctuation}")),
        _ => Cow::Borrowed(piece),
    };
    if !is_fancy_alpha_marker_piece(&unescaped)
        && !is_fancy_roman_marker_piece(&unescaped)
        && !is_fancy_paren_decimal_marker_piece(&unescaped)
        && !is_fancy_paren_alpha_or_roman_marker_piece(&unescaped)
    {
        return None;
    }
    if matches!(unescaped, Cow::Owned(_)) {
        return Some(piece.to_string());
    }
    let mut escaped = piece.to_string();
    escaped.insert(piece.len() - 1, '\\');
    Some(escaped)
}

fn is_atx_heading_marker_piece(piece: &str) -> bool {
    !piece.is_empty() && piece.len() <= 6 && piece.bytes().all(|b| b == b'#')
}

fn is_setext_or_thematic_marker_piece(piece: &str) -> bool {
    !piece.is_empty() && (piece.bytes().all(|b| b == b'=') || piece.bytes().all(|b| b == b'-'))
}

fn starts_prose_continuation(token: &SyntaxToken) -> bool {
    let previous = std::iter::successors(token.prev_token(), SyntaxToken::prev_token)
        .find(|t| !matches!(t.kind(), SyntaxKind::LINE_PREFIX | SyntaxKind::WHITESPACE))
        .filter(|t| matches!(t.kind(), SyntaxKind::NEWLINE | SyntaxKind::HARD_LINE_BREAK));
    let Some(previous) = previous else {
        return false;
    };
    token
        .parent_ancestors()
        .find(|parent| Paragraph::can_cast(parent.kind()) || Plain::can_cast(parent.kind()))
        .is_some_and(|parent| parent.text_range().contains_range(previous.text_range()))
}

fn ends_prose_line(token: &SyntaxToken) -> bool {
    std::iter::successors(token.next_token(), SyntaxToken::next_token)
        .find(|t| t.kind() != SyntaxKind::WHITESPACE)
        .is_none_or(|t| matches!(t.kind(), SyntaxKind::NEWLINE | SyntaxKind::HARD_LINE_BREAK))
}

fn escape_commonmark_continuation_marker(token: &SyntaxToken, text: &mut Cow<'_, str>) {
    let line = text.trim_start_matches(MARKDOWN_WHITESPACE);
    let indent = text.len() - line.len();
    let marker_offset = if (is_literal_setext_underline(line)
        || line.starts_with('-') && try_parse_horizontal_rule(line).is_some())
        && ends_prose_line(token)
    {
        Some(0)
    } else if indent == 0 {
        None
    } else if line.starts_with('>') {
        Some(0)
    } else {
        let word = line.split(MARKDOWN_WHITESPACE).next().unwrap_or_default();
        let ends_word = word.len() < line.len()
            || token
                .next_token()
                .is_none_or(|next| next.text().starts_with(MARKDOWN_WHITESPACE));
        if ends_word && (is_atx_heading_marker_piece(word) || matches!(word, "+" | "-")) {
            Some(0)
        } else if ends_word && word.len() <= 10 && is_decimal_ordered_list_marker_piece(word) {
            Some(word.len() - 1)
        } else {
            None
        }
    };
    if let Some(offset) = marker_offset
        && starts_prose_continuation(token)
    {
        // Dedenting a preserved continuation can turn its text into a new block.
        text.to_mut().insert(indent + offset, '\\');
    }
}

struct StreamingCoreSink<'a> {
    default_line_width: Option<usize>,
    line_widths: &'a [usize],
    sentence_mode: bool,
    out: Vec<String>,
    line: String,
    line_width: usize,
    line_has_piece: bool,
    prev_ws_after: bool,
    pending_piece: Option<SentenceSegment>,
    merge_initialism_year: bool,
    profile: ResolvedProfile<'a>,
    line_start: LineStartPolicy,
}

impl<'a> StreamingCoreSink<'a> {
    fn new(
        line_widths: &'a [usize],
        sentence_mode: bool,
        merge_initialism_year: bool,
        profile: ResolvedProfile<'a>,
        line_start: LineStartPolicy,
    ) -> Self {
        Self {
            default_line_width: line_widths.last().copied(),
            line_widths,
            sentence_mode,
            out: Vec::new(),
            line: String::new(),
            line_width: 0,
            line_has_piece: false,
            prev_ws_after: false,
            pending_piece: None,
            merge_initialism_year,
            profile,
            line_start,
        }
    }

    fn piece_would_start_unsafe_line(&self, text: &str) -> bool {
        (self.line_start.avoid_definition_marker_line_start && is_definition_marker_piece(text))
            || (self.line_start.avoid_blockquote_line_start
                && is_unsafe_block_line_start_piece(text))
            || (self.line_start.avoid_example_list_line_start
                && is_example_list_marker_piece(text, self.line_start.example_list_resets))
            || (self.line_start.avoid_unsafe_line_start && is_unsafe_list_line_start_piece(text))
            || (self.line_start.avoid_heading_line_start
                && (is_atx_heading_marker_piece(text) || is_setext_or_thematic_marker_piece(text)))
            || (self.line_start.avoid_tilde_fence_line_start && is_tilde_fence_piece(text))
            || (self.line_start.avoid_vitepress_fence_line_start && text.starts_with(":::"))
            || (self.line_start.avoid_hugo_shortcode_line_start
                && (text.starts_with("{{<") || text.starts_with("{{%")))
    }

    fn consume(
        &mut self,
        segment: SentenceSegment,
        is_last: bool,
        next_segment: Option<&SentenceSegment>,
    ) {
        let piece_width = UnicodeWidthStr::width(segment.text.as_str());
        if let Some(width_limit) = self
            .line_widths
            .get(self.out.len())
            .copied()
            .or(self.default_line_width)
        {
            let spacer_width = usize::from(self.line_has_piece && self.prev_ws_after);
            let would_start_line_with_unsafe_piece = self.prev_ws_after
                && (self.piece_would_start_unsafe_line(segment.text.as_str())
                    || self.sentence_mode && starts_html_block(&segment.text));
            // Pandoc drops soft breaks between two wide characters.
            let would_remove_east_asian_space = self.line_start.keep_east_asian_space
                && spacer_width != 0
                && self
                    .line
                    .chars()
                    .next_back()
                    .and_then(UnicodeWidthChar::width)
                    == Some(2)
                && segment
                    .text
                    .chars()
                    .next()
                    .and_then(UnicodeWidthChar::width)
                    == Some(2);
            // A literal colon run at the start of a paragraph must also stay
            // with its next word so it cannot become a standalone closer.
            let would_end_with_vitepress_fence = self.line_start.avoid_vitepress_fence_line_start
                && self.line.starts_with(":::")
                && self.line.bytes().all(|byte| byte == b':');
            if self.line_has_piece
                && self.line_width + spacer_width + piece_width > width_limit
                && !would_start_line_with_unsafe_piece
                && !would_end_with_vitepress_fence
                && !would_remove_east_asian_space
            {
                self.out.push(std::mem::take(&mut self.line));
                self.line_width = 0;
                self.line_has_piece = false;
                self.prev_ws_after = false;
            }
        }
        if self.line_has_piece && self.prev_ws_after {
            self.line.push(' ');
            self.line_width += 1;
        }
        // Reindenting lazy list-item text can turn a preserved line's literal
        // marker into a sublist. Keep it literal and attached to its text on
        // subsequent passes, when its punctuation is already escaped.
        let escaped_marker = (self.line_start.escape_fancy_list_line_start && !self.line_has_piece)
            .then(|| escape_fancy_list_marker(&segment.text))
            .flatten();
        if let Some(escaped) = &escaped_marker {
            self.line.push_str(escaped);
            self.line_width += UnicodeWidthStr::width(escaped.as_str());
        } else {
            self.line.push_str(&segment.text);
            self.line_width += piece_width;
        }
        self.line_has_piece = true;
        self.prev_ws_after = segment.has_whitespace_after;

        if self.sentence_mode
            && escaped_marker.is_none()
            && is_sentence_boundary_segment(&segment, next_segment, is_last, self.profile)
            && !next_segment.is_some_and(|next| self.piece_would_start_unsafe_line(&next.text))
        {
            self.out.push(std::mem::take(&mut self.line));
            self.line_width = 0;
            self.line_has_piece = false;
            self.prev_ws_after = false;
        }
    }

    fn emit_piece(&mut self, piece: String, ws_after: bool) {
        self.emit_piece_with_boundary(piece, ws_after, SentenceBoundaryClass::Normal);
    }

    fn emit_piece_with_boundary(
        &mut self,
        piece: String,
        ws_after: bool,
        boundary_class: SentenceBoundaryClass,
    ) {
        self.emit_piece_with_boundary_text(piece, None, ws_after, boundary_class);
    }

    fn emit_piece_with_boundary_text(
        &mut self,
        piece: String,
        boundary_text: Option<String>,
        ws_after: bool,
        boundary_class: SentenceBoundaryClass,
    ) {
        let incoming = SentenceSegment {
            text: piece,
            boundary_text,
            has_whitespace_after: ws_after,
            boundary_class,
        };
        if let Some(mut pending) = self.pending_piece.take() {
            if self.merge_initialism_year
                && should_merge_initialism_year(
                    &pending.text,
                    pending.has_whitespace_after,
                    &incoming.text,
                )
            {
                pending.text = format!("{} {}", pending.text, incoming.text);
                pending.has_whitespace_after = incoming.has_whitespace_after;
                pending.boundary_class = incoming.boundary_class;
                self.pending_piece = Some(pending);
                return;
            }
            self.consume(pending, false, Some(&incoming));
        }
        self.pending_piece = Some(incoming);
    }

    fn force_line_break(&mut self) {
        if let Some(pending) = self.pending_piece.take() {
            self.consume(pending, false, None);
        }
        self.out.push(std::mem::take(&mut self.line));
        self.line_width = 0;
        self.line_has_piece = false;
        self.prev_ws_after = false;
    }

    fn has_content_or_pending(&self) -> bool {
        self.line_has_piece || self.pending_piece.is_some()
    }

    fn finish(mut self) -> Vec<String> {
        if let Some(pending) = self.pending_piece.take() {
            self.consume(pending, true, None);
        }
        if self.line_has_piece {
            self.out.push(self.line);
        } else if self.out.is_empty() {
            self.out.push(String::new());
        }
        self.out
    }
}

pub(super) fn wrap_text_first_fit(text: &str, line_width: usize) -> Vec<String> {
    let words: Vec<&str> = text.split_ascii_whitespace().collect();
    let line_widths = [line_width];
    let mut sink = StreamingCoreSink::new(
        &line_widths,
        false,
        false,
        ResolvedProfile::builtin_only(SentenceLanguage::English),
        LineStartPolicy::default(),
    );
    for (idx, word) in words.iter().enumerate() {
        let ws_after = idx + 1 < words.len();
        sink.emit_piece((*word).to_string(), ws_after);
    }
    sink.finish()
}

fn node_starts_with_whitespace(node: &SyntaxNode) -> bool {
    for child in node.children_with_tokens() {
        match child {
            NodeOrToken::Token(t) if t.kind() == SyntaxKind::TEXT => {
                return t.text().starts_with(char::is_whitespace);
            }
            NodeOrToken::Token(t)
                if matches!(
                    t.kind(),
                    SyntaxKind::EMPHASIS_MARKER | SyntaxKind::STRONG_MARKER
                ) =>
            {
                continue;
            }
            NodeOrToken::Node(n) => {
                return node_starts_with_whitespace(&n);
            }
            _ => continue,
        }
    }
    false
}

fn append_link_closing(node: &SyntaxNode, out: &mut String) {
    let mut past_link_text = false;
    for child in node.children_with_tokens() {
        match child {
            NodeOrToken::Node(link_child) => match link_child.kind() {
                SyntaxKind::LINK_TEXT => past_link_text = true,
                SyntaxKind::LINK_DEST | SyntaxKind::LINK_REF | SyntaxKind::ATTRIBUTE
                    if past_link_text =>
                {
                    if link_child.kind() == SyntaxKind::LINK_DEST {
                        append_normalized_link_dest(&link_child, out);
                    } else {
                        let _ = write!(out, "{}", link_child.text());
                    }
                }
                _ => {}
            },
            NodeOrToken::Token(t) => {
                if past_link_text {
                    match t.kind() {
                        SyntaxKind::LINK_TEXT_END
                        | SyntaxKind::LINK_DEST_START
                        | SyntaxKind::LINK_DEST_END
                        | SyntaxKind::TEXT => out.push_str(t.text()),
                        _ => {}
                    }
                }
            }
        }
    }
}

fn append_span_closing(node: &SyntaxNode, out: &mut String) {
    let mut past_content = false;
    for child in node.children_with_tokens() {
        match child {
            NodeOrToken::Node(span_child) => match span_child.kind() {
                SyntaxKind::SPAN_CONTENT => past_content = true,
                SyntaxKind::SPAN_ATTRIBUTES if past_content => {
                    out.push_str(&super::core::normalize_span_attributes(&span_child));
                }
                _ => {}
            },
            NodeOrToken::Token(t) => {
                if past_content && t.kind() == SyntaxKind::SPAN_BRACKET_CLOSE {
                    out.push_str(t.text());
                }
            }
        }
    }
}

fn append_image_closing(node: &SyntaxNode, out: &mut String) {
    let mut past_image_alt = false;
    for child in node.children_with_tokens() {
        match child {
            NodeOrToken::Node(img_child) => match img_child.kind() {
                SyntaxKind::IMAGE_ALT => past_image_alt = true,
                SyntaxKind::LINK_DEST | SyntaxKind::ATTRIBUTE | SyntaxKind::LINK_REF
                    if past_image_alt =>
                {
                    if img_child.kind() == SyntaxKind::LINK_DEST {
                        append_normalized_link_dest(&img_child, out);
                    } else {
                        let _ = write!(out, "{}", img_child.text());
                    }
                }
                _ => {}
            },
            NodeOrToken::Token(t) => {
                if past_image_alt {
                    match t.kind() {
                        SyntaxKind::IMAGE_ALT_END
                        | SyntaxKind::IMAGE_DEST_START
                        | SyntaxKind::IMAGE_DEST_END
                        | SyntaxKind::TEXT => out.push_str(t.text()),
                        _ => {}
                    }
                }
            }
        }
    }
}

struct TraversalBuilder<'a> {
    sink: StreamingCoreSink<'a>,
    current_piece: Option<String>,
    current_piece_boundary_text: Option<String>,
    current_piece_boundary_class: SentenceBoundaryClass,
    keep_initial_shortcode_with_next_piece: bool,
    pending_space: bool,
    /// `Some(c)` when the prior pending space came from a soft break
    /// (`NEWLINE`) under `east_asian_line_breaks`: suppresses the
    /// space iff the next piece's first char and `c` are both East
    /// Asian wide (width 2). `c` is the last char emitted before the
    /// break — checking it here mirrors pandoc's filter while the
    /// extension is otherwise transparent to the rest of the pipeline.
    pending_soft_break_ea_prev: Option<char>,
    /// Last character handed to the underlying sink. Updated by
    /// every piece-emitting path so the EA-break check above has
    /// fresh state when a `NEWLINE` arrives.
    last_emitted_char: Option<char>,
    skip_next_leading_whitespace: bool,
    preserve_newlines: bool,
    escape_literal_tildes: bool,
}

impl<'a> TraversalBuilder<'a> {
    fn new(
        line_widths: &'a [usize],
        sentence_mode: bool,
        profile: ResolvedProfile<'a>,
        line_start: LineStartPolicy,
        preserve_newlines: bool,
        escape_literal_tildes: bool,
    ) -> Self {
        Self {
            sink: StreamingCoreSink::new(line_widths, sentence_mode, true, profile, line_start),
            current_piece: None,
            current_piece_boundary_text: None,
            current_piece_boundary_class: SentenceBoundaryClass::Normal,
            keep_initial_shortcode_with_next_piece: false,
            pending_space: false,
            pending_soft_break_ea_prev: None,
            last_emitted_char: None,
            skip_next_leading_whitespace: false,
            preserve_newlines,
            escape_literal_tildes,
        }
    }

    fn push_piece(&mut self, text: &str) {
        self.push_piece_with_boundary(text, SentenceBoundaryClass::Normal);
    }

    fn push_piece_with_boundary(&mut self, text: &str, boundary_class: SentenceBoundaryClass) {
        if let Some(prev) = self.pending_soft_break_ea_prev.take()
            && let Some(next) = text.chars().next()
            && UnicodeWidthChar::width(prev) == Some(2)
            && UnicodeWidthChar::width(next) == Some(2)
        {
            self.pending_space = false;
        }
        if self.pending_space && !self.keep_initial_shortcode_with_next_piece {
            self.flush_current(true);
            self.current_piece = Some(text.to_string());
            self.current_piece_boundary_text = None;
            self.current_piece_boundary_class = boundary_class;
            self.pending_space = false;
        } else if let Some(current) = &mut self.current_piece {
            // If an initial shortcode shares this piece, classify the following word alone.
            self.current_piece_boundary_text =
                (self.pending_space && self.sink.sentence_mode).then(|| text.to_string());
            if self.pending_space {
                current.push(' ');
                self.pending_space = false;
            }
            current.push_str(text);
            self.current_piece_boundary_class = boundary_class;
        } else {
            self.current_piece = Some(text.to_string());
            self.current_piece_boundary_text = None;
            self.current_piece_boundary_class = boundary_class;
        }
        self.keep_initial_shortcode_with_next_piece = false;
        if let Some(last) = text.chars().last() {
            self.last_emitted_char = Some(last);
        }
    }

    fn push_trailing_attachment(&mut self, text: &str) {
        if self.pending_space {
            self.push_piece(text);
            return;
        }
        let Some(current) = self.current_piece.as_mut() else {
            self.push_piece(text);
            return;
        };
        if self.current_piece_boundary_text.is_none() {
            self.current_piece_boundary_text = Some(current.clone());
        }
        current.push_str(text);
        if let Some(last) = text.chars().last() {
            self.last_emitted_char = Some(last);
        }
    }

    /// Mark the next pending space as an East-Asian-aware soft break:
    /// if the next pushed piece's first char and the last char emitted
    /// before this break are both width-2 (wide / fullwidth), suppress
    /// the space; otherwise behave like a normal pending space. Called
    /// only when the `east_asian_line_breaks` extension is on.
    fn set_pending_soft_break_ea(&mut self) {
        self.pending_space = true;
        self.pending_soft_break_ea_prev = self.last_emitted_char;
    }

    fn pending_space(&self) -> bool {
        self.pending_space
    }

    fn set_pending_space(&mut self, value: bool) {
        self.pending_space = value;
    }

    fn preserve_newlines(&self) -> bool {
        self.preserve_newlines
    }

    fn follows_single_line(&self) -> bool {
        matches!(self.sink.out.as_slice(), [line] if !line.is_empty() && !line.contains('\n'))
    }

    fn escape_literal_tildes(&self) -> bool {
        self.escape_literal_tildes
    }

    fn push_soft_break(&mut self) {
        self.flush_current(false);
        if self.sink.has_content_or_pending() {
            self.sink.force_line_break();
        }
        self.pending_space = false;
        self.pending_soft_break_ea_prev = None;
        self.last_emitted_char = None;
    }

    fn skip_next_leading_whitespace(&self) -> bool {
        self.skip_next_leading_whitespace
    }

    fn set_skip_next_leading_whitespace(&mut self, value: bool) {
        self.skip_next_leading_whitespace = value;
    }

    fn is_at_inline_footnote_open(&self) -> bool {
        self.current_piece
            .as_deref()
            .is_some_and(|piece| piece.ends_with("^["))
    }

    fn flush_current(&mut self, ws_after: bool) {
        self.keep_initial_shortcode_with_next_piece = false;
        if let Some(piece) = self.current_piece.take() {
            self.sink.emit_piece_with_boundary_text(
                piece,
                self.current_piece_boundary_text.take(),
                ws_after,
                self.current_piece_boundary_class,
            );
            self.current_piece_boundary_class = SentenceBoundaryClass::Normal;
        }
    }

    fn finish(mut self) -> Vec<String> {
        self.flush_current(false);
        // Executable spans can contain significant newlines inside one atomic
        // piece. Containers must still prefix every physical output line.
        self.sink
            .finish()
            .into_iter()
            .flat_map(|line| line.split('\n').map(str::to_owned).collect::<Vec<_>>())
            .collect()
    }

    fn push_verbatim_lines(&mut self, text: &str) {
        self.flush_current(false);
        let mut lines = text.lines().peekable();
        while let Some(line) = lines.next() {
            self.sink.emit_piece(line.to_string(), false);
            if lines.peek().is_some() {
                self.sink.force_line_break();
            }
        }
        if let Some(last) = text.chars().last() {
            self.last_emitted_char = Some(last);
        }
        self.pending_soft_break_ea_prev = None;
    }

    fn push_verbatim_block(&mut self, text: &str) {
        self.set_pending_space(false);
        self.flush_current(false);
        if self.sink.has_content_or_pending() {
            self.sink.force_line_break();
        }
        self.push_verbatim_lines(text);
        if self.sink.has_content_or_pending() {
            self.sink.force_line_break();
        }
    }

    fn push_hard_line_break(&mut self, marker: &str) {
        self.set_pending_space(false);
        if !marker.is_empty() {
            self.push_piece(marker);
        }
        self.flush_current(false);
        self.sink.force_line_break();
        self.last_emitted_char = None;
        self.pending_soft_break_ea_prev = None;
    }
}

fn leading_literal_div_marker_line(node: &SyntaxNode) -> Option<(String, SyntaxToken)> {
    if node.kind() != SyntaxKind::PARAGRAPH {
        return None;
    }

    let mut line = String::new();
    for token in node
        .children_with_tokens()
        .map_while(NodeOrToken::into_token)
    {
        match token.kind() {
            SyntaxKind::LINE_PREFIX | SyntaxKind::BLOCK_QUOTE_MARKER => {}
            SyntaxKind::TEXT | SyntaxKind::WHITESPACE
                if token
                    .text()
                    .bytes()
                    .all(|byte| matches!(byte, b':' | b' ' | b'\t')) =>
            {
                line.push_str(token.text());
            }
            SyntaxKind::NEWLINE if token.next_sibling_or_token().is_some() => {
                line.truncate(line.trim_end_matches([' ', '\t']).len());
                return is_bare_div_marker(line.trim_start_matches([' ', '\t']))
                    .then_some((line, token));
            }
            _ => return None,
        }
    }
    None
}

fn process_node_recursive(
    config: &FormatContext,
    node: &SyntaxNode,
    sink: &mut TraversalBuilder<'_>,
    format_inline_fn: &dyn Fn(&SyntaxNode) -> String,
    in_link_text: bool,
    atomic_links: bool,
    in_inline_footnote: bool,
) {
    let mut children = node.children_with_tokens().peekable();
    if !sink.preserve_newlines()
        && config.parser_extensions.fenced_divs
        && let Some((line, newline)) = leading_literal_div_marker_line(node)
    {
        // Joining this literal marker with the next word could open a div.
        let _ = children
            .by_ref()
            .find(|child| child.as_token() == Some(&newline));
        sink.push_verbatim_block(&line);
    }
    let mut prev_is_text = false;
    while let Some(el) = children.next() {
        let current_is_text = matches!(&el, NodeOrToken::Token(t) if t.kind() == SyntaxKind::TEXT);
        let next_is_text = matches!(
            children.peek(),
            Some(NodeOrToken::Token(tok)) if tok.kind() == SyntaxKind::TEXT
        );
        match el {
            NodeOrToken::Token(t) => match t.kind() {
                SyntaxKind::HARD_LINE_BREAK => {
                    let marker = super::paragraphs::formatted_hard_break_marker(
                        &t,
                        config.formatter_extensions.escaped_line_breaks,
                    );
                    sink.push_hard_line_break(marker);
                }
                SyntaxKind::WHITESPACE | SyntaxKind::NEWLINE | SyntaxKind::BLANK_LINE => {
                    if in_inline_footnote && sink.is_at_inline_footnote_open() {
                        continue;
                    }
                    // Pandoc consumes a bare newline immediately before the closing
                    // bracket. Any preceding explicit space still belongs to the text.
                    if t.kind() == SyntaxKind::NEWLINE
                        && children.peek().is_none()
                        && !sink.preserve_newlines()
                        && (LinkText::can_cast(node.kind()) || ImageAlt::can_cast(node.kind()))
                        && node
                            .parent()
                            .is_some_and(|parent| UnresolvedReference::can_cast(parent.kind()))
                    {
                        continue;
                    }
                    if t.kind() == SyntaxKind::NEWLINE
                        && (sink.preserve_newlines()
                            || (config.parser_extensions.quarto_shortcodes
                                && (break_borders_include(&t, Direction::Prev)
                                    || break_borders_include(&t, Direction::Next))))
                    {
                        sink.push_soft_break();
                    } else if t.kind() == SyntaxKind::NEWLINE
                        && config.formatter_extensions.east_asian_line_breaks
                    {
                        sink.set_pending_soft_break_ea();
                    } else {
                        sink.set_pending_space(true);
                    }
                }
                SyntaxKind::INLINE_FOOTNOTE_START | SyntaxKind::INLINE_FOOTNOTE_END => {
                    if !in_inline_footnote {
                        sink.push_piece(t.text());
                    }
                }
                SyntaxKind::LINE_PREFIX | SyntaxKind::BLOCK_QUOTE_MARKER => {}
                SyntaxKind::ESCAPED_CHAR => {
                    if in_link_text && t.text() == r"\_" {
                        sink.push_piece("_");
                    } else {
                        sink.push_piece(t.text());
                    }
                }
                SyntaxKind::NONBREAKING_SPACE => {
                    sink.push_piece(r"\ ");
                }
                SyntaxKind::EMPHASIS_MARKER | SyntaxKind::STRONG_MARKER => {}
                SyntaxKind::TEXT => {
                    let mut smart_text = super::paragraphs::escape_prose_block_marker(
                        &t,
                        smart_token_text(&t, config),
                        config,
                    );
                    if sink.preserve_newlines() {
                        if config.dialect() == Dialect::CommonMark {
                            escape_commonmark_continuation_marker(&t, &mut smart_text);
                        } else {
                            let line = smart_text.trim_start_matches([' ', '\t']);
                            if is_literal_setext_underline(line)
                                && (line.len() < smart_text.len() || sink.follows_single_line())
                                && ends_prose_line(&t)
                                && starts_prose_continuation(&t)
                            {
                                // Indent the underline so Pandoc reads it as prose punctuation.
                                sink.push_piece(&format!("    {}", line.trim_end()));
                                continue;
                            }
                        }
                    }
                    let text = expand_tabs_with_width(&smart_text, config.tab_width);
                    let mut text_to_process = text.as_ref();
                    if sink.skip_next_leading_whitespace() {
                        text_to_process = text.trim_start_matches(MARKDOWN_WHITESPACE);
                        sink.set_skip_next_leading_whitespace(false);
                    } else if text.starts_with(MARKDOWN_WHITESPACE) {
                        sink.set_pending_space(true);
                    }
                    let mut saw_word = false;
                    for word in text_to_process
                        .split(MARKDOWN_WHITESPACE)
                        .filter(|word| !word.is_empty())
                    {
                        if saw_word {
                            sink.set_pending_space(true);
                        }
                        let processed_word = escape_special_chars(
                            word,
                            EscapeOptions {
                                prev_is_text,
                                next_is_text,
                                escape_underscores: !in_link_text,
                                escape_square_brackets: !config
                                    .parser_extensions
                                    .tex_math_single_backslash,
                                escape_pipes: config.parser_extensions.pipe_tables
                                    || config.parser_extensions.line_blocks
                                    || config.parser_extensions.grid_tables,
                                escape_tildes: sink.escape_literal_tildes(),
                            },
                        );
                        sink.push_piece(&processed_word);
                        saw_word = true;
                    }
                    if saw_word && text.ends_with(MARKDOWN_WHITESPACE) {
                        sink.set_pending_space(true);
                    }
                }
                _ => {
                    sink.push_piece(t.text());
                }
            },
            NodeOrToken::Node(n) => match n.kind() {
                SyntaxKind::LIST => sink.set_pending_space(true),
                SyntaxKind::CODE_BLOCK | SyntaxKind::BLANK_LINE => {}
                SyntaxKind::INLINE_FOOTNOTE => {
                    let had_pending_space = sink.pending_space();
                    sink.set_pending_space(false);
                    sink.push_piece("^[");
                    sink.set_skip_next_leading_whitespace(true);
                    process_node_recursive(
                        config,
                        &n,
                        sink,
                        format_inline_fn,
                        in_link_text,
                        atomic_links,
                        true,
                    );
                    sink.set_pending_space(false);
                    sink.push_piece("]");
                    sink.set_skip_next_leading_whitespace(false);
                    sink.set_pending_space(had_pending_space);
                }
                SyntaxKind::PARAGRAPH if matches!(node.kind(), SyntaxKind::LIST_ITEM) => {
                    let has_blank_before = n
                        .prev_sibling()
                        .map(|prev| prev.kind() == SyntaxKind::BLANK_LINE)
                        .unwrap_or(false);
                    if !has_blank_before {
                        process_node_recursive(
                            config,
                            &n,
                            sink,
                            format_inline_fn,
                            in_link_text,
                            atomic_links,
                            in_inline_footnote,
                        );
                    }
                }
                SyntaxKind::PARAGRAPH => process_node_recursive(
                    config,
                    &n,
                    sink,
                    format_inline_fn,
                    in_link_text,
                    atomic_links,
                    in_inline_footnote,
                ),
                SyntaxKind::EMPHASIS | SyntaxKind::STRONG => {
                    let marker = if n.kind() == SyntaxKind::EMPHASIS {
                        super::inline::emphasis_marker(&n)
                    } else {
                        "**"
                    };
                    if node_starts_with_whitespace(&n) {
                        sink.set_pending_space(true);
                        sink.set_skip_next_leading_whitespace(true);
                    }
                    sink.push_piece(marker);
                    process_node_recursive(
                        config,
                        &n,
                        sink,
                        format_inline_fn,
                        in_link_text,
                        atomic_links,
                        in_inline_footnote,
                    );
                    sink.set_skip_next_leading_whitespace(false);
                    let trailing_space = sink.pending_space();
                    let keep_space_inside = config.dialect() == Dialect::Pandoc;
                    sink.set_pending_space(false);
                    if trailing_space && keep_space_inside {
                        // Keep the space and closing marker with the preceding word.
                        sink.push_piece(" ");
                    }
                    sink.push_piece(marker);
                    sink.set_pending_space(trailing_space && !keep_space_inside);
                }
                _ if UnresolvedReference::can_cast(n.kind()) => {
                    let reference =
                        UnresolvedReference::cast(n.clone()).expect("checked unresolved reference");
                    sink.push_piece(if reference.is_image() { "![" } else { "[" });
                    let mut closing = String::from("]");
                    // Unresolved references render as literal text, so removing
                    // their bracket gap would change the document's content.
                    for token in n
                        .children_with_tokens()
                        .filter_map(|child| child.into_token())
                    {
                        if matches!(token.kind(), SyntaxKind::WHITESPACE | SyntaxKind::NEWLINE) {
                            closing.push_str(token.text());
                        }
                    }
                    for child in n.children() {
                        if LinkText::can_cast(child.kind()) || ImageAlt::can_cast(child.kind()) {
                            process_node_recursive(
                                config,
                                &child,
                                sink,
                                format_inline_fn,
                                in_link_text,
                                atomic_links,
                                in_inline_footnote,
                            );
                        } else if let Some(label) = LinkRef::cast(child) {
                            closing.push('[');
                            closing.push_str(&normalize_inline_for_sentence(
                                &text_without_line_prefixes(label.syntax()),
                            ));
                            closing.push(']');
                        }
                    }
                    sink.push_piece(&closing);
                }
                SyntaxKind::LINK | SyntaxKind::IMAGE_LINK
                    if super::inline::has_implicit_reference_label(&n) =>
                {
                    sink.push_piece(&text_without_line_prefixes(&n));
                }
                SyntaxKind::LINK => {
                    if atomic_links {
                        let text = super::inline::format_inline_node_for_sentence(&n, config);
                        sink.push_piece(&text);
                    } else {
                        sink.push_piece("[");
                        for child in n.children_with_tokens() {
                            if let NodeOrToken::Node(link_child) = child
                                && link_child.kind() == SyntaxKind::LINK_TEXT
                            {
                                process_node_recursive(
                                    config,
                                    &link_child,
                                    sink,
                                    format_inline_fn,
                                    true,
                                    atomic_links,
                                    in_inline_footnote,
                                );
                            }
                        }
                        let mut closing = String::new();
                        append_link_closing(&n, &mut closing);
                        sink.push_piece(&closing);
                    }
                }
                SyntaxKind::IMAGE_LINK => {
                    if atomic_links {
                        let text = super::inline::format_inline_node_for_sentence(&n, config);
                        sink.push_piece(&text);
                    } else {
                        sink.push_piece("![");
                        for child in n.children_with_tokens() {
                            if let NodeOrToken::Node(img_child) = child
                                && img_child.kind() == SyntaxKind::IMAGE_ALT
                            {
                                process_node_recursive(
                                    config,
                                    &img_child,
                                    sink,
                                    format_inline_fn,
                                    true,
                                    atomic_links,
                                    in_inline_footnote,
                                );
                            }
                        }
                        let mut closing = String::new();
                        append_image_closing(&n, &mut closing);
                        sink.push_piece(&closing);
                    }
                }
                SyntaxKind::INLINE_CODE
                | SyntaxKind::INLINE_EXEC_SPAN
                | SyntaxKind::INLINE_EXEC
                | SyntaxKind::INLINE_EXEC_CONTENT => {
                    let text = format_inline_fn(&n);
                    sink.push_piece_with_boundary(&text, SentenceBoundaryClass::NonBoundary);
                }
                SyntaxKind::HUGO_SHORTCODE => {
                    let is_initial_shortcode = sink.sink.default_line_width.is_some()
                        && (sink.keep_initial_shortcode_with_next_piece
                            || (sink.current_piece.is_none()
                                && !sink.sink.has_content_or_pending()));
                    sink.push_piece_with_boundary(
                        &crate::syntax::text_without_line_prefixes(&n),
                        SentenceBoundaryClass::NonBoundary,
                    );
                    // Width wrapping must not leave an initial inline call alone: the next
                    // parse would treat it as a block.
                    sink.keep_initial_shortcode_with_next_piece = is_initial_shortcode;
                }
                SyntaxKind::WIKI_LINK | SyntaxKind::IMAGE_WIKI_LINK => {
                    sink.push_piece(&n.text().to_string());
                }
                SyntaxKind::BRACKETED_SPAN => {
                    sink.push_piece("[");
                    sink.set_skip_next_leading_whitespace(true);
                    for child in n.children_with_tokens() {
                        if let NodeOrToken::Node(span_child) = child
                            && span_child.kind() == SyntaxKind::SPAN_CONTENT
                        {
                            process_node_recursive(
                                config,
                                &span_child,
                                sink,
                                format_inline_fn,
                                in_link_text,
                                atomic_links,
                                in_inline_footnote,
                            );
                        }
                    }
                    sink.set_skip_next_leading_whitespace(false);
                    sink.set_pending_space(false);
                    let mut closing = String::new();
                    append_span_closing(&n, &mut closing);
                    sink.push_piece(&closing);
                }
                SyntaxKind::DISPLAY_MATH => {
                    let in_inline_container = n.ancestors().skip(1).any(|ancestor| {
                        matches!(
                            ancestor.kind(),
                            SyntaxKind::STRONG
                                | SyntaxKind::EMPHASIS
                                | SyntaxKind::STRIKEOUT
                                | SyntaxKind::SUPERSCRIPT
                                | SyntaxKind::SUBSCRIPT
                                | SyntaxKind::LINK_TEXT
                                | SyntaxKind::IMAGE_ALT
                        )
                    });
                    if in_inline_container {
                        sink.push_piece(&n.text().to_string());
                        continue;
                    }

                    let mut trailing_attrs = None;
                    let mut consumed_interstitial_whitespace = false;
                    if config.formatter_extensions.quarto_crossrefs {
                        if let Some(NodeOrToken::Token(t)) = children.peek()
                            && t.kind() == SyntaxKind::WHITESPACE
                        {
                            let _ = children.next();
                            consumed_interstitial_whitespace = true;
                        }
                        if let Some(next) = children.peek() {
                            match next {
                                NodeOrToken::Node(attr_node)
                                    if attr_node.kind() == SyntaxKind::ATTRIBUTE =>
                                {
                                    trailing_attrs = Some(super::core::normalize_attribute_text(
                                        &attr_node.text().to_string(),
                                        false,
                                    ));
                                    let _ = children.next();
                                }
                                NodeOrToken::Token(t)
                                    if t.kind() == SyntaxKind::TEXT
                                        && t.text().trim_start().starts_with('{') =>
                                {
                                    trailing_attrs = Some(t.text().to_string());
                                    let _ = children.next();
                                }
                                _ => {}
                            }
                        }
                    }
                    if consumed_interstitial_whitespace && trailing_attrs.is_none() {
                        sink.set_pending_space(true);
                    }

                    let mut text = format_inline_fn(&n);
                    let is_environment_math = text.starts_with("\\begin{");
                    let in_list_item = n
                        .ancestors()
                        .any(|ancestor| ancestor.kind() == SyntaxKind::LIST_ITEM);
                    if let Some(attrs) = trailing_attrs {
                        text.push(' ');
                        text.push_str(attrs.trim());
                    }
                    let verbatim = text.trim_end_matches(['\r', '\n']);
                    if is_environment_math && in_list_item {
                        sink.push_piece(verbatim);
                    } else {
                        sink.push_verbatim_block(verbatim);
                    }
                }
                SyntaxKind::LATEX_COMMAND
                    if LatexCommand::cast(n.clone())
                        .and_then(|command| command.math_environment())
                        .is_some() =>
                {
                    let text = format_inline_fn(&n);
                    let verbatim = text.trim_end_matches(['\r', '\n']);
                    if n.ancestors()
                        .any(|ancestor| ancestor.kind() == SyntaxKind::LIST_ITEM)
                    {
                        sink.push_piece(verbatim);
                    } else {
                        sink.push_verbatim_block(verbatim);
                    }
                }
                SyntaxKind::CITATION | SyntaxKind::CROSSREF | SyntaxKind::FOOTNOTE_REFERENCE => {
                    if in_inline_footnote && sink.skip_next_leading_whitespace() {
                        sink.set_skip_next_leading_whitespace(false);
                    }
                    let text = format_inline_fn(&n);
                    sink.push_trailing_attachment(&text);
                }
                _ => {
                    let text = format_inline_fn(&n);
                    sink.push_piece(&text);
                }
            },
        }
        prev_is_text = current_is_text;
    }
}

pub(super) fn wrapped_lines_for_paragraph(
    config: &FormatContext,
    sentence_profile: &SentenceProfileCache,
    node: &SyntaxNode,
    width: usize,
    format_inline_fn: &dyn Fn(&SyntaxNode) -> String,
) -> Vec<String> {
    if should_preserve_paragraph_layout(config, node) {
        return preserved_paragraph_lines(node);
    }
    log::trace!("wrapped_lines_for_paragraph called with width={}", width);
    let out_lines = wrapped_lines_for_node(
        config,
        sentence_profile,
        node,
        &[width],
        format_inline_fn,
        WrapStrategy::ParagraphReflow,
    );
    log::trace!("Wrapped into {} lines", out_lines.len());
    out_lines
}

pub(super) fn wrapped_lines_for_paragraph_with_widths(
    config: &FormatContext,
    sentence_profile: &SentenceProfileCache,
    node: &SyntaxNode,
    widths: &[usize],
    format_inline_fn: &dyn Fn(&SyntaxNode) -> String,
) -> Vec<String> {
    if should_preserve_paragraph_layout(config, node) {
        return preserved_paragraph_lines(node);
    }
    log::trace!("wrapped_lines_for_paragraph_with_widths called");
    let out_lines = wrapped_lines_for_node(
        config,
        sentence_profile,
        node,
        widths,
        format_inline_fn,
        WrapStrategy::ParagraphReflow,
    );
    log::trace!("Wrapped into {} lines", out_lines.len());
    out_lines
}

pub(super) fn sentence_lines_for_paragraph(
    config: &FormatContext,
    sentence_profile: &SentenceProfileCache,
    node: &SyntaxNode,
    widths: &[usize],
    format_inline_fn: &dyn Fn(&SyntaxNode) -> String,
) -> Vec<String> {
    if should_preserve_paragraph_layout(config, node) {
        return preserved_paragraph_lines(node);
    }
    let strategy = if config
        .wrap
        .as_ref()
        .is_some_and(WrapMode::preserves_sentence_line_breaks)
    {
        WrapStrategy::ParagraphSemantic
    } else {
        WrapStrategy::ParagraphSentence
    };
    wrapped_lines_for_node(
        config,
        sentence_profile,
        node,
        widths,
        format_inline_fn,
        strategy,
    )
}

fn preserved_paragraph_lines(node: &SyntaxNode) -> Vec<String> {
    if is_presentation_pause_paragraph(node) {
        // Normalize spacing and indentation, as reflow did before the pause
        // was preserved, so every wrap mode emits the same canonical marker.
        return vec![". . .".to_string()];
    }
    node.text()
        .to_string()
        .lines()
        .map(ToString::to_string)
        .collect()
}

fn should_preserve_paragraph_layout(config: &FormatContext, node: &SyntaxNode) -> bool {
    is_fence_like_triplet_paragraph(node)
        || is_presentation_pause_paragraph(node)
        || paragraph_has_swept_fence_shape(config, node)
}

/// True when a paragraph is a slide-show pause: exactly three dots separated
/// by spaces or tabs on a single line (`. . .`). Pandoc and Quarto recognize the
/// pause in that shape, so sentence and semantic wrapping must not treat each
/// dot as its own sentence and split it across lines (issue #645). List items
/// hold their text in `PLAIN` nodes, so those are checked as well.
fn is_presentation_pause_paragraph(node: &SyntaxNode) -> bool {
    if !matches!(node.kind(), SyntaxKind::PARAGRAPH | SyntaxKind::PLAIN) {
        return false;
    }
    let text = node.text().to_string();
    let mut lines = text.lines();
    match (lines.next(), lines.next()) {
        (Some(line), None) => line
            .split([' ', '\t'])
            .filter(|part| !part.is_empty())
            .eq([".", ".", "."]),
        _ => false,
    }
}

/// Formatting normally preserves delimiter-separating whitespace. The
/// `east_asian_line_breaks` extension is the exception: it removes a soft
/// break between two wide characters. Detect when that removal would join a
/// literal Pandoc subscript across the break so its `TEXT` tildes can remain
/// escaped without penalizing unrelated literal tildes.
fn east_asian_break_creates_subscript(config: &FormatContext, node: &SyntaxNode) -> bool {
    if !config.formatter_extensions.east_asian_line_breaks || !config.parser_extensions.subscript {
        return false;
    }

    let text = node.text().to_string();
    let node_start = u32::from(node.text_range().start()) as usize;

    node.descendants_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .filter(|token| token.kind() == SyntaxKind::NEWLINE)
        .any(|newline| {
            let break_start = u32::from(newline.text_range().start()) as usize - node_start;
            let break_end = break_start + newline.text().len();
            let Some(previous) = text[..break_start].chars().next_back() else {
                return false;
            };
            let Some(next) = text[break_end..].chars().next() else {
                return false;
            };
            if UnicodeWidthChar::width(previous) != Some(2)
                || UnicodeWidthChar::width(next) != Some(2)
            {
                return false;
            }

            let word_start = text[..break_start]
                .rfind(|ch: char| ch.is_ascii_whitespace())
                .map_or(0, |index| index + 1);
            let word_end = text[break_end..]
                .find(|ch: char| ch.is_ascii_whitespace())
                .map_or(text.len(), |index| break_end + index);
            let mut joined = String::with_capacity(word_end - word_start - newline.text().len());
            joined.push_str(&text[word_start..break_start]);
            joined.push_str(&text[break_end..word_end]);
            let join_at = break_start - word_start;

            joined.match_indices('~').any(|(start, _)| {
                try_parse_subscript(&joined[start..])
                    .is_some_and(|(len, _)| start < join_at && start + len > join_at)
            })
        })
}

pub(super) fn wrapped_lines_for_node(
    config: &FormatContext,
    sentence_profile: &SentenceProfileCache,
    node: &SyntaxNode,
    widths: &[usize],
    format_inline_fn: &dyn Fn(&SyntaxNode) -> String,
    strategy: WrapStrategy,
) -> Vec<String> {
    let profile = if matches!(
        strategy,
        WrapStrategy::ParagraphReflow | WrapStrategy::ListReflow
    ) {
        ResolvedProfile::builtin_only(SentenceLanguage::English)
    } else {
        sentence_profile.resolve(node, config)
    };
    wrapped_lines_with_profile(config, profile, node, widths, format_inline_fn, strategy)
}

pub(super) fn wrapped_lines_with_profile(
    config: &FormatContext,
    profile: ResolvedProfile<'_>,
    node: &SyntaxNode,
    widths: &[usize],
    format_inline_fn: &dyn Fn(&SyntaxNode) -> String,
    strategy: WrapStrategy,
) -> Vec<String> {
    let options = strategy.options(config, widths);
    let sentence_mode = matches!(options.mode, NodeWrapMode::Sentence);
    let line_widths = if sentence_mode || !options.widths.is_empty() {
        options.widths
    } else {
        &[1]
    };
    let escape_literal_tildes =
        !options.preserve_newlines && east_asian_break_creates_subscript(config, node);
    let line_start = LineStartPolicy {
        // A list continuation paragraph can also be interrupted by an example list.
        avoid_example_list_line_start: config.parser_extensions.example_lists
            && (config.parser_extensions.lists_without_preceding_blankline
                || matches!(
                    strategy,
                    WrapStrategy::ListReflow
                        | WrapStrategy::ListSentence
                        | WrapStrategy::ListSemantic
                )
                || node
                    .parent()
                    .is_some_and(|parent| ListItem::can_cast(parent.kind()))),
        example_list_resets: config.parser.supports_example_list_resets(),
        // A shortcode on its own physical line interrupts Markdown inlines.
        avoid_hugo_shortcode_line_start: config.parser_extensions.hugo_shortcodes,
        avoid_vitepress_fence_line_start: config.parser_extensions.vitepress_containers,
        keep_east_asian_space: sentence_mode && config.formatter_extensions.east_asian_line_breaks,
        escape_fancy_list_line_start: options.preserve_newlines
            && config.parser_extensions.fancy_lists
            && node
                .ancestors()
                .any(|ancestor| ListItem::can_cast(ancestor.kind())),
        ..options.line_start
    };
    let mut builder = TraversalBuilder::new(
        line_widths,
        sentence_mode,
        profile,
        line_start,
        options.preserve_newlines,
        escape_literal_tildes,
    );
    process_node_recursive(
        config,
        node,
        &mut builder,
        format_inline_fn,
        false,
        options.atomic_links_root,
        false,
    );
    let mut lines = builder.finish();
    if config.parser_extensions.vitepress_containers
        && matches!(node.kind(), SyntaxKind::PARAGRAPH | SyntaxKind::PLAIN)
    {
        for line in &mut lines {
            if panache_parser::is_vitepress_container_opener(line) {
                let fence = line.find(':').expect("VitePress container opener");
                line.insert(fence, '\\');
            }
        }
    }
    lines
}

fn is_bare_div_marker(line: &str) -> bool {
    line.len() >= 3 && line.bytes().all(|byte| byte == b':')
}

fn is_fence_like_triplet_paragraph(node: &SyntaxNode) -> bool {
    if node.kind() != SyntaxKind::PARAGRAPH {
        return false;
    }
    // Whitespace can occupy its own token, so only reject a token that
    // already contains a non-whitespace character other than the fence marker.
    if node.first_token().is_some_and(|token| {
        let first = token.text().trim_start();
        !first.is_empty() && !first.starts_with(':')
    }) {
        return false;
    }

    let text = node.text().to_string();
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() != 3 {
        return false;
    }

    let first = lines[0].trim();
    let middle = lines[1].trim();
    let last = lines[2].trim();

    is_bare_div_marker(first) && is_bare_div_marker(last) && !middle.is_empty()
}

/// True when a paragraph contains a continuation line that begins with a
/// fence-shape `:::` run. Issue #340: when the user forgets the blank line
/// between content and a fenced div opener, pandoc parses the whole thing
/// as one paragraph; reflowing it collapses the `:::` lines into prose and
/// destroys the visual signal of the missing blank line. Preserving source
/// linebreaks keeps the user's intent legible. (The lint rule
/// `stray-fenced-div-markers` flags the same shape diagnostically.)
fn paragraph_has_swept_fence_shape(config: &FormatContext, node: &SyntaxNode) -> bool {
    // Blockquotes rebuild their line prefixes during layout. Lazy fence
    // spellings within quote prose can be reflowed with the rest of the text.
    if !config.parser_extensions.fenced_divs
        || node
            .parent()
            .is_some_and(|parent| parent.kind() == SyntaxKind::BLOCK_QUOTE)
    {
        return false;
    }
    if node.kind() != SyntaxKind::PARAGRAPH {
        return false;
    }

    let has_triple_colon = node
        .children_with_tokens()
        .filter_map(|c| c.into_token())
        .any(|t| t.kind() == SyntaxKind::TEXT && t.text().contains(":::"));
    if !has_triple_colon {
        return false;
    }

    let text = if node
        .parent()
        .is_some_and(|parent| parent.kind() == SyntaxKind::FOOTNOTE_DEFINITION)
    {
        text_without_line_prefixes(node)
    } else {
        node.text().to_string()
    };
    let mut had_content = false;
    for line in text.split('\n') {
        let line = line.trim_end_matches('\r');
        let leading = line.bytes().take_while(|b| *b == b' ').count();
        if leading <= 3 {
            let after_ws = &line[leading..];
            if had_content && after_ws.starts_with(":::") && looks_like_div_fence_line(after_ws) {
                return true;
            }
        }
        if line.bytes().any(|b| !b.is_ascii_whitespace()) {
            had_content = true;
        }
    }
    false
}

/// Minimal recognizer for pandoc fenced div opener / closer shapes; intended
/// only for the heuristic above and for the block-boundary test in
/// `preceding_block_is_one_line`. Mirrors the parser's
/// `try_parse_div_fence_open` + `is_div_closing_fence` for the line shapes that
/// count as a fence.
pub(super) fn looks_like_div_fence_line(content: &str) -> bool {
    let colon_count = content.bytes().take_while(|b| *b == b':').count();
    if colon_count < 3 {
        return false;
    }
    let after = content[colon_count..].trim();
    if after.is_empty() {
        return true;
    }
    if let Some(rest) = after.strip_prefix('{') {
        return rest.contains('}');
    }
    let word_end = after
        .find(|c: char| c.is_whitespace() || c == ':')
        .unwrap_or(after.len());
    let (first, rest) = after.split_at(word_end);
    if first.is_empty() {
        return false;
    }
    let trailing = rest.trim();
    if trailing.is_empty() {
        return true;
    }
    trailing.chars().all(|c| c == ':') && trailing.len() >= 3
}

#[cfg(test)]
mod tests {
    use super::{
        WrapStrategy, is_atx_heading_marker_piece, is_bullet_list_marker_piece,
        is_decimal_ordered_list_marker_piece, is_definition_marker_piece,
        is_example_list_marker_piece, is_fancy_alpha_marker_piece,
        is_fancy_paren_alpha_or_roman_marker_piece, is_fancy_paren_decimal_marker_piece,
        is_fancy_roman_marker_piece, is_presentation_pause_paragraph,
        is_setext_or_thematic_marker_piece, is_tilde_fence_piece, is_unsafe_list_line_start_piece,
        wrap_text_first_fit,
    };

    #[test]
    fn presentation_pause_detector_rejects_non_pause_whitespace() {
        for input in [". . .\n\u{00a0}\n", ".\x0c.\x0c.\n"] {
            let root = panache_parser::parse(input, None);
            let paragraph = root.first_child().expect("expected a paragraph");
            assert_eq!(paragraph.kind(), super::SyntaxKind::PARAGRAPH);
            assert_eq!(paragraph.text().to_string(), input);
            assert!(!is_presentation_pause_paragraph(&paragraph), "{input:?}");
        }
    }

    #[test]
    fn wrap_text_first_fit_wraps_normally_when_marker_like_piece_isnt_forbidden() {
        let lines = wrap_text_first_fit("alpha beta (@foo-bar-123) gamma", 10);
        assert_eq!(lines, vec!["alpha beta", "(@foo-bar-123)", "gamma"]);
    }

    #[test]
    fn unsafe_line_start_rule_matches_ambiguous_markers() {
        assert!(is_example_list_marker_piece("(@foo-bar-123)", true));
        assert!(is_example_list_marker_piece("(1@foo-bar-123)", true));
        assert!(is_example_list_marker_piece("(0@)", true));
        assert!(is_example_list_marker_piece("@fig-scatter.", true));
        assert!(is_example_list_marker_piece("@user)", true));
        assert!(is_example_list_marker_piece("@.", true));
        assert!(!is_example_list_marker_piece("@fig-scatter", true));
        assert!(!is_example_list_marker_piece("@fig-scatter,", true));
        assert!(is_decimal_ordered_list_marker_piece("2018."));
        assert!(is_decimal_ordered_list_marker_piece("2)"));
        assert!(is_fancy_alpha_marker_piece("a."));
        assert!(is_fancy_alpha_marker_piece("Z)"));
        assert!(is_fancy_roman_marker_piece("iv."));
        assert!(is_fancy_roman_marker_piece("X)"));
        assert!(is_fancy_paren_decimal_marker_piece("(2)"));
        assert!(is_fancy_paren_alpha_or_roman_marker_piece("(a)"));
        assert!(is_fancy_paren_alpha_or_roman_marker_piece("(iv)"));
        assert!(is_bullet_list_marker_piece("+"));
        assert!(is_bullet_list_marker_piece("-"));
        assert!(is_bullet_list_marker_piece("*"));
        assert!(is_definition_marker_piece(":"));
        assert!(is_definition_marker_piece("~"));
        assert!(is_unsafe_list_line_start_piece("2018."));
        assert!(is_unsafe_list_line_start_piece("2)"));
        assert!(is_unsafe_list_line_start_piece("a."));
        assert!(is_unsafe_list_line_start_piece("iv."));
        assert!(is_unsafe_list_line_start_piece("(2)"));
        assert!(is_unsafe_list_line_start_piece("(a)"));
        assert!(is_unsafe_list_line_start_piece("(iv)"));
        assert!(is_unsafe_list_line_start_piece("+"));
        assert!(is_unsafe_list_line_start_piece("-"));
        assert!(is_unsafe_list_line_start_piece("*"));
        assert!(!is_unsafe_list_line_start_piece(":"));
        assert!(!is_unsafe_list_line_start_piece(":::"));
        assert!(!is_bullet_list_marker_piece("+foo"));
        assert!(!is_decimal_ordered_list_marker_piece("v2.0"));
        assert!(!is_decimal_ordered_list_marker_piece("2024.05"));
        assert!(is_tilde_fence_piece("~~~"));
        assert!(is_tilde_fence_piece("~~~~info"));
        assert!(!is_tilde_fence_piece("~~"));
    }

    #[test]
    fn atx_heading_marker_rule_matches_hash_runs() {
        assert!(is_atx_heading_marker_piece("#"));
        assert!(is_atx_heading_marker_piece("######"));
        assert!(!is_atx_heading_marker_piece("#######"));
        assert!(!is_atx_heading_marker_piece("#foo"));
        assert!(!is_atx_heading_marker_piece(""));
    }

    #[test]
    fn setext_thematic_marker_rule_matches_dash_and_equals_runs() {
        assert!(is_setext_or_thematic_marker_piece("="));
        assert!(is_setext_or_thematic_marker_piece("==="));
        assert!(is_setext_or_thematic_marker_piece("-"));
        assert!(is_setext_or_thematic_marker_piece("---"));
        assert!(!is_setext_or_thematic_marker_piece("=-="));
        assert!(!is_setext_or_thematic_marker_piece("--x"));
        assert!(!is_setext_or_thematic_marker_piece(""));
    }

    #[test]
    fn paragraph_reflow_unsafe_start_guard_is_gated_by_extension() {
        let parser_cfg = crate::config::ParserExtensions::for_flavor(crate::config::Flavor::Pandoc);
        let config_disabled = crate::config::Config {
            parser_extensions: parser_cfg.clone(),
            ..crate::config::Config::default()
        };
        let options_disabled = WrapStrategy::ParagraphReflow.options(&config_disabled, &[80]);
        assert!(!options_disabled.line_start.avoid_unsafe_line_start);
        assert!(!options_disabled.line_start.avoid_blockquote_line_start);

        let mut parser_cfg_enabled = parser_cfg;
        parser_cfg_enabled.lists_without_preceding_blankline = true;
        parser_cfg_enabled.blank_before_blockquote = false;
        let config_enabled = crate::config::Config {
            parser_extensions: parser_cfg_enabled,
            ..crate::config::Config::default()
        };
        let options_enabled = WrapStrategy::ParagraphReflow.options(&config_enabled, &[80]);
        assert!(options_enabled.line_start.avoid_unsafe_line_start);
        assert!(options_enabled.line_start.avoid_blockquote_line_start);
    }

    #[test]
    fn paragraph_reflow_unsafe_start_guard_enabled_for_commonmark_dialect() {
        let flavor = crate::config::Flavor::Gfm;
        let config = crate::config::Config {
            flavor,
            parser_extensions: crate::config::ParserExtensions::for_flavor(flavor),
            ..crate::config::Config::default()
        };
        assert!(!config.parser_extensions.lists_without_preceding_blankline);
        let options = WrapStrategy::ParagraphReflow.options(&config, &[80]);
        assert!(options.line_start.avoid_unsafe_line_start);
    }

    #[test]
    fn paragraph_sentence_guards_are_unconditional() {
        let flavor = crate::config::Flavor::Pandoc;
        let mut ext = crate::config::ParserExtensions::for_flavor(flavor);
        ext.blank_before_blockquote = true;
        let config = crate::config::Config {
            parser_extensions: ext,
            ..crate::config::Config::default()
        };
        for strategy in [
            WrapStrategy::ParagraphSentence,
            WrapStrategy::ParagraphSemantic,
        ] {
            let options = strategy.options(&config, &[]);
            assert!(options.line_start.avoid_unsafe_line_start);
            assert!(options.line_start.avoid_blockquote_line_start);
            assert!(options.line_start.avoid_heading_line_start);
        }
    }
}
