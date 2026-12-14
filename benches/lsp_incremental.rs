//! Measurement harness for LSP incremental reparsing: what a `didChange`
//! costs with the reparse side channel versus what it costs without one.
//!
//! # The model this mirrors
//!
//! The harness mirrors [`panache_dev::salsa::parsed_document`]. It applies one
//! combined edit per notification and uses the resulting tree and labels as
//! the base for the next edit. A successful splice reuses its labels. A
//! declined splice runs the full parse and collects the labels again.
//!
//! Applying the client's changes to the text buffer is *not* timed: it happens
//! on the LSP main thread and costs both strategies the same, so the step
//! texts and coalesced spans are precomputed; materializing the replacement
//! from the target text remains inside the timed parse region. The write phase
//! is not therefore free --- `benches/lsp_write_phase.rs` times exactly the
//! region this one excludes.
//!
//! # What the numbers mean
//!
//! Per step (one `didChange`), for each of two strategies:
//!
//! * **full** runs the document parser and collects the recognized reference labels.
//! * **incremental** materializes the supplied span and calls
//!   [`reparse_with_refdefs`]. If the reparser declines, it runs the full parse.
//!
//! and three accounting numbers the speedup alone hides:
//!
//! * **fallback rate** --- declined steps / total steps. Deterministic per
//!   case, so it is a property of the edit shape, not noise.
//! * **bail cost** --- mean wall time of a `reparse` call that returned
//!   `None`, and that time as a fraction of a full parse. This is the guard
//!   cascade's price, paid on top of the full parse the caller then runs.
//! * **window vs spliced bytes** --- the two *window* strategies parse their
//!   window to EOF (list-item buffering needs unbounded lookahead), so
//!   `window %` is the share of the document actually re-parsed and is what
//!   predicts their speedup. `spliced %` is the smaller region whose green
//!   children were replaced; a section window's win over a suffix window is
//!   `Arc` identity for the retained tail, not parse time. Reading `spliced %`
//!   as work done is what made "7% reparsed, 0.98x speedup" look like a
//!   paradox. The **token** tier parses no window at all, so its `window %` is
//!   reported as the spliced token's own length --- a fraction of a percent
//!   rather than the share left downstream, which measuring it the window way
//!   would have shown.
//!
//! # Running
//!
//! ```text
//! cargo bench --bench lsp_incremental
//! PANACHE_LSP_BENCH_ITERATIONS=200 cargo bench --bench lsp_incremental
//! PANACHE_LSP_BENCH_OUTPUT_JSON=/tmp/lsp.json cargo bench --bench lsp_incremental
//! ```
//!
//! Run it in release (`cargo bench` does): in debug builds the parser's splice
//! oracle full-parses on every success, which measures the oracle.
//!
//! ## Asserting the thresholds
//!
//! ```text
//! task bench:lsp                                     # corpus + gate
//! PANACHE_LSP_BENCH_ASSERT=1 cargo bench --bench lsp_incremental  # gate alone
//! ```
//!
//! Every case declares an [`Expect`]: whether it must splice on every step or
//! decline on every step, and what it claims for speed. The gate prints each
//! check with its margin and exits non-zero on a violation, so a threshold can
//! be watched drifting long before it fails.
//!
//! Each case declares its own fallback rate. A decline is the expected outcome
//! for a wide-window edit.
//!
//! Selected speed claims also set a median edit latency budget. A faster full
//! parse can shrink the speedup ratio even when edits take the same time. The
//! general regression ceiling and bail check allow a fixed overhead, because
//! a ratio on a 2 us baseline measures noise.
//!
//! The gate refuses to run without the real-document corpus. Those cases carry
//! the strictest thresholds, their documents are gitignored, and
//! [`load_document`] skips a missing one silently --- so without that check a
//! gate run on a fresh checkout would pass by not measuring.
//!
//! Do not lower `PANACHE_LSP_BENCH_ITERATIONS` for a gate run. The default is
//! sized so the means are stable; `multi_change_large_8` fails at 4 iterations
//! and passes at 80, because its margin is a few percent on a 1.9 ms parse.
//! Raising the count is fine and makes the tight cases quieter.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::hint::black_box;
use std::path::Path;
use std::time::{Duration, Instant};

use panache_dev::incremental::EditSpan;
use panache_dev::parser::{
    RefdefMap, ReparseStrategy, SyntaxError, diff_edit, reparse_with_refdefs,
};
use panache_dev::{Config, SyntaxNode};
use panache_parser::parser::fingerprint;
use serde::Serialize;

#[derive(Clone, Copy)]
struct BenchPosition {
    line: u32,
    character: u32,
}

#[derive(Clone, Copy)]
struct BenchRange {
    start: BenchPosition,
    end: BenchPosition,
}

/// One LSP content change. `range: None` is a whole-document replacement.
#[derive(Clone)]
struct BenchChange {
    range: Option<BenchRange>,
    text: String,
}

/// One `didChange` notification: every content change the client sent in it.
///
/// Changes apply in order, each to the document as the previous ones left it,
/// so a case with several changes on the *same* line must list them in
/// descending column order (which is what clients send, for this reason).
type Step = Vec<BenchChange>;

/// Whether a case exists to show reuse working or a guard firing.
///
/// Declared per case rather than checked against one global fallback-rate
/// threshold, because since the window-size cutoff landed a decline is the
/// *correct* outcome for a wide-window edit -- ten of the cases below fall back
/// on every step by design. A global "fallback below N%" rule cannot say that,
/// and a list of exemptions kept apart from the cases drifts from them.
#[derive(Clone, Copy)]
enum Reuse {
    /// Every step must splice. One declining step fails the case: a typing
    /// stream that degrades halfway is the regression this is here to catch.
    Always,
    /// Every step must decline --- the case prices a guard, or shows the cutoff
    /// refusing a shape that would lose if it were admitted.
    Never,
}

/// What a case claims, checked by `PANACHE_LSP_BENCH_ASSERT=1`. The general
/// regression ceiling applies to every case.
#[derive(Clone, Copy)]
struct Expect {
    reuse: Reuse,
    min_speedup: Option<f64>,
    /// Median edit budget on the benchmark reference host.
    max_edit_median_us: Option<f64>,
    /// A case-specific replacement for [`MIN_SPEEDUP_CEILING`], carrying the
    /// reason it is not the default one.
    ///
    /// The reason is not decoration: it is only legitimate to relax the ceiling
    /// for a case whose overhead has been profiled and attributed, and the
    /// string is printed on every run so the exemption stays visible instead of
    /// becoming a quiet floor.
    ceiling: Option<(f64, &'static str)>,
    /// The one strategy every reused step must have taken.
    ///
    /// A speedup floor says a case got faster; this says it got faster *for the
    /// declared reason*. Without it, a case that claims the token tier's step
    /// change would still pass its floor after silently regressing to a narrow
    /// section window on a small document -- which is exactly the regression
    /// the token tier is at risk of, because declining is always sound and so
    /// never fails anything else.
    strategy: Option<&'static str>,
}

impl Expect {
    fn reuses() -> Self {
        Self {
            reuse: Reuse::Always,
            min_speedup: None,
            max_edit_median_us: None,
            ceiling: None,
            strategy: None,
        }
    }

