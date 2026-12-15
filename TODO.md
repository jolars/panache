# Panache TODO

## Language Server

### Issues

### Performance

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

### Cross-document linting

- [ ] **Discover parents when linting standalone Quarto partials.** A parent
  `.qmd` can define an R binding before including `_child.qmd`. With Arity
  enabled, linting only the staged partial can report the binding as undefined.
  Checking both documents or placing them in a project with `_quarto.yml`
  resolves it. Decide how to identify parents outside a Quarto project,
  considering explicit entry points and bounded include discovery. Use each
  parent's execution context to check the selected partial. Test the partial
  alone and in a batch, including a partial shared by multiple parents.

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

### Issues

Note any known parser issues here.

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

### Wrapping options

- [x] Add `[format].math-line-width` for display math reflow. Fall back to
  `[format].line-width` when unset and use the existing `math` modes to
  select the line-breaking policy.
- [x] Add `sentence-wrap` and `semantic-wrap` as opt-in values for
  `[format].wrap`. Both start sentences on fresh lines and wrap long lines
  to `line-width`. `semantic-wrap` also keeps authored line breaks.
- [ ] Evaluate a `stable` prose wrap mode that favors existing line breaks and
  limits how far reflow spreads after a small edit.
- [ ] Consider a project-wide default code width for external formatters that
  support it through `code-style`. Document and block settings take
  precedence, and each formatter decides how to wrap its code.

## Nightly parser and formatter audit

