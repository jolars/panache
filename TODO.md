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

### Block parsing

#### Consolidate container boundary decisions

Frame matching, multiline lookahead, and CST emission can interpret the same
container prefix differently. The formatter sometimes has to recover which
columns belong to the payload. Resolve the owning frame and the split between
prefix and payload together. Keep the frame stack, deferred emission, and
lossless CST.

- [x] **Share the closer scan.** Document and container dispatch use the same
  scanner with their own continuation rules. For an indented lazy backtick
  fence in nested Pandoc quotes, the closer can select the owning quote.
  Quoted Pandoc fences get their own indentation from the typed CST.

- [x] **Pin fenced code boundaries.** Use the parser and formatter golden suites
  to cover ordinary fences at the document root, in lists, and in block
  quotes. Vary which lines carry quote markers, how the fence ends, and how
  tabs cross the container indent. Include a quoted list with hashpipe YAML.
  Check block structure against Pandoc native output and cmark HTML. The
  nested quote fixtures pin both an unmarked closer in the outer quote and a
  marked closer in the inner quote. [Inner quote
  fixture](tests/fixtures/cases/pandoc_nested_quote_lazy_fence_marked_closer/input.md)

- [x] **Share planning for ordinary fences.** Document and simple list and quote
  dispatch share the fence plan. CommonMark accepts an unclosed fence up to
  the owning frame's boundary. Pandoc requires a closer and can accept lazy
  lines. Emission reuses the continuation prefixes for these fences.

- [x] **Extend the plan to other container stacks.** Reuse the resolved prefix
  for alternating lists and quotes, body containers, and VitePress fences.
  Carry the prefix selected by lazy Pandoc quote ownership into emission.

- [x] **Carry the prefix split through to formatting.** Preserve source prefix
  bytes in the CST and expose the payload through typed code block helpers.
  Account for a tab's remaining payload columns when it crosses a prefix
  boundary. Remove the superseded closer scans and formatter indentation
  inference covered by this path.

- [ ] **Verify each slice.** Check CST losslessness, Pandoc and CommonMark
  conformance, formatter idempotency, and equivalence between incremental
  and full parses. Measure release parse throughput and editor latency. The
  change should retire the duplicate scans or formatter inferences that
  handled the same decisions. [Performance guide](benches/PERFORMANCE.md)

- [x] **Apply the same approach to list and quote interruptions.** Once the
  fence slice passes, resolve whether a line continues the paragraph, opens
  a sibling item, or starts a block in an enclosing frame before committing
  the transition. Start with lazy quote lines that change list marker type
  and list boundaries following unfinished display math.

- [x] Reuse fence plans from Pandoc's parent-frame and lazy footnote and
  definition-body lookahead. Both run their own closer scans before dispatch
  plans the fence.

- [x] Share closer and prefix planning for fenced math across body containers,
  alternating lists and quotes, and simple list and quote stacks.

### Issues

Note any known parser issues here.

- [x] Honor `lists-without-preceding-blankline` when a list interrupts prose at
  the document root or on a marked line in a block quote.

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

- [x] **Reuse reference labels across safe splices.** A full parse collects
  labels from recognized definitions.

- [x] **`diff_edit` re-derives an edit the LSP already knows.** Carry the
  coalesced edit through the reparse side channel instead of walking both
  whole texts before every attempt.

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
- [x] Treat a top-level closing fence indented past its opener as literal text,
  matching Pandoc.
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

## Semantic preservation audit

The audit at `b87abfc3` confirmed 39 minimized differences between the reference
parse of the original input and of Panache's first formatted pass. It used cmark
0.31.2 for CommonMark and Pandoc 3.14 for Pandoc Markdown. On `e9f0a6d2`, 10
cases preserved their reference output and 29 still differed. The [exact inputs
and case names](.github/nightly-audit/semantic-cases.jsonl) are replayed by the
nightly audit. Use the named flavor and default formatting settings unless the
finding specifies a different setting.

### CommonMark

- [x] Preserve link titles that contain double quotes when converting the title
  delimiters. The invalid output rendered the whole link as text
  (`link-title`).
