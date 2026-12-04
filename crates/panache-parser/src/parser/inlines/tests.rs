#[cfg(test)]
mod emphasis_tests {
    use crate::syntax::SyntaxKind;

    fn parse_inline(input: &str) -> crate::syntax::SyntaxNode {
        crate::parser::parse(input, None)
    }

    fn find_emphasis(node: &crate::syntax::SyntaxNode) -> Vec<String> {
        let mut emphasis = Vec::new();
        for child in node.descendants() {
            if child.kind() == SyntaxKind::EMPHASIS {
                emphasis.push(child.to_string());
            }
        }
        emphasis
    }

    fn find_strong(node: &crate::syntax::SyntaxNode) -> Vec<String> {
        let mut strong = Vec::new();
        for child in node.descendants() {
            if child.kind() == SyntaxKind::STRONG {
                strong.push(child.to_string());
            }
        }
        strong
    }

    fn find_mark(node: &crate::syntax::SyntaxNode) -> Vec<String> {
        let mut marked = Vec::new();
        for child in node.descendants() {
            if child.kind() == SyntaxKind::MARK {
                marked.push(child.to_string());
            }
        }
        marked
    }

    #[test]
    fn test_simple_emphasis() {
        let input = "This is *italic* text.";
        let inline_tree = parse_inline(input);

        let emphasis = find_emphasis(&inline_tree);
        assert_eq!(emphasis.len(), 1);
        assert_eq!(emphasis[0], "*italic*");
    }

    #[test]
    fn test_simple_strong() {
        let input = "This is **bold** text.";
        let inline_tree = parse_inline(input);

        let strong = find_strong(&inline_tree);
        assert_eq!(strong.len(), 1);
        assert_eq!(strong[0], "**bold**");
    }

    #[test]
    fn test_multiple_emphasis() {
        let input = "Both *foo* and *bar* are italic.";
        let inline_tree = parse_inline(input);

        let emphasis = find_emphasis(&inline_tree);
        assert_eq!(emphasis.len(), 2);
        assert_eq!(emphasis[0], "*foo*");
        assert_eq!(emphasis[1], "*bar*");
    }

    #[test]
    fn test_mixed_emphasis_and_strong() {
        let input = "Mix *italic* and **bold** together.";
        let inline_tree = parse_inline(input);

        let emphasis = find_emphasis(&inline_tree);
        let strong = find_strong(&inline_tree);

        assert_eq!(emphasis.len(), 1);
        assert_eq!(emphasis[0], "*italic*");
        assert_eq!(strong.len(), 1);
        assert_eq!(strong[0], "**bold**");
    }

    #[test]
    fn test_triple_emphasis() {
        let input = "This is ***both*** text.";
        let inline_tree = parse_inline(input);

        let strong = find_strong(&inline_tree);
        let emphasis = find_emphasis(&inline_tree);

        assert_eq!(strong.len(), 1);
        assert_eq!(emphasis.len(), 1);
    }

    #[test]
    fn test_underscore_emphasis() {
        let input = "This is _italic_ text.";
        let inline_tree = parse_inline(input);

        let emphasis = find_emphasis(&inline_tree);
        assert_eq!(emphasis.len(), 1);
        assert_eq!(emphasis[0], "_italic_");
    }

    #[test]
    fn test_intraword_underscore_no_emphasis() {
        let input = "This is feas_ible text.";
        let inline_tree = parse_inline(input);

        let emphasis = find_emphasis(&inline_tree);
        assert_eq!(
            emphasis.len(),
            0,
            "Underscores within words should not create emphasis"
        );
    }

    #[test]
    fn test_emphasis_with_spaces() {
        let input = "This is * not * italic.";
        let inline_tree = parse_inline(input);

        let emphasis = find_emphasis(&inline_tree);
        assert_eq!(emphasis.len(), 0);
    }

    #[test]
    fn test_no_emphasis() {
        let input = "Plain text with no emphasis.";
        let inline_tree = parse_inline(input);

        let emphasis = find_emphasis(&inline_tree);
        assert_eq!(emphasis.len(), 0);
    }

    #[test]
    fn test_mark_with_extension_enabled() {
        let mut config = crate::options::ParserOptions::default();
        config.extensions.mark = true;
        let inline_tree = crate::parser::parse("This is ==marked== text.", Some(config));
        let marked = find_mark(&inline_tree);
        assert_eq!(marked, vec!["==marked=="]);
    }
}

#[cfg(test)]
mod citation_tests {
    use crate::options::ParserOptions;
    use crate::syntax::SyntaxKind;

    fn parse_inline(input: &str) -> crate::syntax::SyntaxNode {
        crate::parser::parse(input, None)
    }

    fn parse_inline_with_bookdown(input: &str) -> crate::syntax::SyntaxNode {
        let mut config = ParserOptions::default();
        config.extensions.bookdown_references = true;
        crate::parser::parse(input, Some(config))
    }

    fn find_keys(node: &crate::syntax::SyntaxNode, kind: SyntaxKind) -> Vec<String> {
        let mut keys = Vec::new();
        for element in node.descendants_with_tokens() {
            if let Some(token) = element.into_token()
                && token.kind() == kind
            {
                keys.push(token.text().to_string());
            }
        }
        keys
    }

    #[test]
    fn test_bracketed_citation_keys() {
        let input = "Text [@doe99; @smith2000].";
        let inline_tree = parse_inline(input);

        let keys = find_keys(&inline_tree, SyntaxKind::CITATION_KEY);
        assert_eq!(keys, vec!["doe99", "smith2000"]);
    }

    #[test]
    fn test_bare_citation_key() {
        let input = "See @doe99 for details.";
        let inline_tree = parse_inline(input);

        let keys = find_keys(&inline_tree, SyntaxKind::CITATION_KEY);
        assert_eq!(keys, vec!["doe99"]);
    }

    #[test]
    fn bookdown_ref_with_prefix() {
        let input = "See \\@ref(fig:plot).";
        let inline_tree = parse_inline_with_bookdown(input);

        let keys = find_keys(&inline_tree, SyntaxKind::CROSSREF_KEY);
        assert_eq!(keys, vec!["fig:plot"]);
    }

    #[test]
    fn bookdown_ref_section_without_prefix() {
        let input = "See \\@ref(introduction).";
        let inline_tree = parse_inline_with_bookdown(input);

        let keys = find_keys(&inline_tree, SyntaxKind::CROSSREF_KEY);
        assert_eq!(keys, vec!["introduction"]);
    }

    #[test]
    fn bookdown_ref_rejects_unknown_prefix() {
        let input = "See \\@ref(bad:label).";
        let inline_tree = parse_inline_with_bookdown(input);

        let keys = find_keys(&inline_tree, SyntaxKind::CROSSREF_KEY);
        assert!(keys.is_empty());
    }
}

#[cfg(test)]
mod code_tests {

    use crate::syntax::SyntaxKind;

    fn parse_inline(input: &str) -> crate::syntax::SyntaxNode {
        crate::parser::parse(input, None)
    }

    fn find_code_spans(node: &crate::syntax::SyntaxNode) -> Vec<String> {
        let mut code_spans = Vec::new();
        for child in node.descendants() {
            if child.kind() == SyntaxKind::INLINE_CODE {
                code_spans.push(child.to_string());
            }
        }
        code_spans
    }

    #[test]
    fn test_simple_code_span() {
        let input = "This has `code` in it.";
        let inline_tree = parse_inline(input);

        let code_spans = find_code_spans(&inline_tree);
        assert_eq!(code_spans.len(), 1);
        assert_eq!(code_spans[0], "`code`");
    }

