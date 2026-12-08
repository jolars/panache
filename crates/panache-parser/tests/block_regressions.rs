use panache_parser::parser::{
    Edit, Parser, ReparseStrategy, diff_edit, parse_and_collect_refdefs, parse_with_errors,
    parse_with_refdefs_and_errors, reparse, reparse_with_cost_guards,
};
use panache_parser::syntax::SyntaxKind as K;
use panache_parser::{Dialect, Flavor, ParserOptions, SyntaxNode};
use rowan::ast::AstNode;

fn check(input: &str, options: &ParserOptions) -> SyntaxNode {
    let tree = Parser::new(input, options).parse();
    assert_eq!(tree.text(), input);
    tree
}

fn check_fragment(input: &str, options: &ParserOptions) -> SyntaxNode {
    let tree = Parser::new_fragment(input, options).parse();
    assert_eq!(tree.text(), input);
    tree
}

#[test]
fn commonmark_reference_definition_obeys_ordered_list_interruption_rules() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    for (tail, expected) in [
        ("2. y\n", K::PARAGRAPH),
        ("3) y\n", K::PARAGRAPH),
        ("1.\n", K::PARAGRAPH),
        ("1. y\n", K::LIST),
        ("\n2. y\n", K::LIST),
    ] {
        let tree = check(&format!("[x]: /u\n{tail}"), &options);
        assert_eq!(tree.first_child().unwrap().kind(), K::REFERENCE_DEFINITION);
        assert_eq!(tree.last_child().unwrap().kind(), expected, "{tail:?}");
    }
}

#[test]
fn commonmark_quote_references_resolve_across_tab_indentation() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    for (definition, destination) in [
        (">\t[ref]: /url", "/url"),
        ("> [ref]:\n\t***", "***"),
        ("> [ref]:\n>     ---", "---"),
    ] {
        let tree = check(&format!("{definition}\n\n[ref]\n"), &options);
        let quote = tree.first_child().unwrap();
        let url = quote
            .children()
            .find(|node| node.kind() == K::REFERENCE_DEFINITION)
            .and_then(|node| node.children().find(|node| node.kind() == K::REFERENCE_URL))
            .expect("reference destination in the quote");
        assert_eq!(url.text(), destination);
        assert!(
            tree.last_child()
                .unwrap()
                .children()
                .any(|node| node.kind() == K::LINK)
        );
    }

    let tree = check("> [ref]:\n>\t***\n\n[ref]\n", &options);
    assert!(
        !tree
            .descendants()
            .any(|node| node.kind() == K::REFERENCE_DEFINITION)
    );
}

#[test]
fn pandoc_quoted_list_prefers_html_to_a_definition_term() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    let tree = check("> -\t<hr>\n>      ~ details\n", &options);
    let item = tree
        .descendants()
        .find(|node| node.kind() == K::LIST_ITEM)
        .unwrap();
    assert!(
        item.children()
            .any(|node| matches!(node.kind(), K::HTML_BLOCK | K::HTML_BLOCK_RAW))
    );
    assert!(
        !item
            .children()
            .any(|node| node.kind() == K::DEFINITION_LIST)
    );
}

#[test]
fn pandoc_lazy_fenced_div_after_a_quoted_bare_item() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    let tree = check("> -  \n    ::: {.note}\n    Content\n    :::\n", &options);
    let item = tree
        .descendants()
        .find(|node| node.kind() == K::LIST_ITEM)
        .unwrap();
    let div = item
        .children()
        .find(|node| node.kind() == K::FENCED_DIV)
        .expect("div in the quoted list item");
    assert!(
        div.children().any(|node| node.kind() == K::DIV_FENCE_CLOSE),
        "{tree:#?}"
    );
}

#[test]
fn pandoc_lazy_indented_setext_underline_in_a_nested_quote() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    let tree = check("> > > > Inner\n> > >\n> > Section\n> >  ---\n", &options);
    let heading = tree
        .descendants()
        .find(|node| node.kind() == K::HEADING)
        .unwrap();
    assert_eq!(
        heading
            .ancestors()
            .filter(|node| node.kind() == K::BLOCK_QUOTE)
            .count(),
        3
    );
}

#[test]
fn pandoc_unmarked_quote_heading_after_reference() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    for line in ["    # Beta\n", ">     # Beta\n", "> > # Beta\n"] {
        let tree = check(&format!("> > [ref]: /url\n{line}"), &options);
        let heading = tree
            .descendants()
            .find(|node| node.kind() == K::HEADING)
            .expect("an ATX heading inside both quotes");
        assert_eq!(
            heading
                .ancestors()
                .filter(|n| n.kind() == K::BLOCK_QUOTE)
                .count(),
            2,
        );
    }

    let tree = check("> > [ref]: /url\n\n    # Beta\n", &options);
    assert_eq!(tree.children().last().unwrap().kind(), K::CODE_BLOCK);
}

#[test]
fn pandoc_unmarked_quote_verbatim_after_fence() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    let raw = "\\begin{verbatim}\nx\n\\end{verbatim}\n";
    for (separator, owner) in [("", K::BLOCK_QUOTE), ("\n", K::DOCUMENT)] {
        let tree = check(&format!("> ~~~\n> raw\n> ~~~\n{separator}{raw}"), &options);
        let block = tree
            .descendants()
            .find(|node| node.kind() == K::TEX_BLOCK)
            .expect("a raw TeX block");
        assert_eq!(block.parent().unwrap().kind(), owner);
        assert_eq!(block.text(), raw);
    }
}

#[test]
fn pandoc_nested_list_tab_after_marked_blank() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    for (indent, item_depth) in [("\t", 2), ("    ", 2), ("  ", 1)] {
        let tree = check(
            &format!("- - first\n    - second\n  \n{indent}other\n"),
            &options,
        );
        let text = tree
            .descendants_with_tokens()
            .filter_map(|element| element.into_token())
            .find(|token| token.text().trim_start() == "other")
            .unwrap();
        assert_eq!(
            text.parent_ancestors()
                .filter(|n| n.kind() == K::LIST_ITEM)
                .count(),
            item_depth,
            "indent {indent:?}",
        );
    }
}

#[test]
fn pandoc_quoted_list_blank_respects_source_tab_stop() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    let tree = check("> - - b\n>\n> \tx\n", &options);
    let text = tree
        .descendants_with_tokens()
        .filter_map(|element| element.into_token())
        .find(|token| token.text().trim_start() == "x")
        .unwrap();
    assert_eq!(
        text.parent_ancestors()
            .filter(|n| n.kind() == K::LIST_ITEM)
            .count(),
        1
    );
}

#[test]
fn pandoc_indented_quote_verbatim_after_fence() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    let tree = check(
        "- > ~~~\n  > ~~~\n      \\begin{verbatim} x \\end{verbatim}\n",
        &options,
    );
    let tex = tree
        .descendants()
        .find(|node| node.kind() == K::TEX_BLOCK)
        .unwrap();
    assert_eq!(tex.parent().unwrap().kind(), K::BLOCK_QUOTE);
}

#[test]
fn pandoc_tabbed_siblings_continue_the_same_list_after_a_blank() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    for (input, preceding, following) in [
        ("1. - a\n\n   \t- b\n", "a", "b"),
        ("1. - 1. a\n       2. b\n\n\t \t2. x\n", "b", "x"),
    ] {
        let tree = check(input, &options);
        let list_of = |word| {
            tree.descendants_with_tokens()
                .filter_map(|element| element.into_token())
                .find(|token| token.text().trim_start() == word)
                .and_then(|token| token.parent_ancestors().find(|node| node.kind() == K::LIST))
                .unwrap()
        };
        assert_eq!(list_of(preceding), list_of(following), "{input:?}");
    }
}

#[test]
fn commonmark_quote_in_list_fence_counts_columns_left_in_a_tab() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    let tree = check("- > ~~~\n\t  > raw\n  > ~~~\n", &options);
    let item = tree
        .descendants()
        .find(|node| node.kind() == K::LIST_ITEM)
        .unwrap();
    assert_eq!(
        item.children().map(|node| node.kind()).collect::<Vec<_>>(),
        [K::BLOCK_QUOTE, K::CODE_BLOCK, K::BLOCK_QUOTE],
    );

    let tree = check("- > ~~~\n\t > raw\n  > ~~~\n", &options);
    let item = tree
        .descendants()
        .find(|node| node.kind() == K::LIST_ITEM)
        .unwrap();
    assert_eq!(
        item.children().map(|node| node.kind()).collect::<Vec<_>>(),
        [K::BLOCK_QUOTE]
    );
    assert!(
        item.descendants()
            .any(|node| node.kind() == K::CODE_FENCE_CLOSE)
    );
}

#[test]
fn pandoc_container_ownership_edits_match_document_parse() {
    let document = |content: &str| {
        format!(
            "# Before\n\n{}\n{content}\n# After\n\n{}",
            "An unchanged paragraph.\n\n".repeat(16),
            "Another unchanged paragraph.\n\n".repeat(16),
        )
    };
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    for variants in [
        [
            "> > [ref]: /url\n    # Beta\n",
            "> > [ref]: /url\n>     # Beta\n",
            "> > [ref]: /url\n\n    # Beta\n",
        ],
        [
            "> ~~~\n> raw\n> ~~~\n\\begin{verbatim}\nx\n\\end{verbatim}\n",
            "> ~~~\n> raw\n> ~~~\n> \\begin{verbatim}\nx\n\\end{verbatim}\n",
            "> ~~~\n> raw\n> ~~~\n\n\\begin{verbatim}\nx\n\\end{verbatim}\n",
        ],
        [
            "- - first\n    - second\n  \n\tother\n",
            "- - first\n    - second\n  \n  other\n",
            "- - first\n    - second\n  \n    other\n",
        ],
    ] {
        let mut before = document(variants[0]);
        let (tree, mut errors, mut labels) =
            parse_and_collect_refdefs(&before, Some(options.clone()));
        let mut green = tree.green().to_owned();
        for variant in [variants[1], variants[2], variants[0]] {
            let after = document(variant);
            let (fresh, fresh_errors, fresh_labels) =
                parse_and_collect_refdefs(&after, Some(options.clone()));
            let incremental_options = ParserOptions {
                refdef_labels: Some(labels.clone()),
                ..options.clone()
            };
            if let Some(result) = reparse(
                &green,
                &errors,
                &diff_edit(&before, &after),
                &after,
                &incremental_options,
            ) {
                assert_eq!(result.green, fresh.green().to_owned(), "{variant:?}");
                assert_eq!(result.errors, fresh_errors, "{variant:?}");
                assert_eq!(labels, fresh_labels);
                green = result.green;
                errors = result.errors;
            } else {
                green = fresh.green().to_owned();
                errors = fresh_errors;
                labels = fresh_labels;
            }
            before = after;
        }
    }
}

#[test]
fn pandoc_unmarked_quote_lines_respect_the_enclosing_div() {
    let tree = check("::: note\n>\n:::\noutside\n", &ParserOptions::default());
    assert_eq!(
        tree.children()
            .map(|block| block.kind())
            .collect::<Vec<_>>(),
        [K::FENCED_DIV, K::PARAGRAPH]
    );
    assert!(
        tree.descendants()
            .any(|block| block.kind() == K::DIV_FENCE_CLOSE)
    );
}

#[test]
fn pandoc_bare_bullets_keep_lazy_prose() {
    for text in ["-1", "+1", "#hashtag", "<span>x</span>"] {
        let input = format!("-\n{text}\n");
        let tree = check(&input, &ParserOptions::default());
        let list = tree.first_child().unwrap();
        assert_eq!(list.kind(), K::LIST);
        assert_eq!(list.text(), input.as_str());
    }
}

#[test]
fn pandoc_bare_bullets_keep_lazy_table_headers_and_definition_terms() {
    for (input, kind) in [
        ("-\nA | B\n  --|--\n  a | b\n", K::PIPE_TABLE),
        ("-  \n A | B\n   --|--\n   a | b\n", K::PIPE_TABLE),
        ("-\nTerm\n\t:   Definition\n", K::DEFINITION_LIST),
    ] {
        let tree = check(input, &ParserOptions::default());
        let block = tree
            .descendants()
            .find(|block| block.kind() == kind)
            .unwrap();
        assert_eq!(block.parent().unwrap().kind(), K::LIST_ITEM);
    }
    let tree = check("-\nTerm\n\t  :   Definition\n", &ParserOptions::default());
    assert!(
        !tree
            .descendants()
            .any(|block| block.kind() == K::DEFINITION_LIST)
    );
}

#[test]
fn pandoc_lazy_blocks_after_quoted_html_are_dispatched_inside_the_quote() {
    for (input, kind) in [
        ("> <hr>\n***\n", K::HORIZONTAL_RULE),
        ("> <hr>\nA | B\n--|--\na | b\n", K::PIPE_TABLE),
        ("> <hr>\n A | B\n --|--\n a | b\n", K::PIPE_TABLE),
        ("> <hr>\n> A | B\n--|--\na | b\n", K::PIPE_TABLE),
        ("> > <hr>\nA | B\n--|--\na | b\n", K::PIPE_TABLE),
    ] {
        let tree = check(input, &ParserOptions::default());
        let block = tree
            .descendants()
            .find(|block| block.kind() == kind)
            .unwrap();
        assert_eq!(block.parent().unwrap().kind(), K::BLOCK_QUOTE);
    }
    let tree = check(
        "> <hr>\n> paragraph\nA | B\n--|--\na | b\n",
        &ParserOptions::default(),
    );
    assert!(
        !tree
            .descendants()
            .any(|block| block.kind() == K::PIPE_TABLE)
    );
}

#[test]
fn pandoc_list_item_setext_precedes_an_empty_nested_marker() {
    let options = ParserOptions::default();
    check("- Heading\n  -\n", &options);
    check("- Item\n-\n", &options);
}

#[test]
fn pandoc_list_item_metadata_keeps_source_and_diagnostic_offsets() {
    let options = ParserOptions::default();
    for content in ["title: x", "title: ["] {
        let input = format!("Before\n\n- item\n\n  ---\n  {content}\n  ---\n\n  after\n");
        let tree = check(&input, &options);
        let metadata = tree
            .descendants()
            .find(|node| node.kind() == K::YAML_METADATA);
        assert_eq!(metadata.unwrap().parent().unwrap().kind(), K::LIST_ITEM);
    }
}

#[test]
fn pandoc_lazy_metadata_maps_yaml_diagnostics_to_source() {
    let options = ParserOptions::default();
    let root = "---\ntitle: Test\nauthor: [\n---\n";
    let nested = "- Item\n\n  ---\n  title: Test\n  author: [\n---\n";
    let (_, root_errors) = parse_with_errors(root, Some(options.clone()));
    let (tree, errors) = parse_with_errors(nested, Some(options));
    assert_eq!(tree.text(), nested);
    assert_eq!(root_errors.len(), 1);
    assert_eq!(errors.len(), 1);
    let delta = nested.find("author:").unwrap() - root.find("author:").unwrap();
    assert_eq!(
        usize::from(errors[0].range.start()),
        usize::from(root_errors[0].range.start()) + delta,
    );
    assert_eq!(errors[0].message, root_errors[0].message);
}

#[test]
fn pandoc_lifted_html_maps_yaml_diagnostics_to_source() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    for input in [
        "Before\n\n<div>\n\n---\ntitle: [bad\n---\n\n</div>\n",
        "Before\n\n- <div>\n\n  ---\n  title: [bad\n  ---\n\n  </div>\n",
        "Before\n\n> <div>\n>\n> ---\n> title: [bad\n> ---\n>\n> </div>\n",
        "Before\n\n- > <div>\n  >\n  > ---\n  > title: [bad\n  > ---\n  >\n  > </div>\n",
        "Before\n\n<div>\n\n<div>\n\n---\ntitle: [bad\n---\n\n</div>\n\n</div>\n",
        "Så\r\n\r\n> <!-- intro --><div>\r\n>\r\n> ---\r\n> title: [bad\r\n> ---\r\n>\r\n> </div>\r\n",
        "<!-- intro --> text\n<div>\n---\ntitle: [bad\n---\n</div>\n",
        "Before\n\n<div\n  id=\"x\">lead\n\n---\ntitle: [bad\n---\n\n</div>\n",
        "[link]: /url\n\n<div>\n\n---\ntitle: [bad\n---\n\n</div>\n",
    ] {
        let root = if input.contains("\r\n") {
            "---\r\ntitle: [bad\r\n---\r\n"
        } else {
            "---\ntitle: [bad\n---\n"
        };
        let (_, root_errors) = parse_with_errors(root, Some(options.clone()));
        assert_eq!(root_errors.len(), 1);
        let root_error = &root_errors[0];
        let (tree, errors) = parse_with_errors(input, Some(options.clone()));
        assert_eq!(tree.text(), input);
        assert_eq!(errors.len(), 1, "{input}");
        let delta = input.find("title:").unwrap() - root.find("title:").unwrap();
        assert_eq!(
            errors[0].range,
            root_error.range + rowan::TextSize::try_from(delta).unwrap(),
            "{input}"
        );
        assert_eq!(errors[0].source, root_error.source);
        assert_eq!(errors[0].message, root_error.message);
    }
}

#[test]
fn pandoc_pipe_table_keeps_nested_and_lazy_markers_as_rows() {
    let options = ParserOptions::default();
    for input in [
        "- x\n\n  a | b\n  ---|---\n  c | d\n  - e | f\n",
        "10.  item\n\n     a | b\n     ---|---\n     c | d\n    - e | f\n",
    ] {
        check(input, &options);
    }
}

#[test]
fn pandoc_marker_shaped_delimiter_in_a_twice_quoted_list_item() {
    let input = "- > > - a | b\n  > >   - | -\n";
    let (tree, errors) = Parser::new(input, &ParserOptions::default()).parse_with_errors();
    assert_eq!(tree.to_string(), input);
    assert!(errors.is_empty());
    let table = tree
        .descendants()
        .find(|node| node.kind() == K::PIPE_TABLE)
        .unwrap();
    assert_eq!(
        table
            .ancestors()
            .filter(|node| node.kind() == K::BLOCK_QUOTE)
            .count(),
        2
    );
    assert!(table.text().to_string().ends_with("- | -\n"));
}

#[test]
fn gfm_table_delimiter_does_not_preempt_a_nested_list_marker() {
    check(
        "- a | b\n  - | -\n",
        &ParserOptions::for_flavor(Flavor::Gfm),
    );
}

#[test]
fn gfm_pipe_table_can_start_on_the_bullet_line() {
    let tree = check(
        "- A | B\n  --- | ---\n  a | b\n",
        &ParserOptions::for_flavor(Flavor::Gfm),
    );
    let table = tree
        .descendants()
        .find(|node| node.kind() == K::PIPE_TABLE)
        .unwrap();
    assert_eq!(table.parent().unwrap().kind(), K::LIST_ITEM);
}

#[test]
fn pandoc_list_metadata_accepts_lazy_lines() {
    let options = ParserOptions::default();
    for (input, entries) in [
        ("- Item\n\n  ---\ntitle: Test\n---\n", 1),
        ("- Item\n\n  ---\n  title: Test\nauthor: Me\n  ...\n", 2),
        ("- Outer\n  - Item\n\n    ---\n  title: Test\n  ---\n", 1),
    ] {
        let (tree, errors) = parse_with_errors(input, Some(options.clone()));
        assert_eq!(tree.text(), input);
        assert!(errors.is_empty(), "{errors:?}");
        let metadata = tree
            .descendants()
            .find(|node| node.kind() == K::YAML_METADATA)
            .expect("metadata block");
        assert_eq!(metadata.parent().unwrap().kind(), K::LIST_ITEM);
        assert_eq!(
            metadata
                .descendants()
                .filter(|node| node.kind() == K::YAML_BLOCK_MAP_ENTRY)
                .count(),
            entries,
        );
    }

    for input in [
        "- Item\n\n  ---\n  title: Test\n\nauthor: Me\n---\n",
        "- Item\n\n  ---\ntitle: Test\n- Sibling\n---\n",
        "- Item\n\n  ---\n title: Test\n ---\n",
    ] {
        let tree = check(input, &options);
        assert!(
            !tree
                .descendants()
                .any(|node| node.kind() == K::YAML_METADATA)
        );
    }
}

#[test]
fn pandoc_list_item_html_closer_obeys_the_table_run_boundary() {
    let input = "- <div>\n\n  col1  col2\n  ----- -----\n  a     b\n  </div>\n  after\n";
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    let (tree, errors) = Parser::new(input, &options).parse_with_errors();
    assert_eq!(tree.to_string(), input);
    assert!(errors.is_empty());
    let table = tree
        .descendants()
        .find(|node| node.kind() == K::SIMPLE_TABLE)
        .unwrap();
    assert!(table.text().to_string().ends_with("  </div>\n  after\n"));

    let input = format!("{input}- next\n");
    let (tree, errors) = Parser::new(&input, &options).parse_with_errors();
    assert_eq!(tree.to_string(), input);
    assert!(errors.is_empty());
    assert!(
        !tree
            .descendants()
            .any(|node| node.kind() == K::SIMPLE_TABLE)
    );
}

#[test]
fn caller_selects_dialect_independently_of_flavor() {
    let input = "---\ntitle: Example\n---\n\n```\nbody\n";
    for flavor in [
        Flavor::CommonMark,
        Flavor::Gfm,
        Flavor::Hugo,
        Flavor::Jupyter,
        Flavor::Mdsvex,
        Flavor::MultiMarkdown,
        Flavor::Myst,
        Flavor::Pandoc,
        Flavor::Quarto,
        Flavor::RMarkdown,
        Flavor::VitePress,
    ] {
        for dialect in [Dialect::CommonMark, Dialect::Pandoc] {
            let mut options = ParserOptions::for_flavor(flavor);
            options.dialect = dialect;
            options.extensions.yaml_metadata_block = true;
            for backtick_code_blocks in [true, false] {
                options.extensions.backtick_code_blocks = backtick_code_blocks;
                let document = check(input, &options);
                let fragment = check_fragment(input, &options);
                assert_eq!(document.first_child().unwrap().kind(), K::YAML_METADATA);
                assert_eq!(
                    fragment.first_child().unwrap().kind() == K::YAML_METADATA,
                    dialect == Dialect::Pandoc,
                );
                for tree in [document, fragment] {
                    assert_eq!(
                        tree.children().any(|node| node.kind() == K::CODE_BLOCK),
                        dialect == Dialect::CommonMark && backtick_code_blocks,
                    );
                }
            }
        }
    }
}

#[test]
fn mixed_options_keep_flavor_specific_blocks_and_diagnostics() {
    let mut options = ParserOptions::for_flavor(Flavor::VitePress);
    options.dialect = Dialect::Pandoc;
    let input = "[[toc]]\n";
    for tree in [check(input, &options), check_fragment(input, &options)] {
        assert_eq!(tree.first_child().unwrap().kind(), K::VITEPRESS_TOC);
    }

    let mut options = ParserOptions::for_flavor(Flavor::Quarto);
    options.dialect = Dialect::CommonMark;
    let input = "```{r}\n#| label: [\nprint(1)\n```\n";
    assert!(!parse_with_errors(input, Some(options.clone())).1.is_empty());
    check(input, &options);
    check_fragment(input, &options);
}

#[test]
fn fenced_code_info_uses_the_selected_dialect() {
    for (flavor, dialect) in [
        (Flavor::Quarto, Dialect::CommonMark),
        (Flavor::Gfm, Dialect::Pandoc),
    ] {
        let mut options = ParserOptions::for_flavor(flavor);
        options.dialect = dialect;
        options.extensions.fenced_code_attributes = true;
        for input in ["```{.rust}\ncode\n```\n", "> ```{.rust}\n> code\n> ```\n"] {
            for tree in [check(input, &options), check_fragment(input, &options)] {
                let info = tree
                    .descendants()
                    .find(|node| node.kind() == K::CODE_INFO)
                    .unwrap();
                let language = info
                    .children_with_tokens()
                    .filter_map(|element| element.into_token())
                    .find(|token| token.kind() == K::CODE_LANGUAGE)
                    .unwrap();
                if dialect == Dialect::CommonMark {
                    assert_eq!(language.text(), "{.rust}");
                } else {
                    assert_eq!(language.text(), "rust");
                }
            }
        }
    }
}

#[test]
fn mixed_options_keep_caller_supplied_reference_labels() {
    let input = "[local]: /url\n\n[cached][remote] and [omitted][local].\n";
    for (flavor, dialect) in [
        (Flavor::Quarto, Dialect::CommonMark),
        (Flavor::Gfm, Dialect::Pandoc),
    ] {
        let mut options = ParserOptions::for_flavor(flavor);
        options.dialect = dialect;
        let uncached = check(input, &options);
        assert_eq!(paragraph_links(&uncached), ["[omitted][local]"]);
        check_fragment(input, &options);

        for (labels, expected) in [
            (&[][..], &[][..]),
            (&["remote"][..], &["[cached][remote]"][..]),
        ] {
            let labels =
                std::sync::Arc::new(labels.iter().map(|label| (*label).to_owned()).collect());
            options.refdef_labels = Some(std::sync::Arc::clone(&labels));
            let document = check(input, &options);
            let mut stale = options.clone();
            stale.refdef_labels = Some(std::sync::Arc::new(["local".to_owned()].into()));
            let (cached, errors) = parse_with_refdefs_and_errors(input, Some(stale), labels);
            assert_eq!(document.green(), cached.green());
            assert!(errors.is_empty());
            for tree in [document, check_fragment(input, &options)] {
                assert_eq!(paragraph_links(&tree), expected);
            }
        }
    }
}

fn paragraph_links(tree: &SyntaxNode) -> Vec<String> {
    tree.children()
        .filter(|node| node.kind() == K::PARAGRAPH)
        .flat_map(|node| node.descendants())
        .filter(|node| node.kind() == K::LINK)
        .map(|node| node.to_string())
        .collect()
}

#[test]
fn planned_list_definition_leaves_supplied_reference_labels_intact() {
    let input = "- [local]: /url\n\n[omitted][local].\n";
    let mut options = ParserOptions::for_flavor(Flavor::Quarto);
    options.dialect = Dialect::CommonMark;
    let (uncached, _) = Parser::new(input, &options).parse_with_errors();
    assert_eq!(paragraph_links(&uncached), ["[omitted][local]"]);

    options.refdef_labels = Some(Default::default());
    for (tree, errors) in [
        Parser::new(input, &options).parse_with_errors(),
        Parser::new_fragment(input, &options).parse_with_errors(),
    ] {
        assert_eq!(tree.to_string(), input);
        assert!(errors.is_empty());
        assert!(
            tree.descendants()
                .any(|node| node.kind() == K::REFERENCE_DEFINITION)
        );
        assert!(paragraph_links(&tree).is_empty());
    }
}

#[test]
fn mixed_options_splice_fragments_with_cached_reference_labels() {
    let mut options = ParserOptions::for_flavor(Flavor::Quarto);
    options.dialect = Dialect::CommonMark;
    options.refdef_labels = Some(std::sync::Arc::new(["remote".to_owned()].into()));
    let original = "Original text.";
    let input = format!("# Heading\n\n{original}\n\n{}", "After.\n\n".repeat(80));
    let old = check(&input, &options);
    let start = input.find(original).unwrap();
    let edit = Edit {
        range: start..start + original.len(),
        insert: "Revised [text][remote].".into(),
    };
    let updated = edit.apply(&input);
    let result = reparse(&old.green().to_owned(), &[], &edit, &updated, &options)
        .expect("expected a fragment splice");
    assert_eq!(result.strategy, ReparseStrategy::Region);
    let tree = SyntaxNode::new_root(result.green);
    assert_eq!(tree.green(), check(&updated, &options).green());
    assert_eq!(paragraph_links(&tree), ["[text][remote]"]);
    assert!(result.errors.is_empty());
}

#[test]
fn distant_edit_preserves_an_uncached_list_reference() {
    let mut options = ParserOptions::for_flavor(Flavor::Quarto);
    options.dialect = Dialect::CommonMark;
    let input = format!(
        "- [local]: /url\n\n[kept][local].\n\n{}Original text.\n",
        "Unrelated paragraph.\n\n".repeat(40),
    );
    let (old, errors) = Parser::new(&input, &options).parse_with_errors();
    let start = input.find("Original text.").unwrap();
    let edit = Edit {
        range: start..start + "Original text.".len(),
        insert: "Revised *text*.".into(),
    };
    let updated = edit.apply(&input);
    let expected = Parser::new(&updated, &options).parse_with_errors();
    let result = reparse(&old.green().to_owned(), &errors, &edit, &updated, &options)
        .expect("a distant edit should reuse the list reference");
    let tree = SyntaxNode::new_root(result.green);
    assert_eq!(tree.green(), expected.0.green());
    assert_eq!(result.errors, expected.1);
    assert_eq!(paragraph_links(&tree), ["[kept][local]"]);
}

#[test]
fn commonmark_core_slice_preserves_cst() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    for input in [
        "# Title\r\n\r\nfirst *line*\r\nsecond",
        "Setext title\n============\n\n***\n",
        "Before.\n\n- first\n  continuation\n  - nested\n- last\n\nAfter.\n",
        "- first\n\n- last\n",
        "> first\n> continued\nlazy\n\nNext.\n",
        "<div>\nraw content\n</div>\n\nNext.\n",
        "[reference][label]\n\n[label]: https://example.com\n",
        "```rust\nfn main() {}\n",
    ] {
        check(input, &options);
    }
}

#[test]
fn gfm_alerts_close_at_their_quote_boundary() {
    let options = ParserOptions::for_flavor(Flavor::Gfm);
    for input in [
        "> [!NOTE]\n> # Heading\n> - Item\n> - More\n>\n> After.\n",
        "> [!NOTE]\n> > Deeper\n> >\n> > More\n> Back.\n",
        "> [!NOTE]\n> > [!TIP]\n> > Plain nested text.\n",
        "> > [!WARNING]\n> > Body.\n>\n> Outer quote.\n",
        "> [!NOTE]\n> - Item\n>\n>   Second paragraph.\n",
        "> [!TIP]\n> ```math\n> x + y\n> ```\n",
        "> [!TIP]\n>     code\n",
        "> [!CAUTION]\r\n> Body.\r\n\r\nOutside.",
    ] {
        check(input, &options);
    }
}

#[test]
fn gfm_footnote_bodies_preserve_cst() {
    let options = ParserOptions::for_flavor(Flavor::Gfm);
    for input in [
        "[^one]: First line\n    indented continuation\n    \n    another paragraph\n\nOutside.[^one]\n",
        "[^one]: First\n[^two]: Second\n\nOutside.[^one][^two]\n",
        "> [^one]: Body.\n>     continued\n\nOutside.[^one]\n",
        "[^one]:\n    Body.\n\nOutside.[^one]\n",
        "[^one]:\n    > [!NOTE]\n    > Body.\n    >\n    > More.\n\nOutside.[^one]\n",
    ] {
        check(input, &options);
    }
}

#[test]
fn quarto_slice_preserves_cst_and_yaml_diagnostics() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for input in [
        "---\ntitle: Title\n---\n\n::: {.note}\n:::: {.inner}\nHello.\n::::\n:::\n",
        "```{r}\n#| label: [\nprint(1)\n```\n",
        "a | b\n--|--\nx | y\n",
        "a | b\n--|--\nx | y\n\n: Table caption\n",
    ] {
        check(input, &options);
    }
}

#[test]
fn pandoc_and_rmarkdown_use_their_own_chunk_and_yaml_defaults() {
    let input = "---\ntitle: First\ntitle: Second\n---\n\n```{r}\n#| label: [\nprint(1)\n```\n";
    for (flavor, executable) in [(Flavor::Pandoc, false), (Flavor::RMarkdown, true)] {
        let options = ParserOptions::for_flavor(flavor);
        let tree = check(input, &options);
        assert_eq!(tree.first_child().unwrap().kind(), K::YAML_METADATA);
        assert_eq!(
            tree.children().any(|node| node.kind() == K::CODE_BLOCK),
            executable
        );
        let (_, errors) = Parser::new(input, &options).parse_with_errors();
        assert_eq!(errors.len(), if executable { 2 } else { 0 });

        let tree = check("% Title\n% Author\n\nProse.\n", &options);
        assert_eq!(tree.first_child().unwrap().kind(), K::PANDOC_TITLE_BLOCK);
    }
}

#[test]
fn multimarkdown_plans_only_complete_document_title_blocks() {
    let mut options = ParserOptions::for_flavor(Flavor::MultiMarkdown);
    let input = include_str!("fixtures/cases/mmd_title_block/input.md");
    let tree = check(input, &options);
    assert_eq!(tree.first_child().unwrap().kind(), K::MMD_TITLE_BLOCK);

    for input in [
        "Title: example\nAuthor: A\nordinary prose\n\nNext.\n",
        "Title: example\n  continuation\n",
        "Title:\nAuthor: A\n\nBody.\n",
        "\nTitle: example\n\nBody.\n",
        "> Intro.\n>\n> Title: example\n> Author: A\n\nBody.\n",
        "Intro.\n\nTitle: example\n\nBody.\n",
        "---\ntitle: Example\n---\n",
    ] {
        let tree = check(input, &options);
        assert!(
            !tree
                .descendants()
                .any(|node| matches!(node.kind(), K::MMD_TITLE_BLOCK | K::YAML_METADATA)),
            "{input:?}"
        );
    }
    options.extensions.mmd_title_block = false;
    assert_eq!(
        check(input, &options).first_child().unwrap().kind(),
        K::PARAGRAPH
    );
}

#[test]
fn multimarkdown_title_blocks_require_valid_keys() {
    let options = ParserOptions::for_flavor(Flavor::MultiMarkdown);
    for (input, expected) in [
        ("\\*[xx]: a term\n\n## Heading\n", K::PARAGRAPH),
        ("  [x]: /a\n\n[x]\n", K::REFERENCE_DEFINITION),
        ("`{note} :class: special`\n\nBody.\n", K::PARAGRAPH),
        ("Title: example\n[x]: /a\n\nBody.\n", K::PARAGRAPH),
        ("Título_2 - Draft\t: example\n\nBody.\n", K::MMD_TITLE_BLOCK),
    ] {
        let tree = check(input, &options);
        assert_eq!(tree.first_child().unwrap().kind(), expected, "{input:?}");
    }
}

#[test]
fn multimarkdown_reference_attributes_follow_the_definition() {
    let mut options = ParserOptions::for_flavor(Flavor::MultiMarkdown);
    let input = include_str!("fixtures/cases/mmd_link_attributes/input.md");
    for (input, expected_end) in [
        (input, "id=myId class=\"myClass1 myClass2\"\n"),
        (
            "- Item\n\n  [link]: /example \"Title\" width=20\n    height=25\n    More prose.\n",
            "height=25\n",
        ),
        (
            "Intro.\n\n> [link]: /example \"Title\" width=20\n>   height=25\n",
            "width=20\n",
        ),
    ] {
        let tree = check(input, &options);
        let definition = tree
            .descendants()
            .find(|node| node.kind() == K::REFERENCE_DEFINITION)
            .unwrap();
        assert!(definition.text().to_string().ends_with(expected_end));
    }
    options.extensions.mmd_link_attributes = false;
    assert!(
        !check(input, &options)
            .descendants()
            .any(|node| node.kind() == K::REFERENCE_DEFINITION)
    );
}

#[test]
fn pandoc_family_code_span_closer_does_not_open_a_fence() {
    let input = "Edited prose ```{r example}\n1 + 1\n```\n\n```{r next}\n2 + 2\n```\n";
    for flavor in [Flavor::RMarkdown, Flavor::Quarto] {
        let tree = check(input, &ParserOptions::for_flavor(flavor));
        assert_eq!(
            tree.children().map(|node| node.kind()).collect::<Vec<_>>(),
            [K::PARAGRAPH, K::BLANK_LINE, K::CODE_BLOCK]
        );
        assert!(tree.descendants().any(|node| node.kind() == K::INLINE_CODE));
    }
}

#[test]
fn pandoc_bare_backtick_closers_match_pandoc_native() {
    use panache_parser::{pandoc_ast::normalize_native, to_pandoc_ast_with_options};

    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    let input = include_str!(
        "fixtures/pandoc-conformance/corpus/0618-block-bare-backtick-closes-inline/input.md"
    );
    let expected = include_str!(
        "fixtures/pandoc-conformance/corpus/0618-block-bare-backtick-closes-inline/expected.native"
    );
    let (tree, errors) = Parser::new(input, &options).parse_with_errors();
    assert_eq!(tree.to_string(), input);
    assert!(errors.is_empty());
    assert_eq!(
        normalize_native(&to_pandoc_ast_with_options(&tree, &options)),
        normalize_native(expected)
    );
}