- [x] Preserve tilde fences when a backtick in the info string would make a
  backtick fence invalid (`fence-info`).
- [ ] Keep a list with a blockquote item and a plain sibling tight. Inserting a
  blank line adds a paragraph wrapper to the plain item
  (`quote-list-tightness`).
- [ ] Keep a list with a fenced code block inside one item tight. Inserting a
  blank line wraps text in both items in paragraphs
  (`structural-list-tightness`).
- [x] Preserve nested emphasis. Formatting `*_x_*` emitted `**x**`, which cmark
  reads as strong emphasis (`nested-emphasis`).
- [ ] Preserve indented `#` text after a hard break. Dedenting it creates a
  heading and leaves a literal backslash in the paragraph
  (`hard-break-indented-heading`). The same input changes structure in a
  Jupyter Markdown cell.
- [ ] Preserve indented `>` text after a hard break. Dedenting it creates a
  blockquote and leaves a literal backslash in the paragraph
  (`hard-break-indented-blockquote`).
- [ ] Preserve the hard break when a literal backslash precedes the two spaces
  that mark it (`hard-break-literal-backslash`).
- [x] Keep a multiline Setext heading when its emphasis spans physical lines.
  ATX conversion split the heading into a heading and prose
  (`multiline-setext-emphasis`).
- [x] Preserve punctuation in shortcut references so `[x*]` still resolves to
  its definition (`punctuated-reference`).
- [ ] Resolve caret-prefixed shortcut labels in CommonMark. Escaping both
  `[^x]: /u` and `[^x]` turns the link and definition into prose
  (`caret-reference`).
- [ ] Keep the prose `2. y` after a reference definition from becoming an
  ordered list when the formatter inserts a blank line
  (`def-followed-by-ordered-marker`).
- [ ] Keep the prose `---` after a reference definition from becoming a thematic
  break (`def-followed-by-underline`).
- [ ] Keep indented `#` prose after a reference definition from becoming a
  heading (`def-followed-by-indented-heading`).
- [ ] Preserve the literal text of a multiline code span. Formatting adds a
  space to the content read by cmark (`multiline-code-span`).
- [ ] Decide whether default tab normalization should apply to literal code
  spans. It changes tab bytes to spaces. The preserve setting retains the
  tab (`literal-code-tab`).
- [ ] Preserve a multiline code span's content inside a blockquote with
  `wrap = "preserve"`. Adding the missing quote marker removes a space from
  the span (`multiline-code-span-containers`).

### Pandoc

- [ ] Preserve a multiline code span's content inside a blockquote. Joining the
  lines adds a space to the span (`multiline-code-span-containers`).
- [x] Preserve punctuation in shortcut references so `[x*]` still resolves to
  its definition (`punctuated-reference`).
- [x] Resolve a footnote reference immediately after its definition. Formatting
  treated the reference as part of the definition, dropping the note
  (`footnote-no-blank`).
- [ ] Preserve a Setext heading whose text starts with an ordered list marker.
  ATX conversion places the heading inside an ordered list
  (`hashtag-after-order-setext`).
- [ ] Preserve the indented code block next to a blockquote. A line containing
  an indented `>` is folded into the quote's paragraph
  (`quoted-indented-marker`).
- [x] Preserve empty YAML metadata. Inserting a blank line produced two thematic
  breaks (`empty-metadata`).
- [ ] Preserve an empty alphabetic ordered list immediately after a bullet list.
  The marker `A.` gets folded into the bullet text
  (`empty-fancy-list-item`).
- [ ] Preserve a Setext heading with indented heading text. Formatting emits a
  fenced code block and leaves the underline as prose
  (`setext-after-indented-prose`).
- [ ] Keep a compact definition containing a leading HTML comment compact.
  Inserting a blank line changes the definition body from `Plain` to `Para`
  (`definition-list-leading-comment`).
- [ ] Preserve a paragraph inside a quoted HTML div. Adding the missing quote
  marker turns the paragraph into indented code (`lazy-html-in-quote`).
- [ ] Preserve indented inline HTML inside its paragraph. Dedenting `<video>`
  changes the inline tags to raw blocks (`indented-raw-html`).