    #[test]
    fn test_multiple_code_spans() {
        let input = "Both `foo` and `bar` are code.";
        let inline_tree = parse_inline(input);

        let code_spans = find_code_spans(&inline_tree);
        assert_eq!(code_spans.len(), 2);
        assert_eq!(code_spans[0], "`foo`");
        assert_eq!(code_spans[1], "`bar`");
    }

    #[test]
    fn test_code_span_with_backticks() {
        let input = "Use `` `backtick` `` for literal backticks.";
        let inline_tree = parse_inline(input);

        let code_spans = find_code_spans(&inline_tree);
        assert_eq!(code_spans.len(), 1);
        assert_eq!(code_spans[0], "`` `backtick` ``");
    }

    #[test]
    fn test_no_code_spans() {
        let input = "Plain text with no code.";
        let inline_tree = parse_inline(input);

        let code_spans = find_code_spans(&inline_tree);
        assert_eq!(code_spans.len(), 0);
    }
}

#[cfg(test)]
mod math_tests {

    use crate::syntax::SyntaxKind;

    fn parse_inline(input: &str) -> crate::syntax::SyntaxNode {
        crate::parser::parse(input, None)
    }

    fn find_inline_math(node: &crate::syntax::SyntaxNode) -> Vec<String> {
        let mut math = Vec::new();
        for child in node.descendants() {
            if child.kind() == SyntaxKind::INLINE_MATH {
                math.push(child.to_string());
            }
        }
        math
    }

    fn find_display_math(node: &crate::syntax::SyntaxNode) -> Vec<String> {
        let mut math = Vec::new();
        for child in node.descendants() {
            if child.kind() == SyntaxKind::DISPLAY_MATH {
                math.push(child.to_string());
            }
        }
        math
    }

    #[test]
    fn test_simple_inline_math() {
        let input = "This has $x = y$ in it.";
        let inline_tree = parse_inline(input);

        let math = find_inline_math(&inline_tree);
        assert_eq!(math.len(), 1);
        assert_eq!(math[0], "$x = y$");
    }

    #[test]
    fn test_multiple_inline_math() {
        let input = "Both $a$ and $b$ are variables.";
        let inline_tree = parse_inline(input);

        let math = find_inline_math(&inline_tree);
        assert_eq!(math.len(), 2);
        assert_eq!(math[0], "$a$");
        assert_eq!(math[1], "$b$");
    }

    #[test]
    fn test_inline_math_complex() {
        let input = r"The formula $\frac{1}{2}$ is simple.";
        let inline_tree = parse_inline(input);

        let math = find_inline_math(&inline_tree);
        assert_eq!(math.len(), 1);
        assert_eq!(math[0], r"$\frac{1}{2}$");
    }

    #[test]
    fn test_no_inline_math() {
        let input = "Plain text with no math.";
        let inline_tree = parse_inline(input);

        let math = find_inline_math(&inline_tree);
        assert_eq!(math.len(), 0);
    }

    #[test]
    fn test_mixed_code_and_math() {
        let input = "Code `x` and math $y$ together.";
        let inline_tree = parse_inline(input);

        let math = find_inline_math(&inline_tree);
        assert_eq!(math.len(), 1);
        assert_eq!(math[0], "$y$");
    }

    #[test]
    fn test_math_environment_is_raw_tex_inline() {
        let input = "\\begin{equation}\n  x = y\n\\end{equation}\n";
        let inline_tree = parse_inline(input);

        let raw_tex = inline_tree
            .descendants()
            .find(|node| node.kind() == SyntaxKind::LATEX_COMMAND)
            .expect("raw TeX inline");
        assert_eq!(raw_tex.text().to_string(), input.trim_end());
        assert_eq!(inline_tree.text().to_string(), input);
        assert!(find_display_math(&inline_tree).is_empty());
    }

    #[test]
    fn test_math_environment_with_indented_end_marker_stays_single_raw_tex_inline() {
        let input = "\\begin{align*}\n    x = y\n  \n  \\end{align*}\n";
        let inline_tree = parse_inline(input);

        let raw_tex = inline_tree
            .descendants()
            .find(|node| node.kind() == SyntaxKind::LATEX_COMMAND)
            .expect("raw TeX inline");
        assert_eq!(raw_tex.text().to_string(), input.trim_end());
        assert_eq!(inline_tree.text().to_string(), input);
        assert!(find_display_math(&inline_tree).is_empty());
    }
}

#[cfg(test)]
mod escape_tests {

    use crate::syntax::SyntaxKind;

    fn parse_inline(input: &str) -> crate::syntax::SyntaxNode {
        crate::parser::parse(input, None)
    }

    fn count_nodes_of_kind(node: &crate::syntax::SyntaxNode, kind: SyntaxKind) -> usize {
        node.descendants_with_tokens()
            .filter(|n| n.kind() == kind)
            .count()
    }

    #[test]
    fn test_escaped_asterisk() {
        let input = r"This is \*not emphasis\*.";
        let tree = parse_inline(input);

        let escaped = count_nodes_of_kind(&tree, SyntaxKind::ESCAPED_CHAR);
        assert_eq!(escaped, 2, "Should have two escaped asterisks");
    }

    #[test]
    fn test_escaped_backtick() {
        let input = r"This is \`not code\`.";
        let tree = parse_inline(input);

        let escaped = count_nodes_of_kind(&tree, SyntaxKind::ESCAPED_CHAR);
        let code_spans = count_nodes_of_kind(&tree, SyntaxKind::INLINE_CODE);

        assert_eq!(escaped, 2, "Should have two escaped backticks");
        assert_eq!(code_spans, 0, "Should not create code span");
    }

    #[test]
    fn test_escaped_dollar() {
        let input = r"Price is \$5.";
        let tree = parse_inline(input);

        let escaped = count_nodes_of_kind(&tree, SyntaxKind::ESCAPED_CHAR);
        let math = count_nodes_of_kind(&tree, SyntaxKind::INLINE_MATH);

        assert_eq!(escaped, 1, "Should have one escaped dollar");
        assert_eq!(math, 0, "Should not create math");
    }

    #[test]
    fn test_nonbreaking_space() {
        let input = r"word1\ word2";
        let tree = parse_inline(input);

        let nbsp = count_nodes_of_kind(&tree, SyntaxKind::NONBREAKING_SPACE);
        assert_eq!(nbsp, 1, "Should have one nonbreaking space");
    }

    #[test]
    fn test_hard_line_break() {
        let input = "line1\\\nline2";
        let tree = parse_inline(input);

        let hard_break = count_nodes_of_kind(&tree, SyntaxKind::HARD_LINE_BREAK);
        assert_eq!(hard_break, 1, "Should have one hard line break");
    }

    #[test]
    fn test_hard_line_break_disabled() {
        let input = "line1\\\nline2";
        let mut config = crate::ParserOptions::default();
        config.extensions.escaped_line_breaks = false;

        let tree = crate::parser::parse(input, Some(config));

        let hard_break = count_nodes_of_kind(&tree, SyntaxKind::HARD_LINE_BREAK);
        assert_eq!(
            hard_break, 0,
            "Should not have hard line break when extension disabled"
        );
    }

    #[test]
    fn test_escape_prevents_code_span() {
        let input = r"\`not code\`";
        let tree = parse_inline(input);

        let code_spans = count_nodes_of_kind(&tree, SyntaxKind::INLINE_CODE);
        assert_eq!(code_spans, 0, "Escaped backticks should prevent code span");
    }

