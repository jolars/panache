//! CST → Pandoc-native AST text projector.
//!
//! Walks a panache [`SyntaxNode`] and emits a string in the textual shape of
//! pandoc's `Pandoc [Block]` AST — the same format produced by
//! `pandoc -f markdown -t native`. Exposed via [`to_pandoc_ast`] and the
//! `panache parse --to pandoc-ast` CLI mode; also drives the pandoc
//! conformance harness in `tests/pandoc.rs`.
//!
//! Coverage is intentionally narrow. Unsupported nodes emit
//! `Unsupported "<KIND>"` so a failing case stays visibly failing rather
//! than silently dropping content; expand coverage as the corpus grows.
//!
//! Output shape matches pandoc 3.12 with default-standalone-off behavior:
//! the document is rendered as a bare block list `[ <block>, ... ]`. The
//! comparison normalizer collapses whitespace runs, so ppShow's pretty-print
//! line breaks/indentation are not load-bearing.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};

use crate::SyntaxNode;
use crate::parser::utils::attributes::decode_html_attr_entities;
use crate::syntax::{
    AstNode, ExampleListMarker, LinkDest, List, ListItem, ReferenceDefinition, SyntaxKind,
    SyntaxToken, TexBlock, code_span_payload, quote_tab_indent, separator_column_segments,
    separator_marker_tokens, source_column, text_without_line_prefixes,
};
use rowan::NodeOrToken;
use serde_json::{Value, json};

/// Pandoc's `--tab-stop` default, and the width `tabFilter` expands every tab
/// to before the reader sees the document. The conformance corpus is pinned
/// against pandoc's defaults, so the projector never varies it.
const PANDOC_TAB_STOP: usize = 4;

/// Pinned `pandoc-api-version` reported in `to_pandoc_json` output. Mirrors
/// the version reported by pandoc 3.12 (the version pinned by the
/// conformance corpus — see
/// `tests/fixtures/pandoc-conformance/.panache-source`). Bump alongside
/// any pandoc-version bump in that corpus.
const PANDOC_API_VERSION: [u32; 4] = [1, 23, 1, 2];

#[derive(Default)]
struct RefsCtx {
    /// Nested projections inherit the selected compatibility target.
    pandoc_compat: crate::PandocCompat,
    /// Whether the reader derives an auto-id for headings that carry no
    /// explicit `{#id}`. Off for `commonmark` and `myst`, where pandoc leaves
    /// every heading with an empty id.
    auto_identifiers: bool,
    four_space_rule: bool,
    dialect: crate::Dialect,
    refs: HashMap<String, (String, String)>,
    heading_ids: HashSet<String>,
    /// Heading text-range start → final disambiguated id. Lets
    /// `heading_block` look up the document-level id (with `section`
    /// fallback for empty slugs and `-1`/`-2` suffixes for duplicates)
    /// that was computed during the pre-pass.
    heading_id_by_offset: HashMap<u32, String>,
    /// Footnote label → parsed body blocks. Lookup keyed by the raw label
    /// id text (no normalization needed — pandoc footnote labels are
    /// case-sensitive and not whitespace-collapsed).
    footnotes: HashMap<String, Vec<Block>>,
    /// Example-list label (`@label`) → resolved item number. Pandoc
    /// numbers all `OrderedList(_, Example, _)` items across the entire
    /// document with one shared counter; labeled items also become
    /// referenceable so inline `@label` resolves to the item's number.
    example_label_to_num: HashMap<String, usize>,
    /// Example-list start number per `LIST` text-range start. Looked up
    /// in `ordered_list_attrs` so each Example list reports the first
    /// item's number — picking up where the previous Example list left
    /// off rather than restarting at 1.
    example_list_start_by_offset: HashMap<u32, usize>,
    /// Note number per `CITATION` text-range start. Pandoc assigns each
    /// inline-cite group (and each footnote, regardless of inner cites)
    /// a position-counter value; cites inside a footnote share its number.
    cite_note_num_by_offset: HashMap<u32, i64>,
}

thread_local! {
    static REFS_CTX: RefCell<RefsCtx> = RefCell::new(RefsCtx::default());
    /// Whether the reader that produced the tree has pandoc's `smart`
    /// extension on. Set once per projection from the flavor and read deep
    /// inside inline coalescing, which has no `ParserOptions` in scope.
    static SMART: Cell<bool> = const { Cell::new(true) };
}

/// Whether pandoc's `smart` extension is on for `flavor`.
///
/// `smart` governs curly quotes, en/em dashes, ellipsis, and the NBSP that
/// follows an abbreviation. Pandoc enables it for the `markdown` reader
/// (hence Quarto and R Markdown, which both read pandoc markdown) and leaves
/// it off for `gfm`, `commonmark`, `markdown_mmd`, and `markdown_strict`.
/// mdsvex (remark, no smartypants) and MyST (`smartquotes` is opt-in) have no
/// smart typography either.
fn smart_for_flavor(flavor: crate::Flavor) -> bool {
    match flavor {
        crate::Flavor::Pandoc | crate::Flavor::Quarto | crate::Flavor::RMarkdown => true,
        crate::Flavor::Jupyter
        | crate::Flavor::Gfm
        | crate::Flavor::CommonMark
        | crate::Flavor::MultiMarkdown
        | crate::Flavor::Mdsvex
        | crate::Flavor::Myst
        | crate::Flavor::Hugo
        | crate::Flavor::VitePress => false,
    }
}

fn smart_enabled() -> bool {
    SMART.with(Cell::get)
}

/// Render the given panache CST as pandoc-native AST text, assuming the
/// `markdown` reader's extension set.
///
/// Use [`to_pandoc_ast_with_options`] when the tree was parsed under another
/// flavor, since a few projections (heading auto-ids) depend on which
/// extensions the reader had on.
///
/// Output mirrors `pandoc -f markdown -t native` for supported constructs.
/// Unsupported nodes emit a visible `Unsupported "<KIND>"` sentinel rather
/// than silently dropping content. Pair with [`normalize_native`] when
/// comparing against captured pandoc output to ignore pretty-print
/// whitespace differences.
pub fn to_pandoc_ast(tree: &SyntaxNode) -> String {
    to_pandoc_ast_with_options(tree, &pandoc_flavor_options())
}

/// [`to_pandoc_ast`], honoring the extensions and compatibility target the tree
/// was parsed under.
pub fn to_pandoc_ast_with_options(tree: &SyntaxNode, options: &crate::ParserOptions) -> String {
    let ctx = build_refs_ctx(tree, options);
    REFS_CTX.with(|c| *c.borrow_mut() = ctx);
    SMART.set(smart_for_flavor(options.flavor));
    let blocks = blocks_from_doc(tree);
    let mut out = String::new();
    out.push('[');
    for (i, b) in blocks.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push(' ');
        write_block(b, &mut out);
    }
    out.push_str(" ]");
    REFS_CTX.with(|c| *c.borrow_mut() = RefsCtx::default());
    SMART.set(true);
    out
}

/// Render the given panache CST as pandoc JSON-AST text.
///
/// Output mirrors `pandoc -f markdown -t json`: a single JSON object
/// `{"pandoc-api-version": [...], "meta": {...}, "blocks": [...]}` where
/// each AST node is `{"t": "Constructor", "c": <content>}` (nullary
/// constructors omit `"c"`). The block tree is the same one used by
/// [`to_pandoc_ast`] — the difference is the surface encoding only.
///
/// Output is compact (no whitespace), matching pandoc's default. The
/// `pandoc-api-version` field is pinned to [`PANDOC_API_VERSION`].
///
/// Note: object keys are emitted in alphabetical order (e.g. `"c"` before
/// `"t"`) rather than pandoc's insertion order. JSON objects are unordered
/// by spec, so downstream tools (`jq`, `ascii2uni`, deserializers) treat
/// the outputs as equivalent — but they are not byte-identical.
///
/// As with [`to_pandoc_ast`], unsupported nodes emit a panache-internal
/// `{"t": "Unsupported", "c": "<KIND>"}` sentinel rather than being
/// silently dropped. This sentinel is not emitted by real pandoc.
pub fn to_pandoc_json(tree: &SyntaxNode) -> String {
    to_pandoc_json_with_options(tree, &pandoc_flavor_options())
}

/// [`to_pandoc_json`], honoring the extensions and compatibility target the tree
/// was parsed under.
pub fn to_pandoc_json_with_options(tree: &SyntaxNode, options: &crate::ParserOptions) -> String {
    let ctx = build_refs_ctx(tree, options);
    REFS_CTX.with(|c| *c.borrow_mut() = ctx);
    SMART.set(smart_for_flavor(options.flavor));
    let blocks = blocks_from_doc(tree);
    let blocks_json: Vec<Value> = blocks.iter().map(block_to_json).collect();
    REFS_CTX.with(|c| *c.borrow_mut() = RefsCtx::default());
    SMART.set(true);
    let doc = json!({
        "pandoc-api-version": PANDOC_API_VERSION,
        "meta": {},
        "blocks": blocks_json,
    });
    serde_json::to_string(&doc).expect("pandoc-json serialization is infallible")
}

fn pandoc_flavor_options() -> crate::ParserOptions {
    crate::ParserOptions {
        flavor: crate::Flavor::Pandoc,
        dialect: crate::Dialect::for_flavor(crate::Flavor::Pandoc),
        extensions: crate::Extensions::for_flavor(crate::Flavor::Pandoc),
        ..crate::ParserOptions::default()
    }
}

fn build_refs_ctx(tree: &SyntaxNode, options: &crate::ParserOptions) -> RefsCtx {
    build_refs_ctx_inherited(
        tree,
        None,
        options.extensions.auto_identifiers,
        options.effective_pandoc_compat(),
        options.extensions.four_space_rule,
        options.dialect,
    )
}

fn build_refs_ctx_inherited(
    tree: &SyntaxNode,
    parent: Option<&RefsCtx>,
    auto_identifiers: bool,
    pandoc_compat: crate::PandocCompat,
    four_space_rule: bool,
    dialect: crate::Dialect,
) -> RefsCtx {
    let mut ctx = RefsCtx {
        auto_identifiers,
        pandoc_compat,
        four_space_rule,
        dialect,
        ..RefsCtx::default()
    };
    collect_cite_note_nums(tree, &mut ctx);
    let mut example_counter: usize = 1;
    collect_example_numbering(tree, &mut ctx, &mut example_counter);
    REFS_CTX.with(|c| {
        let mut borrowed = c.borrow_mut();
        borrowed.pandoc_compat = ctx.pandoc_compat;
        borrowed.four_space_rule = four_space_rule;
        borrowed.cite_note_num_by_offset = ctx.cite_note_num_by_offset.clone();
        borrowed.example_label_to_num = ctx.example_label_to_num.clone();
        borrowed.example_list_start_by_offset = ctx.example_list_start_by_offset.clone();
    });
    let mut seen_ids: HashMap<String, u32> = HashMap::new();
    if let Some(p) = parent {
        for id in &p.heading_ids {
            if let Some(idx) = id.rfind('-')
                && let Ok(n) = id[idx + 1..].parse::<u32>()
            {
                let base = id[..idx].to_string();
                let entry = seen_ids.entry(base).or_insert(0);
                *entry = (*entry).max(n + 1);
            }
            let entry = seen_ids.entry(id.clone()).or_insert(0);
            *entry = (*entry).max(1);
        }
    }
    collect_refs_and_headings(tree, &mut ctx, &mut seen_ids);
    if let Some(p) = parent {
        for (k, v) in &p.refs {
            ctx.refs.entry(k.clone()).or_insert_with(|| v.clone());
        }
        for (k, v) in &p.footnotes {
            ctx.footnotes.entry(k.clone()).or_insert_with(|| v.clone());
        }
        for id in &p.heading_ids {
            ctx.heading_ids.insert(id.clone());
        }
    }
    ctx
}

/// Walk every inline tree under `tree` and assign a `citationNoteNum` to
/// each `CITATION` node. Pandoc's rule: outside footnotes, each Cite group
/// (one CITATION node, regardless of internal `;`-separated keys) gets a
/// fresh counter value; footnotes increment the counter once on entry,
/// then ALL cites inside the footnote share that value.
fn collect_cite_note_nums(tree: &SyntaxNode, ctx: &mut RefsCtx) {
    let mut footnote_def_nodes: HashMap<String, SyntaxNode> = HashMap::new();
    for child in tree.descendants() {
        if child.kind() == SyntaxKind::FOOTNOTE_DEFINITION
            && let Some(label) = footnote_label(&child)
        {
            footnote_def_nodes.entry(label).or_insert(child);
        }
    }
    let mut counter: i64 = 0;
    for child in tree.children() {
        if child.kind() == SyntaxKind::FOOTNOTE_DEFINITION {
            continue;
        }
        visit_for_cite_nums(&child, &footnote_def_nodes, &mut counter, None, ctx);
    }
}

fn visit_for_cite_nums(
    node: &SyntaxNode,
    fn_defs: &HashMap<String, SyntaxNode>,
    counter: &mut i64,
    in_fn: Option<i64>,
    ctx: &mut RefsCtx,
) {
    for el in node.children_with_tokens() {
        if let NodeOrToken::Node(n) = el {
            match n.kind() {
                SyntaxKind::CITATION => {
                    let offset: u32 = n.text_range().start().into();
                    let num = if let Some(fn_num) = in_fn {
                        fn_num
                    } else {
                        *counter += 1;
                        *counter
                    };
                    ctx.cite_note_num_by_offset.insert(offset, num);
                }
                SyntaxKind::FOOTNOTE_REFERENCE => {
                    if in_fn.is_none() {
                        *counter += 1;
                        let fn_num = *counter;
                        if let Some(label) = footnote_label(&n)
                            && let Some(def) = fn_defs.get(&label)
                        {
                            visit_for_cite_nums(def, fn_defs, counter, Some(fn_num), ctx);
                        }
                    }
                }
                _ => visit_for_cite_nums(&n, fn_defs, counter, in_fn, ctx),
            }
        }
    }
}

/// Walk every `LIST` in document order and assign Example-list numbers.
/// Pandoc tracks one counter across all `OrderedList(_, Example, _)` lists
/// in a document, so each subsequent Example list picks up where the prior
/// one left off. Reset markers change the next number, and repeated labels
/// reuse their first number without advancing the counter.
fn collect_example_numbering(node: &SyntaxNode, ctx: &mut RefsCtx, counter: &mut usize) {
    for child in node.children() {
        if child.kind() == SyntaxKind::LIST && list_is_example(&child) {
            let list_offset: u32 = child.text_range().start().into();
            let list = List::cast(child.clone()).expect("list node");
            for (index, item) in list.items().enumerate() {
                let marker = item.marker().unwrap_or_default();
                let Some(example) = ExampleListMarker::parse(&marker) else {
                    continue;
                };
                if let Some(start) = example.start_number {
                    *counter = start;
                }
                let number = if let Some(number) = ctx.example_label_to_num.get(example.label) {
                    *number
                } else {
                    let number = *counter;
                    *counter += 1;
                    if !example.label.is_empty() {
                        ctx.example_label_to_num
                            .insert(example.label.to_string(), number);
                    }
                    number
                };
                if index == 0 {
                    ctx.example_list_start_by_offset.insert(list_offset, number);
                }
                // Nested examples consume numbers before the next sibling item.
                collect_example_numbering(item.syntax(), ctx, counter);
            }
        } else {
            collect_example_numbering(&child, ctx, counter);
        }
    }
}

/// `(@)` / `(@label)` / `(1@label)` markers identify Example list items. Returns true
/// iff the LIST's first item carries such a marker (pandoc decides the
/// list style from the first marker only).
fn list_is_example(list: &SyntaxNode) -> bool {
    list.children()
        .find_map(ListItem::cast)
        .and_then(|item| item.marker())
        .is_some_and(|marker| ExampleListMarker::parse(&marker).is_some())
}

fn collect_refs_and_headings(
    node: &SyntaxNode,
    ctx: &mut RefsCtx,
    seen_ids: &mut HashMap<String, u32>,
) {
    for child in node.children() {
        match child.kind() {
            SyntaxKind::REFERENCE_DEFINITION => {
                if let Some((label, url, title)) = parse_reference_def(&child) {
                    let title = if ctx.dialect == crate::Dialect::Pandoc && title.contains('\n') {
                        title.split_whitespace().collect::<Vec<_>>().join(" ")
                    } else {
                        title
                    };
                    ctx.refs
                        .entry(normalize_ref_label(&label))
                        .or_insert((url, title));
                }
            }
            SyntaxKind::FOOTNOTE_DEFINITION => {
                if let Some((label, blocks)) = parse_footnote_def(&child) {
                    ctx.footnotes.entry(label).or_insert(blocks);
                }
            }
            SyntaxKind::HEADING => {
                let (id, was_explicit) = heading_id_with_explicitness(&child);
                let final_id = if was_explicit {
                    seen_ids.entry(id.clone()).or_insert(0);
                    id
                } else if !ctx.auto_identifiers {
                    String::new()
                } else {
                    let mut base = id;
                    if base.is_empty() {
                        base = "section".to_string();
                    }
                    let count = seen_ids.entry(base.clone()).or_insert(0);
                    let id = if *count == 0 {
                        base
                    } else {
                        format!("{base}-{count}")
                    };
                    *count += 1;
                    id
                };
                if !final_id.is_empty() {
                    let offset: u32 = child.text_range().start().into();
                    ctx.heading_ids.insert(final_id.clone());
                    ctx.heading_id_by_offset.insert(offset, final_id);
                }
                collect_refs_and_headings(&child, ctx, seen_ids);
            }
            _ => collect_refs_and_headings(&child, ctx, seen_ids),
        }
    }
}

fn heading_id_with_explicitness(node: &SyntaxNode) -> (String, bool) {
    let inlines = node
        .children()
        .find(|c| c.kind() == SyntaxKind::HEADING_CONTENT)
        .map(|c| coalesce_inlines(inlines_from(&c)))
        .unwrap_or_default();
    let parsed = extract_attr_from_node(node);
    if !parsed.id.is_empty() {
        return (parsed.id, true);
    }
    (pandoc_slugify(&inlines_to_plaintext(&inlines)), false)
}

fn parse_footnote_def(node: &SyntaxNode) -> Option<(String, Vec<Block>)> {
    let label = footnote_label(node)?;
    let mut blocks = Vec::new();
    for child in node.children() {
        if child.kind() == SyntaxKind::CODE_BLOCK {
            blocks.push(code_block_with_extra_strip(&child, 4));
        } else {
            collect_block(&child, &mut blocks);
        }
    }
    Some((label, blocks))
}

fn code_block_with_extra_strip(node: &SyntaxNode, extra: usize) -> Block {
    let raw_format = code_block_raw_format(node);
    let attr = code_block_attr(node);
    let is_fenced = node
        .children()
        .any(|c| c.kind() == SyntaxKind::CODE_FENCE_OPEN);
    let fenced_note = is_fenced
        && node
            .parent()
            .is_some_and(|parent| parent.kind() == SyntaxKind::FOOTNOTE_DEFINITION);
    let mut content = code_content_text(node, fenced_note);
    while content.ends_with('\n') {
        content.pop();
    }
    let strip = if fenced_note {
        crate::syntax::CodeBlock::cast(node.clone())
            .expect("code block")
            .opening_fence_indent()
    } else if is_fenced {
        extra.max(pre_fence_indent_columns(node))
    } else {
        extra
    };
    content = strip_leading_spaces_per_line(&content, strip);
    if !is_fenced {
        content = strip_indented_code_indent(&content);
    }
    if let Some(fmt) = raw_format {
        return Block::Raw(fmt, content);
    }
    Block::Code(attr, content)
}

/// Columns of indentation standing between the start of a fenced block and its
/// opening fence.
///
/// Pandoc's `codeBlockFenced` reads the fence after `nonindentSpaces` and then
/// gobbles at most that many spaces off every body line, so the fence's own
/// indent is never payload. Unlike a container prefix, the emitter does *not*
/// peel a body line's share of it into a token — it stays inside that line's
/// `TEXT` — so the strip cannot fall out of [`code_content_text`] and has to
/// happen by column here.
///
/// The `WHITESPACE` run before `CODE_FENCE_OPEN` is whatever host indent the
/// parser left inside the block, *followed by* the fence's own indent (a list
/// item at content column 2 whose fence is indented one further emits `"  "`
/// then `" "`). The run is therefore `host + fence` when the parser left the
/// host indent here and `fence` alone when it peeled it into the container's
/// own tokens — which is why callers take the larger of this and the host
/// indent they already know about, rather than summing.
fn pre_fence_indent_columns(node: &SyntaxNode) -> usize {
    let mut cols = node
        .first_token()
        .and_then(|token| token.prev_token())
        .filter(|token| token.text() == "\t")
        .and_then(|token| quote_tab_indent(&token))
        .unwrap_or(0);
    for el in node.children_with_tokens() {
        match el {
            NodeOrToken::Token(t)
                if matches!(t.kind(), SyntaxKind::WHITESPACE | SyntaxKind::LINE_PREFIX) =>
            {
                cols += t.text().chars().take_while(|&c| c == ' ').count();
            }
            NodeOrToken::Node(n) if n.kind() == SyntaxKind::CODE_FENCE_OPEN => return cols,
            _ => {}
        }
    }
    0
}

fn strip_leading_spaces_per_line(s: &str, n: usize) -> String {
    let mut out = String::with_capacity(s.len());
    for (i, line) in s.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let to_strip = line.chars().take(n).take_while(|&c| c == ' ').count();
        out.push_str(&line[to_strip..]);
    }
    out
}

fn footnote_label(node: &SyntaxNode) -> Option<String> {
    for el in node.children_with_tokens() {
        if let NodeOrToken::Token(t) = el
            && t.kind() == SyntaxKind::FOOTNOTE_LABEL_ID
        {
            return Some(t.text().to_string());
        }
    }
    None
}

fn parse_reference_def(node: &SyntaxNode) -> Option<(String, String, String)> {
    let link = node.children().find(|c| c.kind() == SyntaxKind::LINK)?;
    let label_node = link
        .children()
        .find(|c| c.kind() == SyntaxKind::LINK_TEXT)?;
    let label = label_node.text().to_string();

    let url_node = node
        .children()
        .find(|c| c.kind() == SyntaxKind::REFERENCE_URL)?;
    let url_raw = url_node.text().to_string();
    let url = url_raw
        .strip_prefix('<')
        .and_then(|r| r.strip_suffix('>'))
        .unwrap_or(&url_raw)
        .to_string();

    let title = ReferenceDefinition::cast(node.clone())?
        .title()
        .unwrap_or_default();

    Some((unescape_label(&label), url, title))
}

fn unescape_label(label: &str) -> String {
    let mut out = String::with_capacity(label.len());
    let mut chars = label.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\'
            && let Some(&next) = chars.peek()
            && is_ascii_punct(next)
        {
            out.push(next);
            chars.next();
        } else {
            out.push(ch);
        }
    }
    out
}

fn is_ascii_punct(c: char) -> bool {
    c.is_ascii() && (c.is_ascii_punctuation())
}

/// Pandoc/CommonMark reference-label normalization: case-fold and collapse
/// runs of whitespace to a single space, with leading/trailing trimmed.
fn normalize_ref_label(label: &str) -> String {
    let unescaped = unescape_label(label);
    let mut out = String::new();
    let mut last_space = false;
    for ch in unescaped.chars() {
        if ch.is_whitespace() {
            if !out.is_empty() && !last_space {
                out.push(' ');
                last_space = true;
            }
        } else {
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
            last_space = false;
        }
    }
    if last_space {
        out.pop();
    }
    out
}

fn lookup_ref(label: &str) -> Option<(String, String)> {
    let key = normalize_ref_label(label);
    REFS_CTX.with(|c| c.borrow().refs.get(&key).cloned())
}

fn lookup_heading_id(label: &str) -> Option<String> {
    let id = pandoc_slugify(&unescape_label(label));
    if id.is_empty() {
        return None;
    }
    REFS_CTX.with(|c| {
        if c.borrow().heading_ids.contains(&id) {
            Some(id)
        } else {
            None
        }
    })
}

/// Canonical form of a Pandoc-native AST string. Tokenizes the input and
/// re-serializes it with single-space separation so that pretty-print line
/// breaks and indentation no longer affect equality.
pub fn normalize_native(s: &str) -> String {
    let mut tokens = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let c = bytes[i];
        match c {
            b' ' | b'\t' | b'\n' | b'\r' => {
                i += 1;
            }
            b'[' | b']' | b'(' | b')' | b',' => {
                tokens.push((c as char).to_string());
                i += 1;
            }
            b'"' => {
                let start = i;
                i += 1;
                while i < bytes.len() {
                    match bytes[i] {
                        b'\\' if i + 1 < bytes.len() => {
                            i += 2;
                        }
                        b'"' => {
                            i += 1;
                            break;
                        }
                        _ => {
                            i += 1;
                        }
                    }
                }
                tokens.push(s[start..i].to_string());
            }
            _ => {
                let start = i;
                while i < bytes.len() {
                    let b = bytes[i];
                    if matches!(
                        b,
                        b' ' | b'\t' | b'\n' | b'\r' | b'[' | b']' | b'(' | b')' | b',' | b'"'
                    ) {
                        break;
                    }
                    i += 1;
                }
                if i > start {
                    tokens.push(s[start..i].to_string());
                }
            }
        }
    }
    tokens.join(" ")
}

#[derive(Debug, Clone)]
enum Block {
    Para(Vec<Inline>),
    Plain(Vec<Inline>),
    Header(usize, Attr, Vec<Inline>),
    Quote(Vec<Block>),
    Code(Attr, String),
    HorizontalRule,
    BulletList(Vec<Vec<Block>>),
    OrderedList(usize, &'static str, &'static str, Vec<Vec<Block>>),
    Raw(String, String),
    Table(TableData),
    Div(Attr, Vec<Block>),
    Line(Vec<Vec<Inline>>),
    DefinitionList(Vec<(Vec<Inline>, Vec<Vec<Block>>)>),
    /// `Figure attr (Caption Nothing [caption-blocks]) [body-blocks]` —
    /// pandoc's implicit_figures wraps an image-only paragraph whose
    /// alt text becomes the caption and whose body re-includes the
    /// image as a Plain block.
    Figure(Attr, Vec<Block>, Vec<Block>),
    Unsupported(String),
}

#[derive(Debug, Clone)]
struct TableData {
    /// Pandoc's `+caption_attributes` extension lifts a trailing
    /// `{#id .class kv=...}` from the caption text into the Table's outer
    /// attribute. Default-empty for tables without caption attributes.
    attr: Attr,
    caption: Vec<Inline>,
    aligns: Vec<&'static str>,
    /// Per-column width. `None` → `ColWidthDefault`, `Some(f)` → `ColWidth f`.
    widths: Vec<Option<f64>>,
    head_rows: Vec<Vec<GridCell>>,
    body_rows: Vec<Vec<GridCell>>,
    /// Footer rows. Currently only populated for grid tables with a
    /// trailing `+===+===+` separator before the final body row(s).
    foot_rows: Vec<Vec<GridCell>>,
}

