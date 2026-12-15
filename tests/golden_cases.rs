//! Golden test cases for panache formatter.
//!
//! Each test case is a directory under `tests/fixtures/cases/` containing:
//! - `input.*` - Source file (`.md`, `.qmd`, or `.Rmd`)
//! - `expected.*` - Expected formatted output (same extension as input)
//! - `panache.toml` - (Optional) Config to test specific flavors/extensions
//!
//! Run with `UPDATE_EXPECTED=1 cargo test` to regenerate expected outputs.

use panache_dev::{
    Config,
    config::{Extensions, Flavor, FormatterExtensions, WrapMode},
    format,
};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Find a file with given base name and any supported extension.
fn find_file_with_extension(dir: &Path, base: &str) -> Option<PathBuf> {
    for ext in &["md", "qmd", "Rmd", "svx"] {
        let path = dir.join(format!("{}.{}", base, ext));
        if path.exists() {
            return Some(path);
        }
    }
    None
}

/// Load config from test case directory if it exists.
fn load_test_config(dir: &Path) -> Option<Config> {
    let config_path = dir.join("panache.toml");
    if config_path.exists() {
        let content = fs::read_to_string(config_path).ok()?;
        toml::from_str(&content).ok()
    } else {
        None
    }
}

fn detect_fixture_flavor(input_path: &Path, fallback: Flavor) -> Flavor {
    let ext = input_path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase());

    match ext.as_deref() {
        Some("qmd") => Flavor::Quarto,
        Some("rmd") | Some("rmarkdown") => Flavor::RMarkdown,
        Some("svx") => Flavor::Mdsvex,
        _ => fallback,
    }
}

/// Run a single golden test case.
fn run_golden_case(case_name: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("cases")
        .join(case_name);

    let update_expected = std::env::var_os("UPDATE_EXPECTED").is_some();
    // Find input file with any supported extension
    let input_path = find_file_with_extension(&dir, "input")
        .unwrap_or_else(|| panic!("No input file found in {}", case_name));

    // Determine expected path based on input extension
    let input_ext = input_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("qmd");
    let expected_path = dir.join(format!("expected.{}", input_ext));

    // Load optional config, then apply extension-based flavor detection for
    // config-less fixtures (matching CLI behavior for qmd/Rmd inputs).
    //
    // When a fixture's `panache.toml` sets only `flavor = "..."` (no
    // `[extensions]` table), serde leaves `extensions` at its `Default` —
    // which is Pandoc — so dialect-divergent parser paths gated on the
    // CommonMark/GFM flavor would silently fall back to Pandoc behavior.
    // Re-derive extension defaults from the resolved flavor so the fixture
    // actually exercises the flavor it declares.
    let config = match load_test_config(&dir) {
        Some(mut config) => {
            let toml_text = fs::read_to_string(dir.join("panache.toml")).unwrap_or_default();
            let toml_value: toml::Value =
                toml::from_str(&toml_text).unwrap_or(toml::Value::Table(toml::value::Table::new()));
            let extensions_overridden = toml_value.get("extensions").is_some();
            let formatter_extensions_overridden = toml_value.get("formatter-extensions").is_some()
                || toml_value.get("formatter_extensions").is_some();

            config.flavor = detect_fixture_flavor(&input_path, config.flavor);
            if !extensions_overridden {
                config.extensions = Extensions::for_flavor(config.flavor);
            }
            if !formatter_extensions_overridden {
                config.formatter_extensions = FormatterExtensions::for_flavor(config.flavor);
            }
            Some(config)
        }
        None => {
            let mut config = Config::default();
            let flavor = detect_fixture_flavor(&input_path, config.flavor);
            config.flavor = flavor;
            config.extensions = Extensions::for_flavor(flavor);
            config.formatter_extensions = FormatterExtensions::for_flavor(flavor);
            Some(config)
        }
    };

    // Read input file - preserve line endings exactly
    let input = fs::read_to_string(&input_path).unwrap();

    // Test formatting
    let output = format(&input, config.clone(), None);

    // Idempotency: formatting twice should equal once
    let output_twice = format(&output, config.clone(), None);
    similar_asserts::assert_eq!(output, output_twice, "idempotency: {}", case_name);

    for (source, native_name) in [(&input, "input.native"), (&output, "expected.native")] {
        if let Ok(expected) = fs::read_to_string(dir.join(native_name)) {
            use panache_parser::{pandoc_ast::normalize_native, to_pandoc_ast_with_options};
            let options = config.as_ref().unwrap().parser_options();
            let tree = panache_parser::parser::Parser::new(source, &options).parse();
            let actual = to_pandoc_ast_with_options(&tree, &options);
            assert_eq!(
                normalize_native(&actual),
                normalize_native(&expected),
                "{case_name}"
            );
        }
    }

    if update_expected {
        fs::write(&expected_path, &output).unwrap();
        return;
    }

    let expected = fs::read_to_string(&expected_path).unwrap_or_else(|_| input.clone());

    similar_asserts::assert_eq!(expected, output, "case: {}", case_name);
}

#[test]
fn pandoc_preserve_wrap_keeps_quoted_code_span_content() {
    let input = "> `x\n\ty\n>  z`\n";
    let expected = "> `x\n> y\n>  z`\n";
    let config = Config {
        flavor: Flavor::Pandoc,
        wrap: Some(WrapMode::Preserve),
        ..Config::default()
    };

    let output = format(input, Some(config.clone()), None);
    assert_eq!(output, expected);
    assert_eq!(format(&output, Some(config), None), expected);
}

#[test]
fn quarto_include_lines_survive_every_wrapping_mode() {
    let input = include_str!("fixtures/cases/quarto_include_lines/input.qmd");
    let expected = include_str!("fixtures/cases/quarto_include_lines/expected.qmd");
    let padded = "{{< include _a.qmd >}}  \n{{< include _b.qmd >}}\n";
    let flavor = Flavor::Quarto;
    for wrap in [
        WrapMode::Reflow,
        WrapMode::Sentence,
        WrapMode::SentenceWrap,
        WrapMode::Semantic,
        WrapMode::SemanticWrap,
        WrapMode::Preserve,
    ] {
        let config = Config {
            flavor,
            extensions: Extensions::for_flavor(flavor),
            formatter_extensions: FormatterExtensions::for_flavor(flavor),
            wrap: Some(wrap.clone()),
            ..Config::default()
        };
        assert_eq!(
            format(input, Some(config.clone()), None),
            expected,
            "{wrap:?}"
        );
        assert_eq!(format(padded, Some(config), None), padded, "{wrap:?}");
    }
}