#[test]
fn pandoc_bare_closer_preserves_prefixes_and_trailing_whitespace() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    for (input, expected_prefixes) in [
        (
            "> Quoted ```r\r\n> body\r\n> ```\t \r\n>\r\n> ```r\r\n> block\r\n> ```\r\n",
            &[">", " ", ">", " "][..],
        ),
        (
            "> - Listed ```r\n>   body\n>   ```\n\nAfter.\n",
            &[">", " ", "  ", ">", " ", "  "][..],
        ),
    ] {
        let tree = check(input, &options);
        let code = tree
            .descendants()
            .find(|node| node.kind() == K::INLINE_CODE)
            .unwrap();
        let prefixes: Vec<_> = code
            .children_with_tokens()
            .filter_map(|child| child.into_token())
            .filter(|token| token.kind() == K::LINE_PREFIX)
            .map(|token| token.text().to_owned())
            .collect();
        assert_eq!(prefixes, expected_prefixes);
    }
}

#[test]
fn bare_backtick_fences_respect_paragraph_boundaries_and_dialect() {
    for (flavor, input) in [
        (Flavor::Pandoc, "Prose ```r\nbody\n````\nblock\n````\n"),
        (Flavor::Pandoc, "Prose ```r\n\n```\nblock\n```\n"),
        (
            Flavor::Pandoc,
            "- Prose ```r\n  body\n- ```\n  block\n  ```\n",
        ),
        (Flavor::CommonMark, "Prose ```r\nbody\n```\n"),
    ] {
        let tree = check(input, &ParserOptions::for_flavor(flavor));
        assert!(tree.descendants().any(|node| node.kind() == K::CODE_BLOCK));
        assert!(!tree.descendants().any(|node| node.kind() == K::INLINE_CODE));
    }
}

#[test]
fn edits_replan_a_fence_that_becomes_inline_code() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    let mut input = format!(
        "# Intro\n\n```r\n1 + 1\n```\n\n{}",
        "Independent paragraph.\n\n".repeat(60)
    );
    let offset = input.find("```r").unwrap();
    let (mut tree, mut errors) = Parser::new(&input, &options).parse_with_errors();

    for (remove, insert, kind) in [
        ("", "Edited prose ", K::INLINE_CODE),
        ("Edited prose ", "", K::CODE_BLOCK),
    ] {
        let edit = Edit {
            range: offset..offset + remove.len(),
            insert: insert.into(),
        };
        input = edit.apply(&input);
        let (fresh, fresh_errors) = Parser::new(&input, &options).parse_with_errors();
        let result = reparse(&tree.green().to_owned(), &errors, &edit, &input, &options);
        (tree, errors) = result.map_or_else(
            || Parser::new(&input, &options).parse_with_errors(),
            |result| (SyntaxNode::new_root(result.green), result.errors),
        );
        assert_eq!(tree.green(), fresh.green());
        assert_eq!(errors, fresh_errors);
        assert_eq!(tree.to_string(), input);
        assert!(tree.descendants().any(|node| node.kind() == kind));
    }
}

#[test]
fn quarto_fenced_div_in_nested_list_preserves_link_prefixes() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for link in ["<https://example.com>", "[example](https://example.com)"] {
        let input = format!("- - First cell\n  - ::: second\n    {link}\n    :::\n");
        check(&input, &options);
    }
}

#[test]
fn quarto_fenced_div_in_nested_list_keeps_blank_separated_child_divs() {
    let input = "- - First cell\n  - ::: second\n\n    ::: child\n    Body.\n    :::\n\n    :::\n";
    let tree = check(input, &ParserOptions::for_flavor(Flavor::Quarto));
    let parent = tree
        .descendants()
        .find(|node| node.kind() == K::FENCED_DIV)
        .unwrap();
    assert!(parent.children().any(|node| node.kind() == K::FENCED_DIV));
}

#[test]
fn quarto_fenced_div_ends_when_its_list_item_ends_at_a_blank() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for body in ["", "  ::: child\n  Body.\n  :::\n\n"] {
        let input = format!("- ::: parent\n\n{body}Outside.\n");
        let tree = check(&input, &options);
        assert_eq!(tree.last_child().unwrap().kind(), K::PARAGRAPH);
        assert_eq!(tree.last_child().unwrap().text().to_string(), "Outside.\n");
    }
}

#[test]
fn partial_container_edits_parse_losslessly() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    check(">>\t->l para\n", &options);
    check("text[^1] more\n\n[^1]: ```\n\n", &options);
    check("```r--[^1]: note\n: v\n---\n 1\n```\n\npara\n", &options);
    check(
        "intro\n\n```{r}% Title\n: false\n1 + 1\n```\n\ntail\n",
        &options,
    );
}

#[test]
fn executable_fence_info_preserves_leading_whitespace() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for info in ["\t{r}", "{ r}"] {
        let text = format!("```{info}\n#| echo: false\n1 + 1\n```\n");
        let tree = check(&text, &options);
        assert!(
            tree.descendants()
                .any(|node| node.kind() == K::HASHPIPE_YAML_PREAMBLE)
        );
    }
}

#[test]
fn structural_reparse_reuses_both_sides_across_edits() {
    for flavor in [
        Flavor::CommonMark,
        Flavor::Quarto,
        Flavor::Pandoc,
        Flavor::RMarkdown,
        Flavor::MultiMarkdown,
    ] {
        let options = ParserOptions::for_flavor(flavor);
        let mut text = format!(
            "# Intro\n\nUnaffected before.\n\nOriginal text.\n\n{}",
            "Unaffected after.\n\n".repeat(60),
        );
        let mut tree = check(&text, &options);
        for (before, after) in [
            ("Original text.", "Revised *text*."),
            ("Revised *text*.", "Final **text**."),
        ] {
            let offset = text.find(before).unwrap();
            let edit = Edit {
                range: offset..offset + before.len(),
                insert: after.into(),
            };
            text = edit.apply(&text);
            let result = reparse(&tree.green().to_owned(), &[], &edit, &text, &options)
                .expect("expected a structural splice");
            assert_eq!(result.strategy, ReparseStrategy::Region);
            let updated = SyntaxNode::new_root(result.green);
            assert_eq!(updated.green(), check(&text, &options).green());
            for (previous, current) in [
                (tree.first_child(), updated.first_child()),
                (tree.last_child(), updated.last_child()),
            ] {
                let previous = previous.unwrap();
                let current = current.unwrap();
                assert!(std::ptr::eq(previous.green(), current.green()));
            }
            tree = updated;
        }
    }
}

#[test]
fn reference_definition_change_declines_splice_and_updates_links() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    let text = "[label]\n\n[label]: https://example.com\n";
    let old = check(text, &options);
    let offset = text.rfind("label").unwrap();
    let edit = Edit {
        range: offset..offset + "label".len(),
        insert: "renamed".into(),
    };
    let updated = edit.apply(text);
    assert!(reparse(&old.green().to_owned(), &[], &edit, &updated, &options).is_none());
    let new = check(&updated, &options);
    assert_ne!(
        old.first_child().unwrap().green(),
        new.first_child().unwrap().green()
    );
}

#[test]
fn chained_hashpipe_edits_shift_remove_and_restore_diagnostics() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    let mut text = format!(
        "Intro paragraph.\n\n```{{r}}\n#| label: [\nprint(1)\n```\n\n{}",
        "Unchanged prose.\n\n".repeat(60),
    );
    let (tree, mut errors) = Parser::new(&text, &options).parse_with_errors();
    let mut green = tree.green().to_owned();
    assert_eq!(errors.len(), 1);
    for (before, after, error_count) in [
        ("Intro", "Longer intro", 1),
        ("label: [", "label: []", 0),
        ("label: []", "label: [", 1),
    ] {
        let start = text.find(before).unwrap();
        let edit = Edit {
            range: start..start + before.len(),
            insert: after.into(),
        };
        text = edit.apply(&text);
        let result = reparse(&green, &errors, &edit, &text, &options)
            .expect("expected to splice a local edit");
        let (full, full_errors) = Parser::new(&text, &options).parse_with_errors();
        assert_eq!(&*result.green, full.green());
        assert_eq!(result.errors.len(), error_count);
        assert_eq!(result.errors, full_errors);
        green = result.green;
        errors = result.errors;
    }
}

#[test]
fn mixed_lists_and_quotes_preserve_cst() {
    for flavor in [Flavor::CommonMark, Flavor::Quarto] {
        let options = ParserOptions::for_flavor(flavor);
        for input in [
            "- > - foo\n",
            "> - first\n> - second\n",
            "> - first\n  lazy\n",
            "> - # heading\n>   text\n",
        ] {
            check(input, &options);
        }
    }
    check(
        "- > first\r\n  > continued\r\n- next",
        &ParserOptions::for_flavor(Flavor::Quarto),
    );
}

#[test]
fn mixed_container_region_edits_match_full_parse() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    let mut text = format!(
        "# Intro\n\n> - original\n> - second\n\n{}",
        "Unaffected prose.\n\n".repeat(60)
    );
    let mut tree = check(&text, &options);
    for (old, new) in [("original", "updated"), ("updated", "revised *text*")] {
        let start = text.find(old).unwrap();
        let edit = Edit {
            range: start..start + old.len(),
            insert: new.into(),
        };
        text = edit.apply(&text);
        let result = reparse(&tree.green().to_owned(), &[], &edit, &text, &options)
            .expect("expected a mixed-container splice");
        assert_eq!(result.strategy, ReparseStrategy::Region);
        let updated = SyntaxNode::new_root(result.green);
        assert_eq!(updated.green(), check(&text, &options).green());
        for (before, after) in [
            (tree.first_child().unwrap(), updated.first_child().unwrap()),
            (tree.last_child().unwrap(), updated.last_child().unwrap()),
        ] {
            assert!(std::ptr::eq(before.green(), after.green()));
        }
        tree = updated;
    }
    let start = text.find("second").unwrap();
    let edit = Edit {
        range: start..start + "second".len(),
        insert: "<div>".into(),
    };
    let updated = edit.apply(&text);
    let result = reparse(&tree.green().to_owned(), &[], &edit, &updated, &options)
        .expect("expected a mixed-container splice for the HTML edit");
    assert_eq!(
        SyntaxNode::new_root(result.green).green(),
        check(&updated, &options).green()
    );
}

#[test]
fn quoted_ordered_sublist_respects_pandoc_compatibility() {
    let mut options = ParserOptions::for_flavor(Flavor::Quarto);
    for compat in [
        panache_parser::PandocCompat::V3_7,
        panache_parser::PandocCompat::V3_9,
        panache_parser::PandocCompat::V3_10,
        panache_parser::PandocCompat::V3_11,
        panache_parser::PandocCompat::V3_12,
        panache_parser::PandocCompat::Latest,
    ] {
        options.pandoc_compat = compat;
        check("> - outer\n>   2. child\n", &options);
    }
}

#[test]
fn commonmark_html_in_quoted_lists_preserves_cst() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    check("Intro\n\n> - <div>\n", &options);
}

#[test]
fn mixed_containers_respect_blank_before_blockquote() {
    let mut options = ParserOptions::for_flavor(Flavor::Quarto);
    let input = "Paragraph\n> - quoted item\n";
    check(input, &options);

    options.extensions.blank_before_blockquote = false;
    check(input, &options);
}

#[test]
fn admonition_extensions_preserve_nested_bodies() {
    for (marker, details) in [("!!!", false), ("???+", true)] {
        let mut options = ParserOptions::for_flavor(Flavor::Pandoc);
        for input in [
            format!("> {marker} note\n>\n>     Quoted body.\n>\n> Outside.\n"),
            format!("- Item.\n\n  {marker} note\n\n      Item body.\n\nOutside.\n"),
        ] {
            let disabled = check(&input, &options);
            assert!(
                !disabled
                    .descendants()
                    .any(|node| node.kind() == K::ADMONITION)
            );

            options.extensions.python_markdown_admonitions = !details;
            options.extensions.pymdownx_details = details;
            let enabled = check(&input, &options);
            let admonition = enabled
                .descendants()
                .find(|node| node.kind() == K::ADMONITION)
                .unwrap();
            assert!(!admonition.to_string().contains("Outside."));
            options.extensions.python_markdown_admonitions = false;
            options.extensions.pymdownx_details = false;
        }
    }
}

#[test]
fn fenced_code_in_a_quoted_list_preserves_its_prefixes() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    check("> - item\n>   ```\n>   code\n>   ```\n", &options);
}

#[test]
fn fenced_div_can_contain_a_mixed_list_and_quote() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    check("::: {.note}\n> - item\n:::\n", &options);
}

#[test]
fn quoted_list_preserves_empty_items_and_blank_lines() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    check("> -\n>\n> - next\n", &options);
    check("> - a\n>\tcontinued\n", &options);
}

#[test]
fn quarto_block_openers_respect_open_paragraphs() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for input in [
        "Prose\n::: note\nText\n:::\n",
        "> First\n> # Next\n",
        "> A\n> - B\n",
        "    first\n    \u{a0}\n",
    ] {
        check(input, &options);
    }
}

#[test]
fn commonmark_non_initial_ordered_markers_continue_paragraphs() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    for input in ["> A\n> 2. B\n", "- parent\n  2. child\n"] {
        check(input, &options);
    }
}

#[test]
fn commonmark_container_prose_can_start_with_punctuation() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    check("> #hashtag\n*emphasis*\n", &options);
    check("- +literal\n  -dash\n", &options);
}

#[test]
fn commonmark_lazy_quote_accepts_inline_html() {
    check(
        "> paragraph\n<span>\n",
        &ParserOptions::for_flavor(Flavor::CommonMark),
    );
}

#[test]
fn commonmark_nested_quote_owns_all_opener_indentation() {
    check(
        "- item\n    > quote\n\n      paragraph\n",
        &ParserOptions::for_flavor(Flavor::CommonMark),
    );
}

#[test]
fn commonmark_core_blocks_inside_list_and_quote_paragraphs() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    for input in [
        "- paragraph\n  ***\n",
        "> paragraph\n> ***\n",
        "> - paragraph\n>   <div>\n",
        "> paragraph\n> <div>\n",
        "- paragraph\n  <div>\n",
        "> paragraph\n> [ref]: /url\n",
        "> - paragraph\n>   ---\n",
        "- > \n  > text\n",
    ] {
        check(input, &options);
    }
}

#[test]
fn commonmark_html_in_quote_inside_list() {
    check(
        "- > <div>\n  > body\n",
        &ParserOptions::for_flavor(Flavor::CommonMark),
    );
}

#[test]
fn commonmark_fence_interrupting_a_quote_inside_a_list_keeps_its_prefix_once() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    let input = "- > a\n  > ```\n  > code\n  > ```\n";
    let (tree, errors) = Parser::new(input, &options).parse_with_errors();
    assert_eq!(tree.to_string(), input);
    assert!(errors.is_empty());
    assert!(
        tree.descendants()
            .any(|node| node.kind() == panache_parser::syntax::SyntaxKind::CODE_BLOCK)
    );
}

#[test]
fn commonmark_setext_heading_on_a_list_continuation_line() {
    check(
        "- a\n  ===\n",
        &ParserOptions::for_flavor(Flavor::CommonMark),
    );
}

#[test]
fn commonmark_empty_item_opener_keeps_quoted_paragraph_together() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    check("> - \n>   next\n", &options);
    check("- > - \n  >   next\n", &options);
}

#[test]
fn commonmark_heading_interrupting_a_list_preserves_its_indent() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    check("- a\n  ## b\n", &options);
    check("> - a\n>   ## b\n", &options);
}

#[test]
fn commonmark_multiline_reference_stays_inside_its_list_item() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    for input in [
        "- a\n\n  [ref]:\n  /url\n- next\n\n[ref]\n",
        "- a\n\n  [ref]:\n/url\n\n[ref]\n",
    ] {
        let tree = check(input, &options);
        let definition = tree
            .descendants()
            .find(|node| node.kind() == K::REFERENCE_DEFINITION)
            .unwrap();
        assert_eq!(definition.parent().unwrap().kind(), K::LIST_ITEM);
        let paragraph = tree.last_child().unwrap();
        assert_eq!(paragraph.kind(), K::PARAGRAPH);
        assert!(paragraph.children().any(|node| node.kind() == K::LINK));
    }
}

#[test]
fn commonmark_invalid_reference_definition_is_container_prose() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    check("> [missing-destination]:\n", &options);
    check("- [missing-destination]:\n", &options);
}

#[test]
fn commonmark_nested_quote_marker_respects_paragraph_precedence() {
    use panache_parser::syntax::SyntaxKind as K;

    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    for (underline, kind) in [
        ("-", K::HEADING),
        ("---", K::HEADING),
        ("===", K::HEADING),
        ("2. b", K::PARAGRAPH),
        ("*", K::PARAGRAPH),
    ] {
        let input = format!("- > a\n  > {underline}\n");
        let (tree, errors) = Parser::new(&input, &options).parse_with_errors();
        assert_eq!(tree.to_string(), input);
        assert!(errors.is_empty());
        let quote = tree
            .descendants()
            .find(|node| node.kind() == K::BLOCK_QUOTE)
            .unwrap();
        assert_eq!(
            quote.children().map(|node| node.kind()).collect::<Vec<_>>(),
            [kind],
            "{tree:#?}"
        );
    }
}

#[test]
fn commonmark_task_checkbox_does_not_change_list_continuation() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    check("- [x] done\n  continued\n- next\n", &options);
    check("> - [ ] **open**\n", &options);
    check("> a\n> - [x] done\n", &options);
    check("- > a\n  > - [x] done\n", &options);
}

#[test]
fn commonmark_indented_code_in_alternating_list_and_quote_frames() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    for (input, expected_code) in [
        (
            "- > -     code\n  >         more\n  > - sibling\n",
            "    code\n  >         more\n",
        ),
        (
            "> - >       code\n>   >\n>   >       more\n> - sibling\n",
            "      code\n>   >\n>   >       more\n",
        ),
    ] {
        let (tree, errors) = Parser::new(input, &options).parse_with_errors();
        assert_eq!(tree.to_string(), input);
        assert!(errors.is_empty());
        let code: Vec<_> = tree
            .descendants()
            .filter(|node| node.kind() == panache_parser::syntax::SyntaxKind::CODE_BLOCK)
            .collect();
        assert_eq!(code.len(), 1, "{tree:#?}");
        assert_eq!(code[0].to_string(), expected_code);
    }
}

#[test]
fn commonmark_html_in_alternating_list_and_quote_frames() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    check("- > - <div>\n  >   body\n", &options);
    check("> - > <div>\n>   > body\n", &options);
}

#[test]
fn commonmark_fence_in_alternating_list_and_quote_frames() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    check("- > - ```\n  >   body\n  >   ```\n", &options);

    let input = "> - > ```\n>   > body\n>   > ```\n";
    let (tree, errors) = Parser::new(input, &options).parse_with_errors();
    assert_eq!(tree.to_string(), input);
    assert!(errors.is_empty());
    let code = tree
        .descendants()
        .find(|node| node.kind() == panache_parser::syntax::SyntaxKind::CODE_BLOCK)
        .unwrap();
    assert_eq!(code.to_string(), "```\n>   > body\n>   > ```\n");
}

#[test]
fn quarto_fences_in_alternating_list_and_quote_frames() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for (input, closed) in [
        ("- > - ```\n", false),
        ("- > - ```\n  >   body\n  >   ```\n", true),
    ] {
        let tree = check(input, &options);
        assert_eq!(
            tree.descendants().any(|node| node.kind() == K::CODE_BLOCK),
            closed
        );
    }
}

#[test]
fn edits_open_and_close_quarto_fences_in_alternating_containers() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    let mut input = format!(
        "{}- > - ``\n  >   body\n  >   ``\n\n{}",
        "Paragraph before.\n\n".repeat(32),
        "Paragraph after.\n\n".repeat(32)
    );
    let open = input.find("``").unwrap();
    let close = input.rfind("``").unwrap() + 1;
    let (tree, mut errors) = Parser::new(&input, &options).parse_with_errors();
    let mut green = tree.green().to_owned();
    for (offset, delete, insert, closed) in [
        (open, 0, "`", false),
        (close, 0, "`", true),
        (close, 1, "", false),
    ] {
        let edit = Edit {
            range: offset..offset + delete,
            insert: insert.into(),
        };
        input = edit.apply(&input);
        let result = reparse(&green, &errors, &edit, &input, &options);
        let (fresh, fresh_errors) = Parser::new(&input, &options).parse_with_errors();
        let result = result.expect("the surrounding paragraphs allow incremental reuse");
        assert_eq!(result.green, fresh.green().to_owned());
        assert_eq!(result.errors, fresh_errors);
        assert_eq!(fresh.to_string(), input);
        assert_eq!(
            fresh.descendants().any(|node| node.kind() == K::CODE_BLOCK),
            closed
        );
        green = result.green;
        errors = result.errors;
    }
}

#[test]
fn commonmark_reparse_counts_tab_columns_before_a_fence_closer() {
    use panache_parser::syntax::{AstNode, CodeBlock};

    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    let input = format!(
        "{}> 1. ```text\n>   \tpayload\n>   \t```\n> 2. Next.\n\n{}",
        "Paragraph before.\n\n".repeat(32),
        "Paragraph after.\n\n".repeat(32),
    );
    let (tree, errors) = Parser::new(&input, &options).parse_with_errors();
    assert!(
        tree.descendants()
            .any(|node| node.kind() == K::CODE_FENCE_CLOSE)
    );

    // The tab leaves three columns in the code. A fourth column makes
    // the backticks literal, and the next list item ends the fence.
    let offset = input.rfind("```").unwrap();
    let edit = Edit {
        range: offset..offset,
        insert: " ".into(),
    };
    let edited = edit.apply(&input);
    let result = reparse(&tree.green().to_owned(), &errors, &edit, &edited, &options)
        .expect("the surrounding paragraphs allow incremental reuse");
    let (fresh, fresh_errors) = Parser::new(&edited, &options).parse_with_errors();
    assert_eq!(result.green, fresh.green().to_owned());
    assert_eq!(result.errors, fresh_errors);
    assert!(
        !fresh
            .descendants()
            .any(|node| node.kind() == K::CODE_FENCE_CLOSE)
    );
    let code = fresh.descendants().find_map(CodeBlock::cast).unwrap();
    assert_eq!(code.syntax().parent().unwrap().kind(), K::LIST_ITEM);
    assert!(!code.content_text().contains("Next."));
}

#[test]
fn commonmark_fence_in_quote_inside_list() {
    check(
        "- > ```\n  > code\n  > ```\n",
        &ParserOptions::for_flavor(Flavor::CommonMark),
    );
}

#[test]
fn commonmark_fence_on_quoted_list_marker_line() {
    check(
        "> - ```\n>   code\n>   ```\n",
        &ParserOptions::for_flavor(Flavor::CommonMark),
    );
}

#[test]
fn quarto_task_items_and_tabbed_continuations_preserve_cst() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    check("- [x] done\n", &options);
    check("- > foo\n  \tcode\n", &options);
}

#[test]
fn quarto_fancy_and_example_lists_preserve_cst() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for input in [
        include_str!("fixtures/cases/lists_fancy/input.md"),
        include_str!("fixtures/cases/lists_example_reset/input.md"),
        include_str!("fixtures/cases/list_restricted_marker_outdent/input.md"),
        "a. First\n\ni. Ninth\nj. Tenth\n",
    ] {
        check(input, &options);
    }
}

#[test]
fn four_space_rule_uses_configured_list_content_column() {
    let mut options = ParserOptions::for_flavor(Flavor::Quarto);
    options.extensions.four_space_rule = true;
    check("- first\n    - child\n", &options);
    check("- first\n  - second\n", &options);
}

#[test]
fn commonmark_html_keeps_unicode_whitespace_and_following_text() {
    check(
        "<div>\n\u{a0}\nvisible\n",
        &ParserOptions::for_flavor(Flavor::CommonMark),
    );
}

#[test]
fn quarto_pipe_table_accepts_lowercase_caption() {
    check(
        "table: Measurements\n\nA | B\n--|--\n1 | 2\n",
        &ParserOptions::for_flavor(Flavor::Quarto),
    );
}

#[test]
fn quarto_container_openers_respect_blank_before_rules() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    check("> first\n> > nested\n", &options);
    check("> text\n> ~~~\n> code\n> ~~~\n", &options);
    check("> text\n>\n> ~~~\n> code\n> ~~~\n", &options);
}

#[test]
fn quarto_promotes_standalone_container_images() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for input in [
        "> ![Caption](image.png)\n",
        "- ![Caption](image.png)\n",
        "> - ![Caption](image.png)\n",
        "> ![Caption](image.png)\n> continued\n",
    ] {
        check(input, &options);
    }
}

#[test]
fn lazy_quote_continuations_respect_dialect() {
    check(
        "> quoted\n: ordinary text\n",
        &ParserOptions::for_flavor(Flavor::CommonMark),
    );
    check(
        "> quoted\n- list\n",
        &ParserOptions::for_flavor(Flavor::Quarto),
    );
}

#[test]
fn reference_definitions_with_optional_indent_inside_quotes() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    for input in ["> [id]: /url\n", ">  [id]: /url\n", ">    [id]: /url\n"] {
        check(input, &options);
    }
}

#[test]
fn list_code_span_keeps_tab_straddling_content_column() {
    for flavor in [Flavor::CommonMark, Flavor::Quarto] {
        check("- ``foo\n\tbar``\n", &ParserOptions::for_flavor(flavor));
    }
}

#[test]
fn commonmark_quoted_heading_preserves_paragraph_prefix() {
    check(
        "> note\n> # title\n",
        &ParserOptions::for_flavor(Flavor::CommonMark),
    );
}

#[test]
fn quarto_list_and_quote_options_preserve_cst() {
    use panache_parser::PandocCompat;

    let mut options = ParserOptions::for_flavor(Flavor::Quarto);
    for compat in [
        PandocCompat::V3_9,
        PandocCompat::V3_10,
        PandocCompat::V3_11,
        PandocCompat::Latest,
    ] {
        options.pandoc_compat = compat;
        for input in [
            "- Outer\n  > 2. Child\n",
            "> 2. First\n> 3. Second\n",
            "- Outer\n\n  2. Child\n",
            "(@first) First\n(2@second) Second\n(@third) Third\n",
        ] {
            check(input, &options);
        }
    }
    for enabled in [false, true] {
        options.extensions.fancy_lists = enabled;
        options.extensions.example_lists = enabled;
        options.extensions.lists_without_preceding_blankline = enabled;
        for input in [
            "a. First\nb. Second\n",
            "(@first) First\n",
            "Intro\n- Item\n",
            "> Intro\n> - Item\n",
            "> Intro\n- Item\n",
        ] {
            check(input, &options);
        }
    }
}

#[test]
fn pandoc_list_interruption_respects_the_blank_line_extension() {
    let mut options = ParserOptions::for_flavor(Flavor::Pandoc);
    for (input, owner) in [
        ("Intro\n- Item\n", K::DOCUMENT),
        ("> Intro\n> - Item\n", K::BLOCK_QUOTE),
        ("> Intro\n> 3. Item\n", K::BLOCK_QUOTE),
        ("> Intro\n- Item\n", K::DOCUMENT),
    ] {
        options.extensions.lists_without_preceding_blankline = false;
        assert!(
            !check(input, &options)
                .descendants()
                .any(|node| node.kind() == K::LIST),
            "{input:?}"
        );

        options.extensions.lists_without_preceding_blankline = true;
        let list = check(input, &options)
            .descendants()
            .find(|node| node.kind() == K::LIST)
            .unwrap_or_else(|| panic!("expected a list in {input:?}"));
        assert_eq!(list.parent().unwrap().kind(), owner, "{input:?}");
    }
}

#[test]
fn pandoc_list_interruption_preserves_quoted_setext_headings() {
    let mut options = ParserOptions::for_flavor(Flavor::Pandoc);
    options.extensions.lists_without_preceding_blankline = true;
    let tree = check("> Intro\n> -\n", &options);
    let quote = tree.first_child().unwrap();
    assert_eq!(
        quote.children().map(|node| node.kind()).collect::<Vec<_>>(),
        [K::HEADING]
    );
}

#[test]
fn quarto_chained_container_edits_preserve_cst() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    let mut text = format!(
        "# Intro\n\n> - item\n>   a. child\n>   b. sibling\n\n{}",
        "Unaffected prose.\n\n".repeat(60)
    );
    let mut tree = check(&text, &options);
    let mut splices = 0;
    for (old, new) in [
        ("a. child", "1. child"),
        (">   b. sibling", ">\n>   b. sibling"),
    ] {
        let start = text.find(old).unwrap();
        let edit = Edit {
            range: start..start + old.len(),
            insert: new.into(),
        };
        text = edit.apply(&text);
        let expected = check(&text, &options);
        if let Some(result) = reparse(&tree.green().to_owned(), &[], &edit, &text, &options) {
            let updated = SyntaxNode::new_root(result.green);
            assert_eq!(updated.green(), expected.green());
            assert!(result.errors.is_empty());
            assert!(std::ptr::eq(
                tree.last_child().unwrap().green(),
                updated.last_child().unwrap().green()
            ));
            tree = updated;
            splices += 1;
        } else {
            tree = expected;
        }
    }
    assert!(splices > 0);
}

#[test]
fn quarto_list_and_quote_boundaries_preserve_cst() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for input in [
        "- item\n\n  second paragraph\n- sibling\n",
        "- item\n\n- second\n  continued\n",
        "-\n- content\n",
        "-\n  ordinary\n",
        include_str!("fixtures/cases/list_item_table_under_bare_marker/input.md"),
        "> - first\n>\n> - second\n",
        "> - first\n>   continuation\n",
        "- ` `\n  lazy",
        "- ```\n  code\n  ```\n",
        "> Title\n> =====\n",
        "> [id]: /x\n> [use][id]\n",
        "- a | b\n  --|--\n  x | y\n",
        include_str!("fixtures/cases/list_item_pipe_table_caption_after_pandoc/input.md"),
        include_str!("fixtures/cases/list_item_pipe_table_caption_before/input.md"),
        include_str!("fixtures/cases/list_item_pipe_table_continuation_blank_pandoc/input.md"),
        "> ::: note\n> text\n> :::\n",
        include_str!("fixtures/cases/list_item_fenced_div_marker_line_pandoc/input.md"),
        include_str!("fixtures/cases/blockquote_list_no_marker_continues_pandoc/input.md"),
        include_str!("fixtures/cases/lists_wrapping_nested/input.md"),
        include_str!("fixtures/cases/lists_nested/input.md"),
        include_str!("fixtures/cases/quoted_item_nested_quote_after_blank/input.md"),
        include_str!("fixtures/cases/blockquote_list_blockquote/input.md"),
        include_str!("fixtures/cases/blockquote_indented_code_continuation/input.md"),
        include_str!(
            "fixtures/cases/list_item_indented_code_marker_line_partial_overflow/input.md"
        ),
        include_str!("fixtures/cases/blockquote_lazy_fence_body_deindents_pandoc/input.md"),
        include_str!("fixtures/cases/list_item_overindented_fence_is_lazy_pandoc/input.md"),
        include_str!(
            "fixtures/cases/blockquote_lazy_tilde_fence_ends_quoted_list_item_pandoc/input.md"
        ),
        include_str!("fixtures/cases/blockquote_lazy_fence_ends_quoted_list_item_pandoc/input.md"),
        "> text\n> ***\n",
    ] {
        check(input, &options);
    }
}

#[test]
fn quarto_grid_table_at_quoted_list_item_opener() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    let input = "> - +---+\n>   | a |\n>   +---+\n";
    check(input, &options);
}

#[test]
fn shared_container_review_regressions() {
    let commonmark = ParserOptions::for_flavor(Flavor::CommonMark);
    let quarto = ParserOptions::for_flavor(Flavor::Quarto);
    for options in [&commonmark, &quarto] {
        check("- # Zoo\n\talpha\n", options);
    }
    check("> - a\n>\n>\n", &commonmark);
    for input in [
        "- a\n***\n- b\n",
        "- a\n# Heading\n- b\n",
        "- a\n> quote\n- b\n",
        "- [x]: /url\n",
        "- a\n  | prose\n",
        "> a\n> | prose\n",
        "- a\n    ====\n",
        "- > 2. a\n",
        "- - a\n\n    b\n",
        "- a\n\n  # h\n",
        "- ::: note\n  - a\n  :::\n",
        "> > a | b\n> ---|---\n",
        "> a | b\n> ---|---\n> - x | y\n",
        "> - a | b\n>   ---|---\n>   x | y\n",
    ] {
        check(input, &quarto);
    }
    check("- Term\n  : def\n", &quarto);
    let input = "- a\n\n  ---\n  x\n  ---\n";
    check(input, &quarto);
}

#[test]
fn quarto_nested_body_fixtures_preserve_cst() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for input in [
        include_str!("fixtures/cases/definition_list/input.md"),
        include_str!("fixtures/cases/definition_list_blockquote_continuation/input.md"),
        include_str!("fixtures/cases/definition_list_in_list_blockquote/input.md"),
        include_str!("fixtures/cases/definition_list_pandoc_bare_leading_list/input.md"),
        include_str!("fixtures/cases/footnote_bare_marker_body_heading/input.md"),
        include_str!("fixtures/cases/footnote_bare_marker_body_table/input.md"),
        include_str!("fixtures/cases/footnote_fenced_code_indent/input.md"),
        include_str!("fixtures/cases/definition_list_bare_marker_pandoc/input.md"),
        include_str!("fixtures/cases/definition_list_pandoc_loose_compact/input.md"),
        include_str!("fixtures/cases/definition_list_inner_list_no_blank/input.md"),
        include_str!("fixtures/cases/definition_list_in_list_item_nested/input.md"),
        include_str!("fixtures/cases/definition_list_lazy_marker_in_blockquote_pandoc/input.md"),
        include_str!("fixtures/cases/definition_list_nested_second_term_indent/input.md"),
        include_str!("fixtures/cases/footnote_def_paragraph/input.md"),
        include_str!("fixtures/cases/footnote_ref_in_footnote_def_is_text/input.md"),
        include_str!("fixtures/cases/footnote_definition_in_list_item/input.md"),
        include_str!("fixtures/cases/footnote_with_blockquote/input.md"),
        include_str!("fixtures/cases/footnote_marker_line_blocks/input.md"),
        include_str!("fixtures/cases/pipe_table_in_footnote_stops_at_note_marker/input.md"),
        include_str!("fixtures/cases/footnote_continuation_tab_indent_pandoc/input.md"),
        include_str!("fixtures/cases/footnote_paragraph_no_list_interrupt/input.md"),
        include_str!("fixtures/cases/definition_list_in_nested_blockquote_pandoc/input.md"),
        include_str!("fixtures/cases/definition_list_nesting/input.md"),
        include_str!("fixtures/cases/footnote_definition_list/input.md"),
        include_str!("fixtures/cases/definition_list_orphan_marker/input.md"),
        include_str!("fixtures/cases/definition_term_trailing_whitespace/input.md"),
    ] {
        check(input, &options);
    }
}

#[test]
fn quarto_body_boundaries_and_extension_overrides() {
    let mut options = ParserOptions::for_flavor(Flavor::Quarto);
    for input in [
        "Term  \r\n:\tdefinition\r\n\r\nNext\r\n~   sibling",
        "Term\n:   first\n    lazy\n\n    > quoted\n\nOutside\n",
        "Term\n\n\n: orphan\n",
        "Term\n:   body\n\n: caption\n\na | b\n--|--\nx | y\n",
        "[^id]: opener\nunderindented prose\n[^next]: sibling\n\nOutside\n",
        "[^id]:\n    # Heading\n\n    text\n\nOutside\n",
        "[^id]: body\n    [^next]: indented\n\nOutside\n",
        "::: note\nTerm\n:   body\n:::\nOutside\n",
        "::: note\n[^id]: body\n:::\nOutside\n",
        "- [^id]: marker-line note\n",
        "> [^id]: quoted note\n>     continuation\n> [^next]: sibling\n",
        "Term\n:   definition\n\n    [^id]: note\n\nOutside\n",
        "Term\n:   > quoted\n    > body\n:   next definition\n",
        "[^id]: term\n    :   definition\n\n[^next]: sibling\n",
        "[^id]: body\n\n    - list\n    - sibling\n\nOutside\n",
        "[^id]: body\n\n    ```\n    [^other]: code\n    ```\n[^other]: sibling\n",
    ] {
        check(input, &options);
    }
    for compat in [
        panache_parser::PandocCompat::V3_7,
        panache_parser::PandocCompat::Latest,
    ] {
        options.pandoc_compat = compat;
        check("Term\n: a\n\n  short continuation\n\nOutside\n", &options);
    }
    options.extensions.definition_lists = false;
    options.extensions.footnotes = false;
    check("Term\n~   text\n\n[^n]: body\n", &options);
}