#[derive(Debug, Clone)]
struct GridCell {
    row_span: u32,
    col_span: u32,
    blocks: Vec<Block>,
}

impl GridCell {
    fn no_span(blocks: Vec<Block>) -> Self {
        Self {
            row_span: 1,
            col_span: 1,
            blocks,
        }
    }
}

#[derive(Debug, Clone)]
enum Inline {
    Str(String),
    Space,
    SoftBreak,
    LineBreak,
    Emph(Vec<Inline>),
    Strong(Vec<Inline>),
    Strikeout(Vec<Inline>),
    Superscript(Vec<Inline>),
    Subscript(Vec<Inline>),
    Code(Attr, String),
    Link(Attr, Vec<Inline>, String, String),
    Image(Attr, Vec<Inline>, String, String),
    Math(&'static str, String),
    Span(Attr, Vec<Inline>),
    Raw(String, String),
    Quoted(&'static str, Vec<Inline>),
    Note(Vec<Block>),
    Cite(Vec<Citation>, Vec<Inline>),
    Unsupported(String),
}

#[derive(Debug, Clone)]
struct Citation {
    id: String,
    prefix: Vec<Inline>,
    suffix: Vec<Inline>,
    mode: CitationMode,
    note_num: i64,
    hash: i64,
}

#[derive(Debug, Clone, Copy)]
enum CitationMode {
    AuthorInText,
    NormalCitation,
    SuppressAuthor,
}

#[derive(Debug, Default, Clone)]
struct Attr {
    id: String,
    classes: Vec<String>,
    kvs: Vec<(String, String)>,
}

fn blocks_from_doc(doc: &SyntaxNode) -> Vec<Block> {
    let mut out = Vec::new();
    for child in doc.children() {
        collect_block(&child, &mut out);
    }
    out
}

fn block_from(node: &SyntaxNode) -> Option<Block> {
    match node.kind() {
        SyntaxKind::PARAGRAPH => Some(Block::Para(coalesce_inlines(inlines_from(node)))),
        SyntaxKind::PLAIN => Some(Block::Plain(coalesce_inlines(inlines_from(node)))),
        SyntaxKind::HEADING => Some(heading_block(node)),
        SyntaxKind::BLOCK_QUOTE => Some(Block::Quote(blockquote_blocks(node))),
        SyntaxKind::CODE_BLOCK => Some(code_block(node)),
        SyntaxKind::HORIZONTAL_RULE => Some(Block::HorizontalRule),
        SyntaxKind::LIST => Some(list_block(node)),
        SyntaxKind::BLANK_LINE => None,
        SyntaxKind::REFERENCE_DEFINITION => None,
        SyntaxKind::FOOTNOTE_DEFINITION => None,
        SyntaxKind::YAML_METADATA => None,
        SyntaxKind::PANDOC_TITLE_BLOCK => None,
        SyntaxKind::HTML_BLOCK | SyntaxKind::HTML_BLOCK_RAW => Some(html_block(node)),
        SyntaxKind::HTML_BLOCK_DIV => Some(html_div_block(node)),
        SyntaxKind::PIPE_TABLE => pipe_table(node).map(Block::Table),
        SyntaxKind::SIMPLE_TABLE => simple_table(node).map(Block::Table),
        SyntaxKind::GRID_TABLE => grid_table(node).map(Block::Table),
        SyntaxKind::MULTILINE_TABLE => multiline_table(node).map(Block::Table),
        SyntaxKind::TEX_BLOCK => Some(tex_block(node)),
        SyntaxKind::FENCED_DIV => Some(fenced_div(node)),
        SyntaxKind::LINE_BLOCK => Some(line_block(node)),
        SyntaxKind::DEFINITION_LIST => Some(definition_list(node)),
        SyntaxKind::FIGURE => Some(figure_block(node)),
        other => Some(Block::Unsupported(format!("{other:?}"))),
    }
}

/// Pandoc's `implicit_figures` extension wraps a paragraph that is *only*
/// an Image into a `Figure` block: `Figure (id, [], []) (Caption Nothing
/// [Plain alt]) [Plain [Image]]`. The image's alt-text inlines become the
/// caption; the body holds the image itself wrapped in a Plain. Any
/// attribute attached to the Image migrates to the Figure attr (id only)
/// — the Image keeps its classes/kvs.
fn figure_block(node: &SyntaxNode) -> Block {
    let mut alt: Vec<Inline> = Vec::new();
    let mut image_inline: Option<Inline> = None;
    if let Some(image) = node.children().find(|c| c.kind() == SyntaxKind::IMAGE_LINK) {
        let alt_node = image.children().find(|c| c.kind() == SyntaxKind::IMAGE_ALT);
        if let Some(an) = alt_node {
            alt = coalesce_inlines(inlines_from(&an));
        }
        let mut tmp = Vec::new();
        render_image_inline(&image, &mut tmp);
        if let Some(first) = tmp.into_iter().next() {
            image_inline = Some(first);
        }
    }
    let (figure_attr, image_inline) = match image_inline {
        Some(Inline::Image(mut attr, alt_inlines, url, title)) if !attr.id.is_empty() => {
            let fig_attr = Attr::with_id(std::mem::take(&mut attr.id));
            (fig_attr, Some(Inline::Image(attr, alt_inlines, url, title)))
        }
        other => (Attr::default(), other),
    };
    let caption = if alt.is_empty() {
        Vec::new()
    } else {
        vec![Block::Plain(alt)]
    };
    let body = match image_inline {
        Some(img) => vec![Block::Plain(vec![img])],
        None => Vec::new(),
    };
    Block::Figure(figure_attr, caption, body)
}

fn heading_block(node: &SyntaxNode) -> Block {
    let level = heading_level(node);
    let inlines = node
        .children()
        .find(|c| c.kind() == SyntaxKind::HEADING_CONTENT)
        .map(|c| coalesce_inlines(inlines_from(&c)))
        .unwrap_or_default();
    let offset: u32 = node.text_range().start().into();
    let final_id = REFS_CTX
        .with(|c| c.borrow().heading_id_by_offset.get(&offset).cloned())
        .unwrap_or_default();
    let mut attr = extract_attr_from_node(node);
    if attr.id.is_empty() {
        attr.id = final_id;
    }
    Block::Header(level, attr, inlines)
}

fn heading_level(node: &SyntaxNode) -> usize {
    for child in node.children() {
        if child.kind() == SyntaxKind::ATX_HEADING_MARKER {
            for tok in child.children_with_tokens() {
                if let Some(t) = tok.as_token()
                    && t.kind() == SyntaxKind::ATX_HEADING_MARKER
                {
                    return t.text().chars().filter(|&c| c == '#').count();
                }
            }
        }
    }
    for el in node.descendants_with_tokens() {
        if let NodeOrToken::Token(t) = el
            && t.kind() == SyntaxKind::SETEXT_HEADING_UNDERLINE
        {
            return if t.text().trim_start().starts_with('=') {
                1
            } else {
                2
            };
        }
    }
    1
}

fn blockquote_blocks(node: &SyntaxNode) -> Vec<Block> {
    let mut out = Vec::new();
    for child in node.children() {
        collect_block(&child, &mut out);
    }
    out
}

fn code_block(node: &SyntaxNode) -> Block {
    let raw_format = code_block_raw_format(node);
    let attr = code_block_attr(node);
    let is_fenced = node
        .children()
        .any(|c| c.kind() == SyntaxKind::CODE_FENCE_OPEN);
    let mut content = code_content_text(node, fenced_in_blockquote(node, is_fenced));
    while content.ends_with('\n') {
        content.pop();
    }
    if is_fenced {
        content = strip_leading_spaces_per_line(&content, pre_fence_indent_columns(node));
    } else {
        content = strip_indented_code_indent(&content);
    }
    if let Some(fmt) = raw_format {
        return Block::Raw(fmt, content);
    }
    Block::Code(attr, content)
}

/// Pandoc's raw-attribute syntax (`Ext_raw_attribute`) treats a fenced code
/// block whose info string is exactly `{=format}` as a `RawBlock` of that
/// format rather than a `CodeBlock`. The brace contents must start with `=`
/// followed by a non-empty token, with no other classes/ids/key-value pairs.
fn code_block_raw_format(node: &SyntaxNode) -> Option<String> {
    let open = node
        .children()
        .find(|c| c.kind() == SyntaxKind::CODE_FENCE_OPEN)?;
    let info = open
        .children()
        .find(|c| c.kind() == SyntaxKind::CODE_INFO)?;
    let raw = info.text().to_string();
    let trimmed = raw.trim();
    let inner = trimmed
        .strip_prefix('{')
        .and_then(|s| s.strip_suffix('}'))?;
    let inner = inner.trim();
    let format = inner.strip_prefix('=')?.trim();
    if format.is_empty() || format.contains(char::is_whitespace) {
        return None;
    }
    Some(format.to_string())
}

fn code_block_attr(node: &SyntaxNode) -> Attr {
    let Some(open) = node
        .children()
        .find(|c| c.kind() == SyntaxKind::CODE_FENCE_OPEN)
    else {
        return Attr::default();
    };
    let Some(info) = open.children().find(|c| c.kind() == SyntaxKind::CODE_INFO) else {
        return Attr::default();
    };
    let has_bare_attrs = info.children_with_tokens().any(|el| {
        matches!(
            el.kind(),
            SyntaxKind::ATTR_ID | SyntaxKind::ATTR_CLASS | SyntaxKind::ATTR_KEY_VALUE
        )
    });
    let has_chunk_options = info
        .children()
        .any(|c| c.kind() == SyntaxKind::CHUNK_OPTIONS);
    if has_bare_attrs && !has_chunk_options {
        let mut attr = read_bare_attr_children(&info);
        if let Some(lang) = info
            .children_with_tokens()
            .find(|el| el.kind() == SyntaxKind::CODE_LANGUAGE)
            .and_then(|el| el.as_token().map(|t| t.text().to_string()))
        {
            attr.classes.insert(0, normalize_lang_id(&lang));
        }
        return attr;
    }

    let raw = info.text().to_string();
    let trimmed = raw.trim();
    if let Some(inner) = trimmed.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
        return parse_attr_block(inner);
    }
    if let Some(brace) = trimmed.find('{')
        && trimmed.ends_with('}')
    {
        let lang = trimmed[..brace].trim();
        let attr_inner = &trimmed[brace + 1..trimmed.len() - 1];
        let mut attr = parse_attr_block(attr_inner);
        if !lang.is_empty() {
            attr.classes.insert(0, normalize_lang_id(lang));
        }
        return attr;
    }
    if !trimmed.is_empty() {
        return Attr {
            id: String::new(),
            classes: vec![normalize_lang_id(trimmed)],
            kvs: Vec::new(),
        };
    }
    Attr::default()
}

/// Mirrors pandoc's `toLanguageId` (Markdown reader): lowercases the language
/// identifier and applies the GitHub-syntax-highlighting normalizations
/// (`c++` → `cpp`, `objective-c` → `objectivec`).
fn normalize_lang_id(lang: &str) -> String {
    let lower = lang.to_ascii_lowercase();
    match lower.as_str() {
        "c++" => "cpp".to_string(),
        "objective-c" => "objectivec".to_string(),
        _ => lower,
    }
}

/// Pandoc strips up to four leading spaces (or one tab) from each line of an
/// indented code block. The CST keeps the indent as part of CODE_CONTENT, so
/// we remove it here.
fn strip_indented_code_indent(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for (i, line) in s.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let expanded = expand_tabs_to_4(line);
        let stripped = if let Some(rest) = expanded.strip_prefix("    ") {
            rest.to_string()
        } else if let Some(rest) = expanded.strip_prefix('\t') {
            rest.to_string()
        } else {
            expanded
        };
        out.push_str(&stripped);
    }
    out
}

/// Expand `\t` to spaces using 4-column tab stops, starting from column 0
/// of `line`. Pandoc applies this to indented code blocks before stripping
/// the leading 4-column indent so the body byte-equals what pandoc emits.
fn expand_tabs_to_4(line: &str) -> String {
    let mut col = 0usize;
    expand_tabs_from_col(line, &mut col)
}

/// Column-carrying twin of [`expand_tabs_to_4`]: expands `text` starting at
/// `*col` and leaves `*col` at the column the expansion ended on (reset by
/// any newline).
///
/// Needed when a line is expanded piecewise, token by token — pandoc's
/// `tabFilter` runs over the whole source line before any container prefix
/// is stripped, so a tab inside a quoted code body has to reach the tab stop
/// it would reach counting the `> ` marker.
fn expand_tabs_from_col(text: &str, col: &mut usize) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\t' => {
                let next = (*col / 4 + 1) * 4;
                for _ in *col..next {
                    out.push(' ');
                }
                *col = next;
            }
            '\n' => {
                out.push(c);
                *col = 0;
            }
            _ => {
                out.push(c);
                *col += 1;
            }
        }
    }
    out
}

/// A fenced code block whose immediate container is a blockquote — the one
/// place a line-start `WHITESPACE` inside `CODE_CONTENT` can be dropped
/// token-wise.
///
/// Everywhere else the host indent has to come off by *column*
/// ([`strip_leading_spaces_per_line`]), because the emitter's token boundary
/// is not column-exact once tabs are involved: for a `:\t` definition marker
/// (content column 4) the emitter peels `"\t\t"` — 8 columns — into the
/// prefix token, and dropping that whole token loses 4 columns of code
/// (corpus 44). Inside a blockquote there is no such column arithmetic: the
/// whitespace is either a marker's padding or pandoc's own lazy-line gobble,
/// both of which the emitter reproduces exactly.
///
/// Restricted to fenced blocks because an indented block's line-start
/// whitespace is its significant indent, emitted as a token of its own after
/// any marker.
fn fenced_in_blockquote(node: &SyntaxNode, is_fenced: bool) -> bool {
    is_fenced && node.parent().map(|p| p.kind()) == Some(SyntaxKind::BLOCK_QUOTE)
}

/// Rebuild a code block's payload from its `CODE_CONTENT` children, dropping
/// the container prefix the emitters interleave there.
///
/// For losslessness a block parser re-emits each *continuation* line's
/// container prefix inside `CODE_CONTENT` as `LINE_PREFIX` tokens, so the
/// node's raw text is the source line, not the code. Pandoc sees only what
/// survives container stripping.
///
/// Marker bytes (`>` and the one padding space each owns) are always
/// dropped: a `>` is never code, and no caller compensates for one. Prefix
/// *indent* is different: the emitter's peel is not column-exact when tabs
/// are in play (a straddling tab cannot be split byte-losslessly), so its
/// expanded text stays in the string for the caller's column-based
/// [`strip_leading_spaces_per_line`] to measure — exactly like line-start
/// `WHITESPACE`, which is host indent the emitter never peeled. The
/// `LINE_PREFIX` kind bounds this walk structurally (genuine content can no
/// longer be mistaken for prefix); the marker-vs-indent split within a
/// tagged run is byte-driven.
///
/// `drop_indent` drops that line-start indent here instead. Only
/// [`fenced_in_blockquote`] sets it — see that function for why the token
/// boundary is trustworthy there and nowhere else. With it clear, an
/// indented block keeps its significant indent and a fenced one keeps a
/// host indent the caller will strip by column.
fn code_content_text(node: &SyntaxNode, drop_indent: bool) -> String {
    let is_marker_piece = |el: &crate::syntax::SyntaxElement| {
        el.kind() == SyntaxKind::LINE_PREFIX && {
            el.as_token()
                .is_some_and(|t| t.text().contains(|c: char| !c.is_whitespace()))
        }
    };
    let mut out = String::new();
    for content in node
        .children()
        .filter(|c| c.kind() == SyntaxKind::CODE_CONTENT)
    {
        let elements: Vec<crate::syntax::SyntaxElement> = content.children_with_tokens().collect();
        // The first indented line's quote marker is outside CODE_CONTENT.
        // Start tab expansion at the whitespace token's actual source column.
        let first_indent = content
            .first_token()
            .filter(|token| token.kind() == SyntaxKind::WHITESPACE && token.text().contains('\t'));
        let mut col = first_indent.as_ref().map_or(0, source_column);
        let mut in_prefix = true;
        let mut saw_bq = first_indent.as_ref().and_then(quote_tab_indent).is_some();
        for (i, el) in elements.iter().enumerate() {
            let Some(token) = el.as_token() else {
                let text = el.as_node().expect("element is a node").text().to_string();
                let expanded = expand_tabs_from_col(&text, &mut col);
                in_prefix = expanded.ends_with('\n');
                saw_bq = false;
                out.push_str(&expanded);
                continue;
            };
            if matches!(token.kind(), SyntaxKind::NEWLINE | SyntaxKind::BLANK_LINE) {
                out.push_str(token.text());
                col = 0;
                in_prefix = true;
                saw_bq = false;
                continue;
            }
            let expanded = expand_tabs_from_col(token.text(), &mut col);
            if !in_prefix {
                out.push_str(&expanded);
                continue;
            }
            if is_marker_piece(el) {
                saw_bq = token.text().ends_with('>');
                continue;
            }
            match token.kind() {
                SyntaxKind::LINE_PREFIX | SyntaxKind::WHITESPACE => {
                    let next_is_marker = elements.get(i + 1).is_some_and(is_marker_piece);
                    let rest = if saw_bq {
                        expanded.strip_prefix(' ').unwrap_or(&expanded)
                    } else {
                        expanded.as_str()
                    };
                    saw_bq = false;
                    if next_is_marker || drop_indent || rest.is_empty() {
                        continue;
                    }
                    out.push_str(rest);
                    in_prefix = false;
                }
                _ => {
                    in_prefix = false;
                    if saw_bq && token.text().starts_with('\t') {
                        out.push_str(&expanded[1..]);
                    } else {
                        out.push_str(&expanded);
                    }
                }
            }
        }
    }
    out
}

fn html_block(node: &SyntaxNode) -> Block {
    let mut content = node.text().to_string();
    while content.ends_with('\n') {
        content.pop();
    }
    Block::Raw("html".to_string(), content)
}

/// Project an `HTML_BLOCK_RAW` node — a single-construct opaque HTML
/// block (comment, processing instruction, or verbatim raw-text element)
/// — into exactly one `RawBlock "html"`. The parser tagged the wrapper
/// at parse time (the `HTML_BLOCK_DIV` precedent), so the projector
/// routes by CST kind instead of re-sniffing the leading bytes the way
/// the legacy `emit_html_block` arm still does for unlifted CommonMark
/// `HTML_BLOCK`s. Blockquote `> ` prefix markers and the list-item
/// line-start indent are stripped via
/// `collect_html_block_text_skip_bq_markers`.
fn html_raw_block(node: &SyntaxNode, out: &mut Vec<Block>) {
    let content = collect_html_block_text_skip_bq_markers(node);
    out.push(Block::Raw(
        "html".to_string(),
        html_raw_block_text(&content),
    ));
}

/// Trim an opaque single-construct HTML block's collected text to
/// pandoc-native's `RawBlock` text: drop trailing ASCII whitespace
/// (newlines, spaces, tabs) and strip 1-3 leading spaces of first-line
/// indent (the HTML-block scanner accepts ≤ 3 leading spaces but pandoc
/// doesn't round-trip them into the RawBlock). Interior whitespace and
/// tab indents are preserved (e.g. `<pre>foo\n   </pre>` keeps the
/// indented close). Mirrors the trailing-trim + leading-strip the
/// legacy `emit_html_block` applies before its early `RawBlock` return.
fn html_raw_block_text(content: &str) -> String {
    let mut content = content.to_string();
    while content
        .as_bytes()
        .last()
        .is_some_and(|b| matches!(b, b'\n' | b'\r' | b' ' | b'\t'))
    {
        content.pop();
    }
    let leading_ws = content
        .as_bytes()
        .iter()
        .position(|&b| b != b' ' && b != b'\t')
        .unwrap_or(content.len());
    let strip_first_line_indent = leading_ws > 0
        && leading_ws <= 3
        && content.as_bytes()[..leading_ws].iter().all(|&b| b == b' ');
    if strip_first_line_indent {
        content[leading_ws..].to_string()
    } else {
        content
    }
}

/// Project an `HTML_BLOCK_DIV` node (a Pandoc-dialect-lifted
/// `<div ...>...</div>` block) into a `Block::Div`.
///
/// Walks the structural CST: attributes come from the open
/// `HTML_BLOCK_TAG`'s `HTML_ATTRS` descendant (Phase 1's structural
/// lift) and inner blocks from any non-tag CST children (Phase 6's
/// structural lift — `PARAGRAPH`, `HEADING`, nested `HTML_BLOCK_DIV`,
/// etc., produced when the parser recursively parses the inner
/// content of a `<div>...</div>` body).
///
/// All currently exercised `<div>` shapes lift structurally (clean
/// multi-line, open-trailing, butted-close, indented-close, same-
/// line, empty / blank-only, and bq-wrapped shapes). The defensive
/// fallback below emits an empty `Div` if a future parser change
/// somehow yields an unlifted `HTML_BLOCK_DIV` — that would be a
/// parser bug, not something the projector should silently reparse.
fn html_div_block(node: &SyntaxNode) -> Block {
    let attr = cst_div_open_tag_attr(node);
    if div_has_structural_inner(node) {
        let mut blocks = Vec::new();
        for child in node.children() {
            match child.kind() {
                SyntaxKind::HTML_BLOCK_TAG | SyntaxKind::BLANK_LINE => {}
                _ => collect_block(&child, &mut blocks),
            }
        }
        return Block::Div(attr, blocks);
    }
    debug_assert!(
        false,
        "HTML_BLOCK_DIV without structural inner shape — parser regression"
    );
    Block::Div(attr, Vec::new())
}

fn collect_html_block_text_skip_bq_markers(node: &SyntaxNode) -> String {
    let mut out = String::new();
    for token in node
        .descendants_with_tokens()
        .filter_map(|el| el.into_token())
    {
        if token.kind() != SyntaxKind::LINE_PREFIX {
            out.push_str(token.text());
        }
    }
    out
}

fn div_has_structural_inner(node: &SyntaxNode) -> bool {
    let mut tags = node
        .children()
        .filter(|c| c.kind() == SyntaxKind::HTML_BLOCK_TAG);
    let Some(open_tag) = tags.next() else {
        return false;
    };
    let close_tag = tags.next();
    if tags.next().is_some() {
        return false;
    }
    if !html_block_open_tag_is_clean(&open_tag) {
        return false;
    }
    if let Some(close_tag) = close_tag.as_ref()
        && !html_block_close_tag_is_clean(close_tag)
    {
        return false;
    }
    !node
        .children()
        .any(|c| c.kind() == SyntaxKind::HTML_BLOCK_CONTENT)
}

fn html_block_open_tag_is_clean(open_tag: &SyntaxNode) -> bool {
    let mut seen_gt = false;
    for child in open_tag.children_with_tokens() {
        let NodeOrToken::Token(t) = child else {
            continue;
        };
        if !seen_gt {
            if t.kind() == SyntaxKind::TEXT && t.text().ends_with('>') {
                seen_gt = true;
            }
        } else if t.kind() != SyntaxKind::NEWLINE {
            return false;
        }
    }
    seen_gt
}

fn html_block_close_tag_is_clean(close_tag: &SyntaxNode) -> bool {
    for child in close_tag.children_with_tokens() {
        if let NodeOrToken::Token(t) = child
            && t.kind() == SyntaxKind::TEXT
        {
            return t.text().starts_with("</");
        }
    }
    false
}

fn cst_div_open_tag_attr(node: &SyntaxNode) -> Attr {
    let Some(open_tag) = node
        .children()
        .find(|c| c.kind() == SyntaxKind::HTML_BLOCK_TAG)
    else {
        return Attr::default();
    };
    let mut attr = Attr::default();
    for region in open_tag
        .children()
        .filter(|c| c.kind() == SyntaxKind::HTML_ATTRS)
    {
        let part = attr_from_html_attrs_node(&region);
        if attr.id.is_empty() && !part.id.is_empty() {
            attr.id = part.id;
        }
        attr.classes.extend(part.classes);
        attr.kvs.extend(part.kvs);
    }
    attr
}

/// Project an `HTML_BLOCK` node into one or more `Block`s.
///
/// Pandoc's `markdown_in_html_blocks` extension (default-on under `markdown`
/// flavor) splits an HTML block at every complete *block-level* HTML tag:
/// each open or close tag emits its own `RawBlock`, and intervening
/// non-tag bytes are parsed as fresh markdown and emitted as `Plain` (or
/// `Para` for chunks separated by blank lines). Inline-only tags
/// (`<em>`, `<a>`, `<input>`, `<br>`, …) are not splitters — they pass
/// through as `RawInline` inside the surrounding `Plain` content.
///
/// Verbatim constructs are preserved as a single `RawBlock`: comments,
/// `<script>` / `<style>` / `<pre>` / `<textarea>`, processing
/// instructions, declarations, and CDATA. Balanced `<div>...</div>` is
/// handled at parse time (HTML_BLOCK_DIV lift) and routed through
/// `html_div_block`, not the splitter.
fn emit_html_block(node: &SyntaxNode, out: &mut Vec<Block>) {
    if html_block_has_structural_lift(node) {
        emit_html_block_structural(node, out);
        return;
    }
    if html_block_is_standalone_tag_sequence(node) {
        emit_html_block_structural(node, out);
        return;
    }
    if html_block_has_open_only_structural_lift(node) {
        emit_html_block_structural(node, out);
        return;
    }
    let mut content = collect_html_block_text_skip_bq_markers(node);
    while content
        .as_bytes()
        .last()
        .is_some_and(|b| matches!(b, b'\n' | b'\r' | b' ' | b'\t'))
    {
        content.pop();
    }
    let leading_ws = content
        .as_bytes()
        .iter()
        .position(|&b| b != b' ' && b != b'\t')
        .unwrap_or(content.len());
    let trimmed = &content[leading_ws..];
    let strip_first_line_indent = leading_ws > 0
        && leading_ws <= 3
        && content.as_bytes()[..leading_ws].iter().all(|&b| b == b' ');
    if trimmed.starts_with("<!--")
        || trimmed.starts_with("<?")
        || trimmed.starts_with("<![CDATA[")
        || trimmed.starts_with("<!")
        || is_raw_text_element_open(trimmed)
    {
        let raw = if strip_first_line_indent {
            content[leading_ws..].to_string()
        } else {
            content
        };
        out.push(Block::Raw("html".to_string(), raw));
        return;
    }
    let walker_input = if strip_first_line_indent {
        &content[leading_ws..]
    } else {
        content.as_str()
    };
    split_html_block_by_tags(walker_input, out);
}

