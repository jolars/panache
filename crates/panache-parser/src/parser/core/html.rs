//! Resolve Pandoc HTML block boundaries and preserve the CST for their bodies.

use std::collections::HashSet;

use rowan::{GreenNodeBuilder, TextSize};

use super::super::blocks::container_prefix::{ContainerPrefixLine, ContainerPrefixState};
pub(super) use super::super::blocks::html_blocks::pandoc_html_block_start_is_valid as valid_start;
use super::super::blocks::html_blocks::{HtmlSubparse, parse_html_block};
use super::super::blocks::html_blocks::{html_block_cannot_interrupt, is_closing_marker};
use super::super::blocks::tables::LineView;
use super::super::diagnostics::{Diagnostics, SyntaxError};
use super::super::utils::graft::graft_html_block_lift;
use super::super::utils::helpers::is_blank_line;
use super::{
    ContainerPrefix, HtmlBlockContext, HtmlBlockType, K, ParserOptions, SoftbreakFusion,
    StrippedLines, SyntaxNode, try_parse_html_block_start,
};

#[derive(Clone, Copy)]
pub(super) enum ContinuationProbe {
    Anywhere,
    FirstLine,
    Disabled,
}

impl ContinuationProbe {
    // Container planning starts at a slice of the outer planner's lines.
    pub(super) fn at(self, line: usize) -> Self {
        match self {
            Self::FirstLine if line > 0 => Self::Disabled,
            _ => self,
        }
    }

    pub(super) fn limit(self, fusion: SoftbreakFusion) -> SoftbreakFusion {
        match self {
            Self::Disabled => SoftbreakFusion::None,
            Self::Anywhere | Self::FirstLine => fusion,
        }
    }
}

pub(in crate::parser) fn parse_markdown(
    source: &str,
    options: &ParserOptions,
    kind: HtmlSubparse,
) -> (SyntaxNode, Vec<SyntaxError>) {
    let probe = match kind {
        HtmlSubparse::TrailingProbe => ContinuationProbe::FirstLine,
        HtmlSubparse::LiftedBody
        | HtmlSubparse::LiftedListItemBody(_)
        | HtmlSubparse::ClosingTagTail => ContinuationProbe::Anywhere,
    };
    let list_item_html_closer = match kind {
        HtmlSubparse::LiftedListItemBody(closer) => Some(closer),
        _ => None,
    };
    let (root, errors, _) = super::parse_at(
        source,
        options,
        super::ParseOrigin::Document,
        probe,
        list_item_html_closer,
    );
    (root, errors)
}

type ResolveLabels<'a> = Box<dyn FnOnce(&ParserOptions) -> Option<PreparedHtml<'a>> + 'a>;

pub(super) struct PreparedHtml<'a> {
    pub(super) end: usize,
    fragment: rowan::GreenNode,
    source_start: &'a str,
    // Ranges are relative to source_start in the original input.
    errors: Vec<SyntaxError>,
    resolve_labels: Option<ResolveLabels<'a>>,
}

impl PreparedHtml<'_> {
    // Pandoc allows indented code after a native div without a blank line.
    pub(super) fn ends_with_native_div(&self) -> bool {
        self.fragment.children().next_back().is_some_and(|child| {
            child
                .into_node()
                .is_some_and(|node| node.kind() == K::HTML_BLOCK_DIV.into())
        })
    }

    pub(super) fn collect_labels(&self, labels: &mut HashSet<String>) {
        labels.extend(super::super::inlines::refdef_map::definition_labels(
            SyntaxNode::new_root(self.fragment.clone()),
        ));
    }

    pub(super) fn emit(
        mut self,
        builder: &mut GreenNodeBuilder<'static>,
        options: &ParserOptions,
        document_start: &str,
        diagnostics: &Diagnostics,
    ) {
        // Pandoc HTML needs the shape of lifted Markdown during planning.
        // Resolve references in that fragment once the document's labels are known.
        if let Some(resolve) = self.resolve_labels.take()
            && options
                .refdef_labels
                .as_ref()
                .is_some_and(|labels| !labels.is_empty())
            && let Some(resolved) = resolve(options)
            && resolved.end == self.end
        {
            self = resolved;
        }

        if !self.errors.is_empty() {
            let base = self.source_start.as_ptr() as usize - document_start.as_ptr() as usize;
            let base = TextSize::try_from(base).unwrap();
            for mut error in self.errors {
                error.range += base;
                diagnostics.push(error);
            }
        }

        use rowan::WalkEvent;
        let root = SyntaxNode::new_root(self.fragment);
        for event in root.preorder_with_tokens() {
            match event {
                WalkEvent::Enter(rowan::NodeOrToken::Node(node)) if node != root => {
                    builder.start_node(node.kind().into());
                }
                WalkEvent::Enter(rowan::NodeOrToken::Token(token)) => {
                    builder.token(token.kind().into(), token.text());
                }
                WalkEvent::Leave(rowan::NodeOrToken::Node(node)) if node != root => {
                    builder.finish_node();
                }
                _ => {}
            }
        }
    }
}