#[test]
fn quarto_chained_body_edits_preserve_cst() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    let mut text = format!(
        "# Intro\n\nTerm\n:   definition text\n\n{}[^note]: note body\n\n{}",
        "A separator paragraph.\n\n".repeat(30),
        "Unaffected paragraph.\n\n".repeat(40)
    );
    let mut tree = check(&text, &options);
    for (old, new) in [
        ("definition text", "modified text"),
        ("[^note]", "[^renamed]"),
    ] {
        let start = text.find(old).unwrap();
        let edit = Edit {
            range: start..start + old.len(),
            insert: new.into(),
        };
        text = edit.apply(&text);
        let expected = check(&text, &options);
        let attempt = reparse(&tree.green().to_owned(), &[], &edit, &text, &options);
        if old == "[^note]" {
            assert!(attempt.is_none());
        } else {
            let result = attempt.expect("definition body text can be spliced");
            let updated = SyntaxNode::new_root(result.green);
            assert_eq!(updated.green(), expected.green());
            assert!(result.errors.is_empty());
            assert!(std::ptr::eq(
                tree.last_child().unwrap().green(),
                updated.last_child().unwrap().green()
            ));
        }
        tree = expected;
    }
}

#[test]
fn quarto_note_preserves_nested_block_diagnostics() {
    let input = "[^note]:\n    ```{r}\n    #| label: [\n    print(1)\n    ```\n";
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    assert!(!parse_with_errors(input, Some(options.clone())).1.is_empty());
    check(input, &options);
}

#[test]
fn quarto_body_tables_preserve_nested_prefixes() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    let input = include_str!("fixtures/cases/definition_body_table_nested_containers/input.md");
    check(input, &options);
}

#[test]
fn quarto_definition_marker_ends_definition_body_block() {
    check(
        include_str!("fixtures/cases/definition_marker_ends_definition_body_block/input.md"),
        &ParserOptions::for_flavor(Flavor::Quarto),
    );
}

#[test]
fn quarto_definition_marker_ends_list_item_block() {
    check(
        include_str!("fixtures/cases/definition_marker_ends_list_item_block/input.md"),
        &ParserOptions::for_flavor(Flavor::Quarto),
    );
}

#[test]
fn quarto_definition_marker_promotes_definition_body_term() {
    check(
        include_str!("fixtures/cases/definition_marker_promotes_definition_body_term/input.md"),
        &ParserOptions::for_flavor(Flavor::Quarto),
    );
}

#[test]
fn quarto_definition_marker_tab_straddle() {
    check(
        include_str!("fixtures/cases/definition_marker_tab_straddle/input.md"),
        &ParserOptions::for_flavor(Flavor::Quarto),
    );
}

#[test]
fn quarto_definition_continuation_tab_indent_pandoc() {
    check(
        include_str!("fixtures/cases/definition_continuation_tab_indent_pandoc/input.md"),
        &ParserOptions::for_flavor(Flavor::Quarto),
    );
}

#[test]
fn quarto_body_continuations_preserve_cst() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for input in [
        "> [^n]: note\n>\nOutside\n",
        "> [^n]: note\n>\n>\nOutside\n",
        "[^n]:\nUnindented text\n",
        "Term\n:   ```\n    code\n    ```\noutside\n",
        "[^n]: note\n# Heading\n",
        "[^a]: first\n\n    > quote\n    [^b]: next\n",
        "[^n]: note\n\n    ```\n    sample\n```\n",
        "- Term\n  :   `first\n  second`\n",
        "> Intro\n> [^n]: note\n",
        "> Term\n> :   first\n> :   second\n",
    ] {
        check(input, &options);
    }
}

#[test]
fn quarto_body_opening_precedence_preserves_cst() {
    let mut options = ParserOptions::for_flavor(Flavor::Quarto);
    for input in [
        "[^n]: [link]: https://example.com\n",
        "[^n]: | one\n    | two\n",
        "Term\n:   ***\n",
        "Before.\n\n---\n: orphan\n",
        "Term\n:   A | B\n    --|--\n    X | Y\n",
        "Term\n:   text\n\n    # Heading\n",
        "[^n]: Heading\n-------\n",
    ] {
        check(input, &options);
    }
    options.extensions.fenced_code_blocks = false;
    check("~~~text\n:   meaning\n", &options);
}

#[test]
fn quarto_wrapped_body_table_captions() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for input in [
        "[^n]: note\n\n    Table: A caption\n    Continued caption\n\n    A | B\n    --|--\n    X | Y\n",
        "[^n]: note\n\n    A | B\n    --|--\n    X | Y\n\n    Table: A caption\n    Continued caption\n",
    ] {
        check(input, &options);
    }
}

#[test]
fn quarto_fenced_math_in_note_preserves_openers() {
    let mut options = ParserOptions::for_flavor(Flavor::Quarto);
    options.extensions.tex_math_gfm = true;
    let input = "[^n]: note\n\n    ```math\n    x\n    ```\n";
    let tree = check(input, &options);
    assert!(
        tree.descendants()
            .any(|node| node.kind() == panache_parser::syntax::SyntaxKind::DISPLAY_MATH)
    );
}

#[test]
fn quarto_footnote_prose_containing_table_like_lines() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for body in [
        "    sentence with a literal | pipe\n\n",
        "    a sentence\n    - another sentence\n\n",
    ] {
        let input = format!("[^n]: note\n\n{}Outside\n", body.repeat(128));
        check(&input, &options);
    }
}

#[test]
fn grid_tables_preserve_cst_across_pandoc_compatibility_targets() {
    use panache_parser::{PandocCompat, syntax::SyntaxKind};

    let grid = "+-----+---------+\n| one | - first |\n|     | - next  |\n+=====+=========+\n| two | *three* |\n+-----+---------+\n";
    for compat in [PandocCompat::V3_11, PandocCompat::V3_12] {
        let mut options = ParserOptions::for_flavor(Flavor::Quarto);
        options.pandoc_compat = compat;
        for input in [
            grid.to_owned(),
            format!("Table: Leading caption\n\n{grid}"),
            format!("{grid}\n: Trailing caption\n"),
            grid.lines().map(|line| format!("> {line}\n")).collect(),
            format!(
                "- item\n\n{}\n- next\n",
                grid.lines()
                    .map(|line| format!("  {line}\n"))
                    .collect::<String>()
            ),
            format!(
                "[^note]: text\n\n{}\nOutside.\n",
                grid.lines()
                    .map(|line| format!("    {line}\n"))
                    .collect::<String>()
            ),
        ] {
            let tree = check(&input, &options);
            assert!(
                tree.descendants()
                    .any(|node| node.kind() == SyntaxKind::GRID_TABLE),
                "{input}"
            );
        }
        let mixed = include_str!("fixtures/cases/grid_table_mixed_blocks_pandoc/input.md");
        let tree = check(mixed, &options);
        let native = panache_parser::to_pandoc_ast_with_options(&tree, &options);
        let paragraph = if compat == PandocCompat::V3_11 {
            "Plain"
        } else {
            "Para"
        };
        assert!(
            native.contains(&format!("{paragraph} [ Str \"text\" ]")),
            "{native}"
        );
        assert!(native.contains("Header 1"), "{native}");

        check(&format!("::: note\n{grid}\n: Caption\n:::\n"), &options);
        check(&format!("A paragraph\n{grid}"), &options);
        options.extensions.grid_tables = false;
        check(
            "+-----+---------+\n| one | value   |\n+-----+---------+\n",
            &options,
        );
    }
}

#[test]
fn grid_table_container_fixtures_preserve_cst() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for input in [
        include_str!("fixtures/cases/blockquote_list_item_grid_table_rowspan/input.md"),
        include_str!("fixtures/cases/fenced_div_close_grid_table/input.qmd"),
        include_str!("fixtures/cases/grid_table_in_list_blockquote/input.md"),
        include_str!("fixtures/cases/grid_table_indented_is_paragraph/input.md"),
        include_str!("fixtures/cases/list_item_grid_table_caption_after_pandoc/input.md"),
        include_str!("fixtures/cases/list_item_grid_table_marker_line_pandoc/input.md"),
    ] {
        check(input, &options);
    }
}

#[test]
fn grid_table_boundaries() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for input in [
        "Table: Caption\n\n+---+\n| a |\n+---+\n",
        "# Heading\n+---+\n| a |\n+---+\n",
        "> +---+\n| a |\n> +---+\n",
        "- item\n\n  +---+\n| a |\n  +---+\n",
        "[^note]: +---+\n    | a |\n    +---+\n",
        "term\n\n:   +---+\n    | a |\n    +---+\n",
        "> ::: note\n> +---+\n> | a |\n> +---+\n>\n> : Caption\n> :::\n",
    ] {
        check(input, &options);
    }
}

#[test]
fn grid_table_cell_edit_preserves_cst() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    let input = format!(
        "# Intro\n\n+-------+-------+\n| alpha | beta  |\n+-------+-------+\n\n{}",
        "Unchanged paragraph.\n\n".repeat(60)
    );
    let tree = check(&input, &options);
    let offset = input.find("alpha").unwrap();
    let edit = Edit {
        range: offset..offset + "alpha".len(),
        insert: "gamma".into(),
    };
    let updated = edit.apply(&input);
    let expected = check(&updated, &options);
    let result = reparse(&tree.green().to_owned(), &[], &edit, &updated, &options)
        .expect("grid table cell edit can be spliced");
    assert_eq!(result.green, expected.green().to_owned());
    assert!(result.errors.is_empty());
}

#[test]
fn jupyter_table_lookahead_crosses_container_boundaries_safely() {
    let mut options = ParserOptions::for_flavor(Flavor::Quarto);
    options.extensions.tex_math_jupyter = true;
    check(
        "[^n]:\n    a | b\n    --|--\n    $x\n\nc | $y\nz$ | d\n--|--\n",
        &options,
    );
}

#[test]
fn grid_table_after_indented_quote_opener_is_lossless() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    check("10. a\n\n    > +---+\n    > | a |\n    > +---+\n", &options);
}

#[test]
fn grid_caption_ends_at_sibling_list_marker() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    check(
        "- +---+\n  | a |\n  +---+\n\n  Table: Caption\n- sibling\n",
        &options,
    );
}

#[test]
fn unfinished_grid_on_list_marker_line_stays_prose() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    check("- +---+\n  | a |\n  done\n", &options);
}

#[test]
fn pipe_caption_in_note_ends_at_div_closer() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    check(
        "[^n]: note\n\n    ::: note\n    a | b\n    --|--\n    x | y\n\n    : cap\n    :::\n",
        &options,
    );
}

#[test]
fn footnote_rule_indented_with_a_tab_is_not_setext() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    check("See [^n].\n\n[^n]:\n\t---\n", &options);
}

#[test]
fn lazy_definition_continuation_preserves_nested_list_indent() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    check("Term\n:   definition\n    - `one\n  two`\n", &options);
}

#[test]
fn lazy_quote_continuation_after_body_blank_classifies_heading() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for input in [
        "> Term\n> :   definition\n>\n# Heading\n",
        "> Term\n> :   definition\n>\n# Heading\nText inside the quote.\n",
    ] {
        check(input, &options);
    }
}

#[test]
fn dash_rules_do_not_claim_colon_prose_as_table_captions() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for input in [": prose\n\n- - -\n", "--- ---\n: prose\n"] {
        check(input, &options);
    }
}

#[test]
fn definition_opener_can_start_a_pipe_prefixed_term() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    check("Term\n:   | literal\n    : def\n", &options);
}

#[test]
fn pandoc_tilde_math_fence_does_not_interrupt_quoted_prose() {
    let mut options = ParserOptions::for_flavor(Flavor::Quarto);
    options.extensions.tex_math_gfm = true;
    check("> prose\n> ~~~math\n> x\n> ~~~\n", &options);
}

#[test]
fn dash_table_fixtures_preserve_cst() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for input in [
        include_str!("fixtures/cases/adjacent_simple_then_pipe_table_captions/input.md"),
        include_str!("fixtures/cases/definition_body_table_caption/input.md"),
        include_str!("fixtures/cases/definition_body_table_nested_containers/input.md"),
        include_str!("fixtures/cases/definition_body_table_no_caption/input.md"),
        include_str!("fixtures/cases/issue_224_simple_table_short_header_losslessness/input.md"),
        include_str!("fixtures/cases/issue_398_headerless_multiline_dash_closer/input.md"),
        include_str!("fixtures/cases/list_item_simple_table_self_indent_pandoc/input.md"),
        include_str!("fixtures/cases/multiline_table_basic/input.md"),
        include_str!("fixtures/cases/multiline_table_blank_after_opener/input.md"),
        include_str!("fixtures/cases/multiline_table_caption/input.md"),
        include_str!("fixtures/cases/multiline_table_caption_after/input.md"),
        include_str!("fixtures/cases/multiline_table_caption_in_blockquote/input.md"),
        include_str!("fixtures/cases/multiline_table_headerless/input.md"),
        include_str!("fixtures/cases/multiline_table_headerless_single_column/input.md"),
        include_str!("fixtures/cases/multiline_table_headerless_single_column_doc_start/input.md"),
        include_str!("fixtures/cases/multiline_table_headerless_single_column_no_closer/input.md"),
        include_str!("fixtures/cases/multiline_table_in_div_stops_at_closer/input.md"),
        include_str!("fixtures/cases/multiline_table_in_list_blockquote/input.md"),
        include_str!("fixtures/cases/multiline_table_inline_formatting/input.md"),
        include_str!("fixtures/cases/multiline_table_no_blank_rows/input.md"),
        include_str!("fixtures/cases/multiline_table_single_col_code_fence/input.md"),
        include_str!("fixtures/cases/multiline_table_single_row/input.md"),
        include_str!("fixtures/cases/multiline_table_spaced_top_border/input.md"),
        include_str!("fixtures/cases/multiline_table_stops_at_blockquote_blank/input.md"),
        include_str!("fixtures/cases/multiline_table_two_dash_full_width/input.md"),
        include_str!("fixtures/cases/multiline_table_two_dash_headerless_single_column/input.md"),
        include_str!("fixtures/cases/simple_table/input.md"),
        include_str!("fixtures/cases/simple_table_closer_before_div_closer/input.md"),
        include_str!("fixtures/cases/simple_table_header_closer_requires_rows/input.md"),
        include_str!("fixtures/cases/simple_table_header_with_closer/input.md"),
        include_str!("fixtures/cases/simple_table_headerless_multi_column_no_closer/input.md"),
        include_str!("fixtures/cases/simple_table_headerless_single_column/input.md"),
        include_str!("fixtures/cases/simple_table_headerless_single_column_no_closer/input.md"),
        include_str!("fixtures/cases/simple_table_in_div_stops_at_closer/input.md"),
        include_str!("fixtures/cases/simple_table_in_footnote_stops_at_note_marker/input.md"),
        include_str!("fixtures/cases/simple_table_in_list_blockquote/input.md"),
        include_str!("fixtures/cases/simple_table_in_list_item_stops_at_sibling_marker/input.md"),
        include_str!("fixtures/cases/simple_table_in_nested_item_stops_at_band_marker/input.md"),
        include_str!("fixtures/cases/simple_table_stops_at_div_closer_in_quote/input.md"),
        include_str!("fixtures/cases/simple_table_wide_cell/input.md"),
        ": Caption\n\nA    B\n--- ---\nx    y\n",
        "-------\nA    B\n--- ---\nx    y\n-------\n\n: Caption\n",
        "-------\nA    B\n--- ---\nx    y\n-------\n: Caption\n",
        "- item\n--- ---\nx    y\n",
        "- A    B\n  --- ---\n  x    y\n",
        "> ------\n> title\n----- ------\n> data\n> --------\n",
    ] {
        check(input, &options);
    }
}

#[test]
fn dash_tables_match_pinned_pandoc_native() {
    use panache_parser::{pandoc_ast::normalize_native, to_pandoc_ast_with_options};

    let options = ParserOptions::for_flavor(Flavor::Quarto);
    macro_rules! check_native {
        ($fixture:literal) => {{
            let input = include_str!(concat!(
                "fixtures/pandoc-conformance/corpus/",
                $fixture,
                "/input.md"
            ));
            let expected = include_str!(concat!(
                "fixtures/pandoc-conformance/corpus/",
                $fixture,
                "/expected.native"
            ));
            let tree = check(input, &options);
            assert_eq!(
                normalize_native(&to_pandoc_ast_with_options(&tree, &options)),
                normalize_native(expected),
                "{}",
                $fixture,
            );
        }};
    }
    check_native!("0123-imported-multiline_table_caption");
    check_native!("0124-imported-multiline_table_caption_after");
    check_native!("0490-block-simple-table-headerless-single-column");
    check_native!("0541-block-blockquote-simple-table-aligns");
}

#[test]
fn dash_tables_respect_extension_overrides() {
    use panache_parser::syntax::SyntaxKind;

    let simple = "A   B\n--- ---\nx   y\n";
    let multiline = "-------\nA   B\n--- ---\nx   y\n\nz   w\n-------\n";
    for (input, kind) in [
        (simple, SyntaxKind::SIMPLE_TABLE),
        (multiline, SyntaxKind::MULTILINE_TABLE),
    ] {
        let mut options = ParserOptions::for_flavor(Flavor::Quarto);
        let contains_table = |options: &ParserOptions| {
            check(input, options)
                .descendants()
                .any(|n| n.kind() == kind)
        };
        assert!(contains_table(&options));
        match kind {
            SyntaxKind::SIMPLE_TABLE => options.extensions.simple_tables = false,
            _ => options.extensions.multiline_tables = false,
        }
        assert!(!contains_table(&options));
    }

    let mut options = ParserOptions::for_flavor(Flavor::CommonMark);
    options.extensions.multiline_tables = true;
    check(
        include_str!("../../../tests/fixtures/cases/multiline_table_reference_commonmark/input.md"),
        &options,
    );
}

#[test]
fn dash_table_edits_preserve_cst() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for table in [
        "Name   Year\n------ ----\nalpha  2026\n",
        "-----------\nName   Year\n------ ----\nalpha  2026\n\nbeta   2027\n-----------\n",
    ] {
        let mut input = format!("# Intro\n\n{table}\n{}", "After.\n\n".repeat(60));
        let mut tree = check(&input, &options);
        for (old, new) in [("alpha", "gamma"), ("2026", "2028")] {
            let offset = input.find(old).unwrap();
            let edit = Edit {
                range: offset..offset + old.len(),
                insert: new.into(),
            };
            input = edit.apply(&input);
            let result = reparse(&tree.green().to_owned(), &[], &edit, &input, &options)
                .expect("table cell edit can be spliced");
            let expected = check(&input, &options);
            assert_eq!(result.green, expected.green().to_owned());
            assert!(result.errors.is_empty());
            let updated = SyntaxNode::new_root(result.green);
            assert!(std::ptr::eq(
                tree.last_child().unwrap().green(),
                updated.last_child().unwrap().green()
            ));
            tree = updated;
        }
    }
}

#[test]
fn dash_table_respects_containing_blocks() {
    use panache_parser::syntax::SyntaxKind;

    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for (input, kind) in [
        ("> # Heading\n> --- ---\n> x    y\n", SyntaxKind::HEADING),
        (
            "> ```text\n> --- ---\n> x    y\n> ```\n",
            SyntaxKind::CODE_BLOCK,
        ),
        (
            "[^n]: Table: Caption\n\n    A    B\n    --- ---\n    x    y\n\nOutside.\n",
            SyntaxKind::TABLE_CAPTION,
        ),
        (
            "[^n]: ---------\n    A    B\n    --- ---\n    x    y\n    ---------\n\nOutside.\n",
            SyntaxKind::MULTILINE_TABLE,
        ),
    ] {
        assert!(
            check(input, &options)
                .descendants()
                .any(|node| node.kind() == kind)
        );
    }

    for input in [
        "- Table: Simple caption\n\n  A    B\n  --- ---\n  x    y\n\n- Next\n",
        "> - : Multiline caption\n>\n>   --------\n>   A    B\n>   --- ---\n>   x    y\n>   --------\n>\n> - Next\n",
        "- A    B\n  --- ---\n  x    y\n\n  : Trailing caption\n\n- Next\n",
        "> + --------\n>   A    B\n>   --- ---\n>   x    y\n>   --------\n>\n>   : Trailing caption\n>\n> + Next\n",
        "- Intro\n\n  A    B\n  --- ---\n  x    y\n\n  : Trailing caption\n\n- Next\n",
    ] {
        let tree = check(input, &options);
        let caption = tree
            .descendants()
            .find(|node| node.kind() == SyntaxKind::TABLE_CAPTION)
            .unwrap();
        assert!(
            caption
                .ancestors()
                .any(|node| node.kind() == SyntaxKind::LIST_ITEM),
            "{input}\n{tree:#?}"
        );
    }

    let input = "::: note\n\n- item\n\n  A    B\n  --- ---\n  x    y\n:::\n\nOutside.\n";
    assert!(
        !check(input, &options)
            .descendants()
            .any(|node| node.kind() == SyntaxKind::SIMPLE_TABLE)
    );
    for input in [
        "> ::: note\n> A    B\n> --- ---\n> x    y\n> :::\n\nOutside.\n",
        "> ::: note\n> --------\n> A    B\n> --- ---\n> x    y\n> --------\n>\n> : Caption\n> :::\n\nOutside.\n",
    ] {
        let tree = check(input, &options);
        assert!(
            tree.descendants()
                .any(|node| node.kind() == SyntaxKind::DIV_FENCE_CLOSE)
        );
        assert!(tree.descendants().any(|node| matches!(
            node.kind(),
            SyntaxKind::SIMPLE_TABLE | SyntaxKind::MULTILINE_TABLE
        )));
    }
}

#[test]
fn dash_table_review_container_regressions() {
    use panache_parser::syntax::SyntaxKind as K;
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for (input, kind, count) in [
        (
            "- > - A    B\n  >   --- ---\n  >   x    y\n  >\n  >   : Caption\n",
            K::TABLE_CAPTION,
            1,
        ),
        (
            "10. Intro\n\n    > A    B\n    > --- ---\n    > x    y\n",
            K::SIMPLE_TABLE,
            1,
        ),
        (
            "- > A    B\n  > --- ---\n  > x    y\n- sibling\n",
            K::LIST_ITEM,
            2,
        ),
        (
            "[^n]: Text\n\n    A    B\n    --- ---\n    x    y\nOther\n\nSee [^n].\n",
            K::TABLE_ROW,
            2,
        ),
        (
            "> ::: note\n> --------\n> A    B\n> --- ---\n> x    y\n>   :::\n> --------\n> :::\n",
            K::MULTILINE_TABLE,
            1,
        ),
        (
            "10. Intro\n\n    --------\n    A    B\n    --- ---\n    x    y\n    --------\n",
            K::MULTILINE_TABLE,
            1,
        ),
        (
            "10. Intro\n\n    Table: Caption\n\n    A    B\n    --- ---\n    x    y\n",
            K::TABLE_CAPTION,
            1,
        ),
        (
            "> A    B\n> --- ---\n> x    y\n\n: Caption\n",
            K::TABLE_CAPTION,
            0,
        ),
        (
            "A    B\n--- ---\nx    y\n--- ---\n: Caption\n",
            K::TABLE_ROW,
            1,
        ),
        (
            "- <https://x.test>    B\n  ----------------- ---\n  x                 y\n\n  : Caption\n",
            K::TABLE_CAPTION,
            1,
        ),
        (
            "- [x] A    B\n  --- ---\n  x    y\n\n  : Caption\n",
            K::TABLE_CAPTION,
            1,
        ),
    ] {
        let tree = check(input, &options);
        assert_eq!(
            tree.descendants()
                .filter(|node| node.kind() == kind)
                .count(),
            count,
            "{input}\n{tree:#?}"
        );
    }

    let task_header = check(
        "- [x] A    B\n  --- ---\n  x    y\n\n  : Caption\n",
        &options,
    );
    assert!(
        task_header
            .descendants()
            .any(|node| node.kind() == K::TABLE_HEADER && node.to_string().starts_with("[x]"))
    );
    assert!(
        !task_header
            .descendants_with_tokens()
            .any(|element| element.kind() == K::TASK_CHECKBOX)
    );

    let unicode = "* --- ---\n  A\n  abcé\n  --- ---\n";
    assert_eq!(
        Parser::new(unicode, &options)
            .parse_with_errors()
            .0
            .to_string(),
        unicode
    );

    let mut disabled = options;
    disabled.extensions.table_captions = false;
    let tree = check("A    B\n--- ---\nx    y\n\nTable: Caption\n", &disabled);
    assert!(
        !tree
            .descendants()
            .any(|node| node.kind() == K::TABLE_CAPTION)
    );
}

#[test]
fn dash_table_review_incremental_regressions() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    use panache_parser::syntax::SyntaxKind as K;
    for (body, anchor, insert, kind) in [
        (
            "--- ---\na   b\n\nc   d\n-------\n\n",
            "-------",
            "\n",
            K::MULTILINE_TABLE,
        ),
        (
            "A    B\n--- ---\nx    y\n\nOutside.\n\n",
            "Outside.",
            "Table: Caption\n",
            K::TABLE_CAPTION,
        ),
    ] {
        let input = format!("{body}{}", "Unrelated paragraph.\n\n".repeat(60));
        let tree = check(&input, &options);
        let start = input.find(anchor).unwrap();
        let edit = Edit {
            range: start..start,
            insert: insert.into(),
        };
        let updated = edit.apply(&input);
        let full = check(&updated, &options);
        assert!(full.descendants().any(|node| node.kind() == kind));
        let reparsed = reparse(&tree.green().to_owned(), &[], &edit, &updated, &options);
        if let Some(reparsed) = reparsed {
            assert_eq!(reparsed.green, full.green().to_owned());
            assert!(reparsed.errors.is_empty());
        }
    }
}

#[test]
fn quarto_html_extension_overrides_preserve_cst() {
    use panache_parser::syntax::SyntaxKind as K;

    let input = "<div id=\"note\">\n\n**Body**\n\n</div>\n\n<pre>\n**Raw**\n</pre>\n";
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    let tree = check(input, &options);
    assert!(
        tree.descendants()
            .any(|node| node.kind() == K::HTML_BLOCK_DIV)
    );
    assert!(
        tree.descendants()
            .any(|node| node.kind() == K::HTML_BLOCK_RAW)
    );
    assert_eq!(
        tree.descendants()
            .filter(|node| node.kind() == K::STRONG)
            .count(),
        1
    );

    let mut overridden = options.clone();
    overridden.extensions.native_divs = false;
    for markdown in [false, true] {
        overridden.extensions.markdown_in_html_blocks = markdown;
        assert!(
            !check(input, &overridden)
                .descendants()
                .any(|node| node.kind() == K::HTML_BLOCK_DIV)
        );
    }

    overridden.extensions.raw_html = false;
    for input in [input, "> <div>**Body**</div>\n", "- <div>**Body**</div>\n"] {
        assert!(!check(input, &overridden).descendants().any(|node| {
            matches!(
                node.kind(),
                K::HTML_BLOCK | K::HTML_BLOCK_DIV | K::HTML_BLOCK_RAW
            )
        }));
    }
}

#[test]
fn pandoc_html_subparses_keep_enclosing_labels() {
    use std::sync::Arc;

    let input = concat!(
        "<div>\n\n",
        "<div>\n\n",
        "[body][cached] and [local][omitted].\n\n",
        "[omitted]: /omitted\n\n",
        "</div>\n\n",
        "</div>[tail][cached]<div>[peeled][cached]</div>[after][cached]\n",
        "\n",
        "- > <!--outer--><!--inner--> [probe][cached]\n",
        "  > continued\n",
        "- sibling\n",
    );
    let mut options = ParserOptions::for_flavor(Flavor::Quarto);
    let expected_links = [
        "[body][cached]",
        "[tail][cached]",
        "[peeled][cached]",
        "[after][cached]",
        "[probe][cached]",
    ];
    for labels in [
        None,
        Some(Arc::new(Default::default())),
        Some(Arc::new(["cached".into()].into())),
    ] {
        options.refdef_labels = labels;
        let mut trees = vec![Parser::new_fragment(input, &options).parse_with_errors()];
        if options.refdef_labels.is_some() {
            trees.push(Parser::new(input, &options).parse_with_errors());
        }
        for parsed in trees {
            let (tree, errors) = parsed;
            assert!(errors.is_empty());
            assert_eq!(tree.text(), input);
            let links: Vec<_> = tree
                .descendants()
                .filter(|node| {
                    node.kind() == K::LINK
                        && node
                            .parent()
                            .is_some_and(|parent| matches!(parent.kind(), K::PARAGRAPH | K::PLAIN))
                })
                .map(|node| node.to_string())
                .collect();
            if options
                .refdef_labels
                .as_ref()
                .is_some_and(|labels| labels.contains("cached"))
            {
                assert_eq!(links, expected_links);
            } else {
                assert!(links.is_empty(), "{links:?}\n{tree:#?}");
            }
            assert!(
                tree.descendants().any(|node| {
                    matches!(node.kind(), K::PLAIN | K::PARAGRAPH)
                        && node.text() == " [probe][cached]\n  > continued\n"
                }),
                "{tree:#?}"
            );
            let list = tree.children().find(|node| node.kind() == K::LIST).unwrap();
            assert_eq!(
                list.children()
                    .filter(|node| node.kind() == K::LIST_ITEM)
                    .count(),
                2
            );
        }
    }
}

#[test]
fn pandoc_html_lifted_definition_quote() {
    check(
        "<div>\n\nTerm\n:\n>\na\nb\n:\n</div>\n",
        &ParserOptions::for_flavor(Flavor::Quarto),
    );
}

#[test]
fn pandoc_html_probe_list_item() {
    check(
        "<!--a-->- a\n- <!--b--> tail\n  second\n",
        &ParserOptions::for_flavor(Flavor::Quarto),
    );
}

#[test]
fn pandoc_html_lifted_setext() {
    check(
        "<div>\n\n# Heading\n---\n\n</div>\n",
        &ParserOptions::for_flavor(Flavor::Quarto),
    );
}

#[test]
fn pandoc_html_probe_quoted_fence() {
    check(
        "<!--a-->> ```\n> code\n> ```\ncontinued\n",
        &ParserOptions::for_flavor(Flavor::Quarto),
    );
}

#[test]
fn pandoc_html_probe_footnote() {
    check(
        "<!--a-->[^n]: Note\n- item\n\nHere.[^n]\n",
        &ParserOptions::for_flavor(Flavor::Quarto),
    );
}

#[test]
fn pandoc_html_lifted_list_before_definition() {
    check(
        "<div>\n\n- a\n*b*\n: c\n\n</div>\n",
        &ParserOptions::for_flavor(Flavor::Quarto),
    );
}

#[test]
fn pandoc_html_probe_limits_fusion_to_its_first_line() {
    let input = concat!(
        "<!--outer-->::: note\n\n",
        "> <!--later--> tail\n",
        "> continued\n",
        "\n",
        ":::\n\n",
        "Outside.\n",
    );
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    let (tree, errors) = Parser::new(input, &options).parse_with_errors();
    assert!(errors.is_empty());
    assert_eq!(tree.text(), input);
    let div = tree
        .children()
        .find(|node| node.kind() == K::FENCED_DIV)
        .unwrap();
    let quote = div
        .children()
        .find(|node| node.kind() == K::BLOCK_QUOTE)
        .unwrap();
    let paragraphs: Vec<_> = quote
        .children()
        .filter(|node| matches!(node.kind(), K::PARAGRAPH | K::PLAIN))
        .map(|node| node.to_string())
        .collect();
    assert_eq!(paragraphs, [" tail\n", "continued\n"], "{tree:#?}");
    assert_eq!(tree.last_child().unwrap().text(), "Outside.\n");
}

#[test]
fn quarto_html_container_boundaries_are_lossless() {
    use panache_parser::syntax::SyntaxKind as K;

    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for input in [
        include_str!("fixtures/cases/html_block_comment_in_list_blockquote/input.md"),
        "- > <!-- hi\n  > --> trailing\n  > text\n- next\n",
        "- > <div>\n  > inside\n- next\n  </div>\n",
        "- > prose\n  > <div>\n  > text\n  > </div>\n- next\n",
        "> - prose\n>   <div>\n>   text\n>   </div>\n> - next\n",
        "> - text\n>   \n>   <div>\n>   text\n>   </div>\n> - next\n",
        "- <pre>\n  **raw**\n  </pre>\n- next\n",
        "> <div>\n> **body**\n> </div>\n\nnext\n",
    ] {
        let tree = check(input, &options);
        let block = tree
            .descendants()
            .find(|node| matches!(node.kind(), K::HTML_BLOCK_DIV | K::HTML_BLOCK_RAW))
            .expect("a container owns the HTML block");
        assert!(!block.to_string().contains("next"), "{input}");
    }
}

#[test]
fn quarto_html_edits_preserve_cst() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    let mut input = format!(
        "# HTML\n\n> - <div id=\"a\">\n>   Body text here.\n>   </div>\n> - next\n\n{}",
        "Distant paragraph.\n\n".repeat(60)
    );
    let mut tree = check(&input, &options);
    for (before, after) in [
        ("a\">", "b\">"),
        ("Body text here.", "Body **text** here."),
        (">   </div>\n", ""),
        ("> - next\n", ">   </div>\n> - next\n"),
    ] {
        let start = input.find(before).unwrap();
        let edit = Edit {
            range: start..start + before.len(),
            insert: after.into(),
        };
        input = edit.apply(&input);
        let expected = check(&input, &options);
        let result = reparse(&tree.green().to_owned(), &[], &edit, &input, &options);
        if before == "Body text here." {
            assert!(
                result.is_some(),
                "a local HTML-body edit should reuse the rest of the tree"
            );
        }
        if let Some(result) = result {
            assert_eq!(result.green, expected.green().to_owned());
            assert!(result.errors.is_empty());
        }
        tree = expected;
    }
}

#[test]
fn quarto_html_edits_can_pair_across_a_reparse_region() {
    use panache_parser::syntax::SyntaxKind as K;

    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for (prefix, insert, kind) in [
        ("<div bad.name=x>\n\n", "</div>\n\n", K::HTML_BLOCK_RAW),
        ("<hr\n\n", ">\n\n", K::HTML_BLOCK),
    ] {
        let input = format!("{prefix}{}", "More text.\n\n".repeat(60));
        let tree = check(&input, &options);
        assert!(!tree.descendants().any(|node| node.kind() == kind));
        let start = input.rfind("More text.").unwrap();
        let edit = Edit {
            range: start..start,
            insert: insert.into(),
        };
        let updated = edit.apply(&input);
        let expected = check(&updated, &options);
        assert!(expected.descendants().any(|node| node.kind() == kind));
        assert!(reparse(&tree.green().to_owned(), &[], &edit, &updated, &options).is_none());
    }
}

#[test]
fn quarto_html_review_container_regressions() {
    use panache_parser::syntax::SyntaxKind as K;

    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for (input, expected_kind) in [
        (
            "- > Quote.\n  >\n  > ::: box\n  > <!-- a --> tail\n  > :::\n  > Outside\n",
            K::DIV_FENCE_CLOSE,
        ),
        (
            "- <div id=\"box\">hi</div>\n  more\n- after\n",
            K::HTML_BLOCK_DIV,
        ),
        ("> <hr\n> :   Definition\n", K::DEFINITION_LIST),
    ] {
        let tree = check(input, &options);
        assert!(
            tree.descendants().any(|node| node.kind() == expected_kind),
            "{tree:#?}"
        );
    }

    let input = "- >\n  > <!--a--><!--b--> tail\n  > next\n";
    {
        let tree = check(input, &options);
        assert_eq!(tree.to_string(), input);
        assert_eq!(
            tree.descendants()
                .filter(|node| node.kind() == K::HTML_BLOCK_RAW)
                .count(),
            2
        );
        assert!(tree.descendants().any(|node| {
            node.kind() == K::PARAGRAPH && node.to_string().contains(" tail\n  > next")
        }));
    }

    let input = "Term\n\n:   > a\n    > <div\n    > id=x>\n    > </div>\n";
    let (tree, errors) = Parser::new(input, &options).parse_with_errors();
    assert!(errors.is_empty());
    assert_eq!(tree.to_string(), input);
    assert!(
        tree.descendants_with_tokens()
            .filter_map(|element| element.into_token())
            .any(|token| token.kind() == K::ATTR_ID && token.text() == "x"),
        "{tree:#?}"
    );
}

#[test]
fn quarto_html_comment_fusion_stays_local() {
    use panache_parser::syntax::SyntaxKind as K;

    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for (tail, kind) in [
        ("  > <!--a--> tail\n  > next\n  >\n", K::PARAGRAPH),
        ("  > <!--a--> # Head\n", K::HEADING),
    ] {
        let input = format!("- > Quote.\n  >\n{}", tail.repeat(128));
        let tree = check(&input, &options);
        assert_eq!(
            tree.descendants()
                .filter(|node| node.kind() == K::HTML_BLOCK_RAW)
                .count(),
            128
        );
        assert_eq!(
            tree.descendants()
                .filter(|node| node.kind() == kind
                    && node
                        .prev_sibling()
                        .is_some_and(|node| node.kind() == K::HTML_BLOCK_RAW))
                .count(),
            128
        );
    }
}

