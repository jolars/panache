use super::helpers::*;
use lsp_types::*;
use panache_dev::syntax::{SyntaxKind, Table};

fn actions(server: &TestLspServer, uri: &str, line: u32, character: u32) -> Vec<CodeAction> {
    server
        .get_code_actions(uri, line, character, line, character)
        .unwrap()
        .into_iter()
        .filter_map(|action| match action {
            CodeActionOrCommand::CodeAction(action)
                if action.title == "Convert to simple table"
                    || action.title == "Convert to pipe table"
                    || action.title == "Convert to multiline table"
                    || action.title == "Convert to grid table" =>
            {
                Some(action)
            }
            _ => None,
        })
        .collect()
}

fn byte_offset(text: &str, position: Position) -> usize {
    let start: usize = text
        .split_inclusive('\n')
        .take(position.line as usize)
        .map(str::len)
        .sum();
    let mut utf16 = 0;
    for (offset, ch) in text[start..].char_indices() {
        if utf16 == position.character {
            return start + offset;
        }
        utf16 += ch.len_utf16() as u32;
    }
    text.len()
}

fn apply(text: &str, action: &CodeAction) -> String {
    let edits = action
        .edit
        .as_ref()
        .unwrap()
        .changes
        .as_ref()
        .unwrap()
        .values()
        .next()
        .unwrap();
    assert_eq!(edits.len(), 1);
    let edit = &edits[0];
    let mut result = text.to_string();
    result.replace_range(
        byte_offset(text, edit.range.start)..byte_offset(text, edit.range.end),
        &edit.new_text,
    );
    result
}

fn align_action(server: &TestLspServer, uri: &str, line: u32) -> Option<CodeAction> {
    action_by_title(
        server,
        uri,
        line,
        "Align pipe table (sets Pandoc column widths)",
    )
}

fn action_by_title(
    server: &TestLspServer,
    uri: &str,
    line: u32,
    title: &str,
) -> Option<CodeAction> {
    server
        .get_code_actions(uri, line, 5, line, 5)
        .unwrap()
        .into_iter()
        .find_map(|action| match action {
            CodeActionOrCommand::CodeAction(action) if action.title == title => Some(action),
            _ => None,
        })
}

#[test]
fn redistributes_explicit_pipe_table_widths() {
    let uri = "file:///table.qmd";
    let text = concat!(
        "| A | B | C |\n",
        "| :---------------- | -----: | :--: |\n",
        "| [docs](https://example.com/a/very/long/markdown/link/destination) | **details** | `abcde` |\n",
    );
    for (title, markers) in [
        ("Distribute column widths evenly", [":--", "--:", ":-:"]),
        (
            "Size columns to visible content",
            [":---", "------:", ":---:"],
        ),
    ] {
        let mut server = TestLspServer::new();
        server.open_document(uri, text, "quarto");
        let resized = apply(text, &action_by_title(&server, uri, 2, title).unwrap());
        let separator = resized.lines().nth(1).unwrap();
        assert_eq!(
            separator
                .split('|')
                .skip(1)
                .take(3)
                .map(str::trim)
                .collect::<Vec<_>>(),
            markers,
        );
        assert!(
            resized.contains("[docs](https://example.com/a/very/long/markdown/link/destination)")
        );
        assert!(resized.contains("**details**"));
        assert!(resized.contains("`abcde`"));
        server.close_document(uri);
        server.open_document(uri, &resized, "quarto");
        assert!(server.format_document(uri).is_none());
        assert!(action_by_title(&server, uri, 2, title).is_none());
    }
}

#[test]
fn keeps_explicit_widths_when_the_original_separator_makes_the_table_wide() {
    let uri = "file:///table.qmd";
    let text = format!("| A | B |\n| {} | ---: |\n| a | xy |\n", "-".repeat(101));
    for (title, right_ratio) in [
        ("Distribute column widths evenly", 1),
        ("Size columns to visible content", 2),
    ] {
        let mut server = TestLspServer::new();
        server.open_document(uri, &text, "quarto");
        let resized = apply(&text, &action_by_title(&server, uri, 2, title).unwrap());
        assert!(resized.lines().all(|line| line.trim_start().len() > 100));
        let mut markers = resized
            .lines()
            .nth(1)
            .unwrap()
            .split('|')
            .skip(1)
            .map(str::trim);
        let left = markers.next().unwrap();
        let right = markers.next().unwrap();
        assert!(right.ends_with(':'));
        assert_eq!(right.len(), right_ratio * left.len());
        server.close_document(uri);
        server.open_document(uri, &resized, "quarto");
        assert!(server.format_document(uri).is_none());
        assert!(action_by_title(&server, uri, 2, title).is_none());
    }
}