    #[test]
    fn test_escape_prevents_math() {
        let input = r"\$not math\$";
        let tree = parse_inline(input);

        let math = count_nodes_of_kind(&tree, SyntaxKind::INLINE_MATH);
        assert_eq!(math, 0, "Escaped dollars should prevent math");
    }

    #[test]
    fn test_escape_inside_code_span_not_processed() {
        let input = r"`\*code\*`";
        let tree = parse_inline(input);

        let code_spans = count_nodes_of_kind(&tree, SyntaxKind::INLINE_CODE);
        assert_eq!(code_spans, 1, "Should create code span");

        let output = tree.to_string();
        assert!(
            output.contains(r"`\*code\*`"),
            "Escapes should not be processed in code"
        );
    }

    #[test]
    fn test_multiple_escapes() {
        let input = r"Escape \* and \$ and \[";
        let tree = parse_inline(input);

        let escaped = count_nodes_of_kind(&tree, SyntaxKind::ESCAPED_CHAR);
        assert_eq!(escaped, 3, "Should have three escaped characters");
    }

    #[test]
    fn test_backslash_not_before_escapable() {
        let input = r"\a normal text";
        let tree = parse_inline(input);

        let escaped = count_nodes_of_kind(&tree, SyntaxKind::ESCAPED_CHAR);
        assert_eq!(escaped, 0, "Should not escape letter 'a'");

        let output = tree.to_string();
        assert!(
            output.contains(r"\a"),
            "Backslash before letter should remain"
        );
    }
}

#[cfg(test)]
mod footnote_tests {

    use crate::syntax::SyntaxKind;

    fn parse_inline(input: &str) -> crate::syntax::SyntaxNode {
        crate::parser::parse(input, None)
    }

    fn find_footnotes(node: &crate::syntax::SyntaxNode) -> Vec<String> {
        let mut footnotes = Vec::new();
        for child in node.descendants() {
            if child.kind() == SyntaxKind::INLINE_FOOTNOTE {
                footnotes.push(child.to_string());
            }
        }
        footnotes
    }

    #[test]
    fn test_simple_inline_footnote() {
        let input = "Here is some text^[This is a footnote] with more text.";
        let tree = parse_inline(input);

        let footnotes = find_footnotes(&tree);
        assert_eq!(footnotes.len(), 1);
        assert_eq!(footnotes[0], "^[This is a footnote]");
    }

    #[test]
    fn test_multiple_inline_footnotes() {
        let input = "First^[footnote 1] and second^[footnote 2] notes.";
        let tree = parse_inline(input);

        let footnotes = find_footnotes(&tree);
        assert_eq!(footnotes.len(), 2);
        assert_eq!(footnotes[0], "^[footnote 1]");
        assert_eq!(footnotes[1], "^[footnote 2]");
    }

    #[test]
    fn test_footnote_with_inline_elements() {
        let input = "Text^[Note with *emphasis* and `code`] end.";
        let tree = parse_inline(input);

        let footnotes = find_footnotes(&tree);
        assert_eq!(footnotes.len(), 1);
        assert!(footnotes[0].contains("*emphasis*"));
        assert!(footnotes[0].contains("`code`"));
    }

    #[test]
    fn test_footnote_empty() {
        let input = "Text with empty^[] footnote.";
        let tree = parse_inline(input);

        let footnotes = find_footnotes(&tree);
        assert_eq!(footnotes.len(), 1);
        assert_eq!(footnotes[0], "^[]");
    }

    #[test]
    fn test_no_footnote_without_bracket() {
        let input = "Text with ^ caret but no bracket.";
        let tree = parse_inline(input);

        let footnotes = find_footnotes(&tree);
        assert_eq!(footnotes.len(), 0);
    }

    #[test]
    fn test_footnote_with_link() {
        let input = "Text^[See [link](http://example.com) for more] end.";
        let tree = parse_inline(input);

        let footnotes = find_footnotes(&tree);
        assert_eq!(footnotes.len(), 1);
        assert!(footnotes[0].contains("[link](http://example.com)"));
    }

    /// Pandoc silently treats `[^id]` inside a reference-style footnote
    /// definition body as literal text (no `Note` is emitted, the would-be
    /// reference is just a `Str`). Match that — the inner `[^b]` must NOT
    /// produce a `FOOTNOTE_REFERENCE` CST node.
    #[test]
    fn footnote_ref_inside_footnote_definition_body_is_text() {
        let input = "Outer[^a].\n\n[^a]: Body with [^b] ref.\n\n[^b]: B.\n";
        let tree = parse_inline(input);

        let footnote_defs: Vec<_> = tree
            .descendants()
            .filter(|n| n.kind() == SyntaxKind::FOOTNOTE_DEFINITION)
            .collect();
        assert_eq!(footnote_defs.len(), 2, "expected two footnote definitions");

        let inner_refs_in_a_body: Vec<_> = footnote_defs[0]
            .descendants()
            .filter(|n| n.kind() == SyntaxKind::FOOTNOTE_REFERENCE)
            .collect();
        assert!(
            inner_refs_in_a_body.is_empty(),
            "expected zero FOOTNOTE_REFERENCE inside [^a] def body, got {}",
            inner_refs_in_a_body.len()
        );

        let outer_refs: Vec<_> = tree
            .descendants()
            .filter(|n| n.kind() == SyntaxKind::FOOTNOTE_REFERENCE)
            .collect();
        assert_eq!(
            outer_refs.len(),
            1,
            "expected exactly one FOOTNOTE_REFERENCE outside any def body"
        );
    }

    /// Suppression cascades transitively through inline wrappers nested
    /// inside the def body — strong, emphasis, strikeout, links — none
    /// should resolve `[^b]` inside them. Pandoc-native verified.
    #[test]
    fn footnote_ref_suppression_cascades_through_inline_wrappers() {
        let input = "Outer[^a].\n\n[^a]: Body with **bold [^b]** and ~~strike [^b]~~ and [link [^b]](u).\n\n[^b]: B.\n";
        let tree = parse_inline(input);

        let all_refs: Vec<_> = tree
            .descendants()
            .filter(|n| n.kind() == SyntaxKind::FOOTNOTE_REFERENCE)
            .collect();
        assert_eq!(
            all_refs.len(),
            1,
            "expected exactly one FOOTNOTE_REFERENCE in the whole doc; got {}",
            all_refs.len()
        );
    }

    /// Counter-regression: at the top level (NOT inside a footnote-def body),
    /// `[^id]` inside an `^[...]` inline footnote DOES resolve to a real
    /// FOOTNOTE_REFERENCE — pandoc allows it.
    #[test]
    fn footnote_ref_inside_inline_footnote_at_top_level_still_resolves() {
        let input = "Outer^[inline with [^b] ref].\n\n[^b]: B.\n";
        let tree = parse_inline(input);

        let inline_fn: Vec<_> = tree
            .descendants()
            .filter(|n| n.kind() == SyntaxKind::INLINE_FOOTNOTE)
            .collect();
        assert_eq!(inline_fn.len(), 1, "expected one INLINE_FOOTNOTE");

        let refs_in_inline_fn: Vec<_> = inline_fn[0]
            .descendants()
            .filter(|n| n.kind() == SyntaxKind::FOOTNOTE_REFERENCE)
            .collect();
        assert_eq!(
            refs_in_inline_fn.len(),
            1,
            "expected `[^b]` inside top-level `^[...]` to still emit FOOTNOTE_REFERENCE"
        );
    }
}

#[cfg(test)]
mod bracketed_span_tests {

