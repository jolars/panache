//! Tests for diagnostic workflows (linting + code actions).

use super::helpers::*;
use lsp_types::*;
use std::fs;
use std::time::Duration;
use tempfile::TempDir;

#[test]
fn excluded_files_do_not_publish_diagnostics_and_clear_after_config_reload() {
    let dir = TempDir::new().unwrap();
    fs::create_dir_all(dir.path().join(".git")).unwrap();
    let config = dir.path().join("panache.toml");
    fs::write(&config, "").unwrap();
    let excluded = Uri::from_file_path(dir.path().join("notes.md")).unwrap();
    let included = Uri::from_file_path(dir.path().join("chapter.qmd")).unwrap();
    let root = Uri::from_file_path(dir.path()).unwrap();
    let text = "# H1\n\n### H3 skip\n";

    let mut server = TestLspServer::new();
    server.initialize(root.as_str());
    server.open_document(excluded.as_str(), text, "markdown");
    server.open_document(included.as_str(), text, "quarto");
    server.pump(Duration::from_secs(5));
    let initial = server.drain_all_publish_diagnostics();
    assert!(
        initial
            .iter()
            .any(|p| p.uri == excluded && !p.diagnostics.is_empty())
    );

    fs::write(&config, "exclude = [\"*.md\"]\n").unwrap();
    server.did_change_configuration(serde_json::Value::Null);
    server.pump(Duration::from_secs(5));
    let updated = server.drain_all_publish_diagnostics();
    assert!(
        updated
            .iter()
            .any(|p| p.uri == excluded && p.diagnostics.is_empty())
    );
    assert!(
        !updated
            .iter()
            .any(|p| p.uri == excluded && !p.diagnostics.is_empty())
    );
    assert!(server.get_symbols(excluded.as_str()).is_some());

    fs::write(&config, "").unwrap();
    server.did_change_configuration(serde_json::Value::Null);
    server.pump(Duration::from_secs(5));
    let restored = server.drain_all_publish_diagnostics();
    assert!(
        restored
            .iter()
            .any(|p| p.uri == excluded && !p.diagnostics.is_empty())
    );
}

#[test]
fn include_execution_discovers_parent_configuration_for_open_markdown_partial() {
    if which::which("arity").is_err() {
        return;
    }
    let dir = tempfile::TempDir::new().unwrap();
    std::fs::create_dir(dir.path().join("partials")).unwrap();
    std::fs::write(
        dir.path().join("panache.toml"),
        "[linters]\nr = \"arity\"\n",
    )
    .unwrap();
    std::fs::write(dir.path().join("partials/panache.toml"), "").unwrap();
    std::fs::write(
        dir.path().join("_quarto.yml"),
        "project:\n  type: default\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("parent.qmd"),
        "{{< include partials/_child.md >}}\n",
    )
    .unwrap();
    let child_path = dir.path().join("partials/_child.md");
    let child = "`r any(is.na(NA))`\n";
    std::fs::write(&child_path, child).unwrap();
    let uri = Uri::from_file_path(&child_path).unwrap().to_string();
    let mut server = TestLspServer::new();
    server.initialize(Uri::from_file_path(dir.path()).unwrap().as_str());
    server.open_document(&uri, child, "markdown");
    server.pump(Duration::from_secs(5));
    let publications = server.drain_publish_diagnostics(&uri);
    assert!(
        publications
            .last()
            .unwrap()
            .diagnostics
            .iter()
            .any(|diagnostic| {
                diagnostic.code == Some(NumberOrString::String("any-is-na".into()))
            })
    );
    let actions = server.get_code_actions(&uri, 0, 0, 1, 0).unwrap();
    assert!(actions.iter().any(|action| matches!(action,
        CodeActionOrCommand::CodeAction(action) if action.title.contains("anyNA")
    )));
}

#[test]
fn include_execution_publishes_on_source_and_uses_parent_for_actions() {
    if which::which("arity").is_err() {
        return;
    }
    let dir = tempfile::TempDir::new().unwrap();
    std::fs::write(
        dir.path().join("panache.toml"),
        "[linters]\nr = \"arity\"\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("_quarto.yml"),
        "project:\n  type: default\n",
    )
    .unwrap();
    let parent_path = dir.path().join("parent.qmd");
    let child_path = dir.path().join("_child.qmd");
    let parent =
        "{{< include _child.qmd >}}\n\n```{r}\n#| label: use\nprint(included_value)\n```\n";
    let child = "```{r}\n#| label: binding\nincluded_value <- 42\n```\n\n🦀 `r any(is.na(NA))`\n";
    std::fs::write(&parent_path, parent).unwrap();
    std::fs::write(&child_path, child).unwrap();
    let parent_uri = Uri::from_file_path(&parent_path).unwrap().to_string();
    let child_uri = Uri::from_file_path(&child_path).unwrap().to_string();
    let mut server = TestLspServer::new();
    server.initialize(Uri::from_file_path(dir.path()).unwrap().as_str());
    server.open_document(&parent_uri, parent, "quarto");
    server.pump(Duration::from_secs(5));
    let pubs = server.drain_all_publish_diagnostics();
    let parent_diagnostics = &pubs
        .iter()
        .find(|p| p.uri.as_str() == parent_uri)
        .unwrap()
        .diagnostics;
    assert!(
        parent_diagnostics
            .iter()
            .all(|d| d.code != Some(NumberOrString::String("undefined-symbol".into())))
    );
    let diagnostics = &pubs
        .iter()
        .find(|p| p.uri.as_str() == child_uri)
        .expect("unopened include diagnostic")
        .diagnostics;
    assert!(
        diagnostics
            .iter()
            .all(|d| d.code != Some(NumberOrString::String("unused-binding".into())))
    );
    let diagnostic = diagnostics
        .iter()
        .find(|d| d.code == Some(NumberOrString::String("any-is-na".into())))
        .unwrap();
    let range = Range::new(Position::new(5, 6), Position::new(5, 20));
    assert_eq!(diagnostic.range, range);
    server.open_document(&child_uri, child, "quarto");
    server.pump(Duration::from_secs(5));
    let actions = server.get_code_actions(&child_uri, 0, 0, 6, 0).unwrap();
    let edits: Vec<_> = actions
        .iter()
        .filter_map(|action| match action {
            CodeActionOrCommand::CodeAction(action) => action.edit.as_ref(),
            _ => None,
        })
        .flat_map(|edit| edit.changes.iter().flat_map(|changes| changes.iter()))
        .collect();
    assert!(edits.iter().all(|(uri, _)| uri.as_str() == child_uri));
    assert!(
        edits
            .iter()
            .flat_map(|(_, edits)| edits.iter())
            .any(|edit| edit.range == range && edit.new_text == "anyNA(NA)")
    );
    assert!(
        !edits
            .iter()
            .flat_map(|(_, edits)| edits.iter())
            .any(|edit| edit.range.start.line == 2)
    );
}

