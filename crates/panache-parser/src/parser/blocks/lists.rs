use crate::options::ParserOptions;
use crate::syntax::{ExampleListMarker, SyntaxKind};
use rowan::GreenNodeBuilder;

use crate::parser::utils::container_stack::{leading_indent, leading_indent_from};
use crate::parser::utils::helpers::trim_end_newlines;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum ListMarker {
    Bullet(char),
    Ordered(OrderedMarker),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum OrderedMarker {
    Decimal {
        number: String,
        style: ListDelimiter,
    },
    Hash,
    LowerAlpha {
        letter: char,
        style: ListDelimiter,
    },
    UpperAlpha {
        letter: char,
        style: ListDelimiter,
    },
    LowerRoman {
        numeral: String,
        style: ListDelimiter,
    },
    UpperRoman {
        numeral: String,
        style: ListDelimiter,
    },
    Example {
        start_number: Option<usize>,
        label: Option<String>,
        style: ListDelimiter,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ListDelimiter {
    Period,
    RightParen,
    Parens,
}

/// Context hint for marker detection: the kind of open alphabetic list (if
/// any) at the candidate line's indent column. Used to disambiguate
/// single-letter Roman candidates {i,v,x,I,V,X} from their letter
/// interpretation in Pandoc-dialect input. Pandoc parses `a. … h. … i. … j.`
/// as a single LowerAlpha list (the `i.` after the blank line continues as
/// the letter `i`, not as Roman numeral 1). Marker detection needs this
/// signal to make that classification in a single pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum OpenListHint {
    #[default]
    None,
    LowerAlpha,
    UpperAlpha,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ListMarkerMatch {
    pub(crate) marker: ListMarker,
    pub(crate) marker_len: usize,
    pub(crate) spaces_after_cols: usize,
    pub(crate) spaces_after_bytes: usize,
}

/// Parse a Roman numeral (lower or upper case).
/// Returns the byte-length of the numeral if valid, None otherwise.
///
/// Byte-level and allocation-free. Callers (`try_parse_list_marker` for
/// fancy-list ordering) hit this on every line, so the prior path —
/// `to_uppercase` String + repeated `Vec<char>::collect` + an always-
/// allocated `String` return — was a profile hotspot. All Roman numeral
/// chars are ASCII; map to canonical-upper byte via `b & !0x20` and
/// validate without heap traffic. Callers slice the original input
/// only on a confirmed full match (when the trailing `.` / `)` is
/// also present), so the `String` cost is moved off the no-match path.
fn try_parse_roman_numeral(text: &str, uppercase: bool) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut count = 0usize;
    while count < bytes.len() {
        let b = bytes[count];
        let valid = if uppercase {
            matches!(b, b'I' | b'V' | b'X' | b'L' | b'C' | b'D' | b'M')
        } else {
            matches!(b, b'i' | b'v' | b'x' | b'l' | b'c' | b'd' | b'm')
        };
        if !valid {
            break;
        }
        count += 1;
    }

    if count == 0 {
        return None;
    }

    if count == 1 {
        let upper = bytes[0] & !0x20;
        if !matches!(upper, b'I' | b'V' | b'X') {
            return None;
        }
    }

    let mut run_byte = 0u8;
    let mut run_len = 0usize;
    for &b in &bytes[..count] {
        let upper = b & !0x20;
        if upper == run_byte {
            run_len += 1;
        } else {
            run_byte = upper;
            run_len = 1;
        }
        if (run_len > 3 && matches!(upper, b'I' | b'X' | b'C'))
            || (run_len > 1 && matches!(upper, b'V' | b'L' | b'D'))
        {
            return None;
        }
    }

    fn val(upper: u8) -> u32 {
        match upper {
            b'I' => 1,
            b'V' => 5,
            b'X' => 10,
            b'L' => 50,
            b'C' => 100,
            b'D' => 500,
            b'M' => 1000,
            _ => 0,
        }
    }
    for i in 0..count.saturating_sub(1) {
        let curr = bytes[i] & !0x20;
        let next = bytes[i + 1] & !0x20;
        let cv = val(curr);
        let nv = val(next);
        if cv < nv {
            match (curr, next) {
                (b'I', b'V') | (b'I', b'X') => {}
                (b'X', b'L') | (b'X', b'C') => {}
                (b'C', b'D') | (b'C', b'M') => {}
                _ => return None,
            }
        }
    }
    Some(count)
}

/// Compute (spaces_after_cols, spaces_after_bytes) for a
/// post-marker string starting at column `marker_end_col` of the source line.
///
/// Implements CommonMark §5.2 rule #2: when the effective column-width of the
/// post-marker whitespace (counted with tabs expanding from `marker_end_col`)
/// is ≥ 5 and there is non-empty content after it, the list item's content
/// column is `marker_end_col + 1` (the marker plus exactly one — possibly
/// virtual — space). The surplus whitespace is left in the post-marker text
/// so block-level dispatch can recognize it as an indented code block.
///
/// In the rule case, when the first byte is a tab whose source-column span
/// exceeds 1, no bytes are consumed and the tab stays in the content.
pub(in crate::parser) fn marker_spaces_after(
    after_marker: &str,
    marker_end_col: usize,
) -> (usize, usize) {
    let (effective_cols, n_bytes) = leading_indent_from(after_marker, marker_end_col);
    let after_ws = &after_marker[n_bytes..];
    let has_content = !trim_end_newlines(after_ws).is_empty();
    if has_content && effective_cols >= 5 {
        let bytes = match after_marker.as_bytes().first() {
            Some(b' ') => 1,
            Some(b'\t') => {
                let span = 4 - (marker_end_col % 4);
                if span == 1 { 1 } else { 0 }
            }
            _ => 0,
        };
        (1, bytes)
    } else {
        (effective_cols, n_bytes)
    }
}

/// Pandoc-dialect single-pass disambiguation: when a single-letter Roman
/// candidate `{i,v,x}` / `{I,V,X}` would shadow an open same-case alpha
/// list, reject the Roman classification so detection falls through to the
/// alpha branch. `numeral_bytes` is the buffer the Roman parser just
/// validated; `len` is its byte-length. The check fires only for `len == 1`
/// (multi-character romans like `ii.` are unambiguously Roman) and only in
/// Pandoc dialect.
fn single_char_roman_shadowed_by_alpha(
    numeral_bytes: &[u8],
    len: usize,
    uppercase: bool,
    hint: OpenListHint,
    dialect: crate::Dialect,
) -> bool {
    if dialect != crate::Dialect::Pandoc || len != 1 {
        return false;
    }
    match (uppercase, hint) {
        (false, OpenListHint::LowerAlpha) => {
            matches!(numeral_bytes[0], b'i' | b'v' | b'x')
        }
        (true, OpenListHint::UpperAlpha) => {
            matches!(numeral_bytes[0], b'I' | b'V' | b'X')
        }
        _ => false,
    }
}

/// The `ParserOptions` bits [`try_parse_list_marker_with`] reads,
/// separated out so consumers without config access at call time (the
/// container-prefix line-run terminator) can capture them up front.
/// Never reconstruct a synthetic `ParserOptions` for this: a future
/// config read inside marker detection would silently see defaults.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ListMarkerDetect {
    pub(crate) fancy_lists: bool,
    pub(crate) example_lists: bool,
    pub(crate) example_list_resets: bool,
    pub(crate) dialect: crate::Dialect,
}

impl ListMarkerDetect {
    pub(crate) fn from_options(config: &ParserOptions) -> Self {
        Self {
            fancy_lists: config.extensions.fancy_lists,
            example_lists: config.extensions.example_lists,
            example_list_resets: config.pandoc_compat.supports_example_list_resets(),
            dialect: config.dialect,
        }
    }
}

/// Whether this line can start an ordered list under these parser options.
pub fn starts_with_ordered_list_marker(line: &str, config: &ParserOptions) -> bool {
    try_parse_list_marker(line, config, OpenListHint::None)
        .is_some_and(|first| matches!(first.marker, ListMarker::Ordered(_)))
}

pub(crate) fn try_parse_list_marker(
    line: &str,
    config: &ParserOptions,
    open_alpha_hint: OpenListHint,
) -> Option<ListMarkerMatch> {
    try_parse_list_marker_with(
        line,
        ListMarkerDetect::from_options(config),
        open_alpha_hint,
    )
}

pub(crate) fn try_parse_list_marker_with(
    line: &str,
    detect: ListMarkerDetect,
    open_alpha_hint: OpenListHint,
) -> Option<ListMarkerMatch> {
    let line = trim_end_newlines(line);
    let (indent, indent_bytes) = leading_indent(line);
    parse_list_marker_at_indent(&line[indent_bytes..], indent, detect, open_alpha_hint)
}

pub(in crate::parser) fn try_parse_list_marker_at_indent(
    line: &str,
    indent: usize,
    config: &ParserOptions,
    open_alpha_hint: OpenListHint,
) -> Option<ListMarkerMatch> {
    parse_list_marker_at_indent(
        trim_end_newlines(line).trim_start_matches([' ', '\t']),
        indent,
        ListMarkerDetect::from_options(config),
        open_alpha_hint,
    )
}

fn parse_list_marker_at_indent(
    trimmed: &str,
    _indent_cols: usize,
    detect: ListMarkerDetect,
    open_alpha_hint: OpenListHint,
) -> Option<ListMarkerMatch> {
    if crate::parser::blocks::horizontal_rules::try_parse_horizontal_rule(trimmed).is_some() {
        return None;
    }

    if let Some(ch) = trimmed.chars().next()
        && matches!(ch, '*' | '+' | '-')
    {
        let after_marker = &trimmed[1..];

        let trimmed_after = after_marker.trim_start();
        let is_task = trimmed_after.starts_with('[')
            && trimmed_after.len() >= 3
            && matches!(
                trimmed_after.chars().nth(1),
                Some(' ') | Some('x') | Some('X')
            )
            && trimmed_after.chars().nth(2) == Some(']');

        if after_marker.starts_with(' ')
            || after_marker.starts_with('\t')
            || after_marker.is_empty()
            || (detect.dialect == crate::Dialect::Pandoc && is_task)
        {
            let (spaces_after_cols, spaces_after_bytes) =
                marker_spaces_after(after_marker, _indent_cols + 1);
            return Some(ListMarkerMatch {
                marker: ListMarker::Bullet(ch),
                marker_len: 1,
                spaces_after_cols,
                spaces_after_bytes,
            });
        }
    }

    if detect.fancy_lists
        && let Some(after_marker) = trimmed.strip_prefix("#.")
        && (after_marker.starts_with(' ')
            || after_marker.starts_with('\t')
            || after_marker.is_empty())
    {
        let (spaces_after_cols, spaces_after_bytes) =
            marker_spaces_after(after_marker, _indent_cols + 2);
        return Some(ListMarkerMatch {
            marker: ListMarker::Ordered(OrderedMarker::Hash),
            marker_len: 2,
            spaces_after_cols,
            spaces_after_bytes,
        });
    }

    if detect.example_lists
        && (trimmed.starts_with(['(', '@'])
            || (detect.example_list_resets
                && trimmed.as_bytes().first().is_some_and(u8::is_ascii_digit)))
        && let Some(marker) = trimmed.split_ascii_whitespace().next()
        && let Some(example) = ExampleListMarker::parse(marker)
        && (detect.example_list_resets || marker.trim_start_matches('(').starts_with('@'))
    {
        let marker_len = marker.len();
        let style = if marker.starts_with('(') {
            ListDelimiter::Parens
        } else if marker.ends_with('.') {
            ListDelimiter::Period
        } else {
            ListDelimiter::RightParen
        };
        let after_marker = &trimmed[marker_len..];
        if after_marker.starts_with(' ')
            || after_marker.starts_with('\t')
            || after_marker.is_empty()
        {
            let (spaces_after_cols, spaces_after_bytes) =
                marker_spaces_after(after_marker, _indent_cols + marker_len);
            return Some(ListMarkerMatch {
                marker: ListMarker::Ordered(OrderedMarker::Example {
                    start_number: example.start_number,
                    label: (!example.label.is_empty()).then(|| example.label.to_string()),
                    style,
                }),
                marker_len,
                spaces_after_cols,
                spaces_after_bytes,
            });
        }
    }

    if let Some(rest) = trimmed.strip_prefix('(') {
        if detect.fancy_lists {
            let digit_count = rest.chars().take_while(|c| c.is_ascii_digit()).count();
            if digit_count > 0
                && rest.len() > digit_count
                && rest.chars().nth(digit_count) == Some(')')
            {
                let number = &rest[..digit_count];
                let after_marker = &rest[digit_count + 1..];
                if after_marker.starts_with(' ')
                    || after_marker.starts_with('\t')
                    || after_marker.is_empty()
                {
                    let marker_len = 2 + digit_count;
                    let (spaces_after_cols, spaces_after_bytes) =
                        marker_spaces_after(after_marker, _indent_cols + marker_len);
                    return Some(ListMarkerMatch {
                        marker: ListMarker::Ordered(OrderedMarker::Decimal {
                            number: number.to_string(),
                            style: ListDelimiter::Parens,
                        }),
                        marker_len,
                        spaces_after_cols,
                        spaces_after_bytes,
                    });
                }
            }
        }

        if detect.fancy_lists {
            if let Some(len) = try_parse_roman_numeral(rest, false)
                && rest.len() > len
                && rest.as_bytes()[len] == b')'
                && !single_char_roman_shadowed_by_alpha(
                    rest.as_bytes(),
                    len,
                    false,
                    open_alpha_hint,
                    detect.dialect,
                )
            {
                let after_marker = &rest[len + 1..];
                if after_marker.starts_with(' ')
                    || after_marker.starts_with('\t')
                    || after_marker.is_empty()
                {
                    let marker_len = len + 2;
                    let (spaces_after_cols, spaces_after_bytes) =
                        marker_spaces_after(after_marker, _indent_cols + marker_len);
                    return Some(ListMarkerMatch {
                        marker: ListMarker::Ordered(OrderedMarker::LowerRoman {
                            numeral: rest[..len].to_string(),
                            style: ListDelimiter::Parens,
                        }),
                        marker_len,
                        spaces_after_cols,
                        spaces_after_bytes,
                    });
                }
            }

            if let Some(len) = try_parse_roman_numeral(rest, true)
                && rest.len() > len
                && rest.as_bytes()[len] == b')'
                && !single_char_roman_shadowed_by_alpha(
                    rest.as_bytes(),
                    len,
                    true,
                    open_alpha_hint,
                    detect.dialect,
                )
            {
                let after_marker = &rest[len + 1..];
                if after_marker.starts_with(' ')
                    || after_marker.starts_with('\t')
                    || after_marker.is_empty()
                {
                    let marker_len = len + 2;
                    let (spaces_after_cols, spaces_after_bytes) =
                        marker_spaces_after(after_marker, _indent_cols + marker_len);
                    return Some(ListMarkerMatch {
                        marker: ListMarker::Ordered(OrderedMarker::UpperRoman {
                            numeral: rest[..len].to_string(),
                            style: ListDelimiter::Parens,
                        }),
                        marker_len,
                        spaces_after_cols,
                        spaces_after_bytes,
                    });
                }
            }

            if let Some(ch) = rest.chars().next()
                && ch.is_ascii_lowercase()
                && rest.len() > 1
                && rest.chars().nth(1) == Some(')')
            {
                let after_marker = &rest[2..];
                if after_marker.starts_with(' ')
                    || after_marker.starts_with('\t')
                    || after_marker.is_empty()
                {
                    let (spaces_after_cols, spaces_after_bytes) =
                        marker_spaces_after(after_marker, _indent_cols + 3);
                    return Some(ListMarkerMatch {
                        marker: ListMarker::Ordered(OrderedMarker::LowerAlpha {
                            letter: ch,
                            style: ListDelimiter::Parens,
                        }),
                        marker_len: 3,
                        spaces_after_cols,
                        spaces_after_bytes,
                    });
                }
            }

            if let Some(ch) = rest.chars().next()
                && ch.is_ascii_uppercase()
                && rest.len() > 1
                && rest.chars().nth(1) == Some(')')
            {
                let after_marker = &rest[2..];
                if after_marker.starts_with(' ')
                    || after_marker.starts_with('\t')
                    || after_marker.is_empty()
                {
                    let (spaces_after_cols, spaces_after_bytes) =
                        marker_spaces_after(after_marker, _indent_cols + 3);
                    return Some(ListMarkerMatch {
                        marker: ListMarker::Ordered(OrderedMarker::UpperAlpha {
                            letter: ch,
                            style: ListDelimiter::Parens,
                        }),
                        marker_len: 3,
                        spaces_after_cols,
                        spaces_after_bytes,
                    });
                }
            }
        }
    }

    let digit_count = trimmed.chars().take_while(|c| c.is_ascii_digit()).count();
    if digit_count > 0 && trimmed.len() > digit_count {
        if detect.dialect == crate::Dialect::CommonMark && digit_count > 9 {
            return None;
        }

        let number = &trimmed[..digit_count];
        let delim = trimmed.chars().nth(digit_count);

        let (style, marker_len) = match delim {
            Some('.') => (ListDelimiter::Period, digit_count + 1),
            Some(')') => (ListDelimiter::RightParen, digit_count + 1),
            _ => return None,
        };
        if style == ListDelimiter::RightParen
            && !detect.fancy_lists
            && detect.dialect != crate::Dialect::CommonMark
        {
            return None;
        }

        let after_marker = &trimmed[marker_len..];
        if after_marker.starts_with(' ')
            || after_marker.starts_with('\t')
            || after_marker.is_empty()
        {
            let (spaces_after_cols, spaces_after_bytes) =
                marker_spaces_after(after_marker, _indent_cols + marker_len);
            return Some(ListMarkerMatch {
                marker: ListMarker::Ordered(OrderedMarker::Decimal {
                    number: number.to_string(),
                    style,
                }),
                marker_len,
                spaces_after_cols,
                spaces_after_bytes,
            });
        }
    }

    if detect.fancy_lists {
        if let Some(len) = try_parse_roman_numeral(trimmed, false)
            && trimmed.len() > len
            && let delim = trimmed.as_bytes()[len]
            && (delim == b'.' || delim == b')')
            && !single_char_roman_shadowed_by_alpha(
                trimmed.as_bytes(),
                len,
                false,
                open_alpha_hint,
                detect.dialect,
            )
        {
            let style = if delim == b'.' {
                ListDelimiter::Period
            } else {
                ListDelimiter::RightParen
            };
            let marker_len = len + 1;

            let after_marker = &trimmed[marker_len..];
            if after_marker.starts_with(' ')
                || after_marker.starts_with('\t')
                || after_marker.is_empty()
            {
                let (spaces_after_cols, spaces_after_bytes) =
                    marker_spaces_after(after_marker, _indent_cols + marker_len);
                return Some(ListMarkerMatch {
                    marker: ListMarker::Ordered(OrderedMarker::LowerRoman {
                        numeral: trimmed[..len].to_string(),
                        style,
                    }),
                    marker_len,
                    spaces_after_cols,
                    spaces_after_bytes,
                });
            }
        }

        if let Some(len) = try_parse_roman_numeral(trimmed, true)
            && trimmed.len() > len
            && let delim = trimmed.as_bytes()[len]
            && (delim == b'.' || delim == b')')
            && !single_char_roman_shadowed_by_alpha(
                trimmed.as_bytes(),
                len,
                true,
                open_alpha_hint,
                detect.dialect,
            )
        {
            let style = if delim == b'.' {
                ListDelimiter::Period
            } else {
                ListDelimiter::RightParen
            };
            let marker_len = len + 1;

            let after_marker = &trimmed[marker_len..];
            let min_spaces = if delim == b'.' && len == 1 { 2 } else { 1 };
            let (effective_cols, padding_bytes) =
                leading_indent_from(after_marker, _indent_cols + marker_len);

            if padding_bytes == after_marker.len() || effective_cols >= min_spaces {
                let (spaces_after_cols, spaces_after_bytes) =
                    marker_spaces_after(after_marker, _indent_cols + marker_len);
                return Some(ListMarkerMatch {
                    marker: ListMarker::Ordered(OrderedMarker::UpperRoman {
                        numeral: trimmed[..len].to_string(),
                        style,
                    }),
                    marker_len,
                    spaces_after_cols,
                    spaces_after_bytes,
                });
            }
        }

        if let Some(ch) = trimmed.chars().next()
            && ch.is_ascii_lowercase()
            && trimmed.len() > 1
            && let Some(delim) = trimmed.chars().nth(1)
            && (delim == '.' || delim == ')')
        {
            let style = if delim == '.' {
                ListDelimiter::Period
            } else {
                ListDelimiter::RightParen
            };
            let marker_len = 2;

            let after_marker = &trimmed[marker_len..];
            if after_marker.starts_with(' ')
                || after_marker.starts_with('\t')
                || after_marker.is_empty()
            {
                let (spaces_after_cols, spaces_after_bytes) =
                    marker_spaces_after(after_marker, _indent_cols + marker_len);
                return Some(ListMarkerMatch {
                    marker: ListMarker::Ordered(OrderedMarker::LowerAlpha { letter: ch, style }),
                    marker_len,
                    spaces_after_cols,
                    spaces_after_bytes,
                });
            }
        }

        if let Some(ch) = trimmed.chars().next()
            && ch.is_ascii_uppercase()
            && trimmed.len() > 1
            && let Some(delim) = trimmed.chars().nth(1)
            && (delim == '.' || delim == ')')
        {
            let style = if delim == '.' {
                ListDelimiter::Period
            } else {
                ListDelimiter::RightParen
            };
            let marker_len = 2;

            let after_marker = &trimmed[marker_len..];
            let min_spaces = if delim == '.' { 2 } else { 1 };
            let (effective_cols, padding_bytes) =
                leading_indent_from(after_marker, _indent_cols + marker_len);

            // Only nonempty items require padding between the marker and content.
            if padding_bytes == after_marker.len() || effective_cols >= min_spaces {
                let (spaces_after_cols, spaces_after_bytes) =
                    marker_spaces_after(after_marker, _indent_cols + marker_len);
                return Some(ListMarkerMatch {
                    marker: ListMarker::Ordered(OrderedMarker::UpperAlpha { letter: ch, style }),
                    marker_len,
                    spaces_after_cols,
                    spaces_after_bytes,
                });
            }
        }
    }

    None
}

pub(crate) fn markers_match(a: &ListMarker, b: &ListMarker, dialect: crate::Dialect) -> bool {
    match (a, b) {
        (ListMarker::Bullet(ca), ListMarker::Bullet(cb)) => match dialect {
            crate::Dialect::CommonMark => ca == cb,
            _ => true,
        },
        (ListMarker::Ordered(OrderedMarker::Hash), ListMarker::Ordered(OrderedMarker::Hash)) => {
            true
        }
        (
            ListMarker::Ordered(OrderedMarker::Decimal { style: s1, .. }),
            ListMarker::Ordered(OrderedMarker::Decimal { style: s2, .. }),
        ) => s1 == s2,
        (
            ListMarker::Ordered(OrderedMarker::LowerAlpha { style: s1, .. }),
            ListMarker::Ordered(OrderedMarker::LowerAlpha { style: s2, .. }),
        ) => s1 == s2,
        (
            ListMarker::Ordered(OrderedMarker::UpperAlpha { style: s1, .. }),
            ListMarker::Ordered(OrderedMarker::UpperAlpha { style: s2, .. }),
        ) => s1 == s2,
        (
            ListMarker::Ordered(OrderedMarker::LowerRoman { style: s1, .. }),
            ListMarker::Ordered(OrderedMarker::LowerRoman { style: s2, .. }),
        ) => s1 == s2,
        (
            ListMarker::Ordered(OrderedMarker::UpperRoman { style: s1, .. }),
            ListMarker::Ordered(OrderedMarker::UpperRoman { style: s2, .. }),
        ) => s1 == s2,
        (
            ListMarker::Ordered(OrderedMarker::Example { style: s1, .. }),
            ListMarker::Ordered(OrderedMarker::Example { style: s2, .. }),
        ) => s1 == s2,
        _ => false,
    }
}

/// One tab stop: the indentation (in columns) required for list continuation
/// paragraphs and nested lists under the `four_space_rule` extension
/// (pandoc <= 2.0 list semantics).
const FOUR_SPACE_RULE_COLS: usize = 4;

/// Column at which a list item's content logically begins. This is the
/// threshold used downstream for continuation/nesting classification and for
/// stripping the leading indent off continuation lines.
///
/// By default it lines up with the first non-space character after the marker
/// (CommonMark / pandoc default). Under the `four_space_rule` extension it is a
/// flat one-tab-width per nesting level, independent of marker width — so a
/// `100.` marker still requires four-space continuation, not six.
pub(in crate::parser) fn list_item_content_col(
    indent_cols: usize,
    marker_len: usize,
    spaces_after_cols: usize,
    config: &ParserOptions,
) -> usize {
    if config.extensions.four_space_rule {
        indent_cols + FOUR_SPACE_RULE_COLS
    } else {
        indent_cols + marker_len + spaces_after_cols
    }
}

pub(in crate::parser) fn emit_list_item_with_checkbox(
    builder: &mut GreenNodeBuilder<'static>,
    line: &str,
    marker: &ListMarkerMatch,
    claim_task_checkbox: bool,
) {
    let (_, indent_bytes) = leading_indent(line);
    builder.start_node(SyntaxKind::LIST_ITEM.into());

    if indent_bytes > 0 {
        builder.token(SyntaxKind::WHITESPACE.into(), &line[..indent_bytes]);
    }

    let marker_text = &line[indent_bytes..indent_bytes + marker.marker_len];
    builder.token(SyntaxKind::LIST_MARKER.into(), marker_text);

    if marker.spaces_after_bytes > 0 {
        let space_start = indent_bytes + marker.marker_len;
        let space_end = space_start + marker.spaces_after_bytes;
        if space_end <= line.len() {
            builder.token(SyntaxKind::WHITESPACE.into(), &line[space_start..space_end]);
        }
    }

    let content_start = indent_bytes + marker.marker_len + marker.spaces_after_bytes;
    let rest = &line[content_start..];
    if claim_task_checkbox && is_task_checkbox(rest) {
        builder.token(SyntaxKind::TASK_CHECKBOX.into(), &rest[..3]);
    }
}

/// Whether the item content starts with a task-list checkbox.
///
/// Pandoc converts task markers *after* inline parsing
/// (`taskListItemFromAscii` in `Text.Pandoc.Shared`), matching only the inline
/// sequence `Str "[x]" : Space : rest`. So the marker needs a literal space or
/// tab on the same line, followed by something. `- [x]` on its own is the
/// bracket-shape pattern `[x]`, not a checkbox, and `- [x]\n  foo` yields a
/// `SoftBreak` rather than a `Space`, so it isn't one either. (GFM's spec is
/// laxer about the continuation-line form; we follow pandoc.)
pub(in crate::parser) fn is_task_checkbox(rest: &str) -> bool {
    if !(rest.starts_with("[ ]") || rest.starts_with("[x]") || rest.starts_with("[X]")) {
        return false;
    }
    let after = &rest[3..];
    after.starts_with([' ', '\t'])
        && after
            .split('\n')
            .next()
            .is_some_and(|line| !line.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::ParserOptions;

    #[test]
    fn detects_bullet_markers() {
        let config = ParserOptions::default();
        assert!(try_parse_list_marker("* item", &config, OpenListHint::None).is_some());
        assert!(try_parse_list_marker("*\titem", &config, OpenListHint::None).is_some());
    }

    #[test]
    fn detects_fancy_alpha_markers() {
        let mut config = ParserOptions::default();
        config.extensions.fancy_lists = true;

        assert!(
            try_parse_list_marker("a. item", &config, OpenListHint::None).is_some(),
            "a. should parse"
        );
        assert!(
            try_parse_list_marker("b. item", &config, OpenListHint::None).is_some(),
            "b. should parse"
        );
        assert!(
            try_parse_list_marker("c. item", &config, OpenListHint::None).is_some(),
            "c. should parse"
        );

        assert!(
            try_parse_list_marker("a) item", &config, OpenListHint::None).is_some(),
            "a) should parse"
        );
        assert!(
            try_parse_list_marker("b) item", &config, OpenListHint::None).is_some(),
            "b) should parse"
        );
    }

    #[test]
    fn uppercase_fancy_markers_only_require_padding_before_content() {
        let config = ParserOptions::default();
        for line in ["A.", "A. \n", "A.\t\r\n", "A)", "A.  item"] {
            let marker = try_parse_list_marker(line, &config, OpenListHint::None);
            assert!(
                matches!(
                    marker.map(|matched| matched.marker),
                    Some(ListMarker::Ordered(OrderedMarker::UpperAlpha { .. }))
                ),
                "{line:?}"
            );
        }
        assert!(try_parse_list_marker("A. item", &config, OpenListHint::None).is_none());
        assert!(matches!(
            try_parse_list_marker("I. \n", &config, OpenListHint::None)
                .map(|matched| matched.marker),
            Some(ListMarker::Ordered(OrderedMarker::UpperRoman { .. }))
        ));
    }

    #[test]
    fn single_letter_i_classified_as_alpha_with_lower_alpha_hint() {
        let config = ParserOptions::default(); // Pandoc + fancy_lists
        let m = try_parse_list_marker("i. foo", &config, OpenListHint::LowerAlpha).unwrap();
        assert!(
            matches!(
                m.marker,
                ListMarker::Ordered(OrderedMarker::LowerAlpha { letter: 'i', .. })
            ),
            "i. should classify as LowerAlpha when a LowerAlpha list is open: got {:?}",
            m.marker
        );
    }

    #[test]
    fn single_letter_i_classified_as_roman_with_no_hint() {
        let config = ParserOptions::default();
        let m = try_parse_list_marker("i. foo", &config, OpenListHint::None).unwrap();
        assert!(
            matches!(
                m.marker,
                ListMarker::Ordered(OrderedMarker::LowerRoman { .. })
            ),
            "i. should classify as LowerRoman with no hint: got {:?}",
            m.marker
        );
    }

    #[test]
    fn multichar_roman_ignores_hint() {
        let config = ParserOptions::default();
        let m = try_parse_list_marker("ii. foo", &config, OpenListHint::LowerAlpha).unwrap();
        assert!(
            matches!(
                m.marker,
                ListMarker::Ordered(OrderedMarker::LowerRoman { .. })
            ),
            "ii. must stay LowerRoman regardless of hint: got {:?}",
            m.marker
        );
    }

    #[test]
    fn hint_ignored_in_commonmark_dialect() {
        let config = ParserOptions {
            dialect: crate::Dialect::CommonMark,
            extensions: crate::options::Extensions {
                fancy_lists: false,
                ..Default::default()
            },
            ..Default::default()
        };
        assert!(
            try_parse_list_marker("i. foo", &config, OpenListHint::LowerAlpha).is_none(),
            "i. should not parse as a list marker under CommonMark"
        );
    }

    #[test]
    fn uppercase_i_classified_as_alpha_with_upper_alpha_hint() {
        let config = ParserOptions::default();
        let m = try_parse_list_marker("I.  foo", &config, OpenListHint::UpperAlpha).unwrap();
        assert!(
            matches!(
                m.marker,
                ListMarker::Ordered(OrderedMarker::UpperAlpha { letter: 'I', .. })
            ),
            "I. should classify as UpperAlpha when an UpperAlpha list is open: got {:?}",
            m.marker
        );
    }

    #[test]
    fn lowercase_hint_does_not_shadow_uppercase_candidate() {
        let config = ParserOptions::default();
        let m = try_parse_list_marker("I.  foo", &config, OpenListHint::LowerAlpha).unwrap();
        assert!(
            matches!(
                m.marker,
                ListMarker::Ordered(OrderedMarker::UpperRoman { .. })
            ),
            "I. + LowerAlpha hint must stay UpperRoman (case mismatch): got {:?}",
            m.marker
        );
    }

    #[test]
    fn parenthesized_single_letter_i_obeys_hint() {
        let config = ParserOptions::default();
        let m = try_parse_list_marker("(i) foo", &config, OpenListHint::LowerAlpha).unwrap();
        assert!(
            matches!(
                m.marker,
                ListMarker::Ordered(OrderedMarker::LowerAlpha { letter: 'i', .. })
            ),
            "(i) should classify as LowerAlpha when a LowerAlpha list is open: got {:?}",
            m.marker
        );
    }
}

#[test]
fn markers_match_fancy_lists() {
    use ListDelimiter::*;
    use ListMarker::*;
    use OrderedMarker::*;

    let a_period = Ordered(LowerAlpha {
        letter: 'a',
        style: Period,
    });
    let b_period = Ordered(LowerAlpha {
        letter: 'b',
        style: Period,
    });
    assert!(
        markers_match(&a_period, &b_period, crate::Dialect::Pandoc),
        "a. and b. should match"
    );

    let i_period = Ordered(LowerRoman {
        numeral: "i".to_string(),
        style: Period,
    });
    let ii_period = Ordered(LowerRoman {
        numeral: "ii".to_string(),
        style: Period,
    });
    assert!(
        markers_match(&i_period, &ii_period, crate::Dialect::Pandoc),
        "i. and ii. should match"
    );

    let a_paren = Ordered(LowerAlpha {
        letter: 'a',
        style: RightParen,
    });
    assert!(
        !markers_match(&a_period, &a_paren, crate::Dialect::Pandoc),
        "a. and a) should not match"
    );
}

#[test]
fn markers_match_bullet_dialect_split() {
    use ListMarker::*;
    assert!(markers_match(
        &Bullet('-'),
        &Bullet('+'),
        crate::Dialect::Pandoc
    ));
    assert!(markers_match(
        &Bullet('-'),
        &Bullet('-'),
        crate::Dialect::CommonMark
    ));
    assert!(!markers_match(
        &Bullet('-'),
        &Bullet('+'),
        crate::Dialect::CommonMark
    ));
    assert!(!markers_match(
        &Bullet('*'),
        &Bullet('-'),
        crate::Dialect::CommonMark
    ));
}

#[test]
fn detects_complex_roman_numerals() {
    let mut config = ParserOptions::default();
    config.extensions.fancy_lists = true;

    assert!(
        try_parse_list_marker("iv. item", &config, OpenListHint::None).is_some(),
        "iv. should parse"
    );
    assert!(
        try_parse_list_marker("v. item", &config, OpenListHint::None).is_some(),
        "v. should parse"
    );
    assert!(
        try_parse_list_marker("vi. item", &config, OpenListHint::None).is_some(),
        "vi. should parse"
    );
    assert!(
        try_parse_list_marker("vii. item", &config, OpenListHint::None).is_some(),
        "vii. should parse"
    );
    assert!(
        try_parse_list_marker("viii. item", &config, OpenListHint::None).is_some(),
        "viii. should parse"
    );
    assert!(
        try_parse_list_marker("ix. item", &config, OpenListHint::None).is_some(),
        "ix. should parse"
    );
    assert!(
        try_parse_list_marker("x. item", &config, OpenListHint::None).is_some(),
        "x. should parse"
    );
}

#[test]
fn detects_example_list_markers() {
    let mut config = ParserOptions::default();
    config.extensions.example_lists = true;

    assert!(
        try_parse_list_marker("(@) item", &config, OpenListHint::None).is_some(),
        "(@) should parse"
    );

    assert!(
        try_parse_list_marker("(@foo) item", &config, OpenListHint::None).is_some(),
        "(@foo) should parse"
    );
    assert!(
        try_parse_list_marker("(@my_label) item", &config, OpenListHint::None).is_some(),
        "(@my_label) should parse"
    );
    assert!(
        try_parse_list_marker("(@test-123) item", &config, OpenListHint::None).is_some(),
        "(@test-123) should parse"
    );

    let disabled_config = ParserOptions {
        extensions: crate::options::Extensions {
            example_lists: false,
            ..Default::default()
        },
        ..Default::default()
    };
    assert!(
        try_parse_list_marker("(@) item", &disabled_config, OpenListHint::None).is_none(),
        "(@) should not parse when extension disabled"
    );
}

#[test]
fn parses_nested_bullet_list_from_single_marker() {
    use crate::parse;
    use crate::syntax::SyntaxKind;

    let config = ParserOptions::default();

    for (input, desc) in [("- *\n", "- *"), ("- +\n", "- +"), ("- -\n", "- -")] {
        let tree = parse(input, Some(config.clone()));

        assert_eq!(
            tree.kind(),
            SyntaxKind::DOCUMENT,
            "{desc}: root should be DOCUMENT"
        );

        let outer_list = tree
            .children()
            .find(|n| n.kind() == SyntaxKind::LIST)
            .unwrap_or_else(|| panic!("{desc}: should have outer LIST node"));

        let outer_item = outer_list
            .children()
            .find(|n| n.kind() == SyntaxKind::LIST_ITEM)
            .unwrap_or_else(|| panic!("{desc}: should have outer LIST_ITEM"));

        let nested_list = outer_item
            .children()
            .find(|n| n.kind() == SyntaxKind::LIST)
            .unwrap_or_else(|| {
                panic!(
                    "{desc}: outer LIST_ITEM should contain nested LIST, got: {:?}",
                    outer_item.children().map(|n| n.kind()).collect::<Vec<_>>()
                )
            });

        let nested_item = nested_list
            .children()
            .find(|n| n.kind() == SyntaxKind::LIST_ITEM)
            .unwrap_or_else(|| panic!("{desc}: nested LIST should have LIST_ITEM"));

        let has_plain = nested_item
            .children()
            .any(|n| n.kind() == SyntaxKind::PLAIN);
        assert!(
            !has_plain,
            "{desc}: nested LIST_ITEM should not have PLAIN node (should be empty)"
        );
    }
}

/// The start number a marker declares, or `None` for auto-numbered markers
/// (`#.` and example lists without a reset).
///
/// Bullets have no start number and return `None` as well — the sublist
/// restriction only constrains ordered lists.
pub(in crate::parser) fn marker_start_number(marker: &ListMarker) -> Option<usize> {
    let ordered = match marker {
        ListMarker::Ordered(o) => o,
        ListMarker::Bullet(_) => return None,
    };
    match ordered {
        OrderedMarker::Hash => None,
        OrderedMarker::Example { start_number, .. } => *start_number,
        OrderedMarker::Decimal { number, .. } => number.parse().ok(),
        OrderedMarker::LowerAlpha { letter, .. } => Some(*letter as usize - 'a' as usize + 1),
        OrderedMarker::UpperAlpha { letter, .. } => Some(*letter as usize - 'A' as usize + 1),
        OrderedMarker::LowerRoman { numeral, .. } | OrderedMarker::UpperRoman { numeral, .. } => {
            roman_to_number(numeral).map(|number| number as usize)
        }
    }
}

fn roman_to_number(numeral: &str) -> Option<u32> {
    let value = |c: char| match c.to_ascii_lowercase() {
        'i' => Some(1),
        'v' => Some(5),
        'x' => Some(10),
        'l' => Some(50),
        'c' => Some(100),
        'd' => Some(500),
        'm' => Some(1000),
        _ => None,
    };
    let digits: Option<Vec<u32>> = numeral.chars().map(value).collect();
    let digits = digits?;
    if digits.is_empty() {
        return None;
    }
    let total = digits
        .iter()
        .enumerate()
        .map(|(i, d)| match digits.get(i + 1) {
            Some(next) if d < next => -(*d as i64),
            _ => *d as i64,
        })
        .sum::<i64>();
    u32::try_from(total).ok()
}
