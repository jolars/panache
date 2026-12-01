/// Multiline math tracking state for a buffered paragraph or list item.
///
/// One field (rather than parallel per-delimiter flags) so that delimiters of
/// one kind occurring inside an open region of another kind cannot latch a
/// second "open" state: while a region is open, only its own closer matters.
/// Jupyter holds only a candidate flag until the inline matcher verifies it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OpenDisplayMath {
    /// `$$`-delimited; holds the opening run length (a closer needs
    /// `run_len >= open_len`).
    Dollars(usize),
    /// `\[ ... \]` (extension `tex_math_single_backslash`).
    SingleBrackets,
    /// `\\[ ... \\]` (extension `tex_math_double_backslash`).
    DoubleBrackets,
    /// A possible Jupyter opener, resolved by the verified inline matcher
    /// before a continuation can bypass Markdown block detection.
    Jupyter,
}

const TAB_STOP: usize = 4;

pub(crate) const FOOTNOTE_INDENT_COLUMNS: usize = 4;

/// Expand tabs to columns (tab stop = 4) and return (cols, byte_offset).
pub(crate) fn leading_indent(line: &str) -> (usize, usize) {
    leading_indent_from(line, 0)
}

/// Like [`leading_indent`] but seeds the column counter at `start_col` so tab
/// expansion honors source-column tab-stops. Use when the leading whitespace
/// being measured doesn't begin at source column 0 (e.g. the bytes after a
/// list marker, where the marker itself occupies columns
/// `[indent_cols, indent_cols + marker_len)`).
pub(crate) fn leading_indent_from(line: &str, start_col: usize) -> (usize, usize) {
    let mut cols = 0usize;
    let mut bytes = 0usize;
    for b in line.bytes() {
        match b {
            b' ' => {
                cols += 1;
                bytes += 1;
            }
            b'\t' => {
                let absolute = start_col + cols;
                cols += TAB_STOP - (absolute % TAB_STOP);
                bytes += 1;
            }
            _ => break,
        }
    }
    (cols, bytes)
}

/// Number of leading bytes of `line` covering up to `content_col` columns of
/// container indentation — spaces, or tabs landing on a stop at or before it.
///
/// This is the gobble pandoc applies to a container's continuation lines
/// (`listLine` for a list item, the definition-body indent for a definition),
/// expressed in bytes so the caller can hold exactly those out of the text it
/// hands to the inline parser.
///
/// Unlike [`byte_index_at_column`], a tab that would *overshoot* `content_col`
/// stops the walk instead of being consumed whole. The CST is byte-lossless,
/// so a tab straddling the content column has no boundary to split on; leaving
/// it in the payload keeps all its columns, and the ones it should have lost to
/// the gobble are subtracted downstream by column.
pub(crate) fn gobbled_indent_prefix_len(line: &str, content_col: usize) -> usize {
    let mut consumed = 0usize;
    let mut col = 0usize;
    for &b in line.as_bytes() {
        if col >= content_col {
            break;
        }
        match b {
            b' ' => {
                col += 1;
                consumed += 1;
            }
            b'\t' => {
                let next = (col / TAB_STOP + 1) * TAB_STOP;
                if next > content_col {
                    break;
                }
                col = next;
                consumed += 1;
            }
            _ => break,
        }
    }
    consumed
}

/// Return byte index at a given column (tabs = 4).
pub(crate) fn byte_index_at_column(line: &str, target_col: usize) -> usize {
    byte_index_at_column_from(line, target_col, 0)
}

/// Peel the leading whitespace that reaches a budget of columns from
/// `start_col`, retaining a whole tab when it crosses the boundary.
pub(crate) fn byte_index_at_column_from(line: &str, columns: usize, start_col: usize) -> usize {
    let target_col = start_col + columns;
    let mut col = start_col;
    let mut idx = 0usize;
    for (i, b) in line.bytes().enumerate() {
        if col >= target_col {
            return idx;
        }
        match b {
            b' ' => {
                col += 1;
                idx = i + 1;
            }
            b'\t' => {
                col += TAB_STOP - (col % TAB_STOP);
                idx = i + 1;
            }
            _ => break,
        }
    }
    idx
}