    use crate::syntax::SyntaxKind;

    fn parse_inline(input: &str) -> crate::syntax::SyntaxNode {
        crate::parser::parse(input, None)
    }

    fn assert_has_kind(tree: &crate::syntax::SyntaxNode, kind: SyntaxKind) {
        assert!(
            tree.descendants().any(|n| n.kind() == kind),
            "Expected to find {:?} in tree",
            kind
        );
    }

    fn assert_has_text(tree: &crate::syntax::SyntaxNode, kind: SyntaxKind, expected: &str) {
        let node = tree
            .descendants()
            .find(|n| n.kind() == kind)
            .unwrap_or_else(|| panic!("Expected to find {:?}", kind));
        assert_eq!(node.text().to_string(), expected);
    }

    #[test]
    fn simple_span() {
        let tree = parse_inline("[text]{.class}");
        assert_has_kind(&tree, SyntaxKind::BRACKETED_SPAN);
        assert_has_text(&tree, SyntaxKind::SPAN_CONTENT, "text");
    }

    #[test]
    fn span_with_emphasis() {
        let tree = parse_inline("[**bold** text]{.highlight}");
        assert_has_kind(&tree, SyntaxKind::BRACKETED_SPAN);
        assert_has_kind(&tree, SyntaxKind::STRONG);
    }

    #[test]
    fn span_with_code() {
        let tree = parse_inline("[`code` text]{.mono}");
        assert_has_kind(&tree, SyntaxKind::BRACKETED_SPAN);
        assert_has_kind(&tree, SyntaxKind::INLINE_CODE);
    }

    #[test]
    fn span_in_paragraph() {
        let tree = parse_inline("Before [span]{.class} after");
        assert_has_kind(&tree, SyntaxKind::BRACKETED_SPAN);
        let text = tree.text().to_string();
        assert!(text.contains("Before"));
        assert!(text.contains("after"));
    }

    #[test]
    fn multiple_spans() {
        let tree = parse_inline("[first]{.a} and [second]{.b}");
        let spans: Vec<_> = tree
            .descendants()
            .filter(|n| n.kind() == SyntaxKind::BRACKETED_SPAN)
            .collect();
        assert_eq!(spans.len(), 2);
    }

    #[test]
    fn nested_brackets_in_span() {
        let tree = parse_inline("[[nested]]{.class}");
        assert_has_kind(&tree, SyntaxKind::BRACKETED_SPAN);
        assert_has_text(&tree, SyntaxKind::SPAN_CONTENT, "[nested]");
    }
}

#[cfg(test)]
mod reference_tests {

    use crate::syntax::SyntaxKind;

    fn parse_with_refs(input: &str) -> crate::syntax::SyntaxNode {
        crate::parser::parse(input, None)
    }

    #[test]
    fn test_reference_image_explicit() {
        let input = "Text with ![alt text][img-ref] image.

[img-ref]: image.jpg \"Image Title\"";

        let parsed = crate::parser::parse(input, None);

        let para = parsed.first_child().expect("paragraph");

        let image = para
            .descendants()
            .find(|n| n.kind() == SyntaxKind::IMAGE_LINK)
            .expect("image node");

        let text = image.text().to_string();
        assert!(text.contains("![alt text][img-ref]"));
    }

    #[test]
    fn test_reference_image_implicit() {
        let input = "Text with ![image ref][] image.

[image ref]: /path/to/image.png";

        let parsed = parse_with_refs(input);
        let para = parsed.first_child().expect("paragraph");
        let image = para
            .descendants()
            .find(|n| n.kind() == SyntaxKind::IMAGE_LINK)
            .expect("image node");

        let text = image.text().to_string();
        assert!(text.contains("![image ref][]"));
    }

    #[test]
    fn test_reference_image_unresolved() {
        let input = "Text with ![alt][missing-ref] image.";

        let parsed = parse_with_refs(input);
        let para = parsed.first_child().expect("paragraph");

        let text = para.text().to_string();
        assert!(text.contains("![alt][missing-ref]"));
    }

    #[test]
    fn test_reference_image_case_insensitive() {
        let input = "Image: ![ALT][MyRef]

[myref]: image.jpg";

        let parsed = parse_with_refs(input);
        let para = parsed.first_child().expect("paragraph");
        let image = para
            .descendants()
            .find(|n| n.kind() == SyntaxKind::IMAGE_LINK)
            .expect("image node");

        let text = image.text().to_string();
        assert!(text.contains("![ALT][MyRef]"));
    }
}

#[cfg(test)]
mod raw_inline_tests {

    use crate::syntax::SyntaxKind;

    fn parse_inline(input: &str) -> crate::syntax::SyntaxNode {
        crate::parser::parse(input, None)
    }

    fn parse_inline_with_config(
        input: &str,
        config: crate::ParserOptions,
    ) -> crate::syntax::SyntaxNode {
        crate::parser::parse(input, Some(config))
    }

    fn find_raw_inline(node: &crate::syntax::SyntaxNode) -> Vec<String> {
        let mut raw_inlines = Vec::new();
        for child in node.descendants() {
            if child.kind() == SyntaxKind::RAW_INLINE {
                raw_inlines.push(child.to_string());
            }
        }
        raw_inlines
    }

    fn find_code_spans(node: &crate::syntax::SyntaxNode) -> Vec<String> {
        let mut code_spans = Vec::new();
        for child in node.descendants() {
            if child.kind() == SyntaxKind::INLINE_CODE {
                code_spans.push(child.to_string());
            }
        }
        code_spans
    }

    #[test]
    fn test_raw_inline_html() {
        let input = "This is `<a>html</a>`{=html} text.";
        let inline_tree = parse_inline(input);

        let raw_inlines = find_raw_inline(&inline_tree);
        assert_eq!(raw_inlines.len(), 1);
        assert_eq!(raw_inlines[0], "`<a>html</a>`{=html}");
    }

    #[test]
    fn test_raw_inline_latex() {
        let input = r"This is `\LaTeX`{=latex} formatted.";
        let inline_tree = parse_inline(input);

        let raw_inlines = find_raw_inline(&inline_tree);
        assert_eq!(raw_inlines.len(), 1);
        assert_eq!(raw_inlines[0], r"`\LaTeX`{=latex}");
    }

    #[test]
    fn test_raw_inline_openxml() {
        let input = "This is `<w:br/>`{=openxml} a pagebreak.";
        let inline_tree = parse_inline(input);

        let raw_inlines = find_raw_inline(&inline_tree);
        assert_eq!(raw_inlines.len(), 1);
        assert_eq!(raw_inlines[0], "`<w:br/>`{=openxml}");
    }

    #[test]
    fn test_raw_inline_with_double_backticks() {
        let input = "This is `` `backtick` ``{=html} text.";
        let inline_tree = parse_inline(input);

        let raw_inlines = find_raw_inline(&inline_tree);
        assert_eq!(raw_inlines.len(), 1);
        assert_eq!(raw_inlines[0], "`` `backtick` ``{=html}");
    }

    #[test]
    fn test_raw_inline_disabled() {
        let input = "This is `<a>html</a>`{=html} text.";
        let mut config = crate::ParserOptions::default();
        config.extensions.raw_attribute = false;

        let inline_tree = parse_inline_with_config(input, config);

        let raw_inlines = find_raw_inline(&inline_tree);
        assert_eq!(raw_inlines.len(), 0);

        let code_spans = find_code_spans(&inline_tree);
        assert_eq!(code_spans.len(), 1);
        assert_eq!(code_spans[0], "`<a>html</a>`{=html}");
    }