#[test]
fn quarto_html_reparse_reuses_only_independent_prose() {
    use panache_parser::syntax::SyntaxKind as K;

    let options = ParserOptions::for_flavor(Flavor::Quarto);
    let input = "<div\n\nsome bad.name attribute\n>\n\nBody\n";
    let tree = check(input, &options);
    let start = input.find("bad.name").unwrap();
    let edit = Edit {
        range: start..start + "bad.name".len(),
        insert: "goodname".into(),
    };
    let updated = edit.apply(input);
    assert!(
        check(&updated, &options)
            .descendants()
            .any(|node| node.kind() == K::HTML_BLOCK_DIV)
    );
    assert!(reparse(&tree.green().to_owned(), &[], &edit, &updated, &options).is_none());

    for completed_tag in [
        "<div>closed</div>\n\n",
        "<div\nid=\"summary\">\n\nBody.\n\n</div>\n\n",
        "> <div\n> title=\"quotes > inside\"\n> >\n> body\n> </div>\n\n",
    ] {
        let input = format!(
            "{completed_tag}{}A person cant finish yet.\n",
            "Earlier text.\n\n".repeat(60)
        );
        let tree = check(&input, &options);
        let start = input.find("cant").unwrap() + 3;
        let edit = Edit {
            range: start..start,
            insert: "'".into(),
        };
        let updated = edit.apply(&input);
        let result = reparse(&tree.green().to_owned(), &[], &edit, &updated, &options)
            .expect("a closed tag cannot block token reuse in distant prose");
        assert_eq!(result.strategy, ReparseStrategy::Token);
        assert_eq!(result.green, check(&updated, &options).green().to_owned());
    }
}

#[test]
fn quarto_html_preserves_list_and_quote_boundaries() {
    use panache_parser::{
        pandoc_ast::normalize_native, syntax::SyntaxKind as K, to_pandoc_ast_with_options,
    };
    let options = ParserOptions::for_flavor(Flavor::Quarto);

    let input = include_str!(
        "fixtures/pandoc-conformance/corpus/0616-block-html-before-sibling-fenced-div/input.md"
    );
    let expected = include_str!(
        "fixtures/pandoc-conformance/corpus/0616-block-html-before-sibling-fenced-div/expected.native"
    );
    {
        let tree = check(input, &options);
        assert_eq!(tree.to_string(), input);
        assert_eq!(
            normalize_native(&to_pandoc_ast_with_options(&tree, &options)),
            normalize_native(expected)
        );
        assert_eq!(
            tree.descendants()
                .filter(|node| node.kind() == K::FENCED_DIV)
                .count(),
            1
        );
    }

    let input = "> - item\n  <div>body</div>\n";
    let tree = Parser::new(input, &options).parse_with_errors().0;
    assert_eq!(tree.to_string(), input);
    assert!(
        tree.descendants()
            .any(|node| node.kind() == K::HTML_BLOCK_DIV)
    );

    for (input, owner) in [
        ("- <div>x</div>\nnext\n", K::LIST_ITEM),
        ("> <div>x</div>\nnext\n", K::BLOCK_QUOTE),
    ] {
        let tree = Parser::new(input, &options).parse_with_errors().0;
        assert_eq!(tree.to_string(), input);
        let container = tree
            .descendants()
            .find(|node| node.kind() == owner)
            .unwrap();
        assert!(container.children().any(|node| {
            matches!(node.kind(), K::PARAGRAPH | K::PLAIN) && node.to_string() == "next\n"
        }));
    }
}

#[test]
fn quarto_html_task_item_keeps_matched_tags_together() {
    use panache_parser::{
        pandoc_ast::normalize_native, syntax::SyntaxKind as K, to_pandoc_ast_with_options,
    };
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    let input = "- [ ] <div>\n  **bold**\n  </div>\n";
    let tree = Parser::new(input, &options).parse_with_errors().0;
    assert_eq!(tree.to_string(), input);
    assert_eq!(
        normalize_native(&to_pandoc_ast_with_options(&tree, &options)),
        normalize_native(
            r#"[ BulletList [[ Plain [Str "\9744"], Div ("", [], []) [Para [Strong [Str "bold"]]] ]] ]"#
        )
    );
    assert!(
        tree.descendants()
            .any(|node| node.kind() == K::HTML_BLOCK_DIV
                && node.to_string().starts_with("<div>")
                && node.descendants().any(|node| node.kind() == K::STRONG))
    );
}

#[test]
fn quarto_html_comment_preserves_a_fence_with_blank_content() {
    use panache_parser::syntax::SyntaxKind as K;
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    let input = "<!--a-->```javascript\n\nlet x=1;\n```\n\nAfter.\n";
    let tree = check(input, &options);
    let code = tree
        .descendants()
        .find(|node| node.kind() == K::CODE_BLOCK)
        .unwrap();
    assert_eq!(code.to_string(), "```javascript\n\nlet x=1;\n```\n");
}

#[test]
fn quarto_html_comment_before_complete_tags_stays_local() {
    use panache_parser::syntax::SyntaxKind as K;
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    let input = format!(
        "- > Intro.\n  >\n{}",
        "  > <!--a--><div>x</div>\n".repeat(500)
    );
    let tree = check(&input, &options);
    assert_eq!(
        tree.descendants()
            .filter(|node| node.kind() == K::HTML_BLOCK_DIV)
            .count(),
        500
    );
}

#[test]
fn quarto_html_looking_code_preserves_distant_token_reuse() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for (fence, listing) in [
        ("```", "<div\n".repeat(8000) + ">\n"),
        ("~~~", "<div>text</div>\n".repeat(8000)),
    ] {
        let input = format!(
            "Inline <em>example</em>.\n\n{fence}text\n{listing}{fence}\n\n<hr>\n\nA person cant finish yet.\n"
        );
        let tree = check(&input, &options);
        let start = input.find("cant").unwrap() + 3;
        let edit = Edit {
            range: start..start,
            insert: "'".into(),
        };
        let updated = edit.apply(&input);
        let result = reparse(&tree.green().to_owned(), &[], &edit, &updated, &options)
            .expect("HTML-looking code leaves the distant prose edit eligible for reuse");
        assert_eq!(result.strategy, ReparseStrategy::Token);
        assert_eq!(result.green, check(&updated, &options).green().to_owned());
    }
}

#[test]
fn quarto_html_comment_keeps_structural_tails_across_blank_lines() {
    use panache_parser::syntax::SyntaxKind as K;
    let options = ParserOptions::for_flavor(Flavor::Quarto);

    for (tail, kind) in [
        ("<pre>\n\n*raw*\n</pre>\n", K::HTML_BLOCK_RAW),
        ("<div>\n\n*body*\n\n</div>\n", K::HTML_BLOCK_DIV),
        ("::: note\n\n*body*\n\n:::\n", K::FENCED_DIV),
        ("::: note\n\n```text\n:::\n```\n\n:::\n", K::FENCED_DIV),
    ] {
        let input = format!("<!-- note -->{tail}\nAfter.\n");
        let tree = check(&input, &options);
        assert!(
            tree.children()
                .any(|child| child.kind() == kind && child.text() == tail)
        );
    }

    let input = "> <!-- note -->```text\n> line\n>";
    {
        let tree = check(input, &options);
        assert_eq!(tree.text(), input);
    }
}

#[test]
fn quarto_html_body_rejects_a_fragment_that_changes_source_bytes() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    let input = "- <div> > Quote\n   : Definition\n  </div>\n";
    let (tree, _) = Parser::new(input, &options).parse_with_errors();
    assert_eq!(tree.text(), input);
}

#[test]
fn quarto_html_keeps_lazy_headings_in_lists_and_quotes() {
    use panache_parser::{
        pandoc_ast::normalize_native, syntax::SyntaxKind as K, to_pandoc_ast_with_options,
    };
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for (input, owner, expected) in [
        (
            "> <hr>\n# Heading\n",
            K::BLOCK_QUOTE,
            r#"[ BlockQuote [RawBlock (Format "html") "<hr>", Header 1 ("heading", [], []) [Str "Heading"]] ]"#,
        ),
        (
            "- <div>x</div>\n# Heading\n- next\n",
            K::LIST_ITEM,
            r#"[ BulletList [[Div ("", [], []) [Plain [Str "x"]], Header 1 ("heading", [], []) [Str "Heading"]], [Plain [Str "next"]]] ]"#,
        ),
    ] {
        let tree = Parser::new(input, &options).parse_with_errors().0;
        assert_eq!(tree.text(), input);
        let heading = tree
            .descendants()
            .find(|node| node.kind() == K::HEADING)
            .unwrap();
        assert_eq!(heading.parent().unwrap().kind(), owner);
        assert_eq!(
            normalize_native(&to_pandoc_ast_with_options(&tree, &options)),
            normalize_native(expected)
        );
    }
}

#[test]
fn pandoc_special_blocks_respect_extension_overrides() {
    use panache_parser::syntax::SyntaxKind as K;

    for (input, kind) in [
        (
            "% Title\n  continuation\n% Author\n% Date\n% Body\n",
            K::PANDOC_TITLE_BLOCK,
        ),
        (
            "| first\n  continued\n| second\n\nparagraph\n",
            K::LINE_BLOCK,
        ),
        (
            "\\newcommand{\\example}{\n  replacement\n}\n\\medskip\n\nparagraph\n",
            K::TEX_BLOCK,
        ),
        (
            "paragraph\n\\begin{tabular}{c}\nx\n\\end{tabular}\n\nfollowing\n",
            K::TEX_BLOCK,
        ),
    ] {
        for enabled in [true, false] {
            let mut options = ParserOptions::for_flavor(Flavor::Quarto);
            match kind {
                K::PANDOC_TITLE_BLOCK => options.extensions.pandoc_title_block = enabled,
                K::LINE_BLOCK => options.extensions.line_blocks = enabled,
                K::TEX_BLOCK => options.extensions.raw_tex = enabled,
                _ => unreachable!(),
            }
            let tree = check(input, &options);
            assert_eq!(tree.children().any(|node| node.kind() == kind), enabled);
        }
    }
}

#[test]
fn pandoc_special_block_fixtures_preserve_cst() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for input in [
        include_str!("fixtures/cases/pandoc_title_block/input.md"),
        include_str!("fixtures/cases/line_blocks/input.md"),
        include_str!("fixtures/cases/line_block_indented_marker_continues/input.md"),
        include_str!("fixtures/cases/line_block_in_list_blockquote/input.md"),
        include_str!("fixtures/cases/line_block_on_list_marker_line/input.md"),
        include_str!("fixtures/cases/line_block_in_list_item_lazy_pipe_line/input.md"),
        include_str!("fixtures/cases/raw_tex_commands/input.md"),
        include_str!("fixtures/cases/latex_environment/input.md"),
        include_str!("fixtures/cases/raw_tex_math_environment_pandoc/input.md"),
    ] {
        check(input, &options);
    }
}

#[test]
fn pandoc_special_block_boundaries_preserve_cst() {
    use panache_parser::syntax::SyntaxKind as K;

    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for input in [
        "# Heading\n\n% Ordinary prose\n",
        "Paragraph\n| still prose\n",
        " |\nnext\n",
        "Paragraph\n\\medskip\n",
        "\\begin{equation}\nx\n\\end{equation}\n",
    ] {
        let tree = check(input, &options);
        assert!(!tree.descendants().any(|node| matches!(
            node.kind(),
            K::PANDOC_TITLE_BLOCK | K::LINE_BLOCK | K::TEX_BLOCK
        )));
    }

    for input in [
        "|\r\n| a",
        " \\medskip\r\n\\hfill",
        "\\begin{tabular}{c}\r\nx\r\n\\end{tabular}",
        "> - item\n>\n>   \\medskip\n",
        "> alpha\n> \\begin{tabular}{c}\n> x\n> \\end{tabular}\n",
        "> \\newcommand{\\example}{\n>   replacement\n> }\n",
        "- item\n\n  \\begin{tabular}{c}\n  x\n  \\end{tabular}\n- sibling\n",
        "Note[^a].\n\n[^a]: body\n\n    | first\n    | second\n",
        "> | line\n> :   definition\n",
        "> - item\n>\n>   | first\n>   | second\n",
        "> - > | first\n>   > | second\n",
        "- > - | first\n  >   | second\n",
        "> - > \\medskip\n",
    ] {
        check(input, &options);
    }
}

#[test]
fn pandoc_special_blocks_match_pinned_pandoc_native() {
    use panache_parser::{pandoc_ast::normalize_native, to_pandoc_ast_with_options};

    let options = ParserOptions::for_flavor(Flavor::Quarto);
    macro_rules! check_native {
        ($fixture:literal) => {{
            let input = include_str!(concat!(
                "fixtures/pandoc-conformance/corpus/",
                $fixture,
                "/input.md"
            ));
            let expected = include_str!(concat!(
                "fixtures/pandoc-conformance/corpus/",
                $fixture,
                "/expected.native"
            ));
            let tree = check(input, &options);
            assert_eq!(
                normalize_native(&to_pandoc_ast_with_options(&tree, &options)),
                normalize_native(expected),
                "{}",
                $fixture,
            );
        }};
    }
    check_native!("0098-imported-line_blocks");
    check_native!("0130-imported-pandoc_title_block");
    check_native!("0141-imported-raw_tex_commands");
    check_native!("0095-imported-latex_environment");
    check_native!("0047-imported-display_math");
    check_native!("0048-imported-display_math_blank_line_termination");
    check_native!("0049-imported-display_math_escaped_dollar");
    check_native!("0050-imported-display_math_trailing_text");

    let quoted = "> \\begin{tabular}{c}\n> x\n> \\end{tabular}\n";
    let tree = check(quoted, &options);
    assert_eq!(
        normalize_native(&to_pandoc_ast_with_options(&tree, &options)),
        normalize_native(
            r#"[ BlockQuote [ RawBlock (Format "tex") "\\begin{tabular}{c}\nx\n\\end{tabular}" ] ]"#
        ),
    );
}

#[test]
fn pandoc_special_blocks_preserve_reviewed_container_boundaries() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for input in [
        "> - |\n>   # H\n",
        "> - item\n>\n>   |\n>   * * *\n",
        "Text[^n].\n\n[^n]: > \\medskip\n",
        "Term\n:   > \\medskip\n",
        "> \\medskip\n# Heading\n",
        "- | a\n# Heading\n",
        "- <!-- a -->\n  |\n  \\medskip\n",
        "::: note\n> \\begin{tabular}{c}x\\end{tabular}\n:::\n",
        "- <!-- a -->\n  |\n<div>\ntext\n</div>\n",
        "- ::: note\n  |\n  # H\n  :::\n",
        "- > text\n  >\n  > \\medskip\n",
        "- | a\nb\n",
        "> \\medskip\nb\n",
        "- <!-- a -->\n  |\n",
        "- <!-- a -->\n  |\n  b\n",
        "- <!-- a -->\n  |\n  # H\n",
        "- ::: note\n  |\n  b\n  :::\n",
    ] {
        check(input, &options);
    }
}

#[test]
fn bare_line_block_stops_at_the_sibling_list_item() {
    use panache_parser::syntax::SyntaxKind as K;

    let options = ParserOptions::for_flavor(Flavor::Quarto);
    let tree = check("- |\n - next\n", &options);
    let list = tree.first_child().unwrap();
    assert_eq!(
        list.children()
            .filter(|child| child.kind() == K::LIST_ITEM)
            .count(),
        2
    );
    assert_eq!(
        list.first_child().unwrap().first_child().unwrap().kind(),
        K::LINE_BLOCK
    );
}

#[test]
fn pandoc_native_normalizes_raw_tex_line_endings() {
    use panache_parser::to_pandoc_ast_with_options;

    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for input in ["\\medskip\n", "\\begin{tabular}{c}\nx\n\\end{tabular}\n"] {
        let crlf = input.replace('\n', "\r\n");
        assert_eq!(
            to_pandoc_ast_with_options(&check(&crlf, &options), &options),
            to_pandoc_ast_with_options(&check(input, &options), &options),
        );
    }
}

#[test]
fn raw_tex_and_line_blocks_are_lossless() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for input in [
        "\\begin{center}% \\end{center}\nbody\n\\end{center}\n",
        "\\begin{center}\\verb|\\end{center}|\nbody\n\\end{center}\n",
        "> \\begin{center}\n> body \\end{center}\n\n# outside\n",
        "> > \\newcommand{\\x}{\n> hello\n> > }\n",
        "Text[^n].\n\n[^n]: > \\newcommand{\\foo}{\n\n# Outside\n\nText\n",
        "Term\n:   > \\newcommand{\\foo}{\n\n# Outside\n\nText\n",
        "Term\n:   > \\medskip\n    > ::: note\n    > x\n    > :::\n",
        "Text[^n].\n\n[^n]: > \\medskip\n    > ::: note\n    > x\n    > :::\n",
        "> - | verse\n<div>\nbody\n</div>\n",
        "> \\medskip\n| next\n",
        "> | verse\n* * *\n",
        "Term\n:   > | verse\n",
        "Text[^n].\n\n[^n]: > | verse\n",
        "- ::: note\n  \\medskip\n  :::\n",
        "> - item\n>\n>   \\begin{center}\n>   body\n>   \\end{center}\n>   Heading\n>   =======\n",
    ] {
        check(input, &options);
    }
}

#[test]
fn bare_verse_does_not_absorb_indented_content() {
    use panache_parser::syntax::SyntaxKind as K;

    let options = ParserOptions::for_flavor(Flavor::Quarto);
    for (input, following) in [
        ("|\n    code\n", K::CODE_BLOCK),
        ("|\n  | next\n", K::PARAGRAPH),
    ] {
        let tree = check(input, &options);
        assert_eq!(
            tree.children().map(|node| node.kind()).collect::<Vec<_>>(),
            [K::LINE_BLOCK, following]
        );
    }
}

#[test]
fn open_inline_math_keeps_raw_environment_inside_open_inline_math() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    let input = "\\begin{equation}\n\\begin{bmatrix}1\\end{bmatrix}\n\\end{equation}\n";
    let tree = check(input, &options);
    assert!(
        tree.descendants()
            .all(|node| node.kind() != panache_parser::syntax::SyntaxKind::TEX_BLOCK)
    );
}

#[test]
fn display_math_preserves_block_boundaries_and_diagnostics() {
    use panache_parser::syntax::{SyntaxKind as K, math::math_diagnostics};

    for flavor in [Flavor::Quarto, Flavor::CommonMark] {
        let mut options = ParserOptions::for_flavor(flavor);
        options.extensions.blank_before_header = false;
        for (opener, closer) in [("$$", "$$"), (r"\[", r"\]"), (r"\\[", r"\\]")] {
            options.extensions.tex_math_dollars = opener == "$$";
            options.extensions.tex_math_single_backslash = opener == r"\[";
            options.extensions.tex_math_double_backslash = opener == r"\\[";
            for (before, prefix) in [("", ""), ("> ", "> "), ("- ", "  ")] {
                let input = format!(
                    "{before}{opener}\r\n{prefix}# TeX content }}\r\n{prefix}{closer}\r\n\r\n# Heading\r\n"
                );
                let tree = check(&input, &options);
                assert!(
                    tree.descendants()
                        .any(|node| node.kind() == K::DISPLAY_MATH)
                );
                assert_eq!(tree.children().last().unwrap().kind(), K::HEADING);
                let diagnostics = math_diagnostics(&tree);
                assert!(!diagnostics.is_empty());
            }
        }
        options.extensions.tex_math_double_backslash = false;
        let tree = check("$$\n# Heading\n", &options);
        assert_eq!(tree.last_child().unwrap().kind(), K::HEADING);
    }
}

#[test]
fn display_math_fixtures_preserve_cst() {
    let mut options = ParserOptions::for_flavor(Flavor::Quarto);
    options.extensions.tex_math_single_backslash = true;
    for input in [
        include_str!("fixtures/cases/display_math/input.md"),
        include_str!("fixtures/cases/display_math_blank_line_termination/input.md"),
        include_str!("fixtures/cases/display_math_escaped_dollar/input.md"),
        include_str!("fixtures/cases/display_math_long_dollar_runs/input.md"),
        include_str!("fixtures/cases/display_math_trailing_text/input.md"),
        include_str!("fixtures/cases/dollar_display_math_in_list_item/input.md"),
        include_str!("fixtures/cases/bracket_display_math_in_list_item_pandoc/input.md"),
        include_str!("fixtures/cases/bracket_display_math_pandoc/input.md"),
        include_str!("fixtures/cases/blockquote_marker_in_display_math_multiline/input.md"),
    ] {
        check(input, &options);
    }
}

#[test]
fn fenced_math_uses_the_planned_fence_boundary() {
    use panache_parser::syntax::SyntaxKind as K;

    for flavor in [Flavor::Quarto, Flavor::CommonMark] {
        let mut options = ParserOptions::for_flavor(flavor);
        for enabled in [false, true] {
            options.extensions.tex_math_gfm = enabled;
            for input in [
                "``` math\r\nx\r\n\r\ny\r\n```\r\n\r\nend\r\n",
                "> ```math\n> x\n> y\n> ```\n\nend\n",
                "- item\n\n  ```math\n  x\n  y\n  ```\n- end\n",
            ] {
                let tree = check(input, &options);
                let kind = if enabled {
                    K::DISPLAY_MATH
                } else {
                    K::CODE_BLOCK
                };
                assert!(tree.descendants().any(|node| node.kind() == kind));
            }
            if flavor == Flavor::CommonMark || enabled {
                check(
                    include_str!("fixtures/cases/fenced_math_in_list_blockquote/input.md"),
                    &options,
                );
            }
            let tree = check("- ```math\n  x\n  ```\n", &options);
            assert!(tree.descendants().any(|node| node.kind() == K::CODE_BLOCK));
        }
    }
}

#[test]
fn fenced_math_closer_counts_remaining_tab_columns() {
    let options = ParserOptions::for_flavor(Flavor::Gfm);
    for (input, owner) in [
        (
            "- Item\n\n  ```math\n  x\n\t  ```\n  y\n  ```\n",
            K::LIST_ITEM,
        ),
        (
            "- > - Item\n  >\n  >   ```math\n  >   x\n  >   \t  ```\n  >   y\n  >   ```\n",
            K::LIST_ITEM,
        ),
        (
            "[^n]: Note\n\n    ```math\n    x\n    \t```\n    y\n    ```\n",
            K::FOOTNOTE_DEFINITION,
        ),
    ] {
        let tree = check(input, &options);
        let math = tree
            .descendants()
            .find(|node| node.kind() == K::DISPLAY_MATH)
            .expect("fenced display math");
        assert!(math.ancestors().any(|node| node.kind() == owner));
        let content = panache_parser::syntax::math::math_content_text(&math);
        assert!(content.contains("```\ny\n"), "{input:?}\n{tree:#?}");
    }
}

#[test]
fn fenced_math_keeps_container_exits() {
    let gfm = ParserOptions::for_flavor(Flavor::Gfm);
    for (input, owner, kind, outside, outside_kind) in [
        (
            "[^n]:\n    - ```math\n      x\n\t  ```\n\nAfter[^n].\n",
            K::LIST_ITEM,
            K::CODE_BLOCK,
            "After[^n].\n",
            K::PARAGRAPH,
        ),
        (
            "[^n]: Note\n\n    ```math\n    x\n\n```\n\nAfter[^n].\n",
            K::FOOTNOTE_DEFINITION,
            K::DISPLAY_MATH,
            "```\n\nAfter[^n].\n",
            K::CODE_BLOCK,
        ),
        (
            "- Item\n\n  ```math\n  x\n\u{a0}\n  Outside.\n",
            K::LIST_ITEM,
            K::DISPLAY_MATH,
            "\u{a0}\n  Outside.\n",
            K::PARAGRAPH,
        ),
    ] {
        let tree = check(input, &gfm);
        let fence = tree.descendants().find(|node| node.kind() == kind).unwrap();
        assert_eq!(fence.parent().unwrap().kind(), owner, "{tree:#?}");
        let last = tree.last_child().unwrap();
        assert_eq!(last.kind(), outside_kind, "{tree:#?}");
        assert_eq!(last.text(), outside, "{tree:#?}");
    }
}

#[test]
fn pandoc_mixed_math_accepts_an_indented_lazy_closer() {
    let mut options = ParserOptions::for_flavor(Flavor::Pandoc);
    options.extensions.tex_math_gfm = true;
    let input = "> - > ```math\n>   > x\n        ```\n";
    let tree = check(input, &options);
    let math = tree
        .descendants()
        .find_map(panache_parser::syntax::math::DisplayMath::cast);
    assert_eq!(
        math.unwrap().closing_marker().as_deref(),
        Some("```"),
        "{tree:#?}"
    );
}

#[test]
fn fenced_math_respects_quote_boundaries() {
    use panache_parser::syntax::SyntaxKind as K;

    for flavor in [Flavor::CommonMark, Flavor::Quarto] {
        let mut options = ParserOptions::for_flavor(flavor);
        options.extensions.tex_math_gfm = true;
        let input = "> ~~~math\n> a\n> b\n\n# Heading\n";
        let tree = check(input, &options);
        assert_eq!(
            tree.descendants()
                .any(|node| node.kind() == K::DISPLAY_MATH),
            flavor == Flavor::CommonMark
        );
        assert_eq!(tree.last_child().unwrap().kind(), K::HEADING);
    }
}

#[test]
fn jupyter_math_override_protects_only_verified_spans() {
    for flavor in [Flavor::CommonMark, Flavor::Quarto] {
        let mut options = ParserOptions::for_flavor(flavor);
        options.extensions.tex_math_jupyter = true;
        options.extensions.blank_before_header = false;
        for input in [
            "$$\n> 1\n$$\n# Heading\n",
            "Costs $5.\n> quote\n",
            "> $$\n> > 1\n> $$\n\n# Heading\n",
            "- $$\n  # TeX content\n  $$\n- next\n",
            "$$\n> 1\n$$\n---\n",
        ] {
            check(input, &options);
        }
    }
}

#[test]
fn display_math_stays_with_its_container() {
    let mut options = ParserOptions::for_flavor(Flavor::Quarto);
    options.extensions.blank_before_header = false;
    options.extensions.tex_math_single_backslash = true;
    for input in [
        "- $$\n  \\begin{aligned}\n  x &= y \\\\\n  \\end{aligned}\n  $$\n- sibling\n",
        "> - $$\n>   x &= y\n>   $$\n> - sibling\n",
        "- > $$\n  > x &= y\n  > $$\n- sibling\n",
        "::: note\n$$\nx + y\n$$\n:::\n# Title\n",
        "[^n]: note\n\n    $$\n    x + y\n    $$\n\n# Title\n",
        "Term\n:   note\n\n    $$\n    x + y\n    $$\n\n# Title\n",
        "Before \\[x +\n1. y\\]\n# Title\n",
        "$$\nx\n\n# Title\n",
    ] {
        check(input, &options);
    }
}

#[test]
fn math_edits_preserve_full_parse_equivalence() {
    for (flavor, math, original) in [
        (Flavor::Quarto, "$$\n{x}\n$$", "{x}"),
        (Flavor::CommonMark, "```math\n{x}\n```", "{x}"),
        (
            Flavor::Gfm,
            "- > - Item\n  >\n  >   ```math\n  >   {x}\n  >   ```",
            "{x}",
        ),
    ] {
        let mut options = ParserOptions::for_flavor(flavor);
        options.extensions.tex_math_gfm = true;
        let mut input = format!("# Before\n\n{math}\n\n{}", "After.\n\n".repeat(60));
        let mut tree = check(&input, &options);
        for (from, to) in [(original, r"\frac{1}{"), (r"\frac{1}{", r"\frac{1}{2}")] {
            let start = input.find(from).unwrap();
            let edit = Edit {
                range: start..start + from.len(),
                insert: to.to_owned(),
            };
            input = edit.apply(&input);
            let updated = reparse(&tree.green().to_owned(), &[], &edit, &input, &options)
                .expect("isolated math edit should splice");
            tree = check(&input, &options);
            assert_eq!(&*updated.green, tree.green());
            assert!(updated.errors.is_empty());
        }
    }
}

#[test]
fn unfinished_math_fence_stops_at_a_commonmark_list_exit() {
    use panache_parser::syntax::SyntaxKind as K;

    let mut options = ParserOptions::for_flavor(Flavor::CommonMark);
    options.extensions.tex_math_gfm = true;
    let input = "- item\n\n  ```math\n  x\n\nOutside.\n";
    let tree = check(input, &options);
    assert_eq!(tree.last_child().unwrap().kind(), K::PARAGRAPH);
}

#[test]
fn pandoc_fenced_math_preserves_mixed_container_prefixes() {
    let mut options = ParserOptions::for_flavor(Flavor::Quarto);
    options.extensions.tex_math_gfm = true;
    for input in [
        "> - > ```math\n>   > x\n>   > y\n>   > ```\n",
        "Term\n:   ```math\n    x\n    y\n    ```\n",
        "[^n]: Note.\n\n    ```math\n    x\ny\n    ```\n",
        ">\n  ```math\n> x\n> y\n> ```\n",
    ] {
        let tree = check(input, &options);
        let math = tree
            .descendants()
            .find(|node| node.kind() == K::DISPLAY_MATH)
            .unwrap_or_else(|| panic!("{input:?}\n{tree:#?}"));
        assert_eq!(
            panache_parser::syntax::math::math_content_text(&math),
            "x\ny\n",
            "{input:?}"
        );
    }
}

#[test]
fn reviewed_math_boundaries_preserve_cst() {
    let mut options = ParserOptions::for_flavor(Flavor::Quarto);
    options.extensions.tex_math_gfm = true;
    for input in [
        "- > prose\n  >\n  > ```math\n  > x\n  > ```\n",
        "::: note\n> $$\n> x\n:::\n\nOutside\n",
        "- item\n\n  ```math\nx\n  ```\n",
        "[^n]: note\n\n    ```math\n    x\n\n```\noutside\n```\n",
        "> ```math\n> x\n> ```\n# Heading\n",
        "$$\n===\n",
    ] {
        check(input, &options);
    }
    let mut options = ParserOptions::for_flavor(Flavor::CommonMark);
    options.extensions.tex_math_dollars = true;
    check("$$\n===\n", &options);
    check("> - $$\n>   x\n>   $$\n", &options);
}

#[test]
fn reviewed_nested_math_and_heading_boundaries_preserve_cst() {
    let mut options = ParserOptions::for_flavor(Flavor::CommonMark);
    options.extensions.tex_math_gfm = true;
    options.extensions.tex_math_dollars = true;
    for input in [
        "- > -  ```math\n  >   - y\n  >     ```\n",
        "Preamble\n$$\n---\n$$\n",
        "> Preamble\n> $$\n> ---\n> $$\n",
        "- $$\n  - }\n  $$\n",
    ] {
        check(input, &options);
    }
    let mut options = ParserOptions::for_flavor(Flavor::Quarto);
    options.extensions.tex_math_gfm = true;
    options.extensions.tex_math_single_backslash = true;
    options.extensions.blank_before_header = false;
    for input in [
        "> - ```math\n>   x\n>   ```\n",
        "- > ```math\n  > x\n  y\n  > ```\n",
        "> \\[\n> x\n# Outside\n",
        "Term\n:   ```math\n    x\ny\n    ```\n",
        "[^n]: note\n\n    ```math\n    x\ny\n    ```\n",
        "Term\n:   text\n\n    \\begin{equation}\n    \\begin{bmatrix}1\\end{bmatrix}\n    \\end{equation}\n",
    ] {
        check(input, &options);
    }
    options.extensions.tex_math_jupyter = true;
    check("Term\n:   $$\n    # Heading }\n    $$\n", &options);
}

#[test]
fn reviewed_math_extensions_and_boundaries_preserve_cst() {
    let mut options = ParserOptions::for_flavor(Flavor::CommonMark);
    check("\\begin{equation}\n\n# Heading\n", &options);
    options.extensions.tex_math_dollars = true;
    check("> $$\n> ===\n", &options);

    let mut options = ParserOptions::for_flavor(Flavor::Quarto);
    options.extensions.tex_math_single_backslash = true;
    options.extensions.tex_math_gfm = true;
    options.extensions.blank_before_header = false;
    for input in [
        "\\begin{equation} x \\end{equation}\n\n# Heading\n",
        "`\\[`\n# Heading\n",
        "> \\[\n<div>text</div>\n",
        "- $$\n  ===\n  }\n  $$\n",
        "> prose\n>  ```math\n> x\n> ```\n",
        "> - > ```math\n>   > x\n```\n",
        "[^n]: note\n\n    - ```math\n      x\n      ```\n",
    ] {
        check(input, &options);
    }

    let input = format!("> $$\n> x\n{}> $$\n", "> ---\n".repeat(20_000));
    check(&input, &options);
}

#[test]
fn mdsvex_svelte_blocks_respect_container_boundaries() {
    let mut options = ParserOptions::for_flavor(Flavor::Mdsvex);
    for input in [
        include_str!("fixtures/cases/svelte_block/input.svx"),
        "Before.\n{#each items as item}\n- {item}\n{/each}\n",
        "> Before.\n> {#if active}\n> - Body.\n> {/if}\nOutside.\n",
        "> Before.\n{#if active}\n\nOutside.\n",
        "- Before.\n  {@html rendered}\n  After.\n",
        "- Before.\n\n  {@html rendered}\n\nOutside.\n",
        "- {value}\n\nOutside.\n",
        "  {value} \t\r\n\r\n{value} after",
        "{value}\n===\n",
        "> {value}\n> ===\n",
        "```svelte\n{#if active}\n{/if}\n```\n",
    ] {
        check(input, &options);
    }
    let input = "{#if active}\n{/if}\n";
    let tree = check(input, &options);
    assert_eq!(tree.first_child().unwrap().kind(), K::SVELTE_BLOCK);
    options.extensions.svelte_template = false;
    let tree = check(input, &options);
    assert_eq!(tree.first_child().unwrap().kind(), K::PARAGRAPH);
}

#[test]
fn hugo_definition_marker_line_preserves_html_and_prefixes() {
    let options = ParserOptions::for_flavor(Flavor::Hugo);
    for input in [
        "Term\n: <div>\n- item\n</div>\n",
        "Term\n: <div>\n  text\n  </div>\n",
        "Term\n: <!-- on the marker line -->\n\nNext paragraph.\n",
        "Term\n: <div>\n",
    ] {
        check(input, &options);
    }
}

#[test]
fn hugo_blocks_respect_container_boundaries_and_extension_overrides() {
    let mut options = ParserOptions::for_flavor(Flavor::Hugo);
    for input in [
        "> Before.\n{{< standalone >}}\n\nOutside.\n",
        "- Before.\n{{< standalone >}}\n\nOutside.\n",
        "> {{% box %}}\n> # literal\n> {{% /box %}}\n# Outside.\n",
        "> {{% box %}}\n# Outside.\n{{% /box %}}\n",
        "- Intro.\n\n  [link]: {{< relref\n    \"about.md\" >}}\n\n  [See][link]\n",
        "- ``` {{< note\n  # literal\n  >}}\n  ```\n",
        "``` {{< note\n# literal\n>}}\n```\n",
        "    {{< note\n    arg=42\n    >}}\n",
        "> <div> {{< note\n> arg=42\n> >}}\n> </div>\n",
    ] {
        check(input, &options);
    }

    let metadata = "\n+++\r\ntitle = \"Demo\"\r\n+++\r\n";
    let call = "{{% box %}}\n\n# literal\n\n{{% /box %}}\n";
    let input = format!("{metadata}\n{call}");
    let tree = check(&input, &options);
    assert!(tree.children().any(|node| node.kind() == K::TOML_METADATA));
    assert!(
        tree.children()
            .any(|node| node.kind() == K::HUGO_SHORTCODE_BLOCK)
    );

    options.extensions.hugo_shortcodes = false;
    let tree = check(&input, &options);
    assert!(tree.children().any(|node| node.kind() == K::TOML_METADATA));
    assert!(
        !tree
            .children()
            .any(|node| node.kind() == K::HUGO_SHORTCODE_BLOCK)
    );
    options.extensions.toml_metadata_block = false;
    options.extensions.hugo_shortcodes = true;
    let tree = check(&input, &options);
    assert!(!tree.children().any(|node| node.kind() == K::TOML_METADATA));
    assert!(
        tree.children()
            .any(|node| node.kind() == K::HUGO_SHORTCODE_BLOCK)
    );
}

#[test]
fn myst_blocks_preserve_container_boundaries() {
    let mut options = ParserOptions::for_flavor(Flavor::Myst);
    options.extensions.myst_colon_fence = true;
    for input in [
        "Before.\n(label)=\n% comment\n+ + + cell\nAfter.\n",
        "> Before.\n> (label)=\n> % comment\n> +++ cell\n> After.\n",
        "- (label)=\n  % comment\n  +++ cell\n  After.\n",
        "> Before.\n(label)=\n% comment\n+++ cell\n",
        "- Before.\n(label)=\n% comment\n+++ cell\n",
        "Before.\n:::{note}\nBody.\n::::\nAfter.\n",
        "```{note}\nBody.\n\n",
        "```{note}\n- Item.\n  Continued.\n```\nAfter.\n",
        "```{note}\n> Quoted.\n```\nAfter.\n",
        "> ```{note}\n> Body.\n> More.\n> ```\n> After.\n",
        "> ```{note}\n> Body.\nOutside.\n",
        "- ```{note}\n  Body.\n  ```\n- Sibling.\n",
    ] {
        check(input, &options);
    }
}

