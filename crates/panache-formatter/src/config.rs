use std::collections::HashMap;

use panache_parser::semantic::math::SignatureScope;
use panache_parser::semantic::math::{ArgKind, ArgumentDomain};

pub use panache_parser::Dialect;
pub use panache_parser::Extensions;
pub use panache_parser::Extensions as ParserExtensions;
pub use panache_parser::Flavor;
pub use panache_parser::PandocCompat;
pub use panache_parser::ParserOptions;

fn default_external_max_parallel() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .clamp(1, 8)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "lowercase"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum MathDelimiterStyle {
    /// Preserve original delimiter style (\(...\) stays \(...\), $...$ stays $...$)
    #[default]
    Preserve,
    /// Normalize all to dollar syntax ($...$ and $$...$$)
    Dollars,
    /// Normalize all to backslash syntax (\(...\) and \[...\])
    Backslash,
}

/// How TeX math content is formatted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "kebab-case"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum MathMode {
    /// Keep math content on the formatter's verbatim preservation path.
    Verbatim,
    /// Normalize math while retaining authored top-level soft display lines.
    Preserve,
    /// Normalize math and flatten free display rows without width wrapping.
    SingleLine,
    /// Normalize math and reflow over-width display formulas.
    #[default]
    Reflow,
}

/// Default indentation (in columns) for top-level tables.
pub const DEFAULT_TABLE_INDENT: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "lowercase"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum TabStopMode {
    /// Normalize tabs to spaces (4-column tab stop).
    #[default]
    Normalize,
    /// Preserve tabs in literal code spans/blocks.
    Preserve,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FormatterConfig {
    pub cmd: String,
    pub args: Vec<String>,
    pub stdin: bool,
}

/// One positional argument in a configured TeX math-command signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(
    feature = "serde",
    serde(deny_unknown_fields, rename_all = "kebab-case")
)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct MathArgumentConfig {
    /// Delimiter shape. Brackets are optional; braces are required.
    pub kind: ArgKind,
    /// Whether consumers may interpret the argument as math, text, or neither.
    pub domain: ArgumentDomain,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "kebab-case"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum WrapMode {
    Preserve,
    Reflow,
    Sentence,
    /// Start each sentence on a new line and wrap overlong lines.
    SentenceWrap,
    /// Preserve existing soft line breaks AND add breaks at sentence
    /// boundaries (semantic line breaks; see <https://sembr.org/>).
    Semantic,
    /// Preserve soft line breaks, add sentence breaks, and wrap overlong lines.
    SemanticWrap,
}

impl WrapMode {
    pub(crate) fn wraps_sentences_to_width(&self) -> bool {
        matches!(self, Self::SentenceWrap | Self::SemanticWrap)
    }

    pub(crate) fn preserves_sentence_line_breaks(&self) -> bool {
        matches!(self, Self::Semantic | Self::SemanticWrap)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "kebab-case"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum HorizontalRuleStyle {
    /// Expand horizontal rules to the configured line width (Pandoc-style).
    #[default]
    LineWidth,
    /// Emit a compact three-dash rule (`---`).
    Compact,
}

/// Source spelling of punctuation in prose.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "lowercase"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum SmartPunctuation {
    /// Leave punctuation as written.
    #[default]
    Preserve,
    /// Write straight quotes with `smart` or `smart-quotes`, and `--`, `---`,
    /// and `...` with `smart`. Preserve punctuation otherwise.
    Ascii,
    /// Write English curly quotes, en/em dashes, and `…`.
    Unicode,
}

impl SmartPunctuation {
    pub fn for_flavor(_flavor: Flavor) -> Self {
        Self::default()
    }
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "lowercase"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum LineEnding {
    Auto,
    Lf,
    Crlf,
}

#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "lowercase"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum BlankLines {
    /// Preserve original blank lines (any number)
    Preserve,
    /// Collapse multiple consecutive blank lines to a single blank line
    Collapse,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FormatterExtensions {
    pub auto_identifiers: bool,
    pub blank_before_header: bool,
    pub bookdown_references: bool,
    pub east_asian_line_breaks: bool,
    pub escaped_line_breaks: bool,
    pub gfm_auto_identifiers: bool,
    pub quarto_crossrefs: bool,
    pub smart: bool,
    pub smart_quotes: bool,
}

impl Default for FormatterExtensions {
    fn default() -> Self {
        Self::for_flavor(Flavor::default())
    }
}

impl FormatterExtensions {
    pub fn for_flavor(flavor: Flavor) -> Self {
        let parser_defaults = ParserExtensions::for_flavor(flavor);
        let smart_default = matches!(flavor, Flavor::Pandoc | Flavor::Quarto | Flavor::RMarkdown);

        Self {
            auto_identifiers: parser_defaults.auto_identifiers,
            blank_before_header: parser_defaults.blank_before_header,
            bookdown_references: parser_defaults.bookdown_references,
            east_asian_line_breaks: parser_defaults.east_asian_line_breaks,
            escaped_line_breaks: parser_defaults.escaped_line_breaks,
            gfm_auto_identifiers: parser_defaults.gfm_auto_identifiers,
            quarto_crossrefs: parser_defaults.quarto_crossrefs,
            smart: smart_default,
            smart_quotes: false,
        }
    }

    pub fn merge_with_flavor(overrides: HashMap<String, bool>, flavor: Flavor) -> Self {
        let mut base = Self::for_flavor(flavor);
        base.apply_overrides(overrides);
        base
    }

    /// Apply `overrides` on top of an already-resolved `FormatterExtensions`.
    /// Unknown keys are silently ignored. Use this when layering individual
    /// extension overrides on top of a config that has already merged flavor
    /// defaults + file-based overrides (e.g. CLI `-o extensions.<name>=<bool>`).
    pub fn apply_overrides(&mut self, overrides: HashMap<String, bool>) {
        for (key, value) in overrides {
            self.set_by_name(&key, value);
        }
    }
}

/// See [`known_extensions!`](panache_parser::Extensions) for the parser-side
/// twin. The formatter extension surface is a small subset; the macro keeps
/// the runtime setter, public name list, state iterator, and JSON Schema
/// generator in lockstep.
macro_rules! known_formatter_extensions {
    ( $( $kebab:literal => $field:ident ),* $(,)? ) => {
        impl FormatterExtensions {
            /// Canonical kebab-case names accepted in `[extensions]` that
            /// affect formatter behavior (a subset of the parser names).
            pub const KNOWN_NAMES: &'static [&'static str] = &[ $($kebab),* ];

            /// Canonical names and current states of all formatter extensions.
            pub fn states(&self) -> impl Iterator<Item = (&'static str, bool)> {
                [$(($kebab, self.$field)),*].into_iter()
            }

            /// True if `name` matches a known formatter extension. Only
            /// kebab-case is accepted; snake_case aliases were removed in 3.0.
            pub fn is_known_name(name: &str) -> bool {
                let normalized = name.to_ascii_lowercase();
                Self::KNOWN_NAMES.iter().any(|k| *k == normalized)
            }

            fn set_by_name(&mut self, name: &str, value: bool) -> bool {
                match name.to_ascii_lowercase().as_str() {
                    $( $kebab => { self.$field = value; true } )*
                    _ => false,
                }
            }
        }
    };
}

known_formatter_extensions! {
    "auto-identifiers" => auto_identifiers,
    "blank-before-header" => blank_before_header,
    "bookdown-references" => bookdown_references,
    "east-asian-line-breaks" => east_asian_line_breaks,
    "escaped-line-breaks" => escaped_line_breaks,
    "gfm-auto-identifiers" => gfm_auto_identifiers,
    "quarto-crossrefs" => quarto_crossrefs,
    "smart" => smart,
    "smart-quotes" => smart_quotes,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub flavor: Flavor,
    pub parser_extensions: ParserExtensions,
    pub formatter_extensions: FormatterExtensions,
    pub line_ending: Option<LineEnding>,
    pub line_width: usize,
    pub math_indent: usize,
    /// Optional width override for display math reflow.
    pub math_line_width: Option<usize>,
    pub math_delimiter_style: MathDelimiterStyle,
    /// Explicit positional signatures for TeX commands, keyed without `\\`.
    pub math_signatures: std::collections::BTreeMap<String, Vec<MathArgumentConfig>>,
    /// Effective configured-plus-document signature scope for this format run.
    #[doc(hidden)]
    pub math_signature_scope: SignatureScope,
    /// Indentation (in columns) applied to top-level pipe, simple, and
    /// multiline tables. Grid tables ignore this and stay flush at column 0,
    /// since Pandoc only recognizes a grid table whose border starts at column
    /// 0. Nested tables honor their container indent instead.
    pub table_indent: usize,
    pub tab_stops: TabStopMode,
    pub tab_width: usize,
    pub wrap: Option<WrapMode>,
    pub blank_lines: BlankLines,
    /// How horizontal rules are rendered: expanded to the line width
    /// (default) or as a compact `---`.
    pub horizontal_rule_style: HorizontalRuleStyle,
    /// Source spelling of punctuation. Defaults to preservation. ASCII
    /// normalization requires the corresponding `smart` or `smart-quotes`
    /// renderer extension.
    pub smart_punctuation: SmartPunctuation,
    /// Document-language fallback used by sentence wrapping when the document
    /// has no YAML `lang:`. Normalized lowercase code (e.g. `de`, `pt-br`).
    pub lang: Option<String>,
    /// User-supplied no-break abbreviations for sentence wrapping, keyed by
    /// language code (or the literal `"default"` bucket applied to every
    /// document). Values are raw abbreviation strings; they are
    /// candidate-normalized at resolution time.
    pub no_break_abbreviations: std::collections::BTreeMap<String, Vec<String>>,
    /// Language → Formatter(s) mapping (supports multiple formatters per language)
    pub formatters: HashMap<String, Vec<FormatterConfig>>,
    /// Max parallel external tool invocations (formatters/linters) per document.
    pub external_max_parallel: usize,
    /// Compatibility target for ambiguous Pandoc behavior.
    pub parser: PandocCompat,
    /// Math content formatting and display line-breaking policy.
    pub math: MathMode,
}

impl Default for Config {
    fn default() -> Self {
        let flavor = Flavor::default();
        Self {
            flavor,
            parser_extensions: ParserExtensions::for_flavor(flavor),
            formatter_extensions: FormatterExtensions::for_flavor(flavor),
            line_ending: Some(LineEnding::Auto),
            line_width: 80,
            math_indent: 2,
            math_line_width: None,
            math_delimiter_style: MathDelimiterStyle::default(),
            math_signatures: std::collections::BTreeMap::new(),
            math_signature_scope: SignatureScope::default(),
            table_indent: DEFAULT_TABLE_INDENT,
            tab_stops: TabStopMode::Normalize,
            tab_width: 4,
            wrap: Some(WrapMode::Reflow),
            blank_lines: BlankLines::Collapse,
            horizontal_rule_style: HorizontalRuleStyle::default(),
            smart_punctuation: SmartPunctuation::for_flavor(flavor),
            lang: None,
            no_break_abbreviations: std::collections::BTreeMap::new(),
            formatters: HashMap::new(), // Opt-in: empty by default
            external_max_parallel: default_external_max_parallel(),
            parser: PandocCompat::default(),
            math: MathMode::default(),
        }
    }
}

impl Config {
    /// Markdown dialect implied by the configured flavor.
    pub fn dialect(&self) -> Dialect {
        Dialect::for_flavor(self.flavor)
    }

    pub fn parser_options(&self) -> ParserOptions {
        ParserOptions {
            flavor: self.flavor,
            dialect: self.dialect(),
            extensions: self.parser_extensions.clone(),
            pandoc_compat: self.parser,
            preserve_unresolved_references: false,
            crossref_prefixes: Vec::new(),
            refdef_labels: None,
        }
    }
}

#[derive(Default, Clone)]
pub struct ConfigBuilder {
    config: Config,
}

impl ConfigBuilder {
    pub fn smart_punctuation(mut self, mode: SmartPunctuation) -> Self {
        self.config.smart_punctuation = mode;
        self
    }

    pub fn math(mut self, mode: MathMode) -> Self {
        self.config.math = mode;
        self
    }

    pub fn math_indent(mut self, indent: usize) -> Self {
        self.config.math_indent = indent;
        self
    }

    pub fn tab_stops(mut self, mode: TabStopMode) -> Self {
        self.config.tab_stops = mode;
        self
    }

    pub fn table_indent(mut self, indent: usize) -> Self {
        self.config.table_indent = indent;
        self
    }

    pub fn tab_width(mut self, width: usize) -> Self {
        self.config.tab_width = width;
        self
    }

    pub fn line_width(mut self, width: usize) -> Self {
        self.config.line_width = width;
        self
    }

    pub fn line_ending(mut self, ending: LineEnding) -> Self {
        self.config.line_ending = Some(ending);
        self
    }

    pub fn blank_lines(mut self, mode: BlankLines) -> Self {
        self.config.blank_lines = mode;
        self
    }

    pub fn horizontal_rule_style(mut self, style: HorizontalRuleStyle) -> Self {
        self.config.horizontal_rule_style = style;
        self
    }

    pub fn build(self) -> Config {
        self.config
    }
}

#[cfg(all(test, feature = "schema"))]
mod schema_tests {
    use super::*;

    fn assert_wire_values<T: schemars::JsonSchema>(expected: &[&str]) {
        let s = serde_json::to_string(&schemars::schema_for!(T)).unwrap();
        for value in expected {
            assert!(
                s.contains(&format!("\"{value}\"")),
                "expected lowercase wire value {value:?} in schema: {s}"
            );
        }
    }

    #[test]
    fn math_delimiter_style_values_are_lowercase() {
        assert_wire_values::<MathDelimiterStyle>(&["preserve", "dollars", "backslash"]);
    }

    #[test]
    fn math_mode_values_are_kebab_case() {
        assert_wire_values::<MathMode>(&["verbatim", "preserve", "single-line", "reflow"]);
    }

    #[test]
    fn tab_stop_mode_values_are_lowercase() {
        assert_wire_values::<TabStopMode>(&["normalize", "preserve"]);
    }

    #[test]
    fn wrap_mode_values_are_lowercase() {
        assert_wire_values::<WrapMode>(&[
            "preserve",
            "reflow",
            "sentence",
            "sentence-wrap",
            "semantic",
            "semantic-wrap",
        ]);
        let s = serde_json::to_string(&schemars::schema_for!(WrapMode)).unwrap();
        assert!(!s.contains("\"Reflow\""), "PascalCase variant leaked: {s}");
    }

    #[test]
    fn line_ending_values_are_lowercase() {
        assert_wire_values::<LineEnding>(&["auto", "lf", "crlf"]);
    }

    #[test]
    fn blank_lines_values_are_lowercase() {
        assert_wire_values::<BlankLines>(&["preserve", "collapse"]);
    }

    #[test]
    fn smart_punctuation_values_are_lowercase() {
        assert_wire_values::<SmartPunctuation>(&["preserve", "ascii", "unicode"]);
    }

    #[test]
    fn horizontal_rule_style_values_are_kebab_case() {
        assert_wire_values::<HorizontalRuleStyle>(&["line-width", "compact"]);
        let s = serde_json::to_string(&schemars::schema_for!(HorizontalRuleStyle)).unwrap();
        assert!(
            !s.contains("\"LineWidth\""),
            "PascalCase variant leaked: {s}"
        );
    }
}