    #[test]
    fn test_code_span_with_regular_class() {
        let input = "This is `code`{.python} text.";
        let inline_tree = parse_inline(input);

        let raw_inlines = find_raw_inline(&inline_tree);
        assert_eq!(raw_inlines.len(), 0);

        let code_spans = find_code_spans(&inline_tree);
        assert_eq!(code_spans.len(), 1);
        assert_eq!(code_spans[0], "`code`{.python}");
    }

    #[test]
    fn test_raw_inline_mixed_with_code_spans() {
        let input = "Regular `code` and raw `<html>`{=html} in one sentence.";
        let inline_tree = parse_inline(input);

        let raw_inlines = find_raw_inline(&inline_tree);
        assert_eq!(raw_inlines.len(), 1);
        assert_eq!(raw_inlines[0], "`<html>`{=html}");

        let code_spans = find_code_spans(&inline_tree);
        assert_eq!(code_spans.len(), 1);
        assert_eq!(code_spans[0], "`code`");
    }

    #[test]
    fn test_raw_inline_multiple_formats() {
        let input = "HTML `<a>`{=html} and LaTeX `\\cmd`{=latex} together.";
        let inline_tree = parse_inline(input);

        let raw_inlines = find_raw_inline(&inline_tree);
        assert_eq!(raw_inlines.len(), 2);
        assert_eq!(raw_inlines[0], "`<a>`{=html}");
        assert_eq!(raw_inlines[1], r"`\cmd`{=latex}");
    }

    #[test]
    fn test_raw_inline_with_id_not_raw() {
        let input = "This is `code`{#myid =html} text.";
        let inline_tree = parse_inline(input);

        let raw_inlines = find_raw_inline(&inline_tree);
        assert_eq!(raw_inlines.len(), 0);

        let code_spans = find_code_spans(&inline_tree);
        assert_eq!(code_spans.len(), 1);
    }

    #[test]
    fn test_raw_inline_with_key_value_not_raw() {
        let input = "This is `code`{=html key=val} text.";
        let inline_tree = parse_inline(input);

        let raw_inlines = find_raw_inline(&inline_tree);
        assert_eq!(raw_inlines.len(), 0);

        let code_spans = find_code_spans(&inline_tree);
        assert_eq!(code_spans.len(), 1);
    }
}

#[cfg(test)]
mod extension_guard_tests {
    use crate::options::{Dialect, Extensions, Flavor, ParserOptions};
    use crate::syntax::SyntaxKind;

    fn parse_with_config(input: &str, config: ParserOptions) -> crate::syntax::SyntaxNode {
        crate::parser::parse(input, Some(config))
    }

    fn count_kind(tree: &crate::syntax::SyntaxNode, kind: SyntaxKind) -> usize {
        tree.descendants_with_tokens()
            .filter(|element| element.kind() == kind)
            .count()
    }

    #[test]
    fn strikeout_disabled_treats_text_literal() {
        let mut config = ParserOptions::default();
        config.extensions.strikeout = false;
        let tree = parse_with_config("~~strike~~", config);
        assert_eq!(count_kind(&tree, SyntaxKind::STRIKEOUT), 0);
    }

    #[test]
    fn superscript_disabled_treats_text_literal() {
        let mut config = ParserOptions::default();
        config.extensions.superscript = false;
        let tree = parse_with_config("^sup^", config);
        assert_eq!(count_kind(&tree, SyntaxKind::SUPERSCRIPT), 0);
    }

    #[test]
    fn subscript_disabled_treats_text_literal() {
        let mut config = ParserOptions::default();
        config.extensions.subscript = false;
        let tree = parse_with_config("~sub~", config);
        assert_eq!(count_kind(&tree, SyntaxKind::SUBSCRIPT), 0);
    }

    #[test]
    fn mark_disabled_treats_text_literal() {
        let mut config = ParserOptions::default();
        config.extensions.mark = false;
        let tree = parse_with_config("==mark==", config);
        assert_eq!(count_kind(&tree, SyntaxKind::MARK), 0);
    }

    #[test]
    fn mark_enabled_parses_highlight() {
        let mut config = ParserOptions::default();
        config.extensions.mark = true;
        let tree = parse_with_config("==mark==", config);
        assert_eq!(count_kind(&tree, SyntaxKind::MARK), 1);
        let marker_nodes = tree
            .descendants()
            .filter(|node| node.kind() == SyntaxKind::MARK_MARKER)
            .count();
        assert_eq!(marker_nodes, 2);
    }

    #[test]
    fn bracketed_spans_disabled_do_not_parse_span() {
        let mut config = ParserOptions::default();
        config.extensions.bracketed_spans = false;
        let tree = parse_with_config("[text]{.class}", config);
        assert_eq!(count_kind(&tree, SyntaxKind::BRACKETED_SPAN), 0);
    }

    #[test]
    fn inline_code_attributes_disabled_leaves_attrs_outside_code_span() {
        let mut config = ParserOptions::default();
        config.extensions.inline_code_attributes = false;
        let tree = parse_with_config("`code`{.lang}", config);
        let code_span = tree
            .descendants()
            .find(|n| n.kind() == SyntaxKind::INLINE_CODE)
            .expect("code span");
        assert_eq!(code_span.to_string(), "`code`");
        assert!(tree.to_string().contains("{.lang}"));
    }

    #[test]
    fn tex_math_dollars_disabled_keeps_dollars_literal() {
        let mut config = ParserOptions::default();
        config.extensions.tex_math_dollars = false;
        let tree = parse_with_config("$x$", config);
        assert_eq!(count_kind(&tree, SyntaxKind::INLINE_MATH), 0);
        assert_eq!(count_kind(&tree, SyntaxKind::DISPLAY_MATH), 0);
    }

    #[test]
    fn tex_math_gfm_enabled_parses_backtick_dollar_inline_math() {
        let mut config = ParserOptions::default();
        config.extensions.tex_math_dollars = false;
        config.extensions.tex_math_gfm = true;
        let tree = parse_with_config("$`x^2`$", config);
        assert_eq!(count_kind(&tree, SyntaxKind::INLINE_MATH), 1);
    }

    #[test]
    fn tex_math_gfm_disabled_keeps_backtick_dollar_inline_literal() {
        let mut config = ParserOptions::default();
        config.extensions.tex_math_dollars = false;
        config.extensions.tex_math_gfm = false;
        let tree = parse_with_config("$`x^2`$", config);
        assert_eq!(count_kind(&tree, SyntaxKind::INLINE_MATH), 0);
    }

    #[test]
    fn all_symbols_escapable_disabled_stops_symbol_escapes() {
        let mut config = ParserOptions::default();
        config.extensions.all_symbols_escapable = false;
        let tree = parse_with_config(r"\?", config);
        assert_eq!(count_kind(&tree, SyntaxKind::ESCAPED_CHAR), 0);
    }

    #[test]
    fn escaped_line_breaks_still_work_when_symbol_escapes_disabled() {
        let mut config = ParserOptions::default();
        config.extensions.all_symbols_escapable = false;
        config.extensions.escaped_line_breaks = true;
        let tree = parse_with_config("a\\\nb", config);
        assert_eq!(count_kind(&tree, SyntaxKind::HARD_LINE_BREAK), 1);
    }

    #[test]
    fn gfm_flavor_reads_trailing_backslash_as_hard_break() {
        let config = ParserOptions {
            flavor: Flavor::Gfm,
            dialect: Dialect::for_flavor(Flavor::Gfm),
            extensions: Extensions::for_flavor(Flavor::Gfm),
            ..ParserOptions::default()
        };
        let tree = parse_with_config("foo \\\nbar\n", config);
        assert_eq!(count_kind(&tree, SyntaxKind::HARD_LINE_BREAK), 1);
    }

