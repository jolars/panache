//! Syntax kinds and language definition for the Quarto/Pandoc CST.

use rowan::Language;

#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u16)]
pub enum SyntaxKind {
    WHITESPACE = 0,
    NEWLINE,
    TEXT,
    BACKSLASH,         // \ (for escaping)
    ESCAPED_CHAR,      // Any escaped character
    NONBREAKING_SPACE, // \<space>
    HARD_LINE_BREAK,   // \<newline>
    DIV_MARKER,        // :::

    YAML_METADATA_DELIM, // --- or ... (for YAML blocks)
    YAML_KEY,            // YAML mapping key token
    YAML_COLON,          // YAML mapping key-value separator
    YAML_TAG,            // YAML explicit tag token (e.g. !!str)
    YAML_ANCHOR,         // YAML anchor token (e.g. &name)
    YAML_ALIAS,          // YAML alias token (e.g. *name)
    YAML_SCALAR_TEXT,    // YAML scalar content fragment (one physical line of a scalar)
    YAML_FLOW_INDICATOR, // YAML flow structural punctuation ([ ] { } ,)
    YAML_DIRECTIVE,      // YAML directive line (%YAML, %TAG)
    YAML_COMMENT,        // YAML inline comment token
    YAML_LINE_PREFIX,    // Embedded-YAML per-line prefix trivia (hashpipe `#|`)
    YAML_DOCUMENT_START, // YAML document start marker (---)
    YAML_DOCUMENT_END,   // YAML document end marker (...)

    BLOCK_QUOTE_MARKER, // >
    LINE_PREFIX,
    ALERT_MARKER,     // [!NOTE], [!TIP], etc.
    IMAGE_LINK_START, // ![
    LIST_MARKER,      // - + *
    TASK_CHECKBOX,    // [ ] or [x] or [X]
    COMMENT_START,    // <!--
    COMMENT_END,      // -->
    ATTRIBUTE,        // {#label} for headings, math, etc.
    ATTR_ID,          // #id (token text includes the leading '#')
    ATTR_CLASS,       // .class (token text includes the leading '.')
    ATTR_UNNUMBERED,
    ATTR_KEY_VALUE,  // key=value (node grouping the pieces below)
    ATTR_KEY,        // key (token, no '=')
    ATTR_VALUE,      // value or "value"/'value' (token text includes quotes)
    HORIZONTAL_RULE, // --- or *** or ___
    BLANK_LINE,

    LINK_START,           // [
    LINK,                 // [text](url)
    LINK_TEXT,            // text part of link
    LINK_TEXT_END,        // ] closing link text
    LINK_DEST_START,      // ( opening link destination
    LINK_DEST,            // (url) or (url "title")
    LINK_DEST_END,        // ) closing link destination
    LINK_REF,             // [ref] in reference links
    IMAGE_LINK,           // ![alt](url)
    IMAGE_ALT,            // alt text in image
    IMAGE_ALT_END,        // ] closing image alt
    IMAGE_DEST_START,     // ( opening image destination
    IMAGE_DEST_END,       // ) closing image destination
    AUTO_LINK,            // <http://example.com>
    AUTO_LINK_MARKER,     // < and >
    REFERENCE_DEFINITION, // [label]: url "title"
    FOOTNOTE_DEFINITION,  // [^id]: content
    FOOTNOTE_REFERENCE,   // [^id]
    FOOTNOTE_LABEL_START, // [^
    FOOTNOTE_LABEL_ID,    // id in [^id] or [^id]:
    FOOTNOTE_LABEL_END,   // ]
    FOOTNOTE_LABEL_COLON, // :
    REFERENCE_LABEL,      // [label] part
    REFERENCE_URL,        // url part
    REFERENCE_TITLE,      // "title" part

    WIKI_LINK,       // [[url]] or [[url|title]]
    IMAGE_WIKI_LINK, // ![[url]] or ![[url|title]]
    WIKI_LINK_OPEN,  // [[ or ![[
    WIKI_LINK_URL,   // URL slot (raw TEXT child, no inline parsing)
    WIKI_LINK_PIPE,  // | separator
    WIKI_LINK_TITLE, // title slot (raw TEXT child, no inline parsing)
    WIKI_LINK_CLOSE, // ]]