#[test]
fn include_execution_respects_buffers_and_refreshes_after_watcher_events() {
    if which::which("arity").is_err() {
        return;
    }
    let dir = tempfile::TempDir::new().unwrap();
    std::fs::write(
        dir.path().join("panache.toml"),
        "[linters]\nr = \"arity\"\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("_quarto.yml"),
        "project:\n  type: default\n",
    )
    .unwrap();
    let parent_path = dir.path().join("parent.qmd");
    let child_path = dir.path().join("_child.qmd");
    let parent = "{{< include _child.qmd >}}\n\n`r included_value`\n";
    let binding = "```{r}\n#| label: binding\nincluded_value <- 42\n```\n";
    std::fs::write(&parent_path, parent).unwrap();
    std::fs::write(&child_path, "No binding on disk.\n").unwrap();
    let parent_uri = Uri::from_file_path(&parent_path).unwrap().to_string();
    let child_uri = Uri::from_file_path(&child_path).unwrap().to_string();
    let mut server = TestLspServer::new();
    server.initialize_pull(Uri::from_file_path(dir.path()).unwrap().as_str());
    server.open_document(&parent_uri, parent, "quarto");
    server.open_document(&child_uri, binding, "quarto");
    server.pump(Duration::from_secs(5));
    server.did_change_watched_files(vec![FileEvent {
        uri: child_uri.parse().unwrap(),
        typ: FileChangeType::CHANGED,
    }]);
    server.pump(Duration::from_secs(5));
    let codes = |report: DocumentDiagnosticReportResult| -> Vec<String> {
        let DocumentDiagnosticReportResult::Report(DocumentDiagnosticReport::Full(report)) = report
        else {
            panic!("full report")
        };
        report
            .full_document_diagnostic_report
            .items
            .into_iter()
            .filter_map(|d| match d.code {
                Some(NumberOrString::String(code)) => Some(code),
                _ => None,
            })
            .collect()
    };
    assert!(
        !codes(server.document_diagnostic(&parent_uri, None)).contains(&"undefined-symbol".into())
    );
    server.edit_document(
        &parent_uri,
        vec![full_document_change("{{< include _child.qmd >}}\n")],
    );
    server.save_document(&parent_uri);
    server.pump(Duration::from_secs(5));
    assert!(codes(server.document_diagnostic(&child_uri, None)).contains(&"unused-binding".into()));
    server.edit_document(&parent_uri, vec![full_document_change(parent)]);
    server.save_document(&parent_uri);
    server.pump(Duration::from_secs(5));
    assert!(
        !codes(server.document_diagnostic(&child_uri, None)).contains(&"unused-binding".into())
    );
    server.close_document(&child_uri);
    server.save_document(&parent_uri);
    server.pump(Duration::from_secs(5));
    assert!(
        codes(server.document_diagnostic(&parent_uri, None)).contains(&"undefined-symbol".into())
    );
    std::fs::write(&child_path, binding).unwrap();
    server.did_change_watched_files(vec![FileEvent {
        uri: child_uri.parse().unwrap(),
        typ: FileChangeType::CHANGED,
    }]);
    server.pump(Duration::from_secs(5));
    assert!(
        !codes(server.document_diagnostic(&parent_uri, None)).contains(&"undefined-symbol".into())
    );
    std::fs::remove_file(&child_path).unwrap();
    server.did_change_watched_files(vec![FileEvent {
        uri: child_uri.parse().unwrap(),
        typ: FileChangeType::DELETED,
    }]);
    server.pump(Duration::from_secs(5));
    let missing = codes(server.document_diagnostic(&parent_uri, None));
    assert!(missing.contains(&"include-not-found".into()));
    assert!(!missing.contains(&"undefined-symbol".into()));
    std::fs::write(&child_path, binding).unwrap();
    server.did_change_watched_files(vec![FileEvent {
        uri: child_uri.parse().unwrap(),
        typ: FileChangeType::CREATED,
    }]);
    server.pump(Duration::from_secs(5));
    assert!(
        !codes(server.document_diagnostic(&parent_uri, None)).contains(&"include-not-found".into())
    );
}

#[test]
fn inline_execution_diagnostics_and_actions_use_utf16_positions() {
    if which::which("arity").is_err() {
        eprintln!("Skipping inline R LSP test: arity is not installed");
        return;
    }
    let dir = tempfile::TempDir::new().unwrap();
    std::fs::write(
        dir.path().join("panache.toml"),
        "[linters]\nr = \"arity\"\n",
    )
    .unwrap();
    let path = dir.path().join("inline.qmd");
    let source = "```{r}\n#| label: setup\nx <- 42\n```\n\n🦀 `r x` and `{r} any(is.na(NA))`.\n";
    std::fs::write(&path, source).unwrap();
    let uri = Uri::from_file_path(&path).unwrap().to_string();
    let mut server = TestLspServer::new();
    server.initialize(Uri::from_file_path(dir.path()).unwrap().as_str());
    server.open_document(&uri, source, "quarto");
    server.save_document(&uri);
    server.pump(Duration::from_secs(5));
    let publications = server.drain_publish_diagnostics(&uri);
    let diagnostics = &publications
        .last()
        .expect("published diagnostics")
        .diagnostics;
    assert!(
        !diagnostics
            .iter()
            .any(|diag| diag.code == Some(NumberOrString::String("unused-binding".into())))
    );
    let diagnostic = diagnostics
        .iter()
        .find(|diag| diag.code == Some(NumberOrString::String("any-is-na".into())))
        .expect("external inline diagnostic");
    let line = source.lines().nth(5).unwrap();
    let start = line[..line.find("any(is.na(NA))").unwrap()]
        .encode_utf16()
        .count() as u32;
    let end = start + "any(is.na(NA))".len() as u32;
    let expected = Range::new(Position::new(5, start), Position::new(5, end));
    assert_eq!(diagnostic.range, expected);

    let actions = server.get_code_actions(&uri, 5, start, 5, end).unwrap();
    let edit = actions
        .iter()
        .filter_map(|action| match action {
            CodeActionOrCommand::CodeAction(action) => action.edit.as_ref(),
            _ => None,
        })
        .flat_map(|edit| {
            edit.changes
                .iter()
                .flat_map(|changes| changes.values().flatten())
        })
        .find(|edit| edit.new_text == "anyNA(NA)")
        .expect("inline quick fix");
    assert_eq!(edit.range, expected);
}

