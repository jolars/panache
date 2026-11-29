//! Golden parser regression cases for panache-parser.
//!
//! Each test case is a directory under
//! `crates/panache-parser/tests/fixtures/cases/` containing:
//! - `input.*` - Source file (`.md`, `.qmd`, or `.Rmd`)
//! - `parser-options.toml` - (Optional) parser-only options (`flavor`, `[extensions]`)
//!
//! CST snapshots are stored via insta in
//! `crates/panache-parser/tests/snapshots/`.
//! Run `INSTA_UPDATE=always cargo test -p panache-parser --test golden_parser_cases`
//! to update snapshots intentionally.

use panache_parser::{Dialect, Extensions, Flavor, PandocCompat, ParserOptions, parse};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

#[test]
fn vitepress_container_extension_is_opt_in() {
    use panache_parser::syntax::{AstNode, VitePressContainer};

    let input = "::: info Note\nBody.\n:::\n";
    for flavor in [Flavor::CommonMark, Flavor::Pandoc] {
        let tree = parse(input, Some(ParserOptions::for_flavor(flavor)));
        assert!(
            tree.descendants()
                .find_map(VitePressContainer::cast)
                .is_none()
        );
    }

    let mut options = ParserOptions::for_flavor(Flavor::VitePress);
    let tree = parse(input, Some(options.clone()));
    let container = tree.children().find_map(VitePressContainer::cast).unwrap();
    assert_eq!(container.container_type().unwrap().text(), "info");
    assert_eq!(container.title().unwrap().text(), "Note");

    options.extensions.vitepress_containers = false;
    let tree = parse(input, Some(options));
    assert!(
        tree.descendants()
            .find_map(VitePressContainer::cast)
            .is_none()
    );
}

fn find_file_with_extension(dir: &Path, base: &str) -> Option<PathBuf> {
    for ext in &["md", "qmd", "Rmd", "svx"] {
        let path = dir.join(format!("{}.{}", base, ext));
        if path.exists() {
            return Some(path);
        }
    }
    None
}

fn load_test_parser_options(dir: &Path) -> Option<ParserOptions> {
    let config_path = dir.join("parser-options.toml");
    if !config_path.exists() {
        return None;
    }

    let content = fs::read_to_string(&config_path)
        .unwrap_or_else(|error| panic!("{}: {error}", config_path.display()));
    let value: toml::Value = toml::from_str(&content)
        .unwrap_or_else(|error| panic!("{}: {error}", config_path.display()));

    let mut options = ParserOptions::default();

    if let Some(flavor_str) = value.get("flavor").and_then(toml::Value::as_str) {
        let flavor = match flavor_str {
            "pandoc" => Flavor::Pandoc,
            "quarto" => Flavor::Quarto,
            "rmarkdown" => Flavor::RMarkdown,
            "gfm" => Flavor::Gfm,
            "jupyter" => Flavor::Jupyter,
            "commonmark" => Flavor::CommonMark,
            "multimarkdown" => Flavor::MultiMarkdown,
            "mdsvex" => Flavor::Mdsvex,
            "myst" => Flavor::Myst,
            "hugo" => Flavor::Hugo,
            "vitepress" => Flavor::VitePress,
            _ => Flavor::default(),
        };
        options.flavor = flavor;
        options.dialect = Dialect::for_flavor(flavor);
        options.extensions = Extensions::for_flavor(flavor);
    }

    if let Some(compat_str) = value.get("pandoc-compat").and_then(toml::Value::as_str) {
        options.pandoc_compat = match compat_str {
            "3.7" => PandocCompat::V3_7,
            "3.9" => PandocCompat::V3_9,
            "3.10" => PandocCompat::V3_10,
            "3.11" => PandocCompat::V3_11,
            "3.12" => PandocCompat::V3_12,
            "latest" => PandocCompat::Latest,
            other => panic!("unknown pandoc-compat in parser-options.toml: {other:?}"),
        };
    }

    if let Some(ext_table) = value.get("extensions").and_then(toml::Value::as_table) {
        let mut overrides: HashMap<String, bool> = HashMap::new();
        for (key, val) in ext_table {
            if let Some(v) = val.as_bool() {
                overrides.insert(key.clone(), v);
            }
        }
        options.extensions = Extensions::merge_with_flavor(overrides, options.flavor);
    }

    Some(options)
}

fn run_golden_case(case_name: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("cases")
        .join(case_name);

    let input_path = find_file_with_extension(&dir, "input")
        .unwrap_or_else(|| panic!("No input file found in {}", case_name));
    let parser_options = load_test_parser_options(&dir);

    let input = fs::read_to_string(&input_path).unwrap();

    let tree = parse(&input, parser_options);
    let tree_text = tree.text().to_string();

    assert_eq!(
        input,
        tree_text,
        "losslessness check failed for {} (tree text does not match input, diff: {:+} bytes)",
        case_name,
        tree_text.len() as i64 - input.len() as i64
    );

    let cst_output = format!("{:#?}\n", tree);
    insta::assert_snapshot!(format!("parser_cst_{}", case_name), cst_output);
}

#[cfg(feature = "experimental-block-parser")]
#[test]
fn block_planner_golden_parity() {
    use panache_parser::parser::{experimental_block, parse_with_errors};

    let cases = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cases");
    let mut failures = Vec::new();
    let mut dirs: Vec<_> = fs::read_dir(cases)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    dirs.sort();
    for dir in dirs {
        if !dir.is_dir() {
            continue;
        }
        let options = load_test_parser_options(&dir).unwrap_or_default();
        let input = fs::read_to_string(find_file_with_extension(&dir, "input").unwrap()).unwrap();
        let (expected, errors) = parse_with_errors(&input, Some(options.clone()));
        let planner_native = dir.join("planner.native");
        match experimental_block::try_parse_with_errors(&input, &options) {
            Ok((actual, actual_errors))
                if actual.to_string() == input
                    && actual_errors == errors
                    && planner_native.is_file() =>
            {
                use panache_parser::{pandoc_ast::normalize_native, to_pandoc_ast};
                let native = fs::read_to_string(planner_native).unwrap();
                assert_eq!(
                    normalize_native(&to_pandoc_ast(&actual)),
                    normalize_native(&native),
                    "{dir:?}"
                );
                insta::assert_snapshot!(
                    format!("planner_cst_{}", dir.file_name().unwrap().to_str().unwrap()),
                    format!("{actual:#?}\n")
                );
            }
            Ok((actual, actual_errors))
                if actual.to_string() == input
                    && actual.green() == expected.green()
                    && actual_errors == errors => {}
            Ok((actual, actual_errors)) => {
                eprintln!(
                    "{dir:?}\nactual {actual:#?} {actual_errors:?}\nexpected {expected:#?} {errors:?}"
                );
                failures.push(dir);
            }
            Err(error) => {
                eprintln!("{dir:?}: {error:?}");
                failures.push(dir);
            }
        }
    }
    assert!(
        failures.is_empty(),
        "block planner differences in {failures:?}"
    );
}

#[cfg(feature = "experimental-block-parser")]
fn assert_project_parse_parity(flavor: Flavor, input: &str) {
    use panache_parser::parser::{experimental_block, parse_with_errors};

    let options = ParserOptions::for_flavor(flavor);
    let (expected, errors) = parse_with_errors(input, Some(options.clone()));
    let (actual, actual_errors) =
        experimental_block::try_parse_with_errors(input, &options).unwrap();
    assert_eq!(actual.text().to_string(), input);
    assert_eq!(actual_errors, errors);
    assert!(
        actual.green() == expected.green(),
        "CST mismatch for {flavor:?} and {input:?}\nIncumbent:\n{expected:#?}\nPlanner:\n{actual:#?}"
    );
}

#[cfg(feature = "experimental-block-parser")]
#[test]
fn multimarkdown_lists_with_tab_padding() {
    for input in ["* First\n\n*\t\tIndented code\n", "1.\t\tIndented code\n"] {
        assert_project_parse_parity(Flavor::MultiMarkdown, input);
    }
}

#[cfg(feature = "experimental-block-parser")]
#[test]
fn multimarkdown_tab_indented_sublists() {
    assert_project_parse_parity(
        Flavor::MultiMarkdown,
        "* Outer\n\t* Inner\n\t* Sibling\n* Next\n\n* Outer\n\n\t* Inner\n",
    );
}

#[cfg(feature = "experimental-block-parser")]
#[test]
fn multimarkdown_quote_prefix_before_nested_quote() {
    for input in [
        "> Outer\n>> Inner\n> Lazy\n",
        "> Outer\n> > Inner\n>\n> Outer\n",
    ] {
        assert_project_parse_parity(Flavor::MultiMarkdown, input);
    }
}

#[cfg(feature = "experimental-block-parser")]
#[test]
fn multimarkdown_tab_indented_list_blocks() {
    for input in [
        "* Item\n\n\t```\n\tcode\n\t```\n",
        "* Item\n\n\t| a | b |\n\t| ----+ | :--:+\t|\n\t| c | d |\n",
        "* Item\n\n \t```\n \tunclosed\n",
        "Term\n: - Item\n\t\t```\n\t\tcode\n\t\t```\n",
    ] {
        assert_project_parse_parity(Flavor::MultiMarkdown, input);
    }
}