/// True when an `HTML_BLOCK` carries the Fix #4 structural lift shape:
/// exactly two `HTML_BLOCK_TAG` children (open + close), both "clean"
/// (open ends at `>`, close starts with `</`), and no
/// `HTML_BLOCK_CONTENT` (which would mark an unlifted opaque body).
/// Empty bodies (only the two tags, with optional `BLANK_LINE` in
/// between) still count as lifted — they project as RawBlock +
/// RawBlock with nothing in between, matching pandoc.
fn html_block_has_structural_lift(node: &SyntaxNode) -> bool {
    let mut tags = node
        .children()
        .filter(|c| c.kind() == SyntaxKind::HTML_BLOCK_TAG);
    let Some(open_tag) = tags.next() else {
        return false;
    };
    let Some(close_tag) = tags.next() else {
        return false;
    };
    if tags.next().is_some() {
        return false;
    }
    if !html_block_open_tag_is_clean(&open_tag) {
        return false;
    }
    if !html_block_close_tag_is_clean(&close_tag) {
        return false;
    }
    !node
        .children()
        .any(|c| c.kind() == SyntaxKind::HTML_BLOCK_CONTENT)
}

/// True when an opaque `HTML_BLOCK` carries the Phase 7b standalone-tag
/// split shape: two or more `HTML_BLOCK_TAG` node children, no
/// `HTML_BLOCK_CONTENT`, and no other block children. The parser emits
/// this only for a single line that is entirely consecutive standalone
/// block-level tags (closing tags + void block tags), so each
/// `HTML_BLOCK_TAG` wraps exactly one tag and projecting one `RawBlock`
/// per tag via `emit_html_block_structural` is faithful. A baked
/// multi-tag TEXT (the legacy CommonMark / blockquote shape) is a single
/// `HTML_BLOCK_TAG` and does NOT match — it stays on the byte walker.
fn html_block_is_standalone_tag_sequence(node: &SyntaxNode) -> bool {
    let mut tag_count = 0usize;
    for child in node.children() {
        match child.kind() {
            SyntaxKind::HTML_BLOCK_TAG => tag_count += 1,
            SyntaxKind::BLANK_LINE => {}
            _ => return false,
        }
    }
    tag_count >= 2
}

/// True when an `HTML_BLOCK` carries the Phase 7c open-only lift shape:
/// exactly one `HTML_BLOCK_TAG` (a clean open, ending at `>`), no
/// `HTML_BLOCK_CONTENT`, and at least one structural block child. The
/// parser emits this for a non-div strict-block / inline-block open tag
/// with a trailing body and no matching close (`<section>foo`,
/// `<video>foo\nbar`). Projecting via `emit_html_block_structural` emits
/// the open tag as a lone `RawBlock` and the body as sibling blocks,
/// matching pandoc-native. A lone open tag with no body (`<section>`)
/// has no block child and stays on the byte walker (single RawBlock).
fn html_block_has_open_only_structural_lift(node: &SyntaxNode) -> bool {
    let mut tags = node
        .children()
        .filter(|c| c.kind() == SyntaxKind::HTML_BLOCK_TAG);
    let Some(open_tag) = tags.next() else {
        return false;
    };
    if tags.next().is_some() {
        return false;
    }
    if !html_block_open_tag_is_clean(&open_tag) {
        return false;
    }
    if node
        .children()
        .any(|c| c.kind() == SyntaxKind::HTML_BLOCK_CONTENT)
    {
        return false;
    }
    node.children().any(|c| {
        !matches!(
            c.kind(),
            SyntaxKind::HTML_BLOCK_TAG | SyntaxKind::BLANK_LINE
        )
    })
}

/// Emit an `HTML_BLOCK` whose body has been structurally lifted: walk
/// its CST children, projecting the open/close `HTML_BLOCK_TAG`s as
/// `RawBlock` (one each, trailing newlines trimmed to match pandoc-
/// native's tag-only emission) and inner block children through
/// `collect_block`. `BLANK_LINE` children are skipped (they don't
/// project to anything in pandoc-native).
fn emit_html_block_structural(node: &SyntaxNode, out: &mut Vec<Block>) {
    for child in node.children() {
        match child.kind() {
            SyntaxKind::HTML_BLOCK_TAG => {
                let text = open_tag_raw_block_text(&child);
                out.push(Block::Raw("html".to_string(), text));
            }
            SyntaxKind::BLANK_LINE => {}
            _ => collect_block(&child, out),
        }
    }
}

/// Produce the `RawBlock` text for an `HTML_BLOCK_TAG` (open or close)
/// under the structural lift. Trailing newlines are always trimmed
/// (pandoc emits the tag bytes only). When the tag contains an
/// `HTML_ATTRS` structural region, the text is canonicalized to
/// pandoc's single-line form `<tagname attr1 attr2 ...>`:
/// multi-line opens collapse to one line, inter-attribute whitespace
/// normalizes to a single space, and any trailing whitespace before
/// `>` is dropped. Open tags without structural HTML_ATTRS (e.g.
/// `<form>`) and close tags (`</form>`) keep their literal text.
fn open_tag_raw_block_text(tag: &SyntaxNode) -> String {
    let has_attrs = tag.children().any(|c| c.kind() == SyntaxKind::HTML_ATTRS);
    if has_attrs {
        let mut name_prefix: Option<String> = None;
        let mut attrs: Vec<String> = Vec::new();
        for child in tag.children_with_tokens() {
            match child {
                NodeOrToken::Token(t) if t.kind() == SyntaxKind::TEXT => {
                    let text = t.text();
                    if name_prefix.is_none() && text.starts_with('<') {
                        if let Some(gt_idx) = text.find('>') {
                            return text[..=gt_idx].to_string();
                        }
                        name_prefix = Some(text.to_string());
                    }
                }
                NodeOrToken::Node(n) if n.kind() == SyntaxKind::HTML_ATTRS => {
                    let attr_text = n.text().to_string();
                    let trimmed = attr_text.trim();
                    if !trimmed.is_empty() {
                        attrs.push(trimmed.to_string());
                    }
                }
                _ => {}
            }
        }
        let mut result = name_prefix.unwrap_or_default();
        for attr in &attrs {
            result.push(' ');
            result.push_str(attr);
        }
        result.push('>');
        return result;
    }
    let mut text = String::new();
    for child in tag.children_with_tokens() {
        if let NodeOrToken::Token(t) = child {
            if t.kind() == SyntaxKind::LINE_PREFIX {
                continue;
            }
            if text.is_empty() && t.kind() == SyntaxKind::WHITESPACE {
                continue;
            }
            text.push_str(t.text());
        }
    }
    while text.ends_with('\n') {
        text.pop();
    }
    text
}

/// Walk `content`'s bytes and split at every complete block-level HTML tag.
/// Each tag emits its own `RawBlock`; intervening text is flushed via
/// [`flush_html_block_text`]. Balanced `<div>...</div>` pairs (depth-aware)
/// project to `Block::Div`.
///
/// Tag classification follows pandoc:
/// - **Strict block tags** (pandoc's `blockHtmlTags`) always split.
/// - **Inline-block tags** (pandoc's `eitherBlockOrInline` set —
///   `<iframe>`, `<button>`, `<video>`, …) split with a matched-pair
///   3-way lift only at fresh-block positions; inside an existing
///   inline run they pass through as raw inline HTML. The
///   `inline_pending` flag tracks whether any non-whitespace content
///   (text bytes or non-splitting tags) has appeared since the last
///   splitter — when true, we don't split on inline-block tags.
fn split_html_block_by_tags(content: &str, out: &mut Vec<Block>) {
    use crate::parser::blocks::html_blocks::{
        is_pandoc_block_tag_name, is_pandoc_inline_block_tag_name, is_pandoc_void_block_tag_name,
    };
    use crate::parser::inlines::inline_html::{parse_close_tag, parse_open_tag};

    let bytes = content.as_bytes();
    let mut i = 0usize;
    let mut text_start = 0usize;
    let mut inline_pending = false;
    let mut consecutive_newlines = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\n' {
            consecutive_newlines += 1;
            if consecutive_newlines >= 2 {
                inline_pending = false;
            }
            i += 1;
            continue;
        }
        consecutive_newlines = 0;
        if b != b'<' {
            if !b.is_ascii_whitespace() {
                inline_pending = true;
            }
            i += 1;
            continue;
        }
        let rest = &content[i..];
        let open_end = parse_open_tag(rest);
        let close_end = parse_close_tag(rest);
        let Some((tag_end, is_close)) = open_end
            .map(|n| (n, false))
            .or_else(|| close_end.map(|n| (n, true)))
        else {
            inline_pending = true;
            i += 1;
            continue;
        };
        let tag_text = &rest[..tag_end];
        let Some(name) = extract_html_tag_name(tag_text) else {
            inline_pending = true;
            i += 1;
            continue;
        };
        if is_pandoc_block_tag_name(name) {
            if i > text_start {
                flush_html_block_text(&content[text_start..i], out);
            }
            out.push(Block::Raw("html".to_string(), tag_text.to_string()));
            i += tag_end;
            text_start = i;
            inline_pending = false;
            continue;
        }
        if is_pandoc_inline_block_tag_name(name) {
            if !inline_pending {
                if !is_close
                    && let Some((close_start, close_end)) =
                        find_matching_html_close_with_start(content, i, name)
                    && !interior_starts_with_void_block_tag(content, i + tag_end)
                {
                    if i > text_start {
                        flush_html_block_text(&content[text_start..i], out);
                    }
                    out.push(Block::Raw("html".to_string(), tag_text.to_string()));
                    let interior = &content[i + tag_end..close_start];
                    flush_html_block_text(interior, out);
                    let close_text = &content[close_start..close_end];
                    out.push(Block::Raw("html".to_string(), close_text.to_string()));
                    i = close_end;
                    text_start = i;
                    inline_pending = false;
                    continue;
                }
                if i > text_start {
                    flush_html_block_text(&content[text_start..i], out);
                }
                out.push(Block::Raw("html".to_string(), tag_text.to_string()));
                i += tag_end;
                text_start = i;
                inline_pending = false;
                continue;
            }
            inline_pending = true;
            i += tag_end;
            continue;
        }
        if is_pandoc_void_block_tag_name(name) {
            if !inline_pending {
                if i > text_start {
                    flush_html_block_text(&content[text_start..i], out);
                }
                out.push(Block::Raw("html".to_string(), tag_text.to_string()));
                i += tag_end;
                text_start = i;
                inline_pending = false;
                continue;
            }
            inline_pending = true;
            i += tag_end;
            continue;
        }
        inline_pending = true;
        i += tag_end;
    }
    if text_start < bytes.len() {
        flush_html_block_tail_text(&content[text_start..], out);
    }
}

/// Reparse inter-tag text as fresh Pandoc markdown. The final `Para`
/// becomes a `Plain` when the text has no trailing blank line (i.e. a
/// closing tag follows immediately): pandoc promotes the last paragraph
/// to `Plain` whenever it is butted up against the next HTML tag.
///
/// Use [`flush_html_block_tail_text`] for text at the END of the HTML
/// block (no tag follows) — the demotion would be wrong there.
fn flush_html_block_text(text: &str, out: &mut Vec<Block>) {
    if text.trim().is_empty() {
        return;
    }
    let trailing_blank = trailing_newlines(text) >= 2;
    let mut blocks = parse_pandoc_blocks(text);
    if blocks.is_empty() {
        return;
    }
    if !trailing_blank
        && let Some(Block::Para(_)) = blocks.last()
        && let Some(Block::Para(inlines)) = blocks.pop()
    {
        blocks.push(Block::Plain(inlines));
    }
    out.extend(blocks);
}

/// Reparse trailing text at the end of an HTML block (no tag follows).
/// Unlike [`flush_html_block_text`], the final `Para` is preserved —
/// pandoc only demotes to `Plain` when butted up against the next tag.
fn flush_html_block_tail_text(text: &str, out: &mut Vec<Block>) {
    if text.trim().is_empty() {
        return;
    }
    let blocks = parse_pandoc_blocks(text);
    out.extend(blocks);
}

fn trailing_newlines(s: &str) -> usize {
    s.bytes().rev().take_while(|&b| b == b'\n').count()
}

/// Whether the slice of `content` starting at `interior_start` (the byte
/// just after an inline-block open tag like `<video>`) begins on its first
/// non-blank line with a void block tag (`<source>`, `<embed>`, `<area>`,
/// `<track>`). When true, pandoc-native abandons the matched-pair lift —
/// the void tag emits as its own `RawBlock` and the closing `</video>`
/// ends up inline inside the trailing paragraph rather than as a
/// matched-pair close. Leading indentation is allowed before the void tag
/// (pandoc still abandons even when the void tag is indented).
fn interior_starts_with_void_block_tag(content: &str, interior_start: usize) -> bool {
    use crate::parser::blocks::html_blocks::is_pandoc_void_block_tag_name;
    use crate::parser::inlines::inline_html::parse_open_tag;

    let bytes = content.as_bytes();
    let mut i = interior_start;
    while i < bytes.len() && matches!(bytes[i], b'\n' | b' ' | b'\t') {
        i += 1;
    }
    if i >= bytes.len() || bytes[i] != b'<' {
        return false;
    }
    let rest = &content[i..];
    let Some(end) = parse_open_tag(rest) else {
        return false;
    };
    extract_html_tag_name(&rest[..end]).is_some_and(is_pandoc_void_block_tag_name)
}

fn extract_html_tag_name(tag_text: &str) -> Option<&str> {
    let bytes = tag_text.as_bytes();
    if bytes.first() != Some(&b'<') {
        return None;
    }
    let start = if bytes.get(1) == Some(&b'/') { 2 } else { 1 };
    let mut end = start;
    while end < bytes.len() && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'-') {
        end += 1;
    }
    if start == end {
        None
    } else {
        Some(&tag_text[start..end])
    }
}

fn find_matching_html_close_with_start(
    content: &str,
    start: usize,
    name: &str,
) -> Option<(usize, usize)> {
    use crate::parser::inlines::inline_html::{parse_close_tag, parse_open_tag};

    let bytes = content.as_bytes();
    let opener_end = parse_open_tag(&content[start..])?;
    let mut i = start + opener_end;
    let mut depth = 1usize;
    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        let rest = &content[i..];
        if let Some(end) = parse_open_tag(rest) {
            let tag = &rest[..end];
            if extract_html_tag_name(tag).is_some_and(|n| n.eq_ignore_ascii_case(name)) {
                depth += 1;
            }
            i += end;
            continue;
        }
        if let Some(end) = parse_close_tag(rest) {
            let tag = &rest[..end];
            if extract_html_tag_name(tag).is_some_and(|n| n.eq_ignore_ascii_case(name)) {
                depth -= 1;
                if depth == 0 {
                    return Some((i, i + end));
                }
            }
            i += end;
            continue;
        }
        i += 1;
    }
    None
}

/// Return true if `s` (with leading `<`) opens a raw-text HTML element where
/// pandoc keeps the entire block verbatim — no markdown parsing inside.
/// Lowercases the tag name for matching; matches when the tag name is
/// followed by whitespace, `>`, `/`, or end-of-string.
fn is_raw_text_element_open(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.is_empty() || bytes[0] != b'<' {
        return false;
    }
    let rest = &bytes[1..];
    for tag in ["script", "style", "pre", "textarea"] {
        if rest.len() < tag.len() {
            continue;
        }
        if rest[..tag.len()].eq_ignore_ascii_case(tag.as_bytes()) {
            let after = rest.get(tag.len()).copied();
            match after {
                None => return true,
                Some(b' ') | Some(b'\t') | Some(b'\n') | Some(b'>') | Some(b'/') => {
                    return true;
                }
                _ => {}
            }
        }
    }
    false
}

/// Iterate `node`'s block-level emission, handling `HTML_BLOCK` splitting
/// (one HTML block can project as several pandoc-native blocks under
/// `markdown_in_html_blocks`) while keeping every other kind one-block.
fn collect_block(node: &SyntaxNode, out: &mut Vec<Block>) {
    if node.kind() == SyntaxKind::HTML_BLOCK_DIV {
        out.push(html_div_block(node));
        return;
    }
    if node.kind() == SyntaxKind::HTML_BLOCK_RAW {
        html_raw_block(node, out);
        return;
    }
    if node.kind() == SyntaxKind::HTML_BLOCK {
        emit_html_block(node, out);
        return;
    }
    if let Some(b) = block_from(node) {
        out.push(b);
    }
}

/// Reparse `text` as Pandoc-flavored markdown and return its top-level
/// blocks. Unlike `parse_cell_text_blocks`, leaves `Para` as `Para` — the
/// caller decides whether the surrounding context demands `Plain`.
fn parse_pandoc_blocks(text: &str) -> Vec<Block> {
    if text.trim().is_empty() {
        return Vec::new();
    }
    let mut options = pandoc_flavor_options();
    REFS_CTX.with(|c| {
        let parent = c.borrow();
        options.pandoc_compat = parent.pandoc_compat;
        options.extensions.four_space_rule = parent.four_space_rule;
    });
    let doc = crate::parse(text, Some(options));
    let outer = REFS_CTX.with(|c| std::mem::take(&mut *c.borrow_mut()));
    let inner_ctx = build_refs_ctx_inherited(
        &doc,
        Some(&outer),
        outer.auto_identifiers,
        outer.pandoc_compat,
        outer.four_space_rule,
        outer.dialect,
    );
    REFS_CTX.with(|c| *c.borrow_mut() = inner_ctx);
    let mut out = Vec::new();
    for child in doc.children() {
        collect_block(&child, &mut out);
    }
    REFS_CTX.with(|c| *c.borrow_mut() = outer);
    out
}

fn tex_block(node: &SyntaxNode) -> Block {
    let four_space_rule = REFS_CTX.with(|c| c.borrow().four_space_rule);
    let mut content = TexBlock::cast(node.clone())
        .expect("TeX block")
        .content(four_space_rule)
        .replace("\r\n", "\n");
    while content.ends_with('\n') {
        content.pop();
    }
    Block::Raw("tex".to_string(), content)
}

fn fenced_div(node: &SyntaxNode) -> Block {
    let attr = node
        .children()
        .find(|c| c.kind() == SyntaxKind::DIV_FENCE_OPEN)
        .and_then(|open| open.children().find(|c| c.kind() == SyntaxKind::DIV_INFO))
        .map(|info| {
            if attr_node_is_structured(&info) {
                attr_from_attribute_node(&info)
            } else {
                parse_div_info(info.text().to_string().trim())
            }
        })
        .unwrap_or_default();
    let list_indent = node
        .ancestors()
        .skip(1)
        .find(|ancestor| ancestor.kind() != SyntaxKind::FENCED_DIV)
        .filter(|parent| ListItem::can_cast(parent.kind()))
        .map(|item| list_item_content_offset(&item));
    let mut blocks = Vec::new();
    for child in node.children() {
        match child.kind() {
            SyntaxKind::DIV_FENCE_OPEN | SyntaxKind::DIV_FENCE_CLOSE => {}
            SyntaxKind::CODE_BLOCK
                if list_indent.is_some()
                    && !child
                        .children()
                        .any(|node| node.kind() == SyntaxKind::CODE_FENCE_OPEN) =>
            {
                blocks.push(code_block_with_extra_strip(&child, list_indent.unwrap()));
            }
            _ => collect_block(&child, &mut blocks),
        }
    }
    Block::Div(attr, blocks)
}

/// Parse pandoc div info: either `{#id .class1 .class2 key=value}` or a single
/// bare class name like `Warning`.
fn parse_div_info(info: &str) -> Attr {
    if info.starts_with('{') && info.ends_with('}') {
        return parse_attr_block(&info[1..info.len() - 1]);
    }
    if !info.is_empty() {
        return Attr {
            id: String::new(),
            classes: vec![info.to_string()],
            kvs: Vec::new(),
        };
    }
    Attr::default()
}

/// Whether an attribute-bearing node (`ATTRIBUTE`, `DIV_INFO`, …) carries the
/// structured `ATTR_*` children the parser emits for a Pandoc `{...}` body. When
/// false the node is an opaque single token (bare-word, raw-inline `{=format}`,
/// MMD `[#id]`, malformed/empty body) and callers fall back to reparsing.
fn attr_node_is_structured(node: &SyntaxNode) -> bool {
    node.children_with_tokens().any(|el| {
        matches!(
            el.kind(),
            SyntaxKind::ATTR_ID
                | SyntaxKind::ATTR_CLASS
                | SyntaxKind::ATTR_UNNUMBERED
                | SyntaxKind::ATTR_KEY_VALUE
        )
    })
}

/// Build an `Attr` from an `ATTRIBUTE` node, reading structured `ATTR_*`
/// children when the parser emitted them and otherwise reparsing the opaque
/// `{...}` body. The structured path mirrors [`parse_attr_block`] semantics
/// (only `.`-prefixed tokens are classes; values strip a `"` pair) so projector
/// output is unchanged.
fn attr_from_attribute_node(attr_node: &SyntaxNode) -> Attr {
    if !attr_node_is_structured(attr_node) {
        let raw = attr_node.text().to_string();
        return raw
            .trim()
            .strip_prefix('{')
            .and_then(|s| s.strip_suffix('}'))
            .map(parse_attr_block)
            .unwrap_or_default();
    }

    read_bare_attr_children(attr_node)
}

fn read_bare_attr_children(node: &SyntaxNode) -> Attr {
    let mut attr = Attr::default();
    for el in node.children_with_tokens() {
        match el.kind() {
            SyntaxKind::ATTR_ID => {
                if let Some(t) = el.as_token() {
                    attr.id = t.text().strip_prefix('#').unwrap_or(t.text()).to_string();
                }
            }
            SyntaxKind::ATTR_CLASS => {
                if let Some(c) = el.as_token().and_then(|t| t.text().strip_prefix('.')) {
                    attr.classes.push(c.to_string());
                }
            }
            SyntaxKind::ATTR_UNNUMBERED => attr.classes.push("unnumbered".to_string()),
            SyntaxKind::ATTR_KEY_VALUE => {
                if let Some(kv) = el.as_node() {
                    let key = attr_kv_child_text(kv, SyntaxKind::ATTR_KEY);
                    if !key.is_empty() {
                        let value = strip_attr_value_quotes(&attr_kv_child_text(
                            kv,
                            SyntaxKind::ATTR_VALUE,
                        ));
                        attr.kvs.push((key, value));
                    }
                }
            }
            _ => {}
        }
    }
    attr
}

fn attr_kv_child_text(kv: &SyntaxNode, kind: SyntaxKind) -> String {
    kv.children_with_tokens()
        .find(|el| el.kind() == kind)
        .and_then(|el| el.as_token().map(|t| t.text().to_string()))
        .unwrap_or_default()
}

fn strip_attr_value_quotes(raw: &str) -> String {
    if raw.len() >= 2 && raw.starts_with('"') && raw.ends_with('"') {
        raw[1..raw.len() - 1].to_string()
    } else {
        raw.to_string()
    }
}

fn strip_any_quotes(raw: &str) -> String {
    let bytes = raw.as_bytes();
    if bytes.len() >= 2 {
        let q = bytes[0];
        if (q == b'"' || q == b'\'') && bytes[bytes.len() - 1] == q {
            return raw[1..raw.len() - 1].to_string();
        }
    }
    raw.to_string()
}

fn attr_from_html_attrs_node(node: &SyntaxNode) -> Attr {
    let mut attr = Attr::default();
    for el in node.children_with_tokens() {
        match el.kind() {
            SyntaxKind::ATTR_ID => {
                if attr.id.is_empty()
                    && let Some(t) = el.as_token()
                {
                    attr.id = decode_html_attr_entities(t.text()).into_owned();
                }
            }
            SyntaxKind::ATTR_CLASS => {
                if let Some(t) = el.as_token() {
                    attr.classes
                        .push(decode_html_attr_entities(t.text()).into_owned());
                }
            }
            SyntaxKind::ATTR_KEY_VALUE => {
                if let Some(kv) = el.as_node() {
                    let key = attr_kv_child_text(kv, SyntaxKind::ATTR_KEY);
                    if !key.is_empty() {
                        let value =
                            strip_any_quotes(&attr_kv_child_text(kv, SyntaxKind::ATTR_VALUE));
                        attr.kvs
                            .push((key, decode_html_attr_entities(&value).into_owned()));
                    }
                }
            }
            _ => {}
        }
    }
    attr
}

fn extract_attr_from_node(parent: &SyntaxNode) -> Attr {
    parent
        .children_with_tokens()
        .find(|el| el.kind() == SyntaxKind::ATTRIBUTE)
        .map(|el| match el {
            NodeOrToken::Node(n) => attr_from_attribute_node(&n),
            NodeOrToken::Token(t) => t
                .text()
                .trim()
                .strip_prefix('{')
                .and_then(|s| s.strip_suffix('}'))
                .map(parse_attr_block)
                .unwrap_or_default(),
        })
        .unwrap_or_default()
}

fn parse_attr_block(s: &str) -> Attr {
    let mut id = String::new();
    let mut classes: Vec<String> = Vec::new();
    let mut kvs: Vec<(String, String)> = Vec::new();
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        match bytes[i] {
            b' ' | b'\t' | b'\n' | b'\r' => {
                i += 1;
            }
            b'#' => {
                let start = i + 1;
                let mut j = start;
                while j < bytes.len() && !matches!(bytes[j], b' ' | b'\t' | b'\n' | b'\r') {
                    j += 1;
                }
                id = s[start..j].to_string();
                i = j;
            }
            b'.' => {
                let start = i + 1;
                let mut j = start;
                while j < bytes.len() && !matches!(bytes[j], b' ' | b'\t' | b'\n' | b'\r') {
                    j += 1;
                }
                classes.push(s[start..j].to_string());
                i = j;
            }
            b'-' => {
                classes.push("unnumbered".to_string());
                i += 1;
            }
            _ => {
                let key_start = i;
                while i < bytes.len() && !matches!(bytes[i], b' ' | b'\t' | b'\n' | b'\r' | b'=') {
                    i += 1;
                }
                let key = s[key_start..i].to_string();
                if i < bytes.len() && bytes[i] == b'=' {
                    i += 1;
                    let value = if i < bytes.len() && bytes[i] == b'"' {
                        i += 1;
                        let v_start = i;
                        while i < bytes.len() && bytes[i] != b'"' {
                            i += 1;
                        }
                        let v = s[v_start..i].to_string();
                        if i < bytes.len() {
                            i += 1;
                        }
                        v
                    } else {
                        let v_start = i;
                        while i < bytes.len() && !matches!(bytes[i], b' ' | b'\t' | b'\n' | b'\r') {
                            i += 1;
                        }
                        s[v_start..i].to_string()
                    };
                    kvs.push((key, value));
                } else if !key.is_empty() {
                    classes.push(key);
                }
            }
        }
    }
    Attr { id, classes, kvs }
}

fn definition_list(node: &SyntaxNode) -> Block {
    let items: Vec<(Vec<Inline>, Vec<Vec<Block>>)> = node
        .children()
        .filter(|c| c.kind() == SyntaxKind::DEFINITION_ITEM)
        .map(|item| {
            let term = item
                .children()
                .find(|c| c.kind() == SyntaxKind::TERM)
                .map(|t| coalesce_inlines(inlines_from(&t)))
                .unwrap_or_default();
            let loose = is_loose_definition_item(&item);
            let defs: Vec<Vec<Block>> = item
                .children()
                .filter(|c| c.kind() == SyntaxKind::DEFINITION)
                .map(|d| definition_blocks(&d, loose))
                .collect();
            (term, defs)
        })
        .collect();
    Block::DefinitionList(items)
}

