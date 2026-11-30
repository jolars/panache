# Panache performance measurements

For parser work, use the `panache-parser` crate's `profile_parse` example
with `pandoc/MANUAL.txt` or a file that reproduces the reported behavior.
For formatter internals, select the input with `PANACHE_BENCH_DOC` and the
repeat count with `PANACHE_BENCH_ITERATIONS`. Use
`benches/documents/download.sh` if you need the pinned corpus.

```sh
CARGO_PROFILE_RELEASE_DEBUG=true cargo build --release \
  --example profile_parse -p panache-parser
./target/release/examples/profile_parse pandoc/MANUAL.txt 200
PANACHE_BENCH_DOC=pandoc_manual.md PANACHE_BENCH_ITERATIONS=3 \
  cargo bench --bench formatting
```

For end-to-end formatting, build the release CLI and run it with the relevant
file and configuration. The devenv shell provides Hyperfine. Supply a shell
when timing a command with redirection, for example:

```sh
hyperfine --shell=default --warmup 3 \
  './target/release/panache format < pandoc/MANUAL.txt > /dev/null'
```

## Historical hotspot notes

These results describe prior inputs and builds. Re-measure on the current
revision before applying the same changes.

### Parser and formatter examples

Every parser/formatter hotspot recovered so far falls into one of
these buckets. Identify which one BEFORE editing:

- **Slice-pattern trim** — `s.trim_*_matches([' ', '\t'])` or similar
  ASCII-set trims show up as `core::str::trim_matches` /
  `trim_start_matches` with `MultiCharEqSearcher` /
  `CharPredicateSearcher::next_reject` in the call stack. Replace
  with byte-level helpers from `parser/utils/helpers.rs`
  (`trim_end_newlines`, `trim_start_spaces_tabs`,
  `trim_end_spaces_tabs`, `is_blank_line`).
- **`.trim().is_empty()` on every line** — Unicode whitespace
  iterator for what is always ASCII. Use `is_blank_line(s)` instead.
- **Per-line block parser invoked without leading-byte gate** —
  `try_parse_*` runs on every non-blank line; allocates / scans
  before realizing the line can't possibly be the construct. Add a
  cheap byte gate: `bytes after up to 3 spaces` matches the expected
  leading byte. Examples that paid off (parser): `[` for ref-def +
  footnote-def, `<` for HTML block, `:` for fenced-div + def-marker,
  `=`/`-` for setext underline (next line). Skip when the existing
  inner check is already byte-cheap (`count_blockquote_markers`
  already has one).
- **Per-call `String` allocation on a no-match path** — a
  `try_parse_*` function that returns `Option<(String, …)>` allocates
  the string even when the caller's outer guard rejects it. Change
  the signature to return `Option<usize>` (or `Option<&str>`) and
  have the caller build the `String` only on confirmed match.
- **Per-iteration `Vec::new()` in a hot loop** — `.collect::<Vec<_>>()`
  inside an inner loop, or fresh `Vec` per call to a function that's
  invoked per range/paragraph/line. Either pool via the scratch
  bundle pattern in `inline_ir.rs::ScratchBundle` or hoist +
  `clear()` + `extend()` so capacity is reused across iterations.
- **Per-call malloc for a discardable builder** —
  `GreenNodeBuilder::new()` in `detect_prepared` to "try a parse and
  throw it away" allocates a fresh NodeCache each call. The right
  fix is splitting the parser function into a separate `validate_*`
  that doesn't emit, *not* pooling the discardable builder (the
  cache holds Arcs across parses and pooling it across the benchmark
  loop creates an unrealistic flatter — each iteration after the
  first hits a warm cache that wouldn't exist in real CLI usage).
- **char-walk where bytes would do** — code-span / list-marker-like
  scanners stepping `pos += rest[pos..].chars().next()?.len_utf8()`
  byte-by-byte through plain ASCII. Replace with `memchr`-style
  `bytes.iter().position(|&b| b == NEEDLE)` (the compiler emits
  vectorized memchr). All Pandoc / CommonMark structural bytes are
  ASCII, so byte-level scans are losslessness-safe.
- **`to_uppercase()` / `to_lowercase()` on ASCII** — Unicode
  case-folding allocates a fresh `String`. For ASCII-only checks
  (e.g. Roman numeral validation), case-fold a byte at a time via
  `b & !0x20`.
- **Formatter wrapping / line-builder churn** — formatter-specific
  hotspots tend to live in wrapping
  (`crates/panache-formatter/src/formatter/wrapping.rs`), inline
  emission (`inlines.rs`), and table layout (`tables.rs`). Common
  shapes: `String` allocation per inline span, repeated width
  recalculation, per-line `Vec<String>` for column widths. Same
  buckets as above, just different files.
