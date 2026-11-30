# Panache TODO

This document tracks implementation status for Panache's features.

## Code hygiene

- [x] Remove stale `too_many_arguments` overrides on `ChunkOptionEntry::new` and
  `reparse_region`.
- [x] Share a named line-start policy between `StreamingCoreSink` and
  `TraversalBuilder`. Give the escape flags in `escape_special_chars` named
  fields at the call sites.
- [x] Move shared include-walk state into traversal structs for
  `lint_loaded_document_with_includes` and the execution planner's
  `collect`.
- [x] Pass the existing `BracketResolution` to `commit_resolution` so callers
  name the link text and suffix offsets.
- [x] Remove stale Clippy overrides from the inline IR builder, external linter
  runner, and Quarto schema serialization.
- [x] Pass named context to HTML block parsing and lifting, and read definition
  continuation indentation from the existing block context.
- [x] Use slices and iterators in grid table loops, simplify private Pandoc AST
  variant names, and name the inline code span's attribute pair.

The WASM formatter's positional signature is used by the playground. Treat
changes to that signature as JavaScript API changes.

## Language Server

### Issues

- [x] Reference links - Rename labels in `[text][ref]`, `![alt][ref]`, and their
  `[ref]: url` definitions.

### Performance

Start with the [incremental-editing gap](#cost-ceilings), which already has
benchmarks and a recorded discrepancy to reproduce.

- [x] **Investigate first-open latency.** Rotating all six opening orders across
  48 fresh processes per binary isolated a shared first-analysis penalty in
  the lazy Quarto schema loader. Decode schema fields directly to avoid
  buffering nested subtrees: median first-open diagnostics fell from 10.54
  to 8.80 ms (16.5%), with later opens unchanged within noise. The original
  33 ms maximum did not recur. See the [benchmark and remaining
  candidates](benches/README.md#quarto-first-open-latency).

- [ ] **Measure responsiveness under realistic editing load.** The q2 track
  replaces one roughly 6 KB document and waits for diagnostics after every
  change. Add workloads with rapid ranged edits, overlapping diagnostic and
  navigation requests, larger documents, and many open chapters with shared
  includes. Measure median and tail latency, main-thread stalls,
  cancellation behavior, and time to fresh diagnostics after typing stops.
  Reuse the existing LSP benchmarks to separate edit application, parsing,
  and diagnostic publication costs.

### Memory

- [x] Stop interning labels in the definition-index build. Salsa 0.28 reclaims
  the low-durability labels produced by edits, so the old interner was
  bounded rather than an unbounded leak. It still retained needless
  database-wide state and copied every key again when producing the owned
  index. Build the index on normalized owned strings directly;
  `InternedPath` remains bounded by distinct files.

### Code Actions

- [x] Convert to and from grid tables
- [x] Convert between table styles (pipe, simple, multiline)
- [x] Convert between inline/reference links

### Navigation & Symbols

- [x] Reference-link hover - Show the original definition for full, collapsed,
  and shortcut reference links and images, including external destinations.
  Preserve section and local-document previews when available.
- [x] Find references - Find all uses of a reference link/footnote/citation
  - [x] Find references for citations - Find all `@cite` uses of a bibliography
    entry
  - [x] Find references for headings - Find all internal links to a heading
  - [x] Find references for reference links - Find all `[text][ref]` links

### Completion

- [x] Reference link completion - Complete `[text][ref]` from defined references
- [ ] Heading link completion
- [ ] Attribute completion - Complete class names and attributes in
  `{.class #id}`
- [x] Shortcode completion - Complete Quarto shortcode names in `{{< name >}}`
- [x] Cross-reference completion - Complete `@fig-id` and `\@ref(fig-id)`
  cross-refs (also: file/shortcode path completion is implemented)

### Inlay Hints (low priority)

Personally I think inlay hints are distracting and I am not sure what we want to
support.

- [ ] Link target hints - Show link targets as inlay hints
- [ ] Reference definition hints - Show reference definitions as inlay hints
- [ ] Citation key hints - Show bibliography entries for `@cite` keys
- [ ] Footnote content hints - Show footnote content as inlay hints

### Advanced

- [x] Semantic tokens - Syntax highlighting via LSP (`semanticTokens/full`,
  additive + flavor-gated, custom legend;
  `src/lsp/handlers/semantic_tokens.rs`). Follow-ups: multi-line tokens
  (math/div bodies, per-line split); `full/delta`
  - `result_id`; `range` requests; widen the legend (emphasis/strong/links/
    headings --- only if we decide to contest the base grammar, which flips it
    to opt-in); raw-inline format tags (parser folds `{=fmt}` into a generic
    `ATTRIBUTE`, so a dedicated token kind is needed first).
- [ ] Rename
  - [x] Citations - Rename `@cite` keys and update bibliography
  - [x] Headings - Rename heading text and update internal links
  - [x] Footnotes - Rename footnote labels and update definitions/links
  - [x] Files - Rename linked markdown files and update links
  - [x] Files - Rename other linked files, shortcodes, etc. Covers `embed`,
    `video`, and `placeholder` shortcode paths plus in-document frontmatter
    file paths (`bibliography`, `csl`, `css`). Deferred: raw HTML
    `src`/`href` and raw LaTeX `\input`/`\includegraphics` references;
    nested frontmatter paths such as `format.html.css`.
- [x] Configuration via LSP - `workspace/didChangeConfiguration` to reload
  config

### Spec coverage gaps

Markdown-relevant LSP methods we don't yet implement, surfaced by the 2026-06-18
spec-coverage audit (see `docs/guide/lsp.qmd` "LSP Specification Coverage").
`onTypeFormatting`, `semanticTokens`, `inlayHint`, and
`workspace/didChangeConfiguration` are tracked above and not repeated here.

- [x] Pull diagnostics - `textDocument/diagnostic` + `workspace/diagnostic` as a
  companion/alternative to the current push model (mode-switch: pull clients
  get pull only, push suppressed; cache + `workspace/diagnostic/refresh`)
  - [x] Populate `related_documents` in the document report for clients with
    `related_document_support` (the pulled document's project-graph closure
    carries its related files' cross-file diagnostics inline)
  - [x] Streaming/partial results (`DocumentDiagnosticReportPartialResult`,
    `WorkspaceDiagnosticReportPartialResult`): a `partialResultToken`
    streams the report's tail as `$/progress` chunks (response carries the
    first chunk). No token still returns the whole report
  - [ ] `workspace/diagnostic` only reports open documents + reachable project
    manifests, not every on-disk doc in the workspace (rust-analyzer pulls
    all workspace files). Decide whether closed-but-on-disk docs should
    surface.
- [x] `textDocument/documentHighlight` - highlight every occurrence of the
  reference/citation/footnote/heading under the cursor
- [ ] `textDocument/selectionRange` - structural smart-select expansion (word →
  inline → block → section)
- [x] `textDocument/linkedEditingRange` - edit a reference label and its
  definition simultaneously
- [x] `completionItem/resolve` - defer expensive completion detail (e.g.
  citation previews) until an item is focused
- [ ] `codeAction/resolve` + advertise `codeActionKinds` - compute edits lazily
  and let clients filter actions by kind
- [x] `workspace/didChangeWorkspaceFolders` - multi-root workspaces; config
  resolves per-document against the containing folder, and add/remove
  re-resolves open documents live
- [x] `workspace/configuration` - pull runtime settings from the client (after
  `initialized` and on `didChangeConfiguration`) instead of relying only on
  discovered config files and pushed settings
- [ ] `workspace/executeCommand` - server-side commands backing complex code
  actions
- [x] File operations beyond `willRenameFiles`: `didRenameFiles`,
  `didCreateFiles`, `didDeleteFiles` (hygiene-only;
  `willCreate`/`willDelete` intentionally omitted)

#### Out of scope for prose

These spec methods target compiled-language tooling and have no useful Markdown
analogue; do not re-audit them: call hierarchy, type hierarchy,
`textDocument/implementation`, `typeDefinition`, `declaration`, `inlineValue`,
`moniker`, document color, and code lens.

### Future Lint Rules

#### Syntax correctness

- [ ] Broken table structures
- [x] Invalid citation syntax (`malformed-citation`: missing keys, invalid key
  starts, and unclosed braces or citation brackets)
- [ ] Unclosed inline math/code spans
- [ ] Invalid shortcode syntax (Quarto-specific)

#### Style/Best practices

- [ ] Multiple top-level headings
- [ ] Empty links/images
- [ ] Unused reference definitions
- [ ] Hard-wrapped text in code blocks
- [ ] Use blanklines around horizontal rules
- [ ] Rebindable R boolean aliases in chunk options—warn on unquoted `T` and `F`
  where a boolean-valued inline R chunk option is expected; do not autofix
  because either symbol may be rebound

### Linter bugs and performance (quarto-web triage, 2026-08)

#### False positives: `undefined-anchor` on render-generated anchors

- [ ] `undefined-anchor` flags anchors that only exist after render: Quarto
  listing categories (`gallery/index.qmd` → `#articles-reports`, etc.) and
  include-partials that link to a heading in their *parent*
  (`_incremental-pause.md` → `#creating-slides`, linted standalone). Static
  analysis can't see these targets; consider a heuristic or an opt-out for
  known render-time / cross-document anchors.

### Anchor false positives (Basin mdsvex triage, 2026-10)

- [x] Collect explicit HTML IDs under `--flavor mdsvex` and other CommonMark
  dialect flavors. Minimal reproducers are `<h2 id="saved">Saved</h2>` or
  `**<span id="saved"></span>Saved**`, followed by a blank line and
  `[link](#saved)`. The parser now exposes `HTML_ATTRS` inside raw HTML
  tags, so the symbol index's existing `AttributeNode` walk finds their IDs.
  HTML bodies remain raw, matching Pandoc's `commonmark` reader and mdsvex.
  Parser, formatter, and anchor-resolution regressions cover inline and
  block tags, multiline attributes, and containers, while excluding tag-like
  text in comments and scripts.

- [ ] Support explicit configuration for heading IDs supplied by mdsvex plugins.
  Minimal reproducer: `## Trust region`, a blank line, and
  `[link](#trust-region)`. Bare mdsvex supplies no heading ID, so the
  default warning is correct. Basin's `scripts/heading-ids.js` plugin
  generates `id="trust-region"`, making the warning a false positive for
  that site. Verify an opt-in setting against the site's slugging algorithm
  rather than enabling automatic IDs for every mdsvex document.

- [ ] Let authors declare anchors generated by Svelte components without
  disabling `undefined-anchor` for the entire document. Under
  `--flavor mdsvex`, `[source](#ref-example)` followed by
  `<References entries={["example"]} />` warns even when the component
  renders `<li id="ref-example">`. Pandoc cannot evaluate Svelte components.
  Basin's `References.svelte` renders `ref-${id}` for every entry, and all
  flagged bibliography targets were verified in the built HTML. Use a
  general declaration mechanism rather than special-casing this component's
  name.

### Configuration

- [ ] Severity levels (error, warning, info)
- [ ] Auto-fix capability per rule (infrastructure exists, rules need
  implementation)

## Parser

### Block parser replacement

Develop the replacement on the `block-parser` branch behind
`experimental-block-parser`. Switch all production entry points in one cutover
once the replacement meets the gates below. See the [prototype
measurements](benches/PERFORMANCE.md#experimental-block-planner) for the
starting point.

Before the cutover, rerun `compare_block_parsers` in release mode after each
major parser change or completed roadmap item. Use the same machine, documents,
and parser options. Record the median and p95 for full parses and incremental
edits for both engines, along with any files that did not reach timing. Compare
the results with the previous checkpoint to spot regressions.

- [x] Build a block-planning prototype and measure full parses and chained edits
  on real CommonMark and Quarto documents with identical CSTs and
  diagnostics.
- [x] Thread resolved project options through both engines. Start with Quarto
  project configs that override extension defaults. Test enabled and
  disabled constructs, dialect selection, and Pandoc compatibility settings.
  Add an extension-heavy Quarto document from the existing benchmark corpus.
- [x] Port the first mixed list and block quote slice for CommonMark and Quarto.
  Plan continuation, interruption, and finalization before CST emission.
  Check source, CST, and diagnostic parity for the covered cases.
- [x] Finish CommonMark list and block quote planning. Cover blank-line
  ownership, marker and indentation edge cases, lazy continuation, and
  interruption by core blocks. Pin newly supported spec examples.
- [x] Finish Pandoc list and block quote planning. Cover fancy and example
  markers, blank-line and indentation extensions, and
  compatibility-dependent sublists. Move simple lists onto the shared
  planner once both dialects preserve their existing CSTs.
- [x] Port definition lists and footnote bodies. Cover nested blocks and the
  lines that end each body, and pin the CST with Pandoc fixtures.
- [x] Port grid tables, including nested content and compatibility-dependent
  cell compacting. Recheck the default Quarto benchmark documents.
- [x] Port Pandoc simple and multiline tables. Check caption placement and table
  boundaries inside containers against Pandoc-native fixtures.
- [x] Port Pandoc HTML blocks. Check raw HTML, Markdown inside HTML, and open
  and close tag boundaries inside lists and block quotes.
- [x] Port Pandoc line blocks, title blocks, and raw TeX blocks. Check each
  construct with its extension enabled and disabled.
- [x] Port display math and fenced math. Check block boundaries, lossless
  emission, and diagnostics across the dialects that support them.
- [x] Enable the Pandoc, R Markdown, and MultiMarkdown flavors in the
  replacement. Check their flavor defaults and port any remaining
  flavor-specific metadata or block rules.
- [x] Enable GFM and Jupyter. Cover alerts, task items, and notebook-specific
  block handling with focused parity fixtures.
- [x] Enable Hugo and mdsvex. Cover block shortcodes and Svelte blocks with
  their respective flavor fixtures.
- [x] Port MyST directives, targets, and other MyST block rules. Check directive
  body and closing-fence behavior against the MyST fixtures.
- [x] Port VitePress containers and alert handling. Check nested containers,
  code fences, and unclosed containers.
- [x] Finalize the block-to-inline handoff. Have the planner resolve block
  boundaries and pass finalized content ranges to inline parsing. Remove
  redundant boundary checks and scans, and preserve source prefixes during
  CST emission. Pin the Pandoc case where a backtick line closes an inline
  code span rather than opening a fenced block.
- [x] Sweep the golden suites and CommonMark and Pandoc conformance for lossless
  source, CST, and diagnostic parity. Check resolved extension overrides and
  compatibility targets. Verify intentional differences against the upstream
  reference and pin them with fixtures.
- [x] Run full-parse parity on representative projects for each flavor. Record
  unsupported constructs and divergences by file and source offset, then
  close them in focused slices before the cutover. See the [project parity
  checkpoint](benches/PERFORMANCE.md#project-full-parse-parity-checkpoint).
- [x] Gate incremental correctness with chained edits and seeded fuzzing on the
  shared reparser. Check full-parse equivalence, diagnostics, subtree
  identity, fallback behavior, and fragment work.
- [x] Run the release throughput, incremental latency, and LSP gates using the
  same documents and resolved options for both engines. Review the completed
  container rules and record whether the planner simplifies them. See the
  [pre-cutover
  checkpoint](benches/PERFORMANCE.md#pre-cutover-performance-checkpoint) for
  the incremental gate failures.
- [x] Preserve source in nested containers. The unfinished Quarto fence that
  starts with `- > -` followed by a space and three backticks stays plain
  text until a closing fence appears. The Hugo definition
  `Term\n: <div>\n- item\n</div>\n` emits the marker once. A chained edit
  regression checks incremental parsing as the fence opens and closes.
- [x] Preserve the public `ParserOptions` contract when callers set flavor and
  dialect independently. Cover those options through the document and
  fragment APIs, including parses with cached reference definitions.
- [x] Move the remaining Pandoc HTML subparses onto the planner. Cover lifted
  Markdown bodies, content after a closing tag, and the bounded probe for
  trailing lines. Preserve reference labels, source prefixes, and container
  boundaries. Trace these paths to verify they use the planner throughout.
- [x] Run the workspace suite in a temporary checkout with the planner behind
  the normal document and fragment APIs and the incremental reparser.
  Resolve the remaining regressions in table and quote boundaries, list-item
  metadata, and the Setext heading that changes the empty-list-item lint
  diagnostic. Review CST and formatter changes against the existing behavior
  and the upstream dialect reference.
- [x] Investigate the planner's incremental timing misses before cutover. Find
  why the Pandoc manual's late edit takes longer and why the scattered
  four-change edit costs more than a full parse. Use absolute edit latency
  alongside speedup ratios when setting the thresholds. Preserve the
  correctness, reuse, and fallback checks. See the [incremental timing
  follow-up](benches/PERFORMANCE.md#incremental-timing-follow-up).
- [ ] Return a lossless tree for unfinished or unclaimed nested content. The
  planner returns `Unsupported` for a GFM footnote with an unclosed code
  fence, the Hugo definition `Term\n: ---\n`, and the Quarto quoted div
  `> ::: note\n>   \t> x\n> :::\n`. Preserve container boundaries and check
  full-parse equivalence as edits open and close the footnote fence.
- [ ] Build the document's reference label set from recognized definition blocks
  and reuse it across full parses, the Salsa cache, and incremental
  fragments. In CommonMark, `[link][local]\n\n- [local]: /target\n` resolves
  in an uncached planner parse but stays literal with the current cached
  set. The scanner also accepts definition-shaped lines inside code fences.
  Keep explicit caller-supplied label sets authoritative.
- [ ] In one cutover, route the parser API, CLI, formatter, linter, LSP, and
  WASM through the replacement, including the formatter's direct fragment
  parses. Remove the old engine, comparison feature, and dual-engine
  dispatch. Promote the reviewed planner snapshots and formatter
  expectations to the standard golden suites. Keep focused regressions and
  rerun workspace checks, the WASM target check, conformance, and release
  benchmarks after the switch.

#### Follow-up cleanup

- [ ] Share fence termination and literal fallback rules between document and
  container dispatch where the dialect semantics agree. Keep container
  ownership in the frame stack and preserve deferred CST emission.
- [ ] Use the inline lexer's escape and opaque-span rules when deciding whether
  a bare Pandoc backtick line closes a code span. An escaped backtick run in
  prose can currently cause both engines to absorb a fenced code block into
  the paragraph. Check the block boundary against Pandoc and retain coverage
  for genuine multiline code spans.
- [ ] Preserve diagnostics from lifted Pandoc HTML bodies and map their ranges
  back to the original document, including container prefixes. For example,
  malformed YAML with `title: [bad` reports an error at document root, but
  both engines drop that error when the YAML block is inside a lifted
  `<div>`.
- [ ] Pass the parsed MyST directive opener from document dispatch to the
  container planner so it can reuse the opening-line decision.
- [ ] Skip the inline executable-code probe when both execution extensions are
  disabled. Investigate reusing code-span recognition between the inline IR
  and CST emission while preserving attribute and delimiter behavior.

### Issues

Note any known parser issues here.

- [ ] Honor `lists-without-preceding-blankline` when a list interrupts prose.
  With the extension enabled, both Panache engines keep `Intro` followed by
  `- Item` in one paragraph, including when both lines have quote markers.
  Pandoc 3.14 opens a list in both cases with
  `pandoc -f markdown+lists_without_preceding_blankline -t native`.

- [ ] Stop letting `pandoc_ast.rs` drift into a second-stage parser. Load-
  bearing byte-walkers (`split_html_block_by_tags`, `parse_pandoc_blocks`
  and the refs/heading-id reparse helpers) re-tokenize source the CST should
  already encode. This violates the single-pass invariant in `AGENTS.md` and
  hides structural decisions from downstream consumers (linter, salsa, LSP,
  formatter) which all walk the CST, not the projector. The guiding
  principle: when the parser computes a structural fact during its single
  pass, it must emit that fact into the CST (wrapping existing source bytes,
  `HTML_ATTRS`-style --- never synthetic tokens) instead of forcing the
  projector to recompute it. Each bucket below is its own bounded step,
  verified against pandoc-native + CommonMark (both must stay byte-identical
  or improve).

- [ ] `prepare_yaml_content` is still worth a second look now that the indent
  gate landed: the dispatcher reaches `detect_prepared` for the same line
  2-3 times per parse (via `continuation.rs`'s re-detection), so the gate is
  recomputed for content it has already seen. A per-parse memo would
  collapse that, but it needs parse-scoped storage (a thread-local cache
  would retain green trees across parses and would also flatter the
  benchmark, which reuses one process).

- [x] Fix the CST placement of a restricted ordered marker after an outdented
  mixed-style list. Reproducer (with `\n` denoting newlines):
  `+ outer\n  1. nested\n    1) deep\n  2. following\n`. The trailing
  `2. following` now belongs to a `Plain` block of the outer bullet item,
  matching Pandoc. Parser and formatter fixtures pin this placement, with
  focused parser tests for quoted and deeper variants.

### Incremental Parsing

The LSP splices its tree off the previous parse through a four-tier ladder ---
token, region, section window, suffix window --- in
`crates/panache-parser/src/parser/reparse.rs`. The architecture and the reason
behind every guard live with the code: that module's doc carries the ladder and
the guard catalogue, `docs/development/lsp.qmd` the host side, and
`benches/lsp_incremental.rs` the measurements. The multi-session roadmap that
built it is finished; what follows is only what it left open.

**Governing invariant:** a successful reparse yields a green tree and
syntax-error vector byte-identical to a full parse of the edited text, enforced
by a `cfg(debug_assertions)` oracle on every reparse. Every guard failure bails
to a full parse --- never an error, never a best effort. A divergence is fixed
by adding a bail, never by relaxing an oracle assert.

**Gates before touching any of this:** `task bench:lsp` (both bench gates,
release, default iteration count --- a shortened run measures sampling noise),
`PANACHE_FUZZ_ITERS=20 cargo test -p panache-parser --test incremental_fuzz`,
and the workspace suite with `PANACHE_INCREMENTAL_PARSING` forced both ways.
Speedup floors are calibrated \~5% under the lowest of three runs on an idle
machine; a floor set against a loaded one produces a gate that fails later for
no reason.

#### Cost ceilings

- [x] **Defer `refdef_set`'s whole-document scan until reparse fallback.** A
  successful reparse proves its edit cannot change a reference definition,
  so it retains the previous set; only a declined attempt scans before the
  full parse.

- [x] **`diff_edit` re-derives an edit the LSP already knows.** Carry the
  coalesced edit through the reparse side channel instead of walking both
  whole texts before every attempt.

- [x] **Share `BlockParserRegistry` across parses.** `Parser` now borrows one
  lazily initialized process-wide registry instead of allocating and
  populating a vector of 27 boxed parser trait objects on every parse. The
  expected small-region exemption still does not pay: with a 4 KiB
  always-try floor, `multi_change_utf16_4` measured 8.27 us against a 3.85
  us full parse, and `multi_change_small_4` measured 97.38 us against 44.28
  us. The fractional guard therefore remains in force for small documents
  too.

- [ ] **The write-phase medium row is only break-even.** `large_authoring.qmd`
  measures 1.05x end to end (`benches/lsp_write_phase.rs`) where
  `benches/lsp_incremental.rs` splices the same document at 4.0x. The two
  edit different positions --- 4/5 of the way through against line 60 --- so
  the gap is either a shape the region tier declines at that position or
  host-side work only the end-to-end bench includes. Worth finding out
  which, because the end-to-end number is the one a user feels. Reproduce
  both measurements on the same revision, sweep edit positions, and profile
  the slower cases. Record which reparse tier succeeds or why parsing falls
  back, then separate parser cost from the surrounding LSP work before
  choosing an optimization. Prioritize this investigation over further
  tuning of the already-fast small-document request paths.

#### Tier coverage

- [ ] **Widen the token tier.** It answers only an edit strictly inside a plain
  `TEXT` token of a top-level `PARAGRAPH`. Deferred and still open: edits
  that touch a token boundary (needs join probes), non-`TEXT` leaf kinds,
  and `PLAIN` / heading-content / code-body parents. Each is a decline today
  that a keystroke could have.

- [ ] **Nested-container regions.** Regions are restricted to top-level
  `DOCUMENT` children, because a fragment lifted out of a list item or a div
  needs a fragment entry point carrying container stack, open fences, and
  refdef scope --- fatou records the same lesson. `ParseOrigin` is the
  degenerate top-level case of exactly that entry point, so the shape to
  generalize already exists.

- [ ] **The long-range pairing guard is coarse.** `long_range_pairing_lines`
  declines whenever the region's fence, div, math, comment, or bare `-`/`=`
  rule lines differ before and after the edit --- sound, but it refuses
  every edit that so much as retypes a fence. A precise version would ask
  the *old tree* whether a candidate line actually parsed as a delimiter,
  which is the check `prefix_fence_state_is_stable`'s parity heuristic also
  wants.

- [ ] **The retained-`DEFINITION_LIST` guard is coarse** in the same way.
  Definition items merge into one list node across blank lines, and the
  marker that opens the merging item need not lead the window, so the guard
  pairs a retained `DEFINITION_LIST` with a `:`/`~` marker line *anywhere*
  in the window (`has_definition_marker_line`) and declines. A precise
  version would bound the reach at the first window block that cannot belong
  to a definition list --- a heading or a fence breaks the chain --- but
  deciding that textually is re-implementing the block parser, so it wants
  the same ask-the-old-tree treatment as the item above. Pinned by
  `definition_marker_suffix_after_a_retained_definition_list` and
  `definition_list_grown_below_a_retained_definition_list`.

### Coverage

This section tracks implementation status of Pandoc Markdown features based on
the spec files in `assets/pandoc-spec/`.

### Block-Level Elements

### Paragraphs ✅

- [x] Basic paragraphs
- [x] Paragraph wrapping/reflow
- [x] Extension: `escaped_line_breaks` (backslash at line end)

### Headings ✅

- [x] ATX-style headings (`# Heading`)
- [x] Setext-style headings (underlined with `===` or `---`)
- [x] Heading identifier attributes (`# Heading {#id}`)
- [x] Extension: `blank_before_header` - Require blank line before headings
  (default behavior)
- [x] Extension: `header_attributes` - Full attribute syntax
  `{#id .class key=value}`
- [x] Extension: `implicit_header_references` - Auto-generate reference links

### Block Quotations ✅

- [x] Basic block quotes (`> text`)
- [x] Nested block quotes (`> > nested`)
- [x] Block quotes with paragraphs
- [x] Extension: `blank_before_blockquote` - Require blank before quote (default
  behavior)
- [x] Block quotes containing lists
- [x] Block quotes containing code blocks

### Lists 🚧

- [x] Bullet lists (`-`, `+`, `*`)
- [x] Ordered lists (`1.`, `2.`, etc.)
- [x] Nested lists
- [x] List item continuation
- [x] Complex nested mixed lists
- [x] Extension: `fancy_lists` - Roman numerals, letters `(a)`, `A)`, etc.
- [ ] Extension: `startnum` - Start ordered lists at arbitrary number (low
  priority, if we even should support this)
- [x] Extension: `example_lists` - Example lists with `(@)` markers
- [x] Support Pandoc 3.11's `(1@label)` example-list counter resets, including
  CST markers, numbering, and reference resolution. Gate recognition at 3.11
  so older targets retain paragraph text. See the [3.11 release
  notes](https://pandoc.org/releases.html#pandoc-3.11-2026-08-28).
- [x] Extension: `task_lists` - GitHub-style `- [ ]` and `- [x]`
- [x] Extension: `definition_lists` - Term/definition syntax

### Code Blocks

- [x] Fenced code blocks (backticks and tildes)
- [x] Code block attributes (language, etc.)
- [x] Indented code blocks (4-space indent)
- [x] Extension: `fenced_code_attributes` - `{.language #id}`
- [x] Extension: `backtick_code_blocks` - Backtick-only fences
- [x] Extension: `inline_code_attributes` - Attributes on inline code

### Horizontal Rules

- [x] Basic horizontal rules (`---`, `***`, `___`)

### Fenced Divs

- [x] Basic fenced divs (`::: {.class}`)
- [x] Nested fenced divs
- [x] Colon count normalization based on nesting
- [x] Proper formatting with attribute preservation
- [x] Top-level indented lone `:::` diverges from pandoc. Panache accepted up to
  3 leading spaces on a closing fence, so `::: outer\ntext\n  :::` closed
  the div; pandoc instead treats the indented `:::` as paragraph text and
  leaves the div implicitly closed at EOF (`Str ":::"`). Fixed by tracking
  the opener's indent on `Container::FencedDiv` and rejecting a closer more
  indented than its opener in `FencedDivCloseParser` (scoped to the no-list
  frame so the #439 in-list handling is untouched). Surfaced 2026-07-28
  while fixing #439.
- [ ] Nested fenced divs inside a list item are mis-parsed: the outer div is
  left unclosed and its trailing `:::` becomes stray text, which surfaces as
  a `stray-fenced-div-markers` lint false positive (e.g.
  `docs/authoring/markdown-basics.qmd`). Minimal repro: a `- -` nested list
  whose inner item opens a `pad` div, contains a fully closed `light` div,
  then a trailing `:::` to close `pad`. Pandoc closes both divs
  (`Div .pad [ Div .light ]`); panache leaves `pad` open and strays the
  closer. Surfaced 2026-08 in the quarto-web triage.

### Tables

- [x] Extension: `simple_tables` - Simple table syntax (parsing complete,
  formatting deferred)
- [x] Extension: `table_captions` - Table captions (both before and after
  tables)
- [x] Extension: `pipe_tables` - GitHub/PHP Markdown tables (all alignments,
  orgtbl variant)
- [x] Extension: `multiline_tables` - Multiline cell content (parsing complete,
  formatting deferred)
- [x] Extension: `grid_tables` - Grid-style tables (parsing complete, formatting
  deferred)

### Line Blocks

- [x] Extension: `line_blocks` - Poetry/verse with `|` prefix

### Inline Elements

#### Emphasis & Formatting

- [x] `*italic*` and `_italic_`
- [x] `**bold**` and `__bold__`
- [x] Nested emphasis (e.g., `***bold italic***`)
- [x] Overlapping and adjacent emphasis handling
- [x] Extension: `intraword_underscores` - `snake_case` handling
- [x] Extension: `strikeout` - `~~strikethrough~~`
- [x] Extension: `superscript` - `^super^`
- [x] Extension: `subscript` - `~sub~`
- [x] Extension: `bracketed_spans` - Small caps `[text]{.smallcaps}`, underline
  `[text]{.underline}`, etc.

#### Code & Verbatim

- [x] Inline code (`code`)
- [x] Multi-backtick code spans (\`\`\`\`\`)
- [x] Code spans containing backticks
- [x] Proper whitespace preservation in code spans
- [x] Fenced code blocks (\`\`\` and \~\~\~)
- [x] Indented code blocks

#### Links

- [x] Inline links `[text](url)`
- [x] Automatic links `<http://example.com>`
- [x] Nested inline elements in link text (code, emphasis, math)
- [x] Reference links `[text][ref]`
- [x] Extension: `shortcut_reference_links` - `[ref]` without second `[]`
- [x] Extension: `link_attributes` - `[text](url){.class}`
- [x] Extension: `implicit_header_references` - `[Heading Name]` links to header

#### Images

- [x] Inline images `![alt](url)`
- [x] Nested inline elements in alt text (code, emphasis, math)
- [x] Reference images `![alt][ref]`
- [x] Image attributes `![alt](url){#id .class key=value}`
- [x] Extension: `implicit_figures`

#### Math

- [x] Inline math `$x = y$`
- [x] Display math `$$equation$$`
- [x] Multi-dollar math spans (e.g., `$$$ $$ $$$`)
- [x] Math containing special characters
- [x] Extension: `tex_math_dollars` - Dollar-delimited math

#### Footnotes

- [x] Inline footnotes `^[note text]`
- [x] Reference footnotes `[^1]` with definition block
- [x] Extension: `inline_notes` - Inline note syntax
- [x] Extension: `footnotes` - Reference-style footnotes

#### Citations

- [x] Extension: `citations` - `[@cite]` and `@cite` syntax with complex key
  support

- [x] Pandoc `notAfterString` for bare `@key`: a citation glued to a preceding
  word character is literal text, not a citation (`word@key`,
  `user@example.com`, `違法編訂@jzkhl`). Handled at the shared detection
  site via a char-before-`@` check (alphanumeric or `.` suppresses); the
  `-@` suppress-author form is exempt. Backs the `unspaced-citation` lint
  rule. Closes #448.

- [x] `notAfterString` delimiter-adjacent corner: a bare `@key` glued to a
  *resolved closing emphasis/strong delimiter* is now suppressed to match
  pandoc (`*em*@key` and `**strong**@key` are `Emph`/`Strong` +
  `Str "@key"`). The IR consults the emphasis pass's result when building
  the construct plan (`demote_bare_citation_after_emphasis_closer`), keying
  off resolved closers only, so `*@key*` (opener) and `*em*-@key`
  (suppress-author) keep the citation. No extra scan: the correction reads
  already-computed delimiter state rather than re-classifying.

- [ ] `unspaced-citation` covers citations only. A crossref glued to a word
  (`x@fig-plot`) is likewise left as text by the parser but not flagged by
  the rule; extend it to crossref keys (gated on `quarto_crossrefs`) as a
  follow-up.

#### Spans

- [x] Extension: `bracketed_spans` - `[text]{.class}` inline
- [x] Extension: `native_spans` - HTML `<span>` elements with markdown content

### Metadata & Front Matter

#### Metadata Blocks

- [x] Extension: `yaml_metadata_block` - YAML frontmatter
- [x] Extension: `pandoc_title_block` - Title/author/date at top

### Raw Content & Special Syntax

#### Raw HTML

- [x] Extension: `raw_html` - Inline and block HTML
- [x] Extension: `markdown_in_html_blocks` - Markdown inside HTML blocks

#### Raw LaTeX

- [x] Extension: `raw_tex` - Inline LaTeX commands (`\cite{ref}`,
  `\textbf{text}`, etc.)
- [x] Extension: `raw_tex` - Block LaTeX environments
  (`\begin{tabular}...\end{tabular}`)
- [x] Extension: `latex_macros` - Expand LaTeX macros (conversion feature, not
  formatting concern)

#### Other Raw

- [x] Extension: `raw_attribute` - Generic raw blocks `{=format}`

### Escapes & Special Characters

#### Backslash Escapes

- [x] Extension: `all_symbols_escapable` - Backslash escapes any symbol
- [x] Extension: `angle_brackets_escapable` - Escape `<` and `>`
- [x] Escape sequences in inline elements (emphasis, code, math)

#### Line Breaks

- [x] Extension: `escaped_line_breaks` - Backslash at line end = `<br>`

### Non-Default Extensions (Future Consideration)

These extensions are **not enabled by default** in Pandoc and are lower priority
for initial implementation.

#### Non-Default: Alerts

- [ ] Match Pandoc 3.12's `alerts` changes: recognize marker keywords without
  regard to case, and include the `alert` class in exported Divs. Gate these
  changes at 3.12, preserve GFM's marker rules, and teach the AST projector
  to export `ALERT` nodes. The default Pandoc corpus does not enable this
  extension. See the [3.12 release
  notes](https://pandoc.org/releases.html#pandoc-3.12-2026-09-27).

#### Non-Default: Emphasis & Formatting

- [x] Extension: `mark` - `==highlighted==` text (non-default)

#### Non-Default: Links

- [x] Extension: `autolink_bare_uris` - Bare URLs as links (non-default)
- [x] Extension: `mmd_link_attributes` - MultiMarkdown link attributes
  (non-default)

#### Non-Default: Math

- [x] Extension: `tex_math_single_backslash` - `\( \)` and `\[ \]` (non-default,
  enabled for RMarkdown)
- [x] Extension: `tex_math_double_backslash` - `\\( \\)` and `\\[ \\]`
  (non-default)
- [x] Extension: `tex_math_gfm` - GitHub Flavored Markdown math (non-default)

#### Non-Default: Metadata

- [x] Extension: `mmd_title_block` - MultiMarkdown metadata (non-default)

#### Non-Default: Headings

- [x] Extension: `mmd_header_identifiers` - MultiMarkdown style IDs
  (non-default)

#### Non-Default: Lists

- [x] Extension behavior: lists can start without a preceding blank line
  (non-default compatibility behavior).
- [x] Add explicit extension-gated handling/config semantics for
  `lists_without_preceding_blankline`.
- [x] Extension behavior: four-space list indentation rules are supported in
  compatibility mode.
- [x] Add explicit extension-gated handling/config semantics for
  `four_space_rule`.

#### Non-Default: Line Breaks

- [x] Extension: `hard_line_breaks` - Newline = `<br>` (non-default)
- [ ] Extension: `ignore_line_breaks` - Ignore single newlines (non-default)
- [x] Extension: `east_asian_line_breaks` - Smart line breaks for CJK
  (non-default)

#### Non-Default: GitHub/CommonMark

- [x] Extension: `alerts` - GitHub/Quarto alert/callout boxes (non-default)
- [x] Extension: `emoji` - `:emoji:` syntax (non-default)
- [x] Extension: `wikilinks_title_after_pipe` - `[[url|title]]` (opt-in; no
  flavor default)
- [x] Extension: `wikilinks_title_before_pipe` - `[[title|url]]` (opt-in; no
  flavor default)

#### Non-Default: Quarto-Specific

- [x] Quarto executable code cells with output
- [x] Quarto cross-references `@fig-id`, `@tbl-id`

#### Non-Default: RMarkdown-Specific

- [x] RMarkdown code chunks with output
- [x] Bookdown-style references (`\@ref(fig-id)`, etc.)

#### Non-Default: Other

- [ ] Extension: `abbreviations` - Abbreviation definitions (non-default)
- [ ] Extension: `attributes` - Universal attribute syntax (non-default,
  commonmark only)
- [ ] Extension: `gutenberg` - Project Gutenberg conventions (non-default)
- [ ] Extension: `markdown_attribute` - `markdown="1"` in HTML (non-default)
- [ ] Extension: `old_dashes` - Old-style em/en dash parsing (non-default)
- [ ] Extension: `rebase_relative_paths` - Rebase relative paths (non-default)
- [ ] Extension: `short_subsuperscripts` - MultiMarkdown `x^2` style
  (non-default)
- [ ] Extension: `sourcepos` - Include source position info (non-default)
- [ ] Extension: `space_in_atx_header` - Allow no space after `#` (non-default)
- [x] Extension: `spaced_reference_links` - Allow space in `[ref] [def]`
  (non-default)

### Won't Implement

- Format-specific output conventions (e.g., `gutenberg` for plain text output)

## Formatter

- [x] Fix duplicated blockquote prefixes in list content under
  `wrap = "preserve"`. Minimal reproducer: `> - outer\n>   continuation\n`
  becomes `> - outer\n>   >   continuation\n` on the first pass and changes
  again on the second. Confirmed on `20c50f1e`, before the restricted-marker
  outdent fix.

## Additional Markdown flavors

### mdsvex / Svelte-flavored Markdown

MVP support for [mdsvex](https://mdsvex.pngwn.io) (`.svx`, `.svelte.md`). mdsvex
(≤0.12.x) builds on `remark-parse@8`, whose options default to `gfm: true`, so
tables, strikethrough, bare autolinks, and task lists work with **no plugins**
(confirmed by the getting-started example and real plugin-free
`svelte.config.js` setups; `remark-gfm` is only for modern remark). So
`Flavor::Mdsvex` is a CommonMark-*dialect* flavor with the GFM extension set +
`raw_html` + `yaml_metadata_block` + `svelte-template`, minus the extras mdsvex
does not enable by default (footnotes, math, emoji, alerts). The `{...}`
attribute "collision" with Pandoc syntax evaporates because the CommonMark
dialect leaves every attribute extension (`header_attributes`,
`bracketed_spans`, `fenced_divs`, `raw_attribute`) off, so `{` is free for
Svelte. `svelte-template` is off for every other flavor (zero behavior change
elsewhere).

- [x] MVP: `Flavor::Mdsvex` + `svelte-template` extension; `.svx`/`.svelte.md`
  detection; CLI/WASM/schema surfaces.

- [x] Opaque, sigil-distinguished inline spans (`SVELTE_BLOCK_LOGIC` for
  `{#…}`/`{:…}`/`{/…}`, `SVELTE_TAG` for `{@…}`, `SVELTE_EXPRESSION` for
  `{expr}`), content preserved verbatim. Balanced-brace scan reused from the
  shortcode parser. Parser golden + formatter golden + unit tests landed.

- [x] **Tier 2: block-level `{#if}`/`{#each}` pairing.** Standalone Svelte spans
  (block logic `{#if}`/`{:else}`/`{/each}`, tags `{@html}`, and expressions
  `{expr}`) that occupy a whole line are now emitted as an opaque
  `SVELTE_BLOCK` leaf block (mirroring the MyST leaf-block pattern) that
  acts as a block boundary. This fixes the prior quirk where a lone-span
  paragraph adjacent to a *tight* list (no blank line) got joined onto one
  line and its inner whitespace collapsed. The equivalent quirk for Quarto
  shortcode lines (`{{< ... >}}`) is still a separate pre-existing issue and
  is not addressed here.

- [ ] **Tier 3: format the JS/Svelte inside spans** (prettier-plugin-svelte
  territory). Likely out of scope.

- [ ] String-literal-aware brace matching: a `}` inside a JS string (`{ "}" }`)
  can terminate a span early (depth-counting only). Lossless fallback
  (literal `{`), but a real Svelte tokenizer would fix it.

- [ ] AST wrappers (`syntax/svelte.rs`), LSP semantic tokens, and lint rules for
  Svelte constructs.

### MyST

MyST (`mystmd.org`, `myst-parser`) support, modeled the same way as mdsvex: a
CommonMark-*dialect* flavor whose `myst_defaults` enables MyST-specific
extensions (`myst-directives`, `myst-roles`, `myst-targets`, `myst-comments`,
`myst-block-breaks`) plus the GFM-superset rules `myst-parser` turns on
(`pipe-tables`, `footnotes`, `yaml-metadata-block`). Behavior is gated on those
extension flags, never on `Flavor::Myst` directly, so other flavors can borrow
the same shapes. Markup extras (`myst-colon-fence`, `myst-substitutions`,
dollar-math, deflists, ...) stay opt-in.

- [ ] **LSP semantic tokens for MyST.** Wrapper-driven classification of
  directive/role names, target labels, and substitution names. Depends on
  the AST wrappers.

- [ ] **Lint rules for MyST constructs.** Gate on the `myst-*` extension flags
  (never `Flavor::Myst` directly), via the `add-lint-rule` skill. Start with
  `undefined-references` (role target resolves to a `MystTarget`) and an
  unknown-directive/role check. Depends on the AST wrappers.

  ## Panache 3.0.0

  This section tracks the 3.0.0 release and what breaking changes we have
  planned for it.

  - [ ] Make semantic break wrap mode line width-aware. Current users would need
    `line-width = 0` to preserve the old behavior.

## Documentation site

- [ ] Split the layout catalog in `docs/guide/formatting.qmd` into focused
  reference pages, leaving the formatting workflow in the guide. Preserve
  existing URLs and anchors.
- [ ] Separate editor recipes in `docs/guide/lsp.qmd` from its capability and
  protocol catalog. Keep editor setup in Guide and detailed capability
  lookup in Reference; retain implementation discussions in Development.
- [ ] Consolidate the configuration walkthrough in `docs/guide/configure.qmd`
  and the detailed reference in `docs/reference/configuration.qmd`. Keep
  discovery and setup recipes in the guide, and option specifications in the
  reference, preserving the existing section links when moving content.
- [ ] Consolidate external-tool examples across formatting, linting, and
  configuration pages. Link to the generated preset references for command
  and language lists instead of maintaining duplicate catalogs.