#[test]
fn measures_collapsed_prose_and_literal_unresolved_references() {
    let uri = "file:///table.qmd";
    let text = concat!(
        "| A | B | C |\n",
        "| :---------------- | -----: | :--: |\n",
        "| alpha                beta | 12345678901 | [ok][unresolved-long-reference] |\n",
    );
    let mut server = TestLspServer::new();
    server.open_document(uri, text, "quarto");
    let title = "Size columns to visible content";
    let resized = apply(text, &action_by_title(&server, uri, 2, title).unwrap());
    let markers: Vec<_> = resized
        .lines()
        .nth(1)
        .unwrap()
        .split('|')
        .skip(1)
        .take(3)
        .map(|field| field.trim().len())
        .collect();
    assert_eq!(markers[0] * 11, markers[1] * 10);
    assert_eq!(
        markers[0] * "[ok][unresolved-long-reference]".len(),
        markers[2] * 10
    );
    assert!(resized.contains("alpha beta"));
    server.close_document(uri);
    server.open_document(uri, &resized, "quarto");
    assert!(action_by_title(&server, uri, 2, title).is_none());
}

#[test]
fn resizes_pipe_tables_with_missing_trailing_cells() {
    let uri = "file:///table.qmd";
    let text = format!(
        "| A | Long header |\n| {} | ---: |\n| abcd |\n",
        "-".repeat(72)
    );
    let mut server = TestLspServer::new();
    server.open_document(uri, &text, "quarto");
    for title in [
        "Distribute column widths evenly",
        "Size columns to visible content",
    ] {
        let resized = apply(&text, &action_by_title(&server, uri, 2, title).unwrap());
        let body = resized.lines().nth(2).unwrap();
        assert_eq!(
            body.split('|').skip(1).map(str::trim).collect::<Vec<_>>(),
            ["abcd", "", ""]
        );
    }
}

#[test]
fn aligns_wide_pandoc_pipe_table_on_request() {
    let uri = "file:///table.qmd";
    let text = concat!(
        "Before.\n\n",
        "|  | 64 MB (default) | 256 MB | 512 MB | Growing, 10M spacing |\n",
        "  | --- | --- | --- | --- | --- |\n",
        "  | Catch-up after a keystroke | 73 s | 66 s | 64 s | 63 s |\n",
        "\nAfter.\n",
    );
    let mut server = TestLspServer::new();
    server.open_document(uri, text, "quarto");
    let ordinary = server.format_document(uri).unwrap();
    assert!(
        ordinary[0]
            .new_text
            .contains("  | --- | --- | --- | --- | --- |")
    );
    let action = align_action(&server, uri, 4).unwrap();
    assert_eq!(action.title, "Align pipe table (sets Pandoc column widths)");
    assert_eq!(action.kind, Some(CodeActionKind::REFACTOR_REWRITE));
    let aligned = apply(text, &action);
    assert_eq!(
        aligned,
        concat!(
            "Before.\n\n",
            "  |                            | 64 MB (default) | 256 MB | 512 MB | Growing, 10M spacing |\n",
            "  | -------------------------- | --------------- | ------ | ------ | -------------------- |\n",
            "  | Catch-up after a keystroke | 73 s            | 66 s   | 64 s   | 63 s                 |\n",
            "\nAfter.\n",
        )
    );
    server.close_document(uri);
    server.open_document(uri, &aligned, "quarto");
    assert!(server.format_document(uri).is_none());
    assert!(align_action(&server, uri, 4).is_none());
}