    #[test]
    fn hard_line_breaks_enabled_turns_single_newline_into_hard_break() {
        let mut config = ParserOptions::default();
        config.extensions.hard_line_breaks = true;
        let tree = parse_with_config("a\nb", config);
        assert_eq!(count_kind(&tree, SyntaxKind::HARD_LINE_BREAK), 1);
        assert_eq!(count_kind(&tree, SyntaxKind::NEWLINE), 0);
    }

    #[test]
    fn hard_line_breaks_disabled_keeps_single_newline_token() {
        let mut config = ParserOptions::default();
        config.extensions.hard_line_breaks = false;
        let tree = parse_with_config("a\nb", config);
        assert_eq!(count_kind(&tree, SyntaxKind::HARD_LINE_BREAK), 0);
        assert_eq!(count_kind(&tree, SyntaxKind::NEWLINE), 1);
    }

    #[test]
    fn raw_tex_disabled_blocks_latex_command_node() {
        let mut config = ParserOptions::default();
        config.extensions.raw_tex = false;
        let tree = parse_with_config(r"\alpha", config);
        assert_eq!(count_kind(&tree, SyntaxKind::LATEX_COMMAND), 0);
    }

    #[test]
    fn inline_footnotes_disabled_keeps_note_literal() {
        let mut config = ParserOptions::default();
        config.extensions.inline_footnotes = false;
        let tree = parse_with_config("A^[note]", config);
        assert_eq!(count_kind(&tree, SyntaxKind::INLINE_FOOTNOTE), 0);
    }

    #[test]
    fn footnotes_disabled_keeps_reference_literal() {
        let mut config = ParserOptions::default();
        config.extensions.footnotes = false;
        let tree = parse_with_config("[^id]", config);
        assert_eq!(count_kind(&tree, SyntaxKind::FOOTNOTE_REFERENCE), 0);
    }

    #[test]
    fn footnote_reference_emits_structural_tokens() {
        let tree = parse_with_config("[^id]", ParserOptions::default());
        assert_eq!(count_kind(&tree, SyntaxKind::FOOTNOTE_REFERENCE), 1);
        assert_eq!(count_kind(&tree, SyntaxKind::FOOTNOTE_LABEL_START), 1);
        assert_eq!(count_kind(&tree, SyntaxKind::FOOTNOTE_LABEL_ID), 1);
        assert_eq!(count_kind(&tree, SyntaxKind::FOOTNOTE_LABEL_END), 1);
    }

    #[test]
    fn autolinks_disabled_keeps_angle_link_literal() {
        let mut config = ParserOptions::default();
        config.extensions.autolinks = false;
        let tree = parse_with_config("<https://example.com>", config);
        assert_eq!(count_kind(&tree, SyntaxKind::AUTO_LINK), 0);
    }

    #[test]
    fn inline_links_disabled_keeps_inline_link_literal() {
        let mut config = ParserOptions::default();
        config.extensions.inline_links = false;
        let tree = parse_with_config("[text](url)", config);
        assert_eq!(count_kind(&tree, SyntaxKind::LINK), 0);
    }

    #[test]
    fn reference_links_disabled_keeps_reference_link_literal() {
        let mut config = ParserOptions::default();
        config.extensions.reference_links = false;
        let tree = parse_with_config("[text][ref]", config);
        assert_eq!(count_kind(&tree, SyntaxKind::LINK), 0);
    }

    #[test]
    fn citations_disabled_keeps_bare_citation_literal() {
        let mut config = ParserOptions::default();
        config.extensions.citations = false;
        let tree = parse_with_config("@doe99", config);
        assert_eq!(count_kind(&tree, SyntaxKind::CITATION), 0);
    }

    #[test]
    fn emoji_enabled_parses_colon_alias() {
        let mut config = ParserOptions::default();
        config.extensions.emoji = true;
        let tree = parse_with_config("Hello :smile: world", config);
        assert_eq!(count_kind(&tree, SyntaxKind::EMOJI), 1);
    }

    #[test]
    fn emoji_disabled_keeps_colon_alias_literal() {
        let mut config = ParserOptions::default();
        config.extensions.emoji = false;
        let tree = parse_with_config("Hello :smile: world", config);
        assert_eq!(count_kind(&tree, SyntaxKind::EMOJI), 0);
    }

    #[test]
    fn crossrefs_enabled_without_citations_still_parse_crossref() {
        let mut config = ParserOptions::default();
        config.extensions.citations = false;
        config.extensions.quarto_crossrefs = true;
        let tree = parse_with_config("@fig-plot", config);
        assert_eq!(count_kind(&tree, SyntaxKind::CROSSREF), 1);
        assert_eq!(count_kind(&tree, SyntaxKind::CITATION), 0);
    }

    #[test]
    fn crossrefs_disabled_parse_quarto_key_as_citation() {
        let mut config = ParserOptions::default();
        config.extensions.citations = true;
        config.extensions.quarto_crossrefs = false;
        let tree = parse_with_config("@fig-plot", config);
        assert_eq!(count_kind(&tree, SyntaxKind::CROSSREF), 0);
        assert_eq!(count_kind(&tree, SyntaxKind::CITATION), 1);
    }

    #[test]
    fn rmarkdown_inline_code_enabled_parses_classic_form() {
        let mut config = ParserOptions::default();
        config.extensions.rmarkdown_inline_code = true;
        config.extensions.quarto_inline_code = false;
        let tree = parse_with_config("`3 == `r 2 + 1``", config);
        assert_eq!(count_kind(&tree, SyntaxKind::INLINE_EXEC), 1);
    }

    #[test]
    fn rmarkdown_inline_code_disabled_keeps_classic_form_literal() {
        let mut config = ParserOptions::default();
        config.extensions.rmarkdown_inline_code = false;
        config.extensions.quarto_inline_code = false;
        let tree = parse_with_config("`3 == `r 2 + 1``", config);
        assert_eq!(count_kind(&tree, SyntaxKind::INLINE_EXEC), 0);
        assert_eq!(count_kind(&tree, SyntaxKind::INLINE_CODE), 1);
    }

    #[test]
    fn quarto_inline_code_enabled_parses_braced_form() {
        let mut config = ParserOptions::default();
        config.extensions.rmarkdown_inline_code = false;
        config.extensions.quarto_inline_code = true;
        let tree = parse_with_config("`3 == `{r} 2 + 1``", config);
        assert_eq!(count_kind(&tree, SyntaxKind::INLINE_EXEC), 1);
    }

    #[test]
    fn quarto_inline_code_disabled_keeps_braced_form_literal() {
        let mut config = ParserOptions::default();
        config.extensions.rmarkdown_inline_code = false;
        config.extensions.quarto_inline_code = false;
        let tree = parse_with_config("`3 == `{r} 2 + 1``", config);
        assert_eq!(count_kind(&tree, SyntaxKind::INLINE_EXEC), 0);
        assert_eq!(count_kind(&tree, SyntaxKind::INLINE_CODE), 1);
    }

    #[test]
    fn classic_form_not_parsed_when_only_quarto_inline_enabled() {
        let mut config = ParserOptions::default();
        config.extensions.rmarkdown_inline_code = false;
        config.extensions.quarto_inline_code = true;
        let tree = parse_with_config("`3 == `r 2 + 1``", config);
        assert_eq!(count_kind(&tree, SyntaxKind::INLINE_EXEC), 0);
    }

