//! Consolidated utilities for parsing block markers (blockquotes, lists, definitions).
//!
//! This module provides common functionality for parsing markers that follow
//! similar patterns: optional leading spaces, marker character(s), optional trailing space.

/// Check if line starts with a blockquote marker (up to 3 spaces + >).
/// Returns (marker_end_byte, content_start_byte) if found.
pub(crate) fn try_parse_blockquote_marker(line: &str) -> Option<(usize, usize)> {
    let bytes = line.as_bytes();
    let mut i = 0;

    let mut spaces = 0;
    while i < bytes.len() && bytes[i] == b' ' && spaces < 3 {
        spaces += 1;
        i += 1;
    }

    if i >= bytes.len() || bytes[i] != b'>' {
        return None;
    }
    let marker_end = i + 1;

    // Inside a Pandoc line, the next marker can use the optional padding
    // space and its own indentation, with carriage returns at zero width.
    let mut gap_end = marker_end;
    let mut spaces = 0;
    while let Some(&byte) = bytes.get(gap_end) {
        match byte {
            b' ' if spaces < 4 => spaces += 1,
            b'\r' => {}
            _ => break,
        }
        gap_end += 1;
    }
    let content_start = if gap_end - marker_end > spaces && bytes.get(gap_end) == Some(&b'>') {
        gap_end
    } else {
        marker_end + usize::from(bytes.get(marker_end) == Some(&b' '))
    };

    Some((marker_end, content_start))
}

/// Count how many blockquote levels a line has, returning (depth, remaining_content).
pub(crate) fn count_blockquote_markers(line: &str) -> (usize, &str) {
    let mut depth = 0;
    let mut remaining = line;

    while let Some((_, content_start)) = try_parse_blockquote_marker(remaining) {
        depth += 1;
        remaining = &remaining[content_start..];
    }

    (depth, remaining)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simple_marker() {
        assert_eq!(try_parse_blockquote_marker("> text"), Some((1, 2)));
    }

    #[test]
    fn test_marker_no_space() {
        assert_eq!(try_parse_blockquote_marker(">text"), Some((1, 1)));
    }

    #[test]
    fn test_marker_with_leading_spaces() {
        assert_eq!(try_parse_blockquote_marker("   > text"), Some((4, 5)));
    }

    #[test]
    fn test_four_spaces_not_blockquote() {
        assert_eq!(try_parse_blockquote_marker("    > text"), None);
    }

    #[test]
    fn test_count_nested() {
        let (depth, content) = count_blockquote_markers("> > > nested");
        assert_eq!(depth, 3);
        assert_eq!(content, "nested");
    }

    #[test]
    fn test_count_nested_with_carriage_return() {
        assert_eq!(count_blockquote_markers(">  \r >text"), (2, "text"));
    }
}
