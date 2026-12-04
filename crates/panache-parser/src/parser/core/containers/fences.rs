//! Plan a fence against the continuation rules of its owning frame.

use super::{
    ContainerPrefix, DirectiveCloser, FenceBody, FenceInfo, Frame, ParserOptions, StripOp,
    StrippedLines, body_column, container_ops, container_ops_with_lists, count_blockquote_markers,
    fence_closer_tail, footnote_marker, is_blank_line, is_closing_fence, is_div_closing_fence,
    is_gfm_math_fence, leading_indent, marker, opaque_block_columns, plan_fence_body, quote_tail,
    scan_fence_body, try_parse_definition_marker, vitepress,
};
use crate::options::Dialect;
use crate::parser::blocks::code_blocks::ContainerExitScan;
use crate::parser::blocks::container_prefix::project_fence_prefix;

fn pandoc_scalar_fence_continues(
    raw: &str,
    (quote_depth, column, quotes_first): (usize, usize, bool),
    exit: &mut ContainerExitScan,
    options: &ParserOptions,
    math_fence: bool,
) -> bool {
    if quote_depth > 0 && column == 0 {
        !is_blank_line(raw)
    } else if math_fence || (column > 0 && (quote_depth == 0 || quotes_first)) {
        let inner = if quotes_first {
            quote_tail(raw, quote_depth).unwrap_or(raw)
        } else {
            raw
        };
        !(quote_depth > 0 && is_blank_line(raw))
            && !exit.exits(inner)
            && (math_fence || leading_indent(inner).0 >= column || marker(inner, options).is_none())
    } else if quote_depth > 0 {
        quote_tail(raw, quote_depth).is_some()
            || (!is_blank_line(raw)
                && (leading_indent(raw).0 >= column || marker(raw, options).is_none()))
    } else {
        true
    }
}

fn pandoc_lazy_quote_fence_close(
    following: &[&str],
    prefix: &ContainerPrefix,
    fence: &FenceInfo,
    needs_marked_closer: bool,
) -> Option<usize> {
    let (quote, outer_ops) = prefix.ops().split_last()?;
    debug_assert_eq!(*quote, StripOp::BlockQuoteMarker);
    let close = following
        .iter()
        .take_while(|raw| {
            !is_blank_line(raw) && ContainerPrefix::strip_required_ops(raw, outer_ops).is_some()
        })
        .position(|raw| is_closing_fence(prefix.strip(raw), fence))?;
    (!needs_marked_closer
        || ContainerPrefix::strip_required_ops(following[close], prefix.ops()).is_some())
    .then_some(close)
}

/// An indented backtick opener on a lazy line belongs to at least the first
/// unmatched quote. A closer with more markers can keep it in a deeper quote.
fn pandoc_indented_quote_fence_end(
    following: &[&str],
    fence: &FenceInfo,
    first_unmatched: usize,
    open_quotes: usize,
) -> Option<(usize, usize)> {
    let shallowest = first_unmatched + 1;
    let mut deepest = open_quotes;
    let mut owner_depth = shallowest;
    let (end, closed) = scan_fence_body(following, 0, fence, |_, raw| {
        let (markers, tail) = count_blockquote_markers(raw);
        if is_blank_line(tail) {
            // A marked blank can stay in its own quote and end deeper ones.
            deepest = deepest.min(markers);
            if deepest < shallowest {
                return None;
            }
        }
        let (indent, bytes) = vitepress::frame_indent(tail, &raw[..raw.len() - tail.len()]);
        // A line indented past the closing fence's limit can still close
        // lazily in the next quote, which strips that indentation.
        owner_depth = shallowest.max(markers + usize::from(indent >= 4));
        if owner_depth > deepest {
            // This line stays literal at every viable quote depth.
            return Some(raw);
        }
        Some(&tail[bytes..])
    });
    closed.then_some((end, owner_depth))
}