#[test]
fn aligns_nested_pipe_table_with_crlf_and_caption() {
    let uri = "file:///table.qmd";
    let text = concat!(
        "- > | A | Thirty characters go in this header |\r\n",
        "  > | --- | ---: |\r\n",
        "  > | Thirty characters go in this column | B |\r\n",
        "  >\r\n",
        "  > : Caption {#tbl-example}\r\n",
    );
    let mut server = TestLspServer::new();
    server.open_document(uri, text, "quarto");
    let aligned = apply(text, &align_action(&server, uri, 2).unwrap());
    assert!(aligned.starts_with("- > | A "));
    assert!(aligned.contains("\r\n  > | Thirty characters go in this column |"));
    assert!(aligned.ends_with("\r\n  >\r\n  > : Caption {#tbl-example}\r\n"));
    assert!(!aligned.replace("\r\n", "").contains('\n'));
}

#[test]
fn aligns_header_only_pipe_table_without_adding_a_final_newline() {
    let uri = "file:///table.qmd";
    let text = format!("{}|\n{}|", "|a".repeat(15), "|---".repeat(15));
    let mut server = TestLspServer::new();
    server.open_document(uri, &text, "quarto");
    let aligned = apply(&text, &align_action(&server, uri, 0).unwrap());
    assert_eq!(
        aligned,
        format!("  {}|\n  {}|", "| a   ".repeat(15), "| --- ".repeat(15))
    );
}

#[test]
fn omits_alignment_when_ordinary_formatting_already_aligns() {
    let mut server = TestLspServer::new();
    let uri = "file:///table.qmd";
    server.open_document(uri, "| A | B |\n| --- | --- |\n| a | b |\n", "quarto");
    assert!(align_action(&server, uri, 2).is_none());
    assert!(action_by_title(&server, uri, 2, "Distribute column widths evenly").is_none());
    assert!(action_by_title(&server, uri, 2, "Size columns to visible content").is_none());
}

#[test]
fn offers_three_refactors_and_preserves_surroundings() {
    let mut server = TestLspServer::new();
    let text = "Before 😀.\n\n| A | B |\n|---|---|\n| one | two |\n\nAfter.\n";
    server.open_document("file:///table.qmd", text, "quarto");
    let actions = actions(&server, "file:///table.qmd", 4, 4);
    assert_eq!(actions.len(), 3);
    for action in actions {
        assert_eq!(
            action.kind.as_ref(),
            Some(&CodeActionKind::REFACTOR_REWRITE)
        );
        let result = apply(text, &action);
        assert!(result.starts_with("Before 😀.\n\n"));
        assert!(result.ends_with("\nAfter.\n"));
        let tree = panache_dev::parse(&result, None);
        let table = tree.descendants().find_map(Table::cast).unwrap();
        assert_eq!(
            table.syntax().kind(),
            if action.title.contains("multiline") {
                SyntaxKind::MULTILINE_TABLE
            } else if action.title.contains("grid") {
                SyntaxKind::GRID_TABLE
            } else {
                SyntaxKind::SIMPLE_TABLE
            }
        );
    }
}

#[test]
fn preserves_nested_prefixes_and_crlf() {
    let mut server = TestLspServer::new();
    let text = "- > | A | B |\r\n  > |---|---|\r\n  > | 😀 | 界 |\r\n\nAfter.\n";
    server.open_document("file:///table.qmd", text, "quarto");
    let actions = actions(&server, "file:///table.qmd", 2, 8);
    assert_eq!(actions.len(), 3);
    for action in actions {
        let result = apply(text, &action);
        assert!(result.starts_with("- > "));
        assert!(result.contains("\r\n  > "));
        assert!(result.ends_with("\nAfter.\n"));
        let tree = panache_dev::parse(&result, None);
        let table = tree.descendants().find_map(Table::cast).unwrap();
        assert!(
            table
                .syntax()
                .ancestors()
                .any(|node| node.kind() == SyntaxKind::LIST_ITEM)
        );
        assert!(
            table
                .syntax()
                .ancestors()
                .any(|node| node.kind() == SyntaxKind::BLOCK_QUOTE)
        );
    }
}