The [December 8, 2026 audit
results](https://github.com/jolars/panache/actions/runs/47979465329/artifacts/16132825132)
contain the original inputs, profile configurations, and formatter pass dumps.
The [audit issue](https://github.com/jolars/panache/issues/658) tracks the
nightly workflow.

### Pandoc multiline table preservation

- [x] Keep the headerless multiline table in `222338212ddb02ff3c07.md` intact
  after formatting. Preserve the cell's line breaks when reflow would leave
  dashes on their own line, where they can be read as a table border.

### Pandoc container parsing around HTML comments

- [x] Preserve the block comment after the bare list marker in
  `bda029017a6a34753dfa.md`. Recognize the comment as the first block in the
  item before formatting moves it onto the marker line.
- [x] Recognize the definition list after an HTML comment in the block quote in
  `433b9aabb8070be132eb.md`. The first pass adds explicit quote markers, and
  the second recognizes and reindents the definition list. Affects three
  profiles, including `pandoc-preserve`.

### VitePress YAML-like blocks after definitions

- [x] Keep two-pass output stable when a YAML-like block follows a link
  reference or footnote definition. In all three recurring inputs
  (`1ce43888956c4048f073.md`, `9c27242b8ac08f4cda02.md`, and
  `3c5e7e0bb0699f55de00.md`), the first pass inserts a blank line and the
  second rewrites the block as a thematic break and a heading. Reproduce
  together under `vitepress-default` and `vitepress-reflow`.

### Rotating corpus triage

The release build at `47aa8686` reproduced 430 of the original 432 input and
profile pairs from seed `20261208`, across all 50 affected inputs.
`6299540ed5a0cc309273.md` now passes under both VitePress profiles and still
fails at a definition list boundary in Pandoc-based profiles. Use the audit
inputs and profile configurations to reduce each group to focused regression
fixtures. The counts below come from the changes between formatting passes.

- [x] **Spacing around format-ignore regions (131 pairs).** Keep blank lines
  stable around `panache-ignore-format` markers, including when an indented
  start marker becomes code or the end marker sits next to a heading,
  reference definition, or fence. Inputs are `3c6b331c8efa1a2772cd.md`,
  `3efe1df549fe93fc1432.md`, `4cd2e345f5afc6b20af1.md`,
  `683417735eb59dacd512.md`, `6b9377e2cfef1d67b878.md`,
  `8f8c4875094418c1a93f.md`, `bc91f11e1d377a37c19a.md`,
  `d804ad75c5411a112aa6.md`, and `d8f27c1bb53a60fa897c.md`. Reset blank-line
  tracking before copying verbatim blocks.
- [x] **Footnote continuations (87 pairs).** Keep the boundary of a footnote
  stable when it meets a table, fenced code block, executable chunk, or div
  marker. Reparse can pull a fence into the note, recognize a table there,
  or fold a block marker into the note's prose. Inputs are
  `0138ffe93e10e06436e7.md`, `0fc39fdadad31cdfecf3.md`,
  `6ad5b441f2499eb89da2.md`, `6e9fa99ec64efd29349c.md`,
  `8cf278e4f840717fc3eb.md`, `dbf06485808250ec9f8d.md`, and
  `dc1d5c06c2d4c92906b8.md`. Keep lazy fences and tables inside the note and
  check literal div markers at the note's content column.
- [x] **Definition list boundaries (43 pairs).** Keep headings, raw HTML, fenced
  blocks, and list markers in the same relationship to the definition item
  on both passes. Inputs are `6299540ed5a0cc309273.md`,
  `67913dcff989890fde41.md`, `72008b9ee152bb1b586a.md`, and
  `ef485ce4ae614a7d6788.md` under the two Hugo profiles. Keep outdented
  siblings outside the definition and preserve indentation of raw HTML
  inside it.
- [x] **List item boundaries (23 pairs).** Preserve list tightness when a task
  item contains multiline inline code, and preserve block boundaries around
  tables, HTML, and divs. A bare ordered marker can serve as the header of a
  simple table. Inputs are `52cba08870e0c737e5e9.md`,
  `719762b1c0b98bfb84d8.md`, `719fcc4ff050122ac4cb.md`, and
  `dfd00a6fb5ec21dd60ea.md`.
- [x] **Empty block quote lines (38 pairs).** Preserve the quote structure when
  a lone carriage return separates two markers in `132c4cd8e9c98eaaefed.md`.
  CommonMark-based flavors preserve the line break. Pandoc-based flavors
  preserve the nested quote.
- [x] **Table caption attachment (32 pairs).** Attach a caption directly after a
  completed code block (`ae5130defd17fa3c77e3.md`). Keep a leading caption
  above the table when the preceding paragraph begins with caption-like text
  (`b1937220381550d3cebd.md`).
- [x] **Code fence placement (22 pairs).** Keep literal backticks in prose when
  a later indented code block gets a fence (`168b199eba6d45752ecc.md`,
  `d9fed1add4d1288546b5.md`, and `e4c5c71f67682914588e.md`). Keep the div
  and following prose inside the definition in `235c0e13a8590bfdb850.md`.
- [x] **Fenced div openers formed during wrapping (14 pairs).** Keep the line
  break after a leading literal `:::` when wrapping the following text or
  HTML comment (`315d4ae54090c0361e54.md` and `5c9407a3d74e5e865c07.md`).
- [x] **MultiMarkdown title blocks formed during formatting (10 pairs).**
  Validate title metadata keys so escaped abbreviations, indented reference
  definitions, and inline code retain their meaning after formatting. Inputs
  are `23f8dfcb535e60cb6c3c.md`, `454aa7f22dbf55a1cd03.md`,
  `6e6624beb51faf47aa05.md`, `9417264d6ffaf86f8712.md`, and
  `d6a17f9c3e05e68c9e9f.md`.
- [x] **Block boundaries under semantic wrapping (10 pairs).** Keep literal
  heading, list, and rule markers in prose when wrapping changes
  indentation. Recognize Setext headings after indented paragraph lines in
  CommonMark and after bare list markers with outdented underlines in
  Pandoc. Inputs are `11c931db446281f0a513.md`, `1796df230e6717f62353.md`,
  `1d23c6f5d18c1d480bd7.md`, `5116ee7af2a96ee59a68.md`,
  `92cb8c74b30e078e5766.md`, `a21c49161b0c31539229.md`,
  `b7811fd75181f007d9e1.md`, `e9bf875654c6be6ba9c4.md`,
  `ef485ce4ae614a7d6788.md` under `pandoc-semantic`, and
  `f65df4d0eba87e4c2b07.md`.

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

## Panache 4.0

- [ ] Consider a `[format.math]` table with `mode` and `line-width` keys. Define
  how existing `[format]` configs using `math` and `math-line-width` would
  migrate, including configs inherited through `extend`.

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