#[test]
fn quarto_displayed_bindings_stay_out_of_execution_after_save_and_edit() {
    if which::which("arity").is_err() {
        return;
    }
    let dir = tempfile::TempDir::new().unwrap();
    std::fs::write(
        dir.path().join("panache.toml"),
        "[linters]\nr = \"arity\"\n",
    )
    .unwrap();
    let path = dir.path().join("examples.qmd");
    let source = concat!(
        "```r\nx <- 1\n```\n\n",
        "```{r}\n#| label: example\n#| eval: false\ny <- 1\nprint(example_only)\n```\n\n",
        "```{r}\n#| label: run\nprint(x)\nprint(y)\n```\n",
    );
    std::fs::write(&path, source).unwrap();
    let uri = Uri::from_file_path(&path).unwrap().to_string();
    let mut server = TestLspServer::new();
    server.initialize(Uri::from_file_path(dir.path()).unwrap().as_str());
    server.open_document(&uri, source, "quarto");
    for (version, text, expected_lines) in [
        (1, source.to_string(), vec![13, 14]),
        (2, source.replace("eval: false", "eval: true"), vec![8, 13]),
    ] {
        if version > 1 {
            server.edit_document(&uri, vec![full_document_change(&text)]);
        }
        server.save_document(&uri);
        server.pump(Duration::from_secs(5));
        let publications = server.drain_publish_diagnostics(&uri);
        let diagnostics = &publications
            .last()
            .expect("published diagnostics")
            .diagnostics;
        let missing_lines: Vec<_> = diagnostics
            .iter()
            .filter(|d| d.code == Some(NumberOrString::String("undefined-symbol".into())))
            .map(|d| d.range.start.line)
            .collect();
        assert_eq!(missing_lines, expected_lines, "{diagnostics:#?}");
    }
}

#[test]
fn test_diagnostics_on_heading_hierarchy_issue() {
    let mut server = TestLspServer::new();

    // Open a document with heading hierarchy issue (h1 → h3 skip)
    let content = "# Heading 1\n\n### Heading 3\n\nContent.";
    server.open_document("file:///test.qmd", content, "quarto");

    // Note: Diagnostics are published via client.publish_diagnostics()
    // which we can't easily capture in this test setup.
    // For now, we'll test code actions which are request/response.

    // Request code actions for the h3 line
    let code_actions = server.get_code_actions(
        "file:///test.qmd",
        0, // Whole document range to include full diagnostic span
        0,
        4,
        99,
    );

    // Should have a quick fix for heading hierarchy
    assert!(code_actions.is_some());
    let actions = code_actions.unwrap();

    // Find the heading hierarchy fix
    let fix = actions.iter().find(|action| {
        if let CodeActionOrCommand::CodeAction(ca) = action {
            ca.title.contains("heading")
        } else {
            false
        }
    });

    assert!(fix.is_some(), "Should have heading hierarchy fix");
}

/// Opening several documents back-to-back issues a salsa write per open, each
/// resetting the single workspace settle timer. When the burst quiesces, one
/// settle pass re-lints every open document over a single snapshot, so every
/// document gets diagnostics regardless of which writes cancelled which in-flight
/// reads during the burst.
#[test]
fn test_back_to_back_opens_all_get_diagnostics() {
    let mut server = TestLspServer::new();
    server.initialize("file:///workspace");

    // Open several violating docs without pumping in between, so later opens'
    // salsa writes race the earlier opens' lints.
    let uris: Vec<String> = (0..5)
        .map(|i| format!("file:///workspace/doc{i}.qmd"))
        .collect();
    for uri in &uris {
        server.open_document(uri, "# H1\n\n### H3 skip\n", "quarto");
    }
    server.pump(Duration::from_secs(5));

    // Drain once: `drain_publish_diagnostics` consumes all client messages, so a
    // per-URI loop would only see the first URI's publishes.
    let all = server.drain_all_publish_diagnostics();
    for uri in &uris {
        let target: Uri = uri.parse().unwrap();
        let publishes: Vec<_> = all.iter().filter(|p| p.uri == target).collect();
        assert!(
            publishes
                .iter()
                .any(|p| p.diagnostics.iter().any(|d| matches!(
                    d.code.as_ref(),
                    Some(NumberOrString::String(s)) if s == "heading-hierarchy"
                ))),
            "every back-to-back-opened document should receive diagnostics; {uri} did not"
        );
    }
}

#[test]
fn test_did_change_publishes_diagnostics_to_client() {
    let mut server = TestLspServer::new();
    server.initialize("file:///workspace");
    let uri = "file:///workspace/doc.qmd";

    // Open a clean document and drain the immediate did_open publish so it
    // doesn't pollute the assertion below.
    server.open_document(uri, "# H1\n", "quarto");
    server.pump(Duration::from_secs(2));
    server.drain_client_messages();

    // Edit to introduce a heading hierarchy violation; lint is debounced.
    server.edit_document(uri, vec![full_document_change("# H1\n\n### H3 skip\n")]);
    server.pump(Duration::from_secs(2));

    let publishes = server.drain_publish_diagnostics(uri);
    assert!(
        !publishes.is_empty(),
        "expected at least one publishDiagnostics from debounced did_change"
    );
    let diags = &publishes
        .last()
        .expect("publishes is non-empty per assertion above")
        .diagnostics;
    assert!(
        diags.iter().any(|d| matches!(
            d.code.as_ref(),
            Some(NumberOrString::String(s)) if s == "heading-hierarchy"
        )),
        "expected heading-hierarchy diagnostic in published list, got: {diags:?}"
    );
}