pub(super) fn detect(content: &str, after_blank: bool) -> Option<HtmlBlockType> {
    let trimmed = content.trim_start_matches(' ');
    if content.len() - trimmed.len() >= 4 || !trimmed.starts_with('<') {
        return None;
    }
    let kind = try_parse_html_block_start(content, false)?;
    if html_block_cannot_interrupt(&kind, content, true)
        && (!after_blank || trimmed.len() != content.len())
    {
        return None;
    }
    Some(kind)
}

struct UnclosedRun {
    prefix: ContainerPrefix,
    end: usize,
    line_limit: usize,
}

#[derive(Default)]
pub(super) struct MultilineClosers {
    comment: Option<UnclosedRun>,
    processing_instruction: Option<UnclosedRun>,
}

impl MultilineClosers {
    pub(super) fn find(&mut self, window: &StrippedLines<'_, '_>, marker: &str) -> Option<usize> {
        let cached = if marker == "-->" {
            &mut self.comment
        } else {
            &mut self.processing_instruction
        };
        let lines = window.raw();
        let prefix = window.prefix();
        // Several candidates in a quote can share the same unclosed run.
        // Check the boundary once so a sequence of them stays linear.
        if cached.as_ref().is_some_and(|run| {
            run.line_limit == lines.len() && window.pos() < run.end && run.prefix == *prefix
        }) {
            return None;
        }
        let mut end = lines.len();
        let quoted = prefix.bq_depth() > 0;
        for (pos, &line) in lines.iter().enumerate().skip(window.pos() + 1) {
            if window.ends_container_lines(pos)
                || (quoted && is_blank_line(line))
                || (is_blank_line(lines[pos - 1]) && !window.starts_in_frame(pos))
            {
                end = pos;
                break;
            }
            if prefix.strip(line).contains(marker) {
                return Some(pos);
            }
        }
        *cached = Some(UnclosedRun {
            prefix: prefix.clone(),
            end,
            line_limit: lines.len(),
        });
        None
    }
}

// A split tag may contribute siblings, and a lifted body needs its own
// Markdown parse. Retain its children and the boundary chosen during planning.
pub(super) fn prepare<'a>(
    window: StrippedLines<'a, '_>,
    kind: HtmlBlockType,
    options: &ParserOptions,
    fusion: SoftbreakFusion,
    first_line_content: Option<&'a str>,
) -> Option<PreparedHtml<'a>> {
    let mut prepared = prepare_with_closer(
        window,
        kind.clone(),
        options,
        fusion,
        first_line_content,
        None,
    );
    if options.refdef_labels.is_none()
        && let Some(block) = &mut prepared
        // A reference link in the lifted Markdown needs a bracket in the source.
        && window.raw()[window.pos()..block.end].iter().any(|line| line.contains('['))
    {
        let (lines, pos, prefix) = (window.raw(), window.pos(), window.prefix().clone());
        block.resolve_labels = Some(Box::new(move |options| {
            prepare_with_closer(
                StrippedLines::new(lines, pos, &prefix),
                kind,
                options,
                fusion,
                first_line_content,
                None,
            )
        }));
    }
    prepared
}