    INLINE_MATH_MARKER,  // $
    DISPLAY_MATH_MARKER, // $$
    INLINE_MATH,
    DISPLAY_MATH,
    MATH_CONTENT, // wrapper node for parsed TeX math content (subtree root)

    MATH_GROUP,          // { ... } brace group (node)
    MATH_OPTIONAL,       // [ ... ] optional argument (node)
    MATH_ENVIRONMENT,    // \begin{env} ... \end{env} (node)
    MATH_BEGIN,          // \begin plus its environment name (node)
    MATH_END,            // \end plus its environment name (node)
    MATH_NAME_GROUP,     // {name} following \begin or \end (node)
    MATH_DELIMITED,      // \left<d> ... \right<d> paired delimiters (node)
    MATH_SCRIPTED,       // base atom with one or more sub/superscripts (node)
    MATH_SUBSCRIPT,      // _ plus its optional one-atom argument (node)
    MATH_SUPERSCRIPT,    // ^ plus its optional one-atom argument (node)
    MATH_GROUP_OPEN,     // {
    MATH_GROUP_CLOSE,    // }
    MATH_BRACKET_OPEN,   // [
    MATH_BRACKET_CLOSE,  // ]
    MATH_COMMAND,        // control word plus attached groups/optionals (node)
    MATH_CONTROL_WORD,   // \foo control word
    MATH_CONTROL_SYMBOL, // \% single-character control sequence
    MATH_LINE_BREAK,     // \\ row terminator (node wrapping its control symbol)
    MATH_ALIGN,          // & alignment tab
    MATH_CARET,          // ^ superscript marker
    MATH_UNDERSCORE,     // _ subscript marker
    MATH_COMMENT,        // % to end of line (TeX comment)
    MATH_WORD,           // Badness-equivalent run of ordinary math characters
    MATH_SPACE,          // run of spaces/tabs
    MATH_TAB_ONE_COLUMN, // One source tab with one payload column remaining
    MATH_TAB_TWO_COLUMNS,
    MATH_TAB_THREE_COLUMNS,
    MATH_NEWLINE, // newline within math content
    MATH_EQUATION_LABEL,

    INLINE_FOOTNOTE_START, // ^[
    INLINE_FOOTNOTE_END,   // ]
    INLINE_FOOTNOTE,       // ^[text]

    CITATION,                // [@key] or @key
    CITATION_MARKER,         // @ or -@
    CITATION_KEY,            // The citation key identifier
    CITATION_BRACE_OPEN,     // { for complex keys
    CITATION_BRACE_CLOSE,    // } for complex keys
    CITATION_CONTENT,        // Text content in bracketed citations
    CITATION_SEPARATOR,      // ; between multiple citations
    CITATION_SUFFIX_START,   // [ after a narrative citation
    CITATION_SUFFIX_END,     // ] after a narrative citation suffix
    CROSSREF,                // Quarto cross-reference: @fig-*, @eq-*, etc.
    CROSSREF_MARKER,         // @ or -@ for cross-references
    CROSSREF_KEY,            // Cross-reference key identifier
    CROSSREF_BRACE_OPEN,     // { for braced cross-reference keys
    CROSSREF_BRACE_CLOSE,    // } for braced cross-reference keys
    CROSSREF_BOOKDOWN_OPEN,  // \@ref(
    CROSSREF_BOOKDOWN_CLOSE, // )

    BRACKETED_SPAN,     // [text]{.class}
    SPAN_CONTENT,       // text inside span
    SPAN_ATTRIBUTES,    // {.class key="val"}
    SPAN_BRACKET_OPEN,  // [
    SPAN_BRACKET_CLOSE, // ]

    SHORTCODE,              // {{< name args >}} or {{{< name args >}}}
    SHORTCODE_MARKER_OPEN,  // {{< or {{{<
    SHORTCODE_MARKER_CLOSE, // >}} or >}}}
    SHORTCODE_CONTENT,      // content between markers