/// A list prefix can consume a tab byte and leave some of its columns
/// available to indent the opener in an unmarked quote.
pub(super) fn tab_indents_lazy_quote(raw: &str, tail: &str, frames: &[Frame]) -> bool {
    if !raw[..raw.len() - tail.len()].ends_with('\t') {
        return false;
    }
    let prefix = ContainerPrefix::from_ops(&container_ops_with_lists(frames, false), false);
    let projected = project_fence_prefix(&prefix, raw, Dialect::Pandoc);
    projected.tail(raw) == tail && projected.tail_indent(tail).0 > 0
}

type LazyQuoteFence = (FenceBody, usize, ContainerPrefix);

pub(super) struct PendingLazyQuoteFence {
    pub(super) pos: usize,
    pub(super) matched: usize,
    pub(super) quote_end: usize,
    pub(super) fence: FenceInfo,
    pub(super) needs_marked_closer: bool,
    pub(super) plan: Option<LazyQuoteFence>,
}

impl PendingLazyQuoteFence {
    pub(super) fn matches(
        &self,
        pos: usize,
        matched: usize,
        quote_end: usize,
        fence: &FenceInfo,
        needs_marked_closer: bool,
    ) -> bool {
        self.pos == pos
            && self.needs_marked_closer == needs_marked_closer
            && self.matched == matched
            && self.quote_end == quote_end
            && self.fence == *fence
    }
}

pub(super) fn plan_pandoc_lazy_quote_fence(
    lines: &[&str],
    opener: usize,
    fence: &FenceInfo,
    frames: &[Frame],
    first_unmatched: usize,
    needs_marked_closer: bool,
    math_fence: bool,
) -> Option<LazyQuoteFence> {
    let following = &lines[opener + 1..];
    let prefix_at = |depth| {
        let mut prefix = ContainerPrefix::from_ops(&container_ops(&frames[..depth]), false);
        prefix.lazy_blockquote_gobble = true;
        prefix
    };
    if fence.fence_char == '`'
        && !needs_marked_closer
        && !math_fence
        && frames.iter().all(|frame| matches!(frame, Frame::Quote(_)))
    {
        let (end, depth) =
            pandoc_indented_quote_fence_end(following, fence, first_unmatched, frames.len())?;
        let prefix = prefix_at(depth);
        let body = FenceBody::from_scan(opener + 1 + end, true)
            .with_prefixes(&StrippedLines::new(lines, opener, &prefix), Dialect::Pandoc);
        return Some((body, depth, prefix));
    }

    let plan_at = |depth, marked| {
        let prefix = prefix_at(depth);
        let body = if math_fence {
            let close = pandoc_lazy_quote_fence_close(following, &prefix, fence, marked)?;
            FenceBody::from_scan(opener + 2 + close, true)
        } else {
            let required = prefix.ops().len();
            plan_fence_body(
                &StrippedLines::new(lines, opener, &prefix),
                fence,
                Dialect::Pandoc,
                None,
                |raw, projected, closes| {
                    !is_blank_line(raw)
                        && projected.matched_ops + 1 >= required
                        && (!closes || !marked || projected.matched_ops == required)
                },
            )?
        };
        Some((body, depth, prefix))
    };
    let depth = frames.len();
    plan_at(depth, needs_marked_closer).or_else(|| {
        let outer = first_unmatched + 1;
        (fence.fence_char == '`' && depth > outer).then(|| plan_at(outer, false))?
    })
}

pub(super) fn myst_closer(frames: &[Frame], options: &ParserOptions) -> Option<DirectiveCloser> {
    if !options.extensions.myst_directives {
        return None;
    }
    let depth = frames
        .iter()
        .rposition(|frame| matches!(frame, Frame::MystDirective { .. }))?;
    let Frame::MystDirective {
        fence_char,
        fence_count,
    } = frames[depth]
    else {
        unreachable!()
    };
    Some(DirectiveCloser {
        fence_char,
        fence_count,
        prefix: ContainerPrefix::from_ops(&container_ops(&frames[..depth]), false),
    })
}

pub(super) struct LazyBodyBoundary {
    div: Option<(Vec<StripOp>, usize)>,
}