#[test]
fn myst_block_extension_overrides_preserve_cst() {
    let input = "(label)=\n% comment\n+++ cell\n\n:::{note}\nBody.\n:::\n\n```{note}\nBody.\n```\n";
    let mut options = ParserOptions::for_flavor(Flavor::Myst);
    check(input, &options);
    options.extensions.myst_targets = false;
    options.extensions.myst_comments = false;
    options.extensions.myst_block_breaks = false;
    options.extensions.myst_directives = false;
    check(input, &options);

    let mut options = ParserOptions::for_flavor(Flavor::CommonMark);
    options.extensions.myst_targets = true;
    options.extensions.myst_comments = true;
    options.extensions.myst_block_breaks = true;
    options.extensions.myst_directives = true;
    options.extensions.myst_colon_fence = true;
    check(input, &options);
}

#[test]
fn vitepress_container_limits_nested_blocks() {
    let options = ParserOptions::for_flavor(Flavor::VitePress);
    for (input, closes) in [
        (":::: info\n::: tip\n```text\n:::\n```\n::::\nOutside\n", 2),
        ("::: info\n```text\n::: warning\nBody\n:::\nOutside\n", 1),
        (":::: info\n::: tip\nBody\n::::\nOutside\n", 1),
        ("::: info\r\n::: tip\r\nBody", 0),
        ("- ::: tip\n  \n  :::\n- Outside\n", 1),
        (">\t::: tip\n>\tBody\n>\t:::\nOutside\n", 1),
        ("> ::: tip\n> Body\nOutside\n", 0),
    ] {
        let tree = check(input, &options);
        assert_eq!(
            tree.descendants()
                .filter(|node| node.kind() == K::VITEPRESS_CONTAINER_CLOSE)
                .count(),
            closes
        );
    }
}

#[test]
fn vitepress_alerts_follow_the_first_inline_block_in_a_quote() {
    let options = ParserOptions::for_flavor(Flavor::VitePress);
    for (preamble, is_alert) in [
        (">\n", true),
        ("> ---\n", true),
        ("> ```text\n> Literal\n> ```\n", true),
        (">     Literal\n", true),
        ("> <div>\n>\n", true),
        ("> [ref]: /path\n", true),
        ("> <<< ./example.rs\n", true),
        ("> [[toc]]\n", true),
        ("> ::: tip\n> :::\n", true),
        ("> # Heading\n", false),
        ("> Earlier inline text.\n>\n", false),
    ] {
        let tree = check(&format!("{preamble}> [!dAnGeR] Title\n> Body\n"), &options);
        assert_eq!(
            tree.descendants().any(|node| node.kind() == K::ALERT),
            is_alert
        );
    }
    check(">     code\n>> - [!INFO] Title\n>   Body\n", &options);
}

#[test]
fn vitepress_container_and_alert_extensions_are_independent() {
    let input = "> ::: tip\n> [!INFO] Title\n> Body\n> :::\n";
    let mut options = ParserOptions::for_flavor(Flavor::VitePress);
    options.extensions.alerts = false;
    let tree = check(input, &options);
    assert!(
        tree.descendants()
            .any(|node| node.kind() == K::VITEPRESS_CONTAINER)
    );
    assert!(!tree.descendants().any(|node| node.kind() == K::ALERT));

    options.extensions.vitepress_containers = false;
    options.extensions.alerts = true;
    let tree = check(input, &options);
    assert!(
        !tree
            .descendants()
            .any(|node| node.kind() == K::VITEPRESS_CONTAINER)
    );
    assert!(!tree.descendants().any(|node| node.kind() == K::ALERT));

    let tree = check("> [!INFO] Title\n> Body\n", &options);
    assert!(tree.descendants().any(|node| node.kind() == K::ALERT));

    for flavor in [Flavor::CommonMark, Flavor::Pandoc] {
        let mut options = ParserOptions::for_flavor(flavor);
        options.extensions.vitepress_containers = true;
        let tree = check("::: tip\nBody.\n:::\n", &options);
        assert_eq!(tree.first_child().unwrap().kind(), K::VITEPRESS_CONTAINER);
    }
}

#[test]
fn vitepress_edits_replan_the_closing_fence() {
    let options = ParserOptions::for_flavor(Flavor::VitePress);
    let mut input = ":::: tip\n```text\n:::\n```\n::::\n\nOutside.\n\nLast.\n".to_owned();
    let mut tree = check(&input, &options);
    for (before, after) in [(":::: tip", "::: tip"), ("::: tip", ":::: tip")] {
        let start = input.find(before).unwrap();
        let edit = Edit {
            range: start..start + before.len(),
            insert: after.into(),
        };
        let updated = edit.apply(&input);
        let expected = check(&updated, &options);
        if let Some(result) = reparse(&tree.green().to_owned(), &[], &edit, &updated, &options) {
            assert_eq!(result.green, expected.green().to_owned());
            assert!(result.errors.is_empty());
            tree = SyntaxNode::new_root(result.green);
        } else {
            tree = expected;
        }
        input = updated;
    }
}

#[test]
fn vitepress_container_preserves_tab_before_nested_quote() {
    let options = ParserOptions::for_flavor(Flavor::VitePress);
    let input = "9.\t::: tip\n\t> ::: warning\n\t> Body\n\t> :::\n\t:::\n10. Outside\n";
    let (tree, errors) = Parser::new(input, &options).parse_with_errors();
    assert_eq!(tree.to_string(), input);
    assert!(errors.is_empty());
    assert_eq!(
        tree.descendants()
            .filter(|node| node.kind() == K::VITEPRESS_CONTAINER_CLOSE)
            .count(),
        2
    );
}

#[test]
fn vitepress_same_length_fences_close_in_their_own_list_frames() {
    let options = ParserOptions::for_flavor(Flavor::VitePress);
    let input = "- > - ::: tip\n  >     - ::: warning\n  >       Body\n  >       :::\n  >   :::\n  > - Outside\n";
    let (tree, errors) = Parser::new(input, &options).parse_with_errors();
    assert_eq!(tree.to_string(), input);
    assert!(errors.is_empty());
    let containers: Vec<_> = tree
        .descendants()
        .filter(|node| node.kind() == K::VITEPRESS_CONTAINER)
        .collect();
    assert_eq!(containers.len(), 2);
    assert!(
        containers[0]
            .descendants()
            .any(|node| node == containers[1])
    );
    for (container, closer) in containers.iter().zip(["  >   :::\n", "  >       :::\n"]) {
        let close = container.last_child().unwrap();
        assert_eq!(close.kind(), K::VITEPRESS_CONTAINER_CLOSE);
        assert_eq!(close.to_string(), closer);
    }
}

#[test]
fn unclosed_gfm_footnote_fence_stays_inside_the_note() {
    check_gfm_footnote_fence_edits("text", K::CODE_BLOCK);
}

#[test]
fn unclosed_gfm_math_fence_stays_inside_the_note() {
    check_gfm_footnote_fence_edits("math", K::DISPLAY_MATH);
}

fn check_gfm_footnote_fence_edits(info: &str, kind: K) {
    let options = ParserOptions::for_flavor(Flavor::Gfm);
    let open = format!("A note.[^n]\n\n[^n]:\n    ```{info}\n    content\n");
    let suffix = "\nOutside the note.\n";
    let mut input = format!("{open}{suffix}{}", "\nUnrelated prose.\n".repeat(40));
    let (mut tree, mut errors) = Parser::new(&input, &options).parse_with_errors();

    for (range, insert) in [
        (open.len()..open.len(), "    ```\n"),
        (open.len()..open.len() + "    ```\n".len(), ""),
    ] {
        let edit = Edit {
            range,
            insert: insert.into(),
        };
        let updated = edit.apply(&input);
        let expected = Parser::new(&updated, &options).parse_with_errors();
        (tree, errors) = reparse(&tree.green().to_owned(), &errors, &edit, &updated, &options)
            .map_or_else(
                || Parser::new(&updated, &options).parse_with_errors(),
                |result| (SyntaxNode::new_root(result.green), result.errors),
            );
        assert_eq!(tree.green(), expected.0.green());
        assert_eq!(errors, expected.1);
        let fence = tree.descendants().find(|node| node.kind() == kind).unwrap();
        assert_eq!(fence.parent().unwrap().kind(), K::FOOTNOTE_DEFINITION);
        assert!(
            tree.children()
                .any(|node| node.kind() == K::PARAGRAPH && node.text() == "Outside the note.\n")
        );
        assert_eq!(tree.to_string(), updated);
        input = updated;
    }

    check(&open, &options);
}

#[test]
fn hugo_definition_marker_can_be_followed_by_literal_dashes() {
    check("Term\n: ---\n", &ParserOptions::for_flavor(Flavor::Hugo));
}

#[test]
fn quarto_quoted_div_accepts_tab_indented_literal_text() {
    check(
        "> ::: note\n>   \t> x\n> :::\n",
        &ParserOptions::for_flavor(Flavor::Quarto),
    );
}

#[test]
fn document_labels_come_from_recognized_reference_blocks() {
    let input = concat!(
        "[defined][local] and [literal][example].\n\n",
        "- [local]: /target\n\n",
        "```text\n[example]: /not-a-definition\n```\n",
    );
    let mut options = ParserOptions::for_flavor(Flavor::CommonMark);
    let (tree, errors, labels) = parse_and_collect_refdefs(input, Some(options.clone()));
    assert_eq!(labels.as_ref(), &["local".to_owned()].into());
    assert_eq!(tree.text(), input);
    assert_eq!(paragraph_links(&tree), ["[defined][local]"]);

    options.refdef_labels = Some(labels);
    let (cached, cached_errors) = Parser::new(input, &options).parse_with_errors();
    assert_eq!(cached.green(), tree.green());
    assert_eq!(cached_errors, errors);

    let (fragment, _) =
        Parser::new_fragment("[defined][local] and [literal][example].\n", &options)
            .parse_with_errors();
    assert_eq!(paragraph_links(&fragment), ["[defined][local]"]);
}

#[test]
fn lifted_pandoc_html_shares_document_reference_labels() {
    let input = concat!(
        "[outer][inner].\n\n",
        "- <div>\n\n",
        "  [body][later] and [unknown][opaque].\n\n",
        "  [inner]: /inside\n\n",
        "  </div>\n\n",
        "[later]: /outside\n\n",
        "```text\n[opaque]: /not-a-definition\n```\n",
    );
    let mut options = ParserOptions::for_flavor(Flavor::Pandoc);
    let (tree, errors, labels) = parse_and_collect_refdefs(input, Some(options.clone()));
    assert_eq!(
        labels.as_ref(),
        &["inner".to_owned(), "later".to_owned()].into()
    );
    assert_eq!(tree.text(), input);
    let links: Vec<_> = tree
        .descendants()
        .filter(|node| {
            node.kind() == K::LINK
                && node
                    .parent()
                    .is_some_and(|parent| matches!(parent.kind(), K::PARAGRAPH | K::PLAIN))
        })
        .map(|node| node.to_string())
        .collect();
    assert_eq!(links, ["[outer][inner]", "  [body][later]"]);

    options.refdef_labels = Some(labels);
    let (cached, cached_errors) = Parser::new(input, &options).parse_with_errors();
    assert_eq!(cached.green(), tree.green());
    assert_eq!(cached_errors, errors);
}

#[test]
fn distant_fence_edit_invalidates_cached_reference_resolution() {
    let mut options = ParserOptions::for_flavor(Flavor::CommonMark);
    let input = format!(
        "[link][local].\n\n{}\n```text\n{}\n\n[local]: /target\n",
        "Earlier paragraph.\n\n".repeat(100),
        "Fence contents.\n".repeat(120),
    );
    let (old, errors, labels) = parse_and_collect_refdefs(&input, Some(options.clone()));
    assert!(labels.is_empty());
    options.refdef_labels = Some(labels);
    let end = input.find("Fence contents.").unwrap();
    let edit = Edit {
        range: end..end,
        insert: "```\n".into(),
    };
    let updated = edit.apply(&input);
    assert!(
        reparse_with_cost_guards(
            &old.green().to_owned(),
            &errors,
            &edit,
            &updated,
            &options,
            panache_parser::parser::CostGuards::Ignored,
        )
        .is_none()
    );
    options.refdef_labels = None;
    let (fresh, _, labels) = parse_and_collect_refdefs(&updated, Some(options.clone()));
    assert!(labels.contains("local"));
    assert_eq!(paragraph_links(&fresh), ["[link][local]"]);
}

#[test]
fn myst_directive_keeps_body_after_footnote() {
    let options = ParserOptions::for_flavor(Flavor::Myst);
    let tree = check("```{note}\n[^a]: A\n\nBody.\n```\n", &options);
    let directive = tree.first_child().unwrap();
    assert_eq!(directive.kind(), K::MYST_DIRECTIVE);
    assert!(
        directive
            .descendants()
            .any(|node| node.kind() == K::PARAGRAPH && node.text() == "Body.\n")
    );
}

#[test]
fn lazy_paragraph_lines_do_not_define_references() {
    for flavor in [Flavor::CommonMark, Flavor::Pandoc] {
        let options = ParserOptions::for_flavor(flavor);
        for (opener, container) in [("> quote", K::BLOCK_QUOTE), ("- item", K::LIST)] {
            let input = format!("{opener}\n[ref]: /url\n\n[link][ref]\n");
            let tree = check(&input, &options);
            let first = tree.first_child().unwrap();
            assert_eq!(first.kind(), container);
            assert!(first.text().to_string().contains("[ref]: /url"));
            assert!(paragraph_links(&tree).is_empty());
        }
    }
}

#[test]
fn pandoc_setext_precedes_single_line_raw_and_verse_blocks() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    for line in ["<!-- comment -->", "<?target?>", "\\newpage", "|"] {
        let input = format!("{line}\n---\n");
        let tree = check(&input, &options);
        assert_eq!(tree.first_child().unwrap().kind(), K::HEADING, "{line}");
        assert_eq!(tree.green(), check_fragment(&input, &options).green());
        for (opener, continuation, container) in [
            ("> ", "> ", K::BLOCK_QUOTE),
            ("-   ", "    ", K::LIST_ITEM),
            ("Term\n: ", "  ", K::DEFINITION),
        ] {
            let input = format!("{opener}{line}\n{continuation}---\n");
            let tree = check(&input, &options);
            let heading = tree
                .descendants()
                .find(|node| node.kind() == K::HEADING)
                .unwrap_or_else(|| panic!("missing heading in {input:?}"));
            assert_eq!(heading.parent().unwrap().kind(), container);
        }
    }
    let tree = check("<!-- comment\n---\n-->\n", &options);
    assert_eq!(tree.first_child().unwrap().kind(), K::HTML_BLOCK_RAW);
}

#[test]
fn pandoc_footnote_heading_can_have_a_lazy_underline() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    for underline in ["---", "==="] {
        let input = format!("Text[^n].\n\n[^n]:\n\n    Note\n{underline}\n");
        let tree = check(&input, &options);
        let note = tree.last_child().unwrap();
        assert_eq!(note.kind(), K::FOOTNOTE_DEFINITION);
        assert_eq!(note.last_child().unwrap().kind(), K::HEADING);
    }
}

#[test]
fn indented_code_preserves_non_ascii_whitespace_at_eof() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    check(">\t\u{a0}", &options);
}

#[test]
fn pandoc_list_marker_quote_can_define_a_reference() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    let tree = check("- > [ref]: /url\n\n[ref]\n", &options);
    let reference = tree
        .descendants()
        .find(|node| node.kind() == K::REFERENCE_DEFINITION)
        .unwrap();
    assert_eq!(reference.parent().unwrap().kind(), K::BLOCK_QUOTE);
    assert_eq!(paragraph_links(&tree), ["[ref]"]);
}

#[test]
fn quote_in_definition_owns_only_its_own_opening_marker() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    let tree = check("> Term\n> : \n>   > quote\n", &options);
    let inner = tree
        .descendants()
        .filter(|node| node.kind() == K::BLOCK_QUOTE)
        .nth(1)
        .unwrap();
    assert_eq!(inner.parent().unwrap().kind(), K::DEFINITION);
    assert_eq!(
        inner
            .children_with_tokens()
            .filter(|element| element.kind() == K::BLOCK_QUOTE_MARKER)
            .count(),
        1
    );
}

#[test]
fn pandoc_lists_interrupt_marked_quotes_inside_list_items() {
    for marker in ["-", "1."] {
        let input = format!("- > Intro\n  > {marker} item\n");
        let tree = check(&input, &ParserOptions::default());
        let quote = tree
            .descendants()
            .find(|node| node.kind() == K::BLOCK_QUOTE)
            .unwrap();
        assert!(quote.children().any(|node| node.kind() == K::LIST));
    }
}

#[test]
fn commonmark_tab_after_list_prose_allows_a_fence() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    for input in [
        "- Intro\n\t~~~\n\tx\n\t~~~\n",
        "- > - a\n  > \t~~~\n  > \tx\n  > \t~~~\n",
    ] {
        let tree = check(input, &options);
        let fence = tree
            .descendants()
            .find(|node| node.kind() == K::CODE_BLOCK)
            .unwrap();
        assert_eq!(fence.parent().unwrap().kind(), K::LIST_ITEM);
        let marker = fence
            .descendants_with_tokens()
            .filter_map(|element| element.into_token())
            .find(|token| token.kind() == K::CODE_FENCE_MARKER)
            .unwrap();
        assert_eq!(marker.text(), "~~~");
    }
}

#[test]
fn commonmark_unquoted_list_markers_end_lazy_quotes() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    for input in ["> - a\n2. b\n", "> - a\n-\n  b\n"] {
        let tree = check(input, &options);
        assert_eq!(
            tree.children().map(|node| node.kind()).collect::<Vec<_>>(),
            [K::BLOCK_QUOTE, K::LIST],
        );
    }
}

#[test]
fn commonmark_containers_honor_fenced_div_extension() {
    let mut options = ParserOptions::for_flavor(Flavor::CommonMark);
    options.extensions.fenced_divs = true;
    for input in ["> ::: note\n> body\n> :::\n", "- ::: note\n  body\n  :::\n"] {
        let tree = check(input, &options);
        let div = tree
            .descendants()
            .find(|node| node.kind() == K::FENCED_DIV)
            .unwrap();
        assert!(div.children().any(|node| node.kind() == K::DIV_FENCE_CLOSE));
    }
}

#[test]
fn commonmark_reference_candidates_leave_quote_markers_and_underlines_to_blocks() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    for (input, kind, count) in [
        ("> [ref]:\n> >\n\n[ref]\n", K::BLOCK_QUOTE, 2),
        ("[ref]:\n>\n\n[ref]\n", K::BLOCK_QUOTE, 1),
        ("[ref]:\n---\n", K::HEADING, 1),
        ("> [ref]:\n> ---\n", K::HEADING, 1),
    ] {
        let tree = check(input, &options);
        assert_eq!(
            tree.descendants()
                .filter(|node| node.kind() == kind)
                .count(),
            count
        );
        assert!(
            !tree
                .descendants()
                .any(|node| matches!(node.kind(), K::REFERENCE_DEFINITION | K::LINK))
        );
    }
}

#[test]
fn commonmark_setext_heading_includes_indented_paragraph_lines() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    let tree = check("a\n    ## Heading\n---\n", &options);
    let blocks: Vec<_> = tree.children().map(|node| node.kind()).collect();
    assert_eq!(blocks, [K::HEADING]);
}

#[test]
fn commonmark_setext_underline_cannot_start_at_column_four() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    let tree = check("alpha\n\t=\n", &options);
    assert_eq!(tree.first_child().unwrap().kind(), K::PARAGRAPH);
}

#[test]
fn pandoc_quote_marker_contributes_to_tab_stop() {
    for input in [">\tNote\n", "> \tNote\n"] {
        let tree = check(input, &ParserOptions::default());
        assert!(tree.descendants().any(|node| node.kind() == K::PARAGRAPH));
        assert!(!tree.descendants().any(|node| node.kind() == K::CODE_BLOCK));
    }
}

#[test]
fn pandoc_lazy_prose_stays_in_quote_after_heading() {
    let tree = check("> # Heading\nText.\n", &ParserOptions::default());
    let paragraph = tree
        .descendants()
        .find(|node| node.kind() == K::PARAGRAPH)
        .unwrap();
    assert_eq!(paragraph.parent().unwrap().kind(), K::BLOCK_QUOTE);
}

#[test]
fn pandoc_unmarked_html_stays_in_footnote() {
    let tree = check(
        "See [^n].\n\n[^n]: note\n<pre>x</pre>\n",
        &ParserOptions::default(),
    );
    let html = tree
        .descendants()
        .find(|node| node.kind() == K::HTML_BLOCK_RAW)
        .unwrap();
    assert!(
        html.ancestors()
            .any(|node| node.kind() == K::FOOTNOTE_DEFINITION)
    );
}

#[test]
fn pandoc_unmatched_fence_can_be_a_definition_term() {
    let tree = check("```text\n:   term\n", &ParserOptions::default());
    assert_eq!(tree.first_child().unwrap().kind(), K::DEFINITION_LIST);
}

#[test]
fn quoted_reference_lookahead_preserves_multiline_titles() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    let tree = check(
        "> [a]: /a\n> \"one\"\n> [b]: /b\n> \"two\n> more\n> lines\"\n",
        &options,
    );
    let definitions = tree
        .descendants()
        .filter(|node| node.kind() == K::REFERENCE_DEFINITION)
        .map(|node| node.text().to_string())
        .collect::<Vec<_>>();
    assert_eq!(
        definitions,
        [
            "[a]: /a\n> \"one\"\n",
            "[b]: /b\n> \"two\n> more\n> lines\"\n"
        ]
    );
}

#[test]
fn pandoc_setext_precedes_container_headings_rules_and_tab_indented_code() {
    for input in ["> # Title\n> ===\n", "> * * *\n> ===\n", "\tTitle\n---\n"] {
        let tree = check(input, &ParserOptions::default());
        let heading = tree
            .descendants()
            .find(|node| node.kind() == K::HEADING)
            .unwrap();
        assert_eq!(heading.text().to_string().lines().count(), 2, "{input:?}");
    }
}

#[test]
fn pandoc_bare_container_accepts_lazy_prose() {
    for (input, container) in [
        (">\nText\n", K::BLOCK_QUOTE),
        ("- >\nText\n", K::BLOCK_QUOTE),
        ("1. > >\nText\n", K::BLOCK_QUOTE),
        ("> -\n> Text\n", K::LIST_ITEM),
        ("> -\nText\n", K::LIST_ITEM),
    ] {
        let tree = check(input, &ParserOptions::default());
        let node = tree
            .descendants()
            .find(|node| node.kind() == container)
            .unwrap();
        assert!(node.text().to_string().contains("Text"), "{input:?}");
    }
}

#[test]
fn gfm_display_math_closing_on_a_content_line_precedes_setext() {
    let tree = check("$$\nx $$\n-\n", &ParserOptions::for_flavor(Flavor::Gfm));
    assert!(
        tree.descendants()
            .any(|node| node.kind() == K::DISPLAY_MATH)
    );
    assert!(!tree.descendants().any(|node| node.kind() == K::HEADING));
}

#[test]
fn commonmark_tabbed_quote_text_can_form_a_setext_heading() {
    let tree = check(
        "> \tTitle\n> ---\n",
        &ParserOptions::for_flavor(Flavor::CommonMark),
    );
    assert!(tree.descendants().any(|node| node.kind() == K::HEADING));
}

#[test]
fn commonmark_html_comment_can_start_at_a_straddling_list_tab() {
    let tree = check(
        "- Item\n\t<!--\n\t\n\thidden\n\t-->\n",
        &ParserOptions::for_flavor(Flavor::CommonMark),
    );
    let html = tree
        .descendants()
        .find(|node| node.kind() == K::HTML_BLOCK)
        .unwrap();
    assert_eq!(html.parent().unwrap().kind(), K::LIST_ITEM);
    assert!(html.text().to_string().contains("hidden"));
}

#[test]
fn pandoc_setext_underline_precedes_a_bare_ordered_sublist() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    let tree = check("- 1.\n  ---\n", &options);
    let item = tree.first_child().unwrap().first_child().unwrap();
    assert_eq!(item.kind(), K::LIST_ITEM);
    let heading = item.first_child().unwrap();
    assert_eq!(heading.kind(), K::HEADING);
    assert_eq!(heading.first_child().unwrap().text(), "1.");
}

#[test]
fn pandoc_html_looking_inline_code_preserves_distant_token_reuse() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    let input = format!(
        "Example `<div class=\"box\"`.\n\n{}A person cant finish yet.\n",
        "Earlier text.\n\n".repeat(60)
    );
    let tree = check(&input, &options);
    let start = input.find("cant").unwrap() + 3;
    let edit = Edit {
        range: start..start,
        insert: "'".into(),
    };
    let updated = edit.apply(&input);
    let result = reparse(&tree.green().to_owned(), &[], &edit, &updated, &options)
        .expect("a tag inside inline code cannot block token reuse in distant prose");
    assert_eq!(result.strategy, ReparseStrategy::Token);
    assert_eq!(result.green, check(&updated, &options).green().to_owned());
}

#[test]
fn pandoc_prose_edits_reuse_tokens_after_inline_html() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    for history in [
        "Earlier prose mentions \"<div class=\".\n\n".to_string(),
        "A <span>highlighted</span> word in a line of prose.\n".repeat(5_000),
    ] {
        for suffix in ["", "\n<p>Appendix.</p>\n"] {
            let input = format!("{history}\nThe results are ready for review.\n{suffix}");
            let tree = check(&input, &options);
            let start = input.rfind("results").unwrap() + 2;
            let edit = Edit {
                range: start..start,
                insert: "e".into(),
            };
            let updated = edit.apply(&input);
            let result = reparse(&tree.green().to_owned(), &[], &edit, &updated, &options).unwrap();
            assert_eq!(result.strategy, ReparseStrategy::Token);
            assert_eq!(result.green, check(&updated, &options).green().to_owned());
        }
    }
}

#[test]
fn reviewed_block_boundaries_preserve_source_and_structure() {
    for (flavor, input, kind, parent) in [
        (
            Flavor::Pandoc,
            "- >\t\n  > ~~~\n  > x\n  > ~~~\n",
            K::CODE_BLOCK,
            K::BLOCK_QUOTE,
        ),
        (
            Flavor::Pandoc,
            "- item\n<!--\ncomment\n-->\n",
            K::INLINE_HTML,
            K::PLAIN,
        ),
        (
            Flavor::Gfm,
            "$$\nx + y\n$$\n---\n",
            K::HORIZONTAL_RULE,
            K::DOCUMENT,
        ),
        (
            Flavor::Pandoc,
            "- ~~~\nx\n  ~~~\n",
            K::CODE_BLOCK,
            K::LIST_ITEM,
        ),
        (
            Flavor::CommonMark,
            "  >\t~~~\n  >\tx\n  >\t~~~\n",
            K::CODE_BLOCK,
            K::BLOCK_QUOTE,
        ),
        (
            Flavor::Pandoc,
            "> 1. X | Y\n> --- | ---\n> A | B\n",
            K::PIPE_TABLE,
            K::BLOCK_QUOTE,
        ),
        (
            Flavor::Pandoc,
            "1. +---+\n   | x |\n   +---+\n   |\n",
            K::GRID_TABLE,
            K::LIST_ITEM,
        ),
        (
            Flavor::Pandoc,
            "- item\n\\begin{center}\nx\n\\end{center}\n",
            K::TEX_BLOCK,
            K::LIST_ITEM,
        ),
        (
            Flavor::Pandoc,
            "Term\n:   Definition\n<hr>\n",
            K::HTML_BLOCK,
            K::DEFINITION,
        ),
        (
            Flavor::Pandoc,
            "> > a\n> >\n> >     code\n",
            K::CODE_BLOCK,
            K::BLOCK_QUOTE,
        ),
        (
            Flavor::Pandoc,
            "\t- first\n\t-\n",
            K::CODE_BLOCK,
            K::DOCUMENT,
        ),
        (
            Flavor::Pandoc,
            "Text[^n].\n\n[^n]: Note\n***\n",
            K::PARAGRAPH,
            K::FOOTNOTE_DEFINITION,
        ),
        (
            Flavor::Pandoc,
            "> Note\n::: note\ninner\n:::\n",
            K::PARAGRAPH,
            K::BLOCK_QUOTE,
        ),
        (Flavor::Pandoc, "<hr>\n    x\n", K::PARAGRAPH, K::DOCUMENT),
        (
            Flavor::Pandoc,
            "\\newcommand{\\a}{a}\n    x\n",
            K::PARAGRAPH,
            K::DOCUMENT,
        ),
        (
            Flavor::VitePress,
            "- ::: info\n\tSome text\n\t:::\n",
            K::PARAGRAPH,
            K::VITEPRESS_CONTAINER,
        ),
        (Flavor::Pandoc, "- > \n", K::BLANK_LINE, K::BLOCK_QUOTE),
    ] {
        let tree = Parser::new(input, &ParserOptions::for_flavor(flavor)).parse();
        assert_eq!(tree.text(), input, "{input:?}");
        assert!(
            tree.descendants().any(|node| node.kind() == kind
                && node.parent().is_some_and(|node| node.kind() == parent)),
            "{input:?}: {tree:#?}"
        );
    }
}

#[test]
fn lazy_pandoc_fence_and_comment_stop_at_the_next_list_item() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    for (input, kind) in [
        ("- ~~~\n- next\n  ~~~\n", K::CODE_BLOCK),
        ("- item\n<!--\n- next\n-->\n", K::INLINE_HTML),
    ] {
        let tree = check(input, &options);
        assert_eq!(
            tree.descendants()
                .filter(|node| node.kind() == K::LIST_ITEM)
                .count(),
            2,
        );
        assert!(!tree.descendants().any(|node| node.kind() == kind));
    }
}

#[test]
fn quoted_fences_keep_tab_padding_outside_the_fence_and_body() {
    for (flavor, fence, marker) in [
        (Flavor::Gfm, "```math", K::DISPLAY_MATH_MARKER),
        (Flavor::VitePress, "```", K::CODE_FENCE_MARKER),
    ] {
        let input = format!("  >\t{fence}\n  >\tx\n  >\t```\n");
        let tree = check(&input, &ParserOptions::for_flavor(flavor));
        let markers: Vec<_> = tree
            .descendants_with_tokens()
            .filter_map(|element| element.into_token())
            .filter(|token| token.kind() == marker)
            .collect();
        assert_eq!(markers.len(), 2, "{tree:#?}");
        assert_eq!(markers[1].text(), "```");
    }
}

#[test]
fn reviewed_lazy_blocks_preserve_their_container_structure() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    check("> # Title\nfirst\n second\n", &options);
    for (input, kind, parent) in [
        (
            "> - item\n> ```python\n> print(1)\n> ```\n",
            K::CODE_BLOCK,
            K::BLOCK_QUOTE,
        ),
        ("- > Quote\n  - item\n", K::LIST, K::LIST_ITEM),
        ("> - item\n1. next\n", K::LIST, K::BLOCK_QUOTE),
        (
            "> Quote\n<!--\ncomment\n-->\nText\n",
            K::INLINE_HTML,
            K::PARAGRAPH,
        ),
        (
            "- > - +---+---+\n  >   | a | b |\n  >   +---+---+\n",
            K::GRID_TABLE,
            K::LIST_ITEM,
        ),
        (
            "-\t| a | b |\n  |---|---|\n  | 1 | 2 |\n",
            K::PIPE_TABLE,
            K::LIST_ITEM,
        ),
        (
            ">\tTerm\n> :   Definition\n",
            K::DEFINITION_LIST,
            K::BLOCK_QUOTE,
        ),
        (
            "Term\n:   Definition\n\\begin{center}\ncenter\n\\end{center}\n",
            K::TEX_BLOCK,
            K::DEFINITION,
        ),
        ("- item\n::: note\nbody\n:::\n", K::PLAIN, K::LIST_ITEM),
    ] {
        let tree = check(input, &options);
        let matches: Vec<_> = tree
            .descendants()
            .filter(|node| node.kind() == kind && node.parent().is_some_and(|p| p.kind() == parent))
            .collect();
        if input.starts_with("> - item\n1.") {
            assert_eq!(matches.len(), 2, "{tree:#?}");
        } else {
            assert!(!matches.is_empty(), "{tree:#?}");
        }
        if input.contains("<!--") {
            assert!(
                matches[0]
                    .ancestors()
                    .any(|node| node.kind() == K::BLOCK_QUOTE)
            );
            assert!(
                matches[0]
                    .parent()
                    .unwrap()
                    .text()
                    .to_string()
                    .contains("Text")
            );
        }
        if input.contains(":::") {
            assert!(matches[0].text().to_string().ends_with(":::\n"));
        }
    }
}

#[test]
fn nested_block_openers_use_the_planned_source_slice() {
    for (flavor, input, kind, expected) in [
        (
            Flavor::Pandoc,
            "- Top\n\n    > a | b\n    > --|--\n",
            K::TABLE_CELL,
            "a",
        ),
        (
            Flavor::Hugo,
            "- Top\n\n    > {{< foo >}}\n",
            K::HUGO_SHORTCODE_BLOCK,
            "{{< foo >}}\n",
        ),
        (
            Flavor::VitePress,
            "- Top\n\n    > ~~~txt\n    > x\n    > ~~~\n",
            K::CODE_FENCE_MARKER,
            "~~~",
        ),
        (
            Flavor::CommonMark,
            "- -\t~~~txt\n    x\n    ~~~\n",
            K::CODE_FENCE_CLOSE,
            "~~~\n",
        ),
        (
            Flavor::Pandoc,
            "- > ~~~txt\n> x\n> ~~~\n",
            K::CODE_FENCE_CLOSE,
            "~~~\n",
        ),
    ] {
        let tree = check(input, &ParserOptions::for_flavor(flavor));
        let found = tree
            .descendants_with_tokens()
            .find(|element| element.kind() == kind);
        assert_eq!(
            found.map(|element| element.to_string()).as_deref(),
            Some(expected),
            "{tree:#?}"
        );
    }
}

#[test]
fn nested_html_keeps_container_prefixes_out_of_the_payload() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    for (input, kind, expected) in [
        (
            "[^a]: X\n\n    > <div>\n    > abc\n    > </div>\n\n[^a]\n",
            K::HTML_BLOCK_DIV,
            "</div>\n",
        ),
        (
            "T\n:   <pre>\n x\n </pre>\n",
            K::HTML_BLOCK_RAW,
            "<pre>\n x\n </pre>\n",
        ),
    ] {
        let tree = check(input, &options);
        let html = tree.descendants().find(|node| node.kind() == kind).unwrap();
        let payload = if kind == K::HTML_BLOCK_DIV {
            html.last_child().unwrap()
        } else {
            html
        };
        assert_eq!(
            panache_parser::syntax::text_without_line_prefixes(&payload),
            expected,
            "{tree:#?}"
        );
    }
}

#[test]
fn pandoc_quoted_code_keeps_tab_bytes() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    for input in [
        ">\t```python\n> 1\n> ```\n",
        "> Prose.\n>\n>\t```python\n> 1\n> ```\n",
        ">\t```python\n>\t  1\n>\t```\n",
        ">\t    code\n>\t    more\n",
        ">\t   code\n",
        "  >\t    code\n  >\t    more\n",
    ] {
        let tree = check(input, &options);
        assert!(tree.descendants().any(|node| node.kind() == K::CODE_BLOCK));
    }
    let tree = check("> Prose.\n>\t```python\n> 1\n> ```\n", &options);
    assert!(!tree.descendants().any(|node| node.kind() == K::CODE_BLOCK));
}

#[test]
fn pandoc_indented_code_stays_inside_fenced_divs() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    for input in [
        "> ::: {.note}\n>\n>     code\n>     more\n> :::\n",
        "> - ::: {.note}\n>\n>       code\n>   :::\n",
        "- item\n\n  ::: {.note}\n\n      code\n  :::\n",
    ] {
        let tree = check(input, &options);
        let div = tree
            .descendants()
            .find(|node| node.kind() == K::FENCED_DIV)
            .unwrap();
        assert!(div.children().any(|child| child.kind() == K::CODE_BLOCK));
    }
}

#[test]
fn pandoc_tab_indented_underline_after_atx_is_code() {
    let tree = check("# Heading\n\t---\n", &ParserOptions::default());
    let blocks: Vec<_> = tree.children().map(|node| node.kind()).collect();
    assert_eq!(blocks, [K::HEADING, K::CODE_BLOCK]);
}

#[test]
fn pandoc_setext_precedes_other_blocks_at_the_start_of_a_div() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    for input in [
        "::: {.note}\n| A\n---\n:::\n",
        "::: {.note}\n<!-- comment -->\n---\n:::\n",
        "> ::: {.note}\n> | A\n> ---\n> :::\n",
        "::: {.note}\n# A\n---\n:::\n",
    ] {
        let tree = check(input, &options);
        let div = tree
            .descendants()
            .find(|node| node.kind() == K::FENCED_DIV)
            .unwrap();
        let heading = div
            .children()
            .find(|node| node.kind() == K::HEADING)
            .unwrap();
        assert!(heading.text().to_string().ends_with("---\n"), "{tree:#?}");
    }
}

