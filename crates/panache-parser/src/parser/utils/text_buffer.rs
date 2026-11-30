//! Interleaved buffer for accumulating multi-line block content.
//!
//! Used during paragraph and plain text parsing to collect lines before
//! emitting them with inline parsing applied. Structural bytes that must stay
//! out of the text handed to the inline parser (a blockquote marker, a
//! continuation line's gobbled container indent) are buffered as their own
//! segments and spliced back at emission.

use crate::options::ParserOptions;
use crate::parser::inlines::sink::{InjectedMarker, MarkerInjectingSink};
use rowan::GreenNodeBuilder;

/// A segment in the paragraph buffer - either text content or a structural marker.
#[derive(Debug, Clone)]
pub(crate) enum ParagraphSegment {
    /// Text content (may include newlines)
    Text(String),
    /// A list item's or definition body's continuation indent, stripped off
    /// the buffered text so the inline parser sees the line from its content
    /// column.
    Indent(String),
}

/// Buffer for accumulating paragraph content with interleaved structural markers.
///
/// This enables proper inline parsing across line boundaries while preserving
/// the position of container-prefix (`LINE_PREFIX`) tokens for lossless reconstruction.
#[derive(Debug, Default, Clone)]
pub(crate) struct ParagraphBuffer {
    /// Interleaved segments of text and markers
    segments: Vec<ParagraphSegment>,
}

impl ParagraphBuffer {
    /// Create a new empty paragraph buffer.
    pub(crate) fn new() -> Self {
        Self {
            segments: Vec::new(),
        }
    }

    /// Push text content to the buffer.
    ///
    /// If the last segment is Text, appends to it. Otherwise creates a new Text segment.
    pub(crate) fn push_text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        match self.segments.last_mut() {
            Some(ParagraphSegment::Text(existing)) => {
                existing.push_str(text);
            }
            _ => {
                self.segments.push(ParagraphSegment::Text(text.to_string()));
            }
        }
    }

    /// Push a stripped list-item continuation indent to the buffer.
    ///
    /// The bytes are held out of the text handed to the inline parser and
    /// re-emitted as a `WHITESPACE` token at the same offset, so the parse
    /// stays lossless while inline constructs measure from the content column.
    pub(crate) fn push_indent(&mut self, indent: &str) {
        if indent.is_empty() {
            return;
        }
        self.segments
            .push(ParagraphSegment::Indent(indent.to_string()));
    }

    /// Get concatenated text for inline parsing (excludes markers).
    pub(crate) fn get_text_for_parsing(&self) -> String {
        let mut result = String::new();
        for segment in &self.segments {
            if let ParagraphSegment::Text(text) = segment {
                result.push_str(text);
            }
        }
        result
    }

    fn get_marker_positions(&self) -> Vec<(usize, InjectedMarker<'_>)> {
        let mut positions = Vec::new();
        let mut byte_offset = 0;

        for segment in &self.segments {
            match segment {
                ParagraphSegment::Text(text) => {
                    byte_offset += text.len();
                }
                ParagraphSegment::Indent(indent) => {
                    positions.push((byte_offset, InjectedMarker::Indent(indent.as_str())));
                }
            }
        }
        positions
    }

    pub(crate) fn emit_atx_heading(
        &self,
        builder: &mut GreenNodeBuilder<'static>,
        level: usize,
        config: &ParserOptions,
    ) {
        let text = self.get_text_for_parsing();
        let markers = self.get_marker_positions();
        let mut sink = MarkerInjectingSink::new(builder, &markers);
        crate::parser::blocks::headings::emit_atx_heading(&mut sink, &text, level, config);
        sink.finish();
    }
}

#[cfg(test)]
mod paragraph_buffer_tests {
    use super::*;

    #[test]
    fn test_push_text_concatenates() {
        let mut buffer = ParagraphBuffer::new();
        buffer.push_text("Hello");
        buffer.push_text(", ");
        buffer.push_text("world!");
        assert_eq!(buffer.get_text_for_parsing(), "Hello, world!");
        assert_eq!(buffer.segments.len(), 1);
    }
}