    #[test]
    fn adjacent_attributes_block_legacy_inline_execution() {
        let mut config = ParserOptions::default();
        config.extensions.rmarkdown_inline_code = true;
        config.extensions.inline_code_attributes = false;
        let input = "`prefix`{.literal}r x``";
        let tree = parse_with_config(input, config);
        assert_eq!(tree.to_string(), input);
        assert_eq!(count_kind(&tree, SyntaxKind::INLINE_EXEC), 0);
        let span = tree
            .descendants()
            .find(|node| node.kind() == SyntaxKind::INLINE_CODE)
            .unwrap();
        assert_eq!(span.to_string(), "`prefix`");
    }

    #[test]
    fn code_spans_inside_disabled_attributes_still_parse() {
        let mut config = ParserOptions::default();
        config.extensions.inline_code_attributes = false;
        let input = "Text `outer`{key=\"``inner``\"}";
        let tree = parse_with_config(input, config);
        assert_eq!(tree.to_string(), input);
        let spans: Vec<_> = tree
            .descendants()
            .filter(|node| node.kind() == SyntaxKind::INLINE_CODE)
            .map(|node| node.to_string())
            .collect();
        assert_eq!(spans, ["`outer`", "``inner``"]);
    }

    #[test]
    fn braced_form_not_parsed_when_only_rmarkdown_inline_enabled() {
        let mut config = ParserOptions::default();
        config.extensions.rmarkdown_inline_code = true;
        config.extensions.quarto_inline_code = false;
        let tree = parse_with_config("`3 == `{r} 2 + 1``", config);
        assert_eq!(count_kind(&tree, SyntaxKind::INLINE_EXEC), 0);
    }
}

#[cfg(test)]
mod complex_emphasis_tests {

    use crate::syntax::SyntaxKind;

    fn parse_inline(input: &str) -> crate::syntax::SyntaxNode {
        crate::parser::parse(input, None)
    }

    fn count_node_type(node: &crate::syntax::SyntaxNode, kind: SyntaxKind) -> usize {
        node.descendants().filter(|n| n.kind() == kind).count()
    }

    fn find_text_nodes(node: &crate::syntax::SyntaxNode) -> Vec<String> {
        let mut texts = Vec::new();
        for child in node.descendants_with_tokens() {
            if let rowan::NodeOrToken::Token(token) = child
                && token.kind() == SyntaxKind::TEXT
            {
                texts.push(token.text().to_string());
            }
        }
        texts
    }

    #[test]
    fn test_triple_emphasis_with_nested_strong() {
        let input = "***foo **bar** baz***";
        let tree = parse_inline(input);

        println!("Tree:\n{:#?}", tree);

        let emph_count = count_node_type(&tree, SyntaxKind::EMPHASIS);
        assert_eq!(
            emph_count, 1,
            "Expected 1 EMPHASIS node, found {}",
            emph_count
        );

        let strong_count = count_node_type(&tree, SyntaxKind::STRONG);
        assert_eq!(
            strong_count, 2,
            "Expected 2 STRONG nodes, found {}",
            strong_count
        );

        let text_nodes = find_text_nodes(&tree);
        for text in &text_nodes {
            assert!(
                !text.contains("***"),
                "Found TEXT node with ***: {:?}",
                text
            );
        }
    }

    #[test]
    fn test_adjacent_strong_delimiters() {
        let input = "**foo****bar**";
        let tree = parse_inline(input);

        println!("Tree:\n{:#?}", tree);

        let strong_count = count_node_type(&tree, SyntaxKind::STRONG);
        assert_eq!(
            strong_count, 2,
            "Expected 2 STRONG nodes (formatter merges them), found {}",
            strong_count
        );
    }

    #[test]
    fn test_triple_emphasis_simple() {
        let input = "***simple***";
        let tree = parse_inline(input);

        println!("Tree:\n{:#?}", tree);

        let emph_count = count_node_type(&tree, SyntaxKind::EMPHASIS);
        let strong_count = count_node_type(&tree, SyntaxKind::STRONG);

        assert_eq!(emph_count, 1, "Expected 1 EMPHASIS node");
        assert_eq!(strong_count, 1, "Expected 1 STRONG node");
    }

    #[test]
    fn test_overlapping_delimiters_with_escapes() {
        let input = "*foo **bar* baz**";
        let tree = parse_inline(input);

        println!("Tree:\n{:#?}", tree);
    }

    #[test]
    fn test_emphasis_after_escaped_delimiter() {
        let input = r"\**not bold\**";
        let tree = parse_inline(input);

        println!("Tree:\n{:#?}", tree);

        let escaped_count = tree
            .descendants_with_tokens()
            .filter(|n| {
                if let rowan::NodeOrToken::Token(t) = n {
                    t.kind() == SyntaxKind::ESCAPED_CHAR
                } else {
                    false
                }
            })
            .count();

        assert_eq!(escaped_count, 2, "Expected 2 ESCAPED_CHAR nodes");
    }

    #[test]
    fn test_triple_emphasis_with_embedded_double() {
        let input = "***a **b** c***";
        let tree = parse_inline(input);

        println!("Tree:\n{:#?}", tree);

        for node in tree.descendants() {
            println!("Node: {:?} = {}", node.kind(), node);
        }

        let emph_count = count_node_type(&tree, SyntaxKind::EMPHASIS);
        assert!(emph_count >= 1, "Should have at least 1 EMPHASIS node");

        let strong_count = count_node_type(&tree, SyntaxKind::STRONG);
        assert!(strong_count >= 1, "Should have at least 1 STRONG node");

        let text_nodes = find_text_nodes(&tree);
        let has_triple_star_text = text_nodes.iter().any(|t| t.starts_with("***"));
        assert!(
            !has_triple_star_text,
            "Opening *** should not be TEXT, found: {:?}",
            text_nodes
        );
    }

    #[test]
    fn test_triple_emphasis_pandoc_structure() {
        let input = "***foo **bar** baz***";
        let tree = parse_inline(input);

        println!("Tree:\n{:#?}", tree);

        let paragraph = tree.children().find(|n| n.kind() == SyntaxKind::PARAGRAPH);
        assert!(paragraph.is_some(), "Should have PARAGRAPH");

        let para = paragraph.unwrap();
        let first_child = para.children().next();
        assert!(first_child.is_some(), "PARAGRAPH should have children");

        let first_kind = first_child.as_ref().unwrap().kind();
        assert_eq!(
            first_kind,
            SyntaxKind::EMPHASIS,
            "Outermost element should be EMPHASIS (Pandoc: Emph[Strong[...], ...]), got {:?}",
            first_kind
        );

        let emph_node = first_child.unwrap();
        let strong_count: usize = emph_node
            .descendants()
            .filter(|n| n.kind() == SyntaxKind::STRONG)
            .count();

        assert_eq!(
            strong_count, 2,
            "Should have 2 STRONG nodes inside EMPHASIS (for 'foo ' and ' baz')"
        );
    }

    #[test]
    fn test_nested_emphasis_and_strong() {
        let input = "**foo *bar* baz**";
        let tree = parse_inline(input);

        let strong_count = count_node_type(&tree, SyntaxKind::STRONG);
        let emph_count = count_node_type(&tree, SyntaxKind::EMPHASIS);

        assert_eq!(strong_count, 1, "Should have 1 STRONG node");
        assert_eq!(
            emph_count, 1,
            "Should have 1 EMPH node (nested inside STRONG)"
        );
    }