/// A `DEFINITION_ITEM` is "loose" iff there is a `BLANK_LINE` between the
/// `TERM` (or its preceding term continuations) and the first `DEFINITION`.
/// Pandoc renders loose definitions with `Para` blocks; tight ones use
/// `Plain`. The looseness is per-item (per-term group), not per-definition,
/// and applies to *all* definitions in the item — see pandoc's behavior.
fn is_loose_definition_item(item: &SyntaxNode) -> bool {
    let mut saw_term = false;
    for child in item.children_with_tokens() {
        if let NodeOrToken::Node(n) = child {
            match n.kind() {
                SyntaxKind::TERM => {
                    saw_term = true;
                }
                SyntaxKind::BLANK_LINE if saw_term => {
                    return true;
                }
                SyntaxKind::DEFINITION => {
                    return false;
                }
                _ => {}
            }
        }
    }
    false
}

fn definition_blocks(def_node: &SyntaxNode, loose: bool) -> Vec<Block> {
    let extra = definition_content_offset(def_node);
    let mut out = Vec::new();
    for child in def_node.children() {
        match child.kind() {
            SyntaxKind::PLAIN => {
                let inlines = coalesce_inlines(inlines_from(&child));
                if loose {
                    out.push(Block::Para(inlines));
                } else {
                    out.push(Block::Plain(inlines));
                }
            }
            SyntaxKind::PARAGRAPH => {
                out.push(Block::Para(coalesce_inlines(inlines_from(&child))));
            }
            SyntaxKind::CODE_BLOCK if extra > 0 => {
                out.push(code_block_with_extra_strip(&child, extra));
            }
            _ => collect_block(&child, &mut out),
        }
    }
    out
}

/// Visual column where definition body content starts. The strip later runs
/// against the *tab-expanded* body, so this offset must be measured in
/// columns (tabs round to the next 4-col stop), not raw chars: `:\t` reaches
/// col 4, which is the column the body's strip should remove.
fn definition_content_offset(def_node: &SyntaxNode) -> usize {
    let mut col = 0usize;
    let mut saw_marker = false;
    for el in def_node.children_with_tokens() {
        if let NodeOrToken::Token(t) = el {
            match t.kind() {
                SyntaxKind::DEFINITION_MARKER => {
                    col = advance_col(col, t.text());
                    saw_marker = true;
                }
                SyntaxKind::WHITESPACE if saw_marker => {
                    return advance_col(col, t.text());
                }
                _ if saw_marker => return col,
                _ => {}
            }
        } else if saw_marker {
            return col;
        }
    }
    col
}

fn advance_col(start: usize, s: &str) -> usize {
    let mut col = start;
    for c in s.chars() {
        if c == '\t' {
            col = (col / 4 + 1) * 4;
        } else {
            col += 1;
        }
    }
    col
}

fn line_block(node: &SyntaxNode) -> Block {
    let mut lines: Vec<Vec<Inline>> = Vec::new();
    for line in node
        .children()
        .filter(|c| c.kind() == SyntaxKind::LINE_BLOCK_LINE)
    {
        let mut out = Vec::new();
        let mut has_marker = false;
        for el in line.children_with_tokens() {
            match el {
                NodeOrToken::Token(t) => match t.kind() {
                    SyntaxKind::LINE_BLOCK_MARKER => has_marker = true,
                    SyntaxKind::NEWLINE => {}
                    _ => push_token_inline(&t, &mut out),
                },
                NodeOrToken::Node(n) => out.push(inline_from_node(&n)),
            }
        }
        match lines.last_mut() {
            Some(previous) if !has_marker => {
                previous.push(Inline::Space);
                previous.append(&mut out);
                *previous = coalesce_inlines(std::mem::take(previous));
            }
            _ => lines.push(coalesce_inlines(out)),
        }
    }
    Block::Line(lines)
}

fn latex_command_inline(node: &SyntaxNode) -> Inline {
    let content = node.text().to_string();
    Inline::Raw("tex".to_string(), content)
}

fn bracketed_span_inline(node: &SyntaxNode) -> Inline {
    let is_html = node
        .children_with_tokens()
        .any(|el| matches!(&el, NodeOrToken::Token(t) if t.kind() == SyntaxKind::SPAN_BRACKET_OPEN && t.text().starts_with('<')));
    let attr = node
        .children()
        .find(|n| n.kind() == SyntaxKind::SPAN_ATTRIBUTES)
        .map(|n| {
            if is_html {
                attr_from_html_attrs_node(&n)
            } else {
                attr_from_attribute_node(&n)
            }
        })
        .unwrap_or_default();
    let content = node
        .children()
        .find(|c| c.kind() == SyntaxKind::SPAN_CONTENT)
        .map(|n| coalesce_inlines(inlines_from(&n)))
        .unwrap_or_default();
    Inline::Span(attr, content)
}

fn inline_html_span_inline(node: &SyntaxNode) -> Inline {
    let attr = node
        .children()
        .find(|c| c.kind() == SyntaxKind::HTML_ATTRS)
        .map(|n| attr_from_html_attrs_node(&n))
        .unwrap_or_default();
    let content = node
        .children()
        .find(|c| c.kind() == SyntaxKind::SPAN_CONTENT)
        .map(|n| coalesce_inlines(inlines_from(&n)))
        .unwrap_or_default();
    Inline::Span(attr, content)
}

fn pipe_table(node: &SyntaxNode) -> Option<TableData> {
    let mut header_cells: Vec<Vec<Inline>> = Vec::new();
    let mut body_rows: Vec<Vec<Vec<Inline>>> = Vec::new();
    let mut aligns: Vec<&'static str> = Vec::new();
    let mut caption_inlines: Vec<Inline> = Vec::new();
    let mut caption_attr_from_node: Option<Attr> = None;
    for child in node.children() {
        match child.kind() {
            SyntaxKind::TABLE_HEADER => {
                header_cells = pipe_table_cells(&child);
            }
            SyntaxKind::TABLE_SEPARATOR => {
                aligns = pipe_separator_aligns(&child);
            }
            SyntaxKind::TABLE_ROW => {
                body_rows.push(pipe_table_cells(&child));
            }
            SyntaxKind::TABLE_CAPTION => {
                let (inlines, attr) = pipe_table_caption(&child);
                caption_inlines = inlines;
                caption_attr_from_node = attr;
            }
            _ => {}
        }
    }
    let cols = aligns.len();
    if cols == 0 {
        return None;
    }
    header_cells.truncate(cols);
    for row in &mut body_rows {
        row.truncate(cols);
    }
    let head_rows = if header_cells.is_empty() {
        Vec::new()
    } else {
        vec![cells_to_plain_blocks(header_cells, cols)]
    };
    let body_rows: Vec<Vec<GridCell>> = body_rows
        .into_iter()
        .map(|cells| cells_to_plain_blocks(cells, cols))
        .collect();
    let (attr, caption_inlines) = resolve_caption_attr(caption_inlines, caption_attr_from_node);
    Some(TableData {
        attr,
        caption: caption_inlines,
        aligns,
        widths: vec![None; cols],
        head_rows,
        body_rows,
        foot_rows: Vec::new(),
    })
}

fn pipe_table_cells(row: &SyntaxNode) -> Vec<Vec<Inline>> {
    row.children()
        .filter(|c| c.kind() == SyntaxKind::TABLE_CELL)
        .map(|cell| coalesce_inlines(inlines_from(&cell)))
        .collect()
}

/// Pandoc's `+caption_attributes` extension lifts a trailing `{...}` from a
/// table caption into the Table's outer attribute. Walk the caption inlines
/// from the right looking for a balanced trailing `{...}` span: a Str
/// ending with `}` plus zero or more (Space, Str) pairs back until a Str
/// starts with `{`. If found, parse the brace contents as an attribute
/// block and drop those inlines (plus any preceding Space) from the caption
/// text.
fn extract_caption_attrs(mut inlines: Vec<Inline>) -> (Attr, Vec<Inline>) {
    let last_str_end = inlines
        .iter()
        .rposition(|i| matches!(i, Inline::Str(s) if s.ends_with('}')));
    let Some(end_idx) = last_str_end else {
        return (Attr::default(), inlines);
    };
    let mut start_idx = end_idx;
    let mut found_open = false;
    loop {
        match &inlines[start_idx] {
            Inline::Str(s) => {
                if s.starts_with('{') {
                    found_open = true;
                    break;
                }
            }
            Inline::Space => {}
            _ => return (Attr::default(), inlines),
        }
        if start_idx == 0 {
            break;
        }
        start_idx -= 1;
    }
    if !found_open {
        return (Attr::default(), inlines);
    }
    let mut raw = String::new();
    for el in &inlines[start_idx..=end_idx] {
        match el {
            Inline::Str(s) => raw.push_str(s),
            Inline::Space => raw.push(' '),
            _ => return (Attr::default(), inlines),
        }
    }
    if !(raw.starts_with('{') && raw.ends_with('}')) {
        return (Attr::default(), inlines);
    }
    let inner = &raw[1..raw.len() - 1];
    let attr = parse_attr_block(inner);
    inlines.truncate(start_idx);
    if matches!(inlines.last(), Some(Inline::Space)) {
        inlines.pop();
    }
    (attr, inlines)
}

fn resolve_caption_attr(
    caption_inlines: Vec<Inline>,
    caption_attr_from_node: Option<Attr>,
) -> (Attr, Vec<Inline>) {
    match caption_attr_from_node {
        Some(attr) => (attr, caption_inlines),
        None => extract_caption_attrs(caption_inlines),
    }
}

fn project_table_caption_from(node: &SyntaxNode) -> (Vec<Inline>, Option<Attr>) {
    node.children()
        .find(|c| c.kind() == SyntaxKind::TABLE_CAPTION)
        .map(|n| pipe_table_caption(&n))
        .unwrap_or_else(|| (Vec::new(), None))
}

fn pipe_table_caption(node: &SyntaxNode) -> (Vec<Inline>, Option<Attr>) {
    let mut out = Vec::new();
    let mut caption_attr: Option<Attr> = None;
    let mut after_prefix = false;
    for el in node.children_with_tokens() {
        match el {
            NodeOrToken::Node(n) => {
                if n.kind() == SyntaxKind::TABLE_CAPTION_PREFIX {
                    after_prefix = true;
                    continue;
                }
                if !after_prefix {
                    continue;
                }
                if n.kind() == SyntaxKind::ATTRIBUTE {
                    caption_attr = Some(attr_from_attribute_node(&n));
                    if matches!(out.last(), Some(Inline::Space)) {
                        out.pop();
                    }
                    continue;
                }
                out.push(inline_from_node(&n));
            }
            NodeOrToken::Token(t) => {
                if t.kind() == SyntaxKind::TABLE_CAPTION_PREFIX {
                    after_prefix = true;
                    continue;
                }
                if !after_prefix {
                    continue;
                }
                if t.kind() == SyntaxKind::ATTRIBUTE {
                    let raw = t.text();
                    let inner = raw.trim().trim_start_matches('{').trim_end_matches('}');
                    caption_attr = Some(parse_attr_block(inner));
                    if matches!(out.last(), Some(Inline::Space)) {
                        out.pop();
                    }
                    continue;
                }
                push_token_inline(&t, &mut out);
            }
        }
    }
    (coalesce_inlines(out), caption_attr)
}

fn segment_align(seg: &[SyntaxToken]) -> &'static str {
    let non_ws = |t: &&SyntaxToken| t.kind() != SyntaxKind::TABLE_SEP_WHITESPACE;
    let left = seg
        .iter()
        .find(non_ws)
        .is_some_and(|t| t.kind() == SyntaxKind::TABLE_SEP_COLON);
    let right = seg
        .iter()
        .rev()
        .find(non_ws)
        .is_some_and(|t| t.kind() == SyntaxKind::TABLE_SEP_COLON);
    match (left, right) {
        (true, true) => "AlignCenter",
        (true, false) => "AlignLeft",
        (false, true) => "AlignRight",
        (false, false) => "AlignDefault",
    }
}

fn separator_has_colon(separator: &SyntaxNode) -> bool {
    separator_marker_tokens(separator).any(|t| t.kind() == SyntaxKind::TABLE_SEP_COLON)
}

fn pipe_separator_aligns(separator: &SyntaxNode) -> Vec<&'static str> {
    separator_column_segments(separator)
        .iter()
        .map(|seg| segment_align(seg))
        .collect()
}

fn cells_to_plain_blocks(cells: Vec<Vec<Inline>>, cols: usize) -> Vec<GridCell> {
    let mut out: Vec<GridCell> = cells
        .into_iter()
        .map(|inlines| {
            let blocks = if inlines.is_empty() {
                Vec::new()
            } else {
                vec![Block::Plain(inlines)]
            };
            GridCell::no_span(blocks)
        })
        .collect();
    while out.len() < cols {
        out.push(GridCell::no_span(Vec::new()));
    }
    out
}

/// Pandoc-style `show` for `Double`. Decimal in `[0.1, 1e7)`, scientific
/// otherwise. Always emits a fractional component (`1.0` not `1`). Used for
/// `ColWidth N` rendering, where N is in `(0.0, 1.0)` for our cases.
fn show_double(x: f64) -> String {
    if x == 0.0 {
        return "0.0".to_string();
    }
    let abs = x.abs();
    if (0.1..1e7).contains(&abs) {
        let s = format!("{x}");
        if s.contains('.') || s.contains('e') {
            s
        } else {
            format!("{s}.0")
        }
    } else {
        let s = format!("{x:e}");
        if let Some((m, e)) = s.split_once('e') {
            if m.contains('.') {
                s
            } else {
                format!("{m}.0e{e}")
            }
        } else {
            s
        }
    }
}

/// Project a `SIMPLE_TABLE` node. Pandoc's "simple" table form:
///
/// ```text
///    Col1     Col2
/// -------- --------    ← TABLE_SEPARATOR (dash runs define columns)
///   data1    data2
///
/// Table: optional caption
/// ```
///
/// Headerless variant skips the header row and uses dash runs both above
/// and below the data. Alignment is derived from each header cell's
/// position relative to its column's dash run boundaries. For headerless
/// tables, alignment derives from the *first data row*.
fn simple_table(node: &SyntaxNode) -> Option<TableData> {
    let separator = node
        .children()
        .find(|c| c.kind() == SyntaxKind::TABLE_SEPARATOR)?;
    let cols = simple_table_dash_runs(&separator);
    if cols.is_empty() {
        return None;
    }
    let header = node
        .children()
        .find(|c| c.kind() == SyntaxKind::TABLE_HEADER);
    let body_rows_nodes: Vec<SyntaxNode> = node
        .children()
        .filter(|c| c.kind() == SyntaxKind::TABLE_ROW)
        .collect();
    let aligns = if let Some(h) = &header {
        simple_table_aligns(h, &cols)
    } else if let Some(r0) = body_rows_nodes.first() {
        simple_table_aligns(r0, &cols)
    } else {
        vec!["AlignDefault"; cols.len()]
    };
    let head_rows = match &header {
        Some(h) => {
            let cells: Vec<Vec<Inline>> = simple_table_row_cells(h);
            vec![cells_to_plain_blocks(cells, cols.len())]
        }
        None => Vec::new(),
    };
    let body_rows: Vec<Vec<GridCell>> = body_rows_nodes
        .iter()
        .map(|r| cells_to_plain_blocks(simple_table_row_cells(r), cols.len()))
        .collect();
    let (caption_inlines, caption_attr_from_node) = project_table_caption_from(node);
    let (attr, caption_inlines) = resolve_caption_attr(caption_inlines, caption_attr_from_node);
    Some(TableData {
        attr,
        caption: caption_inlines,
        aligns,
        widths: vec![None; cols.len()],
        head_rows,
        body_rows,
        foot_rows: Vec::new(),
    })
}

/// Byte length of the container prefix at the start of `node` — its
/// leading run of `LINE_PREFIX` tokens.
///
/// A table nested in a container carries its prefix on every line it owns,
/// but the *first* line's prefix belongs to the enclosing container and
/// sits outside the table. Column geometry is byte offsets into these lines,
/// so a `TABLE_HEADER` would otherwise be measured from a different origin
/// than the `TABLE_SEPARATOR` that defines its columns.
fn container_prefix_len(node: &SyntaxNode) -> usize {
    node.children_with_tokens()
        .map_while(|el| {
            el.into_token()
                .filter(|t| t.kind() == SyntaxKind::LINE_PREFIX)
                .map(|t| t.text().len())
        })
        .sum()
}

fn simple_table_dash_runs(separator: &SyntaxNode) -> Vec<(usize, usize)> {
    let node_start =
        u32::from(separator.text_range().start()) + container_prefix_len(separator) as u32;
    separator_marker_tokens(separator)
        .filter(|t| t.kind() == SyntaxKind::TABLE_SEP_DASHES)
        .map(|t| {
            let s = (u32::from(t.text_range().start()) - node_start) as usize;
            (s, s + t.text().len() - 1)
        })
        .collect()
}

fn simple_table_row_cells(row: &SyntaxNode) -> Vec<Vec<Inline>> {
    row.children()
        .filter(|c| c.kind() == SyntaxKind::TABLE_CELL)
        .map(|cell| coalesce_inlines(inlines_from(&cell)))
        .collect()
}

/// Derive alignments for a simple-table header (or first data row) by
/// comparing each cell's *visible* (whitespace-trimmed) column range to
/// the corresponding dash run. Multiline-table TABLE_CELL nodes include
/// the padding whitespace within the column slice, so we have to peel
/// off leading/trailing whitespace before applying the flushness rule.
/// (Single-line simple-table cells already exclude padding whitespace,
/// but the trim is a no-op there.)
///
/// This restates pandoc's `alignType` (`Readers/Markdown.hs`) in terms of
/// ranges. Pandoc slices the row from the column start, right-trims it to
/// `x`, and asks two questions:
///
/// - `leftSpace`: does `x` begin with a space? The slice starts at
///   `col_start`, so that holds exactly when the first visible character is
///   further right, i.e. `visible_start > col_start`.
/// - `rightSpace`: is `realLength x < len` (the dash run's length)? `x` runs
///   from `col_start` through the last visible character, so that holds
///   exactly when `visible_end < col_end`.
///
/// The second one is the trap: pandoc asks whether the cell is *strictly
/// shorter* than its dash run, so a cell that overruns to the right lands in
/// the same bucket as one that ends flush with it. Testing `visible_end ==
/// col_end` instead reads `AlignCenter` where pandoc reads `AlignRight`.
fn simple_table_aligns(row: &SyntaxNode, cols: &[(usize, usize)]) -> Vec<&'static str> {
    let row_start = u32::from(row.text_range().start()) + container_prefix_len(row) as u32;
    let mut cell_ranges: Vec<(usize, usize)> = Vec::new();
    for cell in row
        .children()
        .filter(|c| c.kind() == SyntaxKind::TABLE_CELL)
    {
        if cell.text_range().is_empty() {
            continue;
        }
        let text = cell.text().to_string();
        let lstrip = text.chars().take_while(|c| *c == ' ' || *c == '\t').count();
        let rstrip = text
            .chars()
            .rev()
            .take_while(|c| *c == ' ' || *c == '\t')
            .count();
        let trimmed_len = text.chars().count().saturating_sub(lstrip + rstrip);
        if trimmed_len == 0 {
            continue;
        }
        let start: u32 = cell.text_range().start().into();
        let s = (start - row_start) as usize;
        let visible_start = s + lstrip;
        let visible_end = visible_start + trimmed_len - 1;
        cell_ranges.push((visible_start, visible_end));
    }
    cols.iter()
        .map(|(col_start, col_end)| {
            let cell = cell_ranges
                .iter()
                .find(|(cs, ce)| ce >= col_start && cs <= col_end);
            match cell {
                Some((cs, ce)) => {
                    let left_space = cs > col_start;
                    let right_space = ce < col_end;
                    match (left_space, right_space) {
                        (true, false) => "AlignRight",
                        (false, true) => "AlignLeft",
                        (true, true) => "AlignCenter",
                        (false, false) => "AlignDefault",
                    }
                }
                None => "AlignDefault",
            }
        })
        .collect()
}

/// Project a `GRID_TABLE` node into pandoc-native shape. Implements a
/// `gridtables`-style 2D layout pass:
///
/// 1. Collect every line of the table (excluding caption) into a padded
///    char grid, tracking which `TABLE_HEADER` / `TABLE_ROW` /
///    `TABLE_FOOTER` parent each line came from.
/// 2. The canonical column boundaries are the union of `+` positions
///    across every "sep-style" line (lines made of `+`/`-`/`=`/`:`/`|`/`
///    `). The canonical row boundaries are the indices of those
///    sep-style lines. So a partial separator like
///    `|        +----+----+` contributes both to canonical column
///    positions and to row block boundaries (it ends some cells and
///    starts others mid-row).
/// 3. Cells are detected by walking `(row_block, col)` in scan order and,
///    at each unoccupied position whose top-left `+` is real, finding the
///    smallest valid bounding rectangle: top/bottom edges in
///    `{-,=,:,+}`, left/right edges in `{|,+}`, no fully-spanning
///    interior separator that would split it. RowSpan/ColSpan are
///    derived from the canonical row/col indices of the cell's corners.
///
/// Column widths use the alignment separator (the one carrying `:`s) if
/// present, else the first separator — both via `grid_dash_widths`. The
/// alignment row also drives per-column alignment via
/// `grid_separator_aligns`.
fn grid_table(node: &SyntaxNode) -> Option<TableData> {
    let mut tagged: Vec<(SyntaxKind, String)> = Vec::new();
    for child in node.children() {
        if child.kind() == SyntaxKind::TABLE_CAPTION {
            continue;
        }
        let text = text_without_line_prefixes(&child);
        for line in text.split_inclusive('\n') {
            let trimmed = line.trim_end_matches('\n');
            tagged.push((child.kind(), trimmed.to_string()));
        }
    }
    if tagged.is_empty() {
        return None;
    }

    let lines: Vec<&str> = tagged.iter().map(|(_, l)| l.as_str()).collect();
    let layout = crate::grid_layout::analyze_grid(&lines)?;
    let row_seps = &layout.row_seps;
    let ncols = layout.cols_pos.len() - 1;
    let mut head_rows: Vec<Vec<GridCell>> = Vec::new();
    let mut body_rows: Vec<Vec<GridCell>> = Vec::new();
    let mut foot_rows: Vec<Vec<GridCell>> = Vec::new();
    for (r, bounds) in row_seps.windows(2).enumerate() {
        let mut kind = "body";
        for (line_kind, _) in &tagged[bounds[0] + 1..bounds[1]] {
            match line_kind {
                SyntaxKind::TABLE_HEADER => kind = "head",
                SyntaxKind::TABLE_FOOTER => kind = "foot",
                _ => {}
            }
        }

        let mut row_cells: Vec<&crate::grid_layout::GridCellRect> = layout
            .cells
            .iter()
            .filter(|cell| cell.start_row == r)
            .collect();
        row_cells.sort_by_key(|cell| cell.start_col);
        let row: Vec<GridCell> = row_cells
            .into_iter()
            .map(|cell| {
                let blocks = parse_pandoc_blocks(&cell.content);
                GridCell {
                    row_span: cell.row_span as u32,
                    col_span: cell.col_span as u32,
                    blocks,
                }
            })
            .collect();
        match kind {
            "head" => head_rows.push(row),
            "foot" => foot_rows.push(row),
            _ => body_rows.push(row),
        }
    }

    let alignment_sep = node
        .children()
        .filter(|c| c.kind() == SyntaxKind::TABLE_SEPARATOR)
        .find(separator_has_colon)
        .or_else(|| {
            node.children()
                .find(|c| c.kind() == SyntaxKind::TABLE_SEPARATOR)
        })?;
    let widths = grid_dash_widths(&alignment_sep);
    let aligns = if separator_has_colon(&alignment_sep) {
        grid_separator_aligns(&alignment_sep, ncols)
    } else {
        vec!["AlignDefault"; ncols]
    };

    let (caption_inlines, caption_attr_from_node) = project_table_caption_from(node);
    let (attr, caption_inlines) = resolve_caption_attr(caption_inlines, caption_attr_from_node);

    let mut table = TableData {
        attr,
        caption: caption_inlines,
        aligns,
        widths: widths.into_iter().map(Some).collect(),
        head_rows,
        body_rows,
        foot_rows,
    };
    let compat = REFS_CTX.with(|c| c.borrow().pandoc_compat);
    compactify_grid_table(&mut table, compat);
    Some(table)
}

fn compactify_grid_table(table: &mut TableData, compat: crate::PandocCompat) {
    // Pandoc 3.12 keeps every paragraph loose when any cell has richer blocks.
    // Earlier releases compacted each single-paragraph cell independently.
    if compat.compacts_tables_as_whole()
        && !table
            .head_rows
            .iter()
            .chain(&table.body_rows)
            .chain(&table.foot_rows)
            .flatten()
            .all(|cell| {
                matches!(
                    cell.blocks.as_slice(),
                    [] | [Block::Para(_) | Block::Plain(_)]
                )
            })
    {
        return;
    }
    for cell in table
        .head_rows
        .iter_mut()
        .chain(&mut table.body_rows)
        .chain(&mut table.foot_rows)
        .flatten()
    {
        if let [Block::Para(inlines)] = cell.blocks.as_mut_slice() {
            let inlines = std::mem::take(inlines);
            cell.blocks[0] = Block::Plain(inlines);
        }
    }
}

/// Compute per-column widths from a grid-table separator like
/// `+--------+----------+----------+`. The `+` characters delimit
/// columns; each run of dashes/equals/colons between two `+` is one
/// column. Pandoc's formula (`Text/Pandoc/Parsing/GridTable.hs::
/// fractionalColumnWidths`):
/// ```text
/// raw[i] = dashes[i] + 1       (include separator width)
/// norm   = max(sum(raw) + count - 2, 72)   (72 = readerColumns)
/// width[i] = raw[i] / norm
/// ```
fn grid_dash_widths(separator: &SyntaxNode) -> Vec<f64> {
    let toks: Vec<SyntaxToken> = separator_marker_tokens(separator).collect();
    let mut raw: Vec<usize> = Vec::new();
    let mut seg_start: Option<usize> = None;
    for (i, t) in toks.iter().enumerate() {
        if t.kind() == SyntaxKind::TABLE_SEP_DELIM {
            if let Some(s) = seg_start {
                let width: usize = toks[s..i].iter().map(|t| t.text().len()).sum();
                raw.push(width + 1);
            }
            seg_start = Some(i + 1);
        }
    }
    if raw.is_empty() {
        return Vec::new();
    }
    let total: usize = raw.iter().sum();
    let count = raw.len();
    let norm = (total + count).saturating_sub(2).max(72) as f64;
    raw.into_iter().map(|w| w as f64 / norm).collect()
}