#[test]
fn omits_unsupported_actions_and_current_style() {
    let mut server = TestLspServer::new();
    for (text, expected) in [
        ("| A | B |\n|---|---|\n| x |\n", 0),
        ("A     B\n----- -----\none   two\n", 3),
    ] {
        server.open_document("file:///table.qmd", text, "quarto");
        assert_eq!(actions(&server, "file:///table.qmd", 0, 1).len(), expected);
        server.close_document("file:///table.qmd");
    }
}

#[test]
fn round_trips_a_single_column_pipe_table_through_multiline() {
    let uri = "file:///table.qmd";
    let pipe = "| Header |\n| :----- |\n| Row #1 |\n| Row #2 |\n";
    let mut server = TestLspServer::new();
    server.open_document(uri, pipe, "quarto");
    let to_multiline = action_by_title(&server, uri, 0, "Convert to multiline table")
        .expect("convert the single-column pipe table to multiline");
    let multiline = apply(pipe, &to_multiline);

    server.close_document(uri);
    server.open_document(uri, &multiline, "quarto");
    let to_pipe = action_by_title(&server, uri, 1, "Convert to pipe table")
        .expect("convert the single-column multiline table to pipe");
    assert_eq!(apply(&multiline, &to_pipe), pipe);
}

#[test]
fn converts_simple_and_multiline_tables_to_pipe() {
    for source in [
        "A     B\n----- -----\none   two\n",
        "-------------\nA      B\n------ ------\none    two\nthree\n\n-------------\n",
        "----- -----\none   two\n----- -----\n",
    ] {
        let text = format!("Before 😀.\n\n{source}\n: Caption {{#tbl-id}}\n\nAfter.\n");
        let mut server = TestLspServer::new();
        server.open_document("file:///table.qmd", &text, "quarto");
        let line = text
            .lines()
            .position(|line| line.starts_with(": Caption"))
            .unwrap();
        let actions = actions(&server, "file:///table.qmd", line as u32, 3);
        assert_eq!(actions.len(), 3);
        let action = actions
            .iter()
            .find(|action| action.title == "Convert to pipe table")
            .unwrap();
        assert_eq!(action.kind, Some(CodeActionKind::REFACTOR_REWRITE));
        let result = apply(&text, action);
        assert!(result.starts_with("Before 😀.\n\n|"));
        assert!(result.ends_with("\n: Caption {#tbl-id}\n\nAfter.\n"));
        assert!(result.contains("two"));
        if source.contains("three") {
            assert!(result.contains("one three"));
        }
        let tree = panache_dev::parse(&result, None);
        assert_eq!(
            tree.descendants()
                .find_map(Table::cast)
                .unwrap()
                .syntax()
                .kind(),
            SyntaxKind::PIPE_TABLE
        );
    }
}

#[test]
fn pipe_conversion_preserves_nested_prefixes_crlf_and_final_newline() {
    let source = "A     B\n----- -----\n😀    界\n";
    let nested = source
        .lines()
        .map(|line| format!("  > {line}\r\n"))
        .collect::<String>();
    for text in [
        format!("- Item.\r\n\r\n{nested}\r\n- Sibling.\r\n"),
        source.trim_end().to_string(),
        format!(": Caption 😀 {{#tbl-id}}\n\n{source}"),
    ] {
        let mut server = TestLspServer::new();
        server.open_document("file:///table.qmd", &text, "quarto");
        let (line, content) = text
            .lines()
            .enumerate()
            .find(|(_, line)| line.contains("界"))
            .unwrap();
        let col = content[..content.find("界").unwrap()]
            .encode_utf16()
            .count();
        let action = actions(&server, "file:///table.qmd", line as u32, col as u32)
            .into_iter()
            .find(|action| action.title == "Convert to pipe table")
            .unwrap();
        let result = apply(&text, &action);
        assert_eq!(text.ends_with('\n'), result.ends_with('\n'));
        assert!(result.contains("😀"));
        assert!(result.contains("界"));
        if text.contains("\r\n") {
            assert!(result.contains("\r\n  > |"));
            assert!(result.ends_with("\r\n- Sibling.\r\n"));
            assert!(!result.replace("\r\n", "").contains('\n'));
        }
        if text.starts_with(": Caption") {
            assert!(result.starts_with(": Caption 😀 {#tbl-id}\n\n|"));
        }
    }
}