impl LazyBodyBoundary {
    pub(super) fn new(
        frames: &[Frame],
        outer_div_indent: Option<usize>,
        options: &ParserOptions,
    ) -> Self {
        let div = if options.extensions.fenced_divs {
            frames
                .iter()
                .enumerate()
                .rev()
                .find_map(|(depth, frame)| {
                    let Frame::Div { indent, .. } = frame else {
                        return None;
                    };
                    Some((container_ops(&frames[..depth]), *indent))
                })
                .or_else(|| outer_div_indent.map(|indent| (Vec::new(), indent)))
        } else {
            None
        };
        Self { div }
    }

    fn tail<'a>(
        &self,
        raw: &'a str,
        outer_ops: &[StripOp],
        note: bool,
        options: &ParserOptions,
    ) -> Option<&'a str> {
        let tail = ContainerPrefix::strip_required_ops(raw, outer_ops)?;
        if is_blank_line(tail) || note && footnote_marker(tail, options).is_some() {
            return None;
        }
        // A lazy opener cannot claim a closer beyond the div that owns it.
        if self.div.as_ref().is_some_and(|(ops, indent)| {
            ContainerPrefix::strip_required_ops(raw, ops).is_some_and(|content| {
                leading_indent(content).0 <= *indent && is_div_closing_fence(content)
            })
        }) {
            return None;
        }
        Some(tail)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ParentProbe {
    Ordinary,
    // After a marked blank, missing parent markers keep the run in the
    // inner quote, even if the outer quote would normally accept lazy lines.
    Marked,
}

#[derive(PartialEq, Eq)]
enum FenceContinuation {
    Root,
    Body { note: bool, definition: bool },
    Scalar((usize, usize, bool)),
    Mixed,
}

#[derive(PartialEq, Eq)]
pub(super) struct PandocFenceOwner {
    prefix: ContainerPrefix,
    continuation: FenceContinuation,
    boundary: Option<DirectiveCloser>,
    math: bool,
}

impl PandocFenceOwner {
    pub(super) fn new(frames: &[Frame], boundary: Option<DirectiveCloser>, math: bool) -> Self {
        let ops = container_ops_with_lists(frames, math);
        let mut prefix = ContainerPrefix::from_ops(&ops, false);
        let continuation = if frames.is_empty() {
            FenceContinuation::Root
        } else if frames
            .iter()
            .any(|frame| body_column(frame).is_some() || matches!(frame, Frame::DefinitionList))
        {
            let note = matches!(frames.last(), Some(Frame::Footnote));
            prefix.preserve_lazy_note_indent = note;
            FenceContinuation::Body {
                note,
                definition: matches!(frames.last(), Some(Frame::Definition { .. })),
            }
        } else if let Some(owner) = opaque_block_columns(frames, true) {
            prefix.lazy_blockquote_gobble = true;
            FenceContinuation::Scalar(owner)
        } else {
            FenceContinuation::Mixed
        };
        Self {
            prefix,
            continuation,
            boundary,
            math,
        }
    }