fn grid_separator_aligns(separator: &SyntaxNode, cols: usize) -> Vec<&'static str> {
    let toks: Vec<SyntaxToken> = separator_marker_tokens(separator).collect();
    let mut aligns: Vec<&'static str> = Vec::with_capacity(cols);
    let mut seg_start: Option<usize> = None;
    for (i, t) in toks.iter().enumerate() {
        if t.kind() == SyntaxKind::TABLE_SEP_DELIM {
            if let Some(s) = seg_start {
                aligns.push(segment_align(&toks[s..i]));
            }
            seg_start = Some(i + 1);
        }
    }
    while aligns.len() < cols {
        aligns.push("AlignDefault");
    }
    aligns.truncate(cols);
    aligns
}

fn multiline_table(node: &SyntaxNode) -> Option<TableData> {
    let separators: Vec<SyntaxNode> = node
        .children()
        .filter(|c| c.kind() == SyntaxKind::TABLE_SEPARATOR)
        .collect();
    let header = node
        .children()
        .find(|c| c.kind() == SyntaxKind::TABLE_HEADER);
    let column_sep = if header.is_some() {
        separators.get(1).cloned()
    } else {
        separators.first().cloned()
    }?;
    let cols = simple_table_dash_runs(&column_sep);
    if cols.is_empty() {
        return None;
    }
    let raw: Vec<usize> = cols
        .iter()
        .enumerate()
        .map(|(i, (s, e))| {
            if i + 1 < cols.len() {
                cols[i + 1].0 - s
            } else {
                e - s + 2
            }
        })
        .collect();
    let total: usize = raw.iter().sum();
    let norm = (total.max(72)) as f64;
    let widths: Vec<f64> = raw.into_iter().map(|w| w as f64 / norm).collect();
    let aligns = if let Some(h) = &header {
        simple_table_aligns(h, &cols)
    } else if let Some(r0) = node.children().find(|c| c.kind() == SyntaxKind::TABLE_ROW) {
        simple_table_aligns(&r0, &cols)
    } else {
        vec!["AlignDefault"; cols.len()]
    };
    let head_rows = match &header {
        Some(h) => vec![
            multiline_row_cells_blocks(h, &cols)
                .into_iter()
                .map(GridCell::no_span)
                .collect(),
        ],
        None => Vec::new(),
    };
    let body_rows: Vec<Vec<GridCell>> = node
        .children()
        .filter(|c| c.kind() == SyntaxKind::TABLE_ROW)
        .map(|r| {
            multiline_row_cells_blocks(&r, &cols)
                .into_iter()
                .map(GridCell::no_span)
                .collect()
        })
        .collect();
    let (caption_inlines, caption_attr_from_node) = project_table_caption_from(node);
    let (attr, caption_inlines) = resolve_caption_attr(caption_inlines, caption_attr_from_node);
    Some(TableData {
        attr,
        caption: caption_inlines,
        aligns,
        widths: widths.into_iter().map(Some).collect(),
        head_rows,
        body_rows,
        foot_rows: Vec::new(),
    })
}

fn multiline_row_cells_blocks(row: &SyntaxNode, cols: &[(usize, usize)]) -> Vec<Vec<Block>> {
    let row_start: u32 = row.text_range().start().into();
    let raw = row.text().to_string();
    let lines: Vec<&str> = raw.split_inclusive('\n').collect();
    let mut col_lines: Vec<Vec<String>> = vec![Vec::new(); cols.len()];
    let mut line_start_offset: usize = 0;
    for line in lines {
        let line_no_nl = line.trim_end_matches('\n');
        if line_no_nl.trim().is_empty() {
            line_start_offset += line.len();
            continue;
        }
        for (i, &(cs, _ce)) in cols.iter().enumerate() {
            let end = cols.get(i + 1).map_or(usize::MAX, |(next_cs, _)| *next_cs);
            let slice = char_slice(line_no_nl, cs, end);
            let trimmed = slice.trim();
            if !trimmed.is_empty() {
                col_lines[i].push(trimmed.to_string());
            }
        }
        line_start_offset += line.len();
    }
    let _ = (row_start, line_start_offset);
    cols.iter()
        .enumerate()
        .map(|(i, _)| {
            let segments = &col_lines[i];
            if segments.is_empty() {
                return Vec::new();
            }
            let joined = segments.join("\n");
            let inlines = parse_cell_text_inlines(&joined);
            if inlines.is_empty() {
                return Vec::new();
            }
            vec![Block::Plain(coalesce_inlines(inlines))]
        })
        .collect()
}

fn parse_cell_text_inlines(text: &str) -> Vec<Inline> {
    if text.trim().is_empty() {
        return Vec::new();
    }
    let doc = crate::parse(text, Some(pandoc_flavor_options()));
    for node in doc.descendants() {
        if matches!(node.kind(), SyntaxKind::PARAGRAPH | SyntaxKind::PLAIN) {
            return inlines_from(&node);
        }
    }
    Vec::new()
}

fn char_slice(s: &str, start_char: usize, end_char: usize) -> &str {
    let mut start_byte = s.len();
    let mut end_byte = s.len();
    for (i, (b, _)) in s.char_indices().enumerate() {
        if i == start_char {
            start_byte = b;
        }
        if i == end_char {
            end_byte = b;
            break;
        }
    }
    if start_byte > end_byte {
        return "";
    }
    &s[start_byte..end_byte]
}

fn list_block(node: &SyntaxNode) -> Block {
    let mut items: Vec<Vec<Block>> = node
        .children()
        .filter(|c| c.kind() == SyntaxKind::LIST_ITEM)
        .map(|item| {
            let followed_by_blank = item
                .next_sibling()
                .is_some_and(|s| s.kind() == SyntaxKind::BLANK_LINE);
            list_item_blocks(&item, followed_by_blank)
        })
        .collect();
    compactify(&mut items);
    if list_is_ordered(node) {
        let (start, style, delim) = ordered_list_attrs(node);
        Block::OrderedList(start, style, delim, items)
    } else {
        Block::BulletList(items)
    }
}

fn list_is_ordered(node: &SyntaxNode) -> bool {
    let Some(item) = node.children().find(|c| c.kind() == SyntaxKind::LIST_ITEM) else {
        return false;
    };
    let marker = item
        .children_with_tokens()
        .filter_map(|el| el.into_token())
        .find(|t| t.kind() == SyntaxKind::LIST_MARKER)
        .map(|t| t.text().to_string())
        .unwrap_or_default();
    let trimmed = marker.trim();
    !trimmed.starts_with(['-', '+', '*'])
}

fn ordered_list_attrs(node: &SyntaxNode) -> (usize, &'static str, &'static str) {
    let item = node.children().find(|c| c.kind() == SyntaxKind::LIST_ITEM);
    let marker = item
        .as_ref()
        .and_then(|i| {
            i.children_with_tokens()
                .filter_map(|el| el.into_token())
                .find(|t| t.kind() == SyntaxKind::LIST_MARKER)
                .map(|t| t.text().to_string())
        })
        .unwrap_or_default();
    let (mut start, style, delim) = classify_ordered_marker(marker.trim());
    if style == "Example" {
        let offset: u32 = node.text_range().start().into();
        if let Some(s) = REFS_CTX.with(|c| {
            c.borrow()
                .example_list_start_by_offset
                .get(&offset)
                .copied()
        }) {
            start = s;
        }
    }
    (start, style, delim)
}

/// Map a list-marker token (e.g. `1.`, `iv)`, `(A)`, `#.`, `(@)`) to the
/// pandoc-native `(start, style, delim)` tuple. Mirrors pandoc's parser logic
/// in `Text/Pandoc/Parsing/Lists.hs`: try `decimal`, then `exampleNum` (`@`),
/// then `defaultNum` (`#`), then `romanOne` (single `i`/`I`), then alpha,
/// then multi-char roman, in that order; the first matching form wins. The
/// Example-list starts are resolved across the document by
/// `collect_example_numbering`.
fn classify_ordered_marker(trimmed: &str) -> (usize, &'static str, &'static str) {
    let (body, delim) =
        if let Some(inner) = trimmed.strip_prefix('(').and_then(|s| s.strip_suffix(')')) {
            (inner, "TwoParens")
        } else if let Some(inner) = trimmed.strip_suffix(')') {
            (inner, "OneParen")
        } else if let Some(inner) = trimmed.strip_suffix('.') {
            (inner, "Period")
        } else {
            (trimmed, "DefaultDelim")
        };

    if !body.is_empty() && body.chars().all(|c| c.is_ascii_digit()) {
        let start: usize = body.parse().unwrap_or(1);
        return (start, "Decimal", delim);
    }

    if body == "#" {
        return (1, "DefaultStyle", "DefaultDelim");
    }

    if let Some(example) = ExampleListMarker::parse(trimmed) {
        return (example.start_number.unwrap_or(1), "Example", delim);
    }

    if body == "i" {
        return (1, "LowerRoman", delim);
    }
    if body == "I" {
        return (1, "UpperRoman", delim);
    }

    if body.len() == 1
        && let Some(c) = body.chars().next()
    {
        if c.is_ascii_lowercase() {
            return ((c as u8 - b'a') as usize + 1, "LowerAlpha", delim);
        }
        if c.is_ascii_uppercase() {
            return ((c as u8 - b'A') as usize + 1, "UpperAlpha", delim);
        }
    }

    if body
        .chars()
        .all(|c| matches!(c, 'i' | 'v' | 'x' | 'l' | 'c' | 'd' | 'm'))
        && let Some(n) = roman_to_int(body, false)
    {
        return (n, "LowerRoman", delim);
    }
    if body
        .chars()
        .all(|c| matches!(c, 'I' | 'V' | 'X' | 'L' | 'C' | 'D' | 'M'))
        && let Some(n) = roman_to_int(body, true)
    {
        return (n, "UpperRoman", delim);
    }

    (1, "Decimal", delim)
}

/// Convert a roman numeral string to its integer value. Returns `None` if the
/// string isn't a syntactically-valid roman numeral. Mirrors pandoc's
/// `romanNumeral` (greedy left-to-right with subtractive pairs).
fn roman_to_int(s: &str, upper: bool) -> Option<usize> {
    let normalize = |c: char| if upper { c } else { c.to_ascii_uppercase() };
    let value = |c: char| match c {
        'I' => 1,
        'V' => 5,
        'X' => 10,
        'L' => 50,
        'C' => 100,
        'D' => 500,
        'M' => 1000,
        _ => 0,
    };
    let chars: Vec<char> = s.chars().map(normalize).collect();
    if chars.is_empty() {
        return None;
    }
    let mut total = 0usize;
    let mut i = 0;
    while i < chars.len() {
        let v = value(chars[i]);
        if v == 0 {
            return None;
        }
        let next = chars.get(i + 1).copied().map(value).unwrap_or(0);
        if v < next {
            total += next - v;
            i += 2;
        } else {
            total += v;
            i += 1;
        }
    }
    Some(total)
}

fn list_item_blocks(item: &SyntaxNode, followed_by_blank: bool) -> Vec<Block> {
    let mut out = Vec::new();
    let item_indent = list_item_content_offset(item);
    let task_checkbox = task_checkbox_for_item(item);
    let mut checkbox_emitted = false;
    for child in item.children() {
        // A task marker has its own CST token. When the item begins
        // with a structural HTML block, its glyph has no prose to join.
        if !checkbox_emitted
            && out.is_empty()
            && matches!(
                child.kind(),
                SyntaxKind::HTML_BLOCK | SyntaxKind::HTML_BLOCK_RAW | SyntaxKind::HTML_BLOCK_DIV
            )
            && let Some(glyph) = task_checkbox
        {
            out.push(Block::Plain(vec![Inline::Str(glyph.to_string())]));
            checkbox_emitted = true;
        }
        match child.kind() {
            SyntaxKind::PLAIN => {
                let mut inlines = coalesce_inlines(inlines_from(&child));
                if inlines.is_empty() {
                    continue;
                }
                if !checkbox_emitted && let Some(glyph) = task_checkbox {
                    inlines.insert(0, Inline::Space);
                    inlines.insert(0, Inline::Str(glyph.to_string()));
                    checkbox_emitted = true;
                }
                if paragraph_is_para(&child, followed_by_blank) {
                    out.push(Block::Para(inlines));
                } else {
                    out.push(Block::Plain(inlines));
                }
            }
            SyntaxKind::CODE_BLOCK => {
                out.push(code_block_with_extra_strip(&child, item_indent));
            }
            _ => collect_block(&child, &mut out),
        }
    }
    out
}

/// Pandoc renders `- [ ] foo` as `Plain [Str "\u{2610}", Space, Str "foo"]`
/// (and `[x]`/`[X]` as `\u{2612}`). The parser keeps `[ ]`/`[x]`/`[X]` as a
/// dedicated `TASK_CHECKBOX` token on the `LIST_ITEM`; this helper returns
/// the matching ballot-box glyph if one is present.
fn task_checkbox_for_item(item: &SyntaxNode) -> Option<&'static str> {
    item.children_with_tokens()
        .filter_map(|el| el.into_token())
        .find(|t| t.kind() == SyntaxKind::TASK_CHECKBOX)
        .map(|t| {
            let text = t.text();
            if text.contains('x') || text.contains('X') {
                "\u{2612}"
            } else {
                "\u{2610}"
            }
        })
}

/// Number of leading-space columns each body-content line of `item` carries
/// in the CST. Mirrors pandoc's list-item content offset:
///   - bare-marker line (no WHITESPACE after LIST_MARKER): offset = marker
///     width (e.g. `1` for `-`, `2` for `1.`).
///   - marker followed by space(s): offset = marker width + WS width (the
///     visual column where content starts on the marker's line).
///
/// Nested list items also carry leading WHITESPACE *before* the LIST_MARKER
/// (the outer item's content offset). Include that so the cumulative depth
/// is captured — required for correctly stripping nested fenced/indented
/// code blocks.
///
/// When the LIST is itself a child of an outer container (e.g. a DEFINITION
/// body where the `- item` line is indented to the def-content column), the
/// per-item leading indent lives on the parent LIST as a WHITESPACE token
/// preceding each LIST_ITEM rather than inside the item. Pick that up too —
/// without it, code blocks nested inside such items would only have the
/// item-local indent stripped, leaving the outer-container offset behind.
fn list_item_content_offset(item: &SyntaxNode) -> usize {
    let parent_ws = parent_list_leading_ws(item);
    let mut marker_width = 0usize;
    let mut leading_ws = 0usize;
    let mut saw_marker = false;
    for el in item.children_with_tokens() {
        if let NodeOrToken::Token(t) = el {
            match t.kind() {
                SyntaxKind::WHITESPACE if !saw_marker => {
                    leading_ws += t.text().chars().count();
                }
                SyntaxKind::LIST_MARKER => {
                    marker_width += t.text().chars().count();
                    saw_marker = true;
                }
                SyntaxKind::WHITESPACE if saw_marker => {
                    return parent_ws + leading_ws + marker_width + t.text().chars().count();
                }
                _ if saw_marker => {
                    return parent_ws + leading_ws + marker_width;
                }
                _ => {}
            }
        } else if saw_marker {
            return parent_ws + leading_ws + marker_width;
        }
    }
    parent_ws + leading_ws + marker_width
}

fn parent_list_leading_ws(item: &SyntaxNode) -> usize {
    let prev = item.prev_sibling_or_token();
    match prev {
        Some(NodeOrToken::Token(t)) if t.kind() == SyntaxKind::WHITESPACE => {
            t.text().chars().count()
        }
        _ => 0,
    }
}

/// Pandoc's `compactify` (`Text.Pandoc.Shared`), which every bullet and
/// ordered list is run through once its items are parsed.
///
/// Items arrive with each paragraph already classified by
/// [`paragraph_is_para`]. `compactify` then reconciles the list as a whole:
///
/// 1. the last item's last block is a `Para` and it is the list's only `Para`
///    -> demote it to `Plain`;
/// 2. no `Para` anywhere -> leave the items alone;
/// 3. otherwise -> promote every top-level `Plain` to `Para` (pandoc #5285).
///
/// Branch 1 is what keeps `- x[^1]\n\n  [^1]: d` tight: the blank line makes
/// the paragraph a `Para`, but the footnote definition projects to no block at
/// all, so that `Para` is the list's only one and gets demoted straight back.
/// The same shape one item later (`- a\n- b\n\n  [^1]: d`) is why the
/// classification has to be per paragraph rather than per list --- a list-wide
/// looseness flag would see two `Para`s here and skip the demotion.
///
/// Definition lists deliberately do not go through this: `compactifyDL` exists
/// in `Shared.hs` but pandoc's markdown reader never calls it.
fn compactify(items: &mut [Vec<Block>]) {
    let Some(last) = items.len().checked_sub(1) else {
        return;
    };
    let paras = items
        .iter()
        .flatten()
        .filter(|block| matches!(block, Block::Para(_)))
        .count();
    if paras == 1 && matches!(items[last].last(), Some(Block::Para(_))) {
        if let Some(Block::Para(inlines)) = items[last].pop() {
            items[last].push(Block::Plain(inlines));
        }
        return;
    }
    if paras == 0 {
        return;
    }
    for block in items.iter_mut().flatten() {
        if let Block::Plain(inlines) = block {
            *block = Block::Para(std::mem::take(inlines));
        }
    }
}

/// Whether a `PLAIN` child of a list item projects to `Para` rather than
/// `Plain`, mirroring pandoc's `para` parser running over the item's extracted
/// content.
///
/// A blank line after the paragraph is the *usual* way it becomes a `Para`.
/// `item_followed_by_blank` covers the item's final paragraph, because pandoc's
/// `rawListItem` swallows the blank lines that follow an item into that item's
/// own content.
///
/// `para` also accepts a short list of block starts that may interrupt a
/// paragraph outright with no blank line in sight --- see
/// [`interrupts_paragraph`]. That is why `> - item` / ` # head` is a `Para`:
/// the lazy line de-indents into the quote and opens a header right after the
/// item's text.
fn paragraph_is_para(plain: &SyntaxNode, item_followed_by_blank: bool) -> bool {
    let mut next = plain.next_sibling();
    while let Some(node) = next {
        match node.kind() {
            SyntaxKind::BLANK_LINE => return true,
            SyntaxKind::PLAIN if child_is_empty_plain(&node) => next = node.next_sibling(),
            kind => return interrupts_paragraph(kind, &node),
        }
    }
    item_followed_by_blank
}

/// Whether a block of this shape is one of `para`'s lookahead terminators:
/// a fenced code block (`backtick_code_blocks`), an ATX header
/// (`-blank_before_header`), or a blockquote (`-blank_before_blockquote`).
/// Only *fenced* code counts: an indented code block cannot follow paragraph
/// text without an intervening blank line, which is the other rule.
///
/// The gates need no `ParserOptions` here, because the CST already answers
/// them. None of these blocks can *exist* as a sibling directly after a
/// `PLAIN` unless the extension that lets it interrupt a paragraph is on ---
/// otherwise the parser would have swallowed the line as a lazy continuation
/// of the paragraph itself.
///
/// `para` has three more alternatives that cannot fire inside a list item, so
/// they are deliberately excluded (all verified against pandoc):
///   - `+lists_without_preceding_blankline` + `listStart`, which pandoc
///     explicitly suppresses when already `inList` ("Avoid creating a
///     paragraph in a nested list"), so `- a` / `  - n` stays tight;
///   - a closing `</div>` (`+native_divs`) or `:::` fence end
///     (`+fenced_divs`), neither of which is visible while pandoc reparses
///     the item's extracted content --- a list closing a div stays tight.
///
/// Html blocks, pipe tables, and fenced divs are not terminators either, and
/// a tilde fence does not interrupt a paragraph at all.
fn interrupts_paragraph(kind: SyntaxKind, node: &SyntaxNode) -> bool {
    match kind {
        SyntaxKind::HEADING | SyntaxKind::BLOCK_QUOTE => true,
        SyntaxKind::CODE_BLOCK => node
            .children()
            .any(|c| c.kind() == SyntaxKind::CODE_FENCE_OPEN),
        _ => false,
    }
}

fn child_is_empty_plain(node: &SyntaxNode) -> bool {
    !node.children_with_tokens().any(|el| match el {
        NodeOrToken::Token(t) => !matches!(t.kind(), SyntaxKind::NEWLINE | SyntaxKind::WHITESPACE),
        NodeOrToken::Node(_) => true,
    })
}

fn inlines_from(parent: &SyntaxNode) -> Vec<Inline> {
    let mut out = Vec::new();
    let mut iter = parent.children_with_tokens().peekable();
    while let Some(el) = iter.next() {
        match el {
            NodeOrToken::Token(t) => push_token_inline(&t, &mut out),
            NodeOrToken::Node(n) if n.kind() == SyntaxKind::LATEX_COMMAND => {
                emit_latex_command_with_absorb(&n, &mut iter, &mut out);
            }
            NodeOrToken::Node(n) => push_inline_node(&n, &mut out),
        }
    }
    while matches!(out.last(), Some(Inline::SoftBreak)) {
        out.pop();
    }
    out
}

/// Pandoc's tex inline reader absorbs trailing horizontal whitespace into the
/// raw command when (and only when) the command is `\letters` with no brace
/// arguments — `\foo bar` becomes `RawInline tex "\\foo "` + `Str "bar"`,
/// while `\frac{a}{b} bar` keeps the space outside (`RawInline tex
/// "\\frac{a}{b}"` + `Space` + `Str "bar"`). The discriminator is the last
/// byte of the command text: ASCII letter → absorb, otherwise → don't.
fn emit_latex_command_with_absorb<I>(
    node: &SyntaxNode,
    iter: &mut std::iter::Peekable<I>,
    out: &mut Vec<Inline>,
) where
    I: Iterator<Item = rowan::SyntaxElement<crate::syntax::PanacheLanguage>>,
{
    let mut content = node.text().to_string();
    let ends_in_letter = content
        .chars()
        .next_back()
        .is_some_and(|c| c.is_ascii_alphabetic());
    if ends_in_letter
        && let Some(NodeOrToken::Token(t)) = iter.peek()
        && t.kind() == SyntaxKind::TEXT
    {
        let text = t.text().to_string();
        let bytes = text.as_bytes();
        let mut absorbed = 0;
        while absorbed < bytes.len() && (bytes[absorbed] == b' ' || bytes[absorbed] == b'\t') {
            absorbed += 1;
        }
        if absorbed > 0 {
            content.push_str(&text[..absorbed]);
            out.push(Inline::Raw("tex".to_string(), content));
            iter.next();
            let remainder = &text[absorbed..];
            if !remainder.is_empty() {
                push_text(remainder, out);
            }
            return;
        }
    }
    out.push(Inline::Raw("tex".to_string(), content));
}

fn push_inline_node(node: &SyntaxNode, out: &mut Vec<Inline>) {
    match node.kind() {
        SyntaxKind::LINK => render_link_inline(node, out),
        SyntaxKind::IMAGE_LINK => render_image_inline(node, out),
        SyntaxKind::CITATION => render_citation_inline(node, out),
        SyntaxKind::UNRESOLVED_REFERENCE => render_unresolved_reference_inline(node, out),
        _ => out.push(inline_from_node(node)),
    }
}

/// Project an UNRESOLVED_REFERENCE node as pandoc-native inlines.
///
/// Mirrors the unresolved fall-through of `render_link_inline`: try
/// `lookup_heading_id` for implicit-heading shortcut/full-reference
/// resolution at projection time (pandoc resolves heading IDs *during
/// inline rendering*; the parser's refdef map only carries explicit
/// `[label]: url` definitions). On miss, emit the original bracket
/// pattern as `Str "["`, inner inline structure (preserved via
/// `coalesce_inlines_keep_edges` so leading/trailing whitespace
/// survives, matching pandoc's `[ foo ]` → `Str "[", Space, Str "foo",
/// Space, Str "]"` behavior), then `Str "]"` (or `Str "][ref]"` for
/// full-reference form).
fn render_unresolved_reference_inline(node: &SyntaxNode, out: &mut Vec<Inline>) {
    let is_image = node
        .children()
        .any(|c| c.kind() == SyntaxKind::IMAGE_LINK_START);
    let text_node = if is_image {
        node.children().find(|c| c.kind() == SyntaxKind::IMAGE_ALT)
    } else {
        node.children().find(|c| c.kind() == SyntaxKind::LINK_TEXT)
    };
    let ref_node = node.children().find(|c| c.kind() == SyntaxKind::LINK_REF);

    let text_label = text_node
        .as_ref()
        .map(|n| n.text().to_string())
        .unwrap_or_default();
    let (label, has_second_brackets, second_inner) = match ref_node.as_ref() {
        Some(rn) => {
            let inner = rn.text().to_string();
            if inner.is_empty() {
                (text_label.clone(), true, String::new())
            } else {
                (inner.clone(), true, inner)
            }
        }
        None => (text_label.clone(), false, String::new()),
    };

    if !is_image && let Some(id) = lookup_heading_id(&label) {
        let url = format!("#{id}");
        let resolved_text_inlines = text_node
            .as_ref()
            .map(|n| coalesce_inlines(inlines_from(n)))
            .unwrap_or_default();
        out.push(Inline::Link(
            extract_attr_from_node(node),
            resolved_text_inlines,
            url,
            String::new(),
        ));
        return;
    }

    if let Some((url, title)) = lookup_ref(&label) {
        let resolved_text_inlines = text_node
            .as_ref()
            .map(|n| coalesce_inlines(inlines_from(n)))
            .unwrap_or_default();
        let kind = if is_image {
            Inline::Image
        } else {
            Inline::Link
        };
        out.push(kind(
            extract_attr_from_node(node),
            resolved_text_inlines,
            url,
            title,
        ));
        return;
    }

    let unresolved_text_inlines = text_node
        .as_ref()
        .map(|n| coalesce_inlines_keep_edges(inlines_from(n)))
        .unwrap_or_default();
    let opener = if is_image { "![" } else { "[" };
    out.push(Inline::Str(opener.to_string()));
    out.extend(unresolved_text_inlines);
    let suffix = if has_second_brackets {
        format!("][{second_inner}]")
    } else {
        "]".to_string()
    };
    out.push(Inline::Str(suffix));
}