- [ ] Preserve literal spaces inside a `<pre>` block in a tab-indented list.
  Changing the list marker's padding inserts spaces into the raw content
  (`indented-pre-tab`).
- [ ] Preserve a multiline code span in an ATX heading. Formatting splits it
  into a heading and a paragraph and changes the generated heading ID
  (`atx-heading-multiline-code`).
- [ ] Preserve a multiline link title in an ATX heading. Formatting splits it
  into a heading and a paragraph, loses the link, and changes the generated
  ID (`atx-heading-multiline-title`).
- [ ] Keep the ID attached to the inline construct inside an ATX heading.
  Inserting a space before its attributes moves the ID to the heading for
  inline code, links, and images (`inline-attribute-heading`,
  `inline-link-attribute-heading`, `inline-image-attribute-heading`).
- [ ] Preserve a paragraph following a quoted list. Formatting makes the text
  beginning with `:` part of the list item (`joined-list-definition`).
- [ ] Preserve a trailing space within emphasis. Pandoc keeps it as part of the
  emphasized content (`trailing-emphasis-whitespace`).
- [ ] Preserve a nonbreaking space and soft break produced by a backslash
  followed by spaces. With `wrap = "preserve"`, formatting replaces them
  with a hard break (`backslash-space-hardbreak`).
- [x] Preserve escaped quotes in fenced code attributes. An unescaped quote
  could invalidate the fence (`escaped-quote-fenced-attribute`).
- [ ] Preserve escaped quotes in heading attribute values. Formatting truncates
  the value at the escaped quote (`escaped-quote-heading-attribute`).
- [ ] Preserve escaped quotes in inline code attribute values. Formatting
  truncates the value at the escaped quote
  (`escaped-quote-inline-code-attribute`).
- [x] Preserve literal TeX inside `\verb`. Math spacing changed the typeset
  output of `\verb|a+b|` (`math-verb-operators`).

### Additional cases from the idempotency audit

- [ ] CommonMark semantic wrapping can dedent `-` or `=` and turn prose into a
  Setext heading (`commonmark-semantic-heading`,
  `commonmark-semantic-heading2`).
- [ ] CommonMark preserve mode can promote a literal `-` in a lazy blockquote
  continuation to a nested list. Both tabs and spaces trigger the change
  (`commonmark-quote-lazy-list`, `commonmark-quote-lazy-list2`).
- [ ] GFM display math inside a list or quote can become prose or nested list
  content on the second pass. For example, `- $$\n  a% b\n  +c\n  $$\n`
  exposes `+ c` as a list marker after the formatter changes the
  indentation.
- [ ] Pandoc can lose a table inside an empty list item. After two passes,
  `-\n---\nx\n---\n` becomes a thematic break and code
  (`list-empty-before-table2`).
- [ ] Pandoc can read a tabbed line as part of a line block. Dedenting it
  exposes a pipe-table delimiter and changes the block type
  (`tab-table-min`).
- [ ] Pandoc can change an indented inline HTML comment into an HTML block
  (`comment-to-block2`).
- [ ] Pandoc can change indented code after a closing HTML div into a list
  (`html-list-boundary2`).
- [x] Preserve indentation and quote markers in Pandoc display math containing a
  lone dollar. Successive passes duplicated the container prefixes
  (`d1fc4584`).
- [x] Preserve YAML metadata and its separating blank line inside a Pandoc
  fenced div. The second pass otherwise read it as a table
  (`div-nested-metadata`).
- [x] Keep an empty metadata block closed by `...` from becoming punctuation in
  the document body (`metadata-dots2`).
- [x] Recognize a Pandoc pipe table in a lazy blockquote before formatting
  supplies the missing quote markers (`quote-lazy-table-min`).

### Findings from the nightly audit

- [ ] Preserve YAML block scalars in sequence items. The formatter indents the
  sequence markers while leaving the scalar content at its original indent.
  Pandoc accepts the input and rejects the resulting metadata. The first
  nightly audit run reported four variants, including folded scalars and
  explicit indentation indicators (`yaml-sequence-block-scalar-indent`).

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