fn prepare_with_closer<'a>(
    window: StrippedLines<'a, '_>,
    kind: HtmlBlockType,
    options: &ParserOptions,
    fusion: SoftbreakFusion,
    first_line_content: Option<&str>,
    list_item_closer_supplies_blank: Option<bool>,
) -> Option<PreparedHtml<'a>> {
    let pos = window.pos();
    let lines = window.raw();
    let prefix = window.prefix();
    if !valid_start(lines, pos, prefix, &kind, first_line_content) {
        return None;
    }
    let wrapper_kind = if matches!(
        &kind,
        HtmlBlockType::BlockTag { tag_name, is_closing: false, .. } if tag_name == "div"
    ) && options.extensions.native_divs
    {
        K::HTML_BLOCK_DIV
    } else {
        K::HTML_BLOCK
    };
    let diagnostics = Diagnostics::new();
    let mut builder = GreenNodeBuilder::new();
    builder.start_node(K::DOCUMENT.into());
    let end = parse_html_block(
        &mut builder,
        window,
        kind,
        &HtmlBlockContext {
            prefix,
            wrapper_kind,
            config: options,
            fusion,
            diagnostics: &diagnostics,
        },
        first_line_content,
        None,
        list_item_closer_supplies_blank,
    );
    builder.finish_node();
    (end > pos).then(|| PreparedHtml {
        end,
        fragment: builder.finish(),
        source_start: lines[pos],
        errors: diagnostics.take(),
        resolve_labels: None,
    })
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum BodyHtml {
    ListItem,
    DefinitionStart,
    FootnoteStart,
    Indented,
}