#[test]
fn pandoc_blocks_follow_a_marked_blank_in_the_quote() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    for input in ["> - a\n>\n- b\n", "> - a\n>\n    - b\n"] {
        let tree = check(input, &options);
        let quote = tree.first_child().unwrap();
        let list = quote
            .children()
            .find(|child| child.kind() == K::LIST)
            .unwrap();
        assert_eq!(
            list.children()
                .filter(|child| child.kind() == K::LIST_ITEM)
                .count(),
            2
        );
        assert!(list.children().any(|child| child.kind() == K::BLANK_LINE));
    }

    for (input, kind) in [
        (">\n# Heading\n", K::HEADING),
        ("> a\n>\n***\n", K::HORIZONTAL_RULE),
    ] {
        let tree = check(input, &options);
        let quote = tree.first_child().unwrap();
        assert!(
            quote.children().any(|child| child.kind() == kind),
            "{tree:#?}"
        );
    }

    for input in ["> a\n>\n\n# Heading\n", "> a\n>\n```\ncode\n```\n"] {
        let tree = check(input, &options);
        assert_eq!(
            tree.children()
                .filter(|child| child.kind() != K::BLANK_LINE)
                .count(),
            2
        );
    }
}

#[test]
fn commonmark_straddling_list_tabs_leave_room_for_block_markers() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    for (input, kind) in [
        ("1. # Heading\n\t> quote\n", K::BLOCK_QUOTE),
        ("- - # Heading\n\t> quote\n", K::BLOCK_QUOTE),
        ("> - # Heading\n> \t> quote\n", K::BLOCK_QUOTE),
        ("- > a\n\t---\n", K::HORIZONTAL_RULE),
    ] {
        let tree = check(input, &options);
        assert!(
            tree.descendants().any(|node| node.kind() == kind
                && node
                    .parent()
                    .is_some_and(|parent| parent.kind() == K::LIST_ITEM)),
            "{tree:#?}"
        );
    }
}

#[test]
fn commonmark_indented_text_can_continue_a_reference_definition_paragraph() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    for input in ["[r]: /url\n    body\n", "- > [r]: /url\n  >     body\n"] {
        let tree = check(input, &options);
        assert!(
            tree.descendants()
                .any(|node| node.kind() == K::REFERENCE_DEFINITION)
        );
        assert!(tree.descendants().any(|node| node.kind() == K::PARAGRAPH));
        assert!(!tree.descendants().any(|node| node.kind() == K::CODE_BLOCK));
    }
    let tree = check("- > [r]: /url\n  >\n  >     body\n", &options);
    assert!(tree.descendants().any(|node| node.kind() == K::CODE_BLOCK));
}

#[test]
fn commonmark_fence_retains_all_marker_bytes_in_a_quoted_sublist() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    let tree = check("- > - # Heading\n  >     ```\n  >     code\n", &options);
    assert!(
        tree.descendants()
            .any(|node| node.kind() == K::CODE_FENCE_OPEN)
    );
}

#[test]
fn pandoc_comments_stay_inline_after_task_checkboxes() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    for input in [
        "- [x] <!-- note --> text\n",
        "- [x] <!-- note\n  - still\n  --> text\n",
    ] {
        let tree = check(input, &options);
        let item = tree
            .descendants()
            .find(|node| node.kind() == K::LIST_ITEM)
            .unwrap();
        let contents: Vec<_> = item.children().collect();
        assert_eq!(contents.len(), 1, "{tree:#?}");
        assert!(
            contents[0]
                .children()
                .any(|node| node.kind() == K::INLINE_HTML),
            "{tree:#?}"
        );
    }
    let tree = check("- [x] <!--\n  one\n\n  # two\n", &options);
    let item = tree
        .descendants()
        .find(|node| node.kind() == K::LIST_ITEM)
        .unwrap();
    assert!(item.children().any(|node| node.kind() == K::HEADING));
}

#[test]
fn pandoc_unclosed_comment_can_form_a_setext_heading() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    let tree = check("<!--\n---\n\n# Heading\n", &options);
    assert_eq!(
        tree.children()
            .filter(|node| node.kind() == K::HEADING)
            .count(),
        2
    );
    let tree = check("<!--\n---\n\n--> suffix\n", &options);
    assert_eq!(tree.first_child().unwrap().kind(), K::HTML_BLOCK_RAW);
    let tree = check(
        "> <!--\n> ---\n>\n> <!--\n> ---\n\n> <!--\n> ---\n> -->\n",
        &options,
    );
    assert_eq!(
        tree.descendants()
            .filter(|node| node.kind() == K::HEADING)
            .count(),
        2
    );
    assert!(
        tree.descendants()
            .any(|node| node.kind() == K::HTML_BLOCK_RAW)
    );
}

#[test]
fn pandoc_quoted_sublists_respect_the_start_number_restriction() {
    let mut options = ParserOptions::for_flavor(Flavor::Pandoc);
    for input in ["- > - 2. b\n", "- > 2. b\n"] {
        let tree = check(input, &options);
        assert_eq!(
            tree.descendants()
                .filter(|node| node.kind() == K::LIST)
                .count(),
            input.matches("- ").count(),
            "{tree:#?}"
        );
    }
    let tree = check("> 2. b\n", &options);
    assert!(tree.descendants().any(|node| node.kind() == K::LIST));
    options.pandoc_compat = panache_parser::PandocCompat::V3_9;
    let tree = check("- > - 2. b\n", &options);
    assert_eq!(
        tree.descendants()
            .filter(|node| node.kind() == K::LIST)
            .count(),
        3
    );
}

#[test]
fn pandoc_lifted_html_keeps_a_prefix_only_last_line() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    for input in [
        "term\n: - item\n<div>\n ",
        "term\n: - item\n<div>\n  text\n ",
    ] {
        let tree = check(input, &options);
        let div = tree
            .descendants()
            .find(|node| node.kind() == K::HTML_BLOCK_DIV)
            .unwrap();
        assert_eq!(div.last_token().unwrap().text(), " ");
    }
}

#[test]
fn raw_tex_openers_keep_exact_container_prefix_bytes() {
    let options = ParserOptions::default();
    for input in [">\t\\newpage\n", "- >\n  \\newpage\n", ">\n>\t\\newpage\n"] {
        let tree = check(input, &options);
        assert!(tree.descendants().any(|node| node.kind() == K::TEX_BLOCK));
    }
}

#[test]
fn pandoc_headings_keep_their_container_continuations() {
    let options = ParserOptions::default();
    for (input, content, parent) in [
        ("- Heading\n  ---\nNext\n", K::PLAIN, K::LIST_ITEM),
        ("> # Heading\n1. item\n", K::LIST, K::BLOCK_QUOTE),
        ("> # Heading\n# Second\n", K::HEADING, K::BLOCK_QUOTE),
        ("- # Heading\n# Second\n", K::HEADING, K::LIST_ITEM),
    ] {
        let tree = check(input, &options);
        let continuation = tree
            .descendants()
            .filter(|node| node.kind() == content)
            .last()
            .unwrap();
        assert_eq!(continuation.parent().unwrap().kind(), parent, "{input:?}");
    }
}

#[test]
fn pandoc_setext_uses_the_list_content_column_and_can_follow_a_rule() {
    let options = ParserOptions::default();
    for (input, heading_text) in [
        ("-\tTitle\n\t===\n", "Title"),
        ("***\n# Heading\n---\n", "# Heading"),
    ] {
        let tree = check(input, &options);
        let contents: Vec<_> = tree
            .descendants()
            .filter(|node| node.kind() == K::HEADING_CONTENT)
            .map(|node| node.text().to_string())
            .collect();
        assert_eq!(contents, [heading_text], "{input:?}");
    }
}

#[test]
fn commonmark_fences_interrupt_incomplete_reference_definitions() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    for input in ["- [r]:\n  ```text\n  ```\n", "[r]:\n```text\n```\n"] {
        let tree = check(input, &options);
        assert!(
            !tree
                .descendants()
                .any(|node| node.kind() == K::REFERENCE_DEFINITION)
        );
        assert!(
            tree.descendants()
                .any(|node| node.kind() == K::CODE_FENCE_CLOSE)
        );
    }
}

#[test]
fn commonmark_a_quoted_reference_can_precede_lazy_prose() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    let tree = check("- > [r]: /x\nContinued.\n", &options);
    let quote = tree
        .descendants()
        .find(|node| node.kind() == K::BLOCK_QUOTE)
        .unwrap();
    assert_eq!(
        quote.children().map(|node| node.kind()).collect::<Vec<_>>(),
        [K::REFERENCE_DEFINITION, K::PARAGRAPH]
    );
}

#[test]
fn commonmark_nonbreaking_space_is_indented_code_content() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    for input in ["    \u{a0}\n    x\n", "    x\n    \u{a0}\n"] {
        let tree = check(input, &options);
        let code = tree.first_child().unwrap();
        assert_eq!(code.kind(), K::CODE_BLOCK);
        assert_eq!(code.text(), input);
        assert!(
            code.descendants_with_tokens()
                .any(|el| el.kind() == K::TEXT && el.as_token().unwrap().text() == "\u{a0}")
        );
    }
}

#[test]
fn quoted_multiline_reference_destinations_and_titles_stop_at_the_next_definition() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    let input = "> [a]:\n> /a\n> [b]:\n> /b\n> \"a title\n> over two lines\"\n> [c]:\n> /c\n";
    let tree = check(input, &options);
    let definitions: Vec<_> = tree
        .descendants()
        .filter(|node| node.kind() == K::REFERENCE_DEFINITION)
        .map(|node| node.text().to_string())
        .collect();
    assert_eq!(
        definitions,
        [
            "[a]:\n> /a\n",
            "[b]:\n> /b\n> \"a title\n> over two lines\"\n",
            "[c]:\n> /c\n"
        ]
    );
}

#[test]
fn jupyter_html_with_utf8_continuation_projects_as_raw_html() {
    let options = ParserOptions::for_flavor(Flavor::Jupyter);
    let tree = check("1. a\n  <div>\né\n", &options);
    let native = panache_parser::to_pandoc_ast_with_options(&tree, &options);
    assert!(
        native.contains("RawBlock ( Format \"html\" ) \"<div>\""),
        "{native}"
    );
}

#[test]
fn vitepress_fence_keeps_space_before_a_straddling_tab() {
    let options = ParserOptions::for_flavor(Flavor::VitePress);
    let tree = check("- b\n \t~~~\n  c\n  ~~~\n", &options);
    assert!(
        tree.descendants()
            .any(|node| node.kind() == K::CODE_FENCE_CLOSE)
    );
}

#[test]
fn gfm_list_footnote_body_uses_its_own_indent() {
    let options = ParserOptions::for_flavor(Flavor::Gfm);
    let tree = check("- Item\n  [^n]:\n      line\n", &options);
    let note = tree
        .descendants()
        .find(|node| node.kind() == K::FOOTNOTE_DEFINITION)
        .unwrap();
    assert!(note.children().any(|node| node.kind() == K::PARAGRAPH));
    assert!(!note.children().any(|node| node.kind() == K::CODE_BLOCK));
}

#[test]
fn commonmark_quoted_list_continues_after_two_marked_blanks() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    let tree = check("> - Item\n>\n>\n>   More.\n", &options);
    let item = tree
        .descendants()
        .find(|node| node.kind() == K::LIST_ITEM)
        .unwrap();
    assert!(item.text().to_string().contains("More."));
}

#[test]
fn commonmark_tab_after_quote_marker_allows_outer_heading() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    let tree = check("> > quoted\n>\t# Heading\n", &options);
    let quote = tree.first_child().unwrap();
    assert!(quote.children().any(|node| node.kind() == K::HEADING));
}

#[test]
fn pandoc_lazy_raw_tex_stays_inside_innermost_list_item() {
    let tree = check(
        "- a\n  - b\n\\begin{verbatim}\nx\n\\end{verbatim}\n",
        &ParserOptions::default(),
    );
    let tex = tree
        .descendants()
        .find(|node| node.kind() == K::TEX_BLOCK)
        .unwrap();
    assert_eq!(
        tex.ancestors()
            .filter(|node| node.kind() == K::LIST_ITEM)
            .count(),
        2
    );
    assert!(tex.text().to_string().contains("\nx\n\\end{verbatim}\n"));
}

#[test]
fn pandoc_list_item_div_contains_a_list_without_blank_lines() {
    let tree = check("- ::: {.c}\n  - item\n  :::\n", &ParserOptions::default());
    let div = tree
        .descendants()
        .find(|node| node.kind() == K::FENCED_DIV)
        .unwrap();
    assert!(div.children().any(|node| node.kind() == K::LIST));
    assert!(div.children().any(|node| node.kind() == K::DIV_FENCE_CLOSE));
}

#[test]
fn pandoc_line_block_starts_empty_footnote_body() {
    let tree = check("[^n]:\n    | One.\n    | Two.\n", &ParserOptions::default());
    let note = tree.first_child().unwrap();
    assert_eq!(note.kind(), K::FOOTNOTE_DEFINITION);
    assert!(note.children().any(|node| node.kind() == K::LINE_BLOCK));
}

#[test]
fn pandoc_quoted_reference_accepts_indented_title() {
    let tree = check(
        "> [a]: /url\n>     \"Title\"\n> <hr>\n",
        &ParserOptions::default(),
    );
    let quote = tree.first_child().unwrap();
    let reference = quote
        .children()
        .find(|node| node.kind() == K::REFERENCE_DEFINITION)
        .unwrap();
    assert!(reference.text().to_string().contains("\"Title\""));
    assert!(!quote.children().any(|node| node.kind() == K::CODE_BLOCK));
}

#[test]
fn commonmark_empty_ordered_item_keeps_indented_sibling() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    let tree = check("9.\n\n   7. item\n", &options);
    let list = tree.first_child().unwrap();
    assert_eq!(
        list.children()
            .filter(|node| node.kind() == K::LIST_ITEM)
            .count(),
        2
    );
    assert_eq!(tree.children().count(), 1);
}

#[test]
fn vitepress_quoted_list_fence_emits_the_planned_opener() {
    let options = ParserOptions::for_flavor(Flavor::VitePress);
    let tree = check("> -\t> ~~~\n", &options);
    let marker = tree
        .descendants_with_tokens()
        .filter_map(|element| element.into_token())
        .find(|token| token.kind() == K::CODE_FENCE_MARKER)
        .unwrap();
    assert_eq!(marker.text(), "~~~");

    let closed = check("> -\t> ~~~\n>     > x\n>     > ~~~\n", &options);
    assert!(
        closed
            .descendants()
            .any(|node| node.kind() == K::CODE_FENCE_CLOSE)
    );
}

#[test]
fn pandoc_indented_code_does_not_repeat_tab_separated_quote_markers() {
    let options = ParserOptions::default();
    let tree = check(">\t>\t\tx\n>\t>\t\ty\n", &options);
    let code = tree
        .descendants()
        .find(|node| node.kind() == K::CODE_BLOCK)
        .unwrap();
    assert_eq!(
        code.descendants_with_tokens()
            .filter_map(|element| element.into_token())
            .filter(|token| token.kind() == K::TEXT)
            .map(|token| token.text().to_owned())
            .collect::<Vec<_>>(),
        ["x", "y"]
    );
}

#[test]
fn pandoc_pipe_separator_can_belong_to_a_quoted_ordered_item() {
    let options = ParserOptions::default();
    let tree = check("> 12. | a |\n>     |---|\n>     | b |\n", &options);
    let table = tree
        .descendants()
        .find(|node| node.kind() == K::PIPE_TABLE)
        .unwrap();
    assert_eq!(table.parent().unwrap().kind(), K::LIST_ITEM);
}

#[test]
fn pandoc_rejected_ordered_sublist_keeps_checkbox_text() {
    let tree = check(
        "1. 2. [x] done\n",
        &ParserOptions::for_flavor(Flavor::Pandoc),
    );
    assert_eq!(
        tree.descendants()
            .filter(|node| node.kind() == K::LIST_ITEM)
            .count(),
        1
    );
    assert!(
        !tree
            .descendants_with_tokens()
            .any(|element| element.kind() == K::TASK_CHECKBOX)
    );
}

#[test]
fn vitepress_tab_indented_list_quote_keeps_the_entire_fence() {
    let tree = check(
        "- Item\n  \t> ```\n  \t> code\n  \t> ```\n",
        &ParserOptions::for_flavor(Flavor::VitePress),
    );
    let fence = tree
        .descendants()
        .find(|node| node.kind() == K::CODE_BLOCK)
        .unwrap();
    assert_eq!(fence.parent().unwrap().kind(), K::BLOCK_QUOTE);
    assert!(
        fence
            .children()
            .any(|node| node.kind() == K::CODE_FENCE_CLOSE)
    );
    assert_eq!(
        fence
            .descendants_with_tokens()
            .filter(|element| element.kind() == K::CODE_FENCE_MARKER)
            .count(),
        2
    );
}

#[test]
fn pandoc_block_precedence_keeps_nested_structure() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    for (input, kind, parent) in [
        ("-\n# Heading\n", K::HEADING, K::LIST_ITEM),
        (
            "-\n> A | B\n  --|--\n  a | b\n",
            K::PIPE_TABLE,
            K::LIST_ITEM,
        ),
        (
            "> <hr>\n- A | B\n--|--\na | b\n",
            K::PIPE_TABLE,
            K::LIST_ITEM,
        ),
        (
            "> <hr>\n> > A | B\n--|--\na | b\n",
            K::PIPE_TABLE,
            K::BLOCK_QUOTE,
        ),
        (
            "- ::: {.c}\n\n  ---\n  title: Example\n  ---\n\n  :::\n",
            K::YAML_METADATA,
            K::FENCED_DIV,
        ),
        (
            "[repo]: /link\n: The repo path.\n",
            K::DEFINITION_LIST,
            K::DOCUMENT,
        ),
        (
            "- [x] Task title\n  :   The task description.\n",
            K::DEFINITION_LIST,
            K::LIST_ITEM,
        ),
        ("<hr>\n\t***\n", K::HORIZONTAL_RULE, K::DOCUMENT),
        ("<hr>\n| A\n===\n", K::HEADING, K::DOCUMENT),
        (
            "- <!-- note -->\n    ---\n",
            K::HORIZONTAL_RULE,
            K::LIST_ITEM,
        ),
        ("Term\n: a\n    ===\n", K::PLAIN, K::DEFINITION),
        (">     code\nprose\n", K::PARAGRAPH, K::BLOCK_QUOTE),
        ("> > <hr>\n> > \tText\n", K::PARAGRAPH, K::BLOCK_QUOTE),
    ] {
        let tree = check(input, &options);
        assert!(
            tree.descendants().any(|node| node.kind() == kind
                && node.parent().is_some_and(|node| node.kind() == parent)),
            "{input:?}"
        );
    }
}

#[test]
fn multimarkdown_tabbed_underline_keeps_the_quote_hard_break() {
    let tree = check(
        "> Heading [id]  \n>\t---\n",
        &ParserOptions::for_flavor(Flavor::MultiMarkdown),
    );
    assert!(!tree.descendants().any(|node| node.kind() == K::HEADING));
    assert!(
        tree.descendants_with_tokens()
            .any(|element| element.kind() == K::HARD_LINE_BREAK)
    );
}

#[test]
fn pandoc_lazy_table_in_quoted_list_keeps_following_item() {
    let tree = check(
        "> <hr>\n- A | B\n--|--\na | b\n- sibling\n",
        &ParserOptions::for_flavor(Flavor::Pandoc),
    );
    let list = tree
        .descendants()
        .find(|node| node.kind() == K::LIST)
        .unwrap();
    assert_eq!(list.parent().unwrap().kind(), K::BLOCK_QUOTE);
    assert_eq!(
        list.children()
            .filter(|node| node.kind() == K::LIST_ITEM)
            .count(),
        2
    );
}

#[test]
fn pandoc_bare_nested_bullet_keeps_lazy_prose() {
    for input in ["- a\n  *\n  b\n", "- a\n  * b\n    +\n    b\n"] {
        let tree = check(input, &ParserOptions::default());
        let item = tree
            .descendants()
            .filter(|node| node.kind() == K::LIST_ITEM)
            .last()
            .unwrap();
        assert!(
            item.children()
                .any(|node| node.kind() == K::PLAIN && node.text().to_string().contains('b')),
            "{input:?}"
        );
    }
}

#[test]
fn commonmark_does_not_accept_an_indented_setext_underline_inside_a_list() {
    let tree = check(
        "- a\n    \t===\n",
        &ParserOptions::for_flavor(Flavor::CommonMark),
    );
    assert!(!tree.descendants().any(|node| node.kind() == K::HEADING));
}

#[test]
fn pandoc_unmarked_blank_separates_quotes_inside_a_body() {
    for input in [
        "Term\n:   > Intro\n\n    > ### Heading\n",
        "[^id]: > Intro\n\n    > ### Heading\n",
    ] {
        let tree = check(input, &ParserOptions::default());
        let quotes: Vec<_> = tree
            .descendants()
            .filter(|node| node.kind() == K::BLOCK_QUOTE)
            .collect();
        assert_eq!(quotes.len(), 2, "{input:?}");
        assert_eq!(quotes[0].parent(), quotes[1].parent(), "{input:?}");
        assert!(
            quotes[1].children().any(|node| node.kind() == K::HEADING),
            "{input:?}"
        );
    }
}

#[test]
fn pandoc_setext_heading_takes_precedence_after_atx_heading() {
    let tree = check("# Heading\n| verse\n===\n", &ParserOptions::default());
    assert_eq!(
        tree.children()
            .filter(|node| node.kind() == K::HEADING)
            .count(),
        2
    );
}

#[test]
fn pandoc_indented_pipe_after_list_html_is_prose() {
    let tree = check("- <!-- x -->\n   | A\n", &ParserOptions::default());
    let item = tree
        .descendants()
        .find(|node| node.kind() == K::LIST_ITEM)
        .unwrap();
    assert!(item.children().any(|node| node.kind() == K::PLAIN));
    assert!(!tree.descendants().any(|node| node.kind() == K::LINE_BLOCK));
}

#[test]
fn quarto_html_tags_in_closed_fence_allow_distant_token_reuse() {
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    let input = format!(
        "```html\n{}```\n\nA person cant finish yet.\n",
        "<div></div>\n".repeat(100)
    );
    let tree = check(&input, &options);
    let start = input.find("cant").unwrap() + 3;
    let edit = Edit {
        range: start..start,
        insert: "'".into(),
    };
    let updated = edit.apply(&input);
    let result = reparse(&tree.green().to_owned(), &[], &edit, &updated, &options).unwrap();
    assert_eq!(result.strategy, ReparseStrategy::Token);
    assert_eq!(result.green, check(&updated, &options).green().to_owned());
}

#[test]
fn commonmark_quote_reference_keeps_adjacent_html_inline() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    for input in ["> [r]: /x\n<span>\n", "> [r]: /x\n> <span>\n"] {
        let tree = check(input, &options);
        assert!(tree.descendants().any(|node| node.kind() == K::INLINE_HTML));
        assert!(!tree.descendants().any(|node| node.kind() == K::HTML_BLOCK));
    }
    let tree = check("> [r]: /x\n>\n> <span>\n", &options);
    assert!(tree.descendants().any(|node| node.kind() == K::HTML_BLOCK));
}

#[test]
fn pandoc_footnote_comment_after_rule_is_a_block() {
    let tree = check(
        "[^a]: ***\n    <!-- x -->\n\nSee [^a].\n",
        &ParserOptions::default(),
    );
    let note = tree.first_child().unwrap();
    assert!(note.children().any(|node| node.kind() == K::HTML_BLOCK_RAW));
    assert_eq!(tree.children().last().unwrap().text(), "See [^a].\n");
}

#[test]
fn commonmark_fences_use_source_columns_inside_quotes() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    for input in [
        "1. >\t``` sh\n   >x\n   >```\n",
        "> 1.\t- ``` sh\n>   \t  foo\n>   \t  ```\n",
    ] {
        let tree = check(input, &options);
        let blocks: Vec<_> = tree
            .descendants()
            .filter(|node| node.kind() == K::CODE_BLOCK)
            .collect();
        assert_eq!(blocks.len(), 1, "{tree:#?}");
        assert!(
            blocks[0]
                .children()
                .any(|node| node.kind() == K::CODE_FENCE_CLOSE),
            "{tree:#?}"
        );
    }
}

#[test]
fn gfm_nested_list_in_footnote_uses_the_body_column() {
    let tree = check(
        "[^f]:\n    - a\n      - b\n\nSee [^f].\n",
        &ParserOptions::for_flavor(Flavor::Gfm),
    );
    let list = tree
        .descendants()
        .find(|node| node.kind() == K::LIST)
        .unwrap();
    assert!(
        list.descendants()
            .skip(1)
            .any(|node| node.kind() == K::LIST)
    );
}

#[test]
fn pandoc_shallower_marked_blank_ends_the_inner_quote() {
    let options = ParserOptions::default();
    for tail in ["Tail", "> Tail"] {
        let tree = check(&format!("> > # Heading\n>\n{tail}\n"), &options);
        let quote = tree.first_child().unwrap();
        assert_eq!(
            quote.children().last().unwrap().kind(),
            K::PARAGRAPH,
            "{tree:#?}"
        );
    }
    let tree = check("> > # Heading\n>\n> > Tail\n", &options);
    assert_eq!(
        tree.descendants()
            .filter(|node| node.kind() == K::BLOCK_QUOTE)
            .count(),
        3
    );
}

#[test]
fn pandoc_unmatched_fence_continues_footnote_prose() {
    let tree = check("[^a]: note\n```\n\nSee [^a].\n", &ParserOptions::default());
    let note = tree.first_child().unwrap();
    assert_eq!(note.text(), "[^a]: note\n```\n");
}

#[test]
fn commonmark_bare_item_tab_continuation_can_start_indented_code() {
    let tree = check(
        "- \t\n \t   code\n",
        &ParserOptions::for_flavor(Flavor::CommonMark),
    );
    assert!(tree.descendants().any(|node| node.kind() == K::CODE_BLOCK));
}

#[test]
fn pandoc_quoted_div_opener_is_not_a_definition_term() {
    let tree = check(
        "> ::: {.box}\n> : detail\n> :::\n",
        &ParserOptions::default(),
    );
    let quote = tree.first_child().unwrap();
    assert!(quote.children().any(|node| node.kind() == K::FENCED_DIV));
}

#[test]
fn pandoc_stray_colon_fence_continues_definition_prose() {
    let tree = check(
        "Term\n: definition\n\n    next\n:::\n",
        &ParserOptions::default(),
    );
    let definition = tree
        .descendants()
        .find(|node| node.kind() == K::DEFINITION)
        .unwrap();
    assert!(definition.text().to_string().ends_with("next\n:::\n"));
}

#[test]
fn pandoc_unclosed_comment_leaves_the_div_closer_available() {
    let tree = check(
        "::: {.box}\n    code\n<!-- open\n:::\n",
        &ParserOptions::default(),
    );
    let div = tree.first_child().unwrap();
    assert!(div.children().any(|node| node.kind() == K::DIV_FENCE_CLOSE));
    assert!(!div.children().any(|node| node.kind() == K::HTML_BLOCK_RAW));

    let tree = check(
        "::: {.box}\n<!-- open\n:::\nstill -->\n:::\n",
        &ParserOptions::default(),
    );
    let div = tree.first_child().unwrap();
    assert!(div.children().any(|node| node.kind() == K::HTML_BLOCK_RAW));
}

#[test]
fn pandoc_escaped_pipe_cannot_continue_a_table() {
    let tree = check(
        "- | A | B |\n  | --- | --- |\n  | 1 | 2 |\n  x \\|\n",
        &ParserOptions::default(),
    );
    let table = tree
        .descendants()
        .find(|node| node.kind() == K::PIPE_TABLE)
        .unwrap();
    assert!(!table.text().to_string().contains("x"));
}

#[test]
fn quoted_multiline_reference_title_excludes_container_prefixes() {
    use panache_parser::syntax::{AstNode, ReferenceDefinition};

    let tree = check(
        "See [r].\n\n> [r]: /x\n> \"a\n> b\"\n",
        &ParserOptions::default(),
    );
    let reference = tree
        .descendants()
        .find_map(ReferenceDefinition::cast)
        .unwrap();
    assert_eq!(reference.title().as_deref(), Some("a\nb"));
    assert!(panache_parser::to_pandoc_ast(&tree).contains(r#""a b""#));
}

#[test]
fn pandoc_container_boundaries_preserve_block_ownership() {
    for (input, kind, parent, text) in [
        ("- ```\n  x\n  ```\ntail\n", K::PLAIN, K::LIST_ITEM, "tail"),
        ("- > - foo\n  - bar\n", K::LIST, K::LIST_ITEM, "bar"),
        (
            "-\nA | B\n--|--\na | b\n",
            K::PIPE_TABLE,
            K::LIST_ITEM,
            "a | b",
        ),
        ("> [r]: /x\n> ===\n", K::HEADING, K::BLOCK_QUOTE, "[r]"),
        (
            "- > [r]: /x\ncontinued\n",
            K::PARAGRAPH,
            K::BLOCK_QUOTE,
            "continued",
        ),
        ("> * * *\n    Hi\n", K::PARAGRAPH, K::BLOCK_QUOTE, "Hi"),
        (
            "> Quote\nTerm\n: definition\n",
            K::PARAGRAPH,
            K::BLOCK_QUOTE,
            "definition",
        ),
        ("- <style>\n\n  foo\n", K::PLAIN, K::LIST_ITEM, "foo"),
    ] {
        let tree = check(input, &ParserOptions::default());
        assert!(
            tree.descendants().skip(1).any(|node| {
                node.kind() == kind
                    && node.parent().is_some_and(|node| node.kind() == parent)
                    && node.text().to_string().contains(text)
            }),
            "{input:?}\n{tree:#?}"
        );
    }
}

#[test]
fn pandoc_container_prose_does_not_promote_block_markers() {
    for (input, kind, expected) in [
        (
            "Note[^n]\n\n[^n]: footnote\n~~~text\nx\n~~~\n",
            K::CODE_BLOCK,
            0,
        ),
        (">\tTitle\n>\t====\n", K::HEADING, 0),
        (">\t::: note\n>\tbody\n>\t:::\n", K::FENCED_DIV, 0),
        ("> - A\n>     ---\n", K::HEADING, 0),
        ("- - a\n  - b\n\n  \tcode\n  \tmore\n", K::CODE_BLOCK, 0),
        ("- # A\n   # B\n", K::HEADING, 1),
    ] {
        let tree = check(input, &ParserOptions::default());
        assert_eq!(
            tree.descendants()
                .filter(|node| node.kind() == kind)
                .count(),
            expected,
            "{input:?}\n{tree:#?}"
        );
    }
}

#[test]
fn pandoc_definition_owns_its_lazy_closed_fence() {
    let tree = check(
        "Term\n: body\n\n  More\n```\ncode\n```\n",
        &ParserOptions::default(),
    );
    let fence = tree
        .descendants()
        .find(|node| node.kind() == K::CODE_BLOCK)
        .unwrap();
    assert_eq!(fence.parent().unwrap().kind(), K::DEFINITION);
}

#[test]
fn commonmark_container_boundaries_respect_references_and_tab_stops() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    let tree = check("-\n  [r]:\n  /url\n\n[r]\n", &options);
    assert!(
        tree.descendants()
            .any(|node| node.kind() == K::REFERENCE_DEFINITION)
    );
    let tree = check(">\t>> quote\n>\t>> next\n", &options);
    assert_eq!(
        tree.descendants()
            .filter(|node| node.kind() == K::BLOCK_QUOTE)
            .count(),
        3
    );
    let tree = check("- 3. a\n  4. b\n\n  \tcode\n  \tmore\n", &options);
    let outer_item = tree.first_child().unwrap().first_child().unwrap();
    assert_eq!(
        outer_item
            .children()
            .map(|node| node.kind())
            .collect::<Vec<_>>(),
        [K::LIST, K::BLANK_LINE, K::PLAIN]
    );
}

#[test]
fn commonmark_fences_preserve_tabbed_quote_prefixes_and_markers() {
    let source = ">\t> ~~~\n>\t> x\n>\t> ~~~\n";
    let tree = check(source, &ParserOptions::for_flavor(Flavor::CommonMark));
    let code = tree
        .descendants()
        .find(|node| node.kind() == K::CODE_BLOCK)
        .unwrap();
    let markers: Vec<_> = code
        .descendants_with_tokens()
        .filter_map(|element| element.into_token())
        .filter(|token| token.kind() == K::CODE_FENCE_MARKER)
        .collect();
    assert_eq!(markers.len(), 2);
    assert!(markers.iter().all(|token| token.text() == "~~~"));
}

#[test]
fn gfm_unclosed_footnote_fences_keep_indented_blank_lines() {
    let tree = check(
        "[^n]:\n    ~~~\n    x\n    \nOutside\n\n[^n]\n",
        &ParserOptions::for_flavor(Flavor::Gfm),
    );
    let content = tree
        .descendants()
        .find(|node| node.kind() == K::CODE_CONTENT)
        .unwrap();
    assert_eq!(
        content
            .children_with_tokens()
            .filter(|element| element.kind() == K::NEWLINE)
            .count(),
        2
    );
}

#[test]
fn reviewed_container_blocks_are_lossless_and_keep_their_kind() {
    for (flavor, input, kind) in [
        (
            Flavor::CommonMark,
            ">\t>\n>\t>     x\n>\t>     y\n",
            K::CODE_BLOCK,
        ),
        (
            Flavor::Pandoc,
            "- Item\n\n\t------\n\tHello\n\t------\n",
            K::SIMPLE_TABLE,
        ),
        (
            Flavor::Gfm,
            ">\t```math\n>\tx + y\n>\t```\n",
            K::MATH_CONTENT,
        ),
        (
            Flavor::Myst,
            "[^n]: Opening.\n\n    ```{warning}\n    Read this.\n    ```\n",
            K::MYST_DIRECTIVE,
        ),
        (
            Flavor::Pandoc,
            "[^n]: Opening.\n\n    ---\n    title: Example\n    ---\n",
            K::YAML_METADATA,
        ),
    ] {
        let tree = check(input, &ParserOptions::for_flavor(flavor));
        assert!(
            tree.descendants().any(|node| node.kind() == kind),
            "{input:?}\n{tree:#?}"
        );
    }
}

#[test]
fn pandoc_lazy_tabbed_quote_fence_keeps_the_recognized_opener() {
    let tree = check(">\n\t~~~\n>\t~~~\n", &ParserOptions::default());
    let fence = tree
        .descendants()
        .find(|node| node.kind() == K::CODE_FENCE_OPEN)
        .unwrap();
    assert_eq!(fence.first_token().unwrap().text(), "~~~");
}

#[test]
fn myst_quoted_list_indent_stays_outside_the_closing_fence() {
    let tree = check(
        "> - Item\n>\n>   ```{note}\n>   Body.\n>     ```\n",
        &ParserOptions::for_flavor(Flavor::Myst),
    );
    let close = tree
        .descendants()
        .find(|node| node.kind() == K::MYST_DIRECTIVE_CLOSE)
        .unwrap();
    let fence = close
        .children_with_tokens()
        .filter_map(|element| element.into_token())
        .find(|token| token.kind() == K::MYST_DIRECTIVE_FENCE)
        .unwrap();
    assert_eq!(fence.text(), "```");
}

#[test]
fn gfm_tabbed_quote_math_keeps_multiline_tex_content() {
    let tree = check(
        ">\t```math\n>\t\\frac{x\n>\t+y}{z}\n>\t```\n",
        &ParserOptions::for_flavor(Flavor::Gfm),
    );
    let math = tree
        .descendants()
        .find(|node| node.kind() == K::DISPLAY_MATH)
        .unwrap();
    assert_eq!(
        panache_parser::syntax::math::math_content_text(&math),
        "\t\\frac{x\n\t+y}{z}\n"
    );
    assert!(panache_parser::syntax::math::math_diagnostics(&tree).is_empty());
}

#[test]
fn gfm_unmarked_prose_after_a_quoted_footnote_stays_outside() {
    let tree = check(
        "> [^n]: Note\n>\nOutside.\n",
        &ParserOptions::for_flavor(Flavor::Gfm),
    );
    assert_eq!(tree.first_child().unwrap().text(), "> [^n]: Note\n>\n");
    assert_eq!(tree.last_child().unwrap().text(), "Outside.\n");
}

#[test]
fn gfm_dedented_footnote_is_a_sibling_of_the_list() {
    let input = "Text[^n].\n\n- Item\n[^n]: Note.\n";
    let mut options = ParserOptions::for_flavor(Flavor::Gfm);
    let tree = check(input, &options);
    assert_eq!(tree.last_child().unwrap().kind(), K::FOOTNOTE_DEFINITION);
    assert!(
        tree.descendants()
            .any(|node| node.kind() == K::FOOTNOTE_REFERENCE)
    );

    options.extensions.footnotes = false;
    let tree = check(input, &options);
    assert_eq!(tree.last_child().unwrap().text(), "- Item\n[^n]: Note.\n");
}

#[test]
fn pandoc_dedented_fence_uses_the_owning_list_item() {
    let options = ParserOptions::default();
    for (input, owner_kind) in [
        (
            "- Outer\n  - Inner\n  ```python\nprint(1)\n```\n",
            K::LIST_ITEM,
        ),
        (
            "> - Outer\n>   - Inner\n>   ```python\nprint(1)\n```\n",
            K::LIST_ITEM,
        ),
        (
            "- Outer\n  - Middle\n    - Inner\n    ```python\nprint(1)\n```\n",
            K::LIST_ITEM,
        ),
        (
            "- Outer\n\n  > - Inner\n  > ```python\n> print(1)\n> ```\n",
            K::BLOCK_QUOTE,
        ),
    ] {
        let tree = check(input, &options);
        let code = tree
            .descendants()
            .find(|node| node.kind() == K::CODE_BLOCK)
            .expect("code block with a lazy closer");
        let owner = code.parent().unwrap();
        assert_eq!(owner.kind(), owner_kind);
        assert!(owner.children().any(|node| node.kind() == K::LIST));
    }

    for input in [
        "- Outer\n  - Inner\n  ```python\n\nprint(1)\n```\n",
        "- Outer\n  - Inner\n  ```python\n- print(1)\n```\n",
    ] {
        let tree = check(input, &options);
        assert!(!tree.descendants().any(|node| node.kind() == K::CODE_BLOCK));
    }
}

#[test]
fn pandoc_rejected_div_preserves_the_footnote_indent() {
    let options = ParserOptions::default();
    for input in [
        "[^n]:~~~\n~~~\n    <div\n:></div>\n",
        "[^n]:~~~\n~~~\n    <div\n    :></div>\n",
        "[^n]:~~~\n~~~\n    <div bad.name=x></div>\n",
    ] {
        let tree = check(input, &options);
        let html = tree
            .descendants()
            .find(|node| node.kind() == K::HTML_BLOCK_RAW)
            .unwrap();
        assert!(html.text().to_string().starts_with("    <div"));
        assert!(html.text().to_string().ends_with("</div>\n"));
    }
}

#[test]
fn pandoc_marked_setext_underline_precedes_a_quoted_footnote() {
    let options = ParserOptions::default();
    for (input, owner) in [
        ("> [^n]: Note.\n> ---\n", K::BLOCK_QUOTE),
        ("> - Item\n>\n>   [^n]: Note.\n>   ---\n", K::LIST_ITEM),
    ] {
        let tree = check(input, &options);
        let heading = tree
            .descendants()
            .find(|node| node.kind() == K::HEADING)
            .unwrap();
        assert_eq!(heading.parent().unwrap().kind(), owner);
        assert!(heading.text().to_string().contains("[^n]: Note."));
        assert!(
            !tree
                .descendants()
                .any(|node| node.kind() == K::FOOTNOTE_DEFINITION)
        );
    }
}

#[test]
fn gfm_unclosed_footnote_fence_leaves_the_outer_separator() {
    let tree = check(
        "[^n]: Note\n\n    ```\n    code\n\nOutside.\n",
        &ParserOptions::for_flavor(Flavor::Gfm),
    );
    assert_eq!(
        tree.children().map(|node| node.kind()).collect::<Vec<_>>(),
        [K::FOOTNOTE_DEFINITION, K::BLANK_LINE, K::PARAGRAPH]
    );
}

#[test]
fn commonmark_quoted_nested_list_keeps_blank_outside_items() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    let tree = check("> - - a\n>   \n> b\n", &options);
    let quote = tree.first_child().unwrap();
    assert_eq!(
        quote.children().map(|node| node.kind()).collect::<Vec<_>>(),
        [K::LIST, K::BLANK_LINE, K::PARAGRAPH]
    );
}