    fn plan(
        &self,
        lines: &[&str],
        pos: usize,
        fence: &FenceInfo,
        options: &ParserOptions,
        probe: ParentProbe,
        lazy_body: Option<&LazyBodyBoundary>,
    ) -> Option<FenceBody> {
        if self.math && self.continuation != FenceContinuation::Root {
            return self.plan_math(lines, pos, fence, options, probe, lazy_body);
        }
        let ops = self.prefix.ops();
        let mut blank_seen = false;
        let mut exit = ContainerExitScan::new(match self.continuation {
            FenceContinuation::Scalar((_, column, _)) => column,
            _ => 0,
        });
        plan_fence_body(
            &StrippedLines::new(lines, pos, &self.prefix),
            fence,
            Dialect::Pandoc,
            self.boundary.as_ref(),
            |raw, projected, closes| {
                if probe == ParentProbe::Marked && projected.matched_ops != ops.len() {
                    return false;
                }
                let tail = projected.tail(raw);
                match self.continuation {
                    FenceContinuation::Root => true,
                    FenceContinuation::Body { note, definition } => {
                        let reached = projected.matched_ops == ops.len();
                        let partial = projected.matched_ops + 1 == ops.len();
                        let continues = if let Some(boundary) = lazy_body {
                            let Some(outer) =
                                boundary.tail(raw, &ops[..ops.len() - 1], note, options)
                            else {
                                return false;
                            };
                            reached
                                || partial
                                    && (note
                                        || definition
                                            && lazy_definition_line(outer, closes, options))
                        } else {
                            reached
                                || partial
                                    && (definition
                                        && !blank_seen
                                        && try_parse_definition_marker(tail).is_none()
                                        || note && closes)
                        };
                        blank_seen = is_blank_line(tail);
                        continues
                    }
                    FenceContinuation::Scalar(owner) => {
                        pandoc_scalar_fence_continues(raw, owner, &mut exit, options, false)
                    }
                    FenceContinuation::Mixed => {
                        let continues = projected.matched_ops == ops.len()
                            || matches!(ops.last(), Some(StripOp::ListAdvance(_)))
                                && ops[projected.matched_ops..]
                                    .iter()
                                    .all(|op| matches!(op, StripOp::ListAdvance(_)))
                                && !blank_seen
                                && marker(tail, options).is_none();
                        blank_seen = is_blank_line(tail);
                        continues
                    }
                }
            },
        )
    }

    pub(super) fn plan_lazy_body(
        &self,
        lines: &[&str],
        pos: usize,
        fence: &FenceInfo,
        options: &ParserOptions,
        boundary: &LazyBodyBoundary,
    ) -> Option<FenceBody> {
        self.plan(
            lines,
            pos,
            fence,
            options,
            ParentProbe::Ordinary,
            Some(boundary),
        )
    }

    // Fenced math retains its dialect-specific closer and emission rules.
    fn plan_math(
        &self,
        lines: &[&str],
        pos: usize,
        fence: &FenceInfo,
        options: &ParserOptions,
        probe: ParentProbe,
        lazy_body: Option<&LazyBodyBoundary>,
    ) -> Option<FenceBody> {
        let ops = self.prefix.ops();
        let mut blank_seen = false;
        let mut scalar = match self.continuation {
            FenceContinuation::Scalar((quotes, column, quotes_first)) => Some((
                ContainerPrefix::from_scalars(
                    quotes,
                    column,
                    quotes_first,
                    0,
                    false,
                    options.dialect,
                ),
                ContainerExitScan::new(column),
            )),
            _ => None,
        };
        let (end, closed) = scan_fence_body(lines, pos + 1, fence, |_, raw| {
            if probe == ParentProbe::Marked {
                ContainerPrefix::strip_required_ops(raw, ops)?;
            }
            let tail = match self.continuation {
                FenceContinuation::Root => unreachable!(),
                FenceContinuation::Body { note, definition } => {
                    let outer = if let Some(boundary) = lazy_body {
                        Some(boundary.tail(raw, &ops[..ops.len() - 1], note, options)?)
                    } else {
                        None
                    };
                    let required = ContainerPrefix::strip_required_ops(raw, ops);
                    let tail = required.or_else(|| {
                        (!blank_seen).then(|| {
                            outer
                                .filter(|_| note)
                                .unwrap_or_else(|| self.prefix.strip(raw))
                        })
                    })?;
                    if definition
                        && required.is_none()
                        && outer.is_some_and(|outer| {
                            let closes = is_closing_fence(
                                fence_closer_tail(raw, tail, options.dialect),
                                fence,
                            );
                            !lazy_definition_line(outer, closes, options)
                        })
                    {
                        return None;
                    }
                    blank_seen = is_blank_line(tail);
                    tail
                }
                FenceContinuation::Scalar(owner) => {
                    let (prefix, exit) = scalar.as_mut().unwrap();
                    pandoc_scalar_fence_continues(raw, owner, exit, options, true)
                        .then(|| prefix.strip(raw))?
                }
                FenceContinuation::Mixed => {
                    ContainerPrefix::strip_required_ops(raw, ops).or_else(|| {
                        (!is_blank_line(raw)).then(|| raw.trim_start_matches([' ', '\t']))
                    })?
                }
            };
            Some(fence_closer_tail(raw, tail, options.dialect))
        });
        closed.then(|| FenceBody::from_scan(end, true))
    }
}