#[test]
fn test_bibliography_load_error_span_updates_after_ranged_edit() {
    // Needs the incremental flag on; the environment override can force it
    // off for a flag-off suite run.
    if incremental_parsing_forced_off() {
        return;
    }
    let mut server = TestLspServer::new();
    server.initialize_with_options(
        "file:///workspace",
        Some(serde_json::json!({
            "panache": { "experimental": { "incrementalParsing": true } }
        })),
    );
    assert!(
        server.experimental_incremental_parsing_enabled(),
        "incremental parsing should be enabled for this test"
    );
    let uri = "file:///workspace/doc.qmd";

    let with_r = "---\nbibliography: references.bib\n---\n\nSee [@known].\n";
    let without_r = "---\nbibliography: eferences.bib\n---\n\nSee [@known].\n";

    let load_error_span = |params: &PublishDiagnosticsParams, text: &str| -> Option<String> {
        let diag = params.diagnostics.iter().find(|d| {
            matches!(&d.code, Some(NumberOrString::String(s)) if s == "bibliography-load-error")
        })?;
        let line = text.lines().nth(diag.range.start.line as usize)?;
        let start = diag.range.start.character as usize;
        let end = diag.range.end.character as usize;
        Some(line.get(start..end)?.to_string())
    };

    // The leading `r` of `references` sits at character 14 of line 1
    // (`bibliography: ` is 14 chars).
    let delete_r = TextDocumentContentChangeEvent {
        range: Some(Range {
            start: Position {
                line: 1,
                character: 14,
            },
            end: Position {
                line: 1,
                character: 15,
            },
        }),
        range_length: None,
        text: String::new(),
    };
    let insert_r = TextDocumentContentChangeEvent {
        range: Some(Range {
            start: Position {
                line: 1,
                character: 14,
            },
            end: Position {
                line: 1,
                character: 14,
            },
        }),
        range_length: None,
        text: "r".to_string(),
    };

    server.open_document(uri, with_r, "quarto");
    server.pump(Duration::from_secs(2));
    let publishes = server.drain_publish_diagnostics(uri);
    assert_eq!(
        publishes.last().and_then(|p| load_error_span(p, with_r)),
        Some("references.bib".to_string()),
    );

    server.edit_document(uri, vec![delete_r]);
    server.pump(Duration::from_secs(2));
    let publishes = server.drain_publish_diagnostics(uri);
    assert_eq!(
        publishes.last().and_then(|p| load_error_span(p, without_r)),
        Some("eferences.bib".to_string()),
    );

    server.edit_document(uri, vec![insert_r]);
    server.pump(Duration::from_secs(2));
    let publishes = server.drain_publish_diagnostics(uri);
    assert_eq!(
        publishes.last().and_then(|p| load_error_span(p, with_r)),
        Some("references.bib".to_string()),
        "span must update back to the full value after restoring the path via a ranged edit"
    );
}

#[test]
fn test_bibliography_load_error_clears_after_restoring_existing_path() {
    use std::fs;
    use tempfile::TempDir;

    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    fs::create_dir_all(root.join(".git")).unwrap();
    // The bibliography exists on disk, so a valid path produces NO load error.
    fs::write(
        root.join("references.bib"),
        "@article{known,\n  title = {K}\n}\n",
    )
    .unwrap();

    let doc_path = root.join("doc.qmd");
    let doc_uri = lsp_types::Uri::from_file_path(&doc_path).expect("doc uri");
    let root_uri = lsp_types::Uri::from_file_path(root).expect("root uri");

    let mut server = TestLspServer::new();
    server.initialize(root_uri.as_str());
    let uri = doc_uri.as_str();

    let with_r = "---\nbibliography: references.bib\n---\n\nSee [@known].\n";

    let has_load_error = |params: &PublishDiagnosticsParams| -> bool {
        params.diagnostics.iter().any(|d| {
            matches!(&d.code, Some(NumberOrString::String(s)) if s == "bibliography-load-error")
        })
    };

    let delete_r = TextDocumentContentChangeEvent {
        range: Some(Range {
            start: Position {
                line: 1,
                character: 14,
            },
            end: Position {
                line: 1,
                character: 15,
            },
        }),
        range_length: None,
        text: String::new(),
    };
    let insert_r = TextDocumentContentChangeEvent {
        range: Some(Range {
            start: Position {
                line: 1,
                character: 14,
            },
            end: Position {
                line: 1,
                character: 14,
            },
        }),
        range_length: None,
        text: "r".to_string(),
    };

    server.open_document(uri, with_r, "quarto");
    server.pump(Duration::from_secs(2));
    let publishes = server.drain_publish_diagnostics(uri);
    assert!(
        !publishes.last().is_some_and(has_load_error),
        "existing bibliography must not produce a load error, got: {:?}",
        publishes.last().map(|p| &p.diagnostics)
    );

    // Erase the leading `r` -> eferences.bib (missing) -> load error appears.
    server.edit_document(uri, vec![delete_r]);
    server.pump(Duration::from_secs(2));
    let publishes = server.drain_publish_diagnostics(uri);
    assert!(
        publishes.last().is_some_and(has_load_error),
        "missing bibliography must produce a load error"
    );

    // Restore the `r` -> references.bib (exists again) -> load error must clear.
    server.edit_document(uri, vec![insert_r]);
    server.pump(Duration::from_secs(2));
    let publishes = server.drain_publish_diagnostics(uri);
    assert!(
        publishes.last().is_some(),
        "restoring the path must trigger a fresh publish that clears the error"
    );
    assert!(
        !publishes.last().is_some_and(has_load_error),
        "load error must clear after restoring an existing bibliography path, got: {:?}",
        publishes.last().map(|p| &p.diagnostics)
    );
}