#[test]
fn commonmark_quoted_reference_can_take_a_lazy_title() {
    use panache_parser::syntax::{AstNode, ReferenceDefinition};

    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    for (input, title) in [
        ("> [x]: /u\n(title)\n\n[x]\n", "title"),
        ("> [x]:\n> /u\n(title)\n\n[x]\n", "title"),
        (
            "> [x]:\n> /u\n> \"first\nsecond\"\n\n[x]\n",
            "first\nsecond",
        ),
        ("> [x]: /u\n\"first\nsecond\"\n\n[x]\n", "first\nsecond"),
        ("> [x]: /u\n> \"first\nsecond\"\n\n[x]\n", "first\nsecond"),
    ] {
        let tree = check(input, &options);
        let reference = tree
            .descendants()
            .find_map(ReferenceDefinition::cast)
            .unwrap_or_else(|| panic!("missing reference definition in {input:?}"));
        assert_eq!(reference.title().as_deref(), Some(title));
    }
    let tree = check("> [x]: /u\n\"first\n# Heading\"\n\n[x]\n", &options);
    let reference = tree
        .descendants()
        .find_map(ReferenceDefinition::cast)
        .unwrap();
    assert!(reference.title().is_none());
    assert!(tree.children().any(|node| node.kind() == K::HEADING));
}

#[test]
fn commonmark_straddling_tab_keeps_quoted_list_html_opaque() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    let tree = check(
        "> - - a\n>   \t<pre>\n>   \tfoo    bar\n>   \t</pre>\n",
        &options,
    );
    let html = tree
        .descendants()
        .find(|node| node.kind() == K::HTML_BLOCK)
        .unwrap();
    assert_eq!(html.parent().unwrap().kind(), K::LIST_ITEM);
    assert!(html.text().to_string().contains("foo    bar"));
}

#[test]
fn pandoc_list_div_keeps_lazy_body_and_closer() {
    let tree = check(
        "- Item\n\n  ::: {.note}\nBody\n:::\n",
        &ParserOptions::default(),
    );
    let div = tree
        .descendants()
        .find(|node| node.kind() == K::FENCED_DIV)
        .unwrap();
    assert_eq!(div.parent().unwrap().kind(), K::LIST_ITEM);
    assert!(div.children().any(|node| node.kind() == K::DIV_FENCE_CLOSE));
    assert!(div.text().to_string().contains("Body"));
}

#[test]
fn pandoc_bare_bullet_keeps_an_unindented_pipe_table() {
    let tree = check(
        "-\n| A | B |\n|---|---|\n| 1 | 2 |\n",
        &ParserOptions::default(),
    );
    let table = tree
        .descendants()
        .find(|node| node.kind() == K::PIPE_TABLE)
        .unwrap();
    assert_eq!(table.parent().unwrap().kind(), K::LIST_ITEM);
}

#[test]
fn region_reparse_preserves_pandoc_setext_after_leading_blank() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    let input = format!("\n> Quote\n---\n\n{}", "Filler.\n\n".repeat(16));
    let tree = check(&input, &options);
    let edit = Edit {
        range: 3..8,
        insert: "Heading".into(),
    };
    let updated = edit.apply(&input);
    let result = reparse(&tree.green().to_owned(), &[], &edit, &updated, &options).unwrap();
    assert_eq!(result.strategy, ReparseStrategy::Region);
    let full = check(&updated, &options);
    assert_eq!(result.green, full.green().to_owned());
    assert_eq!(full.children().nth(1).unwrap().kind(), K::HEADING);
}

#[test]
fn gfm_bare_bullet_keeps_an_indented_pipe_table() {
    let tree = check(
        "-\n  a | b\n  ---|---\n  c | d\n",
        &ParserOptions::for_flavor(Flavor::Gfm),
    );
    let table = tree
        .descendants()
        .find(|node| node.kind() == K::PIPE_TABLE)
        .unwrap();
    assert_eq!(table.parent().unwrap().kind(), K::LIST_ITEM);
}

#[test]
fn pandoc_unmarked_fence_stays_in_quote_after_bare_item() {
    let tree = check("> -\n```\n> x\n> ```\n", &ParserOptions::default());
    let quote = tree.first_child().unwrap();
    assert_eq!(quote.kind(), K::BLOCK_QUOTE);
    assert_eq!(
        quote.children().map(|node| node.kind()).collect::<Vec<_>>(),
        [K::LIST, K::CODE_BLOCK]
    );
}

#[test]
fn pandoc_quoted_list_caption_ends_with_the_quote() {
    let options = ParserOptions::default();
    for (input, parent) in [
        ("> - Table: Caption\n\n  ---\n  X\n  ---\n", K::DOCUMENT),
        (
            "> - Table: Caption\n>\n>   ---\n>   X\n>   ---\n",
            K::LIST_ITEM,
        ),
    ] {
        let tree = check(input, &options);
        let table = tree
            .descendants()
            .find(|node| node.kind() == K::SIMPLE_TABLE)
            .unwrap();
        assert_eq!(table.parent().unwrap().kind(), parent);
    }
}

#[test]
fn commonmark_blank_keeps_a_tabbed_quote_in_the_inner_item() {
    let tree = check(
        "- - first\n\n\t> text\n",
        &ParserOptions::for_flavor(Flavor::CommonMark),
    );
    let quote = tree
        .descendants()
        .find(|node| node.kind() == K::BLOCK_QUOTE)
        .unwrap();
    assert_eq!(
        quote
            .ancestors()
            .filter(|node| node.kind() == K::LIST_ITEM)
            .count(),
        2
    );
}

#[test]
fn pandoc_nested_list_tab_supplies_indentation_only_once() {
    let tree = check("- - # A\n\tB\n", &ParserOptions::default());
    let item = tree
        .descendants()
        .filter(|node| node.kind() == K::LIST_ITEM)
        .last()
        .unwrap();
    assert_eq!(
        item.children().map(|node| node.kind()).collect::<Vec<_>>(),
        [K::HEADING, K::PLAIN]
    );
}

#[test]
fn pandoc_nested_bare_bullets_keep_dedented_prose() {
    for input in ["- Outer\n\n  -\nText\n", "- -\nText\n"] {
        let tree = check(input, &ParserOptions::default());
        let paragraph = tree
            .descendants()
            .find(|node| node.kind() == K::PLAIN && node.text().to_string().contains("Text"))
            .unwrap();
        assert_eq!(
            paragraph
                .ancestors()
                .filter(|node| node.kind() == K::LIST_ITEM)
                .count(),
            2
        );
    }
}

#[test]
fn pandoc_definition_body_list_keeps_lazy_pipe_rows() {
    let tree = check(
        "Term\n\n:   - A | B\n    --|--\n    a | b\n",
        &ParserOptions::default(),
    );
    let table = tree
        .descendants()
        .find(|node| node.kind() == K::PIPE_TABLE)
        .unwrap();
    assert_eq!(table.parent().unwrap().kind(), K::LIST_ITEM);
    assert!(table.ancestors().any(|node| node.kind() == K::DEFINITION));
    assert!(table.text().to_string().contains("a | b"));
}

#[test]
fn pandoc_list_div_keeps_the_existing_quote_on_a_lazy_line() {
    let tree = check("- ::: {.a}\n  > A\n> B\n  :::\n", &ParserOptions::default());
    let div = tree
        .descendants()
        .find(|node| node.kind() == K::FENCED_DIV)
        .unwrap();
    let quote = div
        .children()
        .find(|node| node.kind() == K::BLOCK_QUOTE)
        .unwrap();
    assert!(quote.text().to_string().contains("> B"));
    assert!(div.children().any(|node| node.kind() == K::DIV_FENCE_CLOSE));
}

#[test]
fn pandoc_bare_bullet_keeps_an_unfinished_html_tag_as_prose() {
    let input = "-\n<div id=\"x\"\n";
    let tree = check(input, &ParserOptions::default());
    let list = tree.first_child().unwrap();
    assert_eq!(list.kind(), K::LIST);
    assert_eq!(list.text(), input);
}

#[test]
fn pandoc_lazy_headings_stay_inside_their_containers() {
    for (input, owner) in [
        ("> ---\n# Heading\n", K::BLOCK_QUOTE),
        ("> ```\n> x\n> ```\n# Heading\n", K::BLOCK_QUOTE),
        ("- ```\n  x\n  ```\n# Heading\n", K::LIST_ITEM),
        ("> -\n# Heading\n", K::LIST_ITEM),
        ("> - -\n# Heading\n", K::LIST_ITEM),
    ] {
        let tree = check(input, &ParserOptions::default());
        let heading = tree
            .descendants()
            .find(|node| node.kind() == K::HEADING)
            .unwrap();
        assert_eq!(heading.parent().unwrap().kind(), owner, "{input:?}");
    }
}

#[test]
fn pandoc_quote_marker_can_start_a_setext_heading_after_atx() {
    let tree = check("# First\n> Second\n---\n", &ParserOptions::default());
    assert_eq!(
        tree.children().map(|node| node.kind()).collect::<Vec<_>>(),
        [K::HEADING, K::HEADING]
    );
}

#[test]
fn pandoc_lazy_rule_after_html_stays_inside_definition() {
    let tree = check(
        "Term\n:   <div>\n    text\n    </div>\n---\n",
        &ParserOptions::default(),
    );
    let rule = tree
        .descendants()
        .find(|node| node.kind() == K::HORIZONTAL_RULE)
        .unwrap();
    assert_eq!(rule.parent().unwrap().kind(), K::DEFINITION);
}

#[test]
fn pandoc_lazy_indented_list_marker_starts_a_quoted_sibling() {
    for input in ["> - item\n\t- sibling\n", "> > - item\n\t- sibling\n"] {
        let tree = check(input, &ParserOptions::default());
        let list = tree
            .descendants()
            .find(|node| node.kind() == K::LIST)
            .unwrap();
        assert_eq!(
            list.children()
                .filter(|node| node.kind() == K::LIST_ITEM)
                .count(),
            2
        );
    }
}

#[test]
fn pandoc_empty_list_marker_padding_does_not_change_the_content_column() {
    let tree = check("-     \n    text\n", &ParserOptions::default());
    assert_eq!(tree.first_child().unwrap().text(), tree.text());
    assert!(!tree.descendants().any(|node| node.kind() == K::CODE_BLOCK));
}

#[test]
fn commonmark_indent_past_a_nested_list_prefix_does_not_interrupt_prose() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    for marker in ["# B", "***"] {
        let tree = check(&format!("- - a\n    \t{marker}\n"), &options);
        assert!(
            !tree
                .descendants()
                .any(|node| matches!(node.kind(), K::HEADING | K::HORIZONTAL_RULE))
        );
    }
}

#[test]
fn pandoc_lazy_container_blocks_keep_their_owners() {
    for (input, path) in [
        (
            "-   | A |\n  | --- |\n  | B |\n",
            &[K::PIPE_TABLE, K::LIST_ITEM][..],
        ),
        (
            "- > ```python\nprint(1)\n```\n",
            &[K::CODE_BLOCK, K::BLOCK_QUOTE, K::LIST_ITEM],
        ),
        (
            "> > ***\n>     - child\n",
            &[K::LIST, K::BLOCK_QUOTE, K::BLOCK_QUOTE],
        ),
        ("> # heading\n| verse\n", &[K::LINE_BLOCK, K::BLOCK_QUOTE]),
        (
            "> # heading\n<div>\n</div>\n",
            &[K::HTML_BLOCK_DIV, K::BLOCK_QUOTE],
        ),
        (
            "> > ::: {.box}\n> body\n> > :::\n",
            &[
                K::DIV_FENCE_CLOSE,
                K::FENCED_DIV,
                K::BLOCK_QUOTE,
                K::BLOCK_QUOTE,
            ],
        ),
        (
            "- | verse\n::: {.box}\nbody\n:::\n- second\n",
            &[K::FENCED_DIV, K::LIST_ITEM, K::LIST],
        ),
    ] {
        let tree = check(input, &ParserOptions::for_flavor(Flavor::Pandoc));
        assert!(
            tree.descendants().any(|node| node
                .ancestors()
                .map(|ancestor| ancestor.kind())
                .take(path.len())
                .eq(path.iter().copied())),
            "{input:?} should contain {path:?}: {tree:#?}"
        );
        assert_eq!(tree.children().count(), 1, "{input:?}: {tree:#?}");
    }
}

#[test]
fn pandoc_lazy_container_prose_keeps_literal_markers() {
    for (input, kind, literal) in [
        (
            "A[^n].\n\n[^n]: A note\n> continued\n",
            K::FOOTNOTE_DEFINITION,
            "> continued",
        ),
        ("- > text\n***\n", K::BLOCK_QUOTE, "***"),
    ] {
        let tree = check(input, &ParserOptions::for_flavor(Flavor::Pandoc));
        let owner = tree.descendants().find(|node| node.kind() == kind).unwrap();
        assert!(
            owner.children().any(
                |node| node.kind() == K::PARAGRAPH && node.text().to_string().contains(literal)
            ),
            "{tree:#?}"
        );
    }
}

#[test]
fn pandoc_definition_markers_after_blank_require_the_list_quote() {
    for (input, following) in [
        ("> - text\n\n  : item\n", K::PARAGRAPH),
        ("> - text\n\n>   : item\n", K::BLOCK_QUOTE),
    ] {
        let tree = check(input, &ParserOptions::for_flavor(Flavor::Pandoc));
        assert_eq!(
            tree.children().map(|node| node.kind()).collect::<Vec<_>>(),
            [K::BLOCK_QUOTE, K::BLANK_LINE, following]
        );
        assert!(
            !tree
                .descendants()
                .any(|node| node.kind() == K::DEFINITION_LIST)
        );
    }
}

#[test]
fn pandoc_tabbed_definition_in_a_list_has_plain_content() {
    for input in ["- text\n\t~\n\tnext\n", "- text\n\t~\n\t\tnext\n"] {
        let tree = check(input, &ParserOptions::for_flavor(Flavor::Pandoc));
        let definition = tree
            .descendants()
            .find(|node| node.kind() == K::DEFINITION)
            .unwrap();
        assert!(
            definition
                .children()
                .any(|node| node.kind() == K::PLAIN && node.text().to_string().contains("next")),
            "{tree:#?}"
        );
    }
}

#[test]
fn pandoc_lazy_blocks_keep_their_container() {
    for (input, child_kind, parent_kind, count) in [
        ("- > # Heading\n# Next\n", K::HEADING, K::BLOCK_QUOTE, 2),
        ("- Item\n\n  ***\nMore text\n", K::PLAIN, K::LIST_ITEM, 2),
        (
            "- Item\n\n  [ref]: /url\nMore text\n",
            K::PLAIN,
            K::LIST_ITEM,
            2,
        ),
        (
            "> | A |\n> | - |\n> | B |\n- Item\n",
            K::LIST,
            K::BLOCK_QUOTE,
            1,
        ),
        (
            "Text[^n]\n\n[^n]: ~~~\n    code\n    ~~~\n- Item\n",
            K::LIST,
            K::FOOTNOTE_DEFINITION,
            1,
        ),
        (
            "> > 1. First\n> > 2. Second\n- Item\n",
            K::LIST,
            K::BLOCK_QUOTE,
            2,
        ),
    ] {
        let tree = check(input, &ParserOptions::default());
        let parents = tree
            .descendants()
            .filter(|node| node.kind() == child_kind)
            .map(|node| node.parent().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(parents.len(), count, "{input}");
        assert!(
            parents.iter().all(|node| node.kind() == parent_kind),
            "{input}"
        );
        assert!(parents.windows(2).all(|pair| pair[0] == pair[1]), "{input}");
    }
}

#[test]
fn pandoc_pipe_table_takes_precedence_over_a_quoted_ordered_list() {
    for (spaces, parent) in [(3, K::BLOCK_QUOTE), (4, K::LIST_ITEM)] {
        let indent = " ".repeat(spaces + 1);
        let input = format!("> 9. | a |\n>{indent}|---|\n>{indent}| b |\n");
        let tree = check(&input, &ParserOptions::default());
        let table = tree
            .descendants()
            .find(|node| node.kind() == K::PIPE_TABLE)
            .unwrap();
        assert_eq!(table.parent().unwrap().kind(), parent, "{input}");
    }
}

#[test]
fn pandoc_list_advance_leaves_room_for_a_quote_after_a_tab() {
    let tree = check("- > First\n\t> Second\n", &ParserOptions::default());
    let quote = tree
        .descendants()
        .find(|node| node.kind() == K::BLOCK_QUOTE)
        .unwrap();
    assert!(
        quote
            .descendants_with_tokens()
            .filter_map(|elem| elem.into_token())
            .any(|token| token.kind() == K::LINE_PREFIX && token.text() == ">")
    );
}

#[test]
fn gfm_pipe_table_can_start_at_a_tabbed_list_indent() {
    let tree = check(
        "* Item\n\n\t| a |\n\t| --- |\n\t| b |\n",
        &ParserOptions::for_flavor(Flavor::Gfm),
    );
    let table = tree
        .descendants()
        .find(|node| node.kind() == K::PIPE_TABLE)
        .unwrap();
    assert_eq!(table.parent().unwrap().kind(), K::LIST_ITEM);
}

#[test]
fn myst_quote_padding_tabs_allow_directive_openers_and_closers() {
    let options = ParserOptions::for_flavor(Flavor::Myst);
    for input in [
        ">\t```{note}\n>\tbody\n>\t```\n",
        ">\t```{code-block}\n>\tbody\n>\t```\n",
        ">\t````{note}\n>\t```{note}\n>\tbody\n>\t````\n>\t````\n",
    ] {
        let tree = check(input, &options);
        assert!(
            tree.descendants()
                .any(|node| node.kind() == K::MYST_DIRECTIVE_CLOSE)
        );
        assert!(!tree.descendants().any(|node| node.kind() == K::CODE_BLOCK));
    }
}

#[test]
fn commonmark_quote_padding_tabs_are_html_prefixes() {
    let tree = check(
        "- >\t<div>\n  >\n  >\t</div>\n",
        &ParserOptions::for_flavor(Flavor::CommonMark),
    );
    let html = tree
        .descendants()
        .filter(|node| node.kind() == K::HTML_BLOCK)
        .collect::<Vec<_>>();
    assert_eq!(html.len(), 2);
    assert_eq!(html[0].text(), "<div>\n");
    assert_eq!(html[1].text(), "</div>\n");
}

#[test]
fn vitepress_alert_preserves_fence_markers_after_a_tabbed_quote_prefix() {
    let options = ParserOptions::for_flavor(Flavor::VitePress);
    for (input, marker_count) in [
        ("> > [!TIP]\n>\t> ~~~\n> > body\n", 1),
        ("> > [!TIP]\n>\t> ~~~\n> > body\n> > ~~~\n", 2),
        ("> > [!TIP]\n>\t> ~~~\n> > body\n>\t> ~~~\n", 2),
    ] {
        let tree = check(input, &options);
        let code = tree
            .descendants()
            .find(|node| node.kind() == K::CODE_BLOCK)
            .unwrap();
        assert_eq!(code.parent().unwrap().kind(), K::ALERT);
        let markers = code
            .descendants_with_tokens()
            .filter_map(|element| element.into_token())
            .filter(|token| token.kind() == K::CODE_FENCE_MARKER)
            .collect::<Vec<_>>();
        assert_eq!(markers.len(), marker_count);
        assert!(markers.iter().all(|marker| marker.text() == "~~~"));
    }
}

#[test]
fn commonmark_references_can_continue_across_lazy_quote_lines() {
    for input in [
        "> [a]: /one\n[b]: /two\n\n[b]\n",
        "> [a]: /one\n[b]:\n/two\n\n[b]\n",
    ] {
        let tree = check(input, &ParserOptions::for_flavor(Flavor::CommonMark));
        let quote = tree.first_child().unwrap();
        assert_eq!(
            quote
                .children()
                .filter(|node| node.kind() == K::REFERENCE_DEFINITION)
                .count(),
            2
        );
        assert_eq!(paragraph_links(&tree), ["[b]"]);
    }
}

#[test]
fn commonmark_checkboxes_require_whitespace_after_the_list_marker() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    let tree = check("-[x] done\n\n> -[x] done\n\n- first\n-[x] done\n", &options);
    assert_eq!(
        tree.descendants()
            .filter(|node| node.kind() == K::LIST_ITEM)
            .count(),
        1
    );
    assert!(
        !tree
            .descendants()
            .any(|node| node.kind() == K::TASK_CHECKBOX)
    );
}

#[test]
fn pandoc_unmarked_rules_follow_completed_blocks_inside_containers() {
    for (input, owner) in [
        ("> ```\n> x\n> ```\n---\n", K::BLOCK_QUOTE),
        ("- ```\n  x\n  ```\n---\n", K::LIST_ITEM),
        ("> Title\n> ==\n---\n", K::BLOCK_QUOTE),
    ] {
        let tree = check(input, &ParserOptions::default());
        let rule = tree
            .descendants()
            .find(|node| node.kind() == K::HORIZONTAL_RULE)
            .unwrap();
        assert_eq!(rule.parent().unwrap().kind(), owner, "{input:?}");
    }
}

#[test]
fn pandoc_blocks_after_a_heading_stay_in_the_innermost_quote() {
    for (input, kind) in [
        (">> # Heading\n- Item\n", K::LIST),
        (">> # Heading\n# Next\n", K::HEADING),
    ] {
        let tree = check(input, &ParserOptions::default());
        let quote = tree
            .descendants()
            .filter(|node| node.kind() == K::BLOCK_QUOTE)
            .last()
            .unwrap();
        assert_eq!(quote.last_child().unwrap().kind(), kind);
        if kind == K::HEADING {
            assert_eq!(
                quote.children().filter(|node| node.kind() == kind).count(),
                2
            );
        }
    }
}

#[test]
fn pandoc_heading_shaped_prose_stays_in_a_quote_inside_a_list_or_definition() {
    for input in ["- > Text\n# Heading\n", "Term\n:   > Text\n# Heading\n"] {
        let tree = check(input, &ParserOptions::default());
        let quote = tree
            .descendants()
            .find(|node| node.kind() == K::BLOCK_QUOTE)
            .unwrap();
        assert_eq!(quote.last_child().unwrap().text(), "Text\n# Heading\n");
    }
}

#[test]
fn pandoc_unindented_lists_follow_completed_blocks_inside_footnotes() {
    for input in [
        "See.[^n]\n\n[^n]: Title\n    ==\n- Item\n",
        "See.[^n]\n\n[^n]: A | B\n    --|--\n    a|b\n- Item\n",
    ] {
        let tree = check(input, &ParserOptions::default());
        let list = tree
            .descendants()
            .find(|node| node.kind() == K::LIST)
            .unwrap();
        assert_eq!(list.parent().unwrap().kind(), K::FOOTNOTE_DEFINITION);
    }
}

#[test]
fn pandoc_quoted_pipe_table_caption_accepts_lazy_continuations() {
    let tree = check(
        "> A | B\n> --|--\n> a|b\n> : Caption\n# Next\n",
        &ParserOptions::default(),
    );
    let caption = tree
        .descendants()
        .find(|node| node.kind() == K::TABLE_CAPTION)
        .unwrap();
    assert!(caption.text().to_string().contains("# Next"));
    assert!(!tree.descendants().any(|node| node.kind() == K::HEADING));
}

#[test]
fn pandoc_pipe_separator_indent_must_be_consumed_by_the_list_or_below_four() {
    for (input, has_table) in [
        ("123. A | B\n   --|--\n   x|y\n", true),
        ("123. A | B\n    --|--\n    x|y\n", false),
        ("123. A | B\n     --|--\n     x|y\n", true),
        ("- | A |\n| --- |\n| B |\n", true),
        ("-   | A |\n  | --- |\n  | B |\n", true),
    ] {
        let tree = check(input, &ParserOptions::default());
        assert_eq!(
            tree.descendants().any(|node| node.kind() == K::PIPE_TABLE),
            has_table
        );
    }
}

#[test]
fn pandoc_indented_heading_markers_after_bare_item_stay_in_prose() {
    let tree = check("-\n  # First\n  ---\n", &ParserOptions::default());
    let item = tree
        .descendants()
        .find(|node| node.kind() == K::LIST_ITEM)
        .unwrap();
    assert_eq!(item.last_child().unwrap().kind(), K::PLAIN);
    assert_eq!(item.last_child().unwrap().text(), "\n  # First\n  ---\n");
}

#[test]
fn pandoc_lazy_native_div_stays_in_quote_after_horizontal_rule() {
    let tree = check("> ***\n<div>\nText\n</div>\n", &ParserOptions::default());
    let div = tree
        .descendants()
        .find(|node| node.kind() == K::HTML_BLOCK_DIV)
        .unwrap();
    assert_eq!(div.parent().unwrap().kind(), K::BLOCK_QUOTE);
}

#[test]
fn pandoc_lifted_div_plain_paragraph_depends_on_closer_indentation_and_adjacency() {
    for (input, kind) in [
        ("- <div>\n    A paragraph.\n    </div>\n", K::PLAIN),
        ("- <div>\n    A paragraph.\n\n    </div>\n", K::PARAGRAPH),
        ("- <div>\n    A paragraph.\n  </div>\n", K::PARAGRAPH),
    ] {
        let tree = check(input, &ParserOptions::default());
        let div = tree
            .descendants()
            .find(|node| node.kind() == K::HTML_BLOCK_DIV)
            .unwrap();
        assert_eq!(div.children().nth(1).unwrap().kind(), kind);
    }
}

#[test]
fn commonmark_fenced_code_consumes_quote_padding_before_list_indent() {
    let tree = check(
        "> -\t ```python\n>\t print(1)\n>\t ```\n",
        &ParserOptions::for_flavor(Flavor::CommonMark),
    );
    let code = tree
        .descendants()
        .find(|node| node.kind() == K::CODE_CONTENT)
        .unwrap();
    assert_eq!(
        panache_parser::syntax::text_without_line_prefixes(&code),
        "print(1)\n"
    );
}

#[test]
fn commonmark_lazy_title_can_close_after_a_marked_destination() {
    let tree = check(
        "[a]\n\n- Item.\n\n  [a]:\n  /a \"first\nsecond\"\n",
        &ParserOptions::for_flavor(Flavor::CommonMark),
    );
    assert_eq!(paragraph_links(&tree), ["[a]"]);
    let title = tree
        .descendants()
        .find(|node| node.kind() == K::REFERENCE_TITLE)
        .unwrap();
    assert_eq!(title.text(), "\"first\nsecond\"");
}

#[test]
fn commonmark_indented_lazy_reference_after_quoted_definition_is_literal() {
    let tree = check(
        "> [a]: /a\n [b]: /b\n\n[b]\n",
        &ParserOptions::for_flavor(Flavor::CommonMark),
    );
    let quote = tree.first_child().unwrap();
    assert_eq!(quote.last_child().unwrap().kind(), K::PARAGRAPH);
    assert!(paragraph_links(&tree).is_empty());
}

#[test]
fn pandoc_lazy_blocks_after_a_heading_stay_in_the_list_item() {
    for (input, kinds) in [
        ("- Title\n  ==\n---\n", [K::HEADING, K::HORIZONTAL_RULE]),
        ("> - # First\n# Second\n", [K::HEADING, K::HEADING]),
    ] {
        let tree = check(input, &ParserOptions::default());
        let item = tree
            .descendants()
            .find(|node| node.kind() == K::LIST_ITEM)
            .unwrap();
        assert_eq!(
            item.children().map(|node| node.kind()).collect::<Vec<_>>(),
            kinds,
            "{input:?}"
        );
    }
}

#[test]
fn pandoc_indented_lazy_prose_after_a_rule_stays_in_the_inner_quote() {
    let tree = check(">> ***\n    a\n", &ParserOptions::default());
    let quote = tree
        .descendants()
        .filter(|node| node.kind() == K::BLOCK_QUOTE)
        .last()
        .unwrap();
    assert_eq!(
        quote.children().map(|node| node.kind()).collect::<Vec<_>>(),
        [K::HORIZONTAL_RULE, K::PARAGRAPH]
    );
}

#[test]
fn pandoc_lazy_heading_after_a_pipe_table_stays_in_quote() {
    let tree = check("> A | B\n> --|--\n# Next\n", &ParserOptions::default());
    let heading = tree
        .descendants()
        .find(|node| node.kind() == K::HEADING)
        .unwrap();
    assert_eq!(heading.parent().unwrap().kind(), K::BLOCK_QUOTE);
}

#[test]
fn pandoc_lazy_marker_starts_a_different_list_after_a_nested_list_in_quote() {
    let tree = check("> - - First\n2. Next\n", &ParserOptions::default());
    let quote = tree.first_child().unwrap();
    let lists = quote
        .children()
        .filter(|node| node.kind() == K::LIST)
        .collect::<Vec<_>>();
    assert_eq!(lists.len(), 2);
    assert!(lists[1].text().to_string().starts_with("2. "));
}

#[test]
fn pandoc_lazy_native_div_stays_in_list_item_after_horizontal_rule() {
    let tree = check("- ***\n<div>\nText\n</div>\n", &ParserOptions::default());
    let div = tree
        .descendants()
        .find(|node| node.kind() == K::HTML_BLOCK_DIV)
        .unwrap();
    let item = div.parent().unwrap();
    assert_eq!(item.kind(), K::LIST_ITEM);
    assert_eq!(item.first_child().unwrap().kind(), K::HORIZONTAL_RULE);
}

#[test]
fn commonmark_bare_dash_after_reference_is_literal_in_list_item() {
    let tree = check(
        "-\n  [a]: /a\n  -\n",
        &ParserOptions::for_flavor(Flavor::CommonMark),
    );
    let item = tree
        .descendants()
        .find(|node| node.kind() == K::LIST_ITEM)
        .unwrap();
    let text = item.last_child().unwrap();
    assert_eq!(text.kind(), K::PLAIN);
    assert_eq!(
        panache_parser::syntax::text_without_line_prefixes(&text).trim(),
        "-"
    );
}

#[test]
fn tab_indented_gfm_footnote_stays_in_the_list_item() {
    let tree = check(
        "- a\n\t[^a]: Note\n\nUse [^a].\n",
        &ParserOptions::for_flavor(Flavor::Gfm),
    );
    let note = tree
        .descendants()
        .find(|node| node.kind() == K::FOOTNOTE_DEFINITION)
        .unwrap();
    assert_eq!(note.parent().unwrap().kind(), K::LIST_ITEM);
}

#[test]
fn commonmark_quote_padding_tab_does_not_indent_an_empty_list_item_body() {
    let tree = check(
        "- a\n  >\t2.\n  >\tparagraph\n",
        &ParserOptions::for_flavor(Flavor::CommonMark),
    );
    let quote = tree
        .descendants()
        .find(|node| node.kind() == K::BLOCK_QUOTE)
        .unwrap();
    assert_eq!(
        quote.children().map(|node| node.kind()).collect::<Vec<_>>(),
        [K::LIST, K::PARAGRAPH]
    );
}

#[test]
fn pandoc_lazy_marked_blank_does_not_split_sibling_items() {
    let tree = check("- > a\n>\n- b\n", &ParserOptions::default());
    let list = tree.first_child().unwrap();
    assert_eq!(list.kind(), K::LIST);
    assert_eq!(
        list.children().map(|node| node.kind()).collect::<Vec<_>>(),
        [K::LIST_ITEM, K::LIST_ITEM]
    );
    let quote = list.first_child().unwrap().first_child().unwrap();
    assert_eq!(quote.kind(), K::BLOCK_QUOTE);
    assert_eq!(quote.text().to_string(), "> a\n>\n");
}

#[test]
fn pandoc_reviewed_block_openers_keep_their_container() {
    for (input, kind, parent) in [
        (">\n\t- - -\n\ttext\n", K::HORIZONTAL_RULE, K::BLOCK_QUOTE),
        ("- [r]: /url\n---\n", K::HEADING, K::LIST_ITEM),
        ("- [r]: /url\n===\n", K::HEADING, K::LIST_ITEM),
        (
            "> Term\n    : Definition\n",
            K::DEFINITION_LIST,
            K::BLOCK_QUOTE,
        ),
        (
            "> Term\n\t: Definition\n",
            K::DEFINITION_LIST,
            K::BLOCK_QUOTE,
        ),
        ("- \n```\n", K::PLAIN, K::LIST_ITEM),
        ("- \n:::\n", K::PLAIN, K::LIST_ITEM),
        (">>\n> ::: note\n:::\n", K::DIV_FENCE_CLOSE, K::FENCED_DIV),
        ("</script>\n---\n", K::INLINE_HTML, K::HEADING_CONTENT),
        ("> <hr>\n+ item\n", K::LIST, K::BLOCK_QUOTE),
    ] {
        let tree = check(input, &ParserOptions::default());
        let block = tree.descendants().find(|node| node.kind() == kind).unwrap();
        assert_eq!(block.parent().unwrap().kind(), parent, "{input:?}");
        if kind == K::PLAIN {
            assert_eq!(block.text().to_string(), &input[2..]);
        }
    }
}