- **rowan internals (NodeCache::token, Arc::drop_slow,
  reserve_rehash, ThinArc::from_header_and_iter)** — these dominate
  the residual ~12-15% on parser benchmarks. Proportional to
  `builder.token()` / `builder.start_node()` call count and to the
  size of the resulting green tree. Reducing them means emitting
  fewer tokens (e.g. coalescing a per-line `TEXT + NEWLINE` pair in
  raw / code blocks into one `TEXT` token where the formatter
  doesn't need the split). This is invasive — verify CST snapshots
  and the formatter round-trip before changing emitter shape. Don't
  try to pool the NodeCache across parses; it holds Arc'd green
  nodes (memory leak) and warming it across benchmark iterations
  creates a misleading result.

## Key files — parser

- `crates/panache-parser/examples/profile_parse.rs` — the harness.
- `crates/panache-parser/src/parser/utils/helpers.rs` — byte-level
  trim / blank-line helpers; first place to look for an existing
  helper before adding a new one.
- `crates/panache-parser/src/parser/inlines/inline_ir.rs` —
  `ScratchEvents` / `ScratchBundle` thread-local pool pattern;
  `build_full_plans` for per-paragraph IR work.
- `crates/panache-parser/src/parser/block_dispatcher.rs` — every
  block parser's `detect_prepared` lives here; this is the hot
  per-line dispatch site.
- `crates/panache-parser/src/parser/inlines/refdef_map.rs` —
  document-wide refdef pre-pass, called once per parse.
- `pandoc/MANUAL.txt` — 300 KB stress doc.

## Key files — formatter

- `benches/formatting.rs` — the bench harness; respects
  `PANACHE_BENCH_DOC` and `PANACHE_BENCH_ITERATIONS`.
- `benches/documents/` — set of stress docs (`small`,
  `medium_quarto`, `tables`, `math`, `large_authoring`,
  `pandoc_manual.md`).
- `crates/panache-formatter/src/formatter/` — split by concern
  (`wrapping`, `inlines`, `paragraphs`, `headings`, `lists`,
  `tables`, …). Match the file to the construct your hotspot
  involves.
- `crates/panache-formatter/src/formatter.rs` — top-level
  orchestration.
- `tests/fixtures/cases/` — formatter goldens (`UPDATE_EXPECTED=1`
  to refresh, but verify diffs carefully — the formatter's
  idempotency invariant means a wrong refresh is a silent
  regression).

## Don't redo / known traps

- **`split_lines_inclusive` LF pre-count regressed parser wall time.**
  The extra pass over the input cost more than the resize-grow it
  saved. Don't try this again unless you change the data structure
  (e.g. thread-local pooled `Vec<&'static str>` via lifetime
  transmute) — and even then, prove the win with measurement first.
- **`BlockQuoteParser::detect_prepared` byte-gate was a noise-level
  regression.** `count_blockquote_markers` already has its own
  internal byte-cheap check; layering another gate on top added a
  tiny cost without saving meaningful work.
- **Don't pool the rowan `NodeCache` across parses.** Holds Arc'd
  green nodes (LSP memory leak) and produces misleading benchmark
  numbers (warm cache after iter 1).
- **Don't trust `cpu_atom` perf samples on a hybrid-core CPU.** Read
  `cpu_core` data; atom is too few samples to be reliable.
- **Don't add a too-permissive byte-gate.** It has no effect. The
  gate must match the construct's actual first-byte set after
  indent; verify with the full test suite, not just by reading the
  parser code.
- **Don't add `String::new()` in a `detect_prepared` before the
  gate.** `ReferenceDefinitionParser` was the canonical example —
  the multi-line `String::new() + push_str` ran on every line; the
  byte gate is what unlocked the 15% wall-time jump.

## Experimental block planner

The `experimental-block-parser` feature exposes a second parser to tests and
the comparison example. The planner records block ranges and container
decisions before CST emission. It uses Panache's inline, YAML, raw HTML,
and table emitters. The comparison checks source round-trips, green trees,
and diagnostics before timing either engine.

```sh
cargo build --release --features experimental-block-parser \
  --example compare_block_parsers
target/release/examples/compare_block_parsers --flavor commonmark \
  README.md benches/documents/pandoc_manual.md crates/panache-parser/README.md
target/release/examples/compare_block_parsers --flavor quarto \
  docs/guide/integrations.qmd docs/getting-started.qmd docs/guide/performance.qmd \
  benches/documents/{large_authoring,tables,math}.qmd
cargo test -p panache-parser --features experimental-block-parser \
  --test commonmark experimental_block_coverage -- --nocapture
```

The replacement parser's incremental gate runs the seeded edit harness and
focused splice tests used by CI.

```sh
PANACHE_FUZZ_ITERS=10 cargo test -p panache-parser \
  --features experimental-block-parser --test incremental_fuzz \
  --test experimental_block -- --nocapture
```

The harness carries the tree and diagnostics across edits and compares each
result with a fresh parse by the replacement parser. It reports how often
each splice strategy runs and how often the caller falls back to a full
parse. The focused tests verify green subtree identity and count all fragment
bytes submitted by the reparser, including failed probes. Download the pinned
benchmark corpus to include the larger real documents in the seeded run.

The example resolves Panache project settings for each file. Run the full
Julia guide from the pinned benchmark corpus with the checked-in config.

```sh
target/release/examples/compare_block_parsers \
  --config benches/documents/block-parser.toml benches/documents/math.qmd
```

This config disables grid tables. The guide still exercises YAML metadata,
fenced divs, pipe tables, and executable chunks. The example checks both
engines against the same source, CST, and diagnostics for the original
document and each edit before collecting timings.

In one release run on the 30,112-byte guide, the full-parse median was
565 µs for the incumbent and 359 µs for the planner. The p95 was 613 µs
and 434 µs, respectively. The two region edits had medians of 221 µs and
96 µs on the incumbent and 214 µs and 91 µs on the planner. Both engines
submitted 1,940 and 1,255 fragment bytes for those edits.

On Linux with an AMD Ryzen 9 7900, using Rust 1.98.1 and the workspace release
profile at base revision `817e7ae0`, three runs collected 200 samples per engine
and case after 16 warmups. The table gives the range of run medians in
microseconds. The edit column measures the first region splice in a chain that
also types inside the region and replaces the whole file. It measures parser
latency with cached reference labels. The example reports throughput, p95, bytes replaced, and bytes
submitted to fragment parsers, including seam checks.

  | Document        | Full parse, current | Full parse, prototype | Region edit, current | Region edit, prototype |
  | ---             | ---:                | ---:                  | ---:                 | ---:                   |
  | Project README  |             214–304 |               120–168 |              139–247 |                120–207 |
  | Parser README   |               19–33 |                 10–17 |                17–30 |                  12–21 |
  | Integrations    |             168–198 |               104–126 |               93–102 |                  81–89 |
  | Getting Started |             272–278 |               148–154 |              106–110 |                 97–101 |
  | Performance     |           1090–1311 |              910–1086 |              204–230 |                190–214 |

The CommonMark sweep found 561 examples with CST, source, and rendered HTML
parity, 90 explicit coverage gaps, and one source mismatch. Example 143
exercises fence info with multiple spaces before the language. The existing
fence emitter used by both engines changes those bytes. The pinned Pandoc
manual and the three downloaded Quarto documents did not qualify for timing
in the prototype run with flavor defaults.
Mixed quote and list nesting and several Pandoc block extensions remain outside
the tested slice. Both engines submitted the same fragment sizes for the
measured edits. For example, the Performance guide’s first edit replaced 387
bytes and submitted 1,643 bytes across the region and its seam checks.

The planner keeps paragraph promotion, list continuation, and fenced div
closing ahead of emission. Top-level paragraphs retain line ranges that the
inline emitter reads directly. Pipe table recognition records prepared rows
and caption bounds, so the prototype emits each table directly into the CST.
The incumbent dispatcher builds a separate green subtree during detection
and copies it into the CST. Lists and quotes still use separate continuation
rules, and the code and HTML emitters still scan their bounded inputs. The experiment demonstrates the cost of
emitting equivalent CSTs for the supported slice. How much control flow the
model can remove with broader dialect coverage remains open.

The production LSP write-phase gate passed. The parse benchmark's
`large_authoring_single_edit` case missed the 3.80× threshold on both the
clean baseline (3.65×) and the experimental branch (3.70×).

The first mixed-container slice raised CommonMark parity to 590 examples.
The sweep reports 61 explicit gaps and the same source mismatch in example
143. It prints the example number, construct, and source byte offset for
each gap. The release comparison reaches the Pandoc manual's nested block
at byte 155207. With default Quarto options, grid tables are still the
first unsupported construct in the large authoring, tables, and math
benchmarks. The math benchmark passes preflight with the checked-in
configuration that disables grid tables.

### Shared list and blockquote planner checkpoint

On the AMD Ryzen 9 7900 with Rust 1.98.1, the release comparison reached
timing for all six workloads that qualified at base revision `c39990bf`.
The Pandoc manual also qualified under CommonMark. The table gives median
and p95 in microseconds for each operation, with incumbent timings on the
left of the arrow and experimental timings on the right.

  | Workload                       | Full parse                        | Line-start edit                   | Typing edit                  | Whole-file replacement |
  | ---                            | ---:                              | ---:                              | ---:                         | ---:                   |
  | Project README                 |     223.5 / 255.7 → 134.9 / 150.8 |     136.4 / 149.6 → 116.0 / 124.2 |        2.7 / 3.0 → 2.6 / 2.8 |  2.0 / 2.2 → 1.1 / 1.2 |
  | Pandoc manual                  | 5123.4 / 5254.0 → 2826.3 / 2920.9 | 1379.3 / 1414.4 → 1375.4 / 1404.2 |    43.6 / 48.7 → 44.3 / 52.2 |  3.7 / 5.2 → 2.9 / 3.4 |
  | Parser README                  |          17.7 / 18.3 → 9.9 / 10.2 |         16.1 / 16.4 → 11.1 / 11.4 |        9.5 / 9.7 → 6.3 / 6.5 |  1.5 / 1.5 → 0.7 / 0.8 |
  | Integrations                   |      158.8 / 164.7 → 97.1 / 102.8 |         90.2 / 97.5 → 77.7 / 83.6 |    41.6 / 45.8 → 35.0 / 38.6 |  2.5 / 2.6 → 1.1 / 1.2 |
  | Getting Started                |     260.1 / 276.7 → 149.3 / 160.4 |       102.5 / 109.3 → 93.4 / 99.9 |    45.9 / 50.6 → 41.4 / 47.2 |  2.3 / 2.4 → 1.1 / 1.2 |
  | Performance                    |   1055.6 / 1075.0 → 898.1 / 920.9 |     199.2 / 212.5 → 185.4 / 193.5 |  101.2 / 107.3 → 91.4 / 97.2 |  2.7 / 2.9 → 1.3 / 1.4 |
  | Math with grid tables disabled |     484.0 / 505.5 → 314.2 / 328.0 |     190.4 / 200.1 → 180.9 / 190.6 |    83.1 / 89.5 → 77.6 / 82.9 |  2.5 / 2.6 → 1.2 / 1.3 |

Across the six comparable workloads, the experimental full-parse medians
were 56–85% of the incumbent medians, versus 54–85% at the base revision.
The experimental line-start edit medians were 69–95% of the incumbent
medians, versus 72–95% at the base revision.

With default Quarto options, `large_authoring.qmd`, `tables.qmd`, and
`math.qmd` stopped at grid tables at bytes 990, 3539, and 28452,
respectively.

In release scaling checks, increasing repeated quoted pipe tables from
4,000 to 16,000 increased median parse time from 6.4 ms to 26.2 ms.
Increasing consecutive blank lines inside a list from 16,000 to 32,000
increased the median from 1.0 ms to 2.0 ms. These checks measured the
experimental parser over 15 samples per input.

### Definition list and footnote body checkpoint

The release comparison used the same AMD Ryzen 9 7900, Rust 1.98.1,
documents, and parser options as the baseline run at `7f4282f6`.
Seven workloads passed preflight. The table records median and p95 in
microseconds, with the incumbent on the left of each arrow and the planner
on the right.

| Workload | Full parse | Line-start edit | Typing edit | Whole-file replacement |
| --- | ---: | ---: | ---: | ---: |
| Project README | 217.9 / 312.6 → 132.5 / 184.3 | 139.6 / 153.7 → 118.8 / 138.5 | 2.7 / 3.2 → 2.6 / 3.0 | 2.1 / 2.3 → 1.1 / 1.4 |
| Pandoc manual | 5188.8 / 5786.2 → 2883.4 / 3314.3 | 1439.2 / 1595.4 → 1417.5 / 1616.8 | 45.2 / 50.9 → 44.5 / 51.2 | 5.9 / 9.9 → 3.9 / 7.3 |
| Parser README | 18.5 / 19.5 → 10.5 / 12.8 | 16.9 / 19.6 → 11.9 / 14.1 | 10.0 / 10.8 → 6.8 / 7.1 | 1.5 / 1.6 → 0.7 / 0.8 |
| Integrations | 167.5 / 190.3 → 103.0 / 118.0 | 95.2 / 112.8 → 82.1 / 94.2 | 43.5 / 49.6 → 37.1 / 42.3 | 2.5 / 3.4 → 1.2 / 1.4 |
| Getting Started | 272.7 / 358.7 → 158.4 / 221.2 | 109.6 / 134.4 → 98.5 / 115.7 | 49.2 / 62.4 → 43.6 / 50.1 | 2.4 / 3.6 → 1.2 / 1.4 |
| Performance | 1058.2 / 1270.8 → 909.9 / 1015.4 | 203.9 / 233.8 → 189.8 / 211.2 | 102.2 / 119.5 → 92.4 / 102.7 | 2.9 / 3.8 → 1.4 / 1.7 |
| Math with grid tables disabled | 500.6 / 570.5 → 330.4 / 458.1 | 203.0 / 292.3 → 193.6 / 245.6 | 88.3 / 123.1 → 83.6 / 113.3 | 2.6 / 4.0 → 1.3 / 1.8 |

Planner full-parse medians were 56–86% of the incumbent medians,
compared with 55–85% at the baseline. Line-start edit medians were
70–98% of the incumbent medians, compared with 70–101% at the
baseline. Both engines' p95 timings varied between runs when the host was busy.

With default Quarto options, `large_authoring.qmd`, `tables.qmd`, and
`math.qmd` stopped at grid tables at bytes 990, 3539, and 28452, respectively.

### Body boundary and table lookahead checkpoint

The release comparison used the same machine, documents, and options for
`319045e1` and the follow-up. All seven timed workloads passed preflight.
Each cell gives median and p95 in microseconds, with the incumbent on the
left and the planner on the right.

| Workload | Full parse | Line-start edit | Typing edit | Whole-file replacement |
| --- | ---: | ---: | ---: | ---: |
| Project README | 209.9 / 223.4 → 130.3 / 138.2 | 166.3 / 172.2 → 121.3 / 127.3 | 2.6 / 2.9 → 2.5 / 2.8 | 2.0 / 2.2 → 1.1 / 1.2 |
| Pandoc manual | 5035.0 / 5090.1 → 2824.2 / 2874.5 | 2155.9 / 2192.3 → 1433.6 / 1476.1 | 42.9 / 47.9 → 42.6 / 46.8 | 3.8 / 5.7 → 2.8 / 3.4 |
| Parser README | 18.0 / 18.4 → 10.5 / 10.8 | 19.9 / 20.4 → 11.8 / 12.6 | 9.7 / 9.9 → 6.7 / 6.9 | 1.5 / 1.6 → 0.8 / 0.9 |
| Integrations | 159.2 / 174.4 → 97.5 / 105.7 | 89.7 / 106.5 → 78.1 / 88.7 | 41.7 / 47.6 → 35.6 / 40.9 | 2.5 / 3.3 → 1.1 / 1.4 |
| Getting Started | 264.3 / 274.1 → 151.5 / 158.4 | 101.9 / 108.4 → 92.7 / 98.0 | 45.9 / 50.6 → 41.6 / 45.9 | 2.3 / 2.4 → 1.1 / 1.2 |
| Performance | 1026.4 / 1051.0 → 874.1 / 892.4 | 196.7 / 222.3 → 184.0 / 201.8 | 100.2 / 117.6 → 90.3 / 108.8 | 2.8 / 3.2 → 1.4 / 1.6 |
| Math with grid tables disabled | 483.9 / 502.9 → 319.4 / 329.3 | 190.9 / 207.3 → 182.0 / 196.5 | 84.4 / 93.3 → 78.2 / 85.8 | 2.4 / 2.7 → 1.2 / 1.3 |

Planner full-parse medians were 56–85% of the incumbent medians
after the follow-up and 56–86% at `319045e1`. For line-start edits
the ratios were 59–95% after the follow-up and 73–99% at the baseline.
With default Quarto options, `large_authoring.qmd`, `tables.qmd`, and
`math.qmd` stopped at grid tables at bytes 990, 3539, and 28452, respectively.

A separate in-process probe measured full parses of a Quarto footnote
containing repeated blank-separated paragraphs. The paragraphs contained
either a literal pipe or a dash-prefixed continuation line. Both builds
used the workspace release parser and ran on the same logical CPU. The
probe checked source, CST, and diagnostics against the incumbent before
collecting five samples. Timings are median and range in milliseconds.

| Paragraphs | Literal pipe at `319045e1` | Literal pipe after | Dash at `319045e1` | Dash after |
| ---: | ---: | ---: | ---: | ---: |
| 4,000 | 497.34 (492.03–500.91) | 2.23 (2.20–3.16) | 130.73 (130.63–132.41) | 3.13 (3.10–4.20) |
| 8,000 | 1965.15 (1961.84–1980.51) | 4.42 (4.40–6.42) | 548.75 (546.37–549.08) | 6.23 (6.15–8.43) |

### Grid table checkpoint

The release comparison used the same machine, documents, and options as the
previous checkpoint. Each cell gives median and p95 in microseconds, with
incumbent timings on the left and planner timings on the right.

| Workload | Full parse | Line-start edit | Typing edit | Whole-file replacement |
| --- | ---: | ---: | ---: | ---: |
| Project README | 208.4 / 220.7 → 126.3 / 141.5 | 136.4 / 141.7 → 115.2 / 121.1 | 2.7 / 2.7 → 2.5 / 2.6 | 2.0 / 2.1 → 1.1 / 1.2 |
| Pandoc manual | 5068.7 / 5155.4 → 2823.9 / 2926.3 | 1378.8 / 1404.7 → 1348.4 / 1365.7 | 43.4 / 47.7 → 43.2 / 47.5 | 3.6 / 4.0 → 2.7 / 2.9 |
| Parser README | 18.0 / 18.4 → 10.1 / 10.5 | 16.3 / 16.8 → 11.1 / 11.8 | 9.6 / 9.7 → 6.3 / 6.5 | 1.5 / 1.6 → 0.7 / 0.8 |
| Integrations | 161.7 / 236.6 → 99.6 / 151.8 | 90.3 / 96.3 → 78.8 / 83.6 | 41.0 / 45.0 → 34.8 / 37.7 | 2.5 / 2.7 → 1.1 / 1.2 |
| Getting Started | 260.0 / 266.2 → 151.0 / 158.0 | 102.3 / 107.8 → 93.9 / 101.9 | 45.1 / 49.8 → 41.1 / 45.8 | 2.3 / 2.4 → 1.1 / 1.1 |
| Performance | 1033.0 / 1043.5 → 882.7 / 894.1 | 196.0 / 205.1 → 186.2 / 194.2 | 98.7 / 105.2 → 89.9 / 95.0 | 2.8 / 3.0 → 1.3 / 1.4 |
| Tables | 665.4 / 679.4 → 476.9 / 492.1 | 218.6 / 238.7 → 209.8 / 225.3 | 106.2 / 120.0 → 99.1 / 112.3 | 2.7 / 3.1 → 1.3 / 1.5 |
| Math | 501.5 / 532.3 → 330.0 / 358.0 | 196.6 / 215.8 → 188.8 / 207.6 | 84.3 / 98.7 → 79.9 / 93.7 | 2.5 / 2.7 → 1.2 / 1.4 |
| Math with grid tables disabled | 488.3 / 511.0 → 318.8 / 330.8 | 190.3 / 199.9 → 180.6 / 190.0 | 82.4 / 88.1 → 76.2 / 81.8 | 2.5 / 2.6 → 1.2 / 1.3 |

In paired runs before and after the grid table port, the planner's full-parse
medians were 56–85% of the incumbent medians across the seven workloads that
reached timing in both runs. The planner's line-start edit medians were
71–99% of the incumbent medians before the port and 68–98% after it.

With default Quarto options, `tables.qmd` and `math.qmd` passed preflight
and reached timing. The grid tables in `large_authoring.qmd` matched the
incumbent CST. Preflight still found differences in fenced div nesting and
inline prefix placement outside the tables. The previous build also failed
preflight for that document with grid tables disabled.

### Simple and multiline table checkpoint

The release comparison used the previous checkpoint's documents and options.
Both runs used the same logical CPU on the AMD Ryzen 9 7900. Each cell gives
median and p95 in microseconds, with incumbent timings on the left and planner
timings on the right.

| Workload | Full parse | Line-start edit | Typing edit | Whole-file replacement |
| --- | ---: | ---: | ---: | ---: |
| Project README | 216.8 / 232.4 → 133.0 / 147.3 | 141.0 / 155.5 → 119.3 / 125.5 | 2.6 / 2.9 → 2.6 / 2.8 | 2.0 / 2.2 → 1.2 / 1.3 |
| Pandoc manual | 5213.2 / 5303.5 → 2917.4 / 3101.9 | 1423.1 / 1477.5 → 1391.5 / 1429.2 | 44.9 / 49.5 → 44.8 / 49.4 | 4.0 / 7.3 → 3.0 / 5.1 |
| Parser README | 18.3 / 21.1 → 10.3 / 10.9 | 16.5 / 17.4 → 11.5 / 12.6 | 9.6 / 10.0 → 6.6 / 6.8 | 1.5 / 1.6 → 0.8 / 0.8 |
| Integrations | 166.0 / 181.1 → 103.0 / 111.3 | 95.9 / 105.2 → 82.8 / 89.4 | 42.9 / 47.8 → 38.4 / 41.8 | 2.6 / 3.0 → 1.3 / 1.4 |
| Getting Started | 278.8 / 293.0 → 164.2 / 176.5 | 108.3 / 115.9 → 97.8 / 103.7 | 47.3 / 51.8 → 45.1 / 49.7 | 2.4 / 2.6 → 1.2 / 1.3 |
| Performance | 1075.5 / 1109.4 → 914.9 / 938.8 | 204.6 / 213.4 → 189.5 / 204.9 | 102.0 / 108.4 → 93.6 / 99.0 | 3.0 / 3.2 → 1.5 / 1.6 |
| Tables | 708.2 / 735.5 → 511.8 / 535.9 | 230.2 / 241.8 → 219.7 / 231.4 | 110.9 / 118.6 → 106.0 / 114.0 | 2.9 / 3.0 → 1.5 / 1.6 |
| Math | 515.5 / 534.8 → 340.1 / 355.3 | 202.1 / 211.8 → 190.7 / 201.3 | 87.3 / 94.0 → 83.0 / 90.1 | 2.6 / 2.8 → 1.3 / 1.4 |
| Math with grid tables disabled | 505.0 / 523.1 → 332.5 / 347.6 | 196.8 / 211.3 → 186.5 / 195.6 | 84.8 / 90.7 → 78.8 / 84.6 | 2.6 / 2.8 → 1.3 / 1.4 |

The planner's full-parse medians were 56–85% of the incumbent medians in both
runs. Its line-start medians moved from 70–101% to 70–98%, and its typing
medians stayed within 68–100%. The planner's whole-file replacement medians
were 0.8–3.0 µs after the port. The same nine workloads reached timing in both
runs. `large_authoring.qmd` failed CST or diagnostic preflight in both runs.

Three Pandoc corpus fixtures also ran with Quarto defaults. All three failed
preflight before the port and reached timing afterward. Fixture 0541 has no
second blank line, so the edit benchmark has no edit location for it.

| Pandoc fixture | Full parse | Line-start edit | Typing edit | Whole-file replacement |
| --- | ---: | ---: | ---: | ---: |
| 0123, caption before a multiline table | 10.6 / 11.9 → 4.7 / 5.3 | 12.7 / 13.3 → 6.6 / 7.7 | 11.6 / 12.3 → 5.5 / 6.4 | 1.9 / 2.0 → 0.8 / 0.8 |
| 0124, caption after a multiline table | 6.7 / 7.0 → 4.6 / 4.8 | 9.7 / 9.9 → 6.5 / 6.6 | 3.1 / 3.1 → 2.0 / 2.1 | 1.9 / 1.9 → 0.8 / 0.9 |
| 0541, simple table in a blockquote | 3.5 / 3.7 → 2.2 / 2.4 | — | — | — |

### Pandoc HTML block checkpoint

The release comparison reran the previous checkpoint's workloads with the
same parser options on logical CPU 4 of the AMD Ryzen 9 7900. Each cell gives
median and p95 in microseconds, with incumbent timings on the left and planner
timings on the right.

| Workload | Full parse | Line-start edit | Typing edit | Whole-file replacement |
| --- | ---: | ---: | ---: | ---: |
| Project README | 212.0 / 220.2 → 131.0 / 138.2 | 140.2 / 146.0 → 120.4 / 125.8 | 2.7 / 2.9 → 2.6 / 2.8 | 2.1 / 2.2 → 1.2 / 1.3 |
| Pandoc manual | 5123.8 / 5234.5 → 2873.7 / 2988.8 | 1403.1 / 1438.9 → 1402.1 / 1434.1 | 44.7 / 48.8 → 44.7 / 48.4 | 3.9 / 4.2 → 2.9 / 3.2 |
| Parser README | 18.2 / 19.9 → 10.4 / 10.8 | 16.5 / 17.6 → 11.5 / 12.4 | 9.7 / 9.9 → 6.5 / 6.7 | 1.5 / 1.6 → 0.8 / 0.8 |
| Integrations | 162.2 / 168.1 → 99.8 / 106.0 | 93.3 / 99.4 → 81.0 / 87.3 | 42.7 / 45.8 → 36.2 / 40.0 | 2.6 / 2.8 → 1.2 / 1.4 |
| Getting Started | 276.7 / 292.8 → 162.0 / 171.9 | 108.2 / 115.8 → 98.5 / 105.0 | 48.0 / 52.7 → 43.0 / 47.5 | 2.4 / 2.5 → 1.2 / 1.3 |
| Performance | 1075.2 / 1094.2 → 914.8 / 931.5 | 202.9 / 214.6 → 190.3 / 198.0 | 103.0 / 109.2 → 92.2 / 97.2 | 3.1 / 3.2 → 1.5 / 1.6 |
| Tables | 691.6 / 712.7 → 498.8 / 520.1 | 229.0 / 242.9 → 218.8 / 238.8 | 112.3 / 120.6 → 105.0 / 113.5 | 2.8 / 2.9 → 1.5 / 1.6 |
| Math | 510.9 / 517.9 → 335.2 / 345.4 | 201.8 / 209.6 → 193.2 / 200.4 | 88.1 / 94.2 → 82.8 / 88.1 | 2.6 / 2.7 → 1.3 / 1.3 |
| Math with grid tables disabled | 497.7 / 505.0 → 327.5 / 336.0 | 196.4 / 202.8 → 188.8 / 197.2 | 84.9 / 90.5 → 80.5 / 85.3 | 2.5 / 2.7 → 1.2 / 1.3 |

Across these nine workloads, the planner's full-parse medians were 56–86% of
the incumbent before the port and 56–85% afterward. Line-start edit medians
moved from 71–101% to 70–100%, and typing medians moved from 68–102% to
67–100%. The planner's whole-file replacement medians were 0.8–2.9 µs after
the port. `large_authoring.qmd` failed CST or diagnostic preflight in both
runs.

The three table fixtures passed preflight in both runs. Five HTML fixtures
that the planner previously declined reached timing after the port. A dash
means the fixture had no second blank line for the edit sequence.

| Workload | Full parse | Line-start edit | Typing edit | Whole-file replacement |
| --- | ---: | ---: | ---: | ---: |
| 0123, caption before a multiline table | 10.6 / 11.2 → 4.7 / 5.2 | 13.1 / 13.6 → 6.9 / 7.2 | 12.0 / 12.5 → 5.8 / 6.7 | 1.9 / 1.9 → 0.8 / 0.8 |
| 0124, caption after a multiline table | 6.7 / 7.0 → 4.5 / 4.7 | 10.0 / 10.2 → 6.8 / 7.0 | 3.4 / 3.4 → 2.3 / 2.4 | 1.8 / 1.9 → 0.8 / 0.8 |
| 0541, simple table in a blockquote | 3.4 / 3.6 → 2.1 / 2.3 | — | — | — |
| 0199, nested native divs | 6.1 / 6.3 → 6.9 / 7.5 | 7.5 / 7.7 → 8.5 / 8.7 | 7.1 / 7.3 → 8.1 / 8.5 | 1.9 / 1.9 → 0.8 / 0.8 |
| 0481, comment trailing prose in a fenced div | 3.5 / 3.6 → 3.0 / 3.1 | — | — | — |
| 0495, unclosed div in a list item | 5.6 / 5.8 → 4.8 / 5.0 | — | — | — |
| 0610, quoted div stops before the next list item | 5.6 / 5.8 → 5.5 / 5.7 | — | — | — |
| 0611, comment trailing prose in a quoted item | 5.0 / 5.1 → 4.8 / 5.0 | — | — | — |

For the nested div fixture, the planner took about 1 µs more than the incumbent
for a full parse and for each region edit. The other four HTML fixtures had
planner full-parse medians within 0.8 µs of the incumbent.

### Pandoc line, title, and raw TeX block checkpoint

Both release builds ran on logical CPU 4 of an Intel Core Ultra 7 155U with
Rust 1.98.1. The runs used the previous checkpoint's documents and options
and added four Pandoc corpus fixtures under Quarto defaults. The baseline
rebuild used revision `70678ae5` so both builds could run on the same host.
Each cell gives the median and p95 in microseconds, with the incumbent on
the left and the planner on the right.

| Workload | Full parse | Line-start edit | Typing edit | Whole-file replacement |
| --- | ---: | ---: | ---: | ---: |
| Project README | 456.5 / 493.9 → 267.3 / 292.2 | 259.1 / 271.3 → 218.0 / 232.7 | 5.9 / 6.1 → 5.7 / 6.0 | 4.7 / 5.1 → 2.7 / 3.0 |
| Pandoc manual | 9289.9 / 10271.6 → 5173.8 / 5710.4 | 2045.5 / 2305.0 → 2040.4 / 2268.6 | 82.8 / 96.6 → 83.1 / 94.4 | 9.2 / 12.8 → 7.1 / 9.0 |
| Parser README | 34.1 / 37.6 → 18.6 / 19.2 | 28.9 / 32.1 → 18.6 / 20.6 | 17.2 / 18.1 → 10.6 / 11.8 | 3.1 / 3.3 → 1.3 / 1.5 |
| Integrations | 352.1 / 395.7 → 215.3 / 241.7 | 168.2 / 189.7 → 143.3 / 160.3 | 74.9 / 83.6 → 62.7 / 69.4 | 5.6 / 6.3 → 2.8 / 3.2 |
| Getting Started | 631.0 / 656.3 → 345.5 / 371.6 | 178.0 / 199.9 → 161.9 / 182.5 | 78.7 / 88.1 → 70.7 / 79.2 | 4.8 / 5.4 → 2.4 / 2.8 |
| Performance | 1898.7 / 2113.2 → 1568.9 / 1755.6 | 344.8 / 372.0 → 320.9 / 336.5 | 178.9 / 192.7 → 158.5 / 169.9 | 6.3 / 7.9 → 3.1 / 3.8 |
| Tables | 1451.9 / 1500.2 → 936.8 / 979.7 | 385.5 / 405.8 → 364.9 / 383.3 | 189.9 / 202.5 → 175.0 / 187.7 | 6.2 / 7.1 → 3.1 / 3.5 |
| Math | 964.1 / 1074.4 → 602.8 / 678.2 | 318.6 / 352.7 → 304.6 / 337.3 | 139.6 / 154.9 → 129.9 / 146.8 | 5.1 / 5.8 → 2.6 / 2.9 |
| Math with grid tables disabled | 957.2 / 1078.4 → 599.8 / 674.3 | 314.9 / 353.3 → 301.0 / 342.0 | 138.4 / 154.8 → 129.7 / 150.6 | 5.2 / 6.0 → 2.6 / 3.0 |

The eight previous Pandoc fixtures and all four fixtures for this port
reached timing. The latter four failed preflight before the port. A dash
marks a fixture with fewer than two blank lines, which leaves the edit
benchmark without an edit location.

  | Workload                                         | Full parse                | Line-start edit           | Typing edit               | Whole-file replacement |
  | ---                                              | ---:                      | ---:                      | ---:                      | ---:                   |
  | 0123, caption before a multiline table           |   19.1 / 21.6 → 8.4 / 9.6 | 22.6 / 23.7 → 12.3 / 13.6 | 20.9 / 23.1 → 10.1 / 11.2 |  4.0 / 4.3 → 1.7 / 1.8 |
  | 0124, caption after a multiline table            |   11.6 / 13.2 → 7.6 / 8.7 | 18.2 / 20.3 → 12.2 / 13.8 |     6.6 / 7.4 → 4.3 / 4.9 |  3.8 / 4.3 → 1.5 / 1.8 |
  | 0541, simple table in a blockquote               |     6.3 / 7.2 → 3.9 / 4.6 |                         — |                         — |                      — |
  | 0199, nested native divs                         | 11.1 / 11.5 → 12.7 / 13.1 | 14.2 / 15.8 → 16.1 / 18.2 | 13.4 / 14.9 → 15.3 / 17.3 |  3.9 / 4.2 → 1.7 / 1.9 |
  | 0481, comment trailing prose in a fenced div     |     7.2 / 7.5 → 6.2 / 6.4 |                         — |                         — |                      — |
  | 0495, unclosed div in a list item                | 12.0 / 12.4 → 10.7 / 11.1 |                         — |                         — |                      — |
  | 0610, quoted div stops before the next list item | 12.8 / 13.3 → 11.3 / 12.0 |                         — |                         — |                      — |
  | 0611, comment trailing prose in a quoted item    | 11.7 / 12.3 → 10.6 / 11.0 |                         — |                         — |                      — |
  | 0098, line blocks                                |     5.0 / 5.1 → 2.3 / 2.5 |                         — |                         — |                      — |
  | 0130, title block                                |   21.3 / 21.8 → 7.5 / 8.2 | 25.0 / 29.7 → 12.4 / 13.6 |     1.3 / 1.5 → 1.2 / 1.5 |  4.2 / 4.7 → 1.8 / 2.1 |
  | 0141, raw TeX commands                           |   12.0 / 12.6 → 4.2 / 4.6 |   12.8 / 14.6 → 7.4 / 8.4 |     0.8 / 0.9 → 0.9 / 1.0 |  3.9 / 4.4 → 1.8 / 2.0 |
  | 0095, LaTeX environment                          |    8.7 / 11.4 → 4.2 / 5.6 |   13.1 / 14.8 → 8.1 / 9.1 |     1.3 / 1.4 → 1.2 / 1.4 |  3.9 / 4.3 → 1.8 / 2.0 |

Across the nine shared document workloads, the planner's full-parse
medians went from 53–82% of the incumbent's to 55–83%. Line-start edit
medians went from 63–98% to 64–100%, typing medians from 60–99% to 62–100%,
and whole-file replacement medians from 40–72% to 42–77%. The existing CST
or diagnostic mismatch excluded `large_authoring.qmd` in both runs.

A separate run with `line-blocks`, `pandoc-title-block`, and `raw-tex`
disabled in the resolved Quarto config passed source, CST, and diagnostic
preflight for all four fixtures added at this checkpoint.

### Display and fenced math checkpoint

Both release builds ran on logical CPU 4 of the Intel Core Ultra 7 155U
with Rust 1.98.1. The comparison used baseline revision `81e4f00e` and
the same documents and resolved options as the previous checkpoint.
Each cell gives the median and p95 in microseconds from the second run,
with the incumbent on the left and the planner on the right.

  | Workload                       | Full parse                          | Line-start edit                   | Typing edit                   | Whole-file replacement    |
  | ---                            | ---:                                | ---:                              | ---:                          | ---:                      |
  | Project README                 |       617.5 / 663.4 → 371.8 / 411.2 |     318.2 / 342.3 → 267.4 / 285.5 |         7.6 / 8.4 → 7.4 / 8.1 |     6.4 / 7.3 → 3.8 / 4.2 |
  | Pandoc manual                  | 14006.9 / 14620.7 → 8170.2 / 8712.9 | 3506.2 / 3810.0 → 3274.8 / 3737.8 | 120.5 / 137.3 → 120.4 / 136.5 | 31.9 / 38.3 → 25.3 / 31.6 |
  | Parser README                  |           47.0 / 51.1 → 26.0 / 28.1 |         40.4 / 48.1 → 26.3 / 30.8 |     24.5 / 28.2 → 15.1 / 17.5 |     4.4 / 5.1 → 2.0 / 2.3 |
  | Integrations                   |       499.0 / 525.8 → 301.6 / 328.8 |     242.1 / 276.6 → 205.0 / 236.2 |  110.2 / 126.4 → 89.7 / 108.7 |    8.8 / 10.0 → 4.4 / 5.3 |
  | Getting Started                |       796.4 / 867.6 → 454.6 / 497.1 |     252.0 / 282.1 → 226.7 / 249.5 |  111.4 / 128.6 → 99.2 / 115.7 |     7.4 / 8.4 → 3.7 / 4.4 |
  | Performance                    |   2746.7 / 3038.7 → 2245.9 / 2500.4 |     503.2 / 579.1 → 460.0 / 537.5 | 261.3 / 301.0 → 228.6 / 269.0 |   10.9 / 12.7 → 5.7 / 7.2 |
  | Tables                         |   2005.1 / 2308.7 → 1447.0 / 1669.1 |     560.6 / 615.6 → 527.0 / 587.9 | 275.0 / 318.0 → 252.9 / 285.8 |   10.5 / 12.5 → 5.4 / 6.4 |
  | Math                           |    1485.9 / 1678.0 → 934.5 / 1059.7 |     486.2 / 560.8 → 458.6 / 530.7 | 216.2 / 250.2 → 200.3 / 235.2 |    8.8 / 10.4 → 4.9 / 5.9 |
  | Math with grid tables disabled |    1555.2 / 1755.5 → 968.5 / 1115.5 |     482.2 / 580.5 → 450.2 / 537.3 | 213.8 / 253.9 → 194.8 / 231.7 |    9.0 / 10.5 → 5.1 / 6.0 |

All 12 previously timed Pandoc fixtures still reached timing. Four new
display-math fixtures reached timing under Quarto defaults, as did the
quoted-list fence fixture under CommonMark with `tex-math-gfm` enabled.
The baseline planner declined all five math fixtures. A dash marks a
fixture with fewer than two blank lines for the edit sequence.

  | Workload                     | Full parse                | Line-start edit           | Typing edit               | Whole-file replacement |
  | ---                          | ---:                      | ---:                      | ---:                      | ---:                   |
  | 0123                         | 26.8 / 28.7 → 11.6 / 13.4 | 38.4 / 45.1 → 19.6 / 23.6 | 35.2 / 39.4 → 16.4 / 18.4 |  7.8 / 9.2 → 3.2 / 3.7 |
  | 0124                         | 17.4 / 18.4 → 11.3 / 12.7 | 26.5 / 30.0 → 16.8 / 19.0 |   10.0 / 10.9 → 6.3 / 7.0 |  5.8 / 6.3 → 2.4 / 2.7 |
  | 0541                         |     9.0 / 9.7 → 5.5 / 6.1 |                         — |                         — |                      — |
  | 0199                         | 17.2 / 17.9 → 19.7 / 21.6 | 24.0 / 26.0 → 26.9 / 29.2 | 22.7 / 23.8 → 25.7 / 27.3 |  6.7 / 7.2 → 3.1 / 3.5 |
  | 0481                         | 12.2 / 14.7 → 10.7 / 13.3 |                         — |                         — |                      — |
  | 0495                         | 17.5 / 19.9 → 15.9 / 18.1 |                         — |                         — |                      — |
  | 0610                         | 18.4 / 22.8 → 17.0 / 19.2 |                         — |                         — |                      — |
  | 0611                         | 17.3 / 18.5 → 15.9 / 17.2 |                         — |                         — |                      — |
  | 0098                         |     7.2 / 7.7 → 3.4 / 3.8 |                         — |                         — |                      — |
  | 0130                         | 28.9 / 31.8 → 10.5 / 11.9 | 33.9 / 35.2 → 15.8 / 16.8 |     1.7 / 1.9 → 1.6 / 1.8 |  5.9 / 6.3 → 2.6 / 2.8 |
  | 0141                         |   19.4 / 20.8 → 6.8 / 7.5 | 20.7 / 24.4 → 11.2 / 12.6 |     1.3 / 1.6 → 1.4 / 1.6 |  6.3 / 7.4 → 3.0 / 3.4 |
  | 0095                         |   13.4 / 15.6 → 6.3 / 7.9 | 19.5 / 21.8 → 11.8 / 12.6 |     1.9 / 2.1 → 1.9 / 2.1 |  5.9 / 6.5 → 2.8 / 3.1 |
  | 0047                         | 44.5 / 53.3 → 18.6 / 22.6 | 44.7 / 55.4 → 24.5 / 27.6 |     1.7 / 2.1 → 1.8 / 2.1 |  6.6 / 7.7 → 3.2 / 4.0 |
  | 0048                         | 24.1 / 26.9 → 10.4 / 12.1 | 23.8 / 28.7 → 14.3 / 16.4 | 22.4 / 27.7 → 13.0 / 15.6 |  5.7 / 6.5 → 2.5 / 2.9 |
  | 0049                         | 35.3 / 39.5 → 18.4 / 20.5 | 33.0 / 38.2 → 21.4 / 24.9 |     1.4 / 1.6 → 1.4 / 1.6 |  6.0 / 6.8 → 2.8 / 3.2 |
  | 0050                         |   10.0 / 10.6 → 5.2 / 5.7 |                         — |                         — |                      — |
  | Fenced math in a quoted list |     4.7 / 5.3 → 4.1 / 4.6 |                         — |                         — |                      — |

Across the nine shared document workloads in the second run, planner
full-parse medians went from 54–82% of the incumbent's to 55–82%.
Line-start edits went from 63–94% to 65–94%, typing edits from 61–100%
to 62–100%, and whole-file replacement from 42–78% to 45–79%.
Absolute timings varied between runs. On `tables.qmd`, the planner's
full-parse median rose from 64–68% of the incumbent's to 71–72% across
both runs. The two `math.qmd` configurations stayed within about one
percentage point of baseline. `large_authoring.qmd` failed CST or
diagnostic preflight in both builds.

After the math boundary fixes from review, all 26 timed workloads still
passed preflight. The existing mismatch for `large_authoring.qmd` remained.
Across the nine shared documents, planner medians were 55–85% of the
incumbent's for full parses, 65–95% for line-start edits, 61–99% for typing
edits, and 43–76% for whole-file replacement.

After the second review, the same 26 workloads reached timing. Across the
nine shared documents, planner medians were 56–86% of the incumbent's
for full parses, 65–99% for line-start edits, 62–99% for typing edits,
and 45–78% for whole-file replacement. The existing preflight mismatch
for `large_authoring.qmd` remained.

After the third review, the same 26 workloads reached timing. Across the
nine shared documents, planner medians were 56–83% of the incumbent's
for full parses, 66–98% for line-start edits, 63–100% for typing edits,
and 43–73% for whole-file replacement. The existing preflight mismatch
for `large_authoring.qmd` remained.

A separate Quarto scaling check placed 10,000 and 20,000 Setext-like
lines inside quoted display math. The planner's full-parse median and p95
were 9.54 / 10.08 ms and 18.66 / 20.16 ms. The incumbent measured
10.55 / 11.14 ms and 20.63 / 22.31 ms. The two engines passed source,
CST, and diagnostic preflight on both inputs.

### Pandoc, R Markdown, and MultiMarkdown checkpoint

Both release builds ran on logical CPU 4 of the Intel Core Ultra 7 155U
with Rust 1.98.1. The comparison reran the display and fenced math
workloads with the same files and resolved options at baseline `f3e31594`
and with the three flavors enabled. Each cell gives the median and p95
in microseconds, with the incumbent on the left and the planner on the
right. A dash marks a fixture with fewer than two blank lines for the
edit sequence.

| Workload | Full parse | Line-start edit | Typing edit | Whole-file replacement |
| --- | ---: | ---: | ---: | ---: |
| Project README | 487.6 / 514.5 → 291.4 / 311.1 | 239.7 / 272.5 → 205.7 / 230.5 | 5.5 / 6.2 → 5.4 / 6.2 | 4.7 / 5.3 → 2.8 / 3.2 |
| Pandoc manual | 9312.4 / 10256.5 → 5294.2 / 5917.8 | 2088.3 / 2293.2 → 2057.7 / 2276.2 | 84.0 / 94.8 → 85.6 / 95.9 | 9.4 / 12.3 → 7.4 / 8.6 |
| Parser README | 33.3 / 36.6 → 18.6 / 19.5 | 28.8 / 32.2 → 19.0 / 21.2 | 17.5 / 19.4 → 11.0 / 11.9 | 3.1 / 3.4 → 1.4 / 1.6 |
| Integrations | 349.7 / 394.7 → 215.0 / 243.5 | 164.7 / 187.0 → 139.4 / 161.0 | 75.3 / 86.5 → 61.8 / 70.2 | 5.8 / 6.6 → 2.9 / 3.4 |
| Getting Started | 581.2 / 644.0 → 328.6 / 368.8 | 185.2 / 211.0 → 170.6 / 189.2 | 82.0 / 98.3 → 77.1 / 86.3 | 5.1 / 5.8 → 2.7 / 3.0 |
| Performance | 2083.6 / 2135.5 → 1717.2 / 1762.8 | 344.1 / 360.6 → 319.5 / 332.8 | 178.7 / 188.2 → 157.8 / 165.3 | 6.4 / 7.3 → 3.1 / 3.5 |
| Tables | 1345.2 / 1486.0 → 879.5 / 969.3 | 390.8 / 405.3 → 366.4 / 383.3 | 193.3 / 209.2 → 176.0 / 189.7 | 6.4 / 7.2 → 3.2 / 3.5 |
| Math | 974.2 / 1084.6 → 607.8 / 685.3 | 319.9 / 360.4 → 304.2 / 345.7 | 140.8 / 163.5 → 130.4 / 146.3 | 5.4 / 6.2 → 2.7 / 3.2 |
| Math with grid tables disabled | 949.4 / 1060.9 → 600.4 / 674.9 | 316.6 / 360.3 → 304.3 / 342.7 | 139.2 / 161.1 → 131.8 / 148.2 | 5.4 / 6.1 → 2.8 / 3.2 |
| 0123 | 18.6 / 21.1 → 8.2 / 9.3 | 22.4 / 25.4 → 11.7 / 13.1 | 20.7 / 23.4 → 9.9 / 11.2 | 4.2 / 4.9 → 1.8 / 2.0 |
| 0124 | 11.5 / 11.9 → 7.6 / 7.9 | 18.2 / 20.4 → 11.7 / 13.3 | 7.0 / 7.8 → 4.5 / 5.0 | 3.8 / 4.3 → 1.5 / 1.8 |
| 0541 | 6.4 / 7.0 → 3.9 / 4.2 | — | — | — |
| 0199 | 11.3 / 11.6 → 13.1 / 13.6 | 14.8 / 15.1 → 16.5 / 17.7 | 14.0 / 14.3 → 15.7 / 17.0 | 4.1 / 4.2 → 1.7 / 1.8 |
| 0481 | 7.6 / 8.3 → 6.5 / 7.4 | — | — | — |
| 0495 | 11.8 / 14.3 → 11.2 / 13.4 | — | — | — |
| 0610 | 12.6 / 17.1 → 11.9 / 16.6 | — | — | — |
| 0611 | 11.7 / 12.2 → 10.6 / 11.3 | — | — | — |
| 0098 | 4.8 / 5.0 → 2.3 / 2.5 | — | — | — |
| 0130 | 19.0 / 19.3 → 6.9 / 7.2 | 22.5 / 25.6 → 11.1 / 12.0 | 1.2 / 1.3 → 1.2 / 1.3 | 3.8 / 4.3 → 1.7 / 1.9 |
| 0141 | 11.8 / 12.0 → 4.3 / 4.5 | 12.8 / 14.2 → 7.3 / 8.0 | 0.9 / 1.0 → 0.9 / 1.0 | 3.8 / 4.0 → 1.9 / 2.1 |
| 0095 | 8.7 / 9.0 → 4.2 / 4.4 | 13.4 / 14.9 → 8.2 / 9.1 | 1.3 / 1.5 → 1.3 / 1.5 | 3.9 / 4.3 → 1.8 / 2.0 |
| 0047 | 27.6 / 28.3 → 12.2 / 12.9 | 27.8 / 28.3 → 15.8 / 16.4 | 1.1 / 1.2 → 1.1 / 1.2 | 4.1 / 4.3 → 2.0 / 2.2 |
| 0048 | 15.1 / 17.0 → 6.7 / 7.7 | 15.7 / 16.1 → 9.7 / 10.1 | 14.6 / 15.0 → 8.8 / 9.1 | 3.7 / 3.8 → 1.7 / 1.7 |
| 0049 | 20.2 / 23.5 → 11.2 / 12.8 | 23.0 / 27.1 → 15.4 / 18.3 | 0.9 / 1.1 → 0.9 / 1.0 | 4.1 / 4.8 → 1.9 / 2.2 |
| 0050 | 6.8 / 6.9 → 3.6 / 3.8 | — | — | — |
| fenced_math_in_list_blockquote | 3.5 / 4.0 → 2.9 / 3.5 | — | — | — |

All 26 workloads that reached timing at the baseline still reached timing.
Across the nine shared documents, planner full-parse medians stayed at
56–82% of the incumbent's. Line-start edit medians went from 65–100% to
66–99%, typing medians from 62–101% to 63–102%, and whole-file replacement
medians from 42–77% to 45–79%. The existing CST or diagnostic mismatch
excluded `large_authoring.qmd` in both runs.

The following fixtures passed preflight with the newly enabled flavor
defaults. Numbered fixtures come from the Pandoc conformance corpus.
The other fixtures come from the parser golden suite.

| Flavor | Fixture | Full parse | Line-start edit | Typing edit | Whole-file replacement |
| --- | --- | ---: | ---: | ---: | ---: |
| Pandoc | 0098 | 5.2 / 8.6 → 2.5 / 4.3 | — | — | — |
| Pandoc | 0130 | 21.2 / 21.9 → 7.8 / 8.4 | 25.1 / 25.7 → 12.2 / 12.8 | 1.3 / 1.4 → 1.2 / 1.3 | 4.3 / 4.5 → 1.9 / 2.1 |
| Pandoc | 0141 | 12.0 / 16.1 → 4.4 / 5.9 | 12.6 / 14.3 → 7.2 / 8.1 | 0.9 / 1.0 → 1.0 / 1.1 | 3.9 / 4.3 → 1.9 / 2.1 |
| R Markdown | bookdown | 34.6 / 39.2 → 16.9 / 17.7 | 30.7 / 32.4 → 18.2 / 19.5 | 28.7 / 31.1 → 15.8 / 16.7 | 4.1 / 4.2 → 1.8 / 1.9 |
| R Markdown | bookdown_math_labels_host | 35.3 / 40.4 → 20.9 / 23.9 | 35.7 / 39.1 → 22.3 / 24.4 | 1.2 / 1.3 → 1.2 / 1.4 | 5.0 / 5.3 → 2.3 / 2.5 |
| R Markdown | bookdown_math_labels_nested | 19.9 / 23.1 → 11.0 / 12.9 | 16.8 / 17.1 → 12.1 / 12.5 | 15.2 / 15.7 → 10.0 / 10.3 | 4.0 / 4.1 → 1.7 / 1.8 |
| R Markdown | display_math_content_on_fence_line | 27.3 / 30.0 → 13.7 / 15.6 | 29.3 / 30.2 → 17.8 / 18.2 | 1.1 / 1.2 → 1.1 / 1.2 | 4.2 / 4.3 → 1.9 / 2.0 |
| R Markdown | issue_186_list_blockquote_lazy_idempotency | 31.6 / 34.8 → 14.4 / 15.4 | 35.9 / 40.6 → 19.0 / 21.8 | 1.1 / 1.3 → 1.1 / 1.2 | 4.8 / 5.3 → 2.2 / 2.5 |
| R Markdown | issue_195_blockquote_lazy_continuation_shape | 31.7 / 33.7 → 16.2 / 17.7 | — | — | — |
| R Markdown | issue_314_advance_columns_multibyte | 10.2 / 10.5 → 5.6 / 5.9 | 8.6 / 9.8 → 5.4 / 6.2 | 0.8 / 0.9 → 0.8 / 0.9 | 4.2 / 4.8 → 1.9 / 2.2 |
| R Markdown | rmarkdown_math | 34.2 / 40.0 → 22.9 / 27.8 | 37.1 / 41.3 → 28.0 / 31.4 | 33.3 / 37.4 → 23.6 / 27.0 | 4.1 / 4.6 → 1.8 / 2.0 |
| R Markdown | unresolved_reference_intraword_underscore_pandoc | 6.5 / 6.8 → 4.9 / 5.3 | — | — | — |
| MultiMarkdown | mmd_title_block | 3.4 / 3.6 → 1.9 / 2.0 | — | — | — |
| MultiMarkdown | mmd_link_attributes | 7.5 / 8.5 → 4.5 / 5.0 | — | — | — |
| MultiMarkdown | mmd_header_identifiers | 3.4 / 3.5 → 2.0 / 2.2 | — | — | — |
| MultiMarkdown | atx_interrupts_paragraph_multimarkdown | 4.2 / 4.7 → 1.6 / 1.8 | — | — | — |

The formatter fixture `issue_609_chunk_option_expressions_rmarkdown`
passed the original parse comparison and failed parity on the line-start
edit. The edit turns a chunk opener into an inline code span opener.
The planner treats the span's closing backticks as a new fence. The
baseline also failed on that edit with Quarto defaults.

### Inline code and nested fenced div checkpoint

Both release builds ran on logical CPU 4 of the Intel Core Ultra 7 155U
with Rust 1.98.1. The comparison reran the same files and resolved
options at baseline `7f781174` and after the fixes. All 42 previously
timed workloads and both previously excluded workloads passed preflight,
including the chained edits where the document had enough blank lines.

Across the nine previously timed documents, planner full-parse medians
went from 56–83% to 55–83% of the incumbent's. Line-start edit medians
went from 66–97% to 66–98%, typing medians from 62–97% to 64–97%, and
whole-file replacement medians from 44–72% to 45–76%.

Each cell gives the median and p95 in microseconds, with the incumbent
on the left and the planner on the right.

| Workload | Full parse | Line-start edit | Typing edit | Whole-file replacement |
| --- | ---: | ---: | ---: | ---: |
| `large_authoring.qmd` | 1172.6 / 1272.3 → 734.2 / 781.7 | 348.1 / 393.5 → 337.3 / 380.8 | 7.8 / 9.4 → 7.8 / 9.3 | 5.8 / 6.9 → 3.1 / 3.7 |
| `issue_609_chunk_option_expressions_rmarkdown` | 24.8 / 25.6 → 20.8 / 21.7 | 30.3 / 31.4 → 24.4 / 25.3 | 1.1 / 1.2 → 1.1 / 1.2 | 4.9 / 5.2 → 2.5 / 2.6 |

### GFM and Jupyter checkpoint

Both release builds ran on logical CPU 4 of the Intel Core Ultra 7 155U
with Rust 1.98.1. All 44 workloads from the inline code and nested fenced
div checkpoint passed source, CST, and diagnostic parity at baseline
`dde1282b` and with GFM and Jupyter enabled. The nine focused fixtures
also passed with their checked-in parser options. The baseline rejected
both flavors before timing. The comparison checked each chained edit on
fixtures with enough blank lines to run the edit sequence.

Across the ten shared documents, the planner took the following
percentages of the incumbent’s time.

| Operation | Median, baseline → current | p95, baseline → current |
| --- | ---: | ---: |
| Full parse | 55–83% → 57–83% | 56–82% → 54–83% |
| Line-start edit | 65–98% → 67–99% | 61–99% → 65–97% |
| Typing edit | 62–101% → 63–100% | 61–101% → 61–98% |
| Whole-file replacement | 42–75% → 47–80% | 44–87% → 45–78% |

Timings are in microseconds. Each cell shows median and p95 for the
incumbent on the left and the planner on the right. A dash marks
a fixture with fewer than two blank lines for the edit sequence.

| Workload | Full parse | Line-start edit | Typing edit | Whole-file replacement |
| --- | ---: | ---: | ---: | ---: |
| `README.md` | 445.8 / 501.9 → 268.5 / 302.7 | 249.9 / 269.8 → 213.6 / 231.8 | 5.9 / 6.3 → 5.6 / 5.9 | 4.7 / 5.1 → 2.8 / 3.0 |
| `benches/documents/pandoc_manual.md` | 9152.3 / 10016.0 → 5294.0 / 5778.6 | 2079.9 / 2397.2 → 2065.9 / 2304.3 | 84.0 / 98.7 → 84.2 / 96.3 | 9.1 / 18.5 → 7.3 / 14.5 |
| `crates/panache-parser/README.md` | 32.6 / 36.1 → 18.8 / 19.5 | 28.4 / 30.1 → 18.9 / 19.7 | 17.2 / 19.1 → 10.9 / 11.6 | 3.0 / 3.3 → 1.4 / 1.5 |
| `docs/guide/integrations.qmd` | 349.6 / 394.7 → 216.3 / 244.9 | 166.5 / 186.4 → 140.3 / 158.2 | 75.3 / 88.2 → 62.5 / 71.1 | 5.4 / 6.2 → 2.7 / 3.0 |
| `docs/getting-started.qmd` | 565.8 / 639.3 → 320.0 / 364.0 | 178.1 / 196.7 → 161.2 / 181.9 | 79.0 / 88.7 → 70.8 / 79.6 | 4.8 / 5.3 → 2.4 / 2.6 |
| `docs/guide/performance.qmd` | 1854.9 / 2064.5 → 1543.9 / 1707.8 | 316.6 / 356.0 → 293.8 / 332.3 | 163.7 / 186.0 → 145.4 / 166.7 | 5.8 / 6.9 → 2.8 / 3.3 |
| `benches/documents/large_authoring.qmd` | 1118.7 / 1175.0 → 691.5 / 740.5 | 346.8 / 390.4 → 330.2 / 373.6 | 8.0 / 9.1 → 7.8 / 8.9 | 5.7 / 6.6 → 3.0 / 3.5 |
| `benches/documents/tables.qmd` | 1366.1 / 1487.2 → 896.8 / 974.9 | 358.0 / 403.7 → 338.1 / 379.5 | 176.1 / 204.3 → 163.9 / 185.1 | 5.7 / 6.6 → 2.9 / 3.4 |
| `benches/documents/math.qmd` | 961.6 / 1084.9 → 609.5 / 685.5 | 317.7 / 355.2 → 303.6 / 343.7 | 139.9 / 161.6 → 130.3 / 148.3 | 5.2 / 5.9 → 2.6 / 2.9 |
| `benches/documents/math.qmd (grid tables disabled)` | 999.6 / 1075.8 → 627.6 / 675.2 | 317.5 / 357.5 → 300.3 / 335.2 | 142.4 / 159.5 → 128.5 / 148.2 | 5.3 / 6.0 → 2.6 / 3.0 |
| `Quarto 0123` | 18.5 / 20.3 → 8.1 / 9.0 | 22.8 / 25.6 → 11.9 / 13.5 | 20.8 / 23.6 → 9.9 / 11.7 | 4.0 / 4.6 → 1.6 / 1.9 |
| `Quarto 0124` | 11.6 / 13.3 → 7.6 / 8.7 | 18.2 / 21.2 → 11.8 / 14.3 | 6.7 / 7.5 → 4.4 / 5.1 | 3.7 / 4.4 → 1.5 / 1.7 |
| `Quarto 0541` | 6.3 / 6.7 → 3.8 / 4.2 | — | — | — |
| `Quarto 0199` | 11.5 / 12.1 → 13.3 / 13.8 | 14.8 / 16.9 → 16.5 / 18.1 | 14.0 / 16.1 → 15.8 / 17.4 | 3.8 / 4.2 → 1.6 / 1.7 |
| `Quarto 0481` | 7.2 / 7.9 → 6.2 / 6.9 | — | — | — |
| `Quarto 0495` | 11.8 / 12.3 → 11.0 / 11.6 | — | — | — |
| `Quarto 0610` | 12.8 / 13.2 → 12.0 / 12.5 | — | — | — |
| `Quarto 0611` | 11.5 / 11.9 → 10.9 / 11.5 | — | — | — |
| `Quarto 0098` | 4.9 / 5.1 → 2.4 / 2.5 | — | — | — |
| `Quarto 0130` | 19.0 / 19.6 → 7.1 / 7.7 | 22.4 / 23.3 → 11.0 / 11.5 | 1.1 / 1.2 → 1.1 / 1.1 | 3.9 / 4.1 → 1.7 / 1.8 |
| `Quarto 0141` | 12.3 / 12.6 → 4.6 / 4.8 | 12.9 / 13.1 → 7.4 / 7.7 | 0.8 / 0.9 → 0.9 / 1.0 | 3.9 / 4.1 → 1.8 / 2.0 |
| `Quarto 0095` | 8.8 / 9.0 → 4.2 / 4.5 | 13.3 / 14.9 → 8.3 / 9.3 | 1.3 / 1.4 → 1.3 / 1.4 | 4.0 / 4.5 → 1.8 / 2.1 |
| `Quarto 0047` | 31.5 / 32.7 → 13.9 / 14.6 | 28.3 / 31.9 → 16.0 / 18.4 | 1.1 / 1.3 → 1.1 / 1.3 | 4.1 / 4.6 → 2.0 / 2.4 |
| `Quarto 0048` | 15.3 / 16.4 → 6.8 / 7.3 | 15.7 / 17.7 → 9.6 / 10.7 | 14.6 / 15.9 → 8.6 / 9.4 | 3.6 / 3.9 → 1.5 / 1.6 |
| `Quarto 0049` | 20.5 / 24.1 → 11.4 / 13.7 | 22.8 / 24.1 → 15.5 / 16.4 | 0.9 / 0.9 → 0.9 / 1.0 | 4.0 / 4.2 → 1.8 / 2.0 |
| `Quarto 0050` | 7.0 / 8.0 → 3.9 / 4.3 | — | — | — |
| `fenced_math_in_list_blockquote` | 3.6 / 3.9 → 3.1 / 3.4 | — | — | — |
| `Pandoc 0098` | 5.4 / 5.8 → 2.4 / 2.8 | — | — | — |
| `Pandoc 0130` | 20.9 / 21.6 → 7.7 / 8.5 | 22.5 / 25.5 → 11.0 / 12.6 | 1.1 / 1.3 → 1.1 / 1.2 | 3.9 / 4.5 → 1.7 / 2.0 |
| `Pandoc 0141` | 12.1 / 12.4 → 4.5 / 4.7 | 12.7 / 13.6 → 7.3 / 8.1 | 0.8 / 0.9 → 0.9 / 1.0 | 4.0 / 4.4 → 1.9 / 2.0 |
| `bookdown` | 35.0 / 38.7 → 16.8 / 18.8 | 30.7 / 34.7 → 18.0 / 20.4 | 28.6 / 32.3 → 15.4 / 17.4 | 3.9 / 4.4 → 1.7 / 2.0 |
| `bookdown_math_labels_host` | 39.0 / 41.7 → 23.1 / 24.9 | 35.9 / 40.8 → 22.7 / 25.4 | 1.2 / 1.4 → 1.1 / 1.3 | 4.9 / 5.5 → 2.3 / 2.5 |
| `bookdown_math_labels_nested` | 20.1 / 22.7 → 11.3 / 13.9 | 16.6 / 18.4 → 12.1 / 12.8 | 15.1 / 16.5 → 9.8 / 10.4 | 3.9 / 4.2 → 1.7 / 1.9 |
| `display_math_content_on_fence_line` | 27.8 / 31.4 → 13.7 / 15.4 | 29.3 / 32.8 → 17.7 / 19.5 | 1.0 / 1.1 → 1.0 / 1.1 | 4.1 / 4.6 → 1.9 / 2.1 |
| `issue_186_list_blockquote_lazy_idempotency` | 32.1 / 36.2 → 15.2 / 17.4 | 35.5 / 36.4 → 19.3 / 20.7 | 1.1 / 1.2 → 1.0 / 1.1 | 4.6 / 4.9 → 2.1 / 2.3 |
| `issue_195_blockquote_lazy_continuation_shape` | 29.4 / 31.7 → 15.4 / 16.7 | — | — | — |
| `issue_314_advance_columns_multibyte` | 9.3 / 9.6 → 5.3 / 5.5 | 8.6 / 10.6 → 5.6 / 6.3 | 0.8 / 0.9 → 0.7 / 0.8 | 4.1 / 5.0 → 1.9 / 2.1 |
| `rmarkdown_math` | 34.4 / 38.1 → 22.6 / 25.6 | 38.0 / 44.4 → 28.3 / 32.2 | 34.2 / 39.2 → 24.1 / 27.4 | 4.1 / 4.7 → 1.8 / 2.1 |
| `unresolved_reference_intraword_underscore_pandoc` | 7.3 / 7.5 → 5.3 / 5.7 | — | — | — |
| `issue_609_chunk_option_expressions_rmarkdown` | 25.6 / 26.9 → 21.1 / 22.0 | 30.5 / 31.5 → 24.5 / 25.5 | 1.1 / 1.1 → 1.0 / 1.1 | 4.8 / 5.1 → 2.4 / 2.6 |
| `mmd_title_block` | 3.4 / 3.5 → 1.8 / 1.9 | — | — | — |
| `mmd_link_attributes` | 7.4 / 8.4 → 4.4 / 5.1 | — | — | — |
| `mmd_header_identifiers` | 3.2 / 3.4 → 2.0 / 2.1 | — | — | — |
| `atx_interrupts_paragraph_multimarkdown` | 4.1 / 4.3 → 1.7 / 1.8 | — | — | — |

Focused fixtures from the parser golden suite.

| Workload | Full parse | Line-start edit | Typing edit | Whole-file replacement |
| --- | ---: | ---: | ---: | ---: |
| `gfm_alert_block_boundaries` | 16.8 / 17.8 → 10.3 / 11.0 | 10.1 / 10.8 → 7.7 / 8.4 | 8.0 / 8.4 → 5.8 / 6.1 | 3.9 / 4.2 → 2.0 / 2.1 |
| `gfm_task_block_boundaries` | 22.8 / 23.9 → 12.5 / 13.9 | 7.1 / 7.7 → 5.6 / 6.0 | 1.8 / 1.9 → 1.6 / 1.8 | 4.5 / 4.9 → 2.1 / 2.3 |
| `html_block_div_footnote_body_gfm` | 7.7 / 8.1 → 5.8 / 6.1 | — | — | — |
| `jupyter_markdown` | 39.6 / 44.2 → 28.1 / 29.5 | 42.0 / 44.4 → 33.0 / 35.4 | 2.2 / 2.5 → 2.1 / 2.4 | 5.2 / 5.7 → 3.0 / 3.4 |
| `jupyter_math_block_precedence` | 38.7 / 41.0 → 29.5 / 32.2 | 30.6 / 31.8 → 25.7 / 26.6 | 1.9 / 2.0 → 1.8 / 1.9 | 5.3 / 5.5 → 2.9 / 3.1 |
| `jupyter_math_headings` | 51.9 / 56.4 → 38.9 / 40.7 | 53.3 / 60.7 → 40.6 / 46.5 | 49.5 / 56.2 → 37.1 / 42.1 | 4.4 / 5.1 → 2.4 / 2.8 |
| `jupyter_math_multiline_tables` | 82.9 / 89.5 → 47.9 / 50.8 | 50.8 / 57.7 → 32.7 / 37.0 | 41.6 / 46.6 → 23.5 / 26.6 | 5.2 / 5.9 → 2.8 / 3.2 |
| `jupyter_math_setext` | 31.0 / 33.5 → 23.2 / 25.1 | 31.8 / 33.8 → 26.4 / 27.5 | 28.7 / 31.3 → 23.1 / 23.9 | 4.6 / 4.8 → 2.5 / 2.7 |
| `jupyter_math_setext_blank_before_header` | 6.3 / 6.8 → 3.6 / 4.0 | — | — | — |

### Hugo and mdsvex checkpoint

Both release builds ran on logical CPU 4 of the Intel Core Ultra 7 155U
with Rust 1.98.1. The baseline at `8cbfdce1` and the planner with both
new flavors passed source, CST, and diagnostic parity on all 53 shared
workloads. The baseline rejected all 25 Hugo and mdsvex parser fixtures
before timing. The new run uses the checked-in options for each fixture
and checks chained edits for the 16 fixtures with at least two blank lines.
The planner also passed source, CST, and diagnostic parity on all 32 Hugo
and mdsvex formatter inputs with their project options.

Across the ten shared documents, the planner took the following
percentages of the incumbent’s time.

| Operation | Median, baseline → current | p95, baseline → current |
| --- | ---: | ---: |
| Full parse | 56–83% → 57–83% | 57–83% → 57–83% |
| Line-start edit | 65–99% → 67–98% | 66–98% → 68–99% |
| Typing edit | 63–101% → 65–100% | 63–98% → 66–104% |
| Whole-file replacement | 45–81% → 45–74% | 47–76% → 49–71% |

Timings are in microseconds. Each cell gives median and p95 for the
incumbent on the left and the planner on the right. A dash marks
a fixture with fewer than two blank lines for the edit sequence.

| Workload | Full parse | Line-start edit | Typing edit | Whole-file replacement |
| --- | ---: | ---: | ---: | ---: |
| `README.md` | 481.7 / 511.2 → 282.6 / 314.5 | 233.8 / 264.2 → 200.1 / 229.5 | 5.4 / 6.2 → 5.3 / 6.1 | 4.5 / 5.1 → 2.7 / 3.1 |
| `benches/documents/pandoc_manual.md` | 8978.8 / 10125.9 → 5214.2 / 5797.2 | 2291.9 / 2513.2 → 2242.0 / 2401.3 | 92.4 / 101.0 → 92.5 / 105.0 | 12.0 / 25.9 → 8.9 / 18.3 |
| `crates/panache-parser/README.md` | 32.9 / 37.1 → 18.7 / 21.2 | 31.4 / 32.5 → 21.1 / 22.0 | 18.9 / 19.5 → 12.3 / 12.8 | 3.3 / 3.5 → 1.5 / 1.7 |
| `docs/guide/integrations.qmd` | 353.9 / 394.4 → 219.7 / 247.6 | 163.8 / 175.0 → 138.8 / 150.5 | 74.3 / 80.5 → 61.9 / 67.1 | 5.5 / 5.8 → 2.8 / 3.0 |
| `docs/getting-started.qmd` | 572.9 / 603.4 → 328.0 / 353.3 | 175.5 / 191.9 → 159.9 / 168.7 | 78.7 / 84.2 → 70.7 / 75.8 | 5.0 / 5.2 → 2.6 / 2.9 |
| `docs/guide/performance.qmd` | 1832.5 / 2046.8 → 1515.5 / 1698.8 | 308.7 / 348.0 → 289.8 / 325.6 | 159.9 / 180.1 → 144.4 / 167.1 | 5.9 / 6.7 → 3.0 / 3.4 |
| `benches/documents/large_authoring.qmd` | 1125.0 / 1163.2 → 694.1 / 735.4 | 340.0 / 376.5 → 323.2 / 373.9 | 7.9 / 8.8 → 7.8 / 8.8 | 5.7 / 6.5 → 3.0 / 3.4 |
| `benches/documents/tables.qmd` | 1323.8 / 1497.5 → 877.2 / 1009.1 | 396.1 / 432.4 → 376.3 / 399.0 | 194.3 / 215.5 → 179.0 / 197.6 | 6.5 / 7.9 → 3.4 / 4.0 |
| `benches/documents/math.qmd` | 1069.0 / 1127.5 → 664.6 / 700.8 | 319.5 / 359.4 → 306.3 / 343.0 | 140.1 / 159.7 → 134.7 / 151.3 | 5.5 / 6.2 → 2.8 / 3.2 |
| `benches/documents/math.qmd (grid tables disabled)` | 942.2 / 977.0 → 592.5 / 627.9 | 316.9 / 356.5 → 303.7 / 341.7 | 139.5 / 160.9 → 131.9 / 151.3 | 5.5 / 6.2 → 2.8 / 3.3 |
| `Quarto 0123` | 18.4 / 19.0 → 8.2 / 8.7 | 22.7 / 23.6 → 11.8 / 12.6 | 21.0 / 22.2 → 10.0 / 11.2 | 4.2 / 4.4 → 1.8 / 1.9 |
| `Quarto 0124` | 11.6 / 11.9 → 7.6 / 7.9 | 18.2 / 18.6 → 11.8 / 12.6 | 6.7 / 6.9 → 4.4 / 4.5 | 3.9 / 4.0 → 1.6 / 1.7 |
| `Quarto 0541` | 6.1 / 6.6 → 3.8 / 4.2 | — | — | — |
| `Quarto 0199` | 11.4 / 12.1 → 13.0 / 14.0 | 14.4 / 14.8 → 16.1 / 17.7 | 13.6 / 13.9 → 15.5 / 16.1 | 4.0 / 4.1 → 1.8 / 1.9 |
| `Quarto 0481` | 7.3 / 7.5 → 6.3 / 6.5 | — | — | — |
| `Quarto 0495` | 11.5 / 12.2 → 11.0 / 11.4 | — | — | — |
| `Quarto 0610` | 12.5 / 12.9 → 11.8 / 12.4 | — | — | — |
| `Quarto 0611` | 11.4 / 13.1 → 10.7 / 11.9 | — | — | — |
| `Quarto 0098` | 5.2 / 5.4 → 2.5 / 2.7 | — | — | — |
| `Quarto 0130` | 19.0 / 19.4 → 7.2 / 7.7 | 22.6 / 23.6 → 11.0 / 11.5 | 1.2 / 1.2 → 1.1 / 1.2 | 3.9 / 4.1 → 1.7 / 1.8 |
| `Quarto 0141` | 12.3 / 12.6 → 4.5 / 4.7 | 13.0 / 13.1 → 7.2 / 7.5 | 0.9 / 0.9 → 0.9 / 1.0 | 3.9 / 4.1 → 1.9 / 2.0 |
| `Quarto 0095` | 9.1 / 9.3 → 4.3 / 4.5 | 13.1 / 13.3 → 8.2 / 8.5 | 1.3 / 1.3 → 1.3 / 1.4 | 4.0 / 4.1 → 1.9 / 2.0 |
| `Quarto 0047` | 28.6 / 29.3 → 12.5 / 13.2 | 28.2 / 28.6 → 15.8 / 16.4 | 1.0 / 1.1 → 1.1 / 1.2 | 4.3 / 4.5 → 2.0 / 2.2 |
| `Quarto 0048` | 15.6 / 16.0 → 6.9 / 7.2 | 15.8 / 17.0 → 9.8 / 10.5 | 14.5 / 15.7 → 8.8 / 9.5 | 3.8 / 4.1 → 1.7 / 1.8 |
| `Quarto 0049` | 20.3 / 20.8 → 11.3 / 11.9 | 22.5 / 23.1 → 15.4 / 15.9 | 0.9 / 0.9 → 0.9 / 0.9 | 4.1 / 4.2 → 2.0 / 2.1 |
| `Quarto 0050` | 6.9 / 7.5 → 3.8 / 4.2 | — | — | — |
| `fenced_math_in_list_blockquote` | 3.5 / 3.9 → 3.0 / 3.3 | — | — | — |
| `Pandoc 0098` | 5.1 / 5.5 → 2.5 / 2.7 | — | — | — |
| `Pandoc 0130` | 19.4 / 20.3 → 7.1 / 7.6 | 23.0 / 23.7 → 11.3 / 11.8 | 1.2 / 1.2 → 1.2 / 1.2 | 4.0 / 4.2 → 1.8 / 1.9 |
| `Pandoc 0141` | 12.3 / 12.6 → 4.5 / 4.7 | 13.0 / 13.3 → 7.4 / 7.7 | 0.8 / 0.9 → 0.8 / 1.0 | 3.9 / 4.1 → 1.9 / 2.1 |
| `bookdown` | 34.9 / 41.4 → 17.1 / 20.1 | 30.7 / 34.8 → 18.0 / 19.6 | 28.7 / 31.4 → 15.5 / 16.6 | 3.9 / 4.3 → 1.8 / 1.9 |
| `bookdown_math_labels_host` | 35.9 / 37.1 → 21.2 / 22.0 | 36.0 / 40.6 → 22.5 / 25.3 | 1.2 / 1.3 → 1.1 / 1.3 | 5.1 / 5.4 → 2.4 / 2.5 |
| `bookdown_math_labels_nested` | 20.0 / 20.5 → 11.3 / 11.9 | 16.5 / 16.9 → 12.1 / 12.8 | 15.0 / 15.5 → 9.9 / 10.3 | 4.1 / 4.2 → 1.8 / 1.9 |
| `display_math_content_on_fence_line` | 27.5 / 28.3 → 13.8 / 14.5 | 29.5 / 30.3 → 17.8 / 18.3 | 1.0 / 1.1 → 1.1 / 1.1 | 4.2 / 4.4 → 2.0 / 2.2 |
| `issue_186_list_blockquote_lazy_idempotency` | 31.9 / 32.9 → 15.0 / 15.7 | 35.9 / 39.4 → 19.2 / 22.4 | 1.2 / 1.3 → 1.0 / 1.2 | 4.7 / 4.9 → 2.3 / 2.4 |
| `issue_195_blockquote_lazy_continuation_shape` | 29.7 / 32.5 → 15.3 / 16.2 | — | — | — |
| `issue_314_advance_columns_multibyte` | 9.3 / 10.5 → 5.5 / 5.8 | 8.8 / 9.4 → 5.6 / 6.0 | 0.8 / 0.8 → 0.7 / 0.8 | 4.3 / 4.6 → 2.0 / 2.2 |
| `rmarkdown_math` | 34.4 / 36.3 → 22.6 / 23.7 | 37.3 / 44.6 → 28.2 / 34.4 | 33.8 / 39.8 → 24.1 / 30.4 | 4.2 / 4.8 → 1.9 / 2.1 |
| `unresolved_reference_intraword_underscore_pandoc` | 6.6 / 6.8 → 4.8 / 5.0 | — | — | — |
| `issue_609_chunk_option_expressions_rmarkdown` | 22.1 / 22.7 → 19.0 / 19.6 | 26.9 / 27.8 → 22.1 / 22.8 | 0.9 / 1.0 → 1.0 / 1.1 | 4.3 / 4.6 → 2.2 / 2.4 |
| `mmd_title_block` | 3.4 / 3.5 → 1.9 / 2.0 | — | — | — |
| `mmd_link_attributes` | 7.5 / 7.9 → 4.6 / 4.9 | — | — | — |
| `mmd_header_identifiers` | 3.2 / 3.5 → 2.0 / 2.1 | — | — | — |
| `atx_interrupts_paragraph_multimarkdown` | 4.2 / 4.3 → 1.7 / 1.9 | — | — | — |
| `gfm_alert_block_boundaries` | 17.5 / 22.3 → 10.7 / 14.2 | 9.9 / 10.4 → 7.8 / 8.3 | 7.8 / 8.1 → 5.9 / 6.1 | 4.1 / 4.3 → 2.1 / 2.3 |
| `gfm_task_block_boundaries` | 20.9 / 21.8 → 11.5 / 12.4 | 6.5 / 7.0 → 5.2 / 5.6 | 1.6 / 1.8 → 1.5 / 1.6 | 4.2 / 4.4 → 2.0 / 2.1 |
| `html_block_div_footnote_body_gfm` | 7.0 / 7.3 → 5.2 / 5.5 | — | — | — |
| `jupyter_markdown` | 40.8 / 44.4 → 28.9 / 30.2 | 38.0 / 41.7 → 29.5 / 32.8 | 1.9 / 2.0 → 1.9 / 2.0 | 5.0 / 5.4 → 2.9 / 3.0 |
| `jupyter_math_block_precedence` | 37.5 / 40.7 → 27.8 / 30.8 | 31.2 / 32.2 → 25.7 / 26.5 | 1.9 / 2.0 → 1.8 / 1.9 | 5.5 / 5.7 → 3.0 / 3.1 |
| `jupyter_math_headings` | 52.9 / 56.8 → 39.2 / 43.2 | 54.1 / 59.0 → 40.7 / 46.3 | 50.7 / 56.4 → 37.0 / 43.4 | 4.6 / 4.9 → 2.5 / 2.7 |
| `jupyter_math_multiline_tables` | 74.6 / 80.6 → 43.4 / 48.0 | 49.3 / 52.5 → 31.5 / 32.8 | 40.7 / 44.9 → 22.8 / 23.6 | 5.3 / 5.6 → 2.9 / 3.1 |
| `jupyter_math_setext` | 29.5 / 30.9 → 21.8 / 22.9 | 28.7 / 33.1 → 23.9 / 24.8 | 26.2 / 28.2 → 20.8 / 21.4 | 4.4 / 4.6 → 2.4 / 2.5 |
| `jupyter_math_setext_blank_before_header` | 5.8 / 6.1 → 3.4 / 3.7 | — | — | — |

Hugo and mdsvex parser fixtures.

| Workload | Full parse | Line-start edit | Typing edit | Whole-file replacement |
| --- | ---: | ---: | ---: | ---: |
| `html_raw_attributes_mdsvex` | 16.2 / 16.7 → 11.9 / 12.5 | 18.3 / 18.7 → 14.1 / 14.5 | 1.8 / 2.0 → 1.8 / 1.9 | 4.8 / 5.0 → 2.5 / 2.7 |
| `hugo` | 240.3 / 257.7 → 159.6 / 177.1 | 221.7 / 248.3 → 144.5 / 162.2 | 4.6 / 5.5 → 4.2 / 4.9 | 7.1 / 8.2 → 4.1 / 4.7 |
| `hugo_adjacent_quoted_shortcodes` | 8.6 / 10.0 → 5.5 / 6.2 | — | — | — |
| `hugo_bare_uri_shortcodes` | 14.6 / 16.1 → 8.4 / 9.1 | 18.7 / 21.1 → 11.9 / 13.1 | 1.6 / 1.8 → 1.6 / 1.7 | 4.7 / 5.2 → 2.6 / 2.9 |
| `hugo_definition_continuation_multiline` | 35.6 / 40.7 → 22.5 / 25.7 | 39.4 / 44.4 → 26.1 / 29.4 | 36.9 / 41.9 → 23.3 / 26.9 | 5.3 / 5.9 → 2.6 / 3.0 |
| `hugo_definition_html_comments` | 10.6 / 11.3 → 7.5 / 8.1 | 14.3 / 15.3 → 10.3 / 11.0 | 1.6 / 1.8 → 1.7 / 1.9 | 5.0 / 5.4 → 2.8 / 3.1 |
| `hugo_definition_marker_multiline` | 35.4 / 38.4 → 21.4 / 23.2 | 38.0 / 41.0 → 24.5 / 25.8 | 35.6 / 37.6 → 22.1 / 23.5 | 5.4 / 6.0 → 2.7 / 3.0 |
| `hugo_definition_shortcode` | 29.1 / 32.9 → 17.2 / 19.1 | 32.3 / 37.4 → 20.3 / 23.2 | 29.8 / 33.4 → 18.0 / 20.5 | 4.7 / 5.3 → 2.4 / 2.8 |
| `hugo_definition_table` | 27.5 / 30.8 → 13.2 / 15.4 | 24.3 / 28.1 → 15.1 / 18.0 | 24.3 / 27.6 → 14.7 / 16.3 | 4.3 / 4.8 → 2.3 / 2.6 |
| `hugo_incomplete_heading` | 4.1 / 4.5 → 3.0 / 3.3 | — | — | — |
| `hugo_incomplete_heading_nested` | 6.8 / 7.3 → 5.8 / 6.3 | — | — | — |
| `hugo_initial_inline_shortcode` | 38.3 / 45.3 → 24.2 / 26.2 | 37.0 / 39.6 → 23.6 / 25.3 | 36.9 / 40.8 → 23.4 / 25.7 | 5.0 / 5.4 → 2.7 / 2.8 |
| `hugo_leading_definition_shortcode` | 27.1 / 29.6 → 17.1 / 19.0 | 28.2 / 31.9 → 19.9 / 22.9 | 26.1 / 29.7 → 17.5 / 20.2 | 4.9 / 5.6 → 2.5 / 2.8 |
| `hugo_link_labels` | 48.8 / 54.8 → 33.8 / 36.3 | 52.2 / 59.1 → 38.3 / 44.6 | 1.9 / 2.2 → 2.0 / 2.3 | 5.4 / 6.1 → 2.9 / 3.3 |
| `hugo_multiline_shortcode_destinations` | 21.3 / 27.1 → 15.5 / 20.0 | — | — | — |
| `hugo_paired_setext_body` | 31.0 / 34.8 → 22.2 / 24.9 | 29.4 / 30.7 → 22.5 / 24.0 | 2.3 / 2.5 → 2.2 / 2.4 | 5.7 / 6.0 → 3.2 / 3.4 |
| `hugo_quoted_heading_shortcode` | 9.2 / 9.7 → 6.0 / 6.6 | — | — | — |
| `hugo_quoted_list_shortcode_whitespace` | 6.6 / 7.0 → 4.6 / 5.0 | — | — | — |
| `hugo_setext_multiline` | 28.1 / 32.1 → 19.4 / 22.2 | 31.4 / 35.8 → 21.0 / 23.7 | 29.1 / 33.0 → 18.8 / 21.1 | 5.0 / 5.6 → 2.5 / 2.8 |
| `hugo_strikeout_multiline` | 19.0 / 22.1 → 13.0 / 15.1 | — | — | — |
| `hugo_strikeout_shortcode_delimiters` | 19.6 / 20.8 → 11.5 / 13.2 | 24.4 / 28.1 → 16.1 / 20.0 | 1.6 / 1.9 → 1.7 / 1.9 | 4.9 / 5.6 → 2.6 / 3.0 |
| `hugo_task_heading_shortcode` | 5.6 / 6.0 → 5.0 / 5.4 | — | — | — |
| `hugo_task_prose_preserve` | 6.0 / 6.5 → 5.3 / 6.0 | — | — | — |
| `svelte_block` | 15.6 / 17.4 → 9.0 / 10.1 | 11.0 / 12.2 → 8.5 / 9.4 | 1.5 / 1.7 → 1.6 / 1.8 | 4.0 / 4.3 → 2.2 / 2.4 |
| `svelte_template` | 50.1 / 56.0 → 34.4 / 38.7 | 60.5 / 64.5 → 41.8 / 45.7 | 3.0 / 3.1 → 3.1 / 3.2 | 4.9 / 5.2 → 2.7 / 2.9 |

All 25 Hugo and mdsvex parser fixtures reached timing.

### MyST checkpoint

Both release builds ran on logical CPU 4 of the AMD Ryzen 9 7900 with
Rust 1.98.1. The comparison reran the 78 workloads from the Hugo and
mdsvex checkpoint with the same documents and options, using `a087a213` as
the baseline. Both builds passed source, CST, and diagnostic parity on
those workloads. The baseline rejected all 23 MyST parser fixtures and
16 MyST formatter inputs before timing. All reached timing with the MyST
port and passed the same parity checks, including chained edits where
the input had at least two blank lines. The planner also matched the
incumbent on all 73 vendored MyST examples.

The table gives the median across the 78 shared workloads of the
planner's time as a percentage of the incumbent's time. For edits,
the median includes only workloads that ran the edit sequence.

| Operation | Median, baseline → MyST port | p95, baseline → MyST port |
| --- | ---: | ---: |
| Full parse | 68% → 68% | 69% → 69% |
| Line-start edit | 76% → 75% | 77% → 74% |
| Typing edit | 98% → 99% | 97% → 93% |
| Whole-file replacement | 57% → 58% | 58% → 58% |

Each cell gives median and p95 in microseconds, with the incumbent on
the left and the planner on the right. A dash marks a fixture with fewer
than two blank lines for the edit sequence. The table includes the ten
shared documents and both sets of MyST fixtures.

| Workload | Full parse | Line-start edit | Typing edit | Whole-file replacement |
| --- | ---: | ---: | ---: | ---: |
| `README.md` | 397.3 / 417.6 → 245.2 / 260.1 | 230.6 / 243.7 → 198.1 / 209.5 | 4.5 / 5.0 → 4.5 / 5.0 | 3.5 / 4.0 → 2.1 / 2.4 |
| `benches/documents/pandoc_manual.md` | 5090.2 / 5218.4 → 2983.1 / 3105.9 | 1479.1 / 1515.5 → 1449.3 / 1493.4 | 46.7 / 50.9 → 45.9 / 50.0 | 5.0 / 7.3 → 4.0 / 5.4 |
| `crates/panache-parser/README.md` | 17.8 / 18.3 → 10.7 / 11.1 | 16.9 / 17.8 → 12.3 / 12.8 | 9.9 / 10.2 → 7.0 / 7.2 | 1.5 / 1.6 → 0.8 / 0.9 |
| `docs/guide/integrations.qmd` | 163.3 / 173.1 → 104.1 / 115.0 | 95.1 / 100.9 → 84.5 / 89.2 | 44.2 / 48.4 → 38.4 / 41.3 | 2.5 / 2.7 → 1.3 / 1.4 |
| `docs/getting-started.qmd` | 270.3 / 280.3 → 165.0 / 172.4 | 110.3 / 116.6 → 101.2 / 108.5 | 50.2 / 54.7 → 45.8 / 50.3 | 2.4 / 2.5 → 1.3 / 1.4 |
| `docs/guide/performance.qmd` | 1073.8 / 1103.7 → 928.9 / 953.8 | 213.6 / 229.9 → 199.9 / 207.6 | 109.3 / 114.5 → 99.6 / 103.9 | 3.0 / 3.1 → 1.5 / 1.7 |
| `benches/documents/large_authoring.qmd` | 593.4 / 616.5 → 408.1 / 428.5 | 219.4 / 231.7 → 212.5 / 219.7 | 4.4 / 4.6 → 4.4 / 4.6 | 2.7 / 2.8 → 1.6 / 1.7 |
| `benches/documents/tables.qmd` | 690.0 / 716.9 → 527.4 / 559.4 | 235.1 / 261.4 → 229.2 / 240.4 | 115.9 / 132.3 → 110.9 / 122.7 | 2.7 / 2.9 → 1.5 / 1.7 |
| `benches/documents/math.qmd` | 510.8 / 547.6 → 345.5 / 362.2 | 207.4 / 223.4 → 199.4 / 282.2 | 92.1 / 98.9 → 87.4 / 98.7 | 2.6 / 2.8 → 1.4 / 1.6 |
| `benches/documents/math.qmd (grid tables disabled)` | 495.3 / 538.4 → 336.3 / 353.2 | 204.1 / 228.1 → 195.6 / 214.2 | 89.9 / 99.5 → 84.8 / 93.2 | 2.5 / 2.9 → 1.4 / 1.5 |
| `myst_block_break` | 2.2 / 2.3 → 1.1 / 1.2 | 2.3 / 3.2 → 1.9 / 2.7 | 0.4 / 0.5 → 0.4 / 0.4 | 1.6 / 1.7 → 0.9 / 1.0 |
| `myst_comment` | 1.3 / 1.4 → 0.6 / 0.7 | — | — | — |
| `myst_directive_arg_options` | 3.2 / 3.3 → 2.7 / 2.9 | 5.5 / 5.7 → 4.5 / 4.7 | 4.7 / 5.0 → 3.7 / 3.9 | 1.5 / 1.5 → 0.8 / 0.8 |
| `myst_directive_basic` | 2.7 / 2.9 → 1.9 / 2.1 | — | — | — |
| `myst_directive_code_fences` | 27.1 / 28.7 → 15.2 / 17.4 | 15.9 / 22.8 → 12.2 / 17.0 | 0.6 / 0.8 → 0.5 / 0.8 | 1.8 / 2.7 → 1.0 / 1.4 |
| `myst_directive_code_verbatim` | 1.0 / 1.1 → 1.1 / 1.3 | — | — | — |
| `myst_directive_colon_fence` | 1.8 / 1.8 → 1.4 / 1.5 | — | — | — |
| `myst_directive_disabled` | 0.9 / 1.0 → 0.7 / 0.8 | — | — | — |
| `myst_directive_html_closer` | 18.9 / 20.5 → 10.9 / 11.3 | 10.9 / 11.5 → 8.7 / 9.1 | 8.6 / 8.9 → 6.3 / 6.5 | 1.6 / 1.7 → 0.9 / 0.9 |
| `myst_directive_math_verbatim` | 1.1 / 1.3 → 1.2 / 1.4 | — | — | — |
| `myst_directive_nested` | 4.1 / 4.2 → 2.6 / 2.7 | 5.4 / 5.6 → 4.1 / 4.3 | 4.9 / 5.2 → 3.5 / 3.7 | 1.5 / 1.6 → 0.8 / 0.9 |
| `myst_directive_options_no_blank` | 2.1 / 2.2 → 1.6 / 1.8 | — | — | — |
| `myst_directive_outer_closer` | 18.5 / 20.3 → 12.2 / 12.6 | 20.1 / 21.0 → 14.1 / 14.9 | 17.7 / 18.5 → 11.9 / 12.4 | 1.6 / 1.7 → 0.8 / 0.9 |
| `myst_directive_toctree` | 1.5 / 1.7 → 1.8 / 2.0 | — | — | — |
| `myst_directive_unknown` | 5.6 / 5.9 → 4.8 / 5.1 | 6.9 / 7.6 → 6.5 / 6.8 | 6.8 / 7.6 → 6.4 / 6.6 | 1.6 / 1.7 → 0.8 / 0.9 |
| `myst_directive_verbatim_inner_fence` | 1.7 / 1.8 → 1.8 / 1.9 | — | — | — |
| `myst_directive_vs_codeblock` | 3.5 / 3.6 → 2.7 / 2.9 | 3.6 / 3.8 → 3.0 / 3.2 | 2.8 / 2.9 → 2.2 / 2.3 | 1.6 / 1.7 → 0.8 / 0.9 |
| `myst_frontmatter` | 12.4 / 13.2 → 11.0 / 11.6 | — | — | — |
| `myst_role_basic` | 1.4 / 1.4 → 0.9 / 1.0 | — | — | — |
| `myst_role_disabled` | 1.1 / 1.1 → 0.6 / 0.6 | — | — | — |
| `myst_role_double_backtick` | 1.1 / 1.2 → 0.7 / 0.7 | — | — | — |
| `myst_substitution` | 1.3 / 1.4 → 0.8 / 0.9 | — | — | — |
| `myst_target` | 1.2 / 2.2 → 0.7 / 1.2 | — | — | — |
| `formatter myst_block_break` | 3.5 / 3.5 → 1.6 / 1.7 | 3.8 / 4.0 → 2.8 / 3.1 | 0.4 / 0.4 → 0.5 / 0.5 | 1.5 / 1.7 → 0.9 / 1.0 |
| `formatter myst_code_block_body` | 1.3 / 1.3 → 1.4 / 1.5 | 2.2 / 2.4 → 2.5 / 2.6 | 2.0 / 2.1 → 2.3 / 2.4 | 1.5 / 1.6 → 0.8 / 0.8 |
| `formatter myst_directive` | 5.5 / 5.7 → 4.3 / 4.5 | 8.1 / 8.6 → 6.4 / 6.9 | 7.3 / 7.7 → 5.5 / 5.7 | 1.5 / 1.6 → 0.8 / 0.9 |
| `formatter myst_directive_code_blank_lines` | 7.9 / 8.2 → 6.5 / 6.8 | 8.7 / 9.4 → 7.4 / 7.9 | 6.9 / 7.4 → 5.6 / 5.8 | 1.6 / 1.6 → 0.8 / 0.9 |
| `formatter myst_directive_code_fences` | 26.9 / 28.1 → 15.4 / 16.1 | 15.9 / 17.0 → 12.1 / 12.9 | 0.6 / 0.7 → 0.5 / 0.6 | 1.8 / 1.9 → 1.0 / 1.1 |
| `formatter myst_directive_html_closer` | 18.8 / 19.5 → 10.8 / 11.5 | 10.9 / 11.5 → 8.7 / 9.1 | 8.6 / 8.9 → 6.4 / 6.6 | 1.6 / 1.8 → 0.9 / 0.9 |
| `formatter myst_directive_leading_rule` | 9.7 / 10.0 → 5.6 / 5.8 | 10.7 / 11.3 → 6.7 / 6.9 | 10.8 / 11.4 → 6.7 / 6.9 | 1.6 / 1.7 → 0.8 / 0.9 |
| `formatter myst_directive_literal_indent` | 6.2 / 6.4 → 5.5 / 5.8 | 7.5 / 8.3 → 7.1 / 7.4 | 7.2 / 8.0 → 6.7 / 7.0 | 1.6 / 1.6 → 0.8 / 0.9 |
| `formatter myst_directive_markdown_indent` | 16.7 / 17.3 → 10.8 / 11.3 | 20.1 / 21.7 → 13.7 / 14.4 | 10.7 / 11.5 → 8.1 / 8.6 | 1.6 / 1.7 → 0.8 / 0.8 |
| `formatter myst_directive_outer_closer` | 19.0 / 19.8 → 12.4 / 13.3 | 20.3 / 21.4 → 14.2 / 15.0 | 17.8 / 18.5 → 11.8 / 12.2 | 1.6 / 1.7 → 0.8 / 0.9 |
| `formatter myst_directive_unclosed_code` | 4.7 / 4.9 → 3.9 / 4.2 | 6.7 / 6.9 → 5.8 / 6.0 | 2.9 / 3.2 → 2.6 / 2.7 | 1.6 / 1.8 → 0.9 / 1.0 |
| `formatter myst_directive_unknown` | 5.7 / 5.9 → 5.0 / 5.3 | 6.9 / 7.6 → 6.4 / 6.7 | 6.8 / 7.5 → 6.3 / 6.5 | 1.6 / 1.6 → 0.8 / 0.9 |
| `formatter myst_eval_rst` | 0.8 / 0.8 → 0.8 / 0.9 | — | — | — |
| `formatter myst_eval_rst_blockquote_list` | 4.6 / 4.8 → 3.6 / 3.8 | 5.9 / 6.3 → 4.9 / 5.2 | 1.9 / 2.1 → 1.7 / 1.8 | 1.6 / 1.7 → 0.9 / 0.9 |
| `formatter myst_eval_rst_list` | 4.0 / 4.3 → 3.0 / 3.2 | 5.3 / 5.5 → 4.4 / 4.6 | 5.0 / 5.3 → 4.2 / 4.3 | 1.6 / 1.7 → 0.8 / 0.9 |
| `formatter myst_toctree` | 1.6 / 1.7 → 1.8 / 2.0 | — | — | — |

### VitePress checkpoint

Both release builds ran on logical CPU 4 of the AMD Ryzen 9 7900 with
Rust 1.98.1. The comparison used `a1b82e13` as the baseline and reran all
117 workloads from the MyST checkpoint with the same documents and options.
Both builds passed source, CST, and diagnostic parity on those workloads.
The baseline rejected the nine VitePress parser fixtures and ten VitePress
formatter inputs before timing. With the VitePress port, all 19 reached
timing and passed the same parity checks on full parses and chained edits.

The planner preserved source and matched diagnostics in a broader probe
of 627 combinations of containers, lists, quotes, code fences, and alerts.
The incumbent replaced tabs with spaces before nested block quotes in six
ordered-list cases. The planner also closed same-length containers in
their own list frames in a mixed quote and list case. This matches the block
nesting emitted by VitePress 1.6.4. Focused parser tests cover both cases.

The table gives the median across the 117 shared workloads of the planner's
time as a percentage of the incumbent's time. For edits, the median includes
only workloads that ran the edit sequence.

| Operation | Median, baseline → VitePress port | p95, baseline → VitePress port |
| --- | ---: | ---: |
| Full parse | 68% → 69% | 70% → 71% |
| Line-start edit | 78% → 78% | 78% → 78% |
| Typing edit | 92% → 93% | 88% → 92% |
| Whole-file replacement | 53% → 56% | 55% → 56% |

Each cell gives median and p95 in microseconds, with the incumbent on the
left and the planner on the right. The table includes the ten shared
documents and both sets of VitePress fixtures.

| Workload | Full parse | Line-start edit | Typing edit | Whole-file replacement |
| --- | ---: | ---: | ---: | ---: |
| `README.md` | 218.0 / 224.8 → 140.3 / 148.1 | 140.4 / 145.5 → 123.1 / 128.2 | 2.6 / 2.8 → 2.6 / 2.7 | 2.0 / 2.1 → 1.2 / 1.4 |
| `benches/documents/pandoc_manual.md` | 5040.2 / 5071.4 → 2928.1 / 2968.2 | 1405.7 / 1439.4 → 1384.4 / 1417.4 | 44.8 / 48.8 → 44.1 / 48.4 | 3.7 / 4.0 → 2.9 / 3.2 |
| `crates/panache-parser/README.md` | 18.1 / 18.6 → 10.8 / 11.2 | 16.8 / 17.7 → 12.0 / 13.0 | 9.9 / 10.4 → 6.8 / 7.5 | 1.6 / 1.7 → 0.8 / 0.9 |
| `docs/guide/integrations.qmd` | 159.1 / 168.7 → 102.4 / 108.9 | 92.3 / 99.3 → 80.4 / 87.2 | 42.4 / 47.0 → 36.4 / 38.9 | 2.4 / 2.6 → 1.2 / 1.3 |
| `docs/getting-started.qmd` | 266.7 / 274.6 → 162.5 / 170.9 | 105.8 / 113.8 → 98.5 / 105.2 | 47.3 / 52.4 → 43.4 / 47.5 | 2.3 / 2.4 → 1.2 / 1.3 |
| `docs/guide/performance.qmd` | 1043.0 / 1059.2 → 898.9 / 912.2 | 202.7 / 217.2 → 191.8 / 201.5 | 103.8 / 116.1 → 95.3 / 104.7 | 2.9 / 3.1 → 1.5 / 1.6 |
| `benches/documents/large_authoring.qmd` | 581.2 / 593.1 → 384.4 / 398.5 | 212.5 / 221.3 → 202.9 / 211.5 | 4.2 / 4.4 → 4.2 / 4.3 | 2.7 / 2.8 → 1.6 / 1.6 |
| `benches/documents/tables.qmd` | 677.3 / 693.1 → 515.8 / 537.9 | 228.4 / 240.5 → 216.8 / 229.3 | 111.9 / 119.6 → 103.5 / 111.3 | 2.7 / 2.8 → 1.5 / 1.6 |
| `benches/documents/math.qmd` | 500.3 / 514.5 → 337.6 / 345.8 | 200.2 / 208.3 → 193.5 / 200.5 | 88.5 / 94.1 → 84.0 / 89.5 | 2.5 / 2.6 → 1.4 / 1.5 |
| `benches/documents/math.qmd (grid tables disabled)` | 494.3 / 502.9 → 335.6 / 353.8 | 195.9 / 206.6 → 189.4 / 203.7 | 84.7 / 91.5 → 80.2 / 88.3 | 2.5 / 2.6 → 1.4 / 1.5 |
| `vitepress_alerts` | 25.8 / 28.5 → 16.4 / 18.9 | 25.5 / 26.5 → 17.2 / 18.7 | 22.3 / 23.1 → 14.0 / 14.8 | 1.7 / 1.9 → 0.9 / 1.0 |
| `vitepress_container_boundaries` | 22.0 / 23.2 → 14.1 / 14.6 | 26.7 / 27.6 → 18.5 / 19.2 | 23.7 / 26.7 → 15.4 / 15.8 | 1.7 / 1.8 → 0.9 / 1.0 |
| `vitepress_container_nesting` | 24.6 / 25.8 → 17.3 / 18.3 | 26.2 / 27.4 → 18.5 / 19.3 | 25.3 / 28.7 → 17.8 / 18.9 | 1.7 / 1.9 → 0.9 / 1.0 |
| `vitepress_container_regressions` | 19.8 / 23.4 → 15.2 / 16.1 | 18.0 / 19.3 → 14.4 / 15.5 | 13.9 / 14.4 → 10.2 / 10.7 | 1.7 / 1.9 → 0.8 / 0.9 |
| `vitepress_containers` | 9.3 / 9.6 → 7.2 / 7.4 | 7.8 / 8.2 → 6.7 / 7.0 | 6.4 / 7.0 → 5.1 / 5.3 | 1.6 / 1.7 → 0.8 / 0.9 |
| `vitepress_heading_regressions` | 20.4 / 24.2 → 13.6 / 14.3 | 20.6 / 24.3 → 13.8 / 14.4 | 20.3 / 21.0 → 13.3 / 13.7 | 1.7 / 1.7 → 0.9 / 1.0 |
| `vitepress_quoted_fences` | 12.7 / 13.4 → 8.7 / 9.3 | 10.5 / 11.2 → 8.4 / 8.9 | 8.4 / 8.9 → 6.2 / 6.5 | 1.6 / 1.7 → 0.8 / 0.9 |
| `vitepress_snippets` | 5.0 / 5.2 → 3.3 / 3.5 | 4.6 / 4.8 → 3.5 / 3.6 | 3.7 / 3.8 → 2.5 / 2.5 | 1.6 / 1.7 → 0.9 / 0.9 |
| `vitepress_toc` | 4.7 / 4.9 → 2.6 / 2.8 | 4.2 / 4.5 → 3.6 / 3.8 | 3.6 / 3.8 → 3.0 / 3.2 | 1.6 / 1.7 → 0.8 / 0.9 |
| `formatter vitepress_alerts` | 23.2 / 26.5 → 15.1 / 15.6 | 23.9 / 24.9 → 16.1 / 17.0 | 20.7 / 21.3 → 13.0 / 13.6 | 1.7 / 1.8 → 0.9 / 1.0 |
| `formatter vitepress_container_body_safety` | 12.1 / 12.5 → 8.7 / 9.2 | 12.4 / 12.9 → 8.5 / 8.9 | 12.4 / 12.7 → 8.3 / 8.6 | 1.6 / 1.6 → 0.9 / 0.9 |
| `formatter vitepress_container_boundaries` | 21.5 / 23.0 → 13.7 / 14.4 | 26.2 / 27.9 → 18.2 / 19.1 | 23.3 / 24.4 → 15.2 / 16.2 | 1.7 / 1.8 → 0.9 / 1.1 |
| `formatter vitepress_container_nesting` | 24.5 / 25.6 → 17.2 / 17.8 | 26.1 / 27.9 → 18.8 / 21.6 | 25.4 / 26.7 → 18.1 / 18.7 | 1.8 / 1.9 → 0.9 / 1.0 |
| `formatter vitepress_container_regressions` | 20.0 / 22.4 → 15.0 / 17.2 | 18.2 / 19.8 → 14.3 / 15.7 | 14.1 / 14.5 → 10.0 / 10.5 | 1.7 / 1.9 → 0.8 / 0.9 |
| `formatter vitepress_containers` | 9.4 / 9.7 → 7.1 / 7.5 | 7.9 / 8.4 → 6.7 / 7.1 | 6.5 / 7.2 → 5.0 / 5.3 | 1.7 / 1.7 → 0.8 / 0.9 |
| `formatter vitepress_heading_regressions` | 21.1 / 22.3 → 13.7 / 14.6 | 21.3 / 21.8 → 13.8 / 14.4 | 21.0 / 21.6 → 13.5 / 13.9 | 1.7 / 1.8 → 0.9 / 0.9 |
| `formatter vitepress_quoted_fences` | 12.6 / 14.8 → 8.6 / 10.8 | 10.5 / 11.4 → 8.4 / 8.7 | 8.4 / 8.9 → 6.1 / 6.4 | 1.7 / 1.8 → 0.8 / 0.9 |
| `formatter vitepress_snippets` | 4.9 / 5.2 → 3.2 / 3.4 | 4.7 / 4.8 → 3.5 / 3.8 | 3.7 / 3.8 → 2.4 / 2.6 | 1.6 / 1.7 → 0.9 / 0.9 |
| `formatter vitepress_toc` | 4.6 / 4.8 → 2.6 / 2.8 | 4.3 / 4.4 → 3.5 / 3.8 | 3.6 / 3.8 → 2.9 / 3.1 | 1.6 / 1.7 → 0.8 / 0.9 |

### Block-to-inline handoff checkpoint

Both release builds ran on logical CPU 4 of the AMD Ryzen 9 7900 with
Rust 1.98.1. The comparison used `0189e105` as the baseline and reran all
136 VitePress checkpoint workloads with identical inputs and resolved
options. Every workload passed both engines' source, CST, and diagnostic
checks and reached timing. The 93 workloads with at least two blank lines
also passed the chained edit checks and reached edit timing.

Each cell gives the median across workloads of the reported median and p95,
in microseconds.

  | Operation              | Workloads | Baseline incumbent | Baseline planner | Handoff incumbent | Handoff planner |
  | ---                    | ---:      | ---:               | ---:             | ---:              | ---:            |
  | Full parse             |       136 |        8.05 / 8.45 |      5.65 / 6.05 |       8.25 / 8.50 |     5.60 / 5.95 |
  | Line-start edit        |        93 |      13.60 / 14.00 |      9.50 / 9.90 |     13.90 / 14.30 |     9.50 / 9.90 |
  | Typing edit            |        93 |        6.80 / 7.30 |      5.40 / 5.70 |       7.00 / 7.20 |     5.40 / 5.70 |
  | Whole-file replacement |        93 |        1.80 / 1.90 |      0.90 / 1.00 |       1.80 / 1.90 |     0.90 / 1.00 |

The median planner-to-incumbent ratio for full parses went from 68% to 67%
for the median and from 69% to 68% for p95. On `large_authoring.qmd`, the
planner's full-parse median and p95 went from 403.0 / 416.0 µs to
391.8 / 404.9 µs. On `tables.qmd` they went from 522.4 / 536.0 µs to
501.6 / 514.7 µs.

### Golden and conformance parity checkpoint

The comparison covered 1,005 parser fixture directories, 734 formatter tests,
all 652 CommonMark examples, and all 618 Pandoc corpus cases. Both engines
matched the CommonMark HTML in every example. They produced identical trees and
diagnostics across the Pandoc corpus, with 612 cases matching Pandoc 3.12 and
the same six existing HTML typography differences.

The golden suites pin four deliberate CST differences against Pandoc 3.12.
The planner keeps matched HTML divs around quoted paragraphs and tables in
list items, and it emits the outer list indentation of a quoted pipe table
as a single prefix token. It also preserves the indented code in the nested
list fixture for issue #246. The formatter writes that code as a fenced block
and checks that the result is idempotent.

The release comparison reused the handoff checkpoint's documents and resolved
options on logical CPU 4 of the AMD Ryzen 9 7900 with Rust 1.98.1. All 136
workloads reached full-parse timing. The same 93 workloads also reached timing
for all three edits after passing both engines' preflight checks.

Each cell gives the median across workloads of the reported median and p95,
in microseconds.

  | Operation              | Workloads | Handoff incumbent | Handoff planner | Parity sweep incumbent | Parity sweep planner |
  | ---                    | ---:      | ---:              | ---:            | ---:                   | ---:                 |
  | Full parse             |       136 |       8.25 / 8.50 |     5.60 / 5.95 |           9.80 / 10.60 |          6.05 / 8.00 |
  | Line-start edit        |        93 |     13.90 / 14.30 |     9.50 / 9.90 |          14.50 / 18.10 |        11.20 / 13.10 |
  | Typing edit            |        93 |       7.00 / 7.20 |     5.40 / 5.70 |            7.90 / 9.50 |          6.10 / 7.10 |
  | Whole-file replacement |        93 |       1.80 / 1.90 |     0.90 / 1.00 |            2.10 / 2.80 |          1.30 / 1.50 |

Both engines' aggregate timings rose. On `large_authoring.qmd`, the planner's
full-parse median and p95 went from 391.8 / 404.9 µs to 394.8 / 416.6 µs. On
`tables.qmd`, they went from 501.6 / 514.7 µs to 496.6 / 667.5 µs, and the
incumbent's p95 rose from 695.4 µs to 967.2 µs.

### Project full-parse parity checkpoint

The planner and incumbent matched source round-trips, CSTs, and syntax
diagnostics for all 2,041 full parses. The inputs cover all 11 flavors and
include 1,716 Markdown cells from 77 notebooks. The full-parse comparison
does not apply edits or time either engine.

To repeat the comparison, check out each repository at the listed revision.
Run the release example from each project root, using its row's tracked path
patterns as arguments to `git ls-files`. The example resolves Panache options
for each original file. It decodes notebook Markdown cells with the same
reader used by the CLI. Byte offsets start at zero in the original document
or, for notebooks, in the decoded cell source. Notebook cell numbers start
at one and include code cells in the count.

```sh
cargo build --release --features experimental-block-parser \
  --example compare_block_parsers
compare="$PWD/target/release/examples/compare_block_parsers"
(
  cd /path/to/MyST-Parser
  git ls-files -z -- 'docs/*.md' |
    xargs -0 "$compare" --full-only --flavor myst
)
```

| Flavor | Repository and revision | Tracked path patterns | Full parses |
| --- | --- | --- | ---: |
| CommonMark | `jgm/commonmark-hs@293554219fef8e4b1efc42c6372451f5e433d5c7` | `README.md`, `commonmark/{README,changelog}.md`, `commonmark-cli/{README,changelog}.md`, `commonmark-pandoc/{README,changelog}.md` (shell brace expansion) | 7 |
| Pandoc | `jgm/pandoc@44b23c2023f017209af8051a7554b7c165acf247` | `MANUAL.txt`, `doc/*.md` | 21 |
| Quarto | `jolars/quarto-cli@88dbd079af3f67ee2404fa6a922432871c63873f` | `dev-docs/internals-guide/*.qmd` | 14 |
| Quarto | `jolars/panache@4042b391df4b94be0a047459f135fe65f882aadf` | `docs/*.qmd` | 26 |
| R Markdown | `rstudio/bookdown@0a38f2cabf654e13064b839cdfd70c38eaf3fac3` | `inst/examples/*.Rmd`, `vignettes/*.Rmd` | 16 |
| MultiMarkdown | `fletcher/MultiMarkdown-6@f71254b27645f178176c1a64d5e2782b81a50852` | `tests/Complex/*.md`, `tests/MMD6Tests/*.text`, excluding `tests/MMD6Tests/Encoding-Western.text` | 70 |
| GFM | `github/linguist@60cad80ad84d8b0b7b70c49682983efb707b23e5` | `README.md`, `CONTRIBUTING.md`, `.github/*.md`, `docs/*.md` | 11 |
| Jupyter | `jupyter/notebook@b373833c18fb062d304e1aa05d40b1f2141a6eee` | `docs/source/examples/*.ipynb` | 126 |
| Jupyter | `jakevdp/PythonDataScienceHandbook@d66231454ef753818dc9213c9b5942e067266966` | `notebooks/*.ipynb` | 1,590 |
| Hugo | `gohugoio/hugoDocs@4c7f7a769f7f64d316282add2fc8d63285568822` | `content/en/content-management/*.md`, `content/en/shortcodes/*.md` | 33 |
| mdsvex | `jolars/basin@b6ccf77f1b7ef962190a85afc0d7023929f45858` | `web/src/*.md` | 64 |
| MyST | `executablebooks/MyST-Parser@aee2a71d88687521e8bff53a22f7aed6a0bfa09b` | `docs/*.md` | 27 |
| VitePress | `vuejs/vitepress@40b2e090772ac11eac358d25ec92ee435fc2adbd` | `docs/en/*.md` | 36 |

`Encoding-Western.text` has a non-UTF-8 byte at offset 48. The Markdown
parser takes UTF-8 strings.

The first run found one unsupported case and ten CST divergences. The table
records the first differing byte in each file. Focused parser tests now
cover all of these cases.

| Flavor | Path | Byte | Finding |
| --- | --- | ---: | --- |
| Pandoc | `MANUAL.txt` | 9552 | The first line's indent belonged to the list inside a fenced div in a definition. The same difference recurred at 11990. |
| MultiMarkdown | `tests/MMD6Tests/BasicLists.text` | 113 | The planner rejected a list marker when a tab covered both its padding and part of the code content. |
| MultiMarkdown | `tests/MMD6Tests/Blockquotes.text` | 60 | The outer marker belonged to the parent quote when a nested quote followed prose. |
| MultiMarkdown | `tests/MMD6Tests/FencedCodeBlocks.text` | 92 | A tab overlapping the list content column hid the code fence. |
| MultiMarkdown | `tests/MMD6Tests/ListEdge.text` | 58 | A tab overlapping the list content column hid the sublist marker. |
| MultiMarkdown | `tests/MMD6Tests/NestedLists.text` | 48 | The planner measured the sublist's indentation from the source column instead of the item content column. |
| MultiMarkdown | `tests/MMD6Tests/Tables.text` | 774 | A tab overlapping the list content column hid a pipe table. |
| Hugo | `content/en/content-management/build-options.md` | 594 | A list inside a definition placed the continuation indent inside subsequent items. |
| Hugo | `content/en/content-management/content-adapters.md` | 2020 | Definition prose absorbed its line prefix. The quote at 2433 stayed inside the definition. |
| Hugo | `content/en/content-management/mathematics.md` | 2214 | Definition prose absorbed its line prefix. The quote at 2591 stayed inside the definition. |
| MyST | `docs/syntax/cross-referencing.md` | 5060 | A blank line after an ordered sublist belonged to the sublist. The same difference recurred at 5815. |

The release comparison reran the previous checkpoint and the project parity
fixes on logical CPU 4 of the AMD Ryzen 9 7900 with Rust 1.98.1. Both builds
timed all 136 full-parse workloads and the same 93 edit chains. Each of the
other 43 inputs had fewer than two blank lines, so the example could not place
its line-start edit. All measured edits passed the comparison preflight.

Each cell gives the median across workloads of the reported median and p95,
in microseconds.

| Operation | Workloads | Before, incumbent | Before, planner | After, incumbent | After, planner |
| --- | ---: | ---: | ---: | ---: | ---: |
| Full parse | 136 | 8.35 / 9.40 | 5.70 / 6.10 | 8.25 / 8.55 | 5.65 / 6.10 |
| Line-start edit | 93 | 14.20 / 15.50 | 9.50 / 11.30 | 14.20 / 15.20 | 9.70 / 11.00 |
| Typing edit | 93 | 7.20 / 7.80 | 5.70 / 6.20 | 6.90 / 7.50 | 5.40 / 5.90 |
| Whole-file replacement | 93 | 1.80 / 2.00 | 1.00 / 1.10 | 1.80 / 2.00 | 1.00 / 1.10 |

The planner's aggregate full-parse timing was nearly unchanged. On
`large_authoring.qmd`, its full-parse median and p95 went from 409.3 / 430.4 µs
to 409.8 / 438.1 µs. On `tables.qmd`, they went from 512.6 / 549.1 µs to
519.1 / 546.7 µs.

### Pre-cutover performance checkpoint

The comparison used revision `69e2c697`, Rust 1.98.1, and the release
profile on logical CPU 4 of the AMD Ryzen 9 7900. The release
`compare_block_parsers` example reran the preceding 136-workload matrix,
including the Quarto defaults and the grid-table override for `math.qmd`.
Both engines used the same input bytes and resolved parser options, with
200 interleaved samples per operation and engine after 16 warmups.

All 136 workloads passed the source, CST, and diagnostic checks and
reached full-parse timing. Both engines replayed the same 93 three-edit
chains with matching results, reparse strategies, replaced bytes, and
fragment bytes. The other 43 inputs had fewer than two blank lines, so
the harness could not place its line-start edit.

Each cell gives the median across workloads of their median and p95
latencies, in microseconds.

| Operation | Workloads | Previous incumbent | Previous planner | Incumbent | Planner |
| --- | ---: | ---: | ---: | ---: | ---: |
| Full parse | 136 | 8.25 / 8.55 | 5.65 / 6.10 | 12.10 / 13.50 | 8.25 / 9.15 |
| Line-start edit | 93 | 14.20 / 15.20 | 9.70 / 11.00 | 17.90 / 20.30 | 12.30 / 14.20 |
| Typing edit | 93 | 6.90 / 7.50 | 5.40 / 5.90 | 7.70 / 8.30 | 6.30 / 6.60 |
| Whole-file replacement | 93 | 1.80 / 2.00 | 1.00 / 1.10 | 2.50 / 3.00 | 1.40 / 1.70 |

Absolute timings rose for both engines compared with the project parity
checkpoint. Within the paired run, the median planner-to-incumbent ratio
was 67% for full parses, 73% for line-start edits, 82% for typing, and
53% for whole-file replacement.

| Document | Incumbent full parse (µs) | Planner full parse (µs) | Incumbent (MB/s) | Planner (MB/s) |
| --- | ---: | ---: | ---: | ---: |
| `pandoc_manual.md` (CommonMark) | 5287.3 / 5472.4 | 3002.9 / 3085.1 | 57.6 | 101.5 |
| `large_authoring.qmd` | 607.5 / 631.1 | 421.7 / 444.0 | 41.9 | 60.4 |
| `tables.qmd` | 724.8 / 1193.7 | 544.9 / 834.1 | 34.7 | 46.2 |
| `math.qmd` | 526.9 / 570.3 | 355.9 / 381.8 | 57.2 | 84.6 |
| `math.qmd` (grid tables disabled) | 523.2 / 553.9 | 347.8 / 375.8 | 57.6 | 86.6 |

#### LSP gates

Both builds used `--features 'lsp experimental-block-parser'`. The planner
build used a detached worktree at the same revision. It dispatched
`parse_with_errors` and `parse_with_refdefs_and_errors` to the planner with
their existing options and cached reference labels, and passed the planner's
fragment callback to the shared reparser. An unsupported full parse would
fail the run. Both builds used the same documents, harness defaults,
and resolved options. The incremental benchmark uses `Config::default()`.
The write-phase benchmark uses Quarto, disables caching, and uses the
shipped incremental parsing default.

The two benchmarks ran with `PANACHE_LSP_BENCH_ASSERT=1` and
`PANACHE_LSP_WRITE_BENCH_ASSERT=1`, respectively. There were three paired
runs on logical CPU 4, with engine order reversed for the second pair.
Both engines passed the write-phase gate in all three runs. The table
gives the median across runs of the observed median and p95, in microseconds.

| Write-phase workload | Incumbent write | Planner write | Incumbent end to end | Planner end to end |
| --- | ---: | ---: | ---: | ---: |
| Small | 0.29 / 0.29 | 0.29 / 0.29 | 19.80 / 20.85 | 16.57 / 17.09 |
| Medium | 1.03 / 1.08 | 1.05 / 1.11 | 785.76 / 799.83 | 579.11 / 596.75 |
| Large | 8.91 / 10.00 | 8.82 / 10.11 | 1185.44 / 1221.23 | 1049.15 / 1098.30 |

Both engines failed the incremental gate. All 21 cases passed the
correctness preflight and used identical strategy counts and fallback
rates. The incumbent missed the `multi_change_medium_4` and
`large_authoring_single_edit` contracts on every run, and the
`pandoc_manual_early_edit` contract once. The planner missed the same
ten contracts on each run. The following numbers show absolute
incremental latency, using the median across runs of the reported
median and p95 in microseconds, and the planner's observed speedup
range against a full parse with the same engine.

| Planner gate miss | Incumbent | Planner | Planner speedup | Required |
| --- | ---: | ---: | ---: | ---: |
| `multi_change_medium_4` | 370.53 / 393.47 | 192.23 / 209.72 | 0.59–0.61× | ≥0.95× or ≤20 µs overhead |
| `multi_change_medium_clustered_4` | 3.87 / 4.33 | 3.87 / 4.12 | 26.72–29.71× | ≥40.00× |
| `typing_stream_medium` | 7.54 / 8.71 | 7.78 / 8.28 | 14.24–14.50× | ≥27.00× |
| `region_width_accepted` | 30.67 / 32.97 | 27.18 / 30.55 | 2.24–2.51× | ≥4.80× |
| `pandoc_manual_early_edit` | 2890.51 / 2959.26 | 2096.68 / 2341.22 | 1.94–2.02× | ≥2.90× |
| `pandoc_manual_late_edit` | 999.90 / 1033.89 | 1052.53 / 1177.52 | 3.82–4.13× | ≥7.60× |
| `pandoc_manual_typing_stream` | 1012.21 / 1126.42 | 1027.78 / 1160.70 | 4.04–4.21× | ≥7.60× |
| `large_authoring_single_edit` | 161.93 / 181.53 | 133.34 / 150.28 | 2.69–2.79× | ≥3.80× |
| `tables_single_edit` | 162.85 / 190.07 | 142.60 / 163.44 | 2.68–2.75× | ≥3.80× |
| `math_single_edit` | 149.13 / 155.80 | 128.27 / 144.75 | 2.25–2.33× | ≥3.00× |

A faster full parse lowers the speedup ratio when the edit cost holds
steady. The scattered four-change case took about half the incumbent's
absolute time, but exceeded its own full parse by 77–81 µs. The Pandoc
manual's late edit had a higher median and p95 in all three planner runs
despite matching reuse and fallback behavior. The incremental gate remains
open for the cutover.

A persistent stdio LSP probe also used both release CLIs with explicit
Quarto configuration and the default incremental setting. Each of three
paired sessions per engine opened the same documents in order and
alternated inserting and deleting one character in appended prose.
The timer covered `didChange` through the full pull-diagnostics response.
Diagnostics matched after normalizing temporary project paths.
The timings pool 120 edits per document and engine after warmup.

| Document | Incumbent median / p95 (ms) | Planner median / p95 (ms) |
| --- | ---: | ---: |
| `large_authoring.qmd` | 2.886 / 3.933 | 2.491 / 2.874 |
| `tables.qmd` | 2.677 / 3.503 | 2.240 / 4.690 |
| `math.qmd` | 3.468 / 4.218 | 2.959 / 4.994 |

#### Container rules

The planner simplifies CST construction and container finalization. Its
`Frame` stack tracks the active containers, and `close_to` flushes pending
inline content, closes the requested frames, and restores the enclosing
VitePress boundary when needed. The emitter consumes these decisions in order.
The incumbent coordinates the same transitions with builder state, buffered
list items, and container-specific close routines in the line and inner-block
dispatchers.

The planner still has substantial boundary logic. Lists and block quotes
share a stack and prefix model, but blank-line ownership, lazy continuation,
marker matching, and tab-straddling indentation still depend on dialect and
nesting. Definition lists, footnotes, and indentation-based admonitions
share body-frame handling and retain different entry and continuation rules.
Pandoc fenced divs use fence and indentation rules, MyST directives match
their own closers, and VitePress sets and restores a line limit for each
nested container. The planner makes these rules easier to locate and keeps
them out of emission, while the ordered interactions in
`experimental_block/containers.rs` remain complex.

### Nested container losslessness checkpoint

The release `compare_block_parsers` reran the 136-workload matrix before and
after the nested fence and Hugo definition fixes. Both builds used Rust 1.98.1
and ran on logical CPU 4 of the AMD Ryzen 9 7900 with the same inputs and
resolved options. All workloads passed full-parse parity. The same 93 edit
chains passed the preflight in both builds. The other 43 inputs had fewer than
two blank lines, so the harness could not place its line-start edit.

Each cell gives the median across workloads of their median and p95 latencies,
in microseconds.

  | Operation              | Workloads | Before, incumbent | Before, planner | After, incumbent | After, planner |
  | ---                    | ---:      | ---:              | ---:            | ---:             | ---:           |
  | Full parse             |       136 |       8.15 / 9.25 |     5.60 / 6.10 |      8.85 / 9.75 |    5.60 / 6.20 |
  | Line-start edit        |        93 |     13.90 / 15.90 |    9.40 / 11.60 |    13.80 / 15.10 |   9.30 / 11.20 |
  | Typing edit            |        93 |       7.00 / 7.50 |     5.30 / 5.80 |      6.80 / 7.50 |    5.40 / 5.70 |
  | Whole-file replacement |        93 |       1.80 / 2.00 |     1.00 / 1.10 |      1.80 / 1.90 |    1.00 / 1.10 |

The full-parse p95 on `tables.qmd` rose in both engines during this run, from
773.6 to 837.8 µs for the incumbent and from 521.0 to 602.4 µs for the planner.

### Independent parser options checkpoint

The release `compare_block_parsers` reran the 136-workload matrix against
`1c7ee5c5` on logical CPU 4 of the AMD Ryzen 9 7900 with Rust 1.98.1.
Both builds used the same inputs and resolved options. All 136 workloads
passed full-parse parity. Both builds timed the same 93 edit chains with
matching strategies, replaced bytes, and fragment bytes. The other 43
inputs had fewer than two blank lines for placing the first edit.

Each cell gives the median across workloads of their median and p95 latencies
in microseconds.

| Operation | Workloads | Before, incumbent | Before, planner | After, incumbent | After, planner |
| --- | ---: | ---: | ---: | ---: | ---: |
| Full parse | 136 | 8.15 / 8.45 | 5.50 / 5.80 | 8.20 / 8.50 | 5.50 / 5.90 |
| Line-start edit | 93 | 13.90 / 14.40 | 9.50 / 9.90 | 13.70 / 14.30 | 9.40 / 10.60 |
| Typing edit | 93 | 6.90 / 7.50 | 5.40 / 5.60 | 6.80 / 7.40 | 5.40 / 5.60 |
| Whole-file replacement | 93 | 1.80 / 1.90 | 1.00 / 1.10 | 1.80 / 1.90 | 0.90 / 1.00 |

The planner's line-start edit p95 rose from 9.90 to 10.60 µs in the paired
run. It was 11.20 µs in the preceding checkpoint. On `pandoc_manual.md`, the
planner's line-start edit p95 went from 1,427.8 to 1,397.5 µs. The timed edits
used cached reference labels.

### Planner-routed workspace checkpoint

The release `compare_block_parsers` reran the 136-workload matrix on logical
CPU 4 of the AMD Ryzen 9 7900 with Rust 1.98.1. It used the same inputs and
resolved options as the pre-cutover run. All 136 inputs passed full-parse
preflight and reached timing. The same 93 inputs passed the edit-chain
preflight with matching reparse strategies, replaced bytes, and fragment
bytes. The other 43 inputs had too few blank lines for the line-start edit.

Each cell gives the median across workloads of their median and p95 latencies,
in microseconds.

  | Operation              | Workloads | Previous incumbent | Previous planner | Incumbent     | Planner       |
  | ---                    | ---:      | ---:               | ---:             | ---:          | ---:          |
  | Full parse             |       136 |        8.20 / 8.50 |      5.50 / 5.90 | 11.20 / 12.30 |   8.25 / 9.30 |
  | Line-start edit        |        93 |      13.70 / 14.30 |     9.40 / 10.60 | 20.00 / 20.90 | 12.00 / 14.30 |
  | Typing edit            |        93 |        6.80 / 7.40 |      5.40 / 5.60 |   7.30 / 9.20 |   6.20 / 6.70 |
  | Whole-file replacement |        93 |        1.80 / 1.90 |      0.90 / 1.00 |   2.80 / 3.20 |   1.50 / 1.60 |

The previous columns come from the independent parser options checkpoint.
Both engines recorded higher absolute latencies than in that run. The
planner's full-parse and edit medians were within 0.30 µs of the earlier
pre-cutover run. On `large_authoring.qmd`, its line-start median moved from
214.4 to 211.0 µs and its p95 rose from 227.7 to 265.9 µs.

The workspace suite passed 7,428 tests with the planner routed through the
document and fragment APIs and the shared incremental reparser in a temporary
checkout. That run used the reviewed planner expectations for three parser
snapshots and the nested-list formatter fixture for issue 246.

### Incremental timing follow-up

The two misses were reproduced from `36583fdb` with the pinned corpus,
`Config::default()`, and the workspace release profile on logical CPU 4 of
the AMD Ryzen 9 7900 with Rust 1.98.1. The planner build routed the document
and cached-reference parse APIs and the shared reparser to the planner in a
detached worktree. Both used
`cargo bench --no-run --bench lsp_incremental --features 'lsp experimental-block-parser'`.
The benchmark ran with `PANACHE_LSP_BENCH_ASSERT=1` and
`PANACHE_LSP_BENCH_ITERATIONS=320`.

Scoped timings in a separate release build measured the region and suffix
phases using the same edit inputs:

- The manual's late edit spliced a 192-byte region, but the region strategy
  first rendered the entire 304,665-byte old tree. The median was 943 µs
  with the incumbent tree and 918 µs with the planner tree (103 observations
  each). The region parse, seam probes, and their comparisons took 45 and
  38 µs, respectively. The small absolute difference between engines varied
  across runs. The reproducible cost was the whole-tree read shared by both,
  and the planner's faster full parse also reduced its speedup ratio.
- The four scattered changes coalesced into one span too wide for a region.
  The suffix strategy parsed 12,068 of 15,922 bytes. Its planner parse took
  82 µs in the scoped run, and the preceding HTML, table, and reference
  guards took another 80 µs (803 observations each). Those guards extracted
  old text through Rowan's red tree. A multi-block slice could walk the
  entire covering subtree, and several seam checks separately walked the
  retained prefix. The guard and seam costs used up the savings from
  parsing a shorter suffix.

The shared reparser now reads old text over the requested ranges of the
green tree, borrows unchanged seam context from the edited input, and checks
retained prefix structure in one pass. The region and window strategies
still run their existing seam checks.

The gate now checks both speedup and median edit latency for the workloads
whose timing targets changed. The budgets use the slower observed engine
on the reference host with headroom for run-to-run variation. The clustered
four-change and medium typing medians stayed near 4 and 8 µs in the initial
paired runs. Their floors are now 25× and 13× with budgets of 7.5 and 12 µs.
The manual's late edit and corresponding typing stream now require at least
25× and medians of at most 210 and 150 µs, respectively. The scattered case
retains the general 0.95× or 20 µs mean-overhead check.

In three paired release runs, each engine and build collected 20 samples
for the manual's late edit and 160 for the scattered edit per run. The
table gives the median across runs of the reported median and p95, in
microseconds.

| Workload | Engine | Before median / p95 | After median / p95 |
| --- | --- | ---: | ---: |
| Manual late edit | Incumbent | 1,043.90 / 1,257.59 | 122.90 / 131.32 |
| Manual late edit | Planner | 1,039.15 / 1,063.71 | 124.16 / 144.63 |
| Scattered four-change edit | Incumbent | 366.58 / 374.50 | 296.27 / 308.53 |
| Scattered four-change edit | Planner | 197.87 / 216.71 | 126.95 / 132.86 |

The planner's late-edit median ranged from 1,025–1,651 µs before the change
and 123–136 µs after it. Its scattered edit ranged from 196–354 µs before
and 125–129 µs after. That case cost the planner 67–120 µs more than a full
parse before the change and 5.3–5.6 µs more afterward.

Both final builds passed the release gate in all three runs and at the
default iteration count. All 21 workloads passed tree and diagnostics
preflight. Strategy counts, fallback rates and reasons, window sizes, and
replaced sizes matched their respective baselines. The seeded incremental
suite and the focused subtree identity and fragment work checks also passed.

The planner's persistent stdio server replayed both edits with Pandoc
settings, alternating each edit with its undo. The 120 measured edits per
workload and build had identical pull diagnostics after normalizing temporary
paths. Median and p95 from `didChange` through the diagnostic response went
from 22.03 / 23.08 ms to 21.09 / 22.50 ms for the manual and from
1.27 / 1.38 ms to 1.19 / 1.27 ms for the scattered edit.