#[cfg(feature = "experimental-block-parser")]
#[test]
fn project_definition_list_boundaries() {
    for (flavor, input) in [
        (Flavor::Hugo, "Term\n: Values.\n\n  - First\n  - Second\n"),
        (
            Flavor::Hugo,
            "Term\n: Definition.\n\n  More text.\n\n  > Note\n",
        ),
        (
            Flavor::Pandoc,
            "Term\n\n:   Values.\n\n    ::: {#id}\n    - One\n    - Two\n    :::\n",
        ),
    ] {
        assert_project_parse_parity(flavor, input);
    }
}

#[cfg(feature = "experimental-block-parser")]
#[test]
fn myst_blank_after_ordered_sublist() {
    assert_project_parse_parity(
        Flavor::Myst,
        "1. Outer\n\n   {style=lower-roman}\n   1. Inner\n   2. Inner\n\n2. Outer\n",
    );
}

#[test]
fn myst_directive_options_preserve_container_prefixes() {
    let options = ParserOptions::for_flavor(Flavor::Myst);
    for input in [
        "> ```{note}\n> :class: example\n> Body.\n> ```\n",
        "- Item.\n\n  ```{note}\n  :class: example\n  Body.\n  ```\n",
    ] {
        let tree = parse(input, Some(options.clone()));
        assert_eq!(tree.to_string(), input);
        #[cfg(feature = "experimental-block-parser")]
        {
            let (planned, _) =
                panache_parser::parser::experimental_block::try_parse_with_errors(input, &options)
                    .unwrap();
            assert_eq!(planned.green(), tree.green());
        }
    }
}

#[test]
fn myst_html_blocks_stop_at_directive_closers() {
    use panache_parser::syntax::{AstNode, MystDirective, SyntaxKind};

    for fence in ["```", "~~~", ":::"] {
        for (prefix, suffix) in [("", ""), ("- Item\n\n  ", "  "), ("> ", "> ")] {
            for html in ["<div>body</div>", "<script>", "<!-- open"] {
                let input =
                    format!("{prefix}{fence}{{note}}\n{suffix}{html}\n{suffix}{fence}\n\nAfter.\n");
                let tree = parse(
                    &input,
                    Some(ParserOptions {
                        flavor: Flavor::Myst,
                        dialect: Dialect::CommonMark,
                        extensions: Extensions {
                            myst_colon_fence: true,
                            ..Extensions::for_flavor(Flavor::Myst)
                        },
                        ..Default::default()
                    }),
                );
                assert_eq!(tree.text().to_string(), input);
                let directive = tree.descendants().find_map(MystDirective::cast).unwrap();
                assert!(
                    directive
                        .syntax()
                        .children()
                        .any(|child| child.kind() == SyntaxKind::MYST_DIRECTIVE_CLOSE),
                    "missing directive closer: {input:?}"
                );
                assert!(!directive.syntax().text().to_string().contains("After."));
            }
        }
    }
}

#[test]
fn myst_code_blocks_stop_at_directive_closers() {
    use panache_parser::syntax::{AstNode, CodeBlock, MystDirective, SyntaxKind};

    for fence in ["~~~", ":::", "````"] {
        for (prefix, code_prefix, content_prefix, close_prefix) in [
            ("", "", "", ""),
            ("- Item\n\n  ", "  ", "  ", "  "),
            ("> ", "> ", "> ", "> "),
            ("", "- ", "  ", ""),
        ] {
            let input = format!(
                "{prefix}{fence}{{note}}\n{code_prefix}```python\n{content_prefix}x = 1\n{close_prefix}{fence}\n\nAfter.\n"
            );
            let tree = parse(
                &input,
                Some(ParserOptions {
                    flavor: Flavor::Myst,
                    dialect: Dialect::CommonMark,
                    extensions: Extensions {
                        myst_colon_fence: true,
                        ..Extensions::for_flavor(Flavor::Myst)
                    },
                    ..Default::default()
                }),
            );
            assert_eq!(tree.text().to_string(), input);
            let directive = tree.descendants().find_map(MystDirective::cast).unwrap();
            assert!(
                directive
                    .syntax()
                    .children()
                    .any(|child| child.kind() == SyntaxKind::MYST_DIRECTIVE_CLOSE),
                "missing directive closer: {input:?}"
            );
            let code = directive
                .syntax()
                .descendants()
                .find_map(CodeBlock::cast)
                .unwrap();
            assert!(
                !code
                    .syntax()
                    .children()
                    .any(|child| child.kind() == SyntaxKind::CODE_FENCE_CLOSE)
            );
            assert!(!directive.syntax().text().to_string().contains("After."));
        }
    }
}

#[test]
fn myst_code_keeps_directive_fences_indented_inside_lists() {
    use panache_parser::syntax::{AstNode, CodeBlock, SyntaxKind};

    let input = "~~~{note}\n- ```python\n  x\n    ~~~\n  y\n  ```\n~~~\n\nAfter.\n";
    let tree = parse(
        input,
        Some(ParserOptions {
            flavor: Flavor::Myst,
            dialect: Dialect::CommonMark,
            extensions: Extensions::for_flavor(Flavor::Myst),
            ..Default::default()
        }),
    );
    assert_eq!(tree.text().to_string(), input);
    let code = tree.descendants().find_map(CodeBlock::cast).unwrap();
    assert!(code.syntax().text().to_string().contains("~~~"));
    assert!(
        code.syntax()
            .children()
            .any(|child| child.kind() == SyntaxKind::CODE_FENCE_CLOSE)
    );
}

#[test]
fn raw_html_trailing_container_markers_are_lossless() {
    for input in [
        "> <script>\n>",
        "> <script>\n> ",
        "> > <script>\n> >",
        "> <!--\n>",
        "> <pre>\r\n>",
        "> <style>\n>\t",
        "> <textarea>\n>",
    ] {
        let tree = parse(
            input,
            Some(ParserOptions {
                flavor: Flavor::CommonMark,
                dialect: Dialect::CommonMark,
                extensions: Extensions::for_flavor(Flavor::CommonMark),
                ..Default::default()
            }),
        );
        assert_eq!(tree.text().to_string(), input);
    }
}

#[test]
fn raw_html_closing_line_keeps_multiline_child_attributes() {
    use panache_parser::syntax::{AstNode, AttributeNode};

    for input in [
        "<pre>\n<span\nid=\"saved\">Saved</span></pre>\n",
        "> <pre>\n> <span\n> id=\"saved\">Saved</span></pre>\n",
        "<pre>\r\n<span\r\nid=\"saved\">Saved</span></pre>\r\n",
    ] {
        let tree = parse(
            input,
            Some(ParserOptions {
                flavor: Flavor::CommonMark,
                dialect: Dialect::CommonMark,
                extensions: Extensions::for_flavor(Flavor::CommonMark),
                ..Default::default()
            }),
        );
        assert_eq!(tree.text().to_string(), input);
        let ids: Vec<_> = tree
            .descendants()
            .filter_map(AttributeNode::cast)
            .filter_map(|attrs| attrs.id())
            .collect();
        assert_eq!(ids, ["saved"], "{input:?}");
    }
}

#[test]
fn raw_html_template_descendants_do_not_expose_attributes() {
    use panache_parser::syntax::{AstNode, AttributeNode};

    let input = include_str!("fixtures/cases/html_raw_template_commonmark/input.md");
    let tree = parse(
        input,
        Some(ParserOptions {
            flavor: Flavor::CommonMark,
            dialect: Dialect::CommonMark,
            extensions: Extensions::for_flavor(Flavor::CommonMark),
            ..Default::default()
        }),
    );
    assert_eq!(tree.text().to_string(), input);
    let ids: Vec<_> = tree
        .descendants()
        .filter_map(AttributeNode::cast)
        .filter_map(|attrs| attrs.id())
        .collect();
    assert_eq!(ids, ["element", "after"]);
}

#[test]
fn raw_html_attributes_keep_commonmark_bodies_raw() {
    use panache_parser::syntax::{AstNode, AttributeNode, InlineHtml, SyntaxKind};

    let input = include_str!("fixtures/cases/html_raw_attributes_commonmark/input.md");
    let options = load_test_parser_options(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/cases/html_raw_attributes_commonmark")
            .as_path(),
    );
    let tree = parse(input, options);
    assert_eq!(tree.text().to_string(), input);
    let ids: Vec<_> = tree
        .descendants()
        .filter_map(AttributeNode::cast)
        .filter_map(|attrs| attrs.id())
        .collect();
    assert_eq!(ids, ["saved", "inline", "nested", "script", "quoted"]);
    for block in tree
        .children()
        .filter(|node| node.kind() == SyntaxKind::HTML_BLOCK)
    {
        assert!(!block.descendants().any(|node| matches!(
            node.kind(),
            SyntaxKind::STRONG | SyntaxKind::EMPHASIS | SyntaxKind::HEADING
        )));
    }
    let inline = tree
        .descendants()
        .filter_map(InlineHtml::cast)
        .next()
        .unwrap();
    assert_eq!(inline.verbatim(), "<span id='inline'>");
}