/// Pandoc treats `(@label)` and bare `@label` as Example-list references
/// when the label was defined as an Example item; the inline becomes
/// `Str "N"` (just the digits — surrounding parens come from adjacent
/// source bytes which our coalesce pass merges back in). Otherwise we
/// project the CITATION node as a proper `Cite [Citation, ...] [Inline,
/// ...]` per pandoc's citation reader, including any narrative suffix
/// captured in the citation node.
fn render_citation_inline(node: &SyntaxNode, out: &mut Vec<Inline>) {
    let first_key = node
        .children_with_tokens()
        .filter_map(|el| el.into_token())
        .find(|t| t.kind() == SyntaxKind::CITATION_KEY)
        .map(|t| t.text().to_string())
        .unwrap_or_default();
    let example_resolution =
        REFS_CTX.with(|c| c.borrow().example_label_to_num.get(&first_key).copied());
    if let Some(n) = example_resolution {
        out.push(Inline::Str(n.to_string()));
        return;
    }

    let bracketed = node
        .children_with_tokens()
        .filter_map(|el| el.into_token())
        .any(|t| t.kind() == SyntaxKind::LINK_START);

    let mut builders: Vec<CitationBuilder> = Vec::new();
    let mut current: Option<CitationBuilder> = None;
    let mut pending_prefix = String::new();
    let mut in_brackets = bracketed;
    for el in node.children_with_tokens() {
        let token = match el {
            NodeOrToken::Token(t) => t,
            _ => continue,
        };
        match token.kind() {
            SyntaxKind::LINK_START | SyntaxKind::LINK_DEST | SyntaxKind::CITATION_SUFFIX_END => {}
            SyntaxKind::CITATION_SUFFIX_START => in_brackets = true,
            SyntaxKind::CITATION_BRACE_OPEN | SyntaxKind::CITATION_BRACE_CLOSE => {}
            SyntaxKind::CITATION_MARKER => {
                if let Some(c) = current.take() {
                    builders.push(c);
                }
                let mode = if token.text() == "-@" {
                    CitationMode::SuppressAuthor
                } else if in_brackets {
                    CitationMode::NormalCitation
                } else {
                    CitationMode::AuthorInText
                };
                current = Some(CitationBuilder::new(
                    std::mem::take(&mut pending_prefix),
                    mode,
                ));
            }
            SyntaxKind::CITATION_KEY => {
                if let Some(c) = &mut current {
                    c.id.push_str(token.text());
                }
            }
            SyntaxKind::CITATION_CONTENT => {
                if let Some(c) = &mut current {
                    c.suffix_raw.push_str(token.text());
                } else {
                    pending_prefix.push_str(token.text());
                }
            }
            SyntaxKind::CITATION_SEPARATOR => {
                if let Some(c) = current.take() {
                    builders.push(c);
                }
            }
            _ => {}
        }
    }
    if let Some(c) = current.take() {
        builders.push(c);
    }

    let note_offset: u32 = node.text_range().start().into();
    let note_num = REFS_CTX
        .with(|c| {
            c.borrow()
                .cite_note_num_by_offset
                .get(&note_offset)
                .copied()
        })
        .unwrap_or(1);

    let projected: Vec<Citation> = builders
        .into_iter()
        .map(|b| b.into_citation(note_num))
        .collect();

    let mut literal = String::new();
    for token in node.children_with_tokens().filter_map(|el| el.into_token()) {
        match token.kind() {
            SyntaxKind::LINE_PREFIX => {}
            SyntaxKind::CITATION_SUFFIX_START => {
                if !literal.ends_with(char::is_whitespace) {
                    literal.push(' ');
                }
                literal.push('[');
            }
            SyntaxKind::CITATION_MARKER if !bracketed && literal.is_empty() => literal.push('@'),
            _ => literal.push_str(token.text()),
        }
    }
    let text_inlines = literal_inlines(&literal);

    out.push(Inline::Cite(projected, text_inlines));
}

struct CitationBuilder {
    id: String,
    prefix_raw: String,
    suffix_raw: String,
    mode: CitationMode,
}

impl CitationBuilder {
    fn new(prefix_raw: String, mode: CitationMode) -> Self {
        Self {
            id: String::new(),
            prefix_raw,
            suffix_raw: String::new(),
            mode,
        }
    }

    fn into_citation(self, note_num: i64) -> Citation {
        let prefix = parse_cite_affix_inlines(self.prefix_raw.trim_end(), true);
        let suffix = parse_cite_affix_inlines(&self.suffix_raw, false);
        Citation {
            id: self.id,
            prefix,
            suffix,
            mode: self.mode,
            note_num,
            hash: 0,
        }
    }
}

/// Parse a citation prefix or suffix raw-text fragment as inlines, applying
/// pandoc's smart transformations (NBSP after abbreviations, en-dash for
/// `--`, smart apostrophes/quotes). For prefixes, we trim leading whitespace
/// (pandoc's prefix never starts with Space). For suffixes, leading whitespace
/// is preserved so `[@key, suffix]` produces `[Str ",", Space, Str "suffix"]`.
///
/// We wrap the raw text with a benign `Z ` prefix before reparsing, then
/// strip the resulting leading `Str "Z"` + `Space`. This is necessary because
/// panache's block parser would otherwise misclassify text starting with
/// (e.g.) `p. ` as an alphabetical list marker, dropping the `p.` from the
/// resulting inline stream entirely.
fn parse_cite_affix_inlines(raw: &str, is_prefix: bool) -> Vec<Inline> {
    if raw.is_empty() {
        return Vec::new();
    }
    let trimmed = if is_prefix { raw.trim_start() } else { raw };
    if trimmed.is_empty() {
        return Vec::new();
    }
    let leading_space = !is_prefix && trimmed.starts_with([' ', '\t']);
    let work = trimmed.trim_start_matches([' ', '\t']);
    if work.is_empty() {
        return if leading_space {
            vec![Inline::Space]
        } else {
            Vec::new()
        };
    }
    let wrapped = format!("Z {work}");
    let inlines = parse_cell_text_inlines(&wrapped);
    let mut coalesced = coalesce_inlines(inlines);
    if matches!(coalesced.first(), Some(Inline::Str(s)) if s == "Z") {
        coalesced.remove(0);
        if matches!(coalesced.first(), Some(Inline::Space)) {
            coalesced.remove(0);
        }
    }
    if leading_space {
        coalesced.insert(0, Inline::Space);
    }
    coalesced
}

/// Tokenize raw input into the literal `[Inline]` payload that pandoc emits
/// as the second argument of `Cite`. This is a lossless representation of
/// the original bytes (including brackets, semicolons, `*`, `**`, etc.) —
/// no markup parsing, no smart-typography. Newlines become `SoftBreak`,
/// runs of spaces/tabs become a single `Space`.
fn literal_inlines(text: &str) -> Vec<Inline> {
    let mut out: Vec<Inline> = Vec::new();
    let mut buf = String::new();
    for ch in text.chars() {
        match ch {
            ' ' | '\t' => {
                if !buf.is_empty() {
                    out.push(Inline::Str(std::mem::take(&mut buf)));
                }
                if !matches!(out.last(), Some(Inline::Space) | Some(Inline::SoftBreak)) {
                    out.push(Inline::Space);
                }
            }
            '\n' => {
                if !buf.is_empty() {
                    out.push(Inline::Str(std::mem::take(&mut buf)));
                }
                if matches!(out.last(), Some(Inline::Space)) {
                    out.pop();
                }
                out.push(Inline::SoftBreak);
            }
            _ => buf.push(ch),
        }
    }
    if !buf.is_empty() {
        out.push(Inline::Str(buf));
    }
    out
}

fn push_token_inline(
    t: &rowan::SyntaxToken<crate::syntax::PanacheLanguage>,
    out: &mut Vec<Inline>,
) {
    match t.kind() {
        SyntaxKind::TEXT => push_text(t.text(), out),
        SyntaxKind::WHITESPACE => out.push(Inline::Space),
        SyntaxKind::NEWLINE => out.push(Inline::SoftBreak),
        SyntaxKind::HARD_LINE_BREAK => out.push(Inline::LineBreak),
        SyntaxKind::ESCAPED_CHAR => {
            let s: String = t.text().chars().skip(1).collect();
            out.push(Inline::Str(s));
        }
        SyntaxKind::NONBREAKING_SPACE => out.push(Inline::Str("\u{a0}".to_string())),
        _ => {}
    }
}

fn push_text(text: &str, out: &mut Vec<Inline>) {
    let mut buf = String::new();
    for ch in text.chars() {
        if ch == ' ' || ch == '\t' {
            if !buf.is_empty() {
                out.push(Inline::Str(std::mem::take(&mut buf)));
            }
            out.push(Inline::Space);
        } else if ch == '\n' {
            if !buf.is_empty() {
                out.push(Inline::Str(std::mem::take(&mut buf)));
            }
            out.push(Inline::SoftBreak);
        } else {
            buf.push(ch);
        }
    }
    if !buf.is_empty() {
        out.push(Inline::Str(buf));
    }
}

fn inline_from_node(node: &SyntaxNode) -> Inline {
    match node.kind() {
        SyntaxKind::EMPHASIS => {
            Inline::Emph(coalesce_inlines_keep_edges(inlines_from_marked(node)))
        }
        SyntaxKind::STRONG => {
            Inline::Strong(coalesce_inlines_keep_edges(inlines_from_marked(node)))
        }
        SyntaxKind::STRIKEOUT => {
            Inline::Strikeout(coalesce_inlines_keep_edges(inlines_from_marked(node)))
        }
        SyntaxKind::SUPERSCRIPT => {
            Inline::Superscript(coalesce_inlines_keep_edges(inlines_from_marked(node)))
        }
        SyntaxKind::SUBSCRIPT => {
            Inline::Subscript(coalesce_inlines_keep_edges(inlines_from_marked(node)))
        }
        SyntaxKind::INLINE_CODE => Inline::Code(
            extract_attr_from_node(node),
            strip_inline_code_padding(&inline_code_payload(node)),
        ),
        SyntaxKind::LINK | SyntaxKind::IMAGE_LINK | SyntaxKind::UNRESOLVED_REFERENCE => {
            Inline::Unsupported(format!("{:?}", node.kind()))
        }
        SyntaxKind::AUTO_LINK => autolink_inline(node),
        SyntaxKind::INLINE_MATH => math_inline(node, "InlineMath"),
        SyntaxKind::DISPLAY_MATH => math_inline(node, "DisplayMath"),
        SyntaxKind::LATEX_COMMAND => latex_command_inline(node),
        SyntaxKind::BRACKETED_SPAN => bracketed_span_inline(node),
        SyntaxKind::INLINE_HTML_SPAN => inline_html_span_inline(node),
        SyntaxKind::INLINE_HTML => {
            Inline::Raw("html".to_string(), text_without_line_prefixes(node))
        }
        SyntaxKind::FOOTNOTE_REFERENCE => footnote_reference_inline(node),
        SyntaxKind::INLINE_FOOTNOTE => inline_footnote_inline(node),
        other => Inline::Unsupported(format!("{other:?}")),
    }
}

fn inlines_from_marked(parent: &SyntaxNode) -> Vec<Inline> {
    let mut out = Vec::new();
    let mut iter = parent.children_with_tokens().peekable();
    while let Some(el) = iter.next() {
        match el {
            NodeOrToken::Token(t) => match t.kind() {
                SyntaxKind::EMPHASIS_MARKER
                | SyntaxKind::STRONG_MARKER
                | SyntaxKind::STRIKEOUT_MARKER
                | SyntaxKind::SUPERSCRIPT_MARKER
                | SyntaxKind::SUBSCRIPT_MARKER
                | SyntaxKind::MARK_MARKER => {}
                _ => push_token_inline(&t, &mut out),
            },
            NodeOrToken::Node(n) => match n.kind() {
                SyntaxKind::EMPHASIS_MARKER
                | SyntaxKind::STRONG_MARKER
                | SyntaxKind::STRIKEOUT_MARKER
                | SyntaxKind::SUPERSCRIPT_MARKER
                | SyntaxKind::SUBSCRIPT_MARKER
                | SyntaxKind::MARK_MARKER => {}
                _ if n.kind() == SyntaxKind::LATEX_COMMAND => {
                    emit_latex_command_with_absorb(&n, &mut iter, &mut out);
                }
                _ => push_inline_node(&n, &mut out),
            },
        }
    }
    out
}

fn render_link_inline(node: &SyntaxNode, out: &mut Vec<Inline>) {
    let text_node = node.children().find(|c| c.kind() == SyntaxKind::LINK_TEXT);
    let dest_node = node.children().find(|c| c.kind() == SyntaxKind::LINK_DEST);
    let has_dest_paren = node
        .children_with_tokens()
        .any(|el| matches!(el, NodeOrToken::Token(t) if t.kind() == SyntaxKind::LINK_DEST_START));

    if has_dest_paren {
        let text = text_node
            .as_ref()
            .map(|n| coalesce_inlines(inlines_from(n)))
            .unwrap_or_default();
        let (url, title) = dest_node
            .as_ref()
            .map(parse_link_dest)
            .unwrap_or((String::new(), String::new()));
        out.push(Inline::Link(extract_attr_from_node(node), text, url, title));
        return;
    }

    let ref_node = node.children().find(|c| c.kind() == SyntaxKind::LINK_REF);
    let resolved_text_inlines = text_node
        .as_ref()
        .map(|n| coalesce_inlines(inlines_from(n)))
        .unwrap_or_default();
    let text_label = text_node
        .as_ref()
        .map(|n| n.text().to_string())
        .unwrap_or_default();

    let (label, has_second_brackets, second_inner) = match ref_node.as_ref() {
        Some(rn) => {
            let inner = rn.text().to_string();
            if inner.is_empty() {
                (text_label.clone(), true, String::new())
            } else {
                (inner.clone(), true, inner)
            }
        }
        None => (text_label.clone(), false, String::new()),
    };

    if let Some((url, title)) = lookup_ref(&label) {
        out.push(Inline::Link(
            extract_attr_from_node(node),
            resolved_text_inlines,
            url,
            title,
        ));
        return;
    }

    if let Some(id) = lookup_heading_id(&label) {
        let url = format!("#{id}");
        out.push(Inline::Link(
            extract_attr_from_node(node),
            resolved_text_inlines,
            url,
            String::new(),
        ));
        return;
    }

    let unresolved_text_inlines = text_node
        .as_ref()
        .map(|n| coalesce_inlines_keep_edges(inlines_from(n)))
        .unwrap_or_default();
    out.push(Inline::Str("[".to_string()));
    out.extend(unresolved_text_inlines);
    let suffix = if has_second_brackets {
        format!("][{second_inner}]")
    } else {
        "]".to_string()
    };
    out.push(Inline::Str(suffix));
}

fn render_image_inline(node: &SyntaxNode, out: &mut Vec<Inline>) {
    let alt_node = node.children().find(|c| c.kind() == SyntaxKind::IMAGE_ALT);
    let dest_node = node.children().find(|c| c.kind() == SyntaxKind::LINK_DEST);
    let has_dest_paren = node.children_with_tokens().any(|el| {
        matches!(el, NodeOrToken::Token(t) if t.kind() == SyntaxKind::IMAGE_DEST_START
            || t.kind() == SyntaxKind::LINK_DEST_START)
    });

    if has_dest_paren {
        let alt = alt_node
            .as_ref()
            .map(|n| coalesce_inlines(inlines_from(n)))
            .unwrap_or_default();
        let (url, title) = dest_node
            .as_ref()
            .map(parse_link_dest)
            .unwrap_or((String::new(), String::new()));
        out.push(Inline::Image(extract_attr_from_node(node), alt, url, title));
        return;
    }

    let ref_node = node.children().find(|c| c.kind() == SyntaxKind::LINK_REF);
    let alt_inlines = alt_node
        .as_ref()
        .map(|n| coalesce_inlines(inlines_from(n)))
        .unwrap_or_default();
    let alt_label = alt_node
        .as_ref()
        .map(|n| n.text().to_string())
        .unwrap_or_default();

    let (label, has_second_brackets, second_inner) = match ref_node.as_ref() {
        Some(rn) => {
            let inner = rn.text().to_string();
            if inner.is_empty() {
                (alt_label.clone(), true, String::new())
            } else {
                (inner.clone(), true, inner)
            }
        }
        None => (alt_label.clone(), false, String::new()),
    };

    if let Some((url, title)) = lookup_ref(&label) {
        out.push(Inline::Image(
            extract_attr_from_node(node),
            alt_inlines,
            url,
            title,
        ));
        return;
    }

    if let Some(id) = lookup_heading_id(&label) {
        let url = format!("#{id}");
        out.push(Inline::Image(
            extract_attr_from_node(node),
            alt_inlines,
            url,
            String::new(),
        ));
        return;
    }

    out.push(Inline::Str("![".to_string()));
    out.extend(alt_inlines);
    let suffix = if has_second_brackets {
        format!("][{second_inner}]")
    } else {
        "]".to_string()
    };
    out.push(Inline::Str(suffix));
}

/// Rebuild a code span's payload from its `INLINE_CODE_CONTENT` children,
/// dropping the container prefixes the emitter interleaves there and
/// expanding tabs the way pandoc's `tabFilter` does — see
/// [`code_span_payload`] for the column bookkeeping.
///
/// Pandoc's `--tab-stop` defaults to 4 and the corpus is pinned against
/// pandoc's defaults, so the projector always measures in 4-column stops.
fn inline_code_payload(node: &SyntaxNode) -> String {
    code_span_payload(node, PANDOC_TAB_STOP)
}

/// Pandoc's inline code reader (`Markdown.hs::code`) replaces internal
/// newlines with spaces (each `\n` → one space) and then `trim`s leading
/// and trailing whitespace from the result. Internal whitespace runs are
/// preserved.
fn strip_inline_code_padding(s: &str) -> String {
    let collapsed: String = s.chars().map(|c| if c == '\n' { ' ' } else { c }).collect();
    collapsed.trim().to_string()
}

fn math_inline(node: &SyntaxNode, kind: &'static str) -> Inline {
    let content = crate::syntax::math::math_content_text(node);
    Inline::Math(kind, content)
}

fn autolink_inline(node: &SyntaxNode) -> Inline {
    let mut url = String::new();
    for el in node.children_with_tokens() {
        if let NodeOrToken::Token(t) = el
            && t.kind() == SyntaxKind::TEXT
        {
            url.push_str(t.text());
        }
    }
    let is_email = !url.contains("://") && !url.starts_with("mailto:") && url.contains('@');
    if is_email {
        let attr = Attr {
            id: String::new(),
            classes: vec!["email".to_string()],
            kvs: Vec::new(),
        };
        let dest = format!("mailto:{url}");
        return Inline::Link(attr, vec![Inline::Str(url)], dest, String::new());
    }
    if !is_known_uri_scheme(&url) {
        return Inline::Raw("html".to_string(), node.text().to_string());
    }
    let attr = Attr {
        id: String::new(),
        classes: vec!["uri".to_string()],
        kvs: Vec::new(),
    };
    Inline::Link(attr, vec![Inline::Str(url.clone())], url, String::new())
}

/// Pandoc's URI scheme allowlist (IANA + a few unofficial ones). Mirrors
/// `pandoc/src/Text/Pandoc/URI.hs`. Lowercase comparison.
fn is_known_uri_scheme(url: &str) -> bool {
    let scheme_end = url.find(':');
    let Some(end) = scheme_end else {
        return false;
    };
    let scheme = url[..end].to_ascii_lowercase();
    PANDOC_KNOWN_SCHEMES.binary_search(&scheme.as_str()).is_ok()
}

/// Pandoc-known URI schemes, sorted for `binary_search`. Mirrors
/// `pandoc/src/Text/Pandoc/URI.hs`'s `schemes` set.
#[rustfmt::skip]
const PANDOC_KNOWN_SCHEMES: &[&str] = &[
    "aaa", "aaas", "about", "acap", "acct", "acr",
    "adiumxtra", "afp", "afs", "aim", "appdata", "apt",
    "attachment", "aw", "barion", "beshare", "bitcoin", "blob",
    "bolo", "browserext", "callto", "cap", "chrome", "chrome-extension",
    "cid", "coap", "coaps", "com-eventbrite-attendee", "content", "crid",
    "cvs", "data", "dav", "dict", "dis", "dlna-playcontainer",
    "dlna-playsingle", "dns", "dntp", "doi", "dtn", "dvb",
    "ed2k", "example", "facetime", "fax", "feed", "feedready",
    "file", "filesystem", "finger", "fish", "ftp", "gemini",
    "geo", "gg", "git", "gizmoproject", "go", "gopher",
    "graph", "gtalk", "h323", "ham", "hcp", "http",
    "https", "hxxp", "hxxps", "hydrazone", "iax", "icap",
    "icon", "im", "imap", "info", "iotdisco", "ipn",
    "ipp", "ipps", "irc", "irc6", "ircs", "iris",
    "iris.beep", "iris.lwz", "iris.xpc", "iris.xpcs", "isbn", "isostore",
    "itms", "jabber", "jar", "javascript", "jms", "keyparc",
    "lastfm", "ldap", "ldaps", "lvlt", "magnet", "mailserver",
    "mailto", "maps", "market", "message", "mid", "mms",
    "modem", "mongodb", "moz", "ms-access", "ms-browser-extension", "ms-drive-to",
    "ms-enrollment", "ms-excel", "ms-gamebarservices", "ms-getoffice", "ms-help", "ms-infopath",
    "ms-media-stream-id", "ms-officeapp", "ms-powerpoint", "ms-project", "ms-publisher", "ms-search-repair",
    "ms-secondary-screen-controller", "ms-secondary-screen-setup", "ms-settings", "ms-settings-airplanemode", "ms-settings-bluetooth", "ms-settings-camera",
    "ms-settings-cellular", "ms-settings-cloudstorage", "ms-settings-connectabledevices", "ms-settings-displays-topology", "ms-settings-emailandaccounts", "ms-settings-language",
    "ms-settings-location", "ms-settings-lock", "ms-settings-nfctransactions", "ms-settings-notifications", "ms-settings-power", "ms-settings-privacy",
    "ms-settings-proximity", "ms-settings-screenrotation", "ms-settings-wifi", "ms-settings-workplace", "ms-spd", "ms-sttoverlay",
    "ms-transit-to", "ms-virtualtouchpad", "ms-visio", "ms-walk-to", "ms-whiteboard", "ms-whiteboard-cmd",
    "ms-word", "msnim", "msrp", "msrps", "mtqp", "mumble",
    "mupdate", "mvn", "news", "nfs", "ni", "nih",
    "nntp", "notes", "ocf", "oid", "onenote", "onenote-cmd",
    "opaquelocktoken", "pack", "palm", "paparazzi", "pkcs11", "platform",
    "pmid", "pop", "pres", "prospero", "proxy", "psyc",
    "pwid", "qb", "query", "redis", "rediss", "reload",
    "res", "resource", "rmi", "rsync", "rtmfp", "rtmp",
    "rtsp", "rtsps", "rtspu", "secondlife", "service", "session",
    "sftp", "sgn", "shttp", "sieve", "sip", "sips",
    "skype", "smb", "sms", "smtp", "snews", "snmp",
    "soap.beep", "soap.beeps", "soldat", "spotify", "ssh", "steam",
    "stun", "stuns", "submit", "svn", "tag", "teamspeak",
    "tel", "teliaeid", "telnet", "tftp", "things", "thismessage",
    "tip", "tn3270", "tool", "turn", "turns", "tv",
    "udp", "unreal", "urn", "ut2004", "v-event", "vemmi",
    "ventrilo", "videotex", "view-source", "vnc", "wais", "webcal",
    "wpid", "ws", "wss", "wtai", "wyciwyg", "xcon",
    "xcon-userid", "xfire", "xmlrpc.beep", "xmlrpc.beeps", "xmpp", "xri",
    "ymsgr", "z39.50", "z39.50r", "z39.50s",
];

fn footnote_reference_inline(node: &SyntaxNode) -> Inline {
    let Some(label) = footnote_label(node) else {
        return Inline::Unsupported("FOOTNOTE_REFERENCE".to_string());
    };
    let blocks = REFS_CTX.with(|c| c.borrow().footnotes.get(&label).map(|bs| bs.to_vec()));
    match blocks {
        Some(bs) => Inline::Note(bs),
        None => Inline::Str(node.text().to_string()),
    }
}

fn inline_footnote_inline(node: &SyntaxNode) -> Inline {
    let inlines = coalesce_inlines(inlines_from(node));
    if inlines.is_empty() {
        Inline::Note(Vec::new())
    } else {
        Inline::Note(vec![Block::Para(inlines)])
    }
}

fn parse_link_dest(node: &SyntaxNode) -> (String, String) {
    let destination = LinkDest::cast(node.clone()).expect("checked link destination");
    (
        escape_link_dest(&destination.url_content()),
        destination.title().unwrap_or_default(),
    )
}