    TOML_METADATA,
    TOML_METADATA_DELIM,
    TOML_METADATA_CONTENT,
    TOML_METADATA_TEXT,
    HUGO_SHORTCODE,
    HUGO_SHORTCODE_BLOCK,
    HUGO_SHORTCODE_TAG,
    HUGO_SHORTCODE_MARKER_OPEN,
    HUGO_SHORTCODE_MARKER_CLOSE,
    HUGO_SHORTCODE_CONTENT,
    HUGO_SHORTCODE_BODY,
    HUGO_SHORTCODE_TEXT,

    SVELTE_BLOCK_LOGIC,  // {#if}, {:else}, {/each}, ...
    SVELTE_TAG,          // {@html ...}, {@const ...}, {@debug ...}
    SVELTE_EXPRESSION,   // {expr}
    SVELTE_MARKER_OPEN,  // {
    SVELTE_MARKER_CLOSE, // }
    SVELTE_CONTENT,      // verbatim content between the braces
    SVELTE_BLOCK,        // a standalone Svelte span occupying a whole line

    INLINE_CODE,
    INLINE_CODE_MARKER,  // ` or `` or ```
    INLINE_CODE_CONTENT, // Literal inline code content
    INLINE_EXEC,         // Inline executable code span variants
    INLINE_EXEC_MARKER,  // Backtick markers delimiting inline executable code
    INLINE_EXEC_LANG,    // Runtime marker (`r` or `{r}`)
    INLINE_EXEC_CONTENT, // Executable inline code expression
    INLINE_EXEC_SPAN,    // Ordinary executable span, distinct from nested-backtick tails
    CODE_FENCE_MARKER,   // ``` or ~~~
    CODE_BLOCK,

    RAW_INLINE,         // `content`{=format}
    RAW_INLINE_MARKER,  // ` markers
    RAW_INLINE_FORMAT,  // format name (html, latex, etc.)
    RAW_INLINE_CONTENT, // raw content

    EMPHASIS,           // *text* or _text_
    STRONG,             // **text** or __text__
    STRIKEOUT,          // ~~text~~
    MARK,               // ==text==
    SUPERSCRIPT,        // ^text^
    SUBSCRIPT,          // ~text~
    EMPHASIS_MARKER,    // * or _ (for emphasis)
    STRONG_MARKER,      // ** or __ (for strong)
    STRIKEOUT_MARKER,   // ~~ (for strikeout)
    MARK_MARKER,        // == (for mark/highlight)
    SUPERSCRIPT_MARKER, // ^ (for superscript)
    SUBSCRIPT_MARKER,   // ~ (for subscript)

    DOCUMENT,

    YAML_METADATA,
    YAML_METADATA_CONTENT,    // Content lines inside YAML metadata block
    YAML_STREAM, // YAML 1.2 stream wrapper (zero or more YAML_DOCUMENT children + trivia)
    YAML_DOCUMENT, // a single YAML document (markers + body)
    YAML_SCALAR, // YAML scalar value node (wraps YAML_SCALAR_TEXT content + NEWLINE/prefix leaves)
    YAML_BLOCK_MAP, // YAML block mapping container
    YAML_BLOCK_MAP_ENTRY, // YAML block mapping entry (key: value)
    YAML_BLOCK_MAP_KEY, // YAML block mapping key wrapper
    YAML_BLOCK_MAP_VALUE, // YAML block mapping value wrapper
    YAML_FLOW_MAP, // YAML flow mapping container ({key: value, ...})
    YAML_FLOW_MAP_ENTRY, // YAML flow mapping entry
    YAML_FLOW_MAP_KEY, // YAML flow mapping key wrapper
    YAML_FLOW_MAP_VALUE, // YAML flow mapping value wrapper
    YAML_FLOW_SEQUENCE, // YAML flow sequence container ([a, b, ...])
    YAML_FLOW_SEQUENCE_ITEM, // YAML flow sequence item wrapper
    YAML_BLOCK_SEQUENCE, // YAML block sequence container (- item ...)
    YAML_BLOCK_SEQUENCE_ITEM, // YAML block sequence item wrapper
    YAML_BLOCK_SEQ_ENTRY, // YAML block sequence entry marker (-)