#[test]
fn html_inline_span_matching_ignores_code_close() {
    use panache_parser::syntax::SyntaxKind;

    let input = "<span id=outer>before `</span>` after</span>\n";
    let tree = parse(input, None);
    assert_eq!(tree.text().to_string(), input);
    let span = tree
        .descendants()
        .find(|node| node.kind() == SyntaxKind::INLINE_HTML_SPAN)
        .expect("the outer span must lift");
    assert_eq!(span.text().to_string(), input.trim_end());
    assert!(
        span.descendants()
            .any(|node| node.kind() == SyntaxKind::INLINE_CODE)
    );
}

#[test]
fn html_inline_span_invalid_attribute_name_exposes_markdown() {
    use panache_parser::syntax::SyntaxKind;

    let input = include_str!("fixtures/cases/html_inline_span_attr_name_invalid_pandoc/input.md");
    let tree = parse(input, None);
    assert_eq!(tree.text().to_string(), input);
    assert!(!tree.descendants().any(|node| matches!(
        node.kind(),
        SyntaxKind::INLINE_HTML_SPAN | SyntaxKind::HTML_ATTRS
    )));
    assert!(
        tree.descendants()
            .any(|node| node.kind() == SyntaxKind::STRONG)
    );
    let raw_tags: Vec<_> = tree
        .descendants()
        .filter(|node| node.kind() == SyntaxKind::INLINE_HTML)
        .map(|node| node.text().to_string())
        .collect();
    assert_eq!(raw_tags, ["</span>"]);
}

#[test]
fn html_inline_span_rejected_opener_allows_emphasis_to_cross() {
    use panache_parser::syntax::SyntaxKind;

    let input = include_str!("fixtures/cases/html_inline_span_attr_name_emphasis_pandoc/input.md");
    let tree = parse(input, None);
    let emphasis = tree
        .descendants()
        .find(|node| node.kind() == SyntaxKind::EMPHASIS)
        .expect("emphasis can cross a rejected native span opener");
    assert_eq!(
        emphasis.text().to_string(),
        "*before <span bad&name=x id=hidden>inside*"
    );
}

#[test]
fn html_block_div_invalid_unclosed_stays_markdown() {
    use panache_parser::syntax::SyntaxKind;

    for input in [
        include_str!("fixtures/cases/html_block_div_attr_name_unclosed_same_line_pandoc/input.md"),
        include_str!("fixtures/cases/html_block_div_attr_name_unclosed_multiline_pandoc/input.md"),
        include_str!("fixtures/cases/html_block_div_attr_name_unclosed_blockquote_pandoc/input.md"),
        include_str!("fixtures/cases/html_block_div_attr_name_unclosed_list_pandoc/input.md"),
    ] {
        let tree = parse(input, None);
        assert_eq!(tree.text().to_string(), input);
        assert!(
            !tree.descendants().any(|node| matches!(
                node.kind(),
                SyntaxKind::HTML_BLOCK_DIV | SyntaxKind::HTML_BLOCK_RAW | SyntaxKind::HTML_ATTRS
            )),
            "a rejected unclosed div must stay Markdown text: {input:?}"
        );
        assert!(
            tree.descendants()
                .any(|node| node.kind() == SyntaxKind::STRONG)
        );
    }
}

#[test]
fn html_block_div_invalid_attribute_name_keeps_body_raw() {
    use panache_parser::syntax::SyntaxKind;

    let input = include_str!("fixtures/cases/html_block_div_attr_name_invalid_pandoc/input.md");
    let tree = parse(input, None);
    let block = tree.children().next().unwrap();
    assert_eq!(block.kind(), SyntaxKind::HTML_BLOCK_RAW);
    assert!(
        !block.descendants().any(|child| matches!(
            child.kind(),
            SyntaxKind::HTML_ATTRS | SyntaxKind::STRONG | SyntaxKind::HTML_BLOCK_DIV
        )),
        "a rejected native div must not expose attributes or parse its body as Markdown"
    );
}

#[test]
fn html_block_div_invalid_self_closing_attribute_name_leaves_body_outside() {
    use panache_parser::syntax::SyntaxKind;

    for input in [
        include_str!(
            "fixtures/cases/html_block_div_attr_name_self_closing_trailing_pandoc/input.md"
        ),
        include_str!(
            "fixtures/cases/html_block_div_attr_name_self_closing_multiline_pandoc/input.md"
        ),
        include_str!("fixtures/cases/html_block_div_attr_name_self_closing_close_pandoc/input.md"),
    ] {
        let tree = parse(input, None);
        assert_eq!(tree.text().to_string(), input);
        let block = tree.children().next().unwrap();
        assert_eq!(block.kind(), SyntaxKind::HTML_BLOCK_RAW);
        assert!(
            !block.descendants().any(|child| matches!(
                child.kind(),
                SyntaxKind::HTML_ATTRS | SyntaxKind::STRONG | SyntaxKind::HTML_BLOCK_DIV
            )),
            "a rejected self-closing div must not expose attributes or contain following Markdown"
        );
        assert!(
            tree.children()
                .any(|child| child.kind() == SyntaxKind::PARAGRAPH),
            "following Markdown belongs outside the raw tag"
        );
    }
}

#[test]
fn html_block_div_invalid_self_closing_attribute_name_stops_at_quoted_gt() {
    use panache_parser::syntax::SyntaxKind;

    let input =
        include_str!("fixtures/cases/html_block_div_attr_name_quoted_gt_double_pandoc/input.md");
    let tree = parse(input, None);
    assert_eq!(tree.text().to_string(), input);
    let block = tree.children().next().unwrap();
    assert_eq!(block.kind(), SyntaxKind::HTML_BLOCK_RAW);
    assert_eq!(
        block.text().to_string(),
        &input[..input.find('>').unwrap() + 1]
    );
}

#[test]
fn html_block_div_slash_keeps_following_content_inside() {
    use panache_parser::syntax::SyntaxKind;

    let input = include_str!("fixtures/cases/html_block_div_slash_unclosed_pandoc/input.md");
    let tree = parse(input, None);
    let div = tree.children().next().unwrap();
    assert_eq!(div.kind(), SyntaxKind::HTML_BLOCK_DIV);
    assert!(
        div.children()
            .any(|child| child.kind() == SyntaxKind::PARAGRAPH),
        "the paragraph following <div/> belongs inside the div"
    );
}

#[test]
fn list_restricted_marker_outdent() {
    use panache_parser::syntax::{AstNode, ListItem, Plain};

    let input = include_str!("fixtures/cases/list_restricted_marker_outdent/input.md");
    let tree = parse(input, None);
    let outer_item = tree.descendants().find_map(ListItem::cast).unwrap();
    let trailing = outer_item.syntax().children().last().unwrap();
    let plain = Plain::cast(trailing).expect("the outdented marker belongs to the outer item");
    assert_eq!(plain.syntax().text().to_string().trim(), "2. following");
    run_golden_case("list_restricted_marker_outdent");
}

#[test]
fn list_underindented_fancy_markers_pandoc() {
    use panache_parser::syntax::{AstNode, ListItem, Plain};

    let input = include_str!("fixtures/cases/list_underindented_fancy_markers_pandoc/input.md");
    let tree = parse(input, None);
    for item in tree.descendants().filter_map(ListItem::cast) {
        assert_eq!(
            item.syntax().children().filter_map(Plain::cast).count(),
            1,
            "underindented markers must stay in the item's single plain block"
        );
    }
    run_golden_case("list_underindented_fancy_markers_pandoc");
}

#[test]
fn issue_195_canonical_shape_delta() {
    let once_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("cases")
        .join("issue_195_blockquote_lazy_continuation_shape")
        .join("input.Rmd");
    let canonical_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("tests")
        .join("fixtures")
        .join("cases")
        .join("issue_177_list_blockquote_idempotency")
        .join("expected.Rmd");

    let once_input = fs::read_to_string(once_path).unwrap();
    let canonical_input = fs::read_to_string(canonical_path).unwrap();

    let once_tree = parse(&once_input, None);
    let canonical_tree = parse(&canonical_input, None);

    let once_cst = format!("{:#?}\n", once_tree);
    let canonical_cst = format!("{:#?}\n", canonical_tree);

    assert!(
        once_cst.contains("LINE_PREFIX@417..418 \">\""),
        "expected issue_195 CST to keep shifted continuation marker as a structural token"
    );
    assert!(
        canonical_cst.contains("INLINE_CODE_CONTENT") && canonical_cst.contains("\"env\""),
        "expected canonical CST to retain inline-code content for env"
    );
}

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