/// Mirrors pandoc's `escapeURI`: percent-escape ASCII whitespace and the
/// punctuation `<>|"{}[]^\``. Other ASCII and all non-ASCII chars are
/// preserved as-is.
fn escape_link_dest(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        let needs_escape = ch.is_whitespace()
            || matches!(
                ch,
                '<' | '>' | '|' | '"' | '{' | '}' | '[' | ']' | '^' | '`'
            );
        if needs_escape {
            let mut buf = [0u8; 4];
            for &b in ch.encode_utf8(&mut buf).as_bytes() {
                out.push_str(&format!("%{b:02X}"));
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn coalesce_inlines(input: Vec<Inline>) -> Vec<Inline> {
    coalesce_inlines_inner(input, true)
}

/// Inside markup atoms (Emph/Strong/Strikeout/Sup/Sub), pandoc preserves
/// leading/trailing whitespace inside the wrapper — e.g. `*foo bar *` projects
/// as `Emph [Str "foo", Space, Str "bar", Space]`. Block-level paragraphs and
/// headers strip edge whitespace, but inline markup wrappers do not.
fn coalesce_inlines_keep_edges(input: Vec<Inline>) -> Vec<Inline> {
    coalesce_inlines_inner(input, false)
}

fn coalesce_inlines_inner(input: Vec<Inline>, trim_edges: bool) -> Vec<Inline> {
    let mut out: Vec<Inline> = Vec::with_capacity(input.len());
    for inline in input {
        if let Inline::Str(s) = inline {
            if let Some(Inline::Str(prev)) = out.last_mut() {
                prev.push_str(&s);
            } else {
                out.push(Inline::Str(s));
            }
        } else if let Inline::Space = inline {
            if matches!(out.last(), Some(Inline::Space) | Some(Inline::SoftBreak)) {
                continue;
            }
            out.push(Inline::Space);
        } else if let Inline::SoftBreak = inline {
            if matches!(out.last(), Some(Inline::Space)) {
                out.pop();
            }
            out.push(Inline::SoftBreak);
        } else {
            out.push(inline);
        }
    }
    if trim_edges {
        while matches!(out.first(), Some(Inline::Space) | Some(Inline::SoftBreak)) {
            out.remove(0);
        }
        while matches!(out.last(), Some(Inline::Space) | Some(Inline::SoftBreak)) {
            out.pop();
        }
    }
    if !smart_enabled() {
        return out;
    }
    for inline in out.iter_mut() {
        if let Inline::Str(s) = inline {
            let mut t = smart_intraword_apostrophe(s);
            t = smart_dashes_and_ellipsis(&t);
            *s = t;
        }
    }
    let out = smart_quote_pairs(out);
    apply_abbreviations(out)
}

/// Pandoc's default abbreviation list (from `pandoc/data/abbreviations`).
/// When a Str token *exactly equal to* one of these (i.e. the abbrev is a
/// suffix of the projected Str preceded by a non-letter / non-dot char or the
/// start of the Str) is followed by a `Space`, pandoc replaces the space with
/// a non-breaking space appended to the Str. Sorted to allow `binary_search`.
const PANDOC_ABBREVIATIONS: &[&str] = &[
    "Apr.", "Aug.", "Bros.", "Capt.", "Co.", "Corp.", "Dec.", "Dr.", "Feb.", "Fr.", "Gen.", "Gov.",
    "Hon.", "Inc.", "Jan.", "Jr.", "Jul.", "Jun.", "Ltd.", "M.A.", "M.D.", "Mar.", "Mr.", "Mrs.",
    "Ms.", "No.", "Nov.", "Oct.", "Ph.D.", "Pres.", "Prof.", "Rep.", "Rev.", "Sen.", "Sep.",
    "Sept.", "Sgt.", "Sr.", "St.", "aet.", "aetat.", "al.", "bk.", "c.", "cf.", "ch.", "chap.",
    "chs.", "col.", "cp.", "d.", "e.g.", "ed.", "eds.", "esp.", "f.", "fasc.", "ff.", "fig.",
    "fl.", "fol.", "fols.", "i.e.", "ill.", "incl.", "n.", "n.b.", "nn.", "p.", "pp.", "pt.",
    "q.v.", "s.v.", "s.vv.", "saec.", "sec.", "univ.", "viz.", "vol.", "vs.",
];

fn matches_abbreviation_suffix(s: &str) -> bool {
    for &abbr in PANDOC_ABBREVIATIONS {
        if let Some(prefix) = s.strip_suffix(abbr) {
            if prefix.is_empty() {
                return true;
            }
            let last = prefix.chars().next_back().unwrap();
            if !last.is_alphanumeric() && last != '.' {
                return true;
            }
        }
    }
    false
}

/// Apply pandoc's `+abbreviations` extension as a post-pass over a flat inline
/// list. For each `Str` ending in a known abbreviation followed by `Space`,
/// drop the `Space`, append `\u{a0}` (NBSP) to the `Str`, and merge the
/// following `Str` (if any) into it. Recurses into `Quoted` content because
/// `Quoted` is built inside `smart_quote_pairs` after the parent
/// `coalesce_inlines_inner` already ran on its source list, so its content
/// won't have been abbreviation-processed yet. Other inline wrappers (`Emph`,
/// `Strong`, `Link`, `Image`, `Note`, …) are constructed via their own
/// `coalesce_inlines_*` call, so their contents are already processed.
fn apply_abbreviations(inlines: Vec<Inline>) -> Vec<Inline> {
    let inlines: Vec<Inline> = inlines
        .into_iter()
        .map(|inline| match inline {
            Inline::Quoted(kind, content) => Inline::Quoted(kind, apply_abbreviations(content)),
            other => other,
        })
        .collect();
    let mut out: Vec<Inline> = Vec::with_capacity(inlines.len());
    let mut iter = inlines.into_iter().peekable();
    while let Some(inline) = iter.next() {
        if let Inline::Str(ref s) = inline
            && matches_abbreviation_suffix(s)
            && matches!(iter.peek(), Some(Inline::Space))
        {
            iter.next();
            let Inline::Str(mut new_s) = inline else {
                unreachable!()
            };
            new_s.push('\u{a0}');
            if let Some(Inline::Str(_)) = iter.peek()
                && let Some(Inline::Str(next_s)) = iter.next()
            {
                new_s.push_str(&next_s);
            }
            out.push(Inline::Str(new_s));
        } else {
            out.push(inline);
        }
    }
    out
}

fn smart_quote_pairs(inlines: Vec<Inline>) -> Vec<Inline> {
    fn is_boundary(prev: Option<&Inline>) -> bool {
        match prev {
            None => true,
            Some(Inline::Space | Inline::SoftBreak | Inline::LineBreak) => true,
            Some(Inline::Str(s)) => s.chars().last().is_some_and(|c| !c.is_alphanumeric()),
            _ => false,
        }
    }
    let mut out: Vec<Inline> = Vec::with_capacity(inlines.len());
    let n = inlines.len();
    let mut consumed = vec![false; n];
    for i in 0..n {
        if consumed[i] {
            continue;
        }
        let Inline::Str(s) = &inlines[i] else {
            out.push(inlines[i].clone());
            consumed[i] = true;
            continue;
        };
        let first = s.chars().next();
        let quote = match first {
            Some('"') => Some('"'),
            Some('\'') => Some('\''),
            _ => None,
        };
        let prev_is_boundary = is_boundary(out.last());
        let str_has_more = s.chars().count() > 1;
        let next_char_is_word = s.chars().nth(1).is_some_and(|c| !c.is_whitespace());
        let next_is_markup_atom = matches!(
            inlines.get(i + 1),
            Some(
                Inline::Emph(_)
                    | Inline::Strong(_)
                    | Inline::Strikeout(_)
                    | Inline::Superscript(_)
                    | Inline::Subscript(_)
                    | Inline::Code(_, _)
            )
        );
        let attaches =
            (str_has_more && next_char_is_word) || (!str_has_more && next_is_markup_atom);
        if let Some(q) = quote
            && prev_is_boundary
            && attaches
        {
            // Closing-quote matching is a separate pass over the inline stream.
            if let Some(close_idx) = find_matching_close(&inlines, i, q, &consumed) {
                let kind = if q == '"' {
                    "DoubleQuote"
                } else {
                    "SingleQuote"
                };
                let mut content: Vec<Inline> = Vec::new();
                for j in i..=close_idx {
                    if consumed[j] {
                        continue;
                    }
                    let inline = &inlines[j];
                    if j == i && j == close_idx {
                        if let Inline::Str(s) = inline {
                            let mut chars: Vec<char> = s.chars().collect();
                            if chars.len() >= 2 {
                                chars.remove(0);
                                chars.pop();
                            }
                            let stripped: String = chars.into_iter().collect();
                            if !stripped.is_empty() {
                                content.push(Inline::Str(stripped));
                            }
                        }
                    } else if j == i {
                        if let Inline::Str(s) = inline {
                            let stripped: String = s.chars().skip(1).collect();
                            if !stripped.is_empty() {
                                content.push(Inline::Str(stripped));
                            }
                        }
                    } else if j == close_idx {
                        if let Inline::Str(s) = inline {
                            let mut stripped: String = s.chars().collect();
                            stripped.pop();
                            if !stripped.is_empty() {
                                content.push(Inline::Str(stripped));
                            }
                        }
                    } else {
                        content.push(inline.clone());
                    }
                    consumed[j] = true;
                }
                out.push(Inline::Quoted(kind, content));
                continue;
            }
        }
        out.push(inlines[i].clone());
        consumed[i] = true;
    }
    out
}

fn find_matching_close(
    inlines: &[Inline],
    open_idx: usize,
    quote: char,
    consumed: &[bool],
) -> Option<usize> {
    if let Inline::Str(s) = &inlines[open_idx]
        && s.chars().count() >= 3
        && s.ends_with(quote)
    {
        let next = inlines.get(open_idx + 1);
        let after_is_boundary = match next {
            None => true,
            Some(Inline::Space | Inline::SoftBreak | Inline::LineBreak) => true,
            Some(Inline::Str(s)) => s.chars().next().is_some_and(|c| !c.is_alphanumeric()),
            _ => false,
        };
        if after_is_boundary {
            return Some(open_idx);
        }
    }
    let n = inlines.len();
    let mut j = open_idx + 1;
    while j < n {
        if consumed[j] {
            return None;
        }
        match &inlines[j] {
            Inline::Str(s) => {
                if s.ends_with(quote) {
                    let next = inlines.get(j + 1);
                    let after_is_boundary = match next {
                        None => true,
                        Some(Inline::Space | Inline::SoftBreak | Inline::LineBreak) => true,
                        Some(Inline::Str(s)) => {
                            s.chars().next().is_some_and(|c| !c.is_alphanumeric())
                        }
                        _ => false,
                    };
                    if after_is_boundary {
                        return Some(j);
                    }
                }
            }
            Inline::Space | Inline::SoftBreak | Inline::LineBreak => {}
            _ => {}
        }
        j += 1;
        if j - open_idx > 32 {
            return None;
        }
    }
    None
}

fn smart_dashes_and_ellipsis(s: &str) -> String {
    if !s.contains(['-', '.']) {
        return s.to_string();
    }
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'-' {
            if i + 2 < bytes.len() && bytes[i + 1] == b'-' && bytes[i + 2] == b'-' {
                out.push('\u{2014}');
                i += 3;
                continue;
            }
            if i + 1 < bytes.len() && bytes[i + 1] == b'-' {
                out.push('\u{2013}');
                i += 2;
                continue;
            }
        }
        if bytes[i] == b'.' && i + 2 < bytes.len() && bytes[i + 1] == b'.' && bytes[i + 2] == b'.' {
            out.push('\u{2026}');
            i += 3;
            continue;
        }
        let len = utf8_char_len(bytes[i]);
        out.push_str(&s[i..i + len]);
        i += len;
    }
    out
}

fn utf8_char_len(b: u8) -> usize {
    if b < 0xc0 {
        1
    } else if b < 0xe0 {
        2
    } else if b < 0xf0 {
        3
    } else {
        4
    }
}

fn smart_intraword_apostrophe(s: &str) -> String {
    if !s.contains('\'') {
        return s.to_string();
    }
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    for (i, &c) in chars.iter().enumerate() {
        if c == '\'' {
            let prev = i.checked_sub(1).map(|j| chars[j]);
            let next = chars.get(i + 1).copied();
            let prev_word = prev.is_some_and(is_word_char);
            let next_word = next.is_some_and(is_word_char);
            if prev_word && next_word {
                out.push('\u{2019}');
                continue;
            }
        }
        out.push(c);
    }
    out
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric()
}

fn inlines_to_plaintext(inlines: &[Inline]) -> String {
    let mut s = String::new();
    for i in inlines {
        match i {
            Inline::Str(t) => s.push_str(t),
            Inline::Space | Inline::SoftBreak => s.push(' '),
            Inline::LineBreak => s.push(' '),
            Inline::Emph(children)
            | Inline::Strong(children)
            | Inline::Strikeout(children)
            | Inline::Superscript(children)
            | Inline::Subscript(children) => s.push_str(&inlines_to_plaintext(children)),
            Inline::Code(_, c) => s.push_str(c),
            Inline::Link(_, alt, _, _) | Inline::Image(_, alt, _, _) => {
                s.push_str(&inlines_to_plaintext(alt))
            }
            Inline::Math(_, c) => s.push_str(c),
            Inline::Span(_, children) => s.push_str(&inlines_to_plaintext(children)),
            Inline::Raw(_, _) => {}
            Inline::Quoted(_, children) => s.push_str(&inlines_to_plaintext(children)),
            Inline::Note(_) => {}
            Inline::Cite(_, text) => s.push_str(&inlines_to_plaintext(text)),
            Inline::Unsupported(_) => {}
        }
    }
    s
}

fn pandoc_slugify(text: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in text.chars() {
        if ch.is_whitespace() {
            if !out.is_empty() && !prev_dash {
                out.push('-');
                prev_dash = true;
            }
            continue;
        }
        for lc in ch.to_lowercase() {
            if lc.is_alphanumeric() || lc == '_' || lc == '-' || lc == '.' {
                out.push(lc);
                prev_dash = lc == '-';
            }
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

impl Attr {
    fn with_id(id: String) -> Self {
        Self {
            id,
            classes: Vec::new(),
            kvs: Vec::new(),
        }
    }
}

fn write_block(b: &Block, out: &mut String) {
    match b {
        Block::Para(inlines) => {
            out.push_str("Para [");
            write_inline_list(inlines, out);
            out.push_str(" ]");
        }
        Block::Plain(inlines) => {
            out.push_str("Plain [");
            write_inline_list(inlines, out);
            out.push_str(" ]");
        }
        Block::Header(level, attr, inlines) => {
            out.push_str(&format!("Header {level} ("));
            write_attr(attr, out);
            out.push_str(") [");
            write_inline_list(inlines, out);
            out.push_str(" ]");
        }
        Block::Quote(blocks) => {
            out.push_str("BlockQuote [");
            write_block_list(blocks, out);
            out.push_str(" ]");
        }
        Block::Code(attr, content) => {
            out.push_str("CodeBlock (");
            write_attr(attr, out);
            out.push_str(") ");
            write_haskell_string(content, out);
        }
        Block::HorizontalRule => out.push_str("HorizontalRule"),
        Block::BulletList(items) => {
            out.push_str("BulletList [");
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(" [");
                write_block_list(item, out);
                out.push_str(" ]");
            }
            out.push_str(" ]");
        }
        Block::OrderedList(start, style, delim, items) => {
            out.push_str(&format!("OrderedList ( {start} , {style} , {delim} ) ["));
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(" [");
                write_block_list(item, out);
                out.push_str(" ]");
            }
            out.push_str(" ]");
        }
        Block::Raw(format, content) => {
            out.push_str("RawBlock ( Format ");
            write_haskell_string(format, out);
            out.push_str(" ) ");
            write_haskell_string(content, out);
        }
        Block::Table(data) => {
            write_table(data, out);
        }
        Block::Div(attr, blocks) => {
            out.push_str("Div (");
            write_attr(attr, out);
            out.push_str(") [");
            write_block_list(blocks, out);
            out.push_str(" ]");
        }
        Block::Line(lines) => {
            out.push_str("LineBlock [");
            for (i, line) in lines.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(" [");
                write_inline_list(line, out);
                out.push_str(" ]");
            }
            out.push_str(" ]");
        }
        Block::DefinitionList(items) => {
            out.push_str("DefinitionList [");
            for (i, (term, defs)) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(" ( [");
                write_inline_list(term, out);
                out.push_str(" ] , [");
                for (j, def) in defs.iter().enumerate() {
                    if j > 0 {
                        out.push(',');
                    }
                    out.push_str(" [");
                    write_block_list(def, out);
                    out.push_str(" ]");
                }
                out.push_str(" ] )");
            }
            out.push_str(" ]");
        }
        Block::Figure(attr, caption, body) => {
            out.push_str("Figure (");
            write_attr(attr, out);
            out.push_str(") ( Caption Nothing [");
            write_block_list(caption, out);
            out.push_str(" ] ) [");
            write_block_list(body, out);
            out.push_str(" ]");
        }
        Block::Unsupported(name) => {
            out.push_str(&format!("Unsupported {name:?}"));
        }
    }
}

fn write_table(data: &TableData, out: &mut String) {
    out.push_str("Table (");
    write_attr(&data.attr, out);
    out.push_str(") ( Caption Nothing [");
    if !data.caption.is_empty() {
        out.push_str(" Plain [");
        write_inline_list(&data.caption, out);
        out.push_str(" ]");
    }
    out.push_str(" ] ) [");
    for (i, align) in data.aligns.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let width = data.widths.get(i).copied().unwrap_or(None);
        match width {
            None => out.push_str(&format!(" ( {align} , ColWidthDefault )")),
            Some(w) => out.push_str(&format!(" ( {align} , ColWidth {} )", show_double(w))),
        }
    }
    out.push_str(" ] ( TableHead ( \"\" , [ ] , [ ] ) [");
    for (i, row) in data.head_rows.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push(' ');
        write_table_row(row, out);
    }
    out.push_str(" ] ) [ TableBody ( \"\" , [ ] , [ ] ) ( RowHeadColumns 0 ) [ ] [");
    for (i, row) in data.body_rows.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push(' ');
        write_table_row(row, out);
    }
    out.push_str(" ] ] ( TableFoot ( \"\" , [ ] , [ ] ) [");
    for (i, row) in data.foot_rows.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push(' ');
        write_table_row(row, out);
    }
    out.push_str(" ] )");
}

fn write_table_row(cells: &[GridCell], out: &mut String) {
    out.push_str("Row ( \"\" , [ ] , [ ] ) [");
    for (i, cell) in cells.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&format!(
            " Cell ( \"\" , [ ] , [ ] ) AlignDefault ( RowSpan {} ) ( ColSpan {} ) [",
            cell.row_span, cell.col_span
        ));
        if !cell.blocks.is_empty() {
            write_block_list(&cell.blocks, out);
        }
        out.push_str(" ]");
    }
    out.push_str(" ]");
}

fn write_block_list(blocks: &[Block], out: &mut String) {
    for (i, b) in blocks.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push(' ');
        write_block(b, out);
    }
}

fn write_inline_list(inlines: &[Inline], out: &mut String) {
    for (i, inline) in inlines.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push(' ');
        write_inline(inline, out);
    }
}

fn write_inline(inline: &Inline, out: &mut String) {
    match inline {
        Inline::Str(s) => {
            out.push_str("Str ");
            write_haskell_string(s, out);
        }
        Inline::Space => out.push_str("Space"),
        Inline::SoftBreak => out.push_str("SoftBreak"),
        Inline::LineBreak => out.push_str("LineBreak"),
        Inline::Emph(children) => {
            out.push_str("Emph [");
            write_inline_list(children, out);
            out.push_str(" ]");
        }
        Inline::Strong(children) => {
            out.push_str("Strong [");
            write_inline_list(children, out);
            out.push_str(" ]");
        }
        Inline::Strikeout(children) => {
            out.push_str("Strikeout [");
            write_inline_list(children, out);
            out.push_str(" ]");
        }
        Inline::Superscript(children) => {
            out.push_str("Superscript [");
            write_inline_list(children, out);
            out.push_str(" ]");
        }
        Inline::Subscript(children) => {
            out.push_str("Subscript [");
            write_inline_list(children, out);
            out.push_str(" ]");
        }
        Inline::Code(attr, content) => {
            out.push_str("Code (");
            write_attr(attr, out);
            out.push_str(") ");
            write_haskell_string(content, out);
        }
        Inline::Link(attr, text, url, title) => {
            out.push_str("Link (");
            write_attr(attr, out);
            out.push_str(") [");
            write_inline_list(text, out);
            out.push_str(" ] ( ");
            write_haskell_string(url, out);
            out.push_str(" , ");
            write_haskell_string(title, out);
            out.push_str(" )");
        }
        Inline::Image(attr, alt, url, title) => {
            out.push_str("Image (");
            write_attr(attr, out);
            out.push_str(") [");
            write_inline_list(alt, out);
            out.push_str(" ] ( ");
            write_haskell_string(url, out);
            out.push_str(" , ");
            write_haskell_string(title, out);
            out.push_str(" )");
        }
        Inline::Math(kind, content) => {
            out.push_str("Math ");
            out.push_str(kind);
            out.push(' ');
            write_haskell_string(content, out);
        }
        Inline::Span(attr, children) => {
            out.push_str("Span (");
            write_attr(attr, out);
            out.push_str(") [");
            write_inline_list(children, out);
            out.push_str(" ]");
        }
        Inline::Raw(format, content) => {
            out.push_str("RawInline ( Format ");
            write_haskell_string(format, out);
            out.push_str(" ) ");
            write_haskell_string(content, out);
        }
        Inline::Quoted(kind, children) => {
            out.push_str("Quoted ");
            out.push_str(kind);
            out.push_str(" [");
            write_inline_list(children, out);
            out.push_str(" ]");
        }
        Inline::Note(blocks) => {
            out.push_str("Note [");
            write_block_list(blocks, out);
            out.push_str(" ]");
        }
        Inline::Cite(citations, text) => {
            out.push_str("Cite [");
            for (i, c) in citations.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(" Citation { citationId = ");
                write_haskell_string(&c.id, out);
                out.push_str(" , citationPrefix = [");
                write_inline_list(&c.prefix, out);
                out.push_str(" ] , citationSuffix = [");
                write_inline_list(&c.suffix, out);
                out.push_str(" ] , citationMode = ");
                out.push_str(match c.mode {
                    CitationMode::AuthorInText => "AuthorInText",
                    CitationMode::NormalCitation => "NormalCitation",
                    CitationMode::SuppressAuthor => "SuppressAuthor",
                });
                out.push_str(&format!(
                    " , citationNoteNum = {} , citationHash = {} }}",
                    c.note_num, c.hash
                ));
            }
            out.push_str(" ] [");
            write_inline_list(text, out);
            out.push_str(" ]");
        }
        Inline::Unsupported(name) => {
            out.push_str(&format!("Unsupported {name:?}"));
        }
    }
}

fn write_attr(attr: &Attr, out: &mut String) {
    out.push(' ');
    write_haskell_string(&attr.id, out);
    out.push_str(" , [");
    for (i, c) in attr.classes.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push(' ');
        write_haskell_string(c, out);
    }
    if !attr.classes.is_empty() {
        out.push(' ');
    }
    out.push_str("] , [");
    for (i, (k, v)) in attr.kvs.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(" ( ");
        write_haskell_string(k, out);
        out.push_str(" , ");
        write_haskell_string(v, out);
        out.push_str(" )");
    }
    if !attr.kvs.is_empty() {
        out.push(' ');
    }
    out.push_str("] ");
}

fn write_haskell_string(s: &str, out: &mut String) {
    out.push('"');
    let mut prev_was_numeric_escape = false;
    for ch in s.chars() {
        let code = ch as u32;
        let is_ascii_printable = (0x20..0x7f).contains(&code);
        match ch {
            '"' => {
                out.push_str("\\\"");
                prev_was_numeric_escape = false;
            }
            '\\' => {
                out.push_str("\\\\");
                prev_was_numeric_escape = false;
            }
            '\n' => {
                out.push_str("\\n");
                prev_was_numeric_escape = false;
            }
            '\t' => {
                out.push_str("\\t");
                prev_was_numeric_escape = false;
            }
            '\r' => {
                out.push_str("\\r");
                prev_was_numeric_escape = false;
            }
            _ if is_ascii_printable => {
                // Disambiguate digit immediately after a numeric escape: `\160\&33`
                // versus `\16033`.
                if prev_was_numeric_escape && ch.is_ascii_digit() {
                    out.push_str("\\&");
                }
                out.push(ch);
                prev_was_numeric_escape = false;
            }
            _ => {
                // Non-printable or non-ASCII → decimal escape.
                out.push('\\');
                out.push_str(&code.to_string());
                prev_was_numeric_escape = true;
            }
        }
    }
    out.push('"');
}

fn attr_to_json(attr: &Attr) -> Value {
    let kvs: Vec<Value> = attr.kvs.iter().map(|(k, v)| json!([k, v])).collect();
    json!([attr.id, attr.classes, kvs])
}

fn target_to_json(url: &str, title: &str) -> Value {
    json!([url, title])
}

fn inlines_to_json(inlines: &[Inline]) -> Vec<Value> {
    inlines.iter().map(inline_to_json).collect()
}

fn blocks_to_json(blocks: &[Block]) -> Vec<Value> {
    blocks.iter().map(block_to_json).collect()
}

fn citation_to_json(c: &Citation) -> Value {
    let mode = match c.mode {
        CitationMode::AuthorInText => "AuthorInText",
        CitationMode::NormalCitation => "NormalCitation",
        CitationMode::SuppressAuthor => "SuppressAuthor",
    };
    json!({
        "citationId": c.id,
        "citationPrefix": inlines_to_json(&c.prefix),
        "citationSuffix": inlines_to_json(&c.suffix),
        "citationMode": { "t": mode },
        "citationNoteNum": c.note_num,
        "citationHash": c.hash,
    })
}

fn inline_to_json(inline: &Inline) -> Value {
    match inline {
        Inline::Str(s) => json!({ "t": "Str", "c": s }),
        Inline::Space => json!({ "t": "Space" }),
        Inline::SoftBreak => json!({ "t": "SoftBreak" }),
        Inline::LineBreak => json!({ "t": "LineBreak" }),
        Inline::Emph(children) => json!({ "t": "Emph", "c": inlines_to_json(children) }),
        Inline::Strong(children) => json!({ "t": "Strong", "c": inlines_to_json(children) }),
        Inline::Strikeout(children) => {
            json!({ "t": "Strikeout", "c": inlines_to_json(children) })
        }
        Inline::Superscript(children) => {
            json!({ "t": "Superscript", "c": inlines_to_json(children) })
        }
        Inline::Subscript(children) => {
            json!({ "t": "Subscript", "c": inlines_to_json(children) })
        }
        Inline::Code(attr, content) => {
            json!({ "t": "Code", "c": [attr_to_json(attr), content] })
        }
        Inline::Link(attr, text, url, title) => json!({
            "t": "Link",
            "c": [attr_to_json(attr), inlines_to_json(text), target_to_json(url, title)],
        }),
        Inline::Image(attr, alt, url, title) => json!({
            "t": "Image",
            "c": [attr_to_json(attr), inlines_to_json(alt), target_to_json(url, title)],
        }),
        Inline::Math(kind, content) => json!({
            "t": "Math",
            "c": [{ "t": kind }, content],
        }),
        Inline::Span(attr, children) => json!({
            "t": "Span",
            "c": [attr_to_json(attr), inlines_to_json(children)],
        }),
        Inline::Raw(format, content) => json!({
            "t": "RawInline",
            "c": [format, content],
        }),
        Inline::Quoted(kind, children) => json!({
            "t": "Quoted",
            "c": [{ "t": kind }, inlines_to_json(children)],
        }),
        Inline::Note(blocks) => json!({ "t": "Note", "c": blocks_to_json(blocks) }),
        Inline::Cite(citations, text) => json!({
            "t": "Cite",
            "c": [
                citations.iter().map(citation_to_json).collect::<Vec<_>>(),
                inlines_to_json(text),
            ],
        }),
        Inline::Unsupported(name) => json!({ "t": "Unsupported", "c": name }),
    }
}

fn block_to_json(b: &Block) -> Value {
    match b {
        Block::Para(inlines) => json!({ "t": "Para", "c": inlines_to_json(inlines) }),
        Block::Plain(inlines) => json!({ "t": "Plain", "c": inlines_to_json(inlines) }),
        Block::Header(level, attr, inlines) => json!({
            "t": "Header",
            "c": [level, attr_to_json(attr), inlines_to_json(inlines)],
        }),
        Block::Quote(blocks) => {
            json!({ "t": "BlockQuote", "c": blocks_to_json(blocks) })
        }
        Block::Code(attr, content) => json!({
            "t": "CodeBlock",
            "c": [attr_to_json(attr), content],
        }),
        Block::HorizontalRule => json!({ "t": "HorizontalRule" }),
        Block::BulletList(items) => {
            let items_json: Vec<Vec<Value>> = items.iter().map(|it| blocks_to_json(it)).collect();
            json!({ "t": "BulletList", "c": items_json })
        }
        Block::OrderedList(start, style, delim, items) => {
            let items_json: Vec<Vec<Value>> = items.iter().map(|it| blocks_to_json(it)).collect();
            json!({
                "t": "OrderedList",
                "c": [
                    [json!(start), json!({ "t": style }), json!({ "t": delim })],
                    items_json,
                ],
            })
        }
        Block::Raw(format, content) => json!({
            "t": "RawBlock",
            "c": [format, content],
        }),
        Block::Table(data) => table_to_json(data),
        Block::Div(attr, blocks) => json!({
            "t": "Div",
            "c": [attr_to_json(attr), blocks_to_json(blocks)],
        }),
        Block::Line(lines) => {
            let lines_json: Vec<Vec<Value>> =
                lines.iter().map(|line| inlines_to_json(line)).collect();
            json!({ "t": "LineBlock", "c": lines_json })
        }
        Block::DefinitionList(items) => {
            let items_json: Vec<Value> = items
                .iter()
                .map(|(term, defs)| {
                    let defs_json: Vec<Vec<Value>> =
                        defs.iter().map(|d| blocks_to_json(d)).collect();
                    json!([inlines_to_json(term), defs_json])
                })
                .collect();
            json!({ "t": "DefinitionList", "c": items_json })
        }
        Block::Figure(attr, caption, body) => {
            let caption_json = json!([Value::Null, blocks_to_json(caption)]);
            json!({
                "t": "Figure",
                "c": [attr_to_json(attr), caption_json, blocks_to_json(body)],
            })
        }
        Block::Unsupported(name) => json!({ "t": "Unsupported", "c": name }),
    }
}