#[test]
fn test_code_actions_filter_quickfixes_to_requested_range() {
    let mut server = TestLspServer::new();
    let content = "# Heading 1\n\n### Heading 3\n\nContent.\n";
    server.open_document("file:///test.qmd", content, "quarto");

    let code_actions = server
        .get_code_actions(
            "file:///test.qmd",
            0, // Request only first line range
            0,
            0,
            20,
        )
        .expect("code actions response");

    let has_heading_fix = code_actions.iter().any(|action| {
        if let CodeActionOrCommand::CodeAction(ca) = action {
            ca.title.contains("heading")
        } else {
            false
        }
    });

    assert!(
        !has_heading_fix,
        "Heading hierarchy quickfix should not appear outside requested range"
    );
}

#[test]
fn test_code_actions_require_diagnostic_to_be_fully_within_requested_range() {
    let mut server = TestLspServer::new();
    let content = "# Heading 1\n\n### Heading 3\n\nContent.\n";
    server.open_document("file:///test.qmd", content, "quarto");

    // This range intersects the heading diagnostic line but does not fully contain
    // the full heading range.
    let code_actions = server
        .get_code_actions(
            "file:///test.qmd",
            2, // "### Heading 3"
            0,
            2,
            1, // very narrow range
        )
        .expect("code actions response");

    let has_heading_fix = code_actions.iter().any(|action| {
        if let CodeActionOrCommand::CodeAction(ca) = action {
            ca.title.contains("heading")
        } else {
            false
        }
    });

    assert!(
        !has_heading_fix,
        "Quickfix should not be offered when request only partially overlaps diagnostic range"
    );
}

#[test]
fn test_code_actions_offer_quickfix_for_cursor_inside_diagnostic() {
    let mut server = TestLspServer::new();
    let content = "# Heading 1\n\n### Heading 3\n\nContent.\n";
    server.open_document("file:///test.qmd", content, "quarto");

    let code_actions = server
        .get_code_actions(
            "file:///test.qmd",
            2, // "### Heading 3"
            2, // cursor inside heading text
            2,
            2, // zero-width LSP cursor range
        )
        .expect("code actions response");

    let has_heading_fix = code_actions.iter().any(|action| {
        if let CodeActionOrCommand::CodeAction(ca) = action {
            ca.title.contains("heading")
        } else {
            false
        }
    });

    assert!(
        has_heading_fix,
        "Quickfix should be offered when cursor is inside diagnostic range"
    );
}

#[test]
fn test_code_actions_offer_source_fix_all_for_fixable_diagnostics() {
    let mut server = TestLspServer::new();
    let content = "# Heading 1\n\n### Heading 3\n\nContent.\n";
    server.open_document("file:///test.qmd", content, "quarto");

    let code_actions = server
        .get_code_actions("file:///test.qmd", 0, 0, 4, 99)
        .expect("code actions response");

    let fix_all = code_actions.iter().find_map(|action| {
        if let CodeActionOrCommand::CodeAction(ca) = action
            && ca.kind == Some(CodeActionKind::SOURCE_FIX_ALL)
        {
            return Some(ca);
        }
        None
    });
    let fix_all = fix_all.expect("expected source.fixAll code action");

    let edits = fix_all
        .edit
        .as_ref()
        .and_then(|edit| edit.changes.as_ref())
        .and_then(|changes| changes.get(&"file:///test.qmd".parse::<Uri>().expect("uri")))
        .expect("source.fixAll workspace edits");
    assert!(
        !edits.is_empty(),
        "source.fixAll should include at least one text edit"
    );
}

/// Saving a document in a multi-file include graph drives
/// `relint_with_dependents`, which reads `project_graph` (and the lint plan) on
/// *cloned* salsa handles with the global lock released, then performs
/// `ensure_file_text_cached` writes for the tracked include paths. This guards
/// that the cloned-handle read path stays live: the save completes (the timeout
/// catches any hang from a read handle outliving a write) without panicking, and
/// the parent's built-in lint plan still resolves afterwards.
#[test]
fn test_save_in_include_graph_completes_and_resolves_diagnostics() {
    let temp_dir = tempfile::TempDir::new().unwrap();
    let root = temp_dir.path();
    let parent_path = root.join("parent.qmd");
    let child_path = root.join("child.qmd");

    std::fs::write(&child_path, "# Child Heading\n\n### Skipped Level\n").unwrap();
    std::fs::write(
        &parent_path,
        "{{< include child.qmd >}}\n\n# Parent Heading\n",
    )
    .unwrap();

    let mut server = TestLspServer::new();
    let root_uri = Uri::from_file_path(root).unwrap().to_string();
    server.initialize(&root_uri);

    let parent_uri = Uri::from_file_path(&parent_path).unwrap().to_string();
    server.open_document(
        &parent_uri,
        &std::fs::read_to_string(&parent_path).unwrap(),
        "quarto",
    );

    // `did_save` dispatches the relint synchronously on the main thread; with a
    // single-threaded sync model there is no read/write handle deadlock to guard.
    server.save_document(&parent_uri);

    assert!(
        server.get_built_in_diagnostics(&parent_uri).is_some(),
        "built-in diagnostics should still resolve after the save"
    );
}

#[test]
fn test_code_actions_do_not_offer_source_fix_all_without_fixes() {
    let mut server = TestLspServer::new();
    let content = "# Heading 1\n\n## Heading 2\n\nContent.\n";
    server.open_document("file:///test.qmd", content, "quarto");

    let code_actions = server
        .get_code_actions("file:///test.qmd", 0, 0, 4, 99)
        .expect("code actions response");

    let has_fix_all = code_actions.iter().any(|action| {
        if let CodeActionOrCommand::CodeAction(ca) = action {
            ca.kind == Some(CodeActionKind::SOURCE_FIX_ALL)
        } else {
            false
        }
    });
    assert!(
        !has_fix_all,
        "source.fixAll should not be offered when there are no fixable diagnostics"
    );
}