#[test]
fn pipe_conversion_reports_disabled_extension() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("panache.toml"),
        "flavor = \"pandoc\"\n[extensions]\npipe-tables = false\n",
    )
    .unwrap();
    let uri = Uri::from_file_path(dir.path().join("table.md")).unwrap();
    for disabled_support in [false, true] {
        let mut server = TestLspServer::new();
        if disabled_support {
            server.initialize_disabled_code_actions(
                Uri::from_file_path(dir.path()).unwrap().as_str(),
            );
        } else {
            server.initialize(Uri::from_file_path(dir.path()).unwrap().as_str());
        }
        server.open_document(
            uri.as_str(),
            "A     B\n----- -----\none   two\n",
            "markdown",
        );
        let action = actions(&server, uri.as_str(), 0, 1)
            .into_iter()
            .find(|action| action.title == "Convert to pipe table");
        if disabled_support {
            let action = action.unwrap();
            assert!(action.edit.is_none());
            assert!(
                action
                    .disabled
                    .unwrap()
                    .reason
                    .contains("extension is disabled")
            );
        } else {
            assert!(action.is_none());
        }
    }
}

#[test]
fn no_actions_for_selection_spanning_tables_or_cursor_outside() {
    let mut server = TestLspServer::new();
    let text = "| A | B |\n|---|---|\n| one | two |\n\n| C | D |\n|---|---|\n| three | four |\n";
    server.open_document("file:///table.qmd", text, "quarto");
    let response = server
        .get_code_actions("file:///table.qmd", 0, 0, 6, 0)
        .unwrap();
    assert!(response.iter().all(|action| !matches!(action, CodeActionOrCommand::CodeAction(action) if action.title.contains("table"))));
    assert!(actions(&server, "file:///table.qmd", 3, 0).is_empty());
}

#[test]
fn reports_unsupported_reasons_only_to_capable_clients() {
    let text = "| A | B |\n|---|---|\n| x |\n";
    let mut server = TestLspServer::new();
    server.initialize_disabled_code_actions("file:///workspace");
    server.open_document("file:///table.qmd", text, "quarto");
    let actions = actions(&server, "file:///table.qmd", 2, 1);
    assert_eq!(actions.len(), 3);
    for action in actions {
        assert!(action.edit.is_none());
        assert!(
            action
                .disabled
                .unwrap()
                .reason
                .contains("number of columns")
        );
    }
}

#[test]
fn reports_disabled_extensions_in_gfm() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("panache.toml"), "flavor = \"gfm\"\n").unwrap();
    let uri = Uri::from_file_path(dir.path().join("table.md")).unwrap();
    let mut server = TestLspServer::new();
    server.initialize_disabled_code_actions(Uri::from_file_path(dir.path()).unwrap().as_str());
    server.open_document(
        uri.as_str(),
        "| A | B |\n|---|---|\n| x | y |\n",
        "markdown",
    );
    let actions = actions(&server, uri.as_str(), 0, 2);
    assert_eq!(actions.len(), 3);
    for action in actions {
        assert!(action.edit.is_none());
        assert!(
            action
                .disabled
                .unwrap()
                .reason
                .contains("extension is disabled")
        );
    }
}

#[test]
fn converts_at_caption_and_document_boundaries() {
    let samples = [
        (
            ": Caption 😀 {#tbl-id}\n\n| A | B |\n|---|---|\n| one | two |\n",
            0,
            2,
        ),
        (
            "| A | B |\n|---|---|\n| one | two |\n\n: Caption 😀 {#tbl-id}",
            4,
            2,
        ),
        ("| A | B |\n|---|---|\n| one | two |", 0, 0),
    ];
    for (text, line, col) in samples {
        let mut server = TestLspServer::new();
        server.open_document("file:///table.qmd", text, "quarto");
        let actions = actions(&server, "file:///table.qmd", line, col);
        assert_eq!(actions.len(), 3, "{text}");
        for action in actions {
            let result = apply(text, &action);
            assert_eq!(result.ends_with('\n'), text.ends_with('\n'));
            if text.contains("Caption") {
                assert!(result.contains("Caption 😀 {#tbl-id}"));
            }
        }
    }
}