    fn declines() -> Self {
        Self {
            reuse: Reuse::Never,
            min_speedup: None,
            max_edit_median_us: None,
            ceiling: None,
            strategy: None,
        }
    }

    fn min_speedup(mut self, min: f64) -> Self {
        self.min_speedup = Some(min);
        self
    }

    fn max_edit_median_us(mut self, max: f64) -> Self {
        self.max_edit_median_us = Some(max);
        self
    }

    fn ceiling(mut self, ceiling: f64, reason: &'static str) -> Self {
        self.ceiling = Some((ceiling, reason));
        self
    }

    fn strategy(mut self, strategy: &'static str) -> Self {
        self.strategy = Some(strategy);
        self
    }
}

struct BenchCase {
    id: String,
    input: String,
    steps: Vec<Step>,
    iterations: usize,
    expect: Expect,
}

/// The previous parse the incremental strategy splices against --- the same
/// four fields [`panache_dev::incremental::PrevParse`] keeps, minus the config,
/// which the bench never changes mid-stream.
struct ReparseBase {
    green: rowan::GreenNode,
    errors: Vec<SyntaxError>,
    refdefs: RefdefMap,
}

/// What one incremental step did, beside taking time.
enum StepOutcome {
    /// The guard cascade accepted and the tree was spliced.
    Reused {
        strategy: &'static str,
        /// Bytes actually re-parsed: the window start to EOF, for *both*
        /// strategies.
        window_bytes: usize,
        /// Bytes whose green children were replaced. Smaller than
        /// `window_bytes` only for a section window, which re-adopts the tail.
        spliced_bytes: usize,
    },
    /// Declined; the step paid a full parse on top of whatever the decline
    /// cost.
    Fallback {
        reason: &'static str,
        /// Wall time of the declined `reparse` call. `None` when the decline
        /// happened host-side and the parser was never called.
        bail: Option<Duration>,
    },
}

#[derive(Debug, Serialize)]
struct StrategyStats {
    mean_us: f64,
    median_us: f64,
    p95_us: f64,
}

#[derive(Debug, Serialize)]
struct CaseResult {
    id: String,
    document_size_bytes: usize,
    steps: usize,
    changes_total: usize,
    iterations: usize,
    /// Refdef scan + full parse, per step.
    full_parse: StrategyStats,
    /// Supplied-edit reparse attempt (+ refdef scan and full parse when declined), per
    /// step.
    incremental: StrategyStats,
    speedup_vs_full: f64,
    /// Declined steps / total steps.
    fallback_rate: f64,
    /// Mean wall time of a declined `reparse` call, over the steps that
    /// reached the parser at all.
    bail_cost_us: Option<f64>,
    /// [`Self::bail_cost_us`] as a fraction of a full parse.
    bail_cost_ratio: Option<f64>,
    /// Mean re-parsed share of the document, over accepted steps.
    window_ratio: Option<f64>,
    /// Mean spliced share of the document, over accepted steps.
    spliced_ratio: Option<f64>,
    /// Accepted steps by strategy.
    strategy_counts: BTreeMap<String, usize>,
    /// Declined steps by reason.
    fallback_reasons: BTreeMap<String, usize>,
}

#[derive(Debug, Serialize)]
struct BenchmarkReport {
    schema_version: u32,
    results: Vec<CaseResult>,
}

/// The regression ceiling every case carries: incremental parsing is the
/// default path, so a case that is *slower* than the full parse it replaces is
/// a regression whatever else it proves. Nothing in the roadmap's original
/// thresholds was a ceiling --- they were all floors on the cases that win ---
/// and that is why `full_replace` sat at 0.2x unnoticed until the bench was
/// repaired.
const MIN_SPEEDUP_CEILING: f64 = 0.95;

/// The absolute escape both ratio rules carry.
///
/// A ratio on a microsecond baseline measures noise: `full_replace` ends up
/// parsing 27 bytes, so 0.2 us of guard work reads as 0.9x. Sized from the
/// largest measured cost of one guard cascade on the small documents
/// (`bail_refdef_edit`, ~16 us), so a case is forgiven its ratio only while its
/// absolute cost stays inside a single cascade --- which is the most any
/// declining step can add.
const MAX_ABSOLUTE_OVERHEAD_US: f64 = 20.0;

/// A declined step may not cost more than this share of the full parse it then
/// runs. The guard cascade is the price of admission for every edit that turns
/// out not to be spliceable.
const MAX_BAIL_RATIO: f64 = 0.20;

/// Documents [`real_document_cases`] needs, checked before anything runs.
///
/// They are gitignored and fetched by `benches/documents/download.sh`, and
/// [`load_document`] skips a case whose document is absent --- silently, and
/// precisely on the cases carrying the strictest thresholds. Without this
/// check a gate run on a fresh checkout passes by not measuring.
const REQUIRED_DOCUMENTS: &[&str] = &[
    "pandoc_manual.md",
    "large_authoring.qmd",
    "tables.qmd",
    "math.qmd",
];

fn position_to_offset_utf16(text: &str, position: BenchPosition) -> Option<usize> {
    let mut offset = 0;
    let mut current_line = 0;
    let bytes = text.as_bytes();

    for line in text.lines() {
        if current_line == position.line {
            let mut utf16_offset = 0;
            for (byte_idx, ch) in line.char_indices() {
                if utf16_offset >= position.character as usize {
                    return Some(offset + byte_idx);
                }
                utf16_offset += ch.len_utf16();
            }
            return Some(offset + line.len());
        }

        let line_end_offset = offset + line.len();
        let line_ending_len = if line_end_offset + 1 < text.len()
            && bytes[line_end_offset] == b'\r'
            && bytes[line_end_offset + 1] == b'\n'
        {
            2
        } else if line_end_offset < text.len() && bytes[line_end_offset] == b'\n' {
            1
        } else {
            0
        };

        offset += line.len() + line_ending_len;
        current_line += 1;
    }

    if current_line == position.line {
        return Some(offset);
    }

    None
}

/// Apply one content change. Panics on a position the document cannot resolve:
/// the real server validates client ranges before touching its buffer, so an
/// unresolvable one here is a typo in a case definition, not a scenario.
fn apply_change(text: &str, change: &BenchChange) -> String {
    let Some(range) = change.range else {
        return change.text.clone();
    };

    let resolve = |position: BenchPosition, what: &str| {
        position_to_offset_utf16(text, position).unwrap_or_else(|| {
            panic!(
                "unresolvable {what} position {}:{}",
                position.line, position.character
            )
        })
    };
    let start = resolve(range.start, "start");
    let end = resolve(range.end, "end");
    assert!(start <= end, "inverted change range {start}..{end}");

    let mut result = String::with_capacity(text.len() - (end - start) + change.text.len());
    result.push_str(&text[..start]);
    result.push_str(&change.text);
    result.push_str(&text[end..]);
    result
}

/// The document text after each notification, so the timed region is parse
/// work only.
struct AppliedStep {
    text: String,
    edit: EditSpan,
}

fn applied_steps(input: &str, steps: &[Step]) -> Vec<AppliedStep> {
    let mut current = input.to_owned();
    steps
        .iter()
        .map(|changes| {
            let before = current.clone();
            for change in changes {
                current = apply_change(&current, change);
            }
            let edit = diff_edit(&before, &current);
            AppliedStep {
                edit: EditSpan {
                    old: edit.range.clone(),
                    new: edit.range.start..edit.range.start + edit.insert.len(),
                },
                text: current.clone(),
            }
        })
        .collect()
}

fn full_parse(text: &str, config: &Config) -> ReparseBase {
    let (tree, errors, refdefs) =
        panache_parser::parser::parse_and_collect_refdefs(text, Some(config.parser_options()));
    ReparseBase {
        green: tree.green().to_owned(),
        errors,
        refdefs,
    }
}

fn full_step(text: &str, config: &Config) -> Duration {
    let start = Instant::now();
    let parsed = full_parse(text, config);
    let elapsed = start.elapsed();
    black_box(parsed);
    elapsed
}

/// One incremental step, advancing `base` the way the side channel advances
/// its stored `PrevParse`.
fn incremental_step(
    base: &mut ReparseBase,
    new_text: &str,
    edit: &EditSpan,
    config: &Config,
) -> (Duration, StepOutcome) {
    let start = Instant::now();
    let edit = panache_dev::parser::Edit {
        range: edit.old.clone(),
        insert: new_text[edit.new.clone()].to_owned(),
    };
    let attempt = Instant::now();
    let reparsed = reparse_with_refdefs(
        &base.green,
        &base.errors,
        &edit,
        new_text,
        Some(config.clone()),
        base.refdefs.clone(),
    );
    let attempt_elapsed = attempt.elapsed();

    match reparsed {
        Some(reparsed) => {
            let elapsed = start.elapsed();
            let outcome = StepOutcome::Reused {
                strategy: reparsed.strategy.as_str(),
                // The two window strategies parse from their window start to
                // EOF, so their window really is everything downstream of
                // `reparse_range.0`. The token tier parses no window at all --
                // its `reparse_range` *is* its work -- and measuring it the
                // window way would report a 40-byte splice on a 300 KB
                // document as a 99% window, which is the opposite of what
                // happened.
                //
                // The region tier is bounded like the token tier, so it is
                // measured the same way. That *under*-reports it: its two
                // boundary parses carry a neighbour each and are real work
                // that no range on `Reparsed` records. Read `window%` on a
                // region row as the spliced region, not as everything parsed.
                window_bytes: match reparsed.strategy {
                    ReparseStrategy::Token | ReparseStrategy::Region => {
                        reparsed.reparse_range.1 - reparsed.reparse_range.0
                    }
                    ReparseStrategy::SectionWindow | ReparseStrategy::SuffixWindow => {
                        new_text.len().saturating_sub(reparsed.reparse_range.0)
                    }
                },
                spliced_bytes: reparsed.reparse_range.1 - reparsed.reparse_range.0,
            };
            *base = ReparseBase {
                green: reparsed.green,
                errors: reparsed.errors,
                refdefs: base.refdefs.clone(),
            };
            (elapsed, outcome)
        }
        None => {
            let parsed = full_parse(new_text, config);
            let refdefs_changed = parsed.refdefs != base.refdefs;
            let elapsed = start.elapsed();
            *base = parsed;
            (
                elapsed,
                StepOutcome::Fallback {
                    reason: if refdefs_changed {
                        "refdef_set_changed"
                    } else {
                        "guard_declined"
                    },
                    bail: Some(attempt_elapsed),
                },
            )
        }
    }
}

/// The governing invariant, at every step of every case: a reused parse is
/// byte-identical to a full parse of the same text, tree *and* errors.
///
/// Untimed, and run once per case before the measurement loop: a bench that
/// reports a speedup for a splice that does not match a full parse is
/// measuring the wrong thing entirely. (Losing *reuse* is not a failure here
/// --- that shows up honestly in the fallback rate.)
fn verify_case(input: &str, steps: &[AppliedStep], config: &Config, id: &str) {
    let mut base = full_parse(input, config);
    for (index, step) in steps.iter().enumerate() {
        let (_, outcome) = incremental_step(&mut base, &step.text, &step.edit, config);
        let path = match outcome {
            StepOutcome::Reused { strategy, .. } => strategy,
            StepOutcome::Fallback { reason, .. } => reason,
        };
        let ReparseBase {
            green: expected,
            errors: expected_errors,
            ..
        } = full_parse(&step.text, config);
        assert_eq!(
            fingerprint(&SyntaxNode::new_root(base.green.clone())),
            fingerprint(&SyntaxNode::new_root(expected)),
            "case {id} step {index} ({path}) diverged from a full parse"
        );
        assert_eq!(
            base.errors, expected_errors,
            "case {id} step {index} ({path}) diverged from a full parse on syntax errors"
        );
    }
}

fn run_case(
    id: &str,
    input: &str,
    steps: &[Step],
    iterations: usize,
    config: &Config,
) -> CaseResult {
    let applied = applied_steps(input, steps);
    verify_case(input, &applied, config, id);

    // Warm up both streams: the first parse of a document pays page faults and
    // branch-predictor cold start that no `didChange` in a live session does.
    for _ in 0..2 {
        for step in &applied {
            black_box(full_step(&step.text, config));
        }
        let mut base = full_parse(input, config);
        for step in &applied {
            black_box(incremental_step(&mut base, &step.text, &step.edit, config));
        }
    }

    let sample_count = iterations * applied.len();
    let mut full_samples = Vec::with_capacity(sample_count);
    let mut incremental_samples = Vec::with_capacity(sample_count);
    let mut bail_samples = Vec::new();
    let mut window_ratios = Vec::new();
    let mut spliced_ratios = Vec::new();
    let mut strategy_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut fallback_reasons: BTreeMap<String, usize> = BTreeMap::new();

    for _ in 0..iterations {
        for step in &applied {
            full_samples.push(full_step(&step.text, config));
        }

        let mut base = full_parse(input, config);
        for step in &applied {
            let text = &step.text;
            let (elapsed, outcome) = incremental_step(&mut base, text, &step.edit, config);
            incremental_samples.push(elapsed);
            match outcome {
                StepOutcome::Reused {
                    strategy,
                    window_bytes,
                    spliced_bytes,
                } => {
                    *strategy_counts.entry(strategy.to_owned()).or_default() += 1;
                    if !text.is_empty() {
                        window_ratios.push(window_bytes as f64 / text.len() as f64);
                        spliced_ratios.push(spliced_bytes as f64 / text.len() as f64);
                    }
                }
                StepOutcome::Fallback { reason, bail } => {
                    *fallback_reasons.entry(reason.to_owned()).or_default() += 1;
                    if let Some(bail) = bail {
                        bail_samples.push(bail);
                    }
                }
            }
        }
        black_box(&base.green);
    }

    let full_stats = summarize_samples(&full_samples);
    let incremental_stats = summarize_samples(&incremental_samples);
    let declined: usize = fallback_reasons.values().sum();
    let fallback_rate = if incremental_samples.is_empty() {
        0.0
    } else {
        declined as f64 / incremental_samples.len() as f64
    };
    let bail_cost_us = mean(&bail_samples.iter().map(duration_us).collect::<Vec<_>>());
    let bail_cost_ratio = bail_cost_us
        .filter(|_| full_stats.mean_us > 0.0)
        .map(|us| us / full_stats.mean_us);
    let speedup_vs_full = if incremental_stats.mean_us > 0.0 {
        full_stats.mean_us / incremental_stats.mean_us
    } else {
        0.0
    };

    CaseResult {
        id: id.to_owned(),
        document_size_bytes: input.len(),
        steps: steps.len(),
        changes_total: steps.iter().map(Vec::len).sum(),
        iterations,
        full_parse: full_stats,
        incremental: incremental_stats,
        speedup_vs_full,
        fallback_rate,
        bail_cost_us,
        bail_cost_ratio,
        window_ratio: mean(&window_ratios),
        spliced_ratio: mean(&spliced_ratios),
        strategy_counts,
        fallback_reasons,
    }
}

fn duration_us(duration: &Duration) -> f64 {
    duration.as_secs_f64() * 1_000_000.0
}

fn mean(values: &[f64]) -> Option<f64> {
    (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64)
}

fn summarize_samples(samples: &[Duration]) -> StrategyStats {
    let mut micros: Vec<f64> = samples.iter().map(duration_us).collect();
    micros.sort_by(f64::total_cmp);

    let len = micros.len();
    let median = if len == 0 {
        0.0
    } else if len.is_multiple_of(2) {
        (micros[len / 2 - 1] + micros[len / 2]) / 2.0
    } else {
        micros[len / 2]
    };
    let p95_index = ((len as f64 - 1.0) * 0.95).round() as usize;
    let p95 = micros.get(p95_index).copied().unwrap_or(0.0);

    StrategyStats {
        mean_us: mean(&micros).unwrap_or(0.0),
        median_us: median,
        p95_us: p95,
    }
}

fn range_change(
    start_line: u32,
    start_char: u32,
    end_line: u32,
    end_char: u32,
    text: &str,
) -> BenchChange {
    BenchChange {
        range: Some(BenchRange {
            start: BenchPosition {
                line: start_line,
                character: start_char,
            },
            end: BenchPosition {
                line: end_line,
                character: end_char,
            },
        }),
        text: text.to_owned(),
    }
}

fn insert_change(line: u32, character: u32, text: &str) -> BenchChange {
    range_change(line, character, line, character, text)
}

fn full_change(text: &str) -> BenchChange {
    BenchChange {
        range: None,
        text: text.to_owned(),
    }
}

/// Typing `text` one character at a time, left to right, from `character` on
/// `line` --- one notification per keystroke, which is the workload the whole
/// feature exists for.
fn typing_stream(line: u32, character: u32, text: &str) -> Vec<Step> {
    let mut column = character;
    let mut steps = Vec::new();
    for ch in text.chars() {
        steps.push(vec![insert_change(line, column, &ch.to_string())]);
        column += ch.len_utf16() as u32;
    }
    steps
}

/// A blank-line separated document with a `##` heading every ten paragraphs.
///
/// The separation is load-bearing: a run of adjacent lines is a *single*
/// paragraph, and the seam guard needs a blank line to decouple at, so the
/// old unseparated generator gave every edit a window starting at byte 0 and
/// measured a full parse under an incremental name. The headings give the
/// section-window strategy something to find.
struct SyntheticDoc {
    text: String,
    /// Line index of each paragraph, so cases name paragraphs and never line
    /// arithmetic.
    paragraph_lines: Vec<u32>,
}

impl SyntheticDoc {
    fn new(paragraph_count: usize) -> Self {
        let mut text = String::from("# Benchmark Document\n\n");
        let mut line = 2u32;
        let mut paragraph_lines = Vec::with_capacity(paragraph_count);

        for index in 0..paragraph_count {
            if index.is_multiple_of(10) {
                text.push_str(&format!("## Section {:03}\n\n", index / 10));
                line += 2;
            }
            paragraph_lines.push(line);
            text.push_str(&format!(
                "Paragraph {index:03} alpha beta gamma delta epsilon zeta eta theta.\n\n"
            ));
            line += 2;
        }

        Self {
            text,
            paragraph_lines,
        }
    }