#[test]
fn test_code_actions_at_eof_after_crlf_raw_tex() {
    let mut server = TestLspServer::new();
    let uri = "file:///test.qmd";
    let content =
        "---\r\ntitle: Test\r\n---\r\n\r\n\\newcommand{\\ran}{\\operatorname{ran}}\r\n\r\nHi.\r\n";
    server.open_document(uri, content, "quarto");

    server
        .get_code_actions(uri, 7, 0, 7, 0)
        .expect("code actions response");
}

#[test]
fn test_code_actions_no_refactors_inside_yaml_frontmatter() {
    let mut server = TestLspServer::new();
    let content = "---\ntitle: Report\nlist:\n  - a\n  - b\n---\n\nBody.\n";
    server.open_document("file:///test.qmd", content, "quarto");

    let code_actions = server
        .get_code_actions(
            "file:///test.qmd",
            3, // inside frontmatter list item
            2,
            3,
            8,
        )
        .expect("code actions response");

    let has_refactor = code_actions.iter().any(|action| {
        if let CodeActionOrCommand::CodeAction(ca) = action {
            ca.kind
                .as_ref()
                .is_some_and(|kind| *kind == CodeActionKind::REFACTOR)
        } else {
            false
        }
    });
    assert!(
        !has_refactor,
        "Refactor code actions should not be offered inside YAML frontmatter"
    );
}

#[test]
fn test_hashpipe_yaml_parse_error_in_built_in_lint_plan() {
    let mut server = TestLspServer::new();
    let content = "```{r}\n#| fig-cap: [\na <- 1\n```\n";
    server.open_document("file:///test.qmd", content, "quarto");

    let diagnostics = server
        .get_built_in_diagnostics("file:///test.qmd")
        .expect("diagnostics");

    let yaml_parse_error = diagnostics
        .iter()
        .find(|diag| diag.code == "yaml-parse-error")
        .expect("expected yaml-parse-error diagnostic");
    assert!(
        yaml_parse_error.message.contains("YAML parse error"),
        "expected YAML parse error message, got: {}",
        yaml_parse_error.message
    );
}

#[test]
fn test_math_parse_error_in_built_in_lint_plan() {
    let mut server = TestLspServer::new();
    // Unclosed `{` group inside inline math (Quarto enables tex_math by default).
    let content = "The relation $E = mc^{2$ holds.\n";
    server.open_document("file:///test.qmd", content, "quarto");

    let diagnostics = server
        .get_built_in_diagnostics("file:///test.qmd")
        .expect("diagnostics");

    let math_error = diagnostics
        .iter()
        .find(|diag| diag.code == "math-unclosed-group")
        .expect("expected math-unclosed-group diagnostic");
    // Span points at the unclosed `{` (line 1, column 22).
    assert_eq!(math_error.location.line, 1);
    assert_eq!(math_error.location.column, 22);
}

#[test]
fn test_unescaped_dollar_math_error_in_built_in_lint_plan() {
    let mut server = TestLspServer::new();
    let content = "$$\n$ a\n$$\n";
    server.open_document("file:///test.qmd", content, "quarto");

    let diagnostics = server
        .get_built_in_diagnostics("file:///test.qmd")
        .expect("diagnostics");

    let math_error = diagnostics
        .iter()
        .find(|diag| diag.code == "math-unexpected-dollar")
        .expect("expected math-unexpected-dollar diagnostic");
    assert_eq!(math_error.location.line, 2);
    assert_eq!(math_error.location.column, 1);
}

#[test]
fn test_hashpipe_folded_scalar_parse_error_maps_to_host_position() {
    let mut server = TestLspServer::new();
    let content = "```{r}\n#| fig-cap: >-\n#|   A folded caption\n#| bad: [\na <- 1\n```\n";
    server.open_document("file:///test.qmd", content, "quarto");

    let diagnostics = server
        .get_built_in_diagnostics("file:///test.qmd")
        .expect("diagnostics");

    let yaml_parse_error = diagnostics
        .iter()
        .find(|diag| diag.code == "yaml-parse-error")
        .expect("expected yaml-parse-error diagnostic");
    assert_eq!(yaml_parse_error.location.line, 4);
    assert_eq!(yaml_parse_error.location.column, 9);
}

#[test]
fn test_code_action_convert_implicit_heading_link_to_explicit() {
    let mut server = TestLspServer::new();
    let content = "# Unordered Lists\n\n[unordered lists]\n";
    server.open_document("file:///test.qmd", content, "quarto");

    let code_actions = server
        .get_code_actions("file:///test.qmd", 2, 2, 2, 18)
        .expect("code actions response");

    let action = code_actions.iter().find_map(|action| {
        if let CodeActionOrCommand::CodeAction(ca) = action
            && ca.title == "Convert to explicit heading link"
        {
            return Some(ca);
        }
        None
    });
    let action = action.expect("expected heading link conversion action");

    let changes = action
        .edit
        .as_ref()
        .and_then(|edit| edit.changes.as_ref())
        .expect("workspace edit changes");
    let edits = changes
        .get(&"file:///test.qmd".parse::<Uri>().expect("uri"))
        .expect("edits for document");
    assert_eq!(edits.len(), 1);
    assert_eq!(edits[0].new_text, "[unordered lists](#unordered-lists)");
}

#[test]
fn test_code_action_convert_bullet_list_to_ordered() {
    let mut server = TestLspServer::new();
    let content = "- First\n- Second\n- Third\n";
    server.open_document("file:///test.qmd", content, "quarto");

    let code_actions = server
        .get_code_actions("file:///test.qmd", 0, 0, 0, 7)
        .expect("code actions response");

    let action = code_actions.iter().find_map(|action| {
        if let CodeActionOrCommand::CodeAction(ca) = action
            && ca.title == "Convert to ordered list"
        {
            return Some(ca);
        }
        None
    });
    let action = action.expect("expected ordered list conversion action");

    let changes = action
        .edit
        .as_ref()
        .and_then(|edit| edit.changes.as_ref())
        .expect("workspace edit changes");
    let edits = changes
        .get(&"file:///test.qmd".parse::<Uri>().expect("uri"))
        .expect("edits for document");
    assert_eq!(edits.len(), 3);
    assert_eq!(edits[0].new_text, "1.");
    assert_eq!(edits[1].new_text, "2.");
    assert_eq!(edits[2].new_text, "3.");
}