/// A marker-line block is parsed in its body's frame, with the original
/// continuation prefixes restored in the fragment.
pub(super) fn prepare_body<'a>(
    window: StrippedLines<'a, '_>,
    first: &'a str,
    first_indent: &'a str,
    mode: BodyHtml,
    use_paragraph: bool,
    options: &ParserOptions,
    probe: ContinuationProbe,
) -> Option<PreparedHtml<'a>> {
    let kind = try_parse_html_block_start(first, false)?;
    let raw_close_on_first = matches!(
        kind,
        HtmlBlockType::Comment | HtmlBlockType::ProcessingInstruction
    ) && is_closing_marker(first, &kind);
    let mut content = vec![first];
    let mut blank_start = None;
    let mut ended_at_boundary = false;
    let pos = window.pos();
    let prefix = window.prefix();
    let quoted_content_body = mode == BodyHtml::Indented && prefix.bq_depth() > 0;
    let may_fuse =
        mode == BodyHtml::ListItem || (mode == BodyHtml::DefinitionStart && raw_close_on_first);
    let lazy_verbatim = mode == BodyHtml::Indented
        && first_indent.is_empty()
        && !prefix.ops().is_empty()
        && ContainerPrefix::strip_required_ops(window.raw()[window.pos()], prefix.ops()).is_none();
    let verbatim_definition = (mode == BodyHtml::DefinitionStart || lazy_verbatim)
        && prefix.bq_depth() == 0
        && matches!(
            kind,
            HtmlBlockType::BlockTag {
                is_verbatim: true,
                ..
            }
        );
    let single_line = !may_fuse && closes_on_first_line(first, &kind);
    if mode == BodyHtml::FootnoteStart && !single_line {
        return None;
    }
    for (index, &line) in window.raw().iter().enumerate().skip(pos + 1) {
        if single_line || (!verbatim_definition && window.ends_container_lines(index)) {
            ended_at_boundary = blank_start.is_none() && !is_blank_line(line);
            break;
        }
        let required = ContainerPrefix::strip_required_ops(line, prefix.ops());
        if !verbatim_definition
            && required.is_none()
            && (blank_start.is_some() || is_blank_line(line))
        {
            break;
        }
        let inner = required.unwrap_or_else(|| {
            if verbatim_definition {
                line
            } else {
                prefix.strip(line)
            }
        });
        content.push(inner);
        if is_blank_line(inner) {
            blank_start.get_or_insert(content.len() - 1);
        } else {
            blank_start = None;
        }
    }
    if let Some(blank_start) = blank_start {
        content.truncate(blank_start);
    }
    // Pandoc only takes a verbatim body when its closing tag is present.
    if let HtmlBlockType::BlockTag {
        is_verbatim: true,
        is_closing: false,
        tag_name,
        ..
    } = &kind
        && !content
            .iter()
            .any(|line| super::super::blocks::html_blocks::count_tag_balance(line, tag_name).1 > 0)
    {
        content.truncate(1);
    }
    let may_fuse = may_fuse
        || (mode == BodyHtml::DefinitionStart
            && matches!(kind, HtmlBlockType::Comment)
            && content.windows(2).find_map(|lines| {
                let (_, tail) = lines[0].split_once("-->")?;
                Some(super::try_parse_setext_heading(&[tail, lines[1]], 0).is_some())
            }) == Some(true));
    let inner = prepare_with_closer(
        StrippedLines::new(&content, 0, &ContainerPrefix::default()),
        kind,
        options,
        if mode == BodyHtml::ListItem {
            // This window already ends at the list item's boundary.
            SoftbreakFusion::ToDocEnd
        } else {
            probe.limit(if may_fuse {
                SoftbreakFusion::ToDocEnd
            } else {
                SoftbreakFusion::None
            })
        },
        None,
        (mode == BodyHtml::ListItem).then_some(!ended_at_boundary),
    )?;
    if mode == BodyHtml::FootnoteStart && inner.end != 1 {
        return None;
    }
    let root = SyntaxNode::new_root(inner.fragment);
    let normalized_source = content[..inner.end].concat();
    if root.text() != normalized_source.as_str() {
        return None;
    }
    if mode == BodyHtml::ListItem
        && root.children().nth(1).is_some()
        && ended_at_boundary
        && content
            .get(inner.end)
            .is_some_and(|line| !is_blank_line(line) && detect(line, false).is_none())
    {
        return None;
    }
    let mut builder = GreenNodeBuilder::new();
    builder.start_node(K::DOCUMENT.into());
    let mut prefixes = Vec::with_capacity(inner.end);
    prefixes.push(ContainerPrefixLine::list_only(first_indent.into()));
    for (&line, inner) in window.raw()[pos + 1..pos + inner.end]
        .iter()
        .zip(&content[1..inner.end])
    {
        let lead = &line[..line.len() - inner.len()];
        let mut captured = ContainerPrefixLine::default();
        if quoted_content_body {
            captured.push_bq(lead);
        } else {
            let through_quote = prefix.strip_through_last_quote(line).unwrap_or(line);
            let (quote, indent) = lead.split_at((line.len() - through_quote.len()).min(lead.len()));
            captured.push_bq(quote);
            captured.push_indent(indent);
        }
        prefixes.push(captured);
    }
    let mut prefix_state = ContainerPrefixState::new(prefixes);
    if let Some(state) = prefix_state.as_mut() {
        state.keep_dash_table_prefixes = mode == BodyHtml::ListItem;
    }
    let list_item_div_ends_at_closer = mode == BodyHtml::ListItem
        && matches!(
            try_parse_html_block_start(content[inner.end - 1].trim_start(), false),
            Some(HtmlBlockType::BlockTag { is_closing: true, tag_name, .. }) if tag_name == "div"
        );
    let ok = graft_html_block_lift(
        &mut builder,
        &root,
        rowan::TextSize::of(normalized_source.as_str()),
        prefix_state,
        use_paragraph || mode == BodyHtml::FootnoteStart,
        mode == BodyHtml::Indented
            || (mode == BodyHtml::ListItem && !ended_at_boundary)
            || list_item_div_ends_at_closer,
    );
    builder.finish_node();
    if !ok {
        return None;
    }
    let end = pos + inner.end;
    let fragment = builder.finish();
    let mut source = String::from(first_indent);
    source.push_str(first);
    for line in &window.raw()[pos + 1..end] {
        source.push_str(line);
    }
    if SyntaxNode::new_root(fragment.clone()).text() != source.as_str() {
        return None;
    }
    let resolve_labels = if options.refdef_labels.is_none()
        && window.raw()[pos..end].iter().any(|line| line.contains('['))
    {
        let (lines, pos, prefix) = (window.raw(), window.pos(), window.prefix().clone());
        let resolve: ResolveLabels<'a> = Box::new(move |options| {
            prepare_body(
                StrippedLines::new(lines, pos, &prefix),
                first,
                first_indent,
                mode,
                use_paragraph,
                options,
                probe,
            )
        });
        Some(resolve)
    } else {
        None
    };
    Some(PreparedHtml {
        end,
        fragment,
        // The normalized lines still borrow the original document's bytes.
        source_start: first,
        errors: inner.errors,
        resolve_labels,
    })
}

fn closes_on_first_line(first: &str, kind: &HtmlBlockType) -> bool {
    use super::super::blocks::html_blocks::{count_tag_balance, pandoc_html_open_tag_closes};

    match kind {
        HtmlBlockType::BlockTag {
            closes_at_open_tag: true,
            ..
        } => pandoc_html_open_tag_closes(&[first], 0, &ContainerPrefix::default()),
        HtmlBlockType::BlockTag {
            tag_name,
            depth_aware: true,
            ..
        } => {
            let (opens, closes) = count_tag_balance(first, tag_name);
            opens > 0 && opens <= closes
        }
        _ => is_closing_marker(first, kind),
    }
}