    PANDOC_TITLE_BLOCK,
    MMD_TITLE_BLOCK,
    FENCED_DIV,
    VITEPRESS_CONTAINER,
    VITEPRESS_CONTAINER_OPEN,
    VITEPRESS_CONTAINER_CLOSE,
    VITEPRESS_CONTAINER_FENCE,
    VITEPRESS_CONTAINER_TYPE,
    VITEPRESS_CONTAINER_TITLE,
    ADMONITION,
    MYST_DIRECTIVE,
    PARAGRAPH,
    PLAIN, // Inline content without paragraph break (tight lists, definition lists, table cells)
    BLOCK_QUOTE,
    ALERT,
    LIST,
    LIST_ITEM,
    DEFINITION_LIST,
    DEFINITION_ITEM,
    TERM,
    DEFINITION,
    DEFINITION_MARKER, // : or ~
    LINE_BLOCK,
    LINE_BLOCK_LINE,
    LINE_BLOCK_MARKER, // |
    COMMENT,
    FIGURE, // Standalone image (Pandoc figure)

    HTML_BLOCK,         // Generic HTML block
    HTML_BLOCK_TAG,     // Opening/closing tags
    HTML_BLOCK_CONTENT, // Content between tags
    HTML_BLOCK_DIV,
    HTML_BLOCK_RAW,
    HTML_ATTRS,

    INLINE_HTML,
    INLINE_HTML_CONTENT,
    INLINE_HTML_SPAN,

    TEX_BLOCK, // Raw tex block (e.g., LaTeX commands)

    HEADING,
    HEADING_CONTENT,
    ATX_HEADING_MARKER,       // leading #####
    SETEXT_HEADING_UNDERLINE, // ===== or -----

    LATEX_COMMAND, // \command{...}

    SIMPLE_TABLE,
    MULTILINE_TABLE,
    PIPE_TABLE,
    GRID_TABLE,
    TABLE_HEADER,
    TABLE_FOOTER,
    TABLE_SEPARATOR,
    TABLE_ROW,
    TABLE_CELL,
    TABLE_CAPTION,
    TABLE_CAPTION_PREFIX, // "Table: ", "table: ", or ": "
    TABLE_SEP_DELIM,      // single column delimiter: `|` (pipe) or `+` (grid)
    TABLE_SEP_DASHES,     // a run of `-`
    TABLE_SEP_EQUALS,     // a run of `=` (grid `+===+` header divider)
    TABLE_SEP_COLON,      // single `:` alignment marker
    TABLE_SEP_WHITESPACE, // interior spaces/tabs between dash runs

    CODE_FENCE_OPEN,
    CODE_FENCE_CLOSE,
    CODE_INFO,     // Raw info string (preserved for lossless formatting)
    CODE_LANGUAGE, // Parsed language identifier (r, python, etc.)

    CHUNK_OPTIONS,          // Container for all chunk options
    CHUNK_OPTION,           // Single option (key=value pair)
    CHUNK_OPTION_KEY,       // Option name (e.g., echo, fig.cap)
    CHUNK_OPTION_VALUE,     // Option value (e.g., TRUE, "text")
    CHUNK_OPTION_QUOTE,     // Quote character (" or ') if present
    CHUNK_LABEL,            // Special case: unlabeled first option in {r mylabel}
    HASHPIPE_YAML_PREAMBLE, // Hashpipe YAML option preamble region inside CODE_CONTENT
    HASHPIPE_YAML_CONTENT,  // Content lines belonging to hashpipe YAML preamble
    HASHPIPE_CODE_INDENT,   // Code whitespace before a hashpipe comment marker
    HASHPIPE_PREFIX,        // Hashpipe option marker prefix (e.g., #|, //|, --|)

    CODE_CONTENT,
    CODE_FENCE_INDENT, // Body whitespace removed by the opening fence's indentation
    CODE_TAB_ONE_COLUMN, // One source tab with one payload column remaining
    CODE_TAB_TWO_COLUMNS,
    CODE_TAB_THREE_COLUMNS,

    DIV_FENCE_OPEN,
    DIV_FENCE_CLOSE,
    DIV_INFO,
    DIV_CONTENT,