#[test]
fn commonmark_literal_backslashes_before_a_hard_break() {
    let flavor = Flavor::CommonMark;
    for (before_spaces, before_break) in [(r"\", r"\\\"), (r"\\", r"\\\"), (r"\\\", r"\\\\\")] {
        let input = format!("path{before_spaces}  \nnext\n");
        let expected = format!("path{before_break}\nnext\n");
        for (wrap, line_width) in [
            (WrapMode::Reflow, 80),
            (WrapMode::Reflow, 6),
            (WrapMode::Preserve, 80),
            (WrapMode::Sentence, 80),
            (WrapMode::Semantic, 80),
        ] {
            let config = Config {
                flavor,
                extensions: Extensions::for_flavor(flavor),
                formatter_extensions: FormatterExtensions::for_flavor(flavor),
                wrap: Some(wrap.clone()),
                line_width,
                ..Default::default()
            };
            let output = format(&input, Some(config.clone()), None);
            assert_eq!(output, expected, "{wrap:?}, width {line_width}");
            assert_eq!(format(&output, Some(config), None), output);
        }
    }
}

#[test]
fn commonmark_indented_block_markers_after_hard_break() {
    let flavor = Flavor::CommonMark;
    for (input, content) in [
        ("x  \n    # y\n", r"\# y"),
        ("x\\\n\t###### y\n", r"\###### y"),
        ("x  \r\n    ##\r\n", r"\##"),
        ("x  \n    #*y*\n", "#*y*"),
        ("- x  \n      ## y\n", r"\## y"),
        ("> x  \n>     ### y\n", r"\### y"),
        ("*x  \n    # y*\n", r"\# y*"),
        ("[x  \n    # y](url)\n", r"\# y](url)"),
        ("x  \n    > y\n", r"\> y"),
        ("x\\\n\t>>y\n", r"\>>y"),
        ("x  \r\n    >\r\n", r"\>"),
        ("- x  \n      > y\n", r"\> y"),
        ("> x  \n>     > y\n", r"\> y"),
        ("*x  \n    > y*\n", r"\> y*"),
        ("[x  \n    > y](url)\n", r"\> y](url)"),
    ] {
        for wrap in [
            WrapMode::Reflow,
            WrapMode::Preserve,
            WrapMode::Sentence,
            WrapMode::Semantic,
        ] {
            let config = Config {
                flavor,
                extensions: Extensions::for_flavor(flavor),
                formatter_extensions: FormatterExtensions::for_flavor(flavor),
                wrap: Some(wrap.clone()),
                ..Config::default()
            };
            let output = format(input, Some(config.clone()), None);
            assert_eq!(
                output
                    .lines()
                    .nth(1)
                    .map(|line| line.trim_start_matches([' ', '\t', '>'])),
                Some(content),
                "{input:?} in {wrap:?} mode produced {output:?}"
            );
            assert_eq!(format(&output, Some(config), None), output);
            assert_commonmark_html_eq(input, &output);
        }
    }
}

#[test]
fn formatter_preserves_html_closers_at_list_item_table_and_quote_boundaries() {
    use panache_dev::format_with_tree;
    use panache_parser::parser::Parser;

    let config = Config::default();
    for input in [
        "- <div>\n\n  col1  col2\n  ----- -----\n  a     b\n  </div>\n",
        "- <div>\n\n  col1  col2\n  ----- -----\n  a     b\n  </div>\n  after\n",
        "- <div>\n\n  col1  col2\n  ----- -----\n  a     b\n  </div>\n- next\n",
        "- <div>\n\n  - sub\n\n    A    B\n    --- ---\n    x    y\n  </div>\n",
        "- <div>\n\n  > a\n   </div>\n",
    ] {
        let (tree, errors) = Parser::new(input, &config.parser_options()).parse_with_errors();
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(format_with_tree(input, &tree, &config, None), input);
    }
}

#[test]
fn raw_html_preserves_prefix_only_final_lines() {
    let config = Config {
        flavor: Flavor::CommonMark,
        extensions: Extensions::for_flavor(Flavor::CommonMark),
        ..Default::default()
    };
    for prefix in [">", "> >", "> > >"] {
        let input = format!("{prefix} <script>\n{prefix}");
        let output = format(&input, Some(config.clone()), None);
        assert_eq!(output, format!("{input}\n"));
        assert_eq!(format(&output, Some(config.clone()), None), output);
    }
}

#[test]
fn pandoc_preserve_wrap_keeps_indented_div_after_bare_item_as_prose() {
    let input =
        include_str!("fixtures/cases/pandoc_indented_div_after_bare_item_is_prose/input.md");
    let config = Config {
        wrap: Some(WrapMode::Preserve),
        ..Config::default()
    };
    let output = format(input, Some(config.clone()), None);
    assert!(output.contains("\\::: {.note}"));
    assert_eq!(format(&output, Some(config), None), output);
}

#[test]
fn html_block_dedented_paragraph_preserves_commonmark_html() {
    assert_commonmark_html_preserved(
        include_str!("fixtures/cases/html_block_dedented_paragraph_commonmark/input.md"),
        Flavor::CommonMark,
    );
}

#[test]
fn ordered_sublist_after_heading_preserves_commonmark_html() {
    for flavor in [Flavor::CommonMark, Flavor::Gfm] {
        assert_commonmark_html_preserved(
            include_str!("fixtures/cases/list_item_ordered_list_after_heading_commonmark/input.md"),
            flavor,
        );
    }
}

#[test]
fn list_with_blockquote_preserves_commonmark_html() {
    for flavor in [Flavor::CommonMark, Flavor::Gfm] {
        assert_commonmark_html_preserved(
            include_str!("fixtures/cases/list_with_blockquote_tightness_commonmark/input.md"),
            flavor,
        );
    }
}

#[test]
fn list_with_fenced_code_preserves_commonmark_html() {
    for flavor in [Flavor::CommonMark, Flavor::Gfm] {
        assert_commonmark_html_preserved(
            include_str!("fixtures/cases/list_with_fenced_code_tightness_commonmark/input.md"),
            flavor,
        );
    }
}

#[test]
fn html_block_multiline_tag_closer_preserves_commonmark_html() {
    for flavor in [Flavor::CommonMark, Flavor::Gfm] {
        assert_commonmark_html_preserved(
            include_str!("fixtures/cases/html_block_multiline_tag_closer_commonmark/input.md"),
            flavor,
        );
    }
}

#[test]
fn html_block_on_list_marker_line_preserves_commonmark_html() {
    for flavor in [Flavor::CommonMark, Flavor::Gfm] {
        assert_commonmark_html_preserved(
            include_str!("fixtures/cases/html_block_on_list_marker_line_commonmark/input.md"),
            flavor,
        );
    }
}

#[test]
fn commonmark_fenced_code_preserves_payload_and_sibling_html() {
    for input in [
        include_str!("fixtures/cases/commonmark_alternating_fence_tab/input.md"),
        include_str!("fixtures/cases/commonmark_quoted_list_fence_straddling_tab/input.md"),
        include_str!("fixtures/cases/commonmark_unclosed_fence_before_quoted_sibling/input.md"),
    ] {
        assert_commonmark_html_preserved(input, Flavor::CommonMark);
    }
}

#[test]
fn commonmark_fence_payload_survives_tab_dedent_and_hashpipe_detection() {
    let fence = "```";
    for input in [
        format!(" {fence}text\n\t{fence}\ncode\n"),
        format!("{fence}{{python}}\n  #| echo: true\n{fence}\n"),
    ] {
        assert_commonmark_html_preserved(&input, Flavor::CommonMark);
        let config = Config {
            flavor: Flavor::CommonMark,
            extensions: Extensions::for_flavor(Flavor::CommonMark),
            formatter_extensions: FormatterExtensions::for_flavor(Flavor::CommonMark),
            ..Config::default()
        };
        let output = format(&input, Some(config.clone()), None);
        assert_eq!(format(&output, Some(config), None), output);
    }
}

#[test]
fn pandoc_fenced_code_preserves_reviewed_boundaries_and_payloads() {
    use panache_parser::{pandoc_ast::normalize_native, to_pandoc_ast_with_options};

    let config = Config::default();
    let options = config.parser_options();
    let fence = "```";
    for (input, payload) in [
        (format!("- - {fence}text\n  x\n    {fence}\n"), Some("x")),
        (
            format!("Term\n:    {fence}text\n    x\n    {fence}\n"),
            None,
        ),
        (
            format!("> [^n]:  {fence}text\n>   \tx\n>     {fence}\n\nSee note[^n].\n"),
            Some("x"),
        ),
        (
            format!("[^n]:\n\n     {fence}text\n     x\n     \n     {fence}\n\nSee note[^n].\n"),
            Some("x\\n"),
        ),
        (format!(" {fence}text\nx\n \n{fence}\n"), Some("x\\n")),
    ] {
        let output = format(&input, Some(config.clone()), None);
        for source in [&input, &output] {
            let tree = panache_parser::parser::Parser::new(source, &options).parse();
            assert_eq!(tree.text(), source.as_str());
            let native = normalize_native(&to_pandoc_ast_with_options(&tree, &options));
            if let Some(payload) = payload {
                assert!(
                    native.contains(&format!(
                        "CodeBlock ( \"\" , [ \"text\" ] , [ ] ) \"{payload}\""
                    )),
                    "{source:?}: {native}"
                );
            } else {
                assert!(!native.contains("CodeBlock"), "{source:?}: {native}");
                assert!(native.contains("Code ("), "{source:?}: {native}");
            }
        }
        assert_eq!(format(&output, Some(config.clone()), None), output);
    }
}

#[test]
fn pandoc_fenced_code_keeps_payload_indentation_in_lists_and_quotes() {
    for (input, expected) in [
        (
            "- ```text\n  \tpayload\n  ```\n\n> ```text\n> \tpayload\n> ```\n",
            "- ```text\n    payload\n  ```\n\n> ```text\n>   payload\n> ```\n",
        ),
        (
            "> - > 1.  ```text\n>   >    payload\n>   >    ```\n",
            "> - > 1. ```text\n>   >       payload\n>   >    ```\n",
        ),
    ] {
        let formatted = format(input, Some(Config::default()), None);
        assert_eq!(formatted, expected);
        assert_eq!(format(&formatted, Some(Config::default()), None), formatted);
    }
}

#[test]
fn myst_unclosed_fence_keeps_the_remainder_of_quote_padding_tabs() {
    let config = Config {
        flavor: Flavor::Myst,
        extensions: Extensions::for_flavor(Flavor::Myst),
        formatter_extensions: FormatterExtensions::for_flavor(Flavor::Myst),
        ..Config::default()
    };
    let input = "> ~~~{note}\n> ```text\n>\tpayload\n> ~~~\n";
    let output = format(input, Some(config.clone()), None);
    assert_eq!(output, "> ~~~{note}\n> ```text\n>   payload\n> ~~~\n");
    assert_eq!(format(&output, Some(config), None), output);
}

fn assert_commonmark_html_preserved(input: &str, flavor: Flavor) {
    let config = Config {
        flavor,
        extensions: Extensions::for_flavor(flavor),
        formatter_extensions: FormatterExtensions::for_flavor(flavor),
        ..Config::default()
    };
    let output = format(input, Some(config), None);
    assert_commonmark_html_eq(input, &output);
}

fn assert_commonmark_html_eq(input: &str, output: &str) {
    let Ok(cmark) = which::which("cmark") else {
        eprintln!("Skipping CommonMark reference check: cmark is not installed");
        return;
    };
    let render = |source: &str| {
        let html = assert_cmd::Command::new(&cmark)
            .arg("--unsafe")
            .arg("--nobreaks")
            .write_stdin(source)
            .assert()
            .success()
            .get_output()
            .stdout
            .clone();
        String::from_utf8(html).expect("cmark emits UTF-8 HTML")
    };
    similar_asserts::assert_eq!(render(input), render(output));
}

/// Macro to generate individual test functions for each golden case.
///
/// Usage: `golden_test_cases!(case1, case2, case3);`
///
/// This generates separate test functions named `golden_case1`, `golden_case2`, etc.
/// Each test runs independently, so failures don't stop other tests from running.
macro_rules! golden_test_cases {
    ($($case:ident),+ $(,)?) => {
        $(
            #[test]
            fn $case() {
                run_golden_case(stringify!($case));
            }
        )+
    };
}

// Generate test functions for each case directory.
// To add a new test case:
// 1. Create a new directory under tests/fixtures/cases/
// 2. Add the directory name to this list
golden_test_cases!(
    container_regression_list_fenced_hashpipe_commonmark,
    container_regression_quoted_empty_footnote_ordered_list,
    container_regression_quoted_empty_footnote_rule,
    container_regression_quoted_tab_padded_nested_list,
    container_regression_list_lazy_prose_after_indented_code,
    container_regression_list_lazy_rule_after_html,
    container_regression_quote_lazy_rule_after_pipe_table,
    container_regression_bare_list_marker_then_quote,
    container_regression_bare_list_marker_then_raw_html,
    container_regression_fenced_div_closer_after_nested_quote_html,
    container_regression_nested_quote_tab_padded_tex,
    container_regression_bare_list_marker_unclosed_div_indent,
    container_regression_quote_tab_padded_literal_pipe,
    container_regression_list_div_lazy_setext_after_pipe,
    pandoc_raw_html_in_list_div,
    pandoc_verbatim_in_list_div,
    pandoc_verbatim_after_nested_list_prose,
    pandoc_unmarked_quote_heading_after_reference,
    pandoc_unmarked_quote_verbatim_after_fence,
    pandoc_nested_list_tab_after_marked_blank,
    pandoc_quoted_list_blank_respects_source_tab_stop,
    pandoc_indented_quote_verbatim_after_fence,
    pandoc_tabbed_bullet_sibling_after_blank,
    pandoc_tabbed_ordered_sibling_after_blank,
    pandoc_quoted_tab_code,
    pandoc_indented_code_in_quoted_div,
    lazy_html_in_quote,
    joined_list_definition,
    indented_raw_html,
    indented_pre_tab,
    commonmark_empty_nested_list_at_eof,
    commonmark_fence_after_list_reference,
    html_comment_prose_before_multiline_fence,
    pandoc_bare_bullet_after_ordered_list,
    empty_fancy_list_item,
    pandoc_outdented_list_after_definition,
    pandoc_footnote_definition_before_rule,
    commonmark_quoted_list_reference_before_dashes,
    commonmark_quote_in_list_fence_tab_boundary,
    commonmark_unclosed_fence_tab_after_list_quote,
    commonmark_list_lazy_reference_destination,
    pandoc_list_setext_reference_heading,
    pandoc_quote_list_after_fence,
    pandoc_quote_verse_after_reference,
    commonmark_quote_fence_hashpipe_indent,
    commonmark_unclosed_list_fence_preserve_tabs,
    commonmark_indented_setext_underline_in_list,
    commonmark_inline_html_after_quoted_reference,
    pandoc_bare_nested_bullet_lazy_prose,
    pandoc_quotes_separated_in_definition,
    pandoc_setext_after_atx,
    pandoc_indented_pipe_after_list_html,
    commonmark_unclosed_fence_after_list_quote,
    commonmark_unclosed_fence_on_list_marker,
    commonmark_html_comment_after_list_tab,
    commonmark_list_item_reference_definition,
    commonmark_quoted_reference_definition,
    commonmark_reference_definitions_in_quoted_list,
    pandoc_footnote_lazy_setext,
    quoted_indented_code_at_eof,
    pandoc_quoted_indented_marker,
    definition_div_on_marker_line,
    list_rule_after_html,
    quoted_definition_with_blockquote,
    commonmark_setext_in_list_blockquote,
    commonmark_fence_in_quoted_nested_list,
    commonmark_tab_straddling_fence_in_list,
    commonmark_rule_after_quoted_list_prose,
    pandoc_empty_unclosed_div_in_list,
    jupyter_markdown,
    jupyter_bare_uri_footnote_boundary,
    jupyter_math_block_precedence,
    jupyter_math_unmatched_blocks,
    jupyter_math_environment_blank_line,
    jupyter_math_multiline_parentheses,
    jupyter_math_pipe_tables,
    jupyter_math_environment_continuations,
    jupyter_math_braced_dollars,
    jupyter_math_headings,
    jupyter_math_multiline_tables,
    jupyter_math_setext,
    jupyter_math_unmatched_dollars,
    jupyter_math_empty,
    jupyter_math_indented_environment,
    jupyter_math_unclosed_fence,
    jupyter_heading_whitespace,
    jupyter_math_consecutive,
    jupyter_math_adjacent_dollars,
    jupyter_math_setext_blank_before_header,
    html_raw_trailing_container_marker_commonmark,
    html_raw_multiline_child_attributes_commonmark,
    html_block_multiline_tag_closer_commonmark,
    html_raw_attributes_commonmark,
    html_raw_attributes_mdsvex,
    list_leading_block_multiline_code_preserve,
    list_leading_block_multiline_html_reflow,
    sentence_link_multiline_title,
    hugo_unterminated_toml_trailing_whitespace,
    html_inline_span_matching_nested_rejected,
    html_inline_span_matching_nested_rejected_names,
    html_inline_span_matching_code,
    html_inline_span_matching_comments,
    html_inline_span_matching_quoted_raw,
    html_inline_span_matching_quoted_native,
    html_inline_span_matching_processing_instruction,
    html_inline_span_matching_escapes,
    html_block_div_attr_name_unclosed_same_line,
    html_block_div_attr_name_unclosed_multiline,
    html_block_div_attr_name_unclosed_blank,
    html_block_div_attr_name_unclosed_list,
    html_block_div_attr_name_unclosed_blockquote,
    html_block_div_attr_name_unclosed_lazy,
    html_block_div_attr_name_unclosed_nested,
    html_block_div_attr_name_unclosed_unicode,
    html_inline_span_attr_name_invalid,
    html_inline_span_attr_name_entity,
    html_inline_span_attr_name_emphasis,
    html_inline_span_attr_name_multiline,
    html_inline_span_attr_name_list,
    html_inline_span_attr_name_blockquote,
    html_inline_span_attr_name_unicode,
    html_inline_span_attr_name_values,
    inline_execution,
    inline_execution_preserve,
    adjacent_simple_then_pipe_table_captions,
    alerts,
    alerts_disabled,
    vitepress_containers,
    vitepress_container_nesting,
    vitepress_container_boundaries,
    vitepress_alerts,
    vitepress_quoted_fences,
    vitepress_alternating_unclosed_fence,
    vitepress_container_regressions,
    vitepress_heading_regressions,
    vitepress_rules_after_references,
    vitepress_snippets,
    vitepress_toc,
    vitepress_container_body_safety,
    myst_directive,
    myst_directive_unknown,
    myst_directive_code_fences,
    myst_directive_html_closer,
    myst_directive_literal_indent,
    myst_directive_code_blank_lines,
    myst_directive_unclosed_code,
    myst_directive_outer_closer,
    myst_directive_markdown_indent,
    myst_directive_leading_rule,
    myst_toctree,
    myst_eval_rst,
    myst_eval_rst_list,
    myst_eval_rst_blockquote_list,
    myst_block_break,
    myst_code_block_body,
    backslash_space_hardbreak,
    blankline_concatenation,
    blockquote_depth_change,
    blockquote_html_block,
    blockquote_lazy_html_block_interrupt,
    blockquote_lazy_line_folds,
    blockquote_lazy_fence_payload,
    blockquote_in_fenced_div_idempotency_310,
    blockquote_lazy_fenced_div_closer,
    blockquote_list_blanks,
    blockquote_list_blockquote,
    blockquote_list_preserve,
    commonmark_quoted_list_continuation_markers,
    blockquote_list_item_atx_heading,
    blockquote_list_item_html_block,
    blockquote_multiline_table,
    blockquote_multiline_table_non_ascii,
    blockquote_multiline_table_spaced_border,
    blockquote_pipe_table,
    blockquote_pipe_table_caption,
    blockquote_lazy_pipe_table_after_blank,
    blockquote_pipe_table_surplus_cells,
    blockquote_simple_table,
    blockquote_simple_table_non_ascii,
    blockquotes,
    bracketed_spans,
    bookdown,
    bookdown_equation_label_first,
    issue_519_bookdown_nested_math_label_idempotency,
    issue_520_heading_blockquote,
    issue_520_leading_blank_yaml,
    bookdown_math_labels_host,
    gfm_bare_uri_trailing_delimiters,
    chunk_options_complex,
    issue_609_chunk_option_expressions_rmarkdown,
    issue_609_chunk_option_expressions_quarto,
    code_blocks_executable,
    code_blocks_raw,
    code_spans,
    commonmark_multiline_code_span,
    commonmark_multiline_code_span_preserve_quote,
    commonmark_literal_tabs_in_code_spans,
    pandoc_multiline_code_span_quote,
    code_spans_unmatched_backtick_run_commonmark,
    commonmark_code_fence_info_string_preserved,
    cr_blockquote_commonmark,
    cr_blockquote_pandoc,
    crlf_basic,
    crlf_code_spans_commonmark,
    crlf_hard_breaks_commonmark,
    crlf_code_blocks,
    crlf_definition_lists,
    crlf_display_math,
    crlf_fenced_divs,
    crlf_headerless_table,
    crlf_horizontal_rules,
    crlf_line_endings,
    crlf_mmd_leading_code_span,
    crlf_mmd_leading_literal_abbreviation,
    crlf_mmd_leading_reference_definition,
    crlf_pandoc_literal_fence_before_quoted_code,
    crlf_raw_blocks,
    crlf_yaml_metadata,
    east_asian_line_breaks,
    citations,
    citation_narrative_suffix_590,
    citation_colon_paragraph_reflow,
    citation_prefix_paren_escape_idempotency_278,
    definition_body_code_block_blank_line_idempotency,
    definition_body_simple_table,
    definition_body_pipe_table,
    definition_body_table_nested_containers,
    definition_list,
    definition_list_bare_marker_body,
    definition_list_heading_content,
    definition_list_in_blockquote,
    definition_list_leading_comment,
    definition_list_nested_second_term_indent,
    definition_list_nesting,
    definition_list_pandoc_loose_compact,
    definition_list_in_list_item,
    definition_list_in_list_item_four_space,
    definition_list_wrapping,
    definition_marker_ends_definition_body_block,
    definition_marker_promotes_definition_body_term,
    definition_marker_promotes_definition_body_term_blank_line,
    definition_marker_caption_probe_container_boundary,
    definition_marker_ends_list_item_block,
    definition_marker_tab_straddle,
    definition_term_requires_single_line_block,
    definition_two_blank_lines_detach_term,
    definition_colon_ratio_idempotency_134,
    display_math,
    display_math_blank_line_termination,
    display_math_content_on_fence_line,
    display_math_escaped_dollar,
    display_math_long_dollar_runs,
    display_math_trailing_text,
    double_backslash_math,
    emphasis,
    emphasis_complex,
    emphasis_nested_inlines,
    pandoc_emphasis_trailing_space,
    adjacent_nested_emphasis_markers,
    setext_heading_with_multiline_emphasis,
    emphasis_preserve,
    emphasis_preserve_ambiguous,
    equation_attributes,
    equation_attributes_disabled,
    equation_attributes_single_line,
    escaped_bracket_math_idempotency_213,
    escaped_bracket_math_in_link_238,
    escapes,
    exec_code_in_list,
    code_fence_attribute_with_escaped_quote,
    attribute_escaped_quotes_pandoc,
    fenced_code,
    fenced_code_indented_fence,
    fenced_code_quarto,
    fenced_code_unclosed_commonmark,
    fenced_divs,
    issue_584_fenced_div_trailing_attributes,
    fenced_div_attribute_spacing,
    fenced_div_indented_close_top_level,
    fenced_div_list_idempotency_setup,
    fenced_div_close_grid_table,
    fenced_div_trim_blank_lines,
    fenced_div_nested_open_fences,
    fenced_div_metadata_separator,
    fenced_div_missing_blank_line_340,
    bracketed_span_footnote_reflow_291,
    footnote_body_simple_table,
    footnote_bare_marker_body_heading,
    footnote_bare_marker_body_table,
    footnote_marker_line_blocks,
    simple_table_in_footnote_stops_at_note_marker,
    simple_table_in_list_item_stops_at_sibling_marker,
    simple_table_in_nested_item_stops_at_band_marker,
    nested_list_band_marker_terminates_item,
    blockquote_nested_list_keeps_indent,
    quoted_band_marker_sibling_list,
    quoted_item_nested_quote,
    simple_table_closer_kept_before_sibling_marker,
    pipe_table_in_footnote_stops_at_note_marker,
    pipe_table_in_list_item_stops_at_sibling_marker,
    pipe_table_after_bullet_list,
    simple_table_marker_header_after_ordered_list,
    simple_table_three_dash_border_after_bullet_list,
    multiline_table_three_dash_border_after_bullet_list,
    list_item_wrap_example_marker_at_line_start,
    list_item_wrap_example_marker_disabled,
    lists_example_delimiters,
    pipe_table_marker_line_in_blockquote,
    simple_table_in_div_stops_at_closer,
    simple_table_closer_before_div_closer,
    simple_table_cell_whitespace_collapse,
    pipe_table_cell_whitespace_collapse,
    issue_538_nested_table_whitespace,
    table_whitespace_preserves_widths_538,
    issue_599_pipe_table_excess_padding,
    caption_fence_continuation_before_table,
    table_caption_in_footnote_stops_at_note_marker,
    multiline_table_in_div_stops_at_closer,
    multiline_table_indented_caption_unindented,
    footnote_continuation_idempotency,
    footnote_continuation_idempotency_reflow,
    footnote_numeric_continuation_idempotency_134,
    footnote_tex_block_boundary_idempotency_134,
    footnote_def_paragraph,
    footnote_definition_list,
    footnote_definition_in_list_item,
    footnote_defs_consecutive_no_blanks,
    footnote_reference_ends_lazy_definition,
    four_space_rule_bullet,
    four_space_rule_continuation,
    four_space_rule_ordered,
    four_space_rule_wide_marker,
    four_space_rule_wrapping,
    atx_interrupts_lazy_blockquote_no_blank_before_header,
    atx_interrupts_reduced_marker_lazy_blockquote_no_blank_before_header,
    atx_interrupts_paragraph_commonmark,
    atx_interrupts_paragraph_no_blank_before_header,
    list_gobble_chain_lazy_continuation,
    list_interrupts_paragraph_commonmark,
    blockquote_after_list_commonmark,
    blockquote_after_list_item_commonmark,
    list_with_blockquote_tightness_commonmark,
    list_with_fenced_code_tightness_commonmark,
    list_item_empty_marker_paragraph_commonmark,
    list_item_ordered_paragraph_continuation_commonmark,
    list_item_ordered_list_after_heading_commonmark,
    list_item_lazy_checkbox_paragraph_gfm,
    list_item_lazy_unicode_whitespace_commonmark,
    list_item_blockquote_inner_list_siblings,
    list_item_html_block_reindent_commonmark,
    html_block_on_list_marker_line_commonmark,
    html_block_dedented_paragraph_commonmark,
    list_item_blockquote_nested_list_issue_292,
    list_item_lazy_blockquote_marker,
    quoted_item_lazy_blockquote_marker,
    list_item_html_comment_trailing_split,
    list_item_html_div_multiline_open,
    list_item_html_div_multiline_para,
    list_item_html_div_same_line,
    list_item_html_div_unclosed,
    list_item_html_pre_multiline,
    list_item_html_section_multiline,
    list_item_leading_block_blank_separator,
    list_item_leading_code_block,
    list_item_leading_fenced_div,
    list_item_nested_div_close,
    list_item_simple_table_caption,
    list_item_pipe_table_literal_caption,
    list_item_simple_table_non_ascii_caption,
    list_item_table_first_bullet,
    list_item_table_first_pipeless,
    list_item_table_under_bare_marker,
    list_item_table_first_caption_bullet,
    list_item_table_first_grid,
    table_ordered_marker_first_line_caption,
    table_ordered_marker_first_line_caption_exact,
    table_pipe_short_row_padded,
    table_pipe_surplus_cells_verbatim,
    table_pipe_surplus_in_list_item,
    list_mixed_bullets_commonmark,
    headings,
    issue_553_heading_whitespace,
    issue_553_heading_whitespace_gfm,
    heading_attributes_commonmark,
    heading_closing_run,
    heading_in_list_item,
    issue_602_heading_blockquote,
    issue_602_heading_blockquote_commonmark,
    issue_602_heading_blockquote_comment,
    issue_602_heading_paragraphs,
    heading_trailing_backslash,
    hard_break_backslash_gfm,
    hard_break_backslash_whitespace,
    hard_break_backslash_whitespace_preserve,
    setext_headings,
    setext_after_indented_prose,
    atx_inline_attributes_pandoc,
    atx_heading_multiline_code,
    atx_heading_multiline_title,
    indented_code_after_html_div,
    setext_after_setext_pandoc,
    setext_heading_in_list_item,
    setext_multiline_commonmark,
    indented_code_after_atx_heading_commonmark,
    setext_text_thematic_break_commonmark,
    thematic_break_interrupts_paragraph_commonmark,
    blockquote_list_no_marker_closes_commonmark,
    empty_list_marker_blank_then_content_commonmark,
    empty_list_marker_blank_then_block_commonmark,
    list_dedented_sublist_marker_commonmark,
    empty_list_marker_block_then_dedent_commonmark,
    empty_list_marker_block_then_indented_code_commonmark,
    empty_list_marker_empty_blockquote_commonmark,
    hr_as_list_item_content,
    hr_closes_list_commonmark,
    headerless_table,
    headerless_table_no_closer,
    horizontal_rule_div_fence,
    horizontal_rule_in_list_item,
    horizontal_rules,
    horizontal_rules_compact,
    html_block,
    html_block_div_fenced_div_body,
    html_block_commonmark_type6_type7,
    html_block_raw_comment,
    html_block_raw_pre,
    html_block_standalone_tags,
    html_block_matched_pair_inter_tag_text,
    html_block_blockquote_standalone_tags,
    html_block_void_strict_block_tags,
    html_block_open_trailing,
    html_block_blockquote_open_trailing,
    html_block_comment_after_bare_item,
    html_block_comment_before_lazy_quoted_definition,
    html_block_comment_before_multiline_blocks,
    html_block_comment_before_fenced_code,
    html_block_before_sibling_fenced_div,
    html_block_comment_in_list_blockquote,
    html_block_consecutive_comments_in_quoted_list,
    html_block_comment_trailing_softbreak,
    html_block_comment_trailing_split,
    html_block_details_blockquote_child,
    html_block_div_attr_entities,
    html_block_div_blockquote_idempotent,
    html_block_div_blockquote_messy_idempotent,
    html_block_div_blockquote_multiline_open_idempotent,
    html_block_div_blockquote_multiline_open_trailing_idempotent,
    html_block_div_blockquote_multiline_same_line_close,
    html_block_div_blockquote_multiline_trailing_close_text,
    html_block_div_idempotent,
    html_block_div_inter_tag_text,
    html_block_div_inter_tag_no_space,
    html_block_comment_trailing_softbreak_fenced_div,
    html_block_comment_trailing_softbreak_blockquote,
    html_block_comment_definition_body_trailing_softbreak,
    html_block_div_definition_body,
    html_block_div_definition_body_multiline,
    html_block_div_definition_body_later_line,
    html_block_div_definition_body_later_line_blockquote,
    html_block_div_definition_body_later_line_unclosed,
    html_block_div_footnote_body,
    html_block_div_multiline_open_trailing_idempotent,
    html_block_div_multiline_same_line_close,
    html_block_div_multiline_trailing_close_text,
    html_block_div_nested_idempotent,
    html_block_div_nested_same_line,
    html_block_div_same_line_trailing,
    html_block_div_trailing_close,
    html_block_div_attr_name_invalid,
    html_block_div_attr_name_quoted_gt_double,
    html_block_div_attr_name_quoted_gt_single,
    html_block_div_attr_name_quoted_gt_multiline,
    html_block_div_attr_name_quoted_gt_blockquote,
    html_block_div_attr_name_quoted_gt_list,
    html_block_div_attr_name_quoted_gt_close,
    html_block_div_attr_name_quoted_gt_matched,
    html_block_div_attr_name_quoted_gt_native,
    html_block_div_attr_name_self_closing,
    html_block_div_attr_name_self_closing_trailing,
    html_block_div_attr_name_self_closing_multiline,
    html_block_div_attr_name_self_closing_blockquote,
    html_block_div_attr_name_self_closing_list,
    html_block_div_attr_name_self_closing_close,
    html_block_div_attr_name_multiline,
    html_block_div_attr_name_nested,
    html_block_div_attr_name_blockquote,
    html_block_div_attr_name_quoted_list,
    html_block_div_attr_name_list,
    html_block_div_attr_name_trailing,
    html_block_div_attr_name_ascii,
    html_block_div_attr_name_valid,
    html_block_div_attr_name_unicode,
    html_block_div_slash_unclosed,
    html_block_div_slash_matched,
    html_block_div_slash_nested,
    html_block_div_slash_blockquote,
    html_block_div_slash_list,
    html_block_div_slash_multiline,
    html_block_div_slash_spaced,
    html_block_div_unclosed,
    list_item_html_div_same_line_trailing,
    html_block_paragraph_demote,
    html_block_paragraph_then_style,
    html_block_pre_close_tag_inline_commonmark,
    html_block_strict_block_inner_lift,
    html_block_strict_block_lift_shapes,
    html_block_strict_block_multiline_open,
    html_block_section_blockquote_multiline_open_idempotent,
    html_block_strict_blockquote_idempotent,
    html_block_strict_blockquote_messy_idempotent,
    html_block_video_matched_pair,
    html_inline_span_idempotent,
    html_inline_span_container_prefixes,
    ignore_directives,
    ignore_directives_inline_heading,
    ignore_directives_start_in_code,
    images,
    implicit_figure_in_containers,
    indented_code,
    inline_code,
    inline_code_attribute_normalization,
    inline_link_dest_strict_commonmark,
    inline_link_title_with_double_quotes,
    implicit_reference_label_with_punctuation,
    commonmark_caret_reference,
    link_destination_structure,
    inline_footnotes,
    inline_footnote_crossref_spacing_430,
    inline_math,
    inline_math_interior_newline_reflow,
    math_align_experimental,
    math_binary_relation_lhs_experimental,
    math_blockquote_experimental,
    math_lone_dollar_in_containers,
    math_verbatim_command_payload,
    math_delimited_body_trailing_break_experimental,
    math_embedded_environment_experimental,
    issue_516_math_control_space_idempotency,
    issue_518_grid_table_continuation_math_idempotency,
    math_inline_stays_flat_experimental,
    math_list_indent,
    math_linebreak_binary_chain_experimental,
    math_linebreak_experimental,
    math_linebreak_indent_budget_experimental,
    math_linebreak_nested_experimental,
    math_line_width,
    sentence_wrap_width,
    semantic_wrap_width,
    math_operator_spacing_experimental,
    math_environment_leading_sign,
    math_postfix_left_limit_sign,
    math_array_environment_argument,
    math_signed_tex_dimensions,
    math_scripts_experimental,
    math_relation_chain_long_lhs_experimental,
    math_relation_chain_hardbreak_experimental,
    math_malformed_delimiter_experimental,
    math_reflow_default,
    issue_632_inline_math_delimiter,
    math_punctuation_reflow,
    grid_table,
    grid_table_column_span,
    blockquote_grid_table_colspan,
    list_item_grid_table_colspan,
    grid_table_nordics,
    grid_table_reflow,
    grid_table_conversion_safety,
    grid_table_planets,
    grid_table_rowspan_aligned,
    grid_table_rowspan_colspan_2d,
    grid_table_rowspan_partial_separator,
    blockquote_grid_table_rowspan,
    list_item_grid_table_rowspan,
    blockquote_list_item_grid_table_rowspan,
    latex_environment,
    lazy_continuation_deep,
    leading_blanklines,
    line_block_continuation_line,
    line_block_indented_marker_continues,
    line_block_tab_continuation,
    line_block_on_list_marker_line,
    line_block_in_blockquote,
    line_blocks,
    line_block_after_html_in_list,
    line_block_in_list_fenced_div,
    bare_line_block_before_list_sibling,
    bare_line_block_before_rule_in_quote,
    bare_line_block_before_heading_in_list_div,
    raw_tex_after_grafted_line_block,
    pandoc_nested_empty_markers,
    vitepress_straddling_fence_prefix,
    vitepress_fence_in_quoted_list,
    pandoc_nested_quote_tab_code,
    pandoc_quoted_ordered_item_pipe_table,
    pandoc_quote_tab_with_space,
    pandoc_html_in_quoted_list_fenced_div,
    pandoc_html_in_inline_nested_list,
    gfm_thematic_break_after_footnote_text,
    gfm_list_footnote_body_indent,
    gfm_unclosed_alert_fence_literal_quote,
    commonmark_quoted_list_marked_blanks,
    commonmark_quote_tab_before_heading,
    pandoc_nested_lazy_verbatim,
    pandoc_list_item_div_nested_list,
    pandoc_list_item_div_ordinary_html,
    pandoc_list_item_div_unclosed_html,
    pandoc_footnote_line_block,
    pandoc_quoted_reference_title,
    pandoc_raw_tex_quote_tab,
    pandoc_list_setext_lazy_continuation,
    pandoc_quote_heading_lazy_list,
    pandoc_tabbed_list_setext,
    pandoc_setext_after_rule,
    commonmark_incomplete_reference_before_fence,
    commonmark_lazy_prose_after_quoted_reference,
    commonmark_indented_nonbreaking_space,
    commonmark_nested_list_html,
    commonmark_leading_list_item_rule,
    quoted_tex_inline_closer_before_div_fence,
    html_div_after_grafted_line_block,
    html_div_after_grafted_line_block_with_blank,
    definition_term_bare_pipe,
    bare_verse_before_indented_code,
    bare_verse_before_list_fence,
    bare_verse_before_list_div_rule,
    quoted_list_verse_before_html_div,
    raw_tex_ignores_apparent_closers,
    quoted_tex_with_partial_quote_prefix,
    setext_after_raw_tex_in_quoted_list,
    list_alpha_nested_idempotency_143,
    list_deep_roman_idempotency_137,
    list_nested_roman_idempotency_136,
    list_nested_same_line_marker,
    list_orphan_indent4_marker_after_blank_becomes_codeblock,
    list_restricted_marker_outdent,
    line_ending_crlf,
    line_ending_lf,
    link_inside_link_text_commonmark,
    reference_image_inside_link_gfm,
    links,
    lists_bullet,
    lists_code,
    lists_example,
    lists_example_reset,
    lists_example_reset_3_10,
    lists_fancy,
    lists_indented_code,
    lists_nested,
    lists_ordered,
    lists_task,
    lists_task_nested,
    lists_task_no_content,
    lists_wrapping_nested,
    lists_wrapping_simple,
    issue_557_headerless_table_before_paragraph,
    multiline_table_basic,
    multiline_table_blank_after_opener_idempotent,
    multiline_table_column_spacing,
    multiline_table_code_tabs,
    multiline_table_collapsed_code_preserve,
    multiline_table_dash_run_in_first_row,
    multiline_table_tabs,
    multiline_table_no_blank_rows,
    multiline_table_caption,
    multiline_table_caption_after,
    table_caption_after_multiple_blank_lines,
    multiline_table_headerless,
    multiline_table_headerless_single_column,
    multiline_table_single_column_header,
    multiline_table_inline_formatting,
    multiline_table_hard_break,
    multiline_table_reference_commonmark,
    multiline_table_reflow,
    multiline_table_reflow_stability,
    multiline_table_single_col_code_fence_438,
    multiline_table_two_dash_borders,
    mmd_title_block,
    mmd_link_attributes,
    mmd_link_attributes_disabled,
    nested_headings_in_containers,
    multiline_table_single_row,
    mmd_header_identifiers,
    overindented_fence_stays_paragraph_text,
    pandoc_title_block,
    paragraph_continuation,
    paragraph_plain_mixed,
    paragraph_wrapping,
    paragraphs,
    nested_pipe_table_indent,
    pipe_table,
    pipe_table_literal_pipes,
    pipe_table_disabled_code_attributes,
    pipe_table_unicode,
    pipe_table_without_body_rows,
    plain_continuation_edge_cases,
    python_markdown_admonitions,
    quarto_chunk_after_list_item_idempotency_471,
    quarto_code_blocks,
    quarto_executable_class_attrs,
    quarto_hashpipe,
    quarto_shortcodes,
    quarto_include_lines,
    quarto_shortcode_destinations,
    quiz_options_after_chunk_idempotency_471,
    quoted_para_in_list_item_stops_at_html_closer,
    raw_blocks,
    raw_tex_commands,
    raw_tex_in_blockquote,
    reference_definition_attached_title_commonmark,
    commonmark_definition_followed_by_ordered_marker,
    commonmark_definition_followed_by_underline,
    commonmark_definition_followed_by_indented_heading,
    reflow_list_continuation_example_marker,
    reflow_wrap_block_markers,
    reflow_wrap_pause_like_text,
    reference_footnotes,
    reference_images,
    reference_links,
    unresolved_reference_intraword_underscore_pandoc,
    unresolved_reference_container_prefixes,
    unresolved_spaced_reference_links,
    rmarkdown_math,
    simple_table,
    simple_table_alignment_widened_column,
    simple_table_header_closer,
    simple_table_headerless_single_column,
    simple_table_wide_cell,
    standardize_bullets,
    svelte_block,
    svelte_template,
    sentence_wrap_basic,
    issue_549_punctuation_spacing,
    sentence_wrap_abbreviations,
    sentence_wrap_presentation_pause,
    sentence_wrap_et_al,
    sentence_wrap_contextual_abbrev,
    sentence_wrap_lang_metadata,
    sentence_wrap_list_blockquote,
    sentence_wrap_lazy_continuation,
    sentence_wrap_links_figures,
    sentence_wrap_lists,
    sentence_wrap_block_markers_commonmark,
    sentence_wrap_ellipsis,
    sentence_wrap_inline_code_sentence_end,
    sentence_wrap_quote_multisentence,
    sentence_wrap_inline_code_question,
    sentence_wrap_table_caption,
    sentence_wrap_trailing_citations_505,
    sentence_wrap_trailing_footnotes_536,
    sentence_wrap_lang_cs,
    sentence_wrap_lang_de,
    sentence_wrap_no_break_flat,
    sentence_wrap_no_break_per_lang,
    sentence_wrap_config_lang_fallback,
    semantic_wrap_moser,
    semantic_wrap_preserve_clause_breaks,
    semantic_wrap_abbreviations,
    semantic_wrap_presentation_pause,
    semantic_wrap_literal_setext_commonmark,
    semantic_wrap_commonmark_literal_block_markers,
    semantic_wrap_commonmark_multiline_setext,
    semantic_wrap_pandoc_indented_underline,
    semantic_wrap_pandoc_setext_after_bare_item,
    semantic_wrap_underindented_fancy_markers,
    table_with_caption,
    table_caption_duplicate,
    tables_sequential,
    tab_handling,
    tab_preserve,
    trailing_blanklines,
    umlauts,
    unicode,
    issue_171_gfm_inline_links,
    issue_231_gfm_tilde_idempotency,
    issue_501_gfm_gitlab_quick_action,
    issue_172_hashpipe_inline_list_idempotency,
    issue_179_hashpipe_one_space_list_idempotency,
    issue_hashpipe_nested_list_indent,
    issue_176_display_math_colon_idempotency,
    issue_381_display_math_marker_trailing_space,
    issue_383_backslash_display_math_marker_trailing_space,
    issue_449_display_math_in_pipe_table_cell,
    issue_487_math_definition_colon_experimental,
    issue_510_math_mixed_environment_idempotency,
    issue_511_math_multiple_environments_idempotency,
    issue_521_math_control_space_after_line_break,
    issue_522_math_control_space_before_display_break,
    issue_187_list_plus_wrap_idempotency,
    issue_181_hashpipe_fig_subcap_idempotency,
    issue_189_hashpipe_figcap_idempotency,
    issue_hashpipe_folded_figcap_wrap,
    issue_hashpipe_folded_scalar_no_blank,
    yaml_folded_description_reflow,
    issue_366_rmd_vignette_preamble,
    issue_189_table_caption_heading_idempotency,
    issue_190_hashpipe_blank_line_losslessness,
    issue_192_chunk_options_idempotency,
    issue_186_list_blockquote_lazy_idempotency,
    issue_177_list_blockquote_idempotency,
    issue_247_nested_list_same_line_marker_idempotency,
    issue_246_nested_list_idempotency,
    issue_185_hashpipe_double_space_idempotency,
    issue_193_cluster_a_fancy_markers_idempotency,
    issue_193_cluster_b_inline_footnote_citation_spacing,
    issue_194_idempotency_lsj_tbl_cap,
    issue_195_blockquote_wrapping_idempotency,
    issue_198_blockquote_chunk_header_idempotency,
    issue_198_cookbook_chunk_hooks_idempotency,
    issue_197_gfm_non_idempotent_bare_uri_escape,
    issue_200_adjacent_pipe_table_captions,
    issue_201_hashpipe_literal_blank_line_idempotency,
    issue_202_adjacent_mixed_table_captions,
    issue_203_quarto_layout_tables_idempotency,
    issue_212_license_nested_list_idempotency,
    issue_214_escaped_display_math_in_strong_idempotency,
    issue_214_mixed_marker_nested_ordered_idempotency,
    issue_225_chunk_option_nested_quotes_idempotency,
    issue_235_gfm_bare_uri_in_link_text_idempotency,
    issue_248_tilde_fence_paragraph_idempotency,
    tilde_fence_info_with_backticks,
    issue_248_blockquote_subscript_marker_idempotency,
    issue_258_gfm_autolink,
    issue_277_list_bullet_outdent_after_blank_idempotency,
    issue_279_list_item_html_block_trailing_idempotency,
    issue_280_hashpipe_yaml_tag_and_dotted_key_idempotency,
    issue_286_fenced_div_collapse_blanks,
    issue_332_space_after_inline_code_in_strong,
    issue_344_table_indent_zero,
    issue_398_headerless_multiline_dash_closer,
    issue_467_attribute_unnumbered_shorthand,
    issue_479_fenced_div_after_wrapped_list_item,
    issue_482_chunk_after_wrapped_list_item,
    issue_484_fenced_div_after_wrapped_list_item,
    issue_496_preserve_trims_trailing_whitespace,
    issue_497_definition_body_chunk_blank_line,
    issue_498_definition_body_indented_code,
    issue_551_nested_list_div_closer,
    issue_626_code_block_paragraph_blank_line,
    writer_autolinks,
    writer_blockquote_not,
    writer_definition_lists_multiblock,
    writer_headers,
    writer_html_blocks,
    writer_paragraphs,
    writer_indented_code_escapes,
    wikilinks_after_pipe,
    wikilinks_before_pipe,
    wikilinks_image,
    wikilinks_in_paragraph,
    wrapped_multiline_code_span_stays_lazy,
    yaml_metadata,
    yaml_metadata_dots_closer,
    yaml_empty_metadata_before_rule,
    yaml_metadata_normalization,
    yaml_metadata_opening_blank_not_metadata,
    yaml_sequence_block_scalar_indent,
    hugo_quoted_heading_shortcode,
    hugo_adjacent_quoted_shortcodes,
    hugo_multiline_shortcode_destinations,
    hugo_quoted_list_shortcode_whitespace,
    hugo_leading_shortcode_continuation_preserve,
    hugo_task_heading_shortcode,
    hugo_task_prose_preserve,
    hugo_leading_definition_shortcode,
    link_text_breaks_sentence,
    link_text_breaks_semantic,
    hugo,
    hugo_definition_html_comments,
    hugo_definition_html_shortcode,
    hugo_definition_table,
    hugo_definition_shortcode,
    hugo_definition_marker_multiline,
    hugo_definition_continuation_multiline,
    hugo_paired_setext_body,
    hugo_link_labels,
    hugo_setext_multiline,
    hugo_incomplete_heading,
    hugo_incomplete_heading_nested,
    hugo_inline_reflow,
    hugo_inline_sentence,
    hugo_preserve,
    hugo_strikeout_multiline,
    hugo_strikeout_shortcode_delimiters,
    hugo_bare_uri_shortcodes,
    hugo_heading_spacing,
    hugo_initial_inline_shortcode,
    smart_punctuation_unicode,
    smart_punctuation_explicit_heading_references,
    smart_punctuation_commonmark,
    smart_punctuation_commonmark_preserve,
    smart_punctuation_bookdown,
    smart_punctuation_ascii,
    smart_punctuation_definition_term,
    smart_punctuation_gfm,
    smart_punctuation_line_block,
    smart_punctuation_preserve,
    container_footnote_comment,
    container_footnote_rule_prose,
    container_quote_tab_fence,
    container_list_tab_fence,
    container_footnote_list,
    container_shallower_quote,
    container_footnote_fence,
    container_empty_item_tab,
    container_quoted_div,
    container_definition_colons,
    container_quoted_rule,
    container_div_reference,
    container_div_html_blank,
    container_div_comment,
    container_table_pipe,
    container_definition_table,
    container_lazy_quote_tab_fence,
    container_myst_list_closer,
    container_gfm_table_bullet,
    container_list_lazy_metadata,
    container_gfm_tabbed_math,
    container_gfm_quote_footnote_boundary,
    container_gfm_dedented_footnote,
    container_list_lazy_fence,
    container_quoted_footnote_setext,
    container_gfm_unclosed_footnote_code,
    container_quoted_comment_before_rule,
    container_footnote_raw_div_indent,
    container_gfm_malformed_fenced_math,
    container_gfm_unclosed_fenced_math,
    container_list_captioned_simple_table,
    container_quoted_nested_list_separator,
    container_quoted_empty_list_before_code,
    container_quoted_nested_list_tab_html,
    container_quoted_lazy_reference_title,
    container_definition_lazy_fence,
    pandoc_simple_table_with_bare_ordered_header,
    pandoc_task_item_with_indented_inline_code,
    pandoc_list_with_lazy_pipe_table_rows,
    pandoc_bare_list_with_html_then_div,
    pandoc_definition_before_ordered_setext,
    pandoc_definition_before_outdented_fence,
    pandoc_definition_with_raw_pre,
    hugo_definition_before_empty_ordered_item,
    hugo_definition_with_outdented_html_closer,
    container_list_lazy_div,
    container_bare_list_lazy_pipe_table,
    container_quote_bare_list_lazy_indent,
    container_quote_rule_lazy_list,
    container_footnote_rule_lazy_list,
    gfm_pipe_table_after_bare_item,
    pandoc_quoted_fence_after_bare_item,
    pandoc_list_div_lazy_html,
    pandoc_quoted_list_caption_boundary,
    pandoc_pipe_caption_after_indented_code,
    pandoc_pipe_caption_after_literal_colon_paragraph,
    quoted_tab_simple_table_header,
    nested_pipe_caption_before_reference,
    tab_list_code_before_rule,
    quoted_tab_list_pipe_header,
    quoted_tab_footnote_reference,
    nested_quotes_list_lazy_heading,
    quoted_list_code_lazy_heading,
    quoted_footnote_reference_lazy_heading,
    list_raw_tex_blank_boundary,
    definition_comment_then_setext,
    commonmark_reference_then_indented_prose,
    commonmark_quoted_tab_loose_list,
    gfm_quoted_tab_pipe_table,
    pandoc_preserve_lazy_setext_underline,
    vitepress_quoted_tab_list_container,
    pandoc_inline_tex_then_bare_pipe,
    vitepress_quoted_tab_list_fence_continuation,
    commonmark_quoted_reference_before_rule,
    commonmark_quoted_tab_indented_code_boundary,
    commonmark_nested_quote_space_then_tab_fence,
    vitepress_task_item_container,
    pandoc_quoted_setext_after_atx,
    pandoc_quoted_list_open_html_before_blank,
    pandoc_ordered_list_marker_metadata,
    pandoc_lazy_verse_after_list_rule,
    pandoc_list_pipe_table_bracket_header,
    commonmark_quoted_tab_reference_definition,
    commonmark_unclosed_list_fence_payload_tab,
    commonmark_quoted_lazy_reference_destination,
    commonmark_tab_padded_quote_reference,
    pandoc_list_html_with_inner_quote,
    pandoc_tabbed_list_html_before_definition_marker,
    pandoc_lazy_div_after_quoted_bare_item,
    pandoc_lazy_indented_nested_quote_setext,
    vitepress_quoted_lazy_setext_is_prose,
    crlf_vitepress_unclosed_fence_before_bullet,
    commonmark_quoted_reference_then_indented_prose,
    commonmark_unfinished_list_fence_preserve_payload_tab,
    commonmark_quoted_tab_setext_hard_break,
    pandoc_quoted_div_closer_preserve,
    pandoc_footnote_marker_yaml,
    pandoc_lazy_fence_after_doubly_quoted_list,
    pandoc_lazy_unclosed_backticks_in_quote,
    gfm_empty_footnote_stops_at_quoted_prose,
    pandoc_empty_quoted_footnote_lazy_verse,
    gfm_indented_pipe_separator_with_dashes,
    pandoc_list_grid_table_lazy_border,
    pandoc_quoted_list_pipe_table_lazy_row,
    pandoc_list_simple_table_after_html,
    pandoc_list_definition_after_lazy_marked_blank,
    pandoc_literal_div_closer_after_list_quote_heading,
    pandoc_bracketed_list_prose_partial_underline,
    pandoc_reference_before_space_tab_underline,
    pandoc_list_quote_rule_after_empty_footnote,
    pandoc_footnote_reference_title_indent,
    pandoc_list_heading_after_dashed_rule,
    commonmark_list_fence_closer_after_tab,
    commonmark_bare_list_tabbed_prose,
    commonmark_quoted_multiline_reference_title,
    commonmark_nested_list_quote_after_tab,
    pandoc_nested_tab_after_heading,
    pandoc_nested_bare_item_lazy_prose,
    pandoc_definition_nested_lazy_pipe_table,
    quarto_chunk_list_hashpipe_body,
    quarto_chunk_list_malformed_hashpipe,
    quarto_quoted_list_chunk_indentation,
    commonmark_code_after_tabbed_list_marker,
    commonmark_list_code_payload_tab,
    gfm_setext_after_math_with_content_on_opener,
    vitepress_list_rule_after_table,
    mdsvex_control_block_in_list,
    pandoc_indented_div_after_bare_item_is_prose,
    pandoc_quoted_div_list_markers_in_prose,
    pandoc_indented_prose_after_quoted_tex,
    pandoc_footnote_adjacent_lazy_fence,
    pandoc_literal_fence_before_tab_code,
    pandoc_literal_div_marker_before_text,
    pandoc_literal_div_marker_before_comment,
    pandoc_definition_div_after_html,
    pandoc_footnote_lazy_fence_and_table,
    pandoc_footnote_lazy_colon_prose,
    pandoc_footnote_literal_div_marker,
    pandoc_footnote_literal_marker_before_code,
    pandoc_footnote_literal_marker_before_html,
    quarto_footnote_lazy_chunk,
    pandoc_footnote_code_after_comment,
    pandoc_footnote_comment_after_heading,
    pandoc_footnote_tex_before_rule,
    pandoc_list_div_setext_after_verse,
    pandoc_list_div_table_after_verse,
    pandoc_bare_item_two_html_divs,
    hugo_rule_after_shortcode_in_quote,
    mdsvex_rule_after_control_in_quote,
    pandoc_empty_footnote_marker_trivia,
    pandoc_footnote_lazy_tex_environment,
    commonmark_quoted_list_fence_payload_tab,
    commonmark_alternating_fence_tab,
    commonmark_quoted_list_fence_straddling_tab,
    commonmark_unclosed_fence_before_quoted_sibling,
    pandoc_quoted_definition_fence_tab,
    pandoc_footnote_lazy_pre_payload,
    pandoc_quoted_list_indented_setext_is_prose,
    pandoc_quote_tabbed_setext_is_prose,
    pandoc_list_div_multiline_reference,
    pandoc_list_div_indented_literal_fence,
    pandoc_footnote_partially_indented_inline_code,
    pandoc_list_div_indented_code_then_prose,
    commonmark_bare_item_space_then_tab,
    pandoc_quoted_list_indented_inline_comment,
    pandoc_quoted_footnote_before_rule,
    commonmark_list_setext_hard_break,
    pandoc_quoted_verse_before_lazy_list,
    pandoc_quoted_tex_before_lazy_list,
    pandoc_quoted_div_lazy_list_siblings,
    pandoc_lazy_heading_after_list_div,
    pandoc_list_div_preserve_prose,
    pandoc_list_outdented_html_div,
    vitepress_tabbed_list_setext,
    pandoc_tight_sublist_after_empty_item,
    pandoc_setext_bare_ordered_marker_in_list,
    pandoc_ordered_marker_setext,
    pandoc_colon_run_reflow_in_ordered_item,
    commonmark_quoted_code_payload_tab,
    pandoc_quoted_tabbed_nested_list_siblings,
    pandoc_div_after_bare_item,
    pandoc_list_table_after_bare_item,
    pandoc_lazy_pipe_table_in_list_div,
    pandoc_list_html_payload_after_marker_move,
    pandoc_tex_command_in_quoted_nested_list,
    commonmark_html_after_tabbed_nested_quotes,
    gfm_display_math_in_containers,
    gfm_setext_after_display_math,
    pandoc_list_div_lazy_quote,
    pandoc_footnote_quoted_definition_list,
    pandoc_bare_item_unclosed_html,
    quoted_rule_then_lazy_heading,
    quoted_fence_then_lazy_heading,
    list_fence_then_lazy_heading,
    setext_quote_marker_after_heading,
    definition_html_then_lazy_rule,
    quoted_lazy_tabbed_list_sibling,
    empty_list_marker_extra_padding,
    quoted_empty_item_then_lazy_heading,
    quoted_lazy_indented_reference,
    nested_list_tabbed_atx_prose,
    nested_list_tabbed_rule_prose,
    quoted_multiline_destination_lazy_title,
    quoted_list_raw_html_payload_tab,
    list_separator_after_unclosed_fence,
    quoted_list_python_tab_padding,
    list_reference_lazy_title_close,
    bare_list_reference_indent,
    quoted_multiline_setext_hard_break,
    quoted_literal_indented_reference,
    list_lazy_rule_after_setext,
    quoted_list_lazy_atx_after_heading,
    nested_quote_lazy_prose_after_rule,
    quoted_pipe_table_lazy_atx,
    quoted_nested_list_lazy_marker_change,
    list_lazy_html_div_after_rule,
    list_literal_dash_after_reference,
    pandoc_nested_quote_lazy_fence,
    pandoc_nested_quote_lazy_fence_marked_closer,
    pandoc_list_marker_after_pending_math,
    pandoc_quoted_lazy_list_type_change,
    pandoc_lazy_quote_list_transition,
    pandoc_list_without_preceding_blankline,
    pandoc_unfinished_math_list_boundary,
    pandoc_display_math_list_markers,
    pandoc_quote_rule_after_lazy_html,
    pandoc_rule_after_bare_item,
    pandoc_lazy_quote_in_nested_list_div,
    pandoc_lazy_list_setext_equals,
    commonmark_tabbed_list_reference_after_heading,
    commonmark_unfinished_list_fence_payload_tab,
    vitepress_quoted_list_fence_hashpipe,
    commonmark_rule_after_unfinished_list_fence,
    commonmark_reference_after_dedented_list,
);

#[test]
fn reviewed_block_boundaries_format_idempotently() {
    for (flavor, input, expected) in [
        (Flavor::Gfm, "$$\nx $$\n-\n", "$$\n  x\n$$\n-\n"),
        (
            Flavor::CommonMark,
            ">   - item\n>   ```\n>   code\n>   ```\n",
            "> - item\n> ```\n> code\n> ```\n",
        ),
        (
            Flavor::CommonMark,
            ">   - item\n>\n>   ~~~\n>   code\n>   ~~~\n",
            "> - item\n>\n> ```\n> code\n> ```\n",
        ),
        (Flavor::Pandoc, "- >\nbody\n", "- >\n  > body\n"),
        (
            Flavor::Pandoc,
            "- > - <pre>\n  >   \n  >   preserved\n  >   </pre>\n",
            "- > - <pre>\n  >\n  >   preserved\n  >   </pre>\n",
        ),
        (
            Flavor::Pandoc,
            "- ::: test\n  - item\n  <div>\n  content.\n",
            "- ::: test\n  - item\n  <div>\n  content.\n",
        ),
        (
            Flavor::Pandoc,
            "- item\n<!--\ncomment\n-->\n",
            "- item <!--\n  comment\n  -->\n",
        ),
        (
            Flavor::Pandoc,
            "1. +---+\n   | x |\n   +---+\n   |\n",
            "1. +---+\n   | x |\n   +---+\n",
        ),
        (
            Flavor::Pandoc,
            "> Note\n::: note\ninner\n:::\n",
            "> Note ::: note inner :::\n",
        ),
        (
            Flavor::VitePress,
            "- ::: info\n\tSome text\n\t:::\n",
            "- ::: info\n  Some text\n  :::\n",
        ),
        (Flavor::CommonMark, "- x\n\ty\n\t---\n", "- ## x y\n"),
        (
            Flavor::CommonMark,
            "- > A  \n  > B\n  > ---\n",
            "- > A  \n  > B\n  > ---\n",
        ),
    ] {
        let config = Config {
            flavor,
            extensions: Extensions::for_flavor(flavor),
            formatter_extensions: FormatterExtensions::for_flavor(flavor),
            ..Config::default()
        };
        let output = format(input, Some(config.clone()), None);
        assert_eq!(output, expected, "{input:?}");
        assert_eq!(format(&output, Some(config), None), output, "{input:?}");
    }
}

#[test]
fn reviewed_container_blocks_preserve_meaning_when_formatted() {
    for (flavor, input, expected) in [
        (
            Flavor::Pandoc,
            "> # Title\nfirst\n second\n",
            Some("> # Title\n>\n> first second\n"),
        ),
        (
            Flavor::Pandoc,
            "> - item\n> ```python\n> print(1)\n> ```\n",
            None,
        ),
        (Flavor::Pandoc, "- > Quote\n  - item\n", None),
        (
            Flavor::Pandoc,
            "> - item\n1. next\n",
            Some("> - item\n> 1. next\n"),
        ),
        (
            Flavor::Pandoc,
            "- > - <div>\n  >\n  >   body\n  >\n  >   </div>\n",
            None,
        ),
        (
            Flavor::Pandoc,
            "> Quote\n<!--\ncomment\n-->\nText\n",
            Some("> Quote <!--\n> comment\n> --> Text\n"),
        ),
        (
            Flavor::Pandoc,
            "> A[^a]\n>\n> [^a]: > q\n",
            Some("> A[^a]\n>\n> [^a]:\n>     > q\n"),
        ),
        (Flavor::VitePress, "> - First\n>   line\n>   ---\n", None),
        (
            Flavor::Pandoc,
            "- > - +---+---+\n  >   | a | b |\n  >   +---+---+\n",
            None,
        ),
        (
            Flavor::Pandoc,
            "-\t| a | b |\n  |---|---|\n  | 1 | 2 |\n",
            Some("- | a   | b   |\n  | --- | --- |\n  | 1   | 2   |\n"),
        ),
        (
            Flavor::Pandoc,
            ">\tTerm\n> :   Definition\n",
            Some("> Term\n> :   Definition\n"),
        ),
        (
            Flavor::Pandoc,
            "Term\n:   Definition\n\\begin{center}\ncenter\n\\end{center}\n",
            Some("Term\n\n:   Definition\n\\begin{center}\ncenter\n\\end{center}\n"),
        ),
        (
            Flavor::Pandoc,
            "- item\n::: note\nbody\n:::\n",
            Some("- item ::: note body :::\n"),
        ),
    ] {
        let config = Config {
            flavor,
            extensions: Extensions::for_flavor(flavor),
            formatter_extensions: FormatterExtensions::for_flavor(flavor),
            ..Config::default()
        };
        let output = format(input, Some(config.clone()), None);
        assert_eq!(output, expected.unwrap_or(input), "{input:?}");
        assert_eq!(format(&output, Some(config), None), output, "{input:?}");
    }
}

#[test]
fn reviewed_nested_blocks_format_idempotently() {
    for (flavor, input, expected) in [
        (
            Flavor::CommonMark,
            "- > - # Heading\n  >     ```\n  >     code\n",
            Some("- > - # Heading\n  >\n  >     ```\n  >     code\n"),
        ),
        (
            Flavor::CommonMark,
            "- # Heading\n\t```\n\tcode\n",
            Some("- # Heading\n\n  ```\n   code\n"),
        ),
        (
            Flavor::Pandoc,
            "- Top\n\n    > a | b\n    > --|--\n",
            Some("- Top\n\n  > | a   | b   |\n  > | --- | --- |\n"),
        ),
        (
            Flavor::Hugo,
            "- Top\n\n    > {{< foo >}}\n",
            Some("- Top\n\n  > {{< foo >}}\n"),
        ),
        (
            Flavor::VitePress,
            "- Top\n\n    > ~~~txt\n    > x\n    > ~~~\n",
            Some("- Top\n\n  > ```txt\n  > x\n  > ```\n"),
        ),
        (
            Flavor::CommonMark,
            "- -\t~~~txt\n    x\n    ~~~\n",
            Some("- - ```txt\n    x\n    ```\n"),
        ),
        (
            Flavor::Pandoc,
            "- > ~~~txt\n> x\n> ~~~\n",
            Some("- > ```txt\n  > x\n  > ```\n"),
        ),
        (
            Flavor::Pandoc,
            "[^a]: X\n\n    > <div>\n    > abc\n    > </div>\n\n[^a]\n",
            None,
        ),
        (
            Flavor::Pandoc,
            "T\n:   <pre>\n x\n </pre>\n",
            Some("T\n\n:   <pre>\n x\n </pre>\n"),
        ),
        (Flavor::Pandoc, "- ::: note\n  <div>x</div>\n  :::\n", None),
        (Flavor::Pandoc, "- > -\n", None),
        (Flavor::Pandoc, "- > -", Some("- > -\n")),
    ] {
        let config = Config {
            flavor,
            extensions: Extensions::for_flavor(flavor),
            formatter_extensions: FormatterExtensions::for_flavor(flavor),
            ..Config::default()
        };
        let output = format(input, Some(config.clone()), None);
        assert_eq!(output, expected.unwrap_or(input), "{input:?}");
        assert_eq!(format(&output, Some(config), None), output, "{input:?}");
    }
}

#[test]
fn list_and_quote_boundary_regressions_format_idempotently() {
    let rule = format!("> <hr>\n> {}\n", "-".repeat(78));
    let quoted_rule_and_text = format!(">\n> {}\n> text\n", "-".repeat(78));
    let rule_after_list_html = format!("- </script>\n\n  {}\n", "-".repeat(78));
    let rule_in_list_quote = format!("- > a\n  >\n  > {}\n", "-".repeat(78));
    for (flavor, input, expected) in [
        (
            Flavor::Pandoc,
            "::: note\n>\n:::\noutside\n",
            "::: note\n>\n:::\n\noutside\n",
        ),
        (Flavor::Pandoc, "-\n-1\n", "- -1\n"),
        (Flavor::Pandoc, "-\n+1\n", "- +1\n"),
        (Flavor::Pandoc, "-\n#hashtag\n", "- #hashtag\n"),
        (Flavor::Pandoc, "-\n<span>x</span>\n", "- <span>x</span>\n"),
        (
            Flavor::Pandoc,
            "-\nA | B\n  --|--\n  a | b\n",
            "- | A   | B   |\n  | --- | --- |\n  | a   | b   |\n",
        ),
        (Flavor::Pandoc, "> <hr>\n***\n", rule.as_str()),
        (
            Flavor::Pandoc,
            "> <hr>\nA | B\n--|--\na | b\n",
            "> <hr>\n> | A   | B   |\n> | --- | --- |\n> | a   | b   |\n",
        ),
        (Flavor::Pandoc, "-\n  <hr>\n", "-\n  <hr>\n"),
        (Flavor::Pandoc, "*    > \t  x\n", "- > x\n"),
        (
            Flavor::CommonMark,
            "-    ```\n      code\n   ```\n",
            "-    ```\n      code\n   ```\n",
        ),
        (
            Flavor::CommonMark,
            " -    ```\n       code\n   ```\n",
            " -    ```\n       code\n   ```\n",
        ),
        (
            Flavor::Pandoc,
            "-\nTerm\n\t:   Definition\n",
            "- Term\n  :   Definition\n",
        ),
        (
            Flavor::CommonMark,
            "- a\n  - B  \n    C\n    ===\n",
            "- a\n  - B  \n    C\n    ===\n",
        ),
        (
            Flavor::Gfm,
            "- a\n\t[^a]: Note\n\nUse [^a].\n",
            "- a\n  [^a]: Note\n\nUse [^a].\n",
        ),
        (
            Flavor::Pandoc,
            "- \n  ```\n     : caption\n  ```\n",
            "- \n  ```\n     : caption\n  ```\n",
        ),
        (
            Flavor::Pandoc,
            ">\n\t- - -\n\ttext\n",
            quoted_rule_and_text.as_str(),
        ),
        (Flavor::Pandoc, "- > a\n>\n- b\n", "- > a\n  >\n\n- b\n"),
        (
            Flavor::CommonMark,
            "- a\n  >\t2.\n  >\tparagraph\n",
            "- a\n  > 2. \n  > paragraph\n",
        ),
        (
            Flavor::CommonMark,
            "- [r]:\n===\n\n[r]\n",
            "- [r]: ===\n\n[r]\n",
        ),
        (Flavor::Pandoc, "- [r]: /url\n---\n", "- ## [r]: /url\n"),
        (Flavor::Pandoc, "- [r]: /url\n===\n", "- # [r]: /url\n"),
        (
            Flavor::Pandoc,
            "> Term\n    : Definition\n",
            "> Term\n> :   Definition\n",
        ),
        (
            Flavor::Pandoc,
            "> Term\n\t: Definition\n",
            "> Term\n> :   Definition\n",
        ),
        (Flavor::Pandoc, "- \n```\n", "- \\`\\`\\`\n"),
        (Flavor::Pandoc, "- \n:::\n", "- :::\n"),
        (
            Flavor::Pandoc,
            ">>\n> ::: note\n:::\n",
            "> >\n> > ::: note\n> > :::\n",
        ),
        (Flavor::Pandoc, "</script>\n---\n", "## </script>\n"),
        (
            Flavor::CommonMark,
            "- - item\n  ~~~\nEnd\n",
            "- - item\n  ~~~\nEnd\n",
        ),
        (Flavor::Pandoc, "> <hr>\n+ item\n", "> <hr>\n> - item\n"),
        (Flavor::Pandoc, "- [r]\n-\n", "- [r]\n-\n"),
        (
            Flavor::Pandoc,
            "> Name    Age\n------    ---\nAlice     42\n",
            "  > Name   Age\n  -------- -----\n  Alice    42\n",
        ),
        (
            Flavor::Pandoc,
            "- </script>\n    ---\n",
            rule_after_list_html.as_str(),
        ),
        (
            Flavor::Pandoc,
            ">>\n> ::: note\nBody\n:::\n- Item\n",
            "> >\n> > ::: note\n> > Body\n> > :::\n> >\n> > - Item\n",
        ),
        (
            Flavor::Pandoc,
            "> - \n```python\n>\n> ```\n",
            "> - \n> ```python\n>\n> ```\n",
        ),
        (
            Flavor::Pandoc,
            "- \n\t```\n\t: Explanation\n",
            "- ```\n  :   Explanation\n",
        ),
        (
            Flavor::Pandoc,
            "1. > Quoted text\n>\n- Next checklist\n",
            "1. > Quoted text\n   >\n\n- Next checklist\n",
        ),
        (
            Flavor::Pandoc,
            "1. > a\n>\n   - next\n",
            "1. > a\n   >\n   - next\n",
        ),
        (
            Flavor::Pandoc,
            "- > a\n  >\n***\n",
            rule_in_list_quote.as_str(),
        ),
        (Flavor::CommonMark, "- [r]:\n  \t===\n", "- # [r]:\n"),
        (
            Flavor::CommonMark,
            "- > -\n  >\n  >   ~~~\n",
            "- > - \n  >\n  >   ~~~\n",
        ),
        (
            Flavor::CommonMark,
            "- -\n\n\n  - next\n",
            "- - \n\n  - next\n",
        ),
        (
            Flavor::Gfm,
            "> 2.\n>  \t[^r]: Note\n\nUse [^r].\n",
            "> 2. \n> [^r]: Note\n\nUse [^r].\n",
        ),
        (
            Flavor::CommonMark,
            "> - a\\\n>   \t>\n>   ====\n",
            "> - a\\\n>   \t>\n>   ====\n",
        ),
        (
            Flavor::CommonMark,
            "> - a\\\n>       >\n>   ====\n",
            "> - a\\\n>       >\n>   ====\n",
        ),
    ] {
        let config = Config {
            flavor,
            extensions: Extensions::for_flavor(flavor),
            formatter_extensions: FormatterExtensions::for_flavor(flavor),
            ..Config::default()
        };
        let output = format(input, Some(config.clone()), None);
        assert_eq!(output, expected, "{input:?}");
        assert_eq!(format(&output, Some(config), None), output, "{input:?}");
    }
}

#[test]
fn list_and_quote_blocks_preserve_payload_and_nesting() {
    let rule = format!("- Item\n\n  {}\n  More text\n", "-".repeat(78));
    for (flavor, input, expected) in [
        (
            Flavor::CommonMark,
            "-     - one\n      - two\n",
            "- ```\n  - one\n  - two\n  ```\n",
        ),
        (
            Flavor::CommonMark,
            "-      one\n       two\n",
            "- ```\n   one\n   two\n  ```\n",
        ),
        (
            Flavor::Pandoc,
            "- > # Heading\n# Next\n",
            "- > # Heading\n  >\n  > # Next\n",
        ),
        (
            Flavor::Pandoc,
            "- Item\n\n  ***\nMore text\n",
            rule.as_str(),
        ),
        (
            Flavor::Pandoc,
            "- [ref]: /url\nMore text\n",
            "- [ref]: /url\n  More text\n",
        ),
        (
            Flavor::Pandoc,
            "> | A |\n> | - |\n> | B |\n- Item\n",
            "> | A   |\n> | --- |\n> | B   |\n> - Item\n",
        ),
        (
            Flavor::Pandoc,
            "Text[^n]\n\n[^n]: ~~~\n    code\n    ~~~\n- Item\n",
            "Text[^n]\n\n[^n]:\n    ```\n    code\n    ```\n    - Item\n",
        ),
        (
            Flavor::Pandoc,
            "> > 1. First\n> > 2. Second\n- Item\n",
            "> > 1. First\n> > 2. Second\n> > - Item\n",
        ),
        (
            Flavor::Gfm,
            "* Item\n\n\t| a |\n\t| --- |\n\t| b |\n",
            "* Item\n\n  | a   |\n  | --- |\n  | b   |\n",
        ),
        (
            Flavor::Pandoc,
            "- > First\n\t> Second\n",
            "- > First Second\n",
        ),
        (
            Flavor::CommonMark,
            "- >\t<div>\n  >\n  >\t</div>\n",
            "- > <div>\n  >\n  > </div>\n",
        ),
        (
            Flavor::Pandoc,
            "- ::: {.note}\n\n    # Head\n\n    :::\n",
            "- ::: {.note}\n   # Head\n\n   :::\n  :::\n",
        ),
        (
            Flavor::VitePress,
            "1. ***\n   First line\n   Second line\n   ---\n",
            "1. ***\n   First line\n   Second line\n   ---\n",
        ),
        (
            Flavor::Myst,
            ">\t```{note}\n>\tbody\n>\t```\n",
            "> ```{note}\n> body\n> ```\n",
        ),
        (
            Flavor::Myst,
            ">\t```{code-block}\n>\tbody\n>\t```\n",
            ">   ```{code-block}\n> \tbody\n>   ```\n",
        ),
        (
            Flavor::Pandoc,
            "-\n  <div>\n  Text\n  </div>\n",
            "-\n  <div>\n  Text\n  </div>\n",
        ),
    ] {
        let config = Config {
            flavor,
            extensions: Extensions::for_flavor(flavor),
            formatter_extensions: FormatterExtensions::for_flavor(flavor),
            ..Config::default()
        };
        let output = format(input, Some(config.clone()), None);
        assert_eq!(output, expected, "{input:?}");
        assert_eq!(format(&output, Some(config), None), output, "{input:?}");
    }
}

#[test]
fn reviewed_parser_precedence_formats_idempotently() {
    for (flavor, input, expected) in [
        (Flavor::Pandoc, "1. 2. [x] done\n", "1. 2. [x] done\n"),
        (
            Flavor::VitePress,
            "- Item\n  \t> ```\n  \t> code\n  \t> ```\n",
            "- Item\n  > ```\n  > code\n  > ```\n",
        ),
        (
            Flavor::CommonMark,
            ">    999. \t```\n> ***\n",
            ">   999.    ```\n> ------------------------------------------------------------------------------\n",
        ),
        (
            Flavor::CommonMark,
            "> - Item\n>\t<!-- comment\n> Body -->\n",
            "> - Item\n> \t<!-- comment\n> Body -->\n",
        ),
        (Flavor::Pandoc, "-\n# Heading\n", "- # Heading\n"),
        (
            Flavor::Pandoc,
            "-\n> A | B\n  --|--\n  a | b\n",
            "- | > A | B   |\n  | --- | --- |\n  | a   | b   |\n",
        ),
        (
            Flavor::Pandoc,
            "> <hr>\n- A | B\n--|--\na | b\n",
            "> <hr>\n> - | A   | B   |\n>   | --- | --- |\n>   | a   | b   |\n",
        ),
        (
            Flavor::Pandoc,
            "> <hr>\n- A | B\n--|--\na | b\n- sibling\n",
            "> <hr>\n> - | A   | B   |\n>   | --- | --- |\n>   | a   | b   |\n> - sibling\n",
        ),
        (
            Flavor::Pandoc,
            "> <hr>\n> > A | B\n--|--\na | b\n",
            "> <hr>\n> | > A | B   |\n> | --- | --- |\n> | a   | b   |\n",
        ),
        (
            Flavor::Pandoc,
            "- ::: {.c}\n\n  ---\n  title: Example\n  ---\n\n  :::\n",
            "- ::: {.c}\n\n  ---\n  title: Example\n  ---\n\n  :::\n",
        ),
        (
            Flavor::Pandoc,
            "[repo]\n\n[repo]: /link\n: The repo path.\n",
            "[repo]\n\n[repo]: /link\n:   The repo path.\n",
        ),
        (
            Flavor::Pandoc,
            "- [x] Task title\n  :   The task description.\n",
            "- [x] Task title\n  :   The task description.\n",
        ),
        (
            Flavor::Pandoc,
            "<hr>\n\t***\n",
            "<hr>\n\n--------------------------------------------------------------------------------\n",
        ),
        (
            Flavor::Pandoc,
            "> > <hr>\n> > \tText\n",
            "> > <hr>\n> > Text\n",
        ),
        (Flavor::Pandoc, "<hr>\n| A\n===\n", "<hr>\n# | A\n"),
        (
            Flavor::Pandoc,
            "- <!-- note -->\n    ---\n",
            "- <!-- note -->\n\n  ------------------------------------------------------------------------------\n",
        ),
        (Flavor::Pandoc, "Term\n: a\n    ===\n", "Term\n:   a ===\n"),
        (
            Flavor::MultiMarkdown,
            "> Heading [id]  \n>\t---\n",
            "> Heading [id]  \n> \\---\n",
        ),
        (
            Flavor::Pandoc,
            ">     code\nprose\n",
            "> ```\n> code\n> ```\n>\n> prose\n",
        ),
    ] {
        let config = Config {
            flavor,
            extensions: Extensions::for_flavor(flavor),
            formatter_extensions: FormatterExtensions::for_flavor(flavor),
            ..Config::default()
        };
        let output = format(input, Some(config.clone()), None);
        assert_eq!(output, expected, "{input:?}");
        assert_eq!(format(&output, Some(config), None), output, "{input:?}");
    }
}

#[test]
fn reviewed_container_boundary_fixes_format_idempotently() {
    for (flavor, input, expected) in [
        (
            Flavor::Pandoc,
            "- ```\n  x\n  ```\ntail\n",
            "- ```\n  x\n  ```\n  tail\n",
        ),
        (
            Flavor::CommonMark,
            "-\n  [r]:\n  /url\n\n[r]\n",
            "- [r]:\n  /url\n\n[r]\n",
        ),
        (
            Flavor::Pandoc,
            "- > - foo\n  - bar\n",
            "- > - foo\n  - bar\n",
        ),
        (
            Flavor::Pandoc,
            "Note[^n]\n\n[^n]: footnote\n~~~text\nx\n~~~\n",
            "Note[^n]\n\n[^n]: footnote ~~~text x ~~~\n",
        ),
        (
            Flavor::Gfm,
            "[^n]:\n    ```\n    x\n\nOutside.\n",
            "[^n]:\n    ```\n    x\n    ```\n\nOutside.\n",
        ),
        (
            Flavor::Pandoc,
            "-\nA | B\n--|--\na | b\n",
            "- | A   | B   |\n  | --- | --- |\n  | a   | b   |\n",
        ),
        (
            Flavor::Pandoc,
            "- - a\n  - b\n  <pre>\n  raw\n  </pre>\n",
            "- - a\n  - b\n    <pre>\n    raw\n    </pre>\n",
        ),
        (Flavor::Pandoc, "> [r]: /x\n> ===\n", "> # [r]: /x\n"),
        (Flavor::Pandoc, ">\tTitle\n>\t====\n", "> Title ====\n"),
        (
            Flavor::CommonMark,
            ">\t>> quote\n>\t>> next\n",
            "> > > quote next\n",
        ),
        (
            Flavor::Gfm,
            "- > quote\n  ```{python}\n  #| x: y\n  ```\n",
            "- > quote\n  ```{python}\n  #| x: y\n  ```\n",
        ),
        (
            Flavor::Pandoc,
            "- > [r]: /x\ncontinued\n",
            "- > [r]: /x\n  >\n  > continued\n",
        ),
        (
            Flavor::Pandoc,
            "> * * *\n    Hi\n",
            "> ------------------------------------------------------------------------------\n> Hi\n",
        ),
        (
            Flavor::Pandoc,
            "> Quote\nTerm\n: definition\n",
            "> Quote Term : definition\n",
        ),
        (Flavor::Pandoc, "> - A\n>     ---\n", "> - A ---\n"),
        (
            Flavor::Pandoc,
            "Term\n: body\n\n  More\n```\ncode\n```\n",
            "Term\n:   body\n\n    More\n    ```\n    code\n    ```\n",
        ),
        (
            Flavor::Pandoc,
            "- - a\n  - b\n\n  \tcode\n  \tmore\n",
            "- - a\n\n  - b\n\n    code more\n",
        ),
        (
            Flavor::Pandoc,
            "- <style>\n\n  foo\n",
            "- <style>\n\n  foo\n",
        ),
        (
            Flavor::CommonMark,
            "- 3. a\n  4. b\n\n  \tcode\n  \tmore\n",
            "- 3. a\n  4. b\n\n  code more\n",
        ),
        (Flavor::Pandoc, "- # A\n   # B\n", "- # A\n\n  \\# B\n"),
        (
            Flavor::Pandoc,
            "- Item\n  > Quote\n  -",
            "- Item\n  > Quote\n  -\n",
        ),
        (Flavor::Pandoc, ">\t::: note\n", "> \\::: note\n"),
    ] {
        let config = Config {
            flavor,
            extensions: Extensions::for_flavor(flavor),
            formatter_extensions: FormatterExtensions::for_flavor(flavor),
            ..Config::default()
        };
        let output = format(input, Some(config.clone()), None);
        assert_eq!(output, expected, "{input:?}");
        assert_eq!(format(&output, Some(config), None), output, "{input:?}");
    }
}

#[test]
fn reviewed_tabs_and_container_boundaries_format_idempotently() {
    for (flavor, wrap, input, expected) in [
        (
            Flavor::CommonMark,
            None,
            ">\t> ~~~\n>\t> x\n>\t> ~~~\n",
            "> > ```\n> > x\n> > ```\n",
        ),
        (
            Flavor::CommonMark,
            None,
            "> > a\n>\t>\t<style>\n>\t> x\n>\t> </style>\n",
            "> > a\n> >   <style>\n> > x\n> > </style>\n",
        ),
        (
            Flavor::Gfm,
            None,
            "- - A\n\t  - B\n\n\t   \t> q\n",
            "- - A\n    - B\n\n      > q\n",
        ),
        (
            Flavor::Gfm,
            None,
            "[^n]:\n    ~~~\n    x\n    \nOutside\n\n[^n]\n",
            "[^n]:\n    ```\n    x\n\n    ```\n\nOutside\n\n[^n]\n",
        ),
        (
            Flavor::Pandoc,
            None,
            "Term\n: body\n```python\nx\n```\n",
            "Term\n:   body\n```python\nx\n```\n",
        ),
        (
            Flavor::Pandoc,
            None,
            "Term\n: body\n ```python\nx\n```\n",
            "Term\n:   body\n```python\nx\n```\n",
        ),
        (
            Flavor::Pandoc,
            None,
            "> > * * *\n>     > q\n",
            "> > ----------------------------------------------------------------------------\n> ```\n> > q\n> ```\n",
        ),
        (
            Flavor::Pandoc,
            None,
            "> > [r]: /x\n> Term\n: def\n",
            "> > [r]: /x\n> >\n> > Term\n> > :   def\n",
        ),
        (Flavor::Pandoc, None, "> - A\n> \t----\n", "> - ## A\n"),
        (
            Flavor::Pandoc,
            Some(panache_dev::config::WrapMode::Preserve),
            "> > Text\n>    \t-----\n",
            "> > ## Text\n",
        ),
        (
            Flavor::Pandoc,
            None,
            "-\n> A | B\n--|--\n",
            "- | > A | B   |\n  | --- | --- |\n",
        ),
        (Flavor::Pandoc, None, "- -\n\tX\n", "- - X\n"),
        (
            Flavor::Pandoc,
            None,
            "> - # H\n    # A\n",
            "> - # H\n>\n>   # A\n",
        ),
        (
            Flavor::Pandoc,
            None,
            "> [r]: /x\n> ***\n>\n> [r]\n",
            "> [r]: /x\n>\n> ------------------------------------------------------------------------------\n>\n> [r]\n",
        ),
        (
            Flavor::Pandoc,
            None,
            "- <pre>\n  a   b\n  </pre >\n",
            "- <pre>\n  a   b\n  </pre >\n",
        ),
        (
            Flavor::Pandoc,
            None,
            "- - P\n\n      <pre>\n    x\n    </pre>\n",
            "- - P\n\n      <pre>\n    x\n    </pre>\n",
        ),
        (
            Flavor::Gfm,
            None,
            "- >   ```{python}\n  > #| key: |\n\t> #|   more\n  > ```\n",
            "- >   ```{python}\n  >   #| key: |\n  >   #|   more\n  >   ```\n",
        ),
        (
            Flavor::CommonMark,
            None,
            "-\n   [a]: /url\n",
            "- [a]: /url\n",
        ),
        (
            Flavor::Pandoc,
            None,
            "- - \u{a0}\n\nTest\n",
            "- - \u{a0}\n\nTest\n",
        ),
    ] {
        let config = Config {
            flavor,
            wrap,
            extensions: Extensions::for_flavor(flavor),
            formatter_extensions: FormatterExtensions::for_flavor(flavor),
            ..Config::default()
        };
        let output = format(input, Some(config.clone()), None);
        assert_eq!(output, expected, "{input:?}");
        assert_eq!(format(&output, Some(config), None), output, "{input:?}");
    }
}

#[test]
fn reviewed_container_blocks_keep_payload_and_boundaries() {
    for (flavor, input, expected) in [
        (
            Flavor::CommonMark,
            ">\t>\n>\t>     x\n",
            "> >\n> > ```\n> > x\n> > ```\n",
        ),
        (
            Flavor::Pandoc,
            "- Item\n\n\t------\n\tHello\n\t------\n",
            "- Item\n\n    -------\n    Hello\n    -------\n",
        ),
        (
            Flavor::Gfm,
            ">\t```math\n>\tx + y\n>\t```\n",
            "> ```math\n>   x + y\n> ```\n",
        ),
        (
            Flavor::Gfm,
            "[^n]: Note.\n\n    ```math\n    x + y\n\nOutside.[^n]\n",
            "[^n]: Note.\n\n    ```math\n      x + y\n\nOutside.[^n]\n",
        ),
        (
            Flavor::Gfm,
            "- Item\n\n  ```math\n  x\n\t  ```\n  y\n  ```\n",
            "- Item\n\n  ```math\n    x ``` y\n  ```\n",
        ),
        (
            Flavor::Gfm,
            "- > - Item\n  >\n  >   ```math\n  >   x\n  >   \t  ```\n  >   y\n  >   ```\n",
            "- > - Item\n  >\n  >   ```math\n  >     x ``` y\n  >   ```\n",
        ),
        (
            Flavor::CommonMark,
            "- Item\n\n  - ```text\n  alpha\n  ```\n",
            "- Item\n\n  - ```text\n  alpha\n  ```\n",
        ),
        (
            Flavor::Myst,
            "[^n]: Opening.\n\n    ```{warning}\n    Read this.\n    ```\n\nSee.[^n]\n",
            "[^n]: Opening.\n\n    ```{warning}\n    Read this.\n    ```\n\nSee.[^n]\n",
        ),
        (
            Flavor::Pandoc,
            "[^n]: Opening.\n\n    ---\n    title: Example\n    ---\n\nSee.[^n]\n",
            "[^n]: Opening.\n\n    ---\n    title: Example\n    ---\n\nSee.[^n]\n",
        ),
        (
            Flavor::Pandoc,
            "Term\n: Definition\n<pre>\n A block\n</pre>\n",
            "Term\n\n:   Definition\n<pre>\n A block\n</pre>\n",
        ),
        (
            Flavor::Pandoc,
            "- > > Quote\n  > - List item\n",
            "- > > Quote\n  > - List item\n",
        ),
        (
            Flavor::Pandoc,
            "19. (i) first\n    (ii) second\n",
            "19. (i) first\n    (ii) second\n",
        ),
        (
            Flavor::Pandoc,
            "> - A preface.\n>   Term\n>   : Definition\n",
            "> - A preface.\n>   Term\n>   : Definition\n",
        ),
        (
            Flavor::Gfm,
            "-   <div>\n\n    [^n]: Text.\n\n    </div>\n",
            "- <div>\n\n  [^n]: Text.\n\n  </div>\n",
        ),
        (
            Flavor::Pandoc,
            "- - First\n  - Second\n  <div>\n  Text.\n  </div>\n",
            "- - First\n  - Second\n    <div>\n    Text.\n    </div>\n",
        ),
        (
            Flavor::Hugo,
            "[^n]: {{< figure src=\"example.jpg\" >}}\n    ***\n\nSee.[^n]\n",
            "[^n]:\n    {{< figure src=\"example.jpg\" >}}\n    * * *\n\nSee.[^n]\n",
        ),
        (
            Flavor::Pandoc,
            "-   | A |\n  | --- |\n  | B |\n",
            "- | A   |\n  | --- |\n  | B   |\n",
        ),
        (
            Flavor::Pandoc,
            "- > ```python\nprint(1)\n```\n",
            "- > ```python\n  > print(1)\n  > ```\n",
        ),
        (
            Flavor::Pandoc,
            "> # heading\n| verse\n",
            "> # heading\n>\n> | verse\n",
        ),
        (
            Flavor::Pandoc,
            "> # heading\n<div>\n</div>\n",
            "> # heading\n> <div>\n> </div>\n",
        ),
        (
            Flavor::Pandoc,
            "> > ::: {.box}\n> body\n> > :::\n",
            "> > ::: {.box}\n> > body\n> > :::\n",
        ),
        (
            Flavor::Pandoc,
            "> - text\n\n  : item\n",
            "> - text\n\n\\: item\n",
        ),
        (
            Flavor::Pandoc,
            "- text\n\t~\n\tnext\n",
            "- text\n  :   next\n",
        ),
        (
            Flavor::Pandoc,
            "- | verse\n::: {.box}\nbody\n:::\n- second\n",
            "- | verse\n  ::: {.box}\n  body\n  :::\n- second\n",
        ),
    ] {
        let config = Config {
            flavor,
            extensions: Extensions::for_flavor(flavor),
            formatter_extensions: FormatterExtensions::for_flavor(flavor),
            ..Config::default()
        };
        let output = format(input, Some(config.clone()), None);
        assert_eq!(output, expected, "{input:?}");
        assert_eq!(format(&output, Some(config), None), output, "{input:?}");
    }
}

#[test]
fn fenced_math_footnotes_keep_payload_and_separators() {
    let flavor = Flavor::Gfm;
    let mut config = Config {
        flavor,
        extensions: Extensions::for_flavor(flavor),
        formatter_extensions: FormatterExtensions::for_flavor(flavor),
        ..Config::default()
    };
    let nested = "[^n]:\n    - item\n\n      ```math\n      x\n\nAfter.[^n]\n";
    let output = format(nested, Some(config.clone()), None);
    assert!(output.ends_with("\n\nAfter.[^n]\n"), "{output:?}");
    assert_eq!(format(&output, Some(config.clone()), None), output);

    let ignored = "[^n]: Note\n\n    <!-- panache-ignore-format-start -->\n\n    ```math\n    x+ y\n    ```\n\n    <!-- panache-ignore-format-end -->\n\nAfter.[^n]\n";
    let output = format(ignored, Some(config.clone()), None);
    assert!(
        output.contains("    ```math\n    x+ y\n    ```\n"),
        "{output:?}"
    );
    assert_eq!(format(&output, Some(config.clone()), None), output);

    config.math = panache_dev::config::MathMode::Verbatim;
    let blank = "[^n]: Note\n\n    ```math\n    x\n    \n\nAfter.[^n]\n";
    let output = format(blank, Some(config.clone()), None);
    assert_eq!(output, blank);
    assert_eq!(format(&output, Some(config), None), output);
}

#[test]
fn verbatim_math_fence_retains_a_literal_delimiter_in_a_list() {
    let flavor = Flavor::Gfm;
    let config = Config {
        flavor,
        extensions: Extensions::for_flavor(flavor),
        formatter_extensions: FormatterExtensions::for_flavor(flavor),
        math: panache_dev::config::MathMode::Verbatim,
        ..Config::default()
    };
    let input = "- Item\n\n  ```math\n  x\n\t  ```\n  y\n  ```\n";
    let expected = "- Item\n\n  ```math\n  x\n      ```\n  y\n  ```\n";
    let output = format(input, Some(config.clone()), None);
    assert_eq!(output, expected);
    assert_eq!(format(&output, Some(config), None), output);
}

#[test]
fn commonmark_leading_list_rule_survives_each_wrap_mode() {
    use panache_dev::config::WrapMode;

    let input = "- ***\n  text\n";
    for wrap in [
        WrapMode::Reflow,
        WrapMode::Preserve,
        WrapMode::Sentence,
        WrapMode::Semantic,
    ] {
        let config = Config {
            flavor: Flavor::CommonMark,
            extensions: Extensions::for_flavor(Flavor::CommonMark),
            formatter_extensions: FormatterExtensions::for_flavor(Flavor::CommonMark),
            wrap: Some(wrap),
            ..Config::default()
        };
        let output = format(input, Some(config.clone()), None);
        assert_eq!(output, input);
        assert_eq!(format(&output, Some(config), None), output);
    }
}

#[test]
fn list_item_formatting_preserves_tabbed_code_and_quoted_html() {
    for (flavor, input, expected) in [
        (
            Flavor::CommonMark,
            "1.  item\n\t ```\n\t\tcode\n",
            "1. item\n   ```\n      code\n",
        ),
        (
            Flavor::Pandoc,
            "> - <p>\n>\n>   text\n>   </p>\n",
            "> - <p>\n>\n>   text\n>   </p>\n",
        ),
        (
            Flavor::Pandoc,
            "-\t<div>\n\n\t    code\n\t</div>\n",
            "- <div>\n\n      code\n  </div>\n",
        ),
    ] {
        let config = Config {
            flavor,
            extensions: Extensions::for_flavor(flavor),
            formatter_extensions: FormatterExtensions::for_flavor(flavor),
            ..Config::default()
        };
        let output = format(input, Some(config.clone()), None);
        assert_eq!(output, expected, "{input:?}");
        assert_eq!(format(&output, Some(config), None), output, "{input:?}");
    }
}

#[test]
fn commonmark_formatting_preserves_tabbed_container_payloads() {
    for flavor in [Flavor::CommonMark, Flavor::Gfm] {
        let config = Config {
            flavor,
            extensions: Extensions::for_flavor(flavor),
            formatter_extensions: FormatterExtensions::for_flavor(flavor),
            ..Config::default()
        };
        for (input, expected) in [
            (
                "  - >\t# Heading\n    >\t<!-- note -->\n",
                "- > # Heading\n  >   <!-- note -->\n",
            ),
            (
                "  - >\t<pre>\n    >\tinside\n    >\t</pre>\n",
                "- >   <pre>\n  >   inside\n  >   </pre>\n",
            ),
            (
                "- -\n      ```python\n    \tprint(1)\n        print(2)\n      ```\n",
                "- - \n    ```python\n      print(1)\n      print(2)\n    ```\n",
            ),
            (
                "> -\t<pre>\n>\tx\n>\t</pre>\n",
                "> - <pre>\n>   x\n>   </pre>\n",
            ),
            (
                "> -\n>   A title\n>   =======\n>   <pre>\n>   x\n>   </pre>\n",
                "> - # A title\n>\n>   <pre>\n>   x\n>   </pre>\n",
            ),
        ] {
            let output = format(input, Some(config.clone()), None);
            assert_eq!(output, expected, "{input:?}");
            assert_eq!(
                format(&output, Some(config.clone()), None),
                output,
                "{input:?}"
            );
        }
    }
}

#[test]
fn pandoc_bare_item_heading_shaped_prose_stays_literal_in_each_wrap_mode() {
    use panache_dev::config::WrapMode;

    let input = "-\n  # First\n  ---\n";
    for wrap in [
        WrapMode::Reflow,
        WrapMode::Preserve,
        WrapMode::Sentence,
        WrapMode::Semantic,
    ] {
        let config = Config {
            wrap: Some(wrap),
            ..Config::default()
        };
        let output = format(input, Some(config.clone()), None);
        assert_eq!(output, input);
        assert_eq!(format(&output, Some(config), None), output);
    }
}

#[test]
fn pandoc_preserve_wrap_keeps_underindented_pipe_separator_as_prose() {
    let input = "123. A | B\n    --|--\n    x|y\n";
    let config = Config {
        wrap: Some(panache_dev::config::WrapMode::Preserve),
        ..Config::default()
    };
    let output = format(input, Some(config.clone()), None);
    assert_eq!(output, "123. A | B\n     --\\|--\n     x|y\n");
    assert_eq!(format(&output, Some(config), None), output);
}

#[test]
fn formatting_preserves_reviewed_container_blocks() {
    use panache_dev::config::HorizontalRuleStyle;

    for (flavor, input, expected) in [
        (
            Flavor::VitePress,
            "> > [!TIP]\n>\t> ~~~\n> > body\n>\t> ~~~\n",
            "> > [!TIP]\n> > ```\n> > body\n> > ```\n",
        ),
        (
            Flavor::CommonMark,
            "> [a]: /one\n[b]: /two\n\n[b]\n",
            "> [a]: /one\n> [b]: /two\n\n[b]\n",
        ),
        (Flavor::CommonMark, "-[x] done\n", "-\\[x\\] done\n"),
        (
            Flavor::Pandoc,
            "> ```\n> x\n> ```\n---\n",
            "> ```\n> x\n> ```\n> ---\n",
        ),
        (
            Flavor::Pandoc,
            ">> # Heading\n- Item\n",
            "> > # Heading\n> >\n> > - Item\n",
        ),
        (
            Flavor::Pandoc,
            "- > Text\n# Heading\n",
            "- > Text # Heading\n",
        ),
        (
            Flavor::Pandoc,
            "Term\n:   > Text\n# Heading\n",
            "Term\n\n:   > Text # Heading\n",
        ),
        (
            Flavor::Pandoc,
            "[^n]: Title\n    ==\n- Item\n\nSee.[^n]\n",
            "[^n]:\n    # Title\n\n    - Item\n\nSee.[^n]\n",
        ),
        (
            Flavor::Pandoc,
            "> A | B\n> --|--\n> x | y\n> : Caption\n# Next\n",
            "> | A   | B   |\n> | --- | --- |\n> | x   | y   |\n>\n> : Caption # Next\n",
        ),
        (
            Flavor::Pandoc,
            "123. A | B\n    --|--\n    x|y\n",
            "123. A \\| B --\\|-- x\\|y\n",
        ),
        (
            Flavor::Pandoc,
            "> ***\n<div>\nText\n</div>\n",
            "> ---\n> <div>\n> Text\n> </div>\n",
        ),
        (
            Flavor::Pandoc,
            "- <div>\n    A paragraph.\n    </div>\n",
            "- <div>\n    A paragraph.\n    </div>\n",
        ),
    ] {
        let config = Config {
            flavor,
            extensions: Extensions::for_flavor(flavor),
            formatter_extensions: FormatterExtensions::for_flavor(flavor),
            horizontal_rule_style: HorizontalRuleStyle::Compact,
            ..Config::default()
        };
        let output = format(input, Some(config.clone()), None);
        assert_eq!(output, expected, "{input:?}");
        assert_eq!(format(&output, Some(config), None), output, "{input:?}");
    }
}