#[test]
fn keeps_tables_in_their_containers() {
    let samples = [
        "- Item.\n\n  | A | B |\n  |---|---|\n  | one | two |\n\n- Sibling.\n",
        "> | A | B |\n> |---|---|\n> | one | two |\n\nAfter.\n",
        "::: {.box}\n\n| A | B |\n|---|---|\n| one | two |\n\n:::\n",
        "[^note]:\n    | A | B |\n    |---|---|\n    | one | two |\n\nAfter.\n",
        "Term\n:   Description.\n\n    | A | B |\n    |---|---|\n    | one | two |\n\nAfter.\n",
        "- Item.\n\n  +-----+-----+\n  | A   | B   |\n  +=====+=====+\n  | one | two |\n  +-----+-----+\n\n- Sibling.\n",
        "> +-----+-----+\n> | A   | B   |\n> +=====+=====+\n> | one | two |\n> +-----+-----+\n\nAfter.\n",
        "::: {.box}\n\n+-----+-----+\n| A   | B   |\n+=====+=====+\n| one | two |\n+-----+-----+\n\n:::\n",
        "[^note]:\n    +-----+-----+\n    | A   | B   |\n    +=====+=====+\n    | one | two |\n    +-----+-----+\n\nAfter.\n",
        "Term\n:   Description.\n\n    +-----+-----+\n    | A   | B   |\n    +=====+=====+\n    | one | two |\n    +-----+-----+\n\nAfter.\n",
    ];
    for text in samples {
        let mut server = TestLspServer::new();
        server.open_document("file:///table.qmd", text, "quarto");
        let (line, content) = text
            .lines()
            .enumerate()
            .find(|(_, line)| line.contains("one"))
            .unwrap();
        let actions = actions(
            &server,
            "file:///table.qmd",
            line as u32,
            content.find("one").unwrap() as u32,
        );
        assert_eq!(actions.len(), 3, "{text}");
        for action in actions {
            let result = apply(text, &action);
            let original = panache_dev::parse(text, None);
            let parsed = panache_dev::parse(&result, None);
            let parent_kinds = |tree: &panache_dev::syntax::SyntaxNode| {
                tree.descendants()
                    .find_map(Table::cast)
                    .unwrap()
                    .syntax()
                    .ancestors()
                    .skip(1)
                    .map(|node| node.kind())
                    .collect::<Vec<_>>()
            };
            assert_eq!(parent_kinds(&original), parent_kinds(&parsed), "{result}");
        }
    }
}

#[test]
fn converts_grid_at_captions_preserving_crlf_and_document_boundaries() {
    let grid = "+-----+-----+\n| A   | B   |\n+=====+=====+\n| 😀  | 界  |\n+-----+-----+\n";
    for text in [
        format!(": Caption 😀 {{#tbl-id}}\n\n{grid}"),
        format!("Before.\n\n{grid}\n: Caption 😀 {{#tbl-id}}"),
    ] {
        let text = text.replace('\n', "\r\n");
        let line = text
            .lines()
            .position(|line| line.starts_with(": Caption"))
            .unwrap() as u32;
        let mut server = TestLspServer::new();
        server.open_document("file:///table.qmd", &text, "quarto");
        let actions = actions(&server, "file:///table.qmd", line, 12);
        assert_eq!(actions.len(), 3);
        assert!(
            actions
                .iter()
                .all(|action| action.title != "Convert to grid table")
        );
        for action in actions {
            let output = apply(&text, &action);
            assert_eq!(output.ends_with('\n'), text.ends_with('\n'));
            assert!(!output.replace("\r\n", "").contains('\n'));
            assert!(output.contains(": Caption 😀 {#tbl-id}"));
            assert!(output.contains('😀') && output.contains('界'));
            assert_eq!(
                output.starts_with(": Caption"),
                text.starts_with(": Caption")
            );
        }
    }
}