    #[test]
    fn test_nested_strong_and_emphasis() {
        let input = "*foo **bar** baz*";
        let tree = parse_inline(input);

        let strong_count = count_node_type(&tree, SyntaxKind::STRONG);
        let emph_count = count_node_type(&tree, SyntaxKind::EMPHASIS);

        assert_eq!(emph_count, 1, "Should have 1 EMPH node");
        assert_eq!(
            strong_count, 1,
            "Should have 1 STRONG node (nested inside EMPH)"
        );
    }

    #[test]
    fn test_deeply_nested_emphasis() {
        let input = "**foo *bar **nested** baz* qux**";
        let tree = parse_inline(input);

        println!("Tree:\n{:#?}", tree);

        let strong_count = count_node_type(&tree, SyntaxKind::STRONG);
        let emph_count = count_node_type(&tree, SyntaxKind::EMPHASIS);

        assert!(strong_count >= 2, "Should have at least 2 STRONG nodes");
        assert!(emph_count >= 1, "Should have at least 1 EMPH node");
    }
}

#[cfg(test)]
mod hard_break_tests {
    use crate::options::{Dialect, ParserOptions};
    use crate::syntax::SyntaxKind;

    fn opts(dialect: Dialect) -> ParserOptions {
        ParserOptions {
            dialect,
            ..ParserOptions::default()
        }
    }

    fn count_kind(tree: &crate::syntax::SyntaxNode, kind: SyntaxKind) -> usize {
        tree.descendants_with_tokens()
            .filter(|element| element.kind() == kind)
            .count()
    }

    fn breaks(input: &str, dialect: Dialect) -> usize {
        let tree = crate::parser::parse(input, Some(opts(dialect)));
        count_kind(&tree, SyntaxKind::HARD_LINE_BREAK)
    }

    /// Both pandoc readers agree: a run of trailing whitespace on the *last*
    /// line of a block is not a hard break, it is just discardable padding.
    /// CommonMark spells this out ("Neither syntax for hard line breaks works
    /// at the end of a paragraph or other block element").
    #[test]
    fn trailing_spaces_at_end_of_paragraph_are_not_a_break() {
        for dialect in [Dialect::Pandoc, Dialect::CommonMark] {
            assert_eq!(breaks("four  \n", dialect), 0, "{dialect:?}");
            assert_eq!(breaks("four  ", dialect), 0, "{dialect:?}");
            assert_eq!(breaks("four   \n\nnext\n", dialect), 0, "{dialect:?}");
        }
    }

    #[test]
    fn trailing_spaces_mid_paragraph_are_a_break() {
        for dialect in [Dialect::Pandoc, Dialect::CommonMark] {
            assert_eq!(breaks("two  \nthree\n", dialect), 1, "{dialect:?}");
            assert_eq!(breaks("two   \nthree\n", dialect), 1, "{dialect:?}");
        }
    }

    #[test]
    fn single_trailing_space_is_not_a_break() {
        for dialect in [Dialect::Pandoc, Dialect::CommonMark] {
            assert_eq!(breaks("seven \neight\n", dialect), 0, "{dialect:?}");
        }
    }

    /// `pandoc -f markdown` and `pandoc -f commonmark` both report `LineBreak`
    /// for a trailing tab, because a tab is worth a full tab stop and so
    /// clears the two-column bar on its own.
    #[test]
    fn trailing_tab_is_a_break() {
        for dialect in [Dialect::Pandoc, Dialect::CommonMark] {
            assert_eq!(breaks("five\t\nsix\n", dialect), 1, "{dialect:?}");
            assert_eq!(breaks("c \t\nd\n", dialect), 1, "{dialect:?}");
            assert_eq!(breaks("e\t\t\nf\n", dialect), 1, "{dialect:?}");
        }
    }

    #[test]
    fn trailing_tab_at_end_of_paragraph_is_not_a_break() {
        for dialect in [Dialect::Pandoc, Dialect::CommonMark] {
            assert_eq!(breaks("g\t\n", dialect), 0, "{dialect:?}");
        }
    }

    #[test]
    fn interior_whitespace_is_not_a_break() {
        for dialect in [Dialect::Pandoc, Dialect::CommonMark] {
            assert_eq!(breaks("h  \ti\n", dialect), 0, "{dialect:?}");
        }
    }

    #[test]
    fn hard_break_edge_cases_stay_lossless() {
        let input = "one\ntwo   \nthree\n\nfour  \n\nfive\t\nsix\n\nseven \neight\n";
        for dialect in [Dialect::Pandoc, Dialect::CommonMark] {
            let tree = crate::parser::parse(input, Some(opts(dialect)));
            assert_eq!(tree.to_string(), input, "{dialect:?}");
        }
    }

    fn break_tokens(input: &str, dialect: Dialect) -> Vec<String> {
        let tree = crate::parser::parse(input, Some(opts(dialect)));
        tree.descendants_with_tokens()
            .filter(|element| element.kind() == SyntaxKind::HARD_LINE_BREAK)
            .map(|element| element.to_string())
            .collect()
    }

    #[test]
    fn backslash_break_absorbs_the_whitespace_before_it() {
        for dialect in [Dialect::Pandoc, Dialect::CommonMark] {
            assert_eq!(
                break_tokens("foo \\\nbar\n", dialect),
                [" \\\n"],
                "{dialect:?}"
            );
            assert_eq!(
                break_tokens("foo  \\\nbar\n", dialect),
                ["  \\\n"],
                "{dialect:?}"
            );
            assert_eq!(
                break_tokens("foo\t\\\nbar\n", dialect),
                ["\t\\\n"],
                "{dialect:?}"
            );
        }
    }

    /// The scan back must stop at the end of the preceding inline element
    /// rather than walking into bytes another node already owns.
    #[test]
    fn backslash_break_absorbs_whitespace_after_an_inline_element() {
        for dialect in [Dialect::Pandoc, Dialect::CommonMark] {
            assert_eq!(
                break_tokens("*foo* \\\nbar\n", dialect),
                [" \\\n"],
                "{dialect:?}"
            );
        }
    }

    /// `# foo \` diverges the same way a paragraph does under pandoc-markdown.
    /// The heading's break token stops at the backslash --- the newline ending
    /// the heading line is the block parser's own `NEWLINE` token.
    #[test]
    fn backslash_break_in_a_heading_absorbs_the_whitespace_before_it() {
        assert_eq!(break_tokens("# foo \\\nbar\n", Dialect::Pandoc), [" \\"]);
    }

    /// When the backslash does not form a break, the whitespace before it is
    /// ordinary content. `pandoc -f commonmark` reads `# foo \` as
    /// `[Str "foo", Space, Str "\\"]`.
    #[test]
    fn a_backslash_that_is_not_a_break_leaves_the_whitespace_alone() {
        assert!(break_tokens("# foo \\\nbar\n", Dialect::CommonMark).is_empty());
        let tree = crate::parser::parse("# foo \\\nbar\n", Some(opts(Dialect::CommonMark)));
        assert!(tree.to_string().starts_with("# foo \\\n"));
    }

    /// Absorbing the whitespace must not lose it.
    #[test]
    fn backslash_break_whitespace_absorption_stays_lossless() {
        let input = "foo \\\nbar\n\n*a* \t\\\nb\n\n# c  \\\nd\n";
        for dialect in [Dialect::Pandoc, Dialect::CommonMark] {
            let tree = crate::parser::parse(input, Some(opts(dialect)));
            assert_eq!(tree.to_string(), input, "{dialect:?}");
        }
    }
}