golden_test_cases!(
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
    gfm_alert_block_boundaries,
    gfm_task_block_boundaries,
    jupyter_math_multiline_tables,
    jupyter_math_setext,
    jupyter_math_unmatched_dollars,
    jupyter_math_empty,
    jupyter_math_indented_environment,
    jupyter_math_unclosed_fence,
    jupyter_math_consecutive,
    jupyter_math_setext_blank_before_header,
    html_raw_trailing_container_marker_commonmark,
    html_raw_trailing_container_marker_pandoc,
    html_raw_multiline_child_attributes_commonmark,
    html_block_multiline_tag_closer_commonmark,
    html_raw_multiline_child_attributes_pandoc,
    html_raw_attributes_commonmark,
    html_raw_template_commonmark,
    html_raw_attributes_mdsvex,
    html_unclosed_attribute_quote_pandoc,
    html_unclosed_attribute_quote_commonmark,
    html_inline_span_matching_nested_rejected_pandoc,
    html_inline_span_matching_nested_rejected_commonmark,
    html_inline_span_matching_nested_rejected_names_pandoc,
    html_inline_span_matching_nested_rejected_names_commonmark,
    html_inline_span_matching_code_pandoc,
    html_inline_span_matching_code_commonmark,
    html_inline_span_matching_comments_pandoc,
    html_inline_span_matching_comments_commonmark,
    html_inline_span_matching_quoted_raw_pandoc,
    html_inline_span_matching_quoted_raw_commonmark,
    html_inline_span_matching_quoted_native_pandoc,
    html_inline_span_matching_quoted_native_commonmark,
    html_inline_span_matching_processing_instruction_pandoc,
    html_inline_span_matching_processing_instruction_commonmark,
    html_inline_span_matching_escapes_pandoc,
    html_inline_span_matching_escapes_commonmark,
    html_block_div_attr_name_unclosed_same_line_pandoc,
    html_block_div_attr_name_unclosed_same_line_commonmark,
    html_block_div_attr_name_unclosed_multiline_pandoc,
    html_block_div_attr_name_unclosed_multiline_commonmark,
    html_block_div_attr_name_unclosed_blank_pandoc,
    html_block_div_attr_name_unclosed_blank_commonmark,
    html_block_div_attr_name_unclosed_list_pandoc,
    html_block_div_attr_name_unclosed_list_commonmark,
    html_block_div_attr_name_unclosed_blockquote_pandoc,
    html_block_div_attr_name_unclosed_blockquote_commonmark,
    html_block_div_attr_name_unclosed_lazy_pandoc,
    html_block_div_attr_name_unclosed_lazy_commonmark,
    html_block_div_attr_name_unclosed_nested_pandoc,
    html_block_div_attr_name_unclosed_nested_commonmark,
    html_block_div_attr_name_unclosed_unicode_pandoc,
    html_block_div_attr_name_unclosed_unicode_commonmark,
    html_inline_span_attr_name_invalid_pandoc,
    html_inline_span_attr_name_invalid_commonmark,
    html_inline_span_attr_name_entity_pandoc,
    html_inline_span_attr_name_entity_commonmark,
    html_inline_span_attr_name_emphasis_pandoc,
    html_inline_span_attr_name_emphasis_commonmark,
    html_inline_span_attr_name_multiline_pandoc,
    html_inline_span_attr_name_multiline_commonmark,
    html_inline_span_attr_name_list_pandoc,
    html_inline_span_attr_name_list_commonmark,
    html_inline_span_attr_name_blockquote_pandoc,
    html_inline_span_attr_name_blockquote_commonmark,
    html_inline_span_attr_name_unicode_pandoc,
    html_inline_span_attr_name_unicode_commonmark,
    html_inline_span_attr_name_values_pandoc,
    html_inline_span_attr_name_values_commonmark,
    inline_execution,
    adjacent_simple_then_pipe_table_captions,
    alerts,
    alerts_disabled,
    all_punctuation_escapes_commonmark,
    all_punctuation_escapes_pandoc,
    atx_closing_run_and_attributes,
    atx_empty_with_closing_fence,
    atx_heading_in_quoted_list_item_commonmark,
    atx_heading_in_quoted_list_item_pandoc,
    atx_in_lazy_blockquote_paragraph_pandoc,
    atx_in_reduced_marker_lazy_blockquote_pandoc,
    atx_folds_into_lazy_blockquote_no_blank_before_header,
    atx_interrupts_lazy_blockquote_list_no_blank_before_header,
    atx_interrupts_lazy_blockquote_paragraph_commonmark,
    atx_interrupts_lazy_blockquote_paragraph_no_blank_before_header,
    atx_interrupts_reduced_marker_lazy_blockquote_commonmark,
    atx_interrupts_reduced_marker_lazy_blockquote_depth3_commonmark,
    atx_interrupts_reduced_marker_lazy_blockquote_no_blank_before_header,
    atx_interrupts_reduced_marker_lazy_list_no_blank_before_header,
    atx_interrupts_paragraph_commonmark,
    atx_interrupts_paragraph_multimarkdown,
    atx_interrupts_paragraph_no_blank_before_header,
    atx_interrupts_paragraph_pandoc,
    autolink_email_single_char_label_commonmark,
    autolink_strict_validation_commonmark,
    autolink_strict_validation_pandoc,
    bare_uri_autolink_gfm,
    gfm_bare_uri_trailing_delimiters,
    blankline_concatenation,
    blockquote_after_list_commonmark,
    blockquote_after_list_item_commonmark,
    blockquote_definition_later_line_html_div_pandoc,
    blockquote_depth_change,
    blockquote_no_interrupt_def_plain_continuation_pandoc,
    blockquote_fenced_html_blocks_commonmark,
    blockquote_indented_code_continuation,
    blockquote_indented_code_tabs_commonmark,
    blockquote_lazy_continuation_reduced_markers,
    blockquote_lazy_fence_body_commonmark,
    blockquote_lazy_fence_body_deindents_pandoc,
    blockquote_lazy_fence_ends_quoted_list_item_commonmark,
    blockquote_lazy_fence_ends_quoted_list_item_pandoc,
    blockquote_lazy_html_block_deindents_pandoc,
    blockquote_lazy_math_fence_pandoc,
    blockquote_lazy_line_folds_commonmark,
    blockquote_lazy_line_folds_pandoc,
    blockquote_lazy_line_ends_quote_at_backtick_fence_pandoc,
    blockquote_lazy_tilde_fence_ends_quoted_list_item_pandoc,
    blockquote_list_blanks,
    blockquote_list_blockquote,
    blockquote_list_item_first_line_heading_pandoc,
    blockquote_list_item_first_line_hr_pandoc,
    blockquote_list_item_first_line_html_div_multiline_pandoc,
    blockquote_list_item_first_line_html_div_pandoc,
    blockquote_list_lazy_continuation_no_marker,
    blockquote_list_no_marker_closes_commonmark,
    blockquote_list_no_marker_continues_pandoc,
    blockquote_marker_in_code_span_multiline,
    blockquote_marker_in_display_math_multiline,
    blockquote_marker_in_link_text_multiline,
    blockquotes,
    bracket_display_math_commonmark,
    bracket_display_math_in_list_item_pandoc,
    bracket_display_math_pandoc,
    bracketed_spans,
    bookdown,
    bookdown_math_labels_host,
    bookdown_math_labels_nested,
    chunk_options_complex,
    issue_609_chunk_option_expressions,
    code_blocks_executable,
    code_blocks_executable_with_classes,
    code_blocks_explicit_structured,
    code_blocks_raw,
    code_fence_brace_info_commonmark,
    code_fence_brace_info_pandoc,
    code_fence_multiword_info_commonmark,
    code_fence_multiword_info_pandoc,
    code_spans,
    code_spans_unmatched_backtick_run_commonmark,
    code_spans_unmatched_backtick_run_pandoc,
    commonmark_entity_references_preserved,
    commonmark_image_paragraph_no_figure,
    crlf_backslash_hard_break,
    crlf_backslash_hard_break_commonmark,
    crlf_basic,
    crlf_code_blocks,
    crlf_definition_lists,
    crlf_display_math,
    crlf_fenced_divs,
    crlf_headerless_table,
    crlf_horizontal_rules,
    crlf_line_endings,
    crlf_raw_blocks,
    crlf_raw_tex_blocks,
    crlf_yaml_metadata,
    citations,
    citation_narrative_suffix_590,
    citation_bare_not_after_string,
    citation_code_span_link,
    citation_nested_link_url_at,
    citation_prefix_paren_escape_278,
    dedented_fence_closes_list_commonmark,
    dedented_fence_closes_list_pandoc,
    definition_body_code_block_blank_line_pandoc,
    definition_body_pipe_table,
    definition_body_table_caption,
    definition_body_table_nested_containers,
    definition_body_table_no_caption,
    definition_continuation_indent_stripped_pandoc,
    definition_continuation_tab_indent_pandoc,
    definition_list,
    definition_list_bare_marker_pandoc,
    definition_list_blockquote_continuation,
    definition_list_in_list_blockquote,
    definition_list_in_list_item,
    definition_list_in_list_item_declines,
    definition_list_in_list_item_nested,
    definition_list_in_nested_blockquote_pandoc,
    definition_list_inner_list_no_blank,
    definition_list_lazy_marker_in_blockquote_pandoc,
    definition_list_nested_second_term_indent,
    definition_list_nesting,
    definition_list_orphan_marker,
    definition_list_pandoc_bare_leading_list,
    definition_list_pandoc_loose_compact,
    definition_list_wrapping,
    definition_term_trailing_whitespace,
    definition_marker_at_deep_content_col,
    definition_marker_tab_straddle,
    definition_term_not_item_content_continuation,
    definition_term_not_paragraph_continuation_blockquote,
    definition_term_requires_list_indent,
    definition_term_requires_list_indent_blockquote,
    definition_marker_ends_definition_body_block,
    definition_marker_promotes_definition_body_term,
    definition_marker_promotes_definition_body_term_blank_line,
    definition_marker_caption_probe_container_boundary,
    definition_marker_ends_list_item_block,
    definition_term_requires_single_line_block,
    definition_two_blank_lines_detach_term,
    display_math,
    display_math_blank_line_termination,
    display_math_content_on_fence_line,
    display_math_escaped_dollar,
    display_math_long_dollar_runs,
    display_math_trailing_text,
    dollar_display_math_in_list_item,
    double_backslash_math,
    emphasis,
    emphasis_asterisk_flanking_commonmark,
    emphasis_asterisk_flanking_pandoc,
    emphasis_complex,
    emphasis_same_delim_nested_commonmark,
    emphasis_same_delim_nested_pandoc,
    emphasis_skips_raw_html_and_autolink_commonmark,
    emphasis_skips_raw_html_and_autolink_pandoc,
    emphasis_split_runs_commonmark,
    emphasis_split_runs_pandoc,
    emphasis_intraword_underscore_closer,
    emphasis_intraword_underscore_strong_commonmark,
    emphasis_lazy_opener_preference_commonmark,
    emphasis_nested_inlines,
    emphasis_run_split_multiple_of_three_commonmark,
    emphasis_run_split_single_closer_commonmark,
    emphasis_skips_shortcut_reference_link,
    emphasis_underscore_run_5_commonmark,
    empty_list_marker_blank_then_block_commonmark,
    list_dedented_sublist_marker_commonmark,
    empty_list_marker_blank_then_content_commonmark,
    empty_list_marker_blank_then_content_pandoc,
    empty_list_marker_block_then_dedent_commonmark,
    empty_list_marker_block_then_indented_code_commonmark,
    empty_list_marker_empty_blockquote_commonmark,
    equation_attributes,
    equation_attributes_disabled,
    equation_attributes_no_blank_line,
    equation_attributes_single_line,
    escapes,
    fence_closer_scan_ignores_interior_blank_pandoc,
    fence_closer_scan_stops_at_list_item_end_marker_pandoc,
    fence_closer_scan_stops_at_list_item_end_pandoc,
    fence_interrupts_blockquote_paragraph_commonmark,
    fence_interrupts_reduced_marker_lazy_blockquote_commonmark,
    tilde_fence_mid_paragraph_pandoc,
    blockquote_paragraph_tilde_continuation_pandoc,
    blockquote_marker_does_not_interrupt_paragraph_pandoc,
    fenced_code,
    fenced_code_in_definition,
    fenced_code_in_list_blockquote,
    fenced_code_quarto,
    fenced_code_unclosed_commonmark,
    fenced_code_unclosed_pandoc,
    fenced_divs,
    issue_584_fenced_div_trailing_attributes,
    fenced_div_attributes_structured,
    fenced_div_attribute_spacing,
    fenced_div_after_wrapped_list_item,
    fenced_math_in_list_blockquote,
    fenced_div_list_idempotency_setup,
    fenced_div_open_after_list_item_line,
    fenced_div_list_item_nested_div_close,
    fenced_div_indented_close_top_level,
    fenced_div_close_grid_table,
    footnote_body_table_caption,
    footnote_bare_marker_body_heading,
    footnote_bare_marker_body_table,
    footnote_marker_line_blocks,
    list_item_table_first_pipeless,
    list_item_table_under_bare_marker,
    simple_table_in_footnote_stops_at_note_marker,
    simple_table_in_list_item_stops_at_sibling_marker,
    simple_table_in_nested_item_stops_at_band_marker,
    nested_list_band_marker_terminates_item,
    quoted_band_marker_terminates_nested_item,
    quoted_band_marker_past_tolerance_goes_lazy,
    quoted_item_lazy_deeper_quote_marker,
    quoted_item_nested_quote_after_blank,
    pipe_table_in_footnote_stops_at_note_marker,
    pipe_table_in_list_item_stops_at_sibling_marker,
    simple_table_in_div_stops_at_closer,
    simple_table_closer_before_div_closer,
    caption_fence_continuation_before_table,
    caption_under_closed_div_before_table,
    table_caption_in_footnote_stops_at_note_marker,
    table_caption_in_list_item_stops_at_sibling_marker,
    multiline_table_in_div_stops_at_closer,
    multiline_table_stops_at_blockquote_blank,
    footnote_continuation_idempotency,
    footnote_continuation_idempotency_reflow,
    footnote_continuation_indent_stripped_pandoc,
    footnote_continuation_tab_indent_pandoc,
    footnote_def_paragraph,
    footnote_definition_list,
    footnote_definition_in_list_item,
    footnote_fenced_code_indent,
    footnote_paragraph_no_list_interrupt,
    footnote_ref_in_footnote_def_is_text,
    footnote_with_blockquote,
    four_space_rule_continuation_2sp,
    four_space_rule_continuation_2sp_default,
    four_space_rule_continuation_4sp,
    four_space_rule_nested_2sp,
    four_space_rule_nested_4sp,
    four_space_rule_ordered_4sp,
    attribute_escaped_space_gap_pandoc,
    four_space_rule_wide_marker,
    hard_break_backslash_gfm,
    hard_break_backslash_whitespace_commonmark,
    hard_break_backslash_whitespace_pandoc,
    headings,
    heading_attributes_gated_commonmark,
    heading_attributes_gated_pandoc,
    heading_closing_run_commonmark,
    heading_closing_run_pandoc,
    heading_trailing_backslash_commonmark,
    heading_trailing_backslash_pandoc,
    hr_as_list_item_content_commonmark,
    hr_as_list_item_content_pandoc,
    hr_closes_list_commonmark,
    hr_closes_list_pandoc,
    hr_interrupts_lazy_blockquote_paragraph_commonmark,
    hr_interrupts_lazy_blockquote_paragraph_pandoc,
    hr_interrupts_reduced_marker_lazy_blockquote_commonmark,
    setext_headings,
    setext_after_setext_multiline_paragraph_pandoc,
    setext_heading_in_list_item_commonmark,
    setext_heading_in_quoted_list_item_commonmark,
    setext_heading_in_quoted_list_item_pandoc,
    setext_mid_paragraph_no_blank_before_header,
    setext_multiline_commonmark,
    setext_multiline_pandoc,
    setext_heading_inside_blockquote_commonmark,
    setext_heading_inside_blockquote_pandoc,
    setext_underline_crosses_blockquote_commonmark,
    setext_underline_crosses_blockquote_pandoc,
    setext_underline_deeper_blockquote_commonmark,
    setext_underline_deeper_blockquote_pandoc,
    setext_underline_opens_blockquote_commonmark,
    setext_underline_opens_blockquote_pandoc,
    setext_underline_caps_nested_blockquote_commonmark,
    setext_underline_caps_nested_blockquote_pandoc,
    setext_underline_caps_triple_blockquote_pandoc,
    setext_underline_caps_inner_blockquote_pandoc,
    setext_underline_caps_to_own_depth_pandoc,
    setext_underline_full_depth_blockquote_commonmark,
    blockquote_depth_cap_declines_below_blockquote_rank_pandoc,
    setext_short_underline_commonmark,
    setext_short_underline_pandoc,
    setext_text_thematic_break_commonmark,
    setext_text_thematic_break_pandoc,
    thematic_break_interrupts_paragraph_commonmark,
    thematic_break_interrupts_paragraph_pandoc,
    trailing_backslash_ends_block_commonmark,
    trailing_backslash_ends_block_pandoc,
    headerless_table,
    multiline_table_single_col_code_fence,
    horizontal_rules,
    html_block,
    html_block_button_inline_block_commonmark,
    html_block_button_inline_block_pandoc,
    html_block_article_indented_close_commonmark,
    html_block_article_indented_close_pandoc,
    html_block_article_leading_indent_commonmark,
    html_block_article_leading_indent_pandoc,
    html_block_commonmark_type6_type7_commonmark,
    html_block_commonmark_type6_type7_pandoc,
    html_block_comment_before_multiline_blocks,
    html_block_comment_before_unfinished_quote_fence,
    html_block_comment_before_fenced_code,
    html_block_before_sibling_fenced_div,
    html_block_comment_in_list_blockquote,
    html_block_consecutive_comments_in_quoted_list,
    html_block_comment_trailing_softbreak_commonmark,
    html_block_comment_trailing_softbreak_pandoc,
    html_block_comment_trailing_split_commonmark,
    html_block_comment_trailing_split_pandoc,
    html_block_comment_trailing_split_blockquote_pandoc,
    html_block_comment_trailing_split_list_item_commonmark,
    html_block_comment_trailing_split_list_item_pandoc,
    html_block_comment_multiline_trailing_split_pandoc,
    html_block_comment_multiline_trailing_split_blockquote_pandoc,
    html_block_pi_trailing_split_pandoc,
    html_block_pi_trailing_split_blockquote_pandoc,
    html_block_dialog_inline_commonmark,
    html_block_dialog_inline_pandoc,
    html_block_in_quoted_list_item_pandoc,
    html_block_ends_with_list_item_commonmark,
    html_block_on_list_marker_line_commonmark,
    html_block_dedented_paragraph_commonmark,
    html_block_in_nested_list_item_commonmark,
    html_block_div_nested_list_item_pandoc,
    html_block_indented_style_commonmark,
    html_block_indented_style_pandoc,
    html_block_div_butted_close_commonmark,
    html_block_div_butted_close_pandoc,
    html_block_div_close_standalone_commonmark,
    html_block_div_close_standalone_pandoc,
    html_block_div_empty_commonmark,
    html_block_div_empty_pandoc,
    html_block_div_fenced_div_body_commonmark,
    html_block_div_fenced_div_body_pandoc,
    html_block_div_inner_blocks_commonmark,
    html_block_div_inner_blocks_pandoc,
    html_block_div_inter_tag_text_commonmark,
    html_block_div_inter_tag_text_pandoc,
    html_block_div_inter_tag_no_space_commonmark,
    html_block_div_inter_tag_no_space_pandoc,
    html_block_comment_trailing_softbreak_fenced_div_commonmark,
    html_block_comment_trailing_softbreak_fenced_div_pandoc,
    html_block_comment_trailing_softbreak_blockquote_commonmark,
    html_block_comment_trailing_softbreak_blockquote_pandoc,
    html_block_comment_definition_body_trailing_softbreak_commonmark,
    html_block_comment_definition_body_trailing_softbreak_pandoc,
    html_block_div_definition_body_commonmark,
    html_block_div_definition_body_pandoc,
    html_block_div_definition_body_multiline_commonmark,
    html_block_div_definition_body_multiline_pandoc,
    html_block_div_definition_body_later_line_commonmark,
    html_block_div_definition_body_later_line_pandoc,
    html_block_div_definition_body_later_line_unclosed_commonmark,
    html_block_div_definition_body_later_line_unclosed_pandoc,
    html_block_div_footnote_body_gfm,
    html_block_div_footnote_body_pandoc,
    html_block_div_blockquote_depth_2_commonmark,
    html_block_div_blockquote_depth_2_pandoc,
    html_block_div_blockquote_messy_commonmark,
    html_block_div_blockquote_messy_pandoc,
    html_block_div_blockquote_multiline_open_commonmark,
    html_block_div_blockquote_multiline_open_pandoc,
    html_block_div_blockquote_multiline_open_trailing_commonmark,
    html_block_div_blockquote_multiline_open_trailing_pandoc,
    html_block_div_blockquote_multiline_same_line_close_commonmark,
    html_block_div_blockquote_multiline_same_line_close_pandoc,
    html_block_div_blockquote_multiline_trailing_close_text_commonmark,
    html_block_div_blockquote_multiline_trailing_close_text_pandoc,
    html_block_div_blockquote_nested_blocks_commonmark,
    html_block_div_blockquote_nested_blocks_pandoc,
    html_block_div_blockquote_same_line_commonmark,
    html_block_div_blockquote_same_line_pandoc,
    html_block_div_inside_blockquote_commonmark,
    html_block_div_inside_blockquote_pandoc,
    html_block_div_multiline_open_pandoc,
    html_block_div_multiline_open_trailing_commonmark,
    html_block_div_multiline_open_trailing_pandoc,
    html_block_div_multiline_same_line_close_commonmark,
    html_block_div_multiline_same_line_close_pandoc,
    html_block_div_multiline_trailing_close_text_commonmark,
    html_block_div_multiline_trailing_close_text_pandoc,
    html_block_div_nested_commonmark,
    html_block_div_nested_pandoc,
    html_block_div_nested_trailing_commonmark,
    html_block_div_nested_trailing_pandoc,
    html_block_div_attr_name_quoted_gt_double_commonmark,
    html_block_div_attr_name_quoted_gt_double_pandoc,
    html_block_div_attr_name_quoted_gt_single_commonmark,
    html_block_div_attr_name_quoted_gt_single_pandoc,
    html_block_div_attr_name_quoted_gt_multiline_commonmark,
    html_block_div_attr_name_quoted_gt_multiline_pandoc,
    html_block_div_attr_name_quoted_gt_blockquote_commonmark,
    html_block_div_attr_name_quoted_gt_blockquote_pandoc,
    html_block_div_attr_name_quoted_gt_list_commonmark,
    html_block_div_attr_name_quoted_gt_list_pandoc,
    html_block_div_attr_name_quoted_gt_close_commonmark,
    html_block_div_attr_name_quoted_gt_close_pandoc,
    html_block_div_attr_name_quoted_gt_matched_commonmark,
    html_block_div_attr_name_quoted_gt_matched_pandoc,
    html_block_div_attr_name_quoted_gt_native_commonmark,
    html_block_div_attr_name_quoted_gt_native_pandoc,
    html_block_div_attr_name_invalid_commonmark,
    html_block_div_attr_name_self_closing_commonmark,
    html_block_div_attr_name_self_closing_pandoc,
    html_block_div_attr_name_self_closing_trailing_commonmark,
    html_block_div_attr_name_self_closing_trailing_pandoc,
    html_block_div_attr_name_self_closing_multiline_commonmark,
    html_block_div_attr_name_self_closing_multiline_pandoc,
    html_block_div_attr_name_self_closing_blockquote_commonmark,
    html_block_div_attr_name_self_closing_blockquote_pandoc,
    html_block_div_attr_name_self_closing_list_commonmark,
    html_block_div_attr_name_self_closing_list_pandoc,
    html_block_div_attr_name_self_closing_close_commonmark,
    html_block_div_attr_name_self_closing_close_pandoc,
    html_block_div_attr_name_invalid_pandoc,
    html_block_div_attr_name_multiline_commonmark,
    html_block_div_attr_name_multiline_pandoc,
    html_block_div_attr_name_nested_commonmark,
    html_block_div_attr_name_nested_pandoc,
    html_block_div_attr_name_blockquote_commonmark,
    html_block_div_attr_name_blockquote_pandoc,
    html_block_div_attr_name_quoted_list_commonmark,
    html_block_div_attr_name_quoted_list_pandoc,
    html_block_div_attr_name_list_commonmark,
    html_block_div_attr_name_list_pandoc,
    html_block_div_attr_name_trailing_commonmark,
    html_block_div_attr_name_trailing_pandoc,
    html_block_div_attr_name_ascii_commonmark,
    html_block_div_attr_name_ascii_pandoc,
    html_block_div_attr_name_valid_commonmark,
    html_block_div_attr_name_valid_pandoc,
    html_block_div_attr_name_unicode_commonmark,
    html_block_div_attr_name_unicode_pandoc,
    html_block_div_slash_unclosed_commonmark,
    html_block_div_slash_unclosed_pandoc,
    html_block_div_slash_matched_commonmark,
    html_block_div_slash_matched_pandoc,
    html_block_div_slash_nested_commonmark,
    html_block_div_slash_nested_pandoc,
    html_block_div_slash_blockquote_commonmark,
    html_block_div_slash_blockquote_pandoc,
    html_block_div_slash_list_commonmark,
    html_block_div_slash_list_pandoc,
    html_block_div_slash_multiline_commonmark,
    html_block_div_slash_multiline_pandoc,
    html_block_div_slash_spaced_commonmark,
    html_block_div_slash_spaced_pandoc,
    html_block_div_same_line_commonmark,
    html_block_div_same_line_pandoc,
    html_block_div_same_line_trailing_commonmark,
    html_block_div_same_line_trailing_pandoc,
    html_block_div_trailing_close_commonmark,
    html_block_div_trailing_close_pandoc,
    html_block_div_trailing_open_commonmark,
    html_block_div_trailing_open_pandoc,
    html_block_div_unclosed_commonmark,
    html_block_div_unclosed_pandoc,
    html_block_div_uppercase_pandoc,
    html_block_div_with_id_commonmark,
    html_block_div_with_id_pandoc,
    html_block_doctype_commonmark,
    html_block_embed_void_commonmark,
    html_block_embed_void_pandoc,
    html_block_doctype_lowercase_commonmark,
    html_block_doctype_lowercase_pandoc,
    html_block_doctype_pandoc,
    html_block_form_blockquote_multiline_same_line_close_commonmark,
    html_block_form_blockquote_multiline_same_line_close_pandoc,
    html_block_form_multiline_same_line_close_commonmark,
    html_block_form_multiline_same_line_close_pandoc,
    html_block_incomplete_open_commonmark,
    html_block_incomplete_open_pandoc,
    html_block_matched_pair_inter_tag_text_commonmark,
    html_block_matched_pair_inter_tag_text_pandoc,
    html_block_multiline_embed_open_commonmark,
    html_block_multiline_embed_open_pandoc,
    html_block_p_close_standalone_commonmark,
    html_block_p_close_standalone_pandoc,
    html_block_paragraph_demote_strict_commonmark,
    html_block_paragraph_demote_strict_pandoc,
    html_block_paragraph_demote_div_pandoc,
    html_block_paragraph_then_pi_commonmark,
    html_block_paragraph_then_pi_pandoc,
    html_block_paragraph_then_script_close_commonmark,
    html_block_paragraph_then_script_close_pandoc,
    html_block_paragraph_then_script_mathtex_open_commonmark,
    html_block_paragraph_then_script_mathtex_open_pandoc,
    html_block_paragraph_then_style_commonmark,
    html_block_paragraph_then_style_pandoc,
    html_block_pre_close_standalone_commonmark,
    html_block_pre_close_standalone_pandoc,
    html_block_pre_close_tag_inline_commonmark,
    html_block_raw_comment_commonmark,
    html_block_raw_comment_pandoc,
    html_block_raw_pre_commonmark,
    html_block_raw_pre_pandoc,
    html_block_raw_pre_blockquote_commonmark,
    html_block_raw_pre_blockquote_pandoc,
    html_block_standalone_close_pair_commonmark,
    html_block_standalone_close_pair_pandoc,
    html_block_standalone_void_pair_commonmark,
    html_block_standalone_void_pair_pandoc,
    html_block_void_strict_block_tags_commonmark,
    html_block_void_strict_block_tags_pandoc,
    html_block_blockquote_standalone_close_pair_commonmark,
    html_block_blockquote_standalone_close_pair_pandoc,
    html_block_inline_block_blockquote_commonmark,
    html_block_inline_block_blockquote_pandoc,
    html_block_inline_block_blockquote_messy_commonmark,
    html_block_inline_block_blockquote_messy_pandoc,
    html_block_inline_block_blockquote_same_line_commonmark,
    html_block_inline_block_blockquote_same_line_pandoc,
    html_block_strict_block_blockquote_commonmark,
    html_block_strict_block_blockquote_pandoc,
    html_block_strict_block_blockquote_messy_commonmark,
    html_block_strict_block_blockquote_messy_pandoc,
    html_block_strict_block_blockquote_same_line_commonmark,
    html_block_strict_block_blockquote_same_line_pandoc,
    html_block_section_blockquote_multiline_open_commonmark,
    html_block_section_blockquote_multiline_open_pandoc,
    html_block_section_blockquote_open_trailing_commonmark,
    html_block_section_blockquote_open_trailing_pandoc,
    html_block_section_open_trailing_commonmark,
    html_block_section_open_trailing_pandoc,
    html_block_section_open_trailing_heading_commonmark,
    html_block_section_open_trailing_heading_pandoc,
    html_block_strict_block_inner_lift_commonmark,
    html_block_strict_block_inner_lift_pandoc,
    html_block_strict_block_lift_shapes_commonmark,
    html_block_strict_block_lift_shapes_pandoc,
    html_block_strict_block_multiline_open_commonmark,
    html_block_strict_block_multiline_open_pandoc,
    html_block_video_close_standalone_commonmark,
    html_block_video_close_standalone_pandoc,
    html_block_video_matched_pair_commonmark,
    html_block_video_matched_pair_pandoc,
    html_block_video_source_fallback_pandoc,
    html_block_video_uppercase_commonmark,
    html_block_video_uppercase_pandoc,
    html_inline_span_with_id_commonmark,
    html_inline_span_with_id_pandoc,
    html_comment_after_paragraph_commonmark,
    html_comment_after_paragraph_pandoc,
    ignore_directives,
    implicit_figure_promotion,
    images,
    indented_code,
    indented_code_after_atx_heading_commonmark,
    indented_code_after_atx_heading_pandoc,
    indented_code_after_fenced_code_pandoc,
    indented_code_mixed_tab_space,
    inline_html_basic_commonmark,
    inline_link_code_span_precedence,
    inline_link_dest_angle_brackets_with_parens,
    inline_link_dest_strict_commonmark,
    link_destination_structure,
    inline_link_dest_strict_pandoc,
    inline_code,
    inline_code_attributes_lossless,
    inline_footnotes,
    inline_footnote_followed_by_bracket,
    inline_math,
    inline_math_multiline_dollars,
    inline_math_multiline_dollars_gfm,
    inline_math_operators,
    issue_632_inline_math_delimiter,
    math_definition_colon,
    blockquote_list_item_grid_table_rowspan,
    grid_table,
    grid_table_mixed_blocks_pandoc,
    grid_table_decomposed_hangul,
    grid_table_in_list_blockquote,
    grid_table_indented_is_paragraph,
    grid_table_rowspan_hybrid_sep,
    grid_table_rowspan_partial_separator,
    grid_table_nordics,
    grid_table_planets,
    latex_environment,
    lazy_continuation_deep,
    leading_blanklines,
    line_block_continuation_line,
    line_block_indented_marker_continues,
    line_block_on_list_marker_line,
    line_block_in_list_blockquote,
    line_block_in_list_item_lazy_pipe_line,
    line_blocks,
    line_ending_crlf,
    line_ending_lf,
    gfm_image_inside_link_text,
    gfm_inline_image,
    image_inside_link_text_pandoc,
    link_in_link_reference_commonmark,
    link_inside_link_text_commonmark,
    link_inside_link_text_pandoc,
    link_inside_reference_link_text_pandoc,
    link_text_skips_autolink_commonmark,
    link_text_skips_autolink_pandoc,
    link_text_skips_raw_html_commonmark,
    link_text_skips_raw_html_pandoc,
    links,
    list_continuation_indent_stripped_pandoc,
    list_continuation_tab_indent_pandoc,
    list_deep_marker_no_blank_is_lazy,
    list_deep_ordered_nests_at_content_column_commonmark,
    list_gobble_chain_lazy_continuation,
    list_interrupts_paragraph_commonmark,
    list_interrupts_paragraph_pandoc,
    list_item_bare_marker_empty_commonmark,
    list_item_bare_task_checkbox_is_text,
    list_item_blank_line_inside,
    list_item_blank_then_refdef_commonmark,
    list_item_blockquote_internal_blank_commonmark,
    list_item_blockquote_nested_list_issue_292,
    list_item_empty_marker_indented_code_next_line,
    list_item_empty_marker_setext_blocked_commonmark,
    list_item_fence_after_text_pandoc,
    list_item_overindented_fence_interrupts_commonmark,
    list_item_overindented_fence_is_lazy_pandoc,
    list_item_empty_marker_paragraph_commonmark,
    list_item_ordered_paragraph_continuation_commonmark,
    list_item_ordered_list_after_heading_commonmark,
    list_item_fenced_code_first_line_commonmark,
    list_item_fenced_div_marker_line_pandoc,
    list_item_fenced_div_marker_line_unclosed_pandoc,
    list_item_grid_table_caption_after_pandoc,
    list_item_grid_table_continuation_blank_pandoc,
    list_item_grid_table_marker_line_pandoc,
    list_item_html_div_multiline_open_commonmark,
    list_item_lazy_line_needs_paragraph_commonmark,
    list_item_lazy_checkbox_paragraph_gfm,
    list_item_lazy_unicode_whitespace_commonmark,
    list_item_html_div_multiline_open_pandoc,
    list_item_html_div_multiline_para_commonmark,
    list_item_html_div_multiline_para_pandoc,
    list_item_html_div_unclosed_commonmark,
    list_item_html_div_unclosed_pandoc,
    list_item_html_div_same_line_commonmark,
    list_item_html_div_same_line_pandoc,
    list_item_html_div_same_line_trailing_commonmark,
    list_item_html_div_same_line_trailing_pandoc,
    list_item_html_div_tab_indent_commonmark,
    list_item_html_div_tab_indent_pandoc,
    list_item_html_pre_multiline_commonmark,
    list_item_html_pre_multiline_pandoc,
    list_item_html_pre_tab_indent_commonmark,
    list_item_html_pre_tab_indent_pandoc,
    list_item_html_section_multiline_commonmark,
    list_item_html_section_multiline_pandoc,
    list_item_indented_code,
    list_item_indented_code_marker_line_partial_overflow,
    list_item_indented_code_tabs_commonmark,
    list_item_pipe_table_caption_after_pandoc,
    list_item_pipe_table_caption_before,
    list_item_pipe_table_caption_keyword_after_pandoc,
    list_item_pipe_table_continuation_blank_pandoc,
    list_item_pipe_table_marker_line_blockquote_pandoc,
    list_item_pipe_table_marker_line_no_separator_pandoc,
    list_item_pipe_table_marker_line_pandoc,
    list_item_simple_table_self_indent_pandoc,
    list_item_task_checkbox_refdef_is_link,
    overindented_fence_after_paragraph_is_lazy_pandoc,
    ordered_marker_pipe_table_line_pandoc,
    ordered_marker_pipe_table_line_no_separator_pandoc,
    list_alpha_roman_continuation_pandoc,
    list_item_blockquote_inner_list,
    list_item_lazy_blockquote_marker_commonmark,
    list_item_lazy_blockquote_marker_pandoc,
    list_item_same_line_blockquote_marker_commonmark,
    list_item_same_line_blockquote_marker_pandoc,
    list_bullet_outdent_after_blank_no_outer_list,
    list_marker_indent_4_below_content_col,
    list_empty_marker_indent_four_past_content_col,
    list_orphan_indent4_marker_after_blank_becomes_codeblock,
    list_ordered_marker_at_content_col_nests,
    list_mixed_bullets_commonmark,
    list_mixed_bullets_pandoc,
    list_nested_same_line_marker_commonmark,
    list_nested_same_line_marker_pandoc,
    lists_bullet,
    lists_code,
    lists_example,
    lists_example_delimiters,
    lists_example_reset,
    lists_example_reset_3_10,
    lists_example_reset_disabled,
    lists_fancy,
    lists_fancy_uppercase_roman_period_pandoc,
    lists_nested,
    lists_ordered,
    lists_task,
    lists_wrapping_nested,
    lists_wrapping_simple,
    math_left_right,
    math_optional_arguments,
    math_scripts,
    vitepress_containers,
    vitepress_container_nesting,
    vitepress_container_boundaries,
    vitepress_alerts,
    vitepress_quoted_fences,
    vitepress_container_regressions,
    vitepress_heading_regressions,
    vitepress_snippets,
    vitepress_toc,
    myst_directive_basic,
    myst_directive_arg_options,
    myst_directive_options_no_blank,
    myst_directive_colon_fence,
    myst_directive_nested,
    myst_directive_unknown,
    myst_directive_code_fences,
    myst_directive_html_closer,
    myst_directive_outer_closer,
    myst_directive_vs_codeblock,
    myst_directive_disabled,
    myst_directive_code_verbatim,
    myst_directive_math_verbatim,
    myst_directive_toctree,
    myst_directive_verbatim_inner_fence,
    myst_role_basic,
    myst_role_double_backtick,
    myst_role_disabled,
    myst_target,
    myst_comment,
    myst_block_break,
    myst_frontmatter,
    myst_substitution,
    nested_list_item_hr_heading,
    ordered_marker_max_digits_commonmark,
    ordered_marker_max_digits_pandoc,
    ordered_paren_marker_decimal_commonmark,
    issue_557_headerless_table_before_paragraph,
    multiline_table_basic,
    multiline_table_caption,
    multiline_table_caption_after,
    multiline_table_headerless,
    multiline_table_headerless_single_column,
    multiline_table_headerless_single_column_doc_start,
    multiline_table_headerless_single_column_no_closer,
    multiline_table_in_list_blockquote,
    multiline_table_one_dash_not_a_table,
    multiline_table_two_dash_full_width,
    multiline_table_two_dash_headerless_single_column,
    multiline_table_caption_in_blockquote,
    multiline_table_inline_formatting,
    multiline_table_no_blank_rows,
    mmd_title_block,
    mmd_link_attributes,
    mmd_link_attributes_disabled,
    native_span_html_attrs_commonmark,
    nested_headings_in_containers,
    nested_list_blank_between_outer_items_commonmark,
    multiline_table_single_row,
    mmd_header_identifiers,
    pandoc_title_block,
    paragraph_continuation,
    paragraph_leading_whitespace,
    paragraph_plain_mixed,
    paragraph_wrapping,
    paragraphs,
    pipe_table,
    pipe_table_literal_pipes,
    pipe_table_disabled_code_attributes,
    pipe_table_caption_attribute,
    pipe_table_caption_before_in_blockquote,
    pipe_table_caption_before_in_blockquote_commonmark,
    pipe_table_caption_after_in_blockquote,
    pipe_table_caption_multiline_in_blockquote,
    pipe_table_in_list_blockquote,
    pipe_table_unicode,
    pipe_table_without_body_rows_pandoc,
    pipe_table_caps_nested_blockquote_pandoc,
    pipe_table_caps_nested_blockquote_commonmark,
    plain_continuation_edge_cases,
    pymdownx_details,
    python_markdown_admonitions,
    quarto_code_blocks,
    quarto_hashpipe,
    quarto_hashpipe_list_item,
    quarto_shortcodes,
    quoted_para_in_list_item_stops_at_html_closer,
    quoted_table_in_list_item_stops_at_html_closer,
    raw_blocks,
    raw_inline_format_attr,
    raw_tex_math_environment_pandoc,
    raw_tex_commands,
    refdef_after_list_item_line,
    reference_definition_attached_title_commonmark,
    reference_definition_attached_title_pandoc,
    reference_definition_inside_blockquote,
    reference_definition_label_with_escaped_bracket,
    reference_definition_multiline_destination,
    reference_definition_multiline_label,
    reference_definition_no_interrupt_paragraph,
    reference_definition_structured_url_title,
    setext_vs_reference_definition_commonmark,
    setext_vs_reference_definition_pandoc,
    reference_footnotes,
    reference_images,
    reference_link_code_span_precedence,
    reference_links,
    spaced_reference_links,
    unresolved_collapsed_reference_pandoc,
    unresolved_full_reference_pandoc,
    unresolved_image_reference_pandoc,
    unresolved_reference_intraword_underscore_pandoc,
    unresolved_shortcut_reference_pandoc,
    bug_2_emphasis_crosses_brackets_pandoc,
    rmarkdown_math,
    simple_table,
    simple_table_header_closer_requires_rows,
    simple_table_header_with_closer,
    simple_table_headerless_multi_column_no_closer,
    simple_table_headerless_single_column,
    simple_table_headerless_single_column_no_closer,
    simple_table_in_list_blockquote,
    simple_table_wide_cell,
    standardize_bullets,
    svelte_block,
    svelte_template,
    subscript_unclosed_double_tilde_pandoc,
    sentence_wrap_basic,
    sentence_wrap_abbreviations,
    sentence_wrap_contextual_abbrev,
    sentence_wrap_lang_metadata,
    sentence_wrap_list_blockquote,
    sentence_wrap_lazy_continuation,
    sentence_wrap_links_figures,
    sentence_wrap_lists,
    sentence_wrap_ellipsis,
    sentence_wrap_inline_code_sentence_end,
    sentence_wrap_quote_multisentence,
    sentence_wrap_inline_code_question,
    sentence_wrap_table_caption,
    table_caption_close_fence_after,
    table_separator_tokens,
    table_with_caption,
    tables_adjacent,
    tables_in_divs,
    tab_handling,
    tab_preserve,
    trailing_blanklines,
    umlauts,
    unicode,
    issue_164_unicode_autolink_panic,
    issue_174_blockquote_list_reorder_losslessness,
    issue_175_native_span_unicode_panic,
    issue_186_list_blockquote_lazy_idempotency,
    issue_195_blockquote_lazy_continuation_shape,
    issue_197_gfm_non_idempotent_bare_uri_escape,
    issue_209_definition_list_blockquote_continuation,
    issue_224_simple_table_short_header_losslessness,
    issue_235_gfm_bare_uri_in_link_text,
    issue_249_indented_paragraph_line_atx_shape,
    issue_310_blockquote_flush_fenced_div_pandoc,
    issue_314_advance_columns_multibyte,
    issue_336_gfm_strong_colon_bare_uri,
    issue_398_headerless_multiline_dash_closer,
    drifted_sibling_marker_after_blank_line,
    multiline_table_blank_after_opener,
    multiline_table_spaced_top_border,
    simple_table_stops_at_div_closer_in_quote,
    single_column_table_needs_closer_before_div_closer,
    issue_467_attribute_unnumbered_shorthand,
    issue_551_nested_list_div_closer,
    writer_autolinks,
    writer_blockquote_not,
    writer_definition_lists_multiblock,
    writer_headers,
    writer_html_blocks,
    writer_paragraphs,
    writer_indented_code_escapes,
    wikilinks_after_pipe_basic,
    wikilinks_before_pipe_basic,
    wikilinks_image,
    wikilinks_edge_cases,
    wikilinks_disabled,
    wikilinks_both_enabled,
    yaml_metadata,
    yaml_metadata_dots_closer,
    yaml_metadata_embedded_subtree,
    yaml_metadata_indent_below_code_threshold_pandoc,
    yaml_metadata_indented_delimiters_gfm,
    yaml_metadata_indented_delimiters_pandoc,
    yaml_metadata_mid_document_gfm,
    yaml_metadata_nonmapping_mid_document,
    yaml_metadata_nonmapping_sequence,
    yaml_metadata_normalization,
    yaml_metadata_opening_blank_not_metadata,
    hugo_quoted_heading_shortcode,
    hugo_adjacent_quoted_shortcodes,
    hugo_multiline_shortcode_destinations,
    hugo_quoted_list_shortcode_whitespace,
    hugo_task_heading_shortcode,
    hugo_task_prose_preserve,
    hugo_leading_definition_shortcode,
    hugo,
    hugo_definition_html_comments,
    hugo_definition_table,
    hugo_definition_shortcode,
    hugo_definition_marker_multiline,
    hugo_definition_continuation_multiline,
    hugo_paired_setext_body,
    hugo_link_labels,
    hugo_setext_multiline,
    hugo_incomplete_heading,
    hugo_incomplete_heading_nested,
    hugo_strikeout_multiline,
    hugo_strikeout_shortcode_delimiters,
    hugo_bare_uri_shortcodes,
    hugo_initial_inline_shortcode,
);