fn table_to_json(data: &TableData) -> Value {
    let caption_blocks: Vec<Value> = if data.caption.is_empty() {
        Vec::new()
    } else {
        vec![json!({ "t": "Plain", "c": inlines_to_json(&data.caption) })]
    };
    let caption_json = json!([Value::Null, caption_blocks]);

    let colspecs: Vec<Value> = data
        .aligns
        .iter()
        .enumerate()
        .map(|(i, align)| {
            let width = data.widths.get(i).copied().unwrap_or(None);
            let width_json = match width {
                None => json!({ "t": "ColWidthDefault" }),
                Some(w) => json!({ "t": "ColWidth", "c": w }),
            };
            json!([{ "t": align }, width_json])
        })
        .collect();

    let empty_attr = json!(["", Vec::<Value>::new(), Vec::<Value>::new()]);

    let head_rows: Vec<Value> = data
        .head_rows
        .iter()
        .map(|r| table_row_to_json(r))
        .collect();
    let body_rows: Vec<Value> = data
        .body_rows
        .iter()
        .map(|r| table_row_to_json(r))
        .collect();
    let foot_rows: Vec<Value> = data
        .foot_rows
        .iter()
        .map(|r| table_row_to_json(r))
        .collect();

    let table_head = json!([empty_attr, head_rows]);
    let table_bodies = json!([[empty_attr, 0, Vec::<Value>::new(), body_rows,]]);
    let table_foot = json!([empty_attr, foot_rows]);

    json!({
        "t": "Table",
        "c": [
            attr_to_json(&data.attr),
            caption_json,
            colspecs,
            table_head,
            table_bodies,
            table_foot,
        ],
    })
}

fn table_row_to_json(cells: &[GridCell]) -> Value {
    let empty_attr = json!(["", Vec::<Value>::new(), Vec::<Value>::new()]);
    let cells_json: Vec<Value> = cells
        .iter()
        .map(|cell| {
            json!([
                empty_attr,
                { "t": "AlignDefault" },
                cell.row_span,
                cell.col_span,
                blocks_to_json(&cell.blocks),
            ])
        })
        .collect();
    json!([empty_attr, cells_json])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse;
    use serde_json::Value;

    fn parse_to_json(input: &str) -> Value {
        let tree = parse(input, None);
        let s = to_pandoc_json(&tree);
        serde_json::from_str(&s).expect("to_pandoc_json must emit valid JSON")
    }

    #[test]
    fn narrative_citation_projects_suffix_and_preserves_the_following_reference() {
        let output = parse_to_json("@a\n[p. 4; @b] and [missing]");
        let inlines = &output["blocks"][0]["c"];
        let citations = &inlines[0]["c"][0];
        assert_eq!(citations[0]["citationId"], "a");
        assert_eq!(citations[0]["citationMode"]["t"], "AuthorInText");
        assert_eq!(
            citations[0]["citationSuffix"],
            json!([{"t": "Str", "c": "p.\u{a0}4"}])
        );
        assert_eq!(citations[1]["citationId"], "b");
        assert_eq!(citations[1]["citationMode"]["t"], "NormalCitation");
        assert_eq!(inlines[0]["c"][1][1]["t"], "SoftBreak");
        assert_eq!(inlines[4], json!({"t": "Str", "c": "[missing]"}));
    }

    fn pandoc_options() -> crate::options::ParserOptions {
        flavor_options(crate::options::Flavor::Pandoc)
    }

    fn flavor_options(flavor: crate::options::Flavor) -> crate::options::ParserOptions {
        crate::options::ParserOptions {
            flavor,
            dialect: crate::options::Dialect::for_flavor(flavor),
            extensions: crate::options::Extensions::for_flavor(flavor),
            ..crate::options::ParserOptions::default()
        }
    }

    /// Every construct pandoc's `smart` extension touches: em dash, en dash,
    /// ellipsis, paired quotes, intraword apostrophe, and the NBSP that
    /// replaces the space after an abbreviation.
    const SMART_INPUT: &str = "a --- b -- c ... \"q\" it's Dr. Smith\n";

    #[test]
    fn smart_typography_applies_under_the_markdown_reader_flavors() {
        for flavor in [
            crate::options::Flavor::Pandoc,
            crate::options::Flavor::Quarto,
            crate::options::Flavor::RMarkdown,
        ] {
            let opts = flavor_options(flavor);
            let out = to_pandoc_ast_with_options(&parse(SMART_INPUT, Some(opts.clone())), &opts);
            assert!(out.contains(r#"Str "\8212""#), "{flavor:?}: {out}");
            assert!(out.contains(r#"Str "\8211""#), "{flavor:?}: {out}");
            assert!(out.contains(r#"Str "\8230""#), "{flavor:?}: {out}");
            assert!(
                out.contains(r#"Quoted DoubleQuote [ Str "q" ]"#),
                "{flavor:?}: {out}"
            );
            assert!(out.contains(r#"Str "it\8217s""#), "{flavor:?}: {out}");
            assert!(out.contains(r#"Str "Dr.\160Smith""#), "{flavor:?}: {out}");
        }
    }

    #[test]
    fn smart_typography_is_off_for_flavors_whose_reader_lacks_it() {
        for flavor in [
            crate::options::Flavor::Gfm,
            crate::options::Flavor::CommonMark,
            crate::options::Flavor::MultiMarkdown,
            crate::options::Flavor::Mdsvex,
            crate::options::Flavor::Myst,
        ] {
            let opts = flavor_options(flavor);
            let out = to_pandoc_ast_with_options(&parse(SMART_INPUT, Some(opts.clone())), &opts);
            assert!(out.contains("Str \"---\""), "{flavor:?}: {out}");
            assert!(out.contains("Str \"--\""), "{flavor:?}: {out}");
            assert!(out.contains("Str \"...\""), "{flavor:?}: {out}");
            assert!(out.contains(r#"Str "\"q\"""#), "{flavor:?}: {out}");
            assert!(out.contains("Str \"it's\""), "{flavor:?}: {out}");
            assert!(
                out.contains(r#"Str "Dr.", Space, Str "Smith""#),
                "{flavor:?}: {out}"
            );
            assert!(
                !out.contains("Quoted"),
                "no smart quote restructuring for {flavor:?}: {out}"
            );
        }
    }

    #[test]
    fn smart_flag_does_not_leak_between_projections() {
        let gfm = flavor_options(crate::options::Flavor::Gfm);
        let _ = to_pandoc_ast_with_options(&parse(SMART_INPUT, Some(gfm.clone())), &gfm);
        let out = to_pandoc_ast(&parse(SMART_INPUT, Some(pandoc_options())));
        assert!(out.contains(r#"Str "\8212""#), "{out}");
    }

    #[test]
    fn bq_def_later_line_div_lifts_structurally() {
        let input = "> Term\n>\n> :   text\n>\n>     <div id=\"d\">\n>     x\n>     </div>\n";
        let tree = parse(input, Some(pandoc_options()));
        let native = to_pandoc_ast(&tree);
        assert!(
            native.contains("Div ( \"d\" , [] , [] ) [ Para [ Str \"x\" ] ]"),
            "expected a structural `Div (\"d\") [Para [Str \"x\"]]`, got: {native}"
        );
        assert!(
            !native.contains("RawBlock"),
            "the lifted bq-def div must not leave any opaque RawBlock, got: {native}"
        );
    }

    #[test]
    fn headings_get_no_auto_id_without_the_extension() {
        let opts = crate::options::ParserOptions {
            flavor: crate::options::Flavor::CommonMark,
            dialect: crate::options::Dialect::for_flavor(crate::options::Flavor::CommonMark),
            extensions: crate::options::Extensions::for_flavor(crate::options::Flavor::CommonMark),
            ..crate::options::ParserOptions::default()
        };
        let tree = parse(
            "# Plain heading\n\n# Plain heading\n\n# !\n",
            Some(opts.clone()),
        );
        let native = to_pandoc_ast_with_options(&tree, &opts);
        assert_eq!(native.matches("( \"\" , [] , [] )").count(), 3, "{native}");
    }

    #[test]
    fn explicit_heading_ids_survive_without_auto_identifiers() {
        let mut opts = pandoc_options();
        opts.extensions.auto_identifiers = false;
        let tree = parse("# Explicit {#kept}\n\n# Derived\n", Some(opts.clone()));
        let native = to_pandoc_ast_with_options(&tree, &opts);
        assert!(native.contains("( \"kept\" , [] , [] )"), "{native}");
        assert!(native.contains("( \"\" , [] , [] )"), "{native}");
    }

    #[test]
    fn empty_doc_emits_envelope_with_no_blocks() {
        let v = parse_to_json("");
        assert_eq!(v["pandoc-api-version"], serde_json::json!([1, 23, 1, 2]));
        assert_eq!(v["meta"], serde_json::json!({}));
        assert_eq!(v["blocks"], serde_json::json!([]));
    }

    #[test]
    fn mixed_grid_table_keeps_paragraph_cells_in_pandoc_3_12() {
        let input = include_str!("../tests/fixtures/cases/grid_table_mixed_blocks_pandoc/input.md");
        let native = to_pandoc_ast(&parse(input, Some(pandoc_options())));
        assert!(native.contains("Para [ Str \"Header\" ]"), "{native}");
        assert!(native.contains("Para [ Str \"text\" ]"), "{native}");
        assert!(native.contains("Header 1"), "{native}");
    }

    #[test]
    fn mixed_grid_table_compacts_paragraph_cells_before_pandoc_3_12() {
        let input = include_str!("../tests/fixtures/cases/grid_table_mixed_blocks_pandoc/input.md");
        for compat in [
            crate::PandocCompat::V3_7,
            crate::PandocCompat::V3_9,
            crate::PandocCompat::V3_10,
            crate::PandocCompat::V3_11,
        ] {
            let mut opts = pandoc_options();
            opts.pandoc_compat = compat;
            let native = to_pandoc_ast_with_options(&parse(input, Some(opts.clone())), &opts);
            assert!(
                native.contains("Plain [ Str \"Header\" ]"),
                "{compat:?}: {native}"
            );
            assert!(
                native.contains("Plain [ Str \"text\" ]"),
                "{compat:?}: {native}"
            );
            assert!(native.contains("Header 1"), "{compat:?}: {native}");
        }
    }

    #[test]
    fn simple_grid_table_compacts_paragraph_cells_in_pandoc_3_12() {
        let input = "+--------+--------+\n| Header | Other  |\n+========+========+\n| text   |        |\n+--------+--------+\n";
        let native = to_pandoc_ast(&parse(input, Some(pandoc_options())));
        assert!(native.contains("Plain [ Str \"Header\" ]"), "{native}");
        assert!(native.contains("Plain [ Str \"text\" ]"), "{native}");
    }

    #[test]
    fn paragraph_with_str_emits_para_str_shape() {
        let v = parse_to_json("hello");
        let blocks = v["blocks"].as_array().expect("blocks is array");
        assert_eq!(blocks.len(), 1);
        let para = &blocks[0];
        assert_eq!(para["t"], "Para");
        let inlines = para["c"].as_array().expect("Para.c is array");
        assert_eq!(inlines.len(), 1);
        assert_eq!(inlines[0]["t"], "Str");
        assert_eq!(inlines[0]["c"], "hello");
    }

    #[test]
    fn nullary_constructors_omit_c_key() {
        let v = parse_to_json("a b");
        let inlines = v["blocks"][0]["c"].as_array().expect("Para.c is array");
        let space = inlines
            .iter()
            .find(|i| i["t"] == "Space")
            .expect("Space inline present");
        let space_obj = space.as_object().expect("Space is JSON object");
        assert!(
            !space_obj.contains_key("c"),
            "nullary constructors must omit the \"c\" key, got {space:?}",
        );
    }

    #[test]
    fn header_attr_shape_matches_pandoc_tuple() {
        let v = parse_to_json("# Hi {#foo .bar key=val}");
        let header = &v["blocks"][0];
        assert_eq!(header["t"], "Header");
        let c = header["c"].as_array().expect("Header.c is array");
        assert_eq!(c.len(), 3);
        assert_eq!(c[0], 1, "level");
        let attr = c[1].as_array().expect("attr tuple");
        assert_eq!(attr[0], "foo");
        assert_eq!(attr[1], serde_json::json!(["bar"]));
        assert_eq!(attr[2], serde_json::json!([["key", "val"]]));
    }

    fn no_blank_before_header_options() -> crate::options::ParserOptions {
        let mut opts = pandoc_options();
        opts.extensions.blank_before_header = false;
        opts
    }

    fn native(input: &str, opts: crate::options::ParserOptions) -> String {
        to_pandoc_ast(&parse(input, Some(opts)))
    }

    #[test]
    fn example_list_counter_reset_numbering_and_references() {
        let out = native(
            "(@first) First\n(5@reset) Reset\n(@next) Next\n\nText.\n\n(@last) Last\n\nSee (@first), (@reset), (@next), (@last).\n",
            pandoc_options(),
        );
        assert!(out.contains("( 1 , Example , TwoParens )"), "{out}");
        assert!(out.contains("( 7 , Example , TwoParens )"), "{out}");
        for reference in ["(1),", "(5),", "(6),", "(7)."] {
            assert!(out.contains(&format!("Str \"{reference}\"")), "{out}");
        }
    }

    #[test]
    fn example_list_counter_reset_duplicate_keeps_first_label_number() {
        let out = native(
            "(4@same) First\n(1@same) Duplicate\n(@next) Next\n\nSee (@same), (@next).\n",
            pandoc_options(),
        );
        assert!(out.contains("( 4 , Example , TwoParens )"), "{out}");
        assert!(out.contains("Str \"(4),\""), "{out}");
        assert!(out.contains("Str \"(1).\""), "{out}");
    }

    #[test]
    fn example_list_counter_reset_nested_numbering_follows_source_order() {
        let out = native(
            "(@o) Outer\n\n     (1@inner) Inner\n\n(@next) Next\n\nSee (@o), (@inner), (@next).\n",
            pandoc_options(),
        );
        assert_eq!(
            out.matches("( 1 , Example , TwoParens )").count(),
            2,
            "{out}"
        );
        assert!(out.contains("Str \"(2).\""), "{out}");
    }

    #[test]
    fn example_list_counter_reset_zero_and_unlabeled() {
        let out = native(
            "(0@) Zero\n(@next) Next\n\nSee (@next).\n",
            pandoc_options(),
        );
        assert!(out.contains("( 0 , Example , TwoParens )"), "{out}");
        assert!(out.contains("Str \"(1).\""), "{out}");
    }

    #[test]
    fn lazy_header_in_quoted_item_makes_list_loose() {
        let out = native("> - item\n # head\n", no_blank_before_header_options());
        assert!(
            out.contains("Para [ Str \"item\" ]"),
            "header after item text must make the list loose, got: {out}"
        );
        assert!(
            !out.contains("Plain"),
            "no `Plain` should survive in a loose list, got: {out}"
        );
    }

    #[test]
    fn fenced_code_after_item_text_makes_list_loose() {
        let out = native("- a\n  ```\n  c\n  ```\n- b\n", pandoc_options());
        assert!(
            out.contains("Para [ Str \"a\" ]") && out.contains("Para [ Str \"b\" ]"),
            "a fence after item text must make the whole list loose, got: {out}"
        );
        assert!(!out.contains("Plain"), "expected no `Plain`, got: {out}");
    }

    #[test]
    fn nested_list_after_item_text_keeps_list_tight() {
        let out = native("- a\n  - n\n", pandoc_options());
        assert!(
            out.contains("Plain [ Str \"a\" ]") && out.contains("Plain [ Str \"n\" ]"),
            "a nested list must not make the outer list loose, got: {out}"
        );
    }

    #[test]
    fn html_block_after_item_text_keeps_list_tight() {
        let out = native("- a\n  <div>\nx\n</div>\n", pandoc_options());
        assert!(
            out.contains("Plain [ Str \"a\" ]"),
            "an html block must not make the list loose, got: {out}"
        );
    }

    #[test]
    fn header_after_definition_text_keeps_definition_tight() {
        let out = native("term\n:   def\n    # h\n", no_blank_before_header_options());
        assert!(
            out.contains("Plain [ Str \"def\" ]"),
            "a definition must stay tight, got: {out}"
        );
    }

    #[test]
    fn sole_trailing_para_demoted_to_plain() {
        let out = native("- x[^1]\n\n  [^1]: d\n", pandoc_options());
        assert!(
            out.contains("Plain [ Str \"x\", Note [ Para [ Str \"d\" ] ] ]"),
            "a sole trailing `Para` must be demoted, got: {out}"
        );
    }

    #[test]
    fn refdef_only_second_block_demotes_last_item() {
        let out = native("- a\n- b\n\n  [^1]: d\n", pandoc_options());
        assert!(
            out.contains("Plain [ Str \"a\" ]") && out.contains("Plain [ Str \"b\" ]"),
            "a definition-only second block must not make the list loose, got: {out}"
        );
    }

    #[test]
    fn sole_para_after_block_quote_demoted() {
        let out = native("- > q\n\n  a\n", pandoc_options());
        assert!(
            out.contains("Plain [ Str \"a\" ]"),
            "a sole `Para` after a block quote must be demoted, got: {out}"
        );
    }

    #[test]
    fn multiple_paras_are_not_demoted() {
        let out = native("- y\n\n- x[^1]\n\n  [^1]: d\n", pandoc_options());
        assert!(
            out.contains("Para [ Str \"y\" ]"),
            "a list with two `Para`s must stay loose, got: {out}"
        );
        assert!(!out.contains("Plain"), "expected no `Plain`, got: {out}");
    }

    #[test]
    fn empty_first_item_keeps_last_item_plain() {
        let out = native("- \n\n- a\n", pandoc_options());
        assert!(
            out.contains("Plain [ Str \"a\" ]"),
            "an empty first item must not force the list loose, got: {out}"
        );
    }

    #[test]
    fn bare_task_checkbox_is_not_a_checkbox() {
        let out = native("- [x]\n", pandoc_options());
        assert!(
            out.contains("Plain [ Str \"[x]\" ]"),
            "a content-less `[x]` must stay text, got: {out}"
        );
    }

    #[test]
    fn task_checkbox_shape_resolves_as_reference() {
        let out = native("- [x]\n\n  [x]: /url\n", pandoc_options());
        assert!(
            out.contains("Plain [ Link ( \"\" , [] , [] ) [ Str \"x\" ] ( \"/url\" , \"\" ) ]"),
            "a resolved bracket shape must beat the checkbox, got: {out}"
        );
    }

    /// Assert the projected payload of the document's first `CodeBlock`.
    ///
    /// The CST re-emits each continuation line's container prefix inside
    /// `CODE_CONTENT` for losslessness, so these pin that the projector peels
    /// it back off. Every expectation is `pandoc 3.9.0.2 -f markdown
    /// -t native` output.
    fn assert_code_payload(input: &str, expected: &str) {
        let out = native(input, pandoc_options());
        let needle = format!("{expected:?}");
        assert!(
            out.contains(&needle),
            "expected a CodeBlock payload of {needle}, got: {out}"
        );
    }

    #[test]
    fn quoted_fence_body_drops_blockquote_marker() {
        assert_code_payload("> ```\n> code\n> ```\n", "code");
    }

    #[test]
    fn quoted_fence_body_keeps_significant_indent() {
        assert_code_payload("> ```\n>     code\n> ```\n", "    code");
    }

    #[test]
    fn quoted_fence_body_expands_tabs_from_the_raw_column() {
        assert_code_payload("> ```\n> \tcode\n> ```\n", "  code");
    }

    #[test]
    fn lazy_quoted_fence_body_drops_the_gobbled_indent() {
        assert_code_payload("> ```\n code\n> ```\n", "code");
        assert_code_payload("> # h\n ```\n     deep\n ```\n", "deep");
    }

    #[test]
    fn nested_quoted_fence_body_drops_every_marker() {
        assert_code_payload("> > ```\n> >     x\n> > ```\n", "    x");
    }

    #[test]
    fn quoted_indented_code_drops_markers_but_keeps_indent() {
        assert_code_payload("> text\n>\n>     line1\n>     line2\n", "line1\nline2");
    }

    #[test]
    fn fence_in_quote_in_list_item_drops_both_prefixes() {
        assert_code_payload("- > ```\n  >     x\n  > ```\n", "    x");
    }

    #[test]
    fn footnote_fenced_body_strips_the_footnote_indent() {
        assert_code_payload(
            "Text[^1]\n\n[^1]: note\n\n    ```\n        deep\n    ```\n",
            "    deep",
        );
    }

    #[test]
    fn tab_indented_definition_fence_body_strips_by_column_not_token() {
        assert_code_payload(
            "Indented with tabs\n\n:\t```markdown\n\t\t\tcode\n\t\t\ta <- 1\n\t```\n",
            "        code\n        a <- 1",
        );
    }

    #[test]
    fn indented_fence_body_strips_the_fence_indent() {
        assert_code_payload("   ```\n   c\n   ```\n", "c");
        assert_code_payload("   ```\n      c\n   ```\n", "   c");
        assert_code_payload("   ```\n c\n   ```\n", "c");
        assert_code_payload("  ```\n\tc\n  ```\n", "  c");
    }

    #[test]
    fn quoted_indented_fence_body_strips_the_fence_indent() {
        assert_code_payload(">   ```\n>   c\n>   ```\n", "c");
        assert_code_payload(">   ```\n>       c\n>   ```\n", "    c");
    }

    #[test]
    fn footnote_indented_fence_strips_the_body_and_fence_indents() {
        assert_code_payload(
            "Text[^1]\n\n[^1]: note\n\n      ```\n        deep\n      ```\n",
            "  deep",
        );
    }

    /// Assert the projected payload of the document's first `Code` inline.
    ///
    /// Pandoc's `tabFilter` expands every tab to a 4-column stop *before* the
    /// reader runs, so a code span's payload is measured in columns of the
    /// original line. Every expectation is `pandoc 3.9.0.2 -f markdown
    /// -t native` output.
    fn assert_inline_code_payload(input: &str, expected: &str) {
        let out = native(input, pandoc_options());
        let needle = format!("Code ( \"\" , [] , [] ) {expected:?}");
        assert!(
            out.contains(&needle),
            "expected an inline {needle}, got: {out}"
        );
    }

    #[test]
    fn code_span_tab_expands_from_its_own_column() {
        assert_inline_code_payload("a`x\ty`b\n", "x y");
        assert_inline_code_payload("`x\n\ty`\n", "x     y");
    }

    #[test]
    fn code_span_tab_expands_past_a_blockquote_marker() {
        assert_inline_code_payload("> a\n> \t`x\n> \ty`\n", "x   y");
    }

    #[test]
    fn list_item_straddling_tab_loses_the_gobbled_columns() {
        assert_inline_code_payload("- a\n\t`x\n\ty`\n", "x   y");
        assert_inline_code_payload("- a\n \t`x\n \ty`\n", "x   y");
        assert_inline_code_payload("- a\n  \t`x\n  \ty`\n", "x   y");
        assert_inline_code_payload("- a\n   \t`x\n   \ty`\n", "x   y");
        assert_inline_code_payload("- a\n\t\t`x\n\t\ty`\n", "x       y");
        assert_inline_code_payload("1.  a\n\t`x\n\ty`\n", "x y");
        assert_inline_code_payload("- - a\n\t\t`x\n\t\ty`\n", "x     y");
        assert_inline_code_payload("> - a\n> \t`x\n> \ty`\n", "x y");
        assert_inline_code_payload("- a\n\n  `x\n  \ty`\n", "x   y");
        assert_inline_code_payload("- a\n`x\n\ty`\n", "x   y");
    }

    #[test]
    fn list_item_interior_tab_keeps_every_column() {
        assert_inline_code_payload("- `x\ty`\n", "x    y");
        assert_inline_code_payload("- a\n  `x\ty`\n", "x    y");
        assert_inline_code_payload("- a\nb\t`x\ty`\n", "x  y");
    }

    #[test]
    fn list_item_space_indent_still_strips_by_token() {
        assert_inline_code_payload("- a\n   `x\n   y`\n", "x  y");
        assert_inline_code_payload("- a\n  `x\n  y`\n", "x y");
    }

    fn assert_display_math_payload(input: &str, expected: &str) {
        let out = native(input, pandoc_options());
        let needle = format!("Math DisplayMath {expected:?}");
        assert!(
            out.contains(&needle),
            "expected an inline {needle}, got: {out}"
        );
    }

    #[test]
    fn definition_body_continuation_indent_is_gobbled() {
        assert_inline_code_payload("a\n:   d\n    `x\n    y`\n", "x y");
        assert_inline_code_payload("a\n: d\n  `x\n  y`\n", "x y");
        assert_inline_code_payload("a\n~   d\n    `x\n    y`\n", "x y");
        assert_inline_code_payload("a\n:   d\n      `x\n      y`\n", "x   y");
        assert_inline_code_payload("a\n:   d\n        `x\n        y`\n", "x     y");
        assert_inline_code_payload("a\n:   d\n    `x\n    y\n    z`\n", "x y z");
        assert_inline_code_payload("a\n:   d\n\n    `x\n    y`\n", "x y");
        assert_inline_code_payload("a\n:   # H\n    `x\n    y`\n", "x y");
    }

    #[test]
    fn definition_body_straddling_tab_loses_the_gobbled_columns() {
        assert_inline_code_payload("a\n:\td\n\t`x\n\ty`\n", "x y");
        assert_inline_code_payload("a\n:\t d\n\t `x\n\t y`\n", "x y");
        assert_inline_code_payload("a\n: d\n\t`x\n\ty`\n", "x   y");
        assert_inline_code_payload("a\n:  d\n\t`x\n\ty`\n", "x  y");
        assert_inline_code_payload("a\n: d\n \t`x\n \ty`\n", "x   y");
        assert_inline_code_payload("a\n:   d\n\t `x\n\t y`\n", "x  y");
        assert_inline_code_payload("a\n:   d\n\t\t`x\n\t\ty`\n", "x     y");
        assert_inline_code_payload("a\n:   d\n    `x\ty`\n", "x  y");
    }

    #[test]
    fn definition_body_lazy_continuation_gobbles_nothing() {
        assert_inline_code_payload("a\n:   d\n`x\ny`\n", "x y");
        assert_inline_code_payload("a\n:   d\n  `x\n  y`\n", "x   y");
        assert_inline_code_payload("a\n:   d\n   `x\n   y`\n", "x    y");
    }

    #[test]
    fn definition_body_gobble_survives_into_display_math() {
        assert_display_math_payload("a\n:   d\n    $$x\n    y$$\n", "x\ny");
        assert_display_math_payload("a\n:   d\n      $$x\n      y$$\n", "x\n  y");
    }
}