fn lazy_definition_line(outer: &str, closes: bool, options: &ParserOptions) -> bool {
    // An unindented closer can end a lazy run. If it has indentation,
    // it must reach the definition column to belong to the definition.
    (!closes || leading_indent(outer).0 == 0)
        && marker(outer, options).is_none()
        && try_parse_definition_marker(outer).is_none()
}

struct PendingFence {
    pos: usize,
    limit: usize,
    fence: FenceInfo,
    owner: PandocFenceOwner,
    probe: ParentProbe,
    body: Option<FenceBody>,
}

/// Carries a parent-frame probe through dispatch, including a return to the
/// document loop. Positions and limits use document-relative line indices.
/// A rejected candidate is also reusable while the owner and bounds match.
#[derive(Default)]
pub(in crate::parser::core) struct FenceLookahead {
    pending: Option<PendingFence>,
    // A conservative bound avoids walking container prefixes for every
    // opener in a document without any possible closer.
    closer_limit: usize,
    last_closer: [Option<Option<usize>>; 2],
}

impl FenceLookahead {
    pub(super) fn closes(
        &mut self,
        lines: &[&str],
        pos: usize,
        fence: &FenceInfo,
        owner: PandocFenceOwner,
        options: &ParserOptions,
        probe: ParentProbe,
    ) -> bool {
        if self.pending.as_ref().is_none_or(|pending| {
            pending.probe != probe || !pending.matches(lines, pos, fence, &owner)
        }) {
            let body = if self.possible_closer_after(lines, pos, fence.fence_char) {
                owner.plan(lines, pos, fence, options, probe, None)
            } else {
                None
            };
            self.pending = Some(PendingFence {
                pos,
                limit: lines.len(),
                fence: fence.clone(),
                owner,
                probe,
                body,
            });
        }
        self.pending
            .as_ref()
            .is_some_and(|pending| pending.body.is_some())
    }

    fn possible_closer_after(&mut self, lines: &[&str], pos: usize, marker: char) -> bool {
        if self.closer_limit < lines.len() {
            self.last_closer = [None; 2];
            self.closer_limit = lines.len();
        }
        let last = self.last_closer[usize::from(marker == '~')].get_or_insert_with(|| {
            let candidate = FenceInfo {
                fence_char: marker,
                fence_count: 3,
                info_string: String::new(),
            };
            lines.iter().rposition(|line| {
                is_closing_fence(line.trim_start_matches([' ', '\t', '>']), &candidate)
            })
        });
        last.is_some_and(|last| last > pos)
    }

    pub(in crate::parser::core) fn take_root(
        &mut self,
        lines: &[&str],
        pos: usize,
        fence: &FenceInfo,
        options: &ParserOptions,
    ) -> Option<FenceBody> {
        let math = options.extensions.tex_math_gfm && is_gfm_math_fence(fence);
        self.take(
            lines,
            pos,
            fence,
            PandocFenceOwner::new(&[], None, math),
            options,
        )
    }

    pub(super) fn take(
        &mut self,
        lines: &[&str],
        pos: usize,
        fence: &FenceInfo,
        owner: PandocFenceOwner,
        options: &ParserOptions,
    ) -> Option<FenceBody> {
        if self.pending.as_ref().is_some_and(|pending| {
            pending.matches(lines, pos, fence, &owner)
                && (pending.probe == ParentProbe::Ordinary || pending.body.is_some())
        }) {
            return self.pending.take().unwrap().body;
        }
        owner.plan(lines, pos, fence, options, ParentProbe::Ordinary, None)
    }
}

impl PendingFence {
    fn matches(
        &self,
        lines: &[&str],
        pos: usize,
        fence: &FenceInfo,
        owner: &PandocFenceOwner,
    ) -> bool {
        self.pos == pos && self.limit == lines.len() && self.fence == *fence && self.owner == *owner
    }
}