    ADMONITION_MARKER, // `!!!`, `???`, or `???+`
    ADMONITION_TYPE,   // type/class words (e.g. `note`, `danger highlight`)
    ADMONITION_TITLE,  // optional quoted title (e.g. `"Heads up"`)

    MYST_DIRECTIVE_OPEN,   // opener line node (fence + name + optional argument)
    MYST_DIRECTIVE_CLOSE,  // closer line node (matching fence)
    MYST_DIRECTIVE_FENCE,  // the fence run itself (```` ``` ````, `~~~`, or `:::`)
    MYST_DIRECTIVE_NAME,   // the `{name}` token, braces included (lossless)
    MYST_DIRECTIVE_ARG,    // argument text after `{name}` on the opener line
    MYST_DIRECTIVE_OPTION, // one `:key: value` option line node
    MYST_DIRECTIVE_OPTION_MARKER, // a `:` delimiter (leading and closing colon)
    MYST_DIRECTIVE_OPTION_NAME, // the option key (e.g. `alt`)
    MYST_DIRECTIVE_OPTION_VALUE, // the option value (e.g. `An image`)
    MYST_DIRECTIVE_BODY,   // verbatim body of a code/math directive (raw, not reflowed)

    MYST_ROLE,         // the whole role
    MYST_ROLE_NAME,    // the `{name}` token, braces included
    MYST_ROLE_MARKER,  // the backtick run delimiting the content
    MYST_ROLE_CONTENT, // the literal content between the backticks

    MYST_TARGET,             // a `(label)=` target line
    MYST_TARGET_LABEL,       // the label between `(` and `)=`
    MYST_COMMENT,            // a `% ...` line comment
    MYST_BLOCK_BREAK,        // a `+++` block break line
    MYST_BLOCK_BREAK_MARKER, // the `+++` marker run
    MYST_BLOCK_BREAK_META,   // optional trailing cell metadata after `+++`
    MYST_SUBSTITUTION,       // an inline `{{ name }}` substitution
    MYST_SUBSTITUTION_NAME,  // the substitution key between `{{` and `}}`

    EMOJI, // :alias:

    UNRESOLVED_REFERENCE,

    // Structured children of LINK_DEST. Appended to preserve existing raw
    // discriminants used by incremental parse fingerprints.
    LINK_DEST_URL,
    LINK_DEST_TITLE,
    LINK_DEST_URL_MARKER,
    LINK_DEST_TITLE_MARKER,

    ALERT_TITLE,
    VITEPRESS_SNIPPET,
    VITEPRESS_SNIPPET_MARKER,
    VITEPRESS_SNIPPET_SOURCE,
    VITEPRESS_TOC,
    VITEPRESS_TOC_MARKER,
    VITEPRESS_TOC_SUFFIX,
}

impl SyntaxKind {
    pub(crate) fn is_math_tab(self) -> bool {
        matches!(
            self,
            Self::MATH_TAB_ONE_COLUMN | Self::MATH_TAB_TWO_COLUMNS | Self::MATH_TAB_THREE_COLUMNS
        )
    }

    /// Host trivia that YAML consumers skip when decoding a multiline value.
    pub fn is_yaml_line_prefix(self) -> bool {
        matches!(
            self,
            Self::YAML_LINE_PREFIX
                | Self::LINE_PREFIX
                | Self::CODE_FENCE_INDENT
                | Self::HASHPIPE_CODE_INDENT
                | Self::CODE_TAB_ONE_COLUMN
                | Self::CODE_TAB_TWO_COLUMNS
                | Self::CODE_TAB_THREE_COLUMNS
        )
    }
}

impl From<SyntaxKind> for rowan::SyntaxKind {
    fn from(kind: SyntaxKind) -> Self {
        Self(kind as u16)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PanacheLanguage {}

impl Language for PanacheLanguage {
    type Kind = SyntaxKind;

    fn kind_from_raw(raw: rowan::SyntaxKind) -> Self::Kind {
        unsafe { std::mem::transmute::<u16, SyntaxKind>(raw.0) }
    }

    fn kind_to_raw(kind: Self::Kind) -> rowan::SyntaxKind {
        kind.into()
    }
}