#[test]
fn test_code_action_convert_ordered_list_to_bullet() {
    let mut server = TestLspServer::new();
    let content = "1. First\n2. Second\n3. Third\n";
    server.open_document("file:///test.qmd", content, "quarto");

    let code_actions = server
        .get_code_actions("file:///test.qmd", 0, 0, 0, 8)
        .expect("code actions response");

    let action = code_actions.iter().find_map(|action| {
        if let CodeActionOrCommand::CodeAction(ca) = action
            && ca.title == "Convert to bullet list"
        {
            return Some(ca);
        }
        None
    });
    let action = action.expect("expected bullet list conversion action");

    let changes = action
        .edit
        .as_ref()
        .and_then(|edit| edit.changes.as_ref())
        .expect("workspace edit changes");
    let edits = changes
        .get(&"file:///test.qmd".parse::<Uri>().expect("uri"))
        .expect("edits for document");
    assert_eq!(edits.len(), 3);
    assert!(edits.iter().all(|edit| edit.new_text == "-"));
}

#[test]
fn test_code_action_convert_bullet_list_to_task() {
    let mut server = TestLspServer::new();
    let content = "- First\n- Second\n";
    server.open_document("file:///test.qmd", content, "quarto");

    let code_actions = server
        .get_code_actions("file:///test.qmd", 0, 0, 0, 7)
        .expect("code actions response");

    let action = code_actions.iter().find_map(|action| {
        if let CodeActionOrCommand::CodeAction(ca) = action
            && ca.title == "Convert to task list"
        {
            return Some(ca);
        }
        None
    });
    let action = action.expect("expected task list conversion action");

    let changes = action
        .edit
        .as_ref()
        .and_then(|edit| edit.changes.as_ref())
        .expect("workspace edit changes");
    let edits = changes
        .get(&"file:///test.qmd".parse::<Uri>().expect("uri"))
        .expect("edits for document");
    assert_eq!(edits.len(), 2);
    assert!(edits.iter().all(|edit| edit.new_text == " [ ]"));
}

#[test]
fn test_code_action_convert_ordered_list_to_task() {
    let mut server = TestLspServer::new();
    let content = "1. First\n2. Second\n";
    server.open_document("file:///test.qmd", content, "quarto");

    let code_actions = server
        .get_code_actions("file:///test.qmd", 0, 0, 0, 8)
        .expect("code actions response");

    let action = code_actions.iter().find_map(|action| {
        if let CodeActionOrCommand::CodeAction(ca) = action
            && ca.title == "Convert to task list"
        {
            return Some(ca);
        }
        None
    });
    let action = action.expect("expected task list conversion action");

    let changes = action
        .edit
        .as_ref()
        .and_then(|edit| edit.changes.as_ref())
        .expect("workspace edit changes");
    let edits = changes
        .get(&"file:///test.qmd".parse::<Uri>().expect("uri"))
        .expect("edits for document");
    assert_eq!(edits.len(), 4, "marker + checkbox edit per item");
    assert_eq!(edits[0].new_text, "-");
    assert_eq!(edits[1].new_text, " [ ]");
    assert_eq!(edits[2].new_text, "-");
    assert_eq!(edits[3].new_text, " [ ]");
}

#[test]
fn test_code_action_convert_task_list_to_ordered() {
    let mut server = TestLspServer::new();
    let content = "- [ ] First\n- [x] Second\n";
    server.open_document("file:///test.qmd", content, "quarto");

    let code_actions = server
        .get_code_actions("file:///test.qmd", 0, 0, 0, 10)
        .expect("code actions response");

    let action = code_actions.iter().find_map(|action| {
        if let CodeActionOrCommand::CodeAction(ca) = action
            && ca.title == "Convert to ordered list"
        {
            return Some(ca);
        }
        None
    });
    let action = action.expect("expected ordered list conversion action");

    let changes = action
        .edit
        .as_ref()
        .and_then(|edit| edit.changes.as_ref())
        .expect("workspace edit changes");
    let edits = changes
        .get(&"file:///test.qmd".parse::<Uri>().expect("uri"))
        .expect("edits for document");
    assert_eq!(edits.len(), 4, "marker + checkbox edit per item");
    assert_eq!(edits[0].new_text, "1.");
    assert_eq!(edits[1].new_text, "");
    assert_eq!(edits[2].new_text, "2.");
    assert_eq!(edits[3].new_text, "");
}

#[test]
fn arity_project_config_refreshes_all_open_documents_on_any_save() {
    if which::which("arity").is_err() {
        return;
    }
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("panache.toml"),
        "[lint]\nselect = []\n[linters]\nr = \"arity\"\n",
    )
    .unwrap();
    let config = dir.path().join("arity.toml");
    fs::write(&config, "[lint]\nignore = []\n").unwrap();
    let source = "```{r}\nprint(missing_value)\n```\n";
    let uris: Vec<_> = ["one.qmd", "two.qmd", "three.qmd"]
        .into_iter()
        .map(|filename| {
            let path = dir.path().join(filename);
            fs::write(&path, source).unwrap();
            Uri::from_file_path(path).unwrap().to_string()
        })
        .collect();
    let mut server = TestLspServer::new();
    server.initialize(Uri::from_file_path(dir.path()).unwrap().as_str());
    for uri in &uris {
        server.open_document(uri, source, "quarto");
    }
    // Saving each URI exercises consumers both before and after the saved
    // document, regardless of the document map's iteration order.
    for saved in &uris {
        fs::write(&config, "[lint]\nignore = []\n").unwrap();
        for uri in &uris {
            server.save_document(uri);
        }
        server.pump(Duration::from_secs(5));
        let publications = server.drain_all_publish_diagnostics();
        for uri in &uris {
            assert!(
                publications
                    .iter()
                    .rev()
                    .find(|publication| publication.uri.as_str() == uri)
                    .unwrap_or_else(|| panic!("no publication for {uri}: {publications:#?}"))
                    .diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.code
                        == Some(NumberOrString::String("undefined-symbol".into()))),
                "{uri}: {publications:#?}"
            );
        }
        fs::write(&config, "[lint]\nignore = [\"undefined-symbol\"]\n").unwrap();
        server.save_document(saved);
        server.pump(Duration::from_secs(5));
        let publications = server.drain_all_publish_diagnostics();
        for uri in &uris {
            assert!(
                publications
                    .iter()
                    .rev()
                    .find(|publication| publication.uri.as_str() == uri)
                    .unwrap_or_else(|| {
                        panic!("saved {saved}, no publication for {uri}: {publications:#?}")
                    })
                    .diagnostics
                    .is_empty(),
                "saved {saved}, published {uri}: {publications:#?}"
            );
        }
    }
}