#[test]
fn reports_grid_restrictions_only_to_capable_clients() {
    for supported in [false, true] {
        let mut server = TestLspServer::new();
        if supported {
            server.initialize_disabled_code_actions("file:///workspace");
        }
        for (source, reason) in [
            (
                "+-------+\n| A B   |\n+===+===+\n| x | y |\n+---+---+\n",
                "merged cells",
            ),
            (
                "+--------+\n| A      |\n+========+\n| - item |\n+--------+\n",
                "block structure",
            ),
            (
                "+---+\n| A |\n+===+\n| x |\n+===+\n| f |\n+---+\n",
                "footers",
            ),
        ] {
            server.open_document("file:///table.qmd", source, "quarto");
            let actions = actions(&server, "file:///table.qmd", 0, 1);
            assert_eq!(actions.len(), if supported { 3 } else { 0 });
            for action in actions {
                assert!(action.edit.is_none());
                assert!(action.disabled.unwrap().reason.contains(reason));
            }
            server.close_document("file:///table.qmd");
        }
    }
}

#[test]
fn grid_conversion_honors_document_width_without_table_indent() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("panache.toml"),
        "[format]\nline-width = 24\ntable-indent = 3\n",
    )
    .unwrap();
    let uri = Uri::from_file_path(dir.path().join("table.qmd")).unwrap();
    let mut server = TestLspServer::new();
    server.initialize(Uri::from_file_path(dir.path()).unwrap().as_str());
    let text = "| A | B |\n|---|---|\n| one two three four five | six seven eight nine ten |\n";
    server.open_document(uri.as_str(), text, "quarto");
    let action = actions(&server, uri.as_str(), 0, 1)
        .into_iter()
        .find(|action| action.title == "Convert to grid table")
        .unwrap();
    let output = apply(text, &action);
    assert_eq!(output.lines().next().unwrap().len(), 24);
    assert!(output.lines().all(|line| line.len() <= 24));
}

#[test]
fn offers_grid_conversion_for_joined_emoji() {
    let mut server = TestLspServer::new();
    let source = "| A | B |\n|---|---|\n| 👩‍💻 | ok |\n";
    server.open_document("file:///table.qmd", source, "quarto");
    let action = actions(&server, "file:///table.qmd", 2, 4)
        .into_iter()
        .find(|action| action.title == "Convert to grid table")
        .expect("grid conversion should be available");
    assert!(action.disabled.is_none());
    let output = apply(source, &action);
    assert!(output.contains("| 👩‍💻 | ok |"));
    assert_eq!(panache_dev::format(&output, None, None), output);
}

#[test]
fn honors_code_action_kind_filter() {
    let mut server = TestLspServer::new();
    server.open_document(
        "file:///table.qmd",
        "| A | B |\n|---|---|\n| x | y |\n",
        "quarto",
    );
    for (kind, expected) in [
        (CodeActionKind::QUICKFIX, 0),
        (CodeActionKind::REFACTOR, 3),
        (CodeActionKind::REFACTOR_REWRITE, 3),
    ] {
        let response = server
            .get_code_actions_with_context(
                "file:///table.qmd",
                Range::default(),
                CodeActionContext {
                    diagnostics: vec![],
                    only: Some(vec![kind]),
                    trigger_kind: None,
                },
            )
            .unwrap();
        assert_eq!(response.iter().filter(|action| matches!(action, CodeActionOrCommand::CodeAction(action) if action.title.contains("table"))).count(), expected);
    }
}

#[test]
fn declines_marker_line_layouts_that_cannot_preserve_the_container() {
    let mut server = TestLspServer::new();
    server.initialize_disabled_code_actions("file:///workspace");
    let text = "- | A | B |\n  |---|---|\n  | one | two |\n\n- Sibling.\n";
    server.open_document("file:///table.qmd", text, "quarto");
    let actions = actions(&server, "file:///table.qmd", 0, 4);
    assert_eq!(actions.len(), 3);
    for action in actions {
        if action.title == "Convert to grid table" {
            let output = apply(text, &action);
            assert!(output.starts_with("- +"));
            assert!(output.ends_with("\n- Sibling.\n"));
        } else {
            assert!(action.edit.is_none());
            assert!(action.disabled.unwrap().reason.contains("container"));
        }
    }
}