#[test]
fn commonmark_reference_lookahead_rejects_complete_nonlabels() {
    let source = "> # Heading\n> [Status]\n> # Another\n> [multi\n> line]: /url\n\n[multi line]\n";
    let tree = check(source, &ParserOptions::for_flavor(Flavor::CommonMark));
    let definitions: Vec<_> = tree
        .descendants()
        .filter(|node| node.kind() == K::REFERENCE_DEFINITION)
        .collect();
    assert_eq!(definitions.len(), 1);
    assert!(definitions[0].text().to_string().contains("/url"));
}

#[test]
fn commonmark_fence_after_a_marked_blank_is_outside_the_empty_item() {
    let tree = check(
        "- > -\n  >\n  >   ~~~\n",
        &ParserOptions::for_flavor(Flavor::CommonMark),
    );
    let fence = tree
        .descendants()
        .find(|node| node.kind() == K::CODE_BLOCK)
        .unwrap();
    assert_eq!(fence.parent().unwrap().kind(), K::BLOCK_QUOTE);
}

#[test]
fn commonmark_tabbed_underline_takes_precedence_over_a_reference_destination() {
    let tree = check(
        "- [r]:\n  \t===\n",
        &ParserOptions::for_flavor(Flavor::CommonMark),
    );
    let heading = tree
        .descendants()
        .find(|node| node.kind() == K::HEADING)
        .unwrap();
    assert_eq!(heading.parent().unwrap().kind(), K::LIST_ITEM);
}

#[test]
fn gfm_tab_indented_footnote_stays_in_the_quote() {
    let tree = check(
        "> 2.\n>  \t[^r]: Note\n\nUse [^r].\n",
        &ParserOptions::for_flavor(Flavor::Gfm),
    );
    let note = tree
        .descendants()
        .find(|node| node.kind() == K::FOOTNOTE_DEFINITION)
        .unwrap();
    assert_eq!(note.parent().unwrap().kind(), K::BLOCK_QUOTE);
}

#[test]
fn pandoc_fence_and_definition_lookahead_respects_block_ownership() {
    for (source, kind, parent) in [
        ("> - \n```python\n>\n> ```\n", K::CODE_BLOCK, K::BLOCK_QUOTE),
        (
            "- \n\t```\n\t: Explanation\n",
            K::DEFINITION_LIST,
            K::LIST_ITEM,
        ),
        (
            "- ```\n  :   Explanation\n",
            K::DEFINITION_LIST,
            K::LIST_ITEM,
        ),
        ("- > a\n  >\n***\n", K::HORIZONTAL_RULE, K::BLOCK_QUOTE),
        ("- </script>\n    ---\n", K::HORIZONTAL_RULE, K::LIST_ITEM),
        (
            "> Name    Age\n------    ---\nAlice     42\n",
            K::SIMPLE_TABLE,
            K::DOCUMENT,
        ),
        (
            ">>\n> ::: note\nBody\n:::\n- Item\n",
            K::LIST,
            K::BLOCK_QUOTE,
        ),
    ] {
        let tree = check(source, &ParserOptions::default());
        let block = tree.descendants().find(|node| node.kind() == kind).unwrap();
        assert_eq!(block.parent().unwrap().kind(), parent, "{source:?}");
    }
}

#[test]
fn pandoc_quoted_tab_simple_table_keeps_header_cells() {
    let source = ">\tA  B\n>\t-- --\n>\tx  y\n";
    let tree = check(source, &ParserOptions::for_flavor(Flavor::Pandoc));
    let header = tree
        .descendants()
        .find(|node| node.kind() == K::TABLE_HEADER)
        .unwrap();
    let cells: Vec<_> = header
        .children()
        .filter(|node| node.kind() == K::TABLE_CELL)
        .map(|node| node.text().to_string())
        .collect();
    assert_eq!(cells, ["A", "B"]);
}

#[test]
fn tab_indented_pipe_tables_stay_in_their_containers() {
    for (flavor, source, owner) in [
        (
            Flavor::Pandoc,
            "> -\tx | y\n>   --|--\n>   a | b\n",
            K::LIST_ITEM,
        ),
        (
            Flavor::Gfm,
            ">\tx | y\n>\t--|--\n>\ta | b\n",
            K::BLOCK_QUOTE,
        ),
    ] {
        let tree = check(source, &ParserOptions::for_flavor(flavor));
        let table = tree
            .descendants()
            .find(|node| node.kind() == K::PIPE_TABLE)
            .unwrap();
        assert_eq!(table.parent().unwrap().kind(), owner, "{source:?}");
    }
}

#[test]
fn pandoc_lazy_headings_keep_their_container() {
    for (source, owner) in [
        ("> > - # Heading\n# Followup\n", K::LIST_ITEM),
        ("> -     code\n# Followup\n", K::LIST_ITEM),
        (
            "> [^n]:\n>     [r]: /x\n# Followup\n\nSee [^n].\n",
            K::FOOTNOTE_DEFINITION,
        ),
        ("Term\n:   <!--\n    --> Followup\n    ---\n", K::DEFINITION),
    ] {
        let tree = check(source, &ParserOptions::for_flavor(Flavor::Pandoc));
        let heading = tree
            .descendants()
            .find(|node| node.kind() == K::HEADING && node.text().to_string().contains("Followup"))
            .unwrap();
        assert_eq!(heading.parent().unwrap().kind(), owner, "{source:?}");
    }
}

#[test]
fn pandoc_tab_padded_footnote_reference_resolves_from_the_document() {
    let source = ">\t[^n]:\n>\t    [r]: /x\n\n[r]\n";
    let tree = check(source, &ParserOptions::for_flavor(Flavor::Pandoc));
    let definition = tree
        .descendants()
        .find(|node| node.kind() == K::REFERENCE_DEFINITION)
        .unwrap();
    assert_eq!(definition.parent().unwrap().kind(), K::FOOTNOTE_DEFINITION);
    let paragraph = tree.children().last().unwrap();
    assert!(paragraph.children().any(|node| node.kind() == K::LINK));
}

#[test]
fn pandoc_tab_list_code_and_rule_are_separate_blocks() {
    let source = "-\t  literal\n    ---\n";
    let tree = check(source, &ParserOptions::for_flavor(Flavor::Pandoc));
    let item = tree
        .descendants()
        .find(|node| node.kind() == K::LIST_ITEM)
        .unwrap();
    assert_eq!(
        item.children().map(|node| node.kind()).collect::<Vec<_>>(),
        [K::CODE_BLOCK, K::HORIZONTAL_RULE]
    );
}

#[test]
fn pandoc_blank_after_raw_tex_ends_list_continuation() {
    let source = "-\n  \\begin{verbatim}\n\nFollowup.\n";
    let tree = check(source, &ParserOptions::for_flavor(Flavor::Pandoc));
    let paragraph = tree.children().last().unwrap();
    assert_eq!(paragraph.kind(), K::PARAGRAPH);
    assert_eq!(paragraph.text(), "Followup.\n");
}

#[test]
fn pandoc_bare_pipe_after_inline_tex_stays_in_the_paragraph() {
    let source = "\\noindent\n|\n";
    let tree = check(source, &ParserOptions::for_flavor(Flavor::Pandoc));
    let paragraph = tree.children().next().unwrap();
    assert_eq!(paragraph.kind(), K::PARAGRAPH);
    assert_eq!(paragraph.text(), source);
}

#[test]
fn commonmark_quoted_tab_blank_keeps_one_list() {
    let source = ">\t- a\n>\t- b\n>\t\n>\t- c\n";
    let tree = check(source, &ParserOptions::for_flavor(Flavor::CommonMark));
    assert_eq!(
        tree.descendants()
            .filter(|node| node.kind() == K::LIST)
            .count(),
        1
    );
}

#[test]
fn vitepress_tab_before_a_continuation_fence_is_lossless() {
    let source = ">\t- Item\n>\t  ~~~\n>\t  payload\n>\t  ~~~\n";
    let tree = check(source, &ParserOptions::for_flavor(Flavor::VitePress));
    let code = tree
        .descendants()
        .find(|node| node.kind() == K::CODE_BLOCK)
        .unwrap();
    assert!(
        code.children()
            .any(|node| node.kind() == K::CODE_FENCE_CLOSE)
    );
}

#[test]
fn commonmark_reference_lookahead_stops_at_interrupting_quote_blocks() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    for (interrupt, kind) in [
        ("***", K::HORIZONTAL_RULE),
        ("<!-- note -->", K::HTML_BLOCK),
    ] {
        let source = format!("> [x]:\n> {interrupt}\n\n[x]\n");
        let tree = check(&source, &options);
        assert!(
            tree.descendants().any(|node| node.kind() == kind),
            "{source:?}"
        );
        assert!(
            !tree
                .descendants()
                .any(|node| node.kind() == K::REFERENCE_DEFINITION),
            "{source:?}"
        );
    }
}

#[test]
fn quoted_tab_continuations_respect_their_source_columns() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    let tree = check("- >\t---\n  >\t    code\n  >\ttext\n", &options);
    let code = tree
        .descendants()
        .find(|node| node.kind() == K::CODE_BLOCK)
        .unwrap();
    assert!(!code.text().to_string().contains("text"));
    let tree = check(
        "- > > Text.\n  > > \t~~~\n  > > code\n  > > ~~~\n",
        &options,
    );
    let code = tree
        .descendants()
        .find(|node| node.kind() == K::CODE_BLOCK)
        .unwrap();
    assert!(code.text().to_string().contains("code"));
    assert!(
        code.children()
            .any(|node| node.kind() == K::CODE_FENCE_CLOSE)
    );
    let tree = check("- >\t[x]: /u\n\n[x]\n", &options);
    assert!(
        tree.descendants()
            .any(|node| node.kind() == K::REFERENCE_DEFINITION)
    );
    assert!(
        tree.children()
            .last()
            .unwrap()
            .children()
            .any(|node| node.kind() == K::LINK)
    );
}

#[test]
fn list_markers_can_open_metadata_and_task_containers() {
    for (flavor, source, kind) in [
        (
            Flavor::Pandoc,
            "1. ---\n   title: Example\n   ---\n",
            K::YAML_METADATA,
        ),
        (
            Flavor::VitePress,
            "- [ ] ::: tip\n  Body\n  :::\n",
            K::VITEPRESS_CONTAINER,
        ),
    ] {
        let tree = check(source, &ParserOptions::for_flavor(flavor));
        let block = tree.descendants().find(|node| node.kind() == kind).unwrap();
        assert_eq!(block.parent().unwrap().kind(), K::LIST_ITEM);
    }
}

#[test]
fn pandoc_heading_verse_and_table_keep_their_container() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    for (source, kind, owner, text) in [
        (
            "> # First\n> > subtitle\n> ---\n",
            K::HEADING,
            K::BLOCK_QUOTE,
            "subtitle",
        ),
        (
            "> -\t<div>\n>   ## Heading\n\n",
            K::HEADING,
            K::HTML_BLOCK_DIV,
            "Heading",
        ),
        ("- ***\n| Verse\n", K::LINE_BLOCK, K::LIST_ITEM, "Verse"),
        (
            "- [ ] a | b\n  | --- | --- |\n  | c | d |\n",
            K::PIPE_TABLE,
            K::LIST_ITEM,
            "[ ] a",
        ),
    ] {
        let tree = check(source, &options);
        let block = tree
            .descendants()
            .find(|node| node.kind() == kind && node.text().to_string().contains(text))
            .unwrap();
        assert_eq!(block.parent().unwrap().kind(), owner, "{source:?}");
    }
}

#[test]
fn pandoc_quoted_div_closer_prefix_is_outside_the_paragraph() {
    let source = "> ::: tip\n> Body\n> :::\n";
    let tree = check(source, &ParserOptions::for_flavor(Flavor::Pandoc));
    let paragraph = tree
        .descendants()
        .find(|node| node.kind() == K::PARAGRAPH)
        .unwrap();
    assert_eq!(paragraph.text(), "Body\n");
    assert_eq!(paragraph.parent().unwrap().kind(), K::FENCED_DIV);
}

#[test]
fn yaml_on_a_footnote_marker_line_keeps_every_source_byte_once() {
    let source = "[^a]: ---\n    a: b\n    ---\n";
    for flavor in [Flavor::Pandoc, Flavor::Quarto] {
        let tree = check(source, &ParserOptions::for_flavor(flavor));
        let metadata = tree
            .descendants()
            .find(|node| node.kind() == K::YAML_METADATA)
            .unwrap();
        assert_eq!(metadata.parent().unwrap().kind(), K::FOOTNOTE_DEFINITION);
        assert!(metadata.text().to_string().starts_with("---\n"));
    }
}

#[test]
fn pandoc_lazy_blocks_stay_in_their_containers() {
    for (source, kind, owner) in [
        (
            "> > 1. First\n  ```python\n> > print(1)\n> > ```\n",
            K::CODE_BLOCK,
            K::BLOCK_QUOTE,
        ),
        (
            "Note[^n].\n\n>[^n]:\n| a\n",
            K::LINE_BLOCK,
            K::FOOTNOTE_DEFINITION,
        ),
        ("- +---+\n  | a |\n+---+\n", K::GRID_TABLE, K::LIST_ITEM),
        (
            "- > | A |\n  > | - |\n| a |\n",
            K::PIPE_TABLE,
            K::BLOCK_QUOTE,
        ),
        (
            "- > Term\n>\n  > : definition\n",
            K::DEFINITION_LIST,
            K::BLOCK_QUOTE,
        ),
    ] {
        let tree = check(source, &ParserOptions::for_flavor(Flavor::Pandoc));
        let block = tree.descendants().find(|node| node.kind() == kind).unwrap();
        assert_eq!(block.parent().unwrap().kind(), owner, "{source:?}");
        if kind == K::PIPE_TABLE || kind == K::GRID_TABLE {
            assert!(
                block.descendants().any(|node| node.kind() == K::TABLE_ROW),
                "{source:?}"
            );
        }
        if kind == K::CODE_BLOCK {
            assert_eq!(
                block
                    .ancestors()
                    .filter(|node| node.kind() == K::BLOCK_QUOTE)
                    .count(),
                2
            );
        }
    }
}

#[test]
fn gfm_empty_quoted_footnotes_stop_at_unindented_prose() {
    let source = "- - >[^n]:\n    >visible\n";
    let tree = check(source, &ParserOptions::for_flavor(Flavor::Gfm));
    let prose = tree
        .descendants()
        .find(|node| node.kind() == K::PARAGRAPH)
        .unwrap();
    assert_eq!(prose.parent().unwrap().kind(), K::BLOCK_QUOTE);
    assert_eq!(prose.text(), "visible\n");
}

#[test]
fn gfm_indented_dash_cells_form_a_pipe_separator() {
    let source = "A | B\n    - | -\n";
    let tree = check(source, &ParserOptions::for_flavor(Flavor::Gfm));
    let table = tree.children().next().unwrap();
    assert_eq!(table.kind(), K::PIPE_TABLE);
}

#[test]
fn commonmark_tab_after_list_prefix_can_indent_a_fence_closer() {
    let source = "1) ```sh\n   \t```\n   \t\n";
    let tree = check(source, &ParserOptions::for_flavor(Flavor::CommonMark));
    let code = tree
        .descendants()
        .find(|node| node.kind() == K::CODE_BLOCK)
        .unwrap();
    assert!(
        code.children()
            .any(|node| node.kind() == K::CODE_FENCE_CLOSE)
    );
    assert!(!code.children().any(|node| node.kind() == K::CODE_CONTENT));
}

#[test]
fn pandoc_div_after_bare_item_is_closed_inside_the_item() {
    let input = "-\n::: {.note}\n x\n :::\n";
    let tree = check(input, &ParserOptions::for_flavor(Flavor::Pandoc));
    let div = tree
        .descendants()
        .find(|node| node.kind() == K::FENCED_DIV)
        .unwrap();
    assert_eq!(div.parent().unwrap().kind(), K::LIST_ITEM);
    assert_eq!(div.last_child().unwrap().kind(), K::DIV_FENCE_CLOSE);
}

#[test]
fn pandoc_list_div_keeps_lazy_pipe_table_rows() {
    let input = "- ::: {.note}\n    A | B\n--|--\na | b\n  :::\n";
    let tree = check(input, &ParserOptions::for_flavor(Flavor::Pandoc));
    let table = tree
        .descendants()
        .find(|node| node.kind() == K::PIPE_TABLE)
        .unwrap();
    assert_eq!(table.parent().unwrap().kind(), K::FENCED_DIV);
    assert!(table.text().to_string().contains("a | b"));
}

#[test]
fn gfm_setext_heading_starts_after_closed_display_math() {
    let options = ParserOptions::for_flavor(Flavor::Gfm);
    for (input, owner) in [
        ("$$\nx $$\nTitle\n---\n", K::DOCUMENT),
        ("$$x$$\nTitle\n---\n", K::DOCUMENT),
        ("> $$\n> x $$\n> Title\n> ---\n", K::BLOCK_QUOTE),
        (
            "- > $$x = 2\n  > y = 3$$\n  > Title\n  > ---\n",
            K::BLOCK_QUOTE,
        ),
        ("- $$\n  x $$\n  Title\n  ---\n", K::LIST_ITEM),
    ] {
        let tree = check(input, &options);
        let container = tree
            .descendants()
            .find(|node| node.kind() == owner)
            .unwrap();
        let mut blocks = container.children();
        let math = blocks.next().unwrap();
        assert!(
            math.descendants()
                .any(|node| node.kind() == K::DISPLAY_MATH)
        );
        let title = blocks.next().unwrap();
        assert_eq!(title.kind(), K::HEADING);
        assert!(
            !title
                .descendants()
                .any(|node| node.kind() == K::DISPLAY_MATH)
        );
    }
}

#[test]
fn pandoc_quoted_tabbed_list_continuation_keeps_the_nested_sibling() {
    let tree = check(
        "> -\t- a\n>  \t- b\n",
        &ParserOptions::for_flavor(Flavor::Pandoc),
    );
    let inner = tree
        .descendants()
        .filter(|node| node.kind() == K::LIST)
        .nth(1)
        .unwrap();
    assert_eq!(
        inner
            .children()
            .filter(|node| node.kind() == K::LIST_ITEM)
            .count(),
        2
    );
}

#[test]
fn pandoc_quoted_nested_list_tex_excludes_the_continuation_prefix() {
    let input = "- > - \\newcommand{\\foo}{\n  >   Literal text\n  >   }\n";
    let tree = check(input, &ParserOptions::for_flavor(Flavor::Pandoc));
    let command = tree
        .descendants()
        .find(|node| node.kind() == K::LATEX_COMMAND)
        .unwrap();
    assert_eq!(
        panache_parser::syntax::text_without_line_prefixes(&command),
        "\\newcommand{\\foo}{\nLiteral text\n}"
    );
}

#[test]
fn pandoc_footnote_marker_newline_is_not_an_empty_paragraph() {
    let source = "- > [^a]:\n  >\n  >     Note.\n\nSee note.[^a]\n";
    let tree = check(source, &ParserOptions::for_flavor(Flavor::Pandoc));
    let note = tree
        .descendants()
        .find(|node| node.kind() == K::FOOTNOTE_DEFINITION)
        .unwrap();
    let mut paragraphs = note.children().filter(|child| child.kind() == K::PARAGRAPH);
    assert_eq!(
        paragraphs.next().unwrap().text().to_string().trim(),
        "Note."
    );
    assert!(paragraphs.next().is_none());
}

#[test]
fn pandoc_indented_footnote_tex_and_rule_are_distinct_blocks() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    for marker in ["***", "------"] {
        let input = format!("[^a]:\n\n    \\newcommand{{\\site}}{{Site}}\n\n    {marker}\n");
        let tree = check(&input, &options);
        let note = tree.first_child().unwrap();
        assert_eq!(note.kind(), K::FOOTNOTE_DEFINITION);
        assert!(note.children().any(|child| child.kind() == K::TEX_BLOCK));
        assert_eq!(note.last_child().unwrap().kind(), K::HORIZONTAL_RULE);
    }
}

#[test]
fn pandoc_lazy_footnote_tex_environment_stays_in_the_note() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    for indent in ["", "   "] {
        let tex = format!(
            "{indent}\\begin{{center}}\n{indent}% explanation\n{indent}Result\n{indent}\\end{{center}}\n"
        );
        let input = format!("[^a]: Note.\n{tex}\nOutside.\n");
        let tree = check(&input, &options);
        let note = tree.first_child().unwrap();
        assert_eq!(note.kind(), K::FOOTNOTE_DEFINITION);
        let environment = note.last_child().unwrap();
        assert_eq!(environment.kind(), K::TEX_BLOCK);
        assert_eq!(environment.text(), tex.as_str());
    }
}

#[test]
fn commonmark_fenced_payload_preserves_columns_in_alternating_containers() {
    use panache_parser::syntax::{AstNode, CodeBlock};

    let input = "> - > 1. ```text\n>   >   \tpayload\n>   >    ```\n> - sibling\n";
    let tree = check(input, &ParserOptions::for_flavor(Flavor::CommonMark));
    let code = tree.descendants().find_map(CodeBlock::cast).unwrap();
    assert_eq!(code.code_source(), "   payload\n");
    assert!(
        code.syntax()
            .children()
            .any(|node| node.kind() == K::CODE_FENCE_CLOSE)
    );
    let list = tree.first_child().unwrap().first_child().unwrap();
    assert_eq!(
        list.children()
            .filter(|node| node.kind() == K::LIST_ITEM)
            .count(),
        2
    );
}

#[test]
fn pandoc_fenced_code_keeps_lazy_list_indent_in_its_payload() {
    use panache_parser::syntax::{AstNode, CodeBlock};

    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    for (input, payload) in [
        ("-  ```text\n  payload\n  ```\n", "  payload\n"),
        ("- > -  ```text\n  >   payload\n  >   ```\n", "  payload\n"),
        (
            "> - > 1.  ```text\n>   >    payload\n>   >    ```\n",
            "   payload\n",
        ),
    ] {
        let tree = check(input, &options);
        let code = tree.descendants().find_map(CodeBlock::cast).unwrap();
        assert_eq!(code.code_source(), payload);
        assert!(
            code.syntax()
                .children()
                .any(|node| node.kind() == K::CODE_FENCE_CLOSE)
        );
    }

    for input in [
        "- > -  ```text\n  >   payload\n  >\n  >   ```\n",
        "- > -  ```text\n  >   payload\n  >   - sibling\n  >   ```\n",
    ] {
        let tree = check(input, &options);
        assert!(!tree.descendants().any(|node| node.kind() == K::CODE_BLOCK));
    }
}

#[test]
fn pandoc_fenced_definition_payload_keeps_the_rest_of_a_tab() {
    use panache_parser::syntax::{AstNode, CodeBlock};

    let input = "> Term\n> :   ```text\n>   \tpayload\n>     ```\n";
    let tree = check(input, &ParserOptions::for_flavor(Flavor::Pandoc));
    let code = tree.descendants().find_map(CodeBlock::cast).unwrap();
    assert_eq!(code.code_source(), "  payload\n");
}

#[test]
fn vitepress_unclosed_fence_stops_before_a_sibling_in_alternating_containers() {
    use panache_parser::syntax::{AstNode, CodeBlock};

    let input = "- > ::: info\n  > - ```text\n  >   payload\n  > - sibling\n  > :::\n";
    let tree = check(input, &ParserOptions::for_flavor(Flavor::VitePress));
    let code = tree.descendants().find_map(CodeBlock::cast).unwrap();
    assert_eq!(code.code_source(), "payload\n");
    let list = code.syntax().parent().unwrap().parent().unwrap();
    assert_eq!(
        list.children()
            .filter(|node| node.kind() == K::LIST_ITEM)
            .count(),
        2
    );
}

#[test]
fn quarto_hashpipe_options_use_each_lines_resolved_quote_prefix() {
    use panache_parser::syntax::{AstNode, CodeBlock};

    let input = "> ```{python}\n> #| echo: true\n > #| warning: false\n> run()\n> ```\n";
    let options = ParserOptions::for_flavor(Flavor::Quarto);
    let tree = check(input, &options);
    let code = tree.descendants().find_map(CodeBlock::cast).unwrap();
    assert!(code.has_chunk_option_key_with_nonempty_value("warning"));
    assert_eq!(code.code_source(), "run()\n");
    assert_eq!(
        code.fenced_content().unwrap(),
        "#| echo: true\n#| warning: false\nrun()\n"
    );

    let malformed = input.replace("false", "[bad");
    let (tree, errors) = Parser::new(&malformed, &options).parse_with_errors();
    assert_eq!(tree.text(), malformed.as_str());
    assert_eq!(errors.len(), 1, "{errors:?}");
    let start = usize::from(errors[0].range.start());
    assert!(start >= malformed.find("[bad").unwrap(), "{errors:?}");
}

#[test]
fn pandoc_list_fence_can_open_in_the_parent_frame() {
    use panache_parser::syntax::{AstNode, CodeBlock};

    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    for (source, parent) in [
        ("- Item\n```text\npayload\n```\n", K::DOCUMENT),
        (
            "Intro.\n\n> - Item\n> ```text\n> payload\n> ```\n",
            K::BLOCK_QUOTE,
        ),
    ] {
        let tree = check(source, &options);
        let code = tree.descendants().find_map(CodeBlock::cast).unwrap();
        assert_eq!(code.syntax().parent().unwrap().kind(), parent, "{source}");
        assert_eq!(code.code_source(), "payload\n", "{source}");
    }
}

#[test]
fn pandoc_tabbed_fences_keep_their_quote_depth() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    for (source, depth) in [
        ("- > - \n\t```text\n  ```\n", 1),
        ("> > \n>\t```text\n```\n", 2),
    ] {
        let tree = check(source, &options);
        let fence = tree
            .descendants()
            .find(|node| node.kind() == K::CODE_BLOCK)
            .unwrap_or_else(|| panic!("missing fence in {source:?}"));
        assert_eq!(fence.parent().unwrap().kind(), K::BLOCK_QUOTE, "{source:?}");
        assert_eq!(
            fence
                .ancestors()
                .filter(|node| node.kind() == K::BLOCK_QUOTE)
                .count(),
            depth,
            "{source:?}"
        );
    }
}

#[test]
fn pandoc_lazy_definition_fence_respects_container_boundaries() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    for (source, kind, count) in [
        (
            "Term\n: Body\n  Second\n```text\n- Sibling\n    ```\n",
            K::LIST,
            1,
        ),
        (
            "Term\n: Body\n  Second\n```text\n: Another definition\n    ```\n",
            K::DEFINITION,
            2,
        ),
        (
            ":::: block\nTerm\n:   Body\n    Second\n```text\n:::\n    ```\n",
            K::DIV_FENCE_CLOSE,
            1,
        ),
    ] {
        let tree = check(source, &options);
        assert_eq!(
            tree.descendants()
                .filter(|node| node.kind() == kind)
                .count(),
            count,
            "{source:?}"
        );
        assert!(
            !tree
                .descendants()
                .any(|node| node.kind() == K::CODE_FENCE_OPEN),
            "{source:?}"
        );
    }
}

#[test]
fn pandoc_short_tabbed_closer_puts_a_lazy_definition_fence_in_the_quote() {
    let source = "> Term\n> :   Body\n>     Second\n> ```text\n>\t```\n";
    let tree = check(source, &ParserOptions::for_flavor(Flavor::Pandoc));
    let fence = tree
        .descendants()
        .find(|node| node.kind() == K::CODE_BLOCK)
        .unwrap();
    assert_eq!(fence.parent().unwrap().kind(), K::BLOCK_QUOTE);
}

#[test]
fn pandoc_fenced_footnote_code_preserves_short_lazy_indent() {
    use panache_parser::syntax::{AstNode, CodeBlock};

    let input = "[^a]: Note.\n```text\nfirst value\n  second value\n    third value\n```\n";
    let tree = check(input, &ParserOptions::for_flavor(Flavor::Pandoc));
    let note = tree.first_child().unwrap();
    assert_eq!(note.kind(), K::FOOTNOTE_DEFINITION);
    let code = note.last_child().and_then(CodeBlock::cast).unwrap();
    assert_eq!(
        code.code_source(),
        "first value\n  second value\nthird value\n"
    );
}

#[test]
fn pandoc_lazy_footnote_fence_stops_before_the_next_note() {
    let source = "[^a]: Note.\n```text\nfirst value\n[^b]: Another note.\n```\n";
    let tree = check(source, &ParserOptions::for_flavor(Flavor::Pandoc));
    assert_eq!(
        tree.children()
            .filter(|child| child.kind() == K::FOOTNOTE_DEFINITION)
            .count(),
        2,
    );
    assert!(!tree.descendants().any(|node| node.kind() == K::CODE_BLOCK));
}

#[test]
fn pandoc_footnote_inside_div_keeps_lazy_colon_prose() {
    let source = "::: {.note}\n[^a]: Text.\nTerm\n: Definition.\n:::\n";
    let tree = check(source, &ParserOptions::for_flavor(Flavor::Pandoc));
    let note = tree
        .descendants()
        .find(|node| node.kind() == K::FOOTNOTE_DEFINITION)
        .unwrap();
    assert_eq!(
        note.last_child().unwrap().text(),
        "Text.\nTerm\n: Definition.\n"
    );
    assert_eq!(note.next_sibling().unwrap().kind(), K::DIV_FENCE_CLOSE);
}

#[test]
fn pandoc_nested_quote_lazy_fence() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    let tree = check("> > Intro\n  ```text\n  result\n  ```\n", &options);
    let quote = tree.first_child().unwrap();
    assert_eq!(
        quote.children().map(|node| node.kind()).collect::<Vec<_>>(),
        [K::BLOCK_QUOTE, K::CODE_BLOCK]
    );
}

#[test]
fn pandoc_lazy_fence_uses_the_closers_quote_depth() {
    use panache_parser::syntax::{AstNode, CodeBlock};

    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    for (closer, depth, payload) in [
        ("  ```", 1, ">   result\n"),
        ("> \t```", 1, ">   result\n"),
        ("> > ```", 2, "  result\n"),
        ("> > \t```", 3, "result\n"),
        ("> > > ```", 3, "result\n"),
        ("> > >\t```", 3, "result\n"),
    ] {
        let input = format!("> > > Intro\n  ```text\n> >   result\n{closer}\n");
        let tree = check(&input, &options);
        let code = tree.descendants().find_map(CodeBlock::cast).unwrap();
        assert_eq!(
            code.syntax()
                .ancestors()
                .filter(|node| node.kind() == K::BLOCK_QUOTE)
                .count(),
            depth,
            "{input}"
        );
        assert_eq!(code.code_source(), payload, "{input}");
    }
}

#[test]
fn pandoc_marked_blank_ends_the_inner_quote_before_a_fence_closer() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    let tree = check("> > Intro\n  ```text\n  result\n>\n> > ```\n", &options);
    assert!(!tree.descendants().any(|node| node.kind() == K::CODE_BLOCK));
}

#[test]
fn pandoc_reparse_updates_the_fences_quote_owner() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    let input = format!(
        "{}> > Intro\n  ```text\n  result\n  ```\n\n{}",
        "Paragraph before.\n\n".repeat(32),
        "Paragraph after.\n\n".repeat(32)
    );
    let (tree, errors) = Parser::new(&input, &options).parse_with_errors();
    let offset = input.rfind("  ```").unwrap();
    let edit = Edit {
        range: offset..offset + 2,
        insert: "> > ".into(),
    };
    let edited = edit.apply(&input);
    let result = reparse(&tree.green().to_owned(), &errors, &edit, &edited, &options)
        .expect("the surrounding paragraphs allow incremental reuse");
    let (fresh, fresh_errors) = Parser::new(&edited, &options).parse_with_errors();
    assert_eq!(result.green, fresh.green().to_owned());
    assert_eq!(result.errors, fresh_errors);
}

#[test]
fn pandoc_list_marker_after_pending_math() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    let tree = check("- $$\n2. next\n", &options);
    assert_eq!(
        tree.children()
            .filter(|node| node.kind() == K::LIST)
            .count(),
        2
    );
}

#[test]
fn pandoc_quoted_lazy_list_type_change() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    let tree = check("> 1. Item\n      - b\n", &options);
    let quote = tree.first_child().unwrap();
    assert_eq!(
        quote.children().map(|node| node.kind()).collect::<Vec<_>>(),
        [K::LIST, K::LIST]
    );
}

#[test]
fn pandoc_quote_rule_after_lazy_html() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    let tree = check("- \n> a\n<div>one</div>\n> ---\n", &options);
    let quote = tree
        .descendants()
        .find(|node| node.kind() == K::BLOCK_QUOTE)
        .unwrap();
    assert_eq!(quote.last_child().unwrap().kind(), K::HORIZONTAL_RULE);
}

#[test]
fn pandoc_rule_after_bare_item() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    let tree = check("-\n***\n", &options);
    let rule = tree
        .descendants()
        .find(|node| node.kind() == K::HORIZONTAL_RULE)
        .unwrap();
    assert_eq!(rule.parent().unwrap().kind(), K::LIST_ITEM);
}

#[test]
fn pandoc_lazy_quote_in_nested_list_div() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    let tree = check("- - item\n\n    ::: note\n> quote\n", &options);
    let quote = tree
        .descendants()
        .find(|node| node.kind() == K::BLOCK_QUOTE)
        .unwrap();
    assert_eq!(quote.parent().unwrap().kind(), K::FENCED_DIV);
}

#[test]
fn pandoc_lazy_list_setext_equals() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    let tree = check("- Item\n==\n", &options);
    let item = tree
        .descendants()
        .find(|node| node.kind() == K::LIST_ITEM)
        .unwrap();
    assert_eq!(item.first_child().unwrap().kind(), K::HEADING);
}

#[test]
fn commonmark_tabbed_list_reference_after_heading() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    let tree = check("- # Heading\n\t[r]: /url\n\n[r]\n", &options);
    let definition = tree
        .descendants()
        .find(|node| node.kind() == K::REFERENCE_DEFINITION)
        .unwrap();
    assert_eq!(definition.parent().unwrap().kind(), K::LIST_ITEM);
}

#[test]
fn pandoc_comment_trailing_prose_before_fence_with_blank() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    let input = "<!-- Note --> description\n```python\na\n\nb\n```\n";
    let tree = check(input, &options);
    let fence = tree
        .children()
        .find(|node| node.kind() == K::CODE_BLOCK)
        .unwrap_or_else(|| panic!("{tree:#?}"));
    assert_eq!(fence.text(), "```python\na\n\nb\n```\n");
}

#[test]
fn commonmark_list_reference_keeps_space_tab_order() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    let tree = check("- first\n\n  \t[r]: /url\n\n[r]\n", &options);
    assert!(tree.descendants().any(|node| node.kind() == K::LINK));
}

#[test]
fn pandoc_outdented_bare_bullet_starts_sibling_list() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    let tree = check("1. one\n2. two\n-\n\n    code\n", &options);
    let lists: Vec<_> = tree
        .children()
        .filter(|node| node.kind() == K::LIST)
        .collect();
    assert_eq!(lists.len(), 2, "{tree:#?}");
    assert_eq!(lists[1].text(), "-\n\n    code\n");
}

#[test]
fn pandoc_outdented_list_follows_definition_list() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    let tree = check("Term\n\n:   definition\n- first\n- second\n", &options);
    let list = tree.last_child().unwrap();
    assert_eq!(list.kind(), K::LIST, "{tree:#?}");
    assert_eq!(list.text(), "- first\n- second\n");
}

#[test]
fn pandoc_rule_after_footnote_definition_list_is_not_a_table() {
    let options = ParserOptions::for_flavor(Flavor::Pandoc);
    for rule in ["***", "---"] {
        let input = format!("> [^f]: a\n>\n>     :   definition\n>\n>     {rule}\n");
        let tree = check(&input, &options);
        let note = tree
            .descendants()
            .find(|node| node.kind() == K::FOOTNOTE_DEFINITION)
            .unwrap();
        assert!(
            note.children()
                .any(|node| node.kind() == K::DEFINITION_LIST),
            "{tree:#?}"
        );
        assert!(
            note.children()
                .any(|node| node.kind() == K::HORIZONTAL_RULE),
            "{tree:#?}"
        );
    }
}

#[test]
fn commonmark_setext_dashes_after_list_reference_are_literal() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    for (line, kind) in [("---", K::PLAIN), ("***", K::HORIZONTAL_RULE)] {
        let tree = check(&format!("> -    [r]: /url\n>       {line}\n"), &options);
        let item = tree
            .descendants()
            .find(|node| node.kind() == K::LIST_ITEM)
            .unwrap();
        assert_eq!(item.last_child().unwrap().kind(), kind, "{tree:#?}");
    }
}

#[test]
fn commonmark_setext_dashes_after_root_reference_are_literal() {
    let options = ParserOptions::for_flavor(Flavor::CommonMark);
    for (separator, line, kind) in [
        ("", "---", K::PARAGRAPH),
        ("", "  ----", K::PARAGRAPH),
        ("", "- - -", K::HORIZONTAL_RULE),
        ("\n", "---", K::HORIZONTAL_RULE),
    ] {
        let tree = check(&format!("[r]: /url\n{separator}{line}\n"), &options);
        assert_eq!(tree.last_child().unwrap().kind(), kind, "{tree:#?}");
    }
}