#[cfg(unix)]
#[test]
fn execution_batch_runs_once_per_settle_pass() {
    use std::os::unix::fs::PermissionsExt;

    let dir = TempDir::new().unwrap();
    let executable = dir.path().join("linter");
    fs::write(
        &executable,
        "#!/bin/sh\nprintf 'run\\n' >> invocations.log\nif [ -f fail ]; then exit 1; fi\nprintf '[]\\n'\n",
    )
    .unwrap();
    fs::set_permissions(&executable, fs::Permissions::from_mode(0o755)).unwrap();
    fs::write(
        dir.path().join("panache.toml"),
        "[lint]\nselect = []\n[linters]\nr = \"arity\"\n[linters.arity]\ncmd = './linter'\n",
    )
    .unwrap();
    let source = "```{r}\nx <- 1\nprint(x)\n```\n";
    let mut server = TestLspServer::new();
    server.initialize(Uri::from_file_path(dir.path()).unwrap().as_str());
    let uris: Vec<_> = ["one.qmd", "two.qmd", "three.qmd"]
        .into_iter()
        .map(|filename| {
            let path = dir.path().join(filename);
            fs::write(&path, source).unwrap();
            let uri = Uri::from_file_path(path).unwrap().to_string();
            server.open_document(&uri, source, "quarto");
            uri
        })
        .collect();
    server.pump(Duration::from_secs(5));
    let log = dir.path().join("invocations.log");
    assert_eq!(fs::read_to_string(&log).unwrap().lines().count(), 3);
    let failure = dir.path().join("fail");
    for (fail, expected) in [(false, 6), (true, 9), (false, 12)] {
        if fail {
            fs::write(&failure, "").unwrap();
        } else if failure.exists() {
            fs::remove_file(&failure).unwrap();
        }
        for uri in &uris {
            server.save_document(uri);
        }
        server.pump(Duration::from_secs(5));
        assert_eq!(fs::read_to_string(&log).unwrap().lines().count(), expected);
    }
}

#[test]
fn ruff_project_config_is_refreshed_on_save() {
    if which::which("ruff").is_err() {
        return;
    }
    let dir = TempDir::new().unwrap();
    fs::create_dir(dir.path().join("notebooks")).unwrap();
    fs::write(
        dir.path().join("panache.toml"),
        "[lint]\nselect = []\n[linters]\npython = \"ruff\"\n",
    )
    .unwrap();
    let config = dir.path().join("ruff.toml");
    let source = "```python\nimport os\n```\n";
    for (filename, language) in [("doc.qmd", "quarto"), ("doc.md", "markdown")] {
        fs::write(&config, "[lint]\nignore = [\"F401\"]\n").unwrap();
        let path = dir.path().join("notebooks").join(filename);
        fs::write(&path, source).unwrap();
        let uri = Uri::from_file_path(&path).unwrap().to_string();
        let mut server = TestLspServer::new();
        server.initialize(Uri::from_file_path(dir.path()).unwrap().as_str());
        server.open_document(&uri, source, language);
        server.save_document(&uri);
        server.pump(Duration::from_secs(5));
        assert!(
            server
                .drain_publish_diagnostics(&uri)
                .last()
                .expect("published diagnostics")
                .diagnostics
                .is_empty()
        );
        fs::write(&config, "[lint]\nignore = []\n").unwrap();
        server.save_document(&uri);
        server.pump(Duration::from_secs(5));
        let publications = server.drain_publish_diagnostics(&uri);
        assert!(
            publications
                .last()
                .expect("published diagnostics")
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == Some(NumberOrString::String("F401".into()))),
            "{filename}: {publications:#?}"
        );
    }
}

#[test]
fn arity_project_config_is_used_and_refreshed_on_save() {
    if which::which("arity").is_err() {
        return;
    }
    for (filename, language) in [("doc.qmd", "quarto"), ("doc.md", "markdown")] {
        let dir = TempDir::new().unwrap();
        fs::create_dir(dir.path().join("notebooks")).unwrap();
        fs::write(
            dir.path().join("panache.toml"),
            "[lint]\nselect = []\n[linters]\nr = \"arity\"\n",
        )
        .unwrap();
        let config = dir.path().join("arity.toml");
        fs::write(&config, "[lint]\nignore = [\"undefined-symbol\"]\n").unwrap();
        let path = dir.path().join("notebooks").join(filename);
        let source = "```r\nprint(missing_value)\n```\n";
        fs::write(&path, source).unwrap();
        let uri = Uri::from_file_path(&path).unwrap().to_string();
        let mut server = TestLspServer::new();
        server.initialize(Uri::from_file_path(dir.path()).unwrap().as_str());
        server.open_document(&uri, source, language);
        server.save_document(&uri);
        server.pump(Duration::from_secs(5));
        let publications = server.drain_publish_diagnostics(&uri);
        assert!(
            publications
                .last()
                .expect("published diagnostics")
                .diagnostics
                .is_empty()
        );
        fs::write(&config, "[lint]\nignore = []\n").unwrap();
        server.save_document(&uri);
        server.pump(Duration::from_secs(5));
        let publications = server.drain_publish_diagnostics(&uri);
        assert!(
            publications
                .last()
                .expect("published diagnostics")
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code
                    == Some(NumberOrString::String("undefined-symbol".into()))),
            "{filename}: {publications:#?}"
        );
    }
}
