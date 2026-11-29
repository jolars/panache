//! Finalized inline input and the container bytes held out of it.

use std::borrow::Cow;

use rowan::GreenNodeBuilder;

use super::super::blocks::headings::emit_setext_heading_text;
use super::super::inlines::sink::{InjectedMarker, MarkerInjectingSink};
use super::super::utils::helpers::space_run;
use super::{ParserOptions, emit_inlines};

#[derive(Default)]
pub(super) struct InlineContent<'a> {
    text: Cow<'a, str>,
    prefixes: Vec<(usize, InjectedMarker<'a>)>,
}

impl<'a> InlineContent<'a> {
    pub(super) fn text(&self) -> &str {
        &self.text
    }

    pub(super) fn is_empty(&self) -> bool {
        self.text.is_empty() && self.prefixes.is_empty()
    }

    pub(super) fn push_text(&mut self, text: &'a str) {
        if self.text.is_empty() {
            self.text = Cow::Borrowed(text);
        } else if !text.is_empty() {
            self.text.to_mut().push_str(text);
        }
    }

    pub(super) fn push_marker(&mut self, leading_spaces: usize, has_trailing_space: bool) {
        self.prefixes.push((
            self.text.len(),
            InjectedMarker::BlockQuote {
                leading_spaces,
                has_trailing_space,
            },
        ));
    }

    pub(super) fn push_indent(&mut self, indent: &'a str) {
        if !indent.is_empty() {
            self.prefixes
                .push((self.text.len(), InjectedMarker::Indent(indent)));
        }
    }

    pub(super) fn into_raw(self) -> Self {
        if self.prefixes.is_empty() {
            return self;
        }
        let mut raw = String::new();
        let mut start = 0;
        for (offset, marker) in self.prefixes {
            raw.push_str(&self.text[start..offset]);
            match marker {
                InjectedMarker::Indent(indent) => raw.push_str(indent),
                InjectedMarker::BlockQuote {
                    leading_spaces,
                    has_trailing_space,
                } => {
                    raw.push_str(&space_run(leading_spaces));
                    raw.push('>');
                    if has_trailing_space {
                        raw.push(' ');
                    }
                }
            }
            start = offset;
        }
        raw.push_str(&self.text[start..]);
        Self {
            text: Cow::Owned(raw),
            prefixes: Vec::new(),
        }
    }

    pub(super) fn emit(
        &self,
        builder: &mut GreenNodeBuilder<'static>,
        options: &ParserOptions,
        suppress_footnote_refs: bool,
        markers_at_tokens: bool,
    ) {
        if self.prefixes.is_empty() {
            emit_inlines(builder, &self.text, options, suppress_footnote_refs);
        } else {
            let mut sink = MarkerInjectingSink::new(builder, &self.prefixes);
            if markers_at_tokens {
                sink = sink.with_markers_at_tokens();
            }
            emit_inlines(&mut sink, &self.text, options, suppress_footnote_refs);
            sink.finish();
        }
    }

    pub(super) fn emit_setext_heading_text(
        &self,
        builder: &mut GreenNodeBuilder<'static>,
        options: &ParserOptions,
    ) {
        let mut sink = MarkerInjectingSink::new(builder, &self.prefixes);
        emit_setext_heading_text(&mut sink, &self.text, options);
        sink.finish();
    }
}