    fn line(&self, paragraph: usize) -> u32 {
        self.paragraph_lines[paragraph]
    }
}

/// A document holding two enormous top-level blocks beside ordinary paragraphs,
/// for bracketing both cost guards on one input.
///
/// Three edits into this document produce the three distinct outcomes the two
/// guards can reach, and each *pair* of them isolates one guard:
///
/// * an ordinary paragraph --- narrow region, so the region tier answers;
/// * a line in the **late** block --- region over the fraction so the tier
///   declines, but the window from that block is under the share cutoff, so a
///   window answers;
/// * a line in the **early** block --- region over the fraction *and* window
///   over the cutoff, so both decline and the caller full-parses.
///
/// Moving `REGION_MAX_FILE_DIVISOR` flips the second against the first; moving
/// `MAX_WINDOW_SHARE_PERCENT` flips the third against the second. A fenced code
/// block is the cheapest way to build an oversized top-level child
/// deliberately: its whole body is one child, so its size is chosen rather than
/// emergent.
struct WideBlockDoc {
    text: String,
    /// A line in an ordinary paragraph, far from either block --- the region is
    /// one paragraph, so the tier answers.
    paragraph_line: u32,
    /// A line in the early oversized block: both guards decline.
    early_block_line: u32,
    /// A line in the late oversized block: the region bail declines, the window
    /// cutoff does not.
    late_block_line: u32,
}

/// Paragraphs between the edited paragraph and the first oversized block, so
/// the paragraph's *neighbours* are ordinary too: the width bail charges a
/// region's neighbours as well as itself, and a paragraph abutting the block
/// would be declined for its neighbour's size and would bracket nothing.
const SEPARATION_PARAGRAPHS: usize = 3;

impl WideBlockDoc {
    /// Each block is `block_paragraphs` lines of fence body; `gap_paragraphs`
    /// of prose sit between the blocks and again after the second. The default
    /// proportions put each block at about a third of the document, which is
    /// over the region fraction, and start the late block near the middle,
    /// which is under the window share cutoff.
    fn new(block_paragraphs: usize, gap_paragraphs: usize) -> Self {
        let body = |index: usize| {
            format!("Paragraph {index:03} alpha beta gamma delta epsilon zeta eta theta.\n")
        };
        let mut text = String::from("# Wide Block Document\n\n");
        let mut line = 2u32;

        let paragraph_line = line;
        for index in 0..=SEPARATION_PARAGRAPHS {
            text.push_str(&body(index));
            text.push('\n');
            line += 2;
        }

        let push_block = |text: &mut String, line: &mut u32| {
            text.push_str("```\n");
            *line += 1;
            let first_body_line = *line;
            for index in 0..block_paragraphs {
                text.push_str(&body(index));
                *line += 1;
            }
            text.push_str("```\n\n");
            *line += 2;
            first_body_line
        };

        let early_block_line = push_block(&mut text, &mut line);
        for index in 0..gap_paragraphs {
            text.push_str(&body(index));
            text.push('\n');
            line += 2;
        }
        let late_block_line = push_block(&mut text, &mut line);
        for index in 0..gap_paragraphs {
            text.push_str(&body(index));
            text.push('\n');
        }

        Self {
            text,
            paragraph_line,
            early_block_line,
            late_block_line,
        }
    }
}

/// Columns of the words in a generated paragraph line, so a case can say
/// "replace `beta`" without counting characters.
const ALPHA: (u32, u32) = (14, 19);
const BETA: (u32, u32) = (20, 24);
const GAMMA: (u32, u32) = (25, 30);
const DELTA: (u32, u32) = (31, 36);

fn word_change(line: u32, word: (u32, u32), text: &str) -> BenchChange {
    range_change(line, word.0, line, word.1, text)
}

/// Paragraphs in [`refdef_document`], and the line its first definition lands
/// on: two lines of title, then two lines per paragraph.
const REFDEF_PARAGRAPHS: usize = 40;
const REFDEF_LINE: u32 = 2 + 2 * REFDEF_PARAGRAPHS as u32;
/// End of `[one]: https://example.com/one`, where the edit appends.
const REFDEF_URL_END: u32 = 30;

/// A document whose reference definitions sit next to the edit, so the
/// parser's `]:`-proximity guard declines every step. This is the bail-cost
/// measurement: the case exists to price a decline, not to be fast.
fn refdef_document() -> String {
    let mut text = String::from("# Reference definitions\n\n");
    for index in 0..REFDEF_PARAGRAPHS {
        text.push_str(&format!(
            "Paragraph {index:03} referring to [one] and [two] and more prose here.\n\n"
        ));
    }
    text.push_str("[one]: https://example.com/one\n");
    text.push_str("[two]: https://example.com/two\n");
    text
}

fn load_document(name: &str) -> Option<String> {
    let path = Path::new("benches/documents").join(name);
    fs::read_to_string(path).ok()
}

fn synthetic_cases(default_iterations: usize) -> Vec<BenchCase> {
    let small = SyntheticDoc::new(25);
    let medium = SyntheticDoc::new(250);
    let large = SyntheticDoc::new(1200);
    let wide_block = WideBlockDoc::new(120, 58);
    let utf16_doc = "# UTF16\n\nemoji: 😀 rocket: 🚀\nRésumé café\nmath αβγ\nclosing line\n";
    let refdefs = refdef_document();
    let html_open = "<div\nid=\"summary\">\n\nSummary.\n\n</div>\n\n";
    let html_prose = "Earlier prose well away from the completed HTML opener.\n".repeat(1024);
    let html_edit_line = (html_open.lines().count() + html_prose.lines().count() + 1) as u32;

    let closed_divs = "<div class=\"note\">\n\nExample note.\n\n</div>\n\n".repeat(1000);
    let after_closed_divs = closed_divs.lines().count() as u32;
    let multiline_divs = "<div\n class=\"note\">\n\nExample note.\n\n</div>\n\n".repeat(1000);
    let after_multiline_divs = multiline_divs.lines().count() as u32;

    vec![
        // One word inside one prose token: the token tier's home shape, and
        // pinned as such by `the_bench_paragraph_shape_reaches_the_token_tier`
        // in `crates/panache-parser/src/parser/reparse.rs` --- so a guard change
        // fails there first, where it can be attributed, rather than here.
        BenchCase {
            id: "single_change_small".to_owned(),
            steps: vec![vec![word_change(small.line(15), ALPHA, "ALPHA")]],
            input: small.text.clone(),
            iterations: default_iterations,
            expect: Expect::reuses().strategy("token"),
        },
        BenchCase {
            id: "token_after_multiline_html_tag".to_owned(),
            input: format!("{html_open}{html_prose}\nA person cant finish yet.\n"),
            steps: vec![vec![insert_change(html_edit_line, 13, "'")]],
            iterations: default_iterations,
            expect: Expect::reuses().strategy("token").max_edit_median_us(12.0),
        },
        BenchCase {
            id: "token_after_many_closed_html_tags".to_owned(),
            input: format!("{closed_divs}Last body text.\n"),
            steps: vec![vec![insert_change(after_closed_divs, 11, "n")]],
            iterations: default_iterations,
            expect: Expect::reuses().strategy("token").max_edit_median_us(90.0),
        },
        BenchCase {
            id: "token_after_many_multiline_html_tags".to_owned(),
            input: format!("{multiline_divs}Last body text.\n"),
            steps: vec![vec![insert_change(after_multiline_divs, 11, "n")]],
            iterations: default_iterations,
            expect: Expect::reuses().strategy("token").max_edit_median_us(110.0),
        },
        BenchCase {
            id: "multi_change_small_4".to_owned(),
            steps: vec![vec![
                word_change(small.line(5), ALPHA, "ALPHA"),
                word_change(small.line(10), BETA, "BETA"),
                word_change(small.line(15), GAMMA, "GAMMA"),
                word_change(small.line(20), DELTA, "DELTA"),
            ]],
            input: small.text.clone(),
            iterations: default_iterations,
            // Scattered over 20 lines, so the coalesced edit spans most of a small
            // document and the suffix window answers it. Pinned because "which
            // tier" is what silently changes when a cascade is reordered.
            expect: Expect::reuses().strategy("suffix_window"),
        },
        BenchCase {
            id: "multi_change_medium_4".to_owned(),
            steps: vec![vec![
                word_change(medium.line(60), ALPHA, "ALPHA"),
                word_change(medium.line(110), BETA, "BETA"),
                word_change(medium.line(160), GAMMA, "GAMMA"),
                word_change(medium.line(210), DELTA, "DELTA"),
            ]],
            input: medium.text.clone(),
            iterations: default_iterations / 2,
            // 76% window: under the cutoff, so a window still answers, and the
            // collapsed span is far too wide for a region.
            expect: Expect::reuses().strategy("suffix_window"),
        },
        // Multi-cursor inside one paragraph: the same change count as the
        // scattered case, but the coalesced edit spans one line instead of 150. The
        // pair is the whole argument that clustering, not count, is what the
        // incremental path cares about.
        //
        // The collapsed span stays inside one prose token, so this is now a
        // *token*-tier case while its scattered twin crosses newlines and gets
        // a node from `covering_element`. That is the same argument the pair
        // always made, one tier sharper.
        BenchCase {
            id: "multi_change_medium_clustered_4".to_owned(),
            steps: vec![vec![
                word_change(medium.line(210), DELTA, "DELTA"),
                word_change(medium.line(210), GAMMA, "GAMMA"),
                word_change(medium.line(210), BETA, "BETA"),
                word_change(medium.line(210), ALPHA, "ALPHA"),
            ]],
            input: medium.text.clone(),
            iterations: default_iterations / 2,
            expect: Expect::reuses()
                .strategy("token")
                .min_speedup(25.0)
                .max_edit_median_us(7.5),
        },
        BenchCase {
            id: "multi_change_large_8".to_owned(),
            steps: vec![vec![
                word_change(large.line(150), ALPHA, "A1"),
                word_change(large.line(300), BETA, "B2"),
                word_change(large.line(450), GAMMA, "C3"),
                word_change(large.line(600), DELTA, "D4"),
                word_change(large.line(750), ALPHA, "E5"),
                word_change(large.line(900), BETA, "F6"),
                word_change(large.line(1050), GAMMA, "G7"),
                word_change(large.line(1150), DELTA, "H8"),
            ]],
            input: large.text.clone(),
            iterations: default_iterations / 4,
            // Scattered over 1000 lines, so the coalesced span is most of the
            // document and the cutoff refuses it.
            //
            // The relaxed ceiling is profiled, not assumed. Before staged
            // spans, `diff_edit` was 7 us and the config clone 0.1 us; the
            // remaining spread is the *fallback full parse itself*
            // running slower, because the previous green tree and the 64 KB
            // edit buffer are resident across it. That residual sits within the
            // run-to-run spread of the same parse, which is why the case
            // straddles 0.95x from run to run rather than failing outright.
            expect: Expect::declines()
                .ceiling(0.90, "profiled: fallback-parse residency, not host work"),
        },
        BenchCase {
            id: "multi_change_utf16_4".to_owned(),
            input: utf16_doc.to_owned(),
            steps: vec![vec![
                range_change(2, 7, 2, 9, "😎"),
                range_change(2, 18, 2, 20, "🛰️"),
                range_change(3, 1, 3, 2, "e"),
                range_change(4, 5, 4, 7, "xyz"),
            ]],
            iterations: default_iterations,
            // 74 bytes: every window is a wide one, so the cutoff refuses.
            expect: Expect::declines(),
        },
        BenchCase {
            id: "full_replace".to_owned(),
            input: small.text.clone(),
            steps: vec![vec![full_change("# Replaced\n\nAll new text.\n")]],
            iterations: default_iterations,
            expect: Expect::declines(),
        },
        BenchCase {
            id: "typing_stream_medium".to_owned(),
            steps: typing_stream(medium.line(200), ALPHA.0, "incrementally "),
            input: medium.text.clone(),
            iterations: default_iterations / 2,
            // Every keystroke must splice.
            expect: Expect::reuses()
                .strategy("token")
                .min_speedup(13.0)
                .max_edit_median_us(12.0),
        },
        // Both cost guards, bracketed on one document by three edits.
        //
        // Promoting the region tier broke the pair that used to live here: it
        // was two single-word edits either side of the 85% window share, and
        // once a region answers before any window is consulted, *both* sides
        // became region splices at 9.1x. A pair that agrees on every input
        // brackets nothing while still passing its own declarations, which is
        // the failure mode the token tier already hit once.
        //
        // The replacement uses the three outcomes the two guards can produce
        // (see `WideBlockDoc`), so each guard is isolated by a pair sharing a
        // case:
        //
        //   region_width_accepted   ordinary paragraph  -> region
        //   region_width_declined   late block          -> a window
        //   window_cutoff_declined  early block         -> full parse
        //
        // Move `REGION_MAX_FILE_DIVISOR` and the middle row flips against the
        // first; move `MAX_WINDOW_SHARE_PERCENT` and the last flips against the
        // middle. Every replacement carries a backtick, which is load-bearing
        // rather than incidental: a plain word swap is an interior prose edit,
        // so the *token* tier would take it and none of these rows would reach
        // the guard it names.
        BenchCase {
            id: "region_width_accepted".to_owned(),
            steps: vec![vec![word_change(
                wide_block.paragraph_line,
                ALPHA,
                "`ALPHA`",
            )]],
            input: wide_block.text.clone(),
            iterations: default_iterations / 2,
            expect: Expect::reuses().strategy("region").min_speedup(4.8),
        },
        BenchCase {
            id: "region_width_declined".to_owned(),
            steps: vec![vec![word_change(
                wide_block.late_block_line,
                ALPHA,
                "`ALPHA`",
            )]],
            input: wide_block.text.clone(),
            iterations: default_iterations / 2,
            expect: Expect::reuses().strategy("suffix_window"),
        },
        BenchCase {
            id: "window_cutoff_declined".to_owned(),
            steps: vec![vec![word_change(
                wide_block.early_block_line,
                ALPHA,
                "`ALPHA`",
            )]],
            input: wide_block.text,
            iterations: default_iterations / 2,
            expect: Expect::declines(),
        },
        BenchCase {
            id: "bail_refdef_edit".to_owned(),
            // Appended to the first definition's URL: the label set is
            // unchanged, so the host admits the attempt and the parser's `]:`
            // proximity guard is what declines.
            steps: vec![vec![insert_change(REFDEF_LINE, REFDEF_URL_END, "/deep")]],
            input: refdefs,
            iterations: default_iterations,
            expect: Expect::declines(),
        },
    ]
}

fn real_document_cases(default_iterations: usize) -> Vec<BenchCase> {
    let mut cases = Vec::new();

    if let Some(doc) = load_document("pandoc_manual.md") {
        let iterations = (default_iterations / 16).max(3);
        // Prose deep inside a definition-list item, a third of the way in:
        // the worst shape for a suffix window at scale, since almost the whole
        // document is still downstream of the seam.
        //
        // The roadmap predicted this one would keep declining, on the grounds
        // that the edit is inside a nested container and nested-container
        // regions are an explicit non-goal. It flips anyway, and the reason is
        // worth keeping: the region is not the definition-list *item*, it is
        // the whole top-level `DEFINITION_LIST` that contains it --- 10 576
        // bytes of 304 665, or 3.5%. The non-goal bites when a region would
        // have to start inside a container, not when an edit does.
        //
        // Floor ~5% under the lowest of three runs (3.1x, 3.1x, 3.2x).
        cases.push(BenchCase {
            id: "pandoc_manual_early_edit".to_owned(),
            input: doc.clone(),
            steps: vec![vec![range_change(292, 4, 292, 13, "APPENDING")]],
            iterations,
            expect: Expect::reuses().strategy("region").min_speedup(2.9),
        });
        // Line 200 is `[`setspace`]: ...`, and the replacement rewrites the
        // *label*. The parser's proximity guard declines, then the host scans
        // the new set and full-parses. This prices the safety fallback for a
        // document-scoped definition change.
        cases.push(BenchCase {
            id: "pandoc_manual_refdef_label_edit".to_owned(),
            input: doc.clone(),
            steps: vec![vec![range_change(200, 5, 200, 10, "manual")]],
            iterations,
            expect: Expect::declines(),
        });
        // Column 0 can introduce a block marker, so the token tier declines.
        // Both cases reparse the paragraph at line 7600 and check its seams.
        cases.push(BenchCase {
            id: "pandoc_manual_late_edit".to_owned(),
            input: doc.clone(),
            steps: vec![vec![insert_change(7600, 0, "NOTE: ")]],
            iterations,
            expect: Expect::reuses()
                .strategy("region")
                .min_speedup(25.0)
                .max_edit_median_us(210.0),
        });
        cases.push(BenchCase {
            id: "pandoc_manual_typing_stream".to_owned(),
            input: doc.clone(),
            steps: typing_stream(7600, 0, "NOTE: typing"),
            iterations,
            expect: Expect::reuses()
                .strategy("region")
                .min_speedup(25.0)
                .max_edit_median_us(150.0),
        });
        // The pair above, moved one column inward -- and that is the whole
        // token tier.
        //
        // Same document, same line, same keystrokes. Column 0 reaches the
        // region tier and re-parses 0.1% of a 300 KB document per keystroke;
        // column 40 replaces a single green token. Reading the two
        // side by side on every run is a better statement of the step change
        // than any one case getting faster, because it holds everything but the
        // tier constant.
        //
        // Line 7600 is `be set. Compiling file with such metadata produces the
        // following file` -- prose with no construct byte in it, which is what
        // makes it eligible. The two lines around it in the same paragraph do
        // carry constructs, but they are separate `TEXT` tokens.
        cases.push(BenchCase {
            id: "pandoc_manual_midline_edit".to_owned(),
            input: doc.clone(),
            steps: vec![vec![insert_change(7600, 40, "NOTE ")]],
            iterations,
            expect: Expect::reuses().strategy("token").min_speedup(38.0),
        });
        cases.push(BenchCase {
            id: "pandoc_manual_typing_stream_midline".to_owned(),
            input: doc,
            steps: typing_stream(7600, 40, "NOTE typing"),
            iterations,
            expect: Expect::reuses().strategy("token").min_speedup(40.0),
        });
    }

    // All three edit near the top of their document, so the nearest top-level
    // heading is close to byte 0 and the window the section strategy would
    // choose is over the cutoff. Before the region tier they were the shape
    // that paid one sub-microsecond decline and nothing else; they are the
    // three cases that tier was built for, and the enclosing top-level child is
    // what decides how much it wins:
    //
    //   large_authoring.qmd  GRID_TABLE  1569 B of 25 477   6.2%
    //   tables.qmd           FENCED_DIV   512 B of 25 179   2.0%
    //   math.qmd             PIPE_TABLE  1497 B of 30 112   5.0%
    //
    // `large_authoring.qmd` is the one to watch: it is the document that
    // carried the 13-17% end-to-end regression recorded in the roadmap, where
    // every keystroke declined the window cutoff and paid a full parse plus a
    // rejected reuse.
    //
    // Floors are ~5% under the lowest of three runs (4.0x, 4.0x, 3.2x). They
    // are an order of magnitude below the token tier's because these edits land
    // in tables and divs, not prose: the region is a whole block, so the win is
    // the block-to-document ratio rather than a token's.
    /// A real-document case: id, file, the edit's start/end line and column,
    /// its replacement, and the speedup floor it claims.
    type SmallerCase = (
        &'static str,
        &'static str,
        u32,
        u32,
        u32,
        u32,
        &'static str,
        f64,
    );

    let smaller: [SmallerCase; 3] = [
        (
            "large_authoring_single_edit",
            "large_authoring.qmd",
            60,
            4,
            60,
            10,
            "AUTHORING",
            3.8,
        ),
        (
            "tables_single_edit",
            "tables.qmd",
            40,
            4,
            40,
            8,
            "TABLES",
            3.8,
        ),
        ("math_single_edit", "math.qmd", 25, 3, 25, 8, "MATH", 3.0),
    ];

    for (id, file, sl, sc, el, ec, replacement, floor) in smaller {
        if let Some(doc) = load_document(file) {
            cases.push(BenchCase {
                id: id.to_owned(),
                input: doc,
                steps: vec![vec![range_change(sl, sc, el, ec, replacement)]],
                iterations: (default_iterations / 2).max(8),
                expect: Expect::reuses().strategy("region").min_speedup(floor),
            });
        }
    }

    cases
}

fn print_case(result: &CaseResult) {
    println!("\nCase: {}", result.id);
    println!("  Document size: {} bytes", result.document_size_bytes);
    println!(
        "  Steps: {} ({} content changes total)",
        result.steps, result.changes_total
    );
    println!("  Iterations: {}", result.iterations);
    println!(
        "  Full parse per step mean/median/p95: {:.2} / {:.2} / {:.2} us",
        result.full_parse.mean_us, result.full_parse.median_us, result.full_parse.p95_us
    );
    println!(
        "  Incremental per step mean/median/p95: {:.2} / {:.2} / {:.2} us",
        result.incremental.mean_us, result.incremental.median_us, result.incremental.p95_us
    );
    println!("  Speedup vs full: {:.2}x", result.speedup_vs_full);
    println!("  Fallback rate: {:.2}%", result.fallback_rate * 100.0);
    match (result.bail_cost_us, result.bail_cost_ratio) {
        (Some(us), Some(ratio)) => println!(
            "  Bail cost: {us:.2} us ({:.2}% of a full parse)",
            ratio * 100.0
        ),
        _ => println!("  Bail cost: n/a (no step reached the guard cascade and declined)"),
    }
    match (result.window_ratio, result.spliced_ratio) {
        (Some(window), Some(spliced)) => println!(
            "  Reused steps re-parsed {:.2}% of the document, spliced {:.2}%",
            window * 100.0,
            spliced * 100.0
        ),
        _ => println!("  Reused steps: none"),
    }
    if !result.strategy_counts.is_empty() {
        println!("  Strategies: {:?}", result.strategy_counts);
    }
    if !result.fallback_reasons.is_empty() {
        println!("  Fallback reasons: {:?}", result.fallback_reasons);
    }
}

/// The compact table the module doc carries. Printed last so a bench run can
/// be pasted straight into it.
fn print_summary(results: &[CaseResult]) {
    println!("\nSummary");
    println!("=======");
    println!(
        "{:<32} {:>7} {:>6} {:>7} {:>7} {:>8} {:>9} {:>7} {:>8}",
        "case", "bytes", "steps", "full", "incr", "speedup", "fallback", "bail%", "window%"
    );
    for result in results {
        let bail = match result.bail_cost_ratio {
            Some(ratio) => format!("{:.1}%", ratio * 100.0),
            None => "-".to_owned(),
        };
        let window = match result.window_ratio {
            Some(ratio) => format!("{:.1}%", ratio * 100.0),
            None => "-".to_owned(),
        };
        println!(
            "{:<32} {:>7} {:>6} {:>7.1} {:>7.1} {:>7.1}x {:>8.1}% {:>7} {:>8}",
            result.id,
            result.document_size_bytes,
            result.steps,
            result.full_parse.mean_us,
            result.incremental.mean_us,
            result.speedup_vs_full,
            result.fallback_rate * 100.0,
            bail,
            window
        );
    }
}

/// Check every case against the contract it declared, printing each check with
/// its margin so drift is visible well before it becomes a failure.
///
/// Returns the failures rather than panicking on the first, so one run tells
/// you everything that moved.
fn check_expectations(expectations: &[(String, Expect)], results: &[CaseResult]) -> Vec<String> {
    let mut failures = Vec::new();

    println!("\nThresholds");
    println!("==========");

    for (id, expect) in expectations {
        let Some(result) = results.iter().find(|result| &result.id == id) else {
            let failure = format!("{id}: declared but never ran");
            println!("  FAIL {id:<32} {failure}");
            failures.push(failure);
            continue;
        };

        let overhead_us = result.incremental.mean_us - result.full_parse.mean_us;
        let mut checks: Vec<(bool, String)> = Vec::new();

        // The reuse contract. Exact comparisons are deliberate: the rate is
        // declined steps over total steps, so "every step" and "no step" are
        // exactly 1.0 and 0.0, and one degraded keystroke in a stream of
        // fourteen must fail rather than round away.
        checks.push(match expect.reuse {
            Reuse::Always => (
                result.fallback_rate == 0.0,
                format!(
                    "splices every step (fallback {:.1}%)",
                    result.fallback_rate * 100.0
                ),
            ),
            Reuse::Never => (
                result.fallback_rate == 1.0,
                format!(
                    "declines every step (fallback {:.1}%)",
                    result.fallback_rate * 100.0
                ),
            ),
        });

        if let Some(min) = expect.min_speedup {
            checks.push((
                result.speedup_vs_full >= min,
                format!("speedup {:.2}x >= {min:.2}x", result.speedup_vs_full),
            ));
        }

        if let Some(max) = expect.max_edit_median_us {
            checks.push((
                result.incremental.median_us <= max,
                format!(
                    "median edit {:.2} us <= {max:.2} us",
                    result.incremental.median_us
                ),
            ));
        }

        if let Some(declared) = expect.strategy {
            let took: Vec<&str> = result.strategy_counts.keys().map(String::as_str).collect();
            checks.push((
                took == [declared],
                format!("every reused step took {declared:?} (took {took:?})"),
            ));
        }

        let (ceiling, why) = match expect.ceiling {
            Some((ceiling, reason)) => (ceiling, format!(" [{reason}]")),
            None => (MIN_SPEEDUP_CEILING, String::new()),
        };
        checks.push((
            result.speedup_vs_full >= ceiling || overhead_us <= MAX_ABSOLUTE_OVERHEAD_US,
            format!(
                "no regression: {:.2}x >= {ceiling:.2}x or {overhead_us:+.1} us <= {MAX_ABSOLUTE_OVERHEAD_US:.0} us{why}",
                result.speedup_vs_full
            ),
        ));

        if let (Some(ratio), Some(us)) = (result.bail_cost_ratio, result.bail_cost_us) {
            checks.push((
                ratio <= MAX_BAIL_RATIO || us <= MAX_ABSOLUTE_OVERHEAD_US,
                format!(
                    "bail {:.1}% <= {:.0}% or {us:.1} us <= {MAX_ABSOLUTE_OVERHEAD_US:.0} us",
                    ratio * 100.0,
                    MAX_BAIL_RATIO * 100.0
                ),
            ));
        }

        for (passed, description) in checks {
            println!(
                "  {} {id:<32} {description}",
                if passed { "ok  " } else { "FAIL" }
            );
            if !passed {
                failures.push(format!("{id}: {description}"));
            }
        }
    }

    failures
}

/// Fail before measuring anything if a document the gate depends on is absent.
fn check_required_documents() -> Vec<String> {
    REQUIRED_DOCUMENTS
        .iter()
        .filter(|name| !Path::new("benches/documents").join(name).is_file())
        .map(|name| format!("benches/documents/{name} is missing"))
        .collect()
}

fn main() {
    let config = Config::default();
    let default_iterations = env::var("PANACHE_LSP_BENCH_ITERATIONS")
        .ok()
        .and_then(|raw| raw.parse::<usize>().ok())
        .unwrap_or(80);

    // The gate. Off by default, so a run that only wants the numbers stays a
    // measurement and never fails the shell it was typed into.
    let assert_mode = matches!(
        env::var("PANACHE_LSP_BENCH_ASSERT").as_deref(),
        Ok("1") | Ok("true")
    );

    if assert_mode {
        let missing = check_required_documents();
        if !missing.is_empty() {
            eprintln!("PANACHE_LSP_BENCH_ASSERT=1 needs the real-document corpus:");
            for entry in &missing {
                eprintln!("  {entry}");
            }
            eprintln!("Run `benches/documents/download.sh` (or `task bench:lsp`).");
            std::process::exit(1);
        }
    }

    let mut cases = synthetic_cases(default_iterations);
    cases.extend(real_document_cases(default_iterations));

    let expectations: Vec<(String, Expect)> = cases
        .iter()
        .map(|case| (case.id.clone(), case.expect))
        .collect();

    println!("LSP Incremental Benchmarks");
    println!("==========================");

    let mut results = Vec::new();
    for case in cases {
        let result = run_case(
            &case.id,
            &case.input,
            &case.steps,
            case.iterations.max(1),
            &config,
        );
        print_case(&result);
        results.push(result);
    }

    print_summary(&results);

    let failures = if assert_mode {
        check_expectations(&expectations, &results)
    } else {
        Vec::new()
    };

    // Written before the verdict: a failing gate is exactly when the numbers
    // are worth keeping.
    if let Ok(path) = env::var("PANACHE_LSP_BENCH_OUTPUT_JSON") {
        let report = BenchmarkReport {
            schema_version: 3,
            results,
        };
        let json = serde_json::to_string_pretty(&report)
            .expect("failed to serialize LSP benchmark JSON report");
        fs::write(&path, json)
            .unwrap_or_else(|e| panic!("failed to write benchmark JSON report to '{path}': {e}"));
        println!("\nWrote JSON report to {}", path);
    }

    if !failures.is_empty() {
        eprintln!("\n{} threshold(s) failed:", failures.len());
        for failure in &failures {
            eprintln!("  {failure}");
        }
        std::process::exit(1);
    }
}
