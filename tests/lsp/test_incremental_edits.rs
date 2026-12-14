//! Tests for incremental document synchronization.

use super::helpers::*;
use lsp_types::{DocumentSymbolResponse, GotoDefinitionResponse, Uri};
use serde_json::json;

#[test]
fn test_incremental_edit_simple() {
    let mut server = TestLspServer::new();

    // Open a document
    server.open_document("file:///test.qmd", "# Title\n\nOld text.", "quarto");
    // Make an incremental edit (replace "Old" with "New")
    server.edit_document(
        "file:///test.qmd",
        vec![incremental_change(2, 0, 2, 3, "New")],
    );

    // Verify the edit was applied
    let content = server.get_document_content("file:///test.qmd");
    assert_eq!(content, Some("# Title\n\nNew text.".to_string()));

    let tree_after = server
        .get_document_tree("file:///test.qmd")
        .expect("tree after edit");
    let expected = panache_dev::parse("# Title\n\nNew text.", None);
    assert_eq!(tree_after.text_range(), expected.text_range());
    assert_eq!(tree_after.to_string(), expected.to_string());
}

#[test]
fn test_experimental_incremental_parsing_setting_defaults_to_on() {
    // This asserts the client-settings plumbing, which the environment
    // override deliberately bypasses.
    if incremental_parsing_forced_by_env() {
        return;
    }
    let temp_dir = tempfile::TempDir::new().unwrap();
    let root_uri = Uri::from_file_path(temp_dir.path()).unwrap();
    let mut server = TestLspServer::new();

    server.initialize(root_uri.as_str());
    assert!(server.experimental_incremental_parsing_enabled());
}

/// A client that sends `initializationOptions` carrying no incremental-parsing
/// key gets the server default, not "off". This is the shape the VS Code
/// extension sends now that it forwards the deprecated setting only when a user
/// actually set it, so the server default is what governs an untouched
/// configuration.
#[test]
fn test_incremental_parsing_defaults_to_on_with_empty_initialization_options() {
    // This asserts the client-settings plumbing, which the environment
    // override deliberately bypasses.
    if incremental_parsing_forced_by_env() {
        return;
    }
    let temp_dir = tempfile::TempDir::new().unwrap();
    let root_uri = Uri::from_file_path(temp_dir.path()).unwrap();
    let mut server = TestLspServer::new();

    server.initialize_with_options(root_uri.as_str(), Some(json!({})));
    assert!(server.experimental_incremental_parsing_enabled());
}

/// The deprecated setting's only remaining use: an explicit `false` turns the
/// incremental path off. It is slated for removal in favour of
/// `PANACHE_INCREMENTAL_PARSING=0`, so this pins that it keeps working until
/// then --- deprecating a setting is not the same as breaking it.
#[test]
fn test_experimental_incremental_parsing_setting_can_be_disabled() {
    // This asserts the client-settings plumbing, which the environment
    // override deliberately bypasses.
    if incremental_parsing_forced_by_env() {
        return;
    }
    let temp_dir = tempfile::TempDir::new().unwrap();
    let root_uri = Uri::from_file_path(temp_dir.path()).unwrap();
    let mut server = TestLspServer::new();

    server.initialize_with_options(
        root_uri.as_str(),
        Some(json!({
            "settings": {
                "panache": {
                    "experimental": {
                        "incrementalParsing": false
                    }
                }
            }
        })),
    );

    assert!(!server.experimental_incremental_parsing_enabled());
}

#[test]
fn test_incremental_edit_updates_dependents() {
    let temp_dir = tempfile::TempDir::new().unwrap();
    let root = temp_dir.path();
    std::fs::write(root.join("_quarto.yml"), "project: default\n").unwrap();

    let doc1_path = root.join("doc1.qmd");
    let doc2_path = root.join("doc2.qmd");
    std::fs::write(&doc1_path, "See [link][ref].\n").unwrap();
    std::fs::write(&doc2_path, "[ref]: https://example.com\n").unwrap();

    let doc1_uri = Uri::from_file_path(&doc1_path).unwrap();
    let doc2_uri = Uri::from_file_path(&doc2_path).unwrap();

    let mut server = TestLspServer::new();
    server.initialize(Uri::from_file_path(root).unwrap().as_str());
    server.open_document(
        doc1_uri.as_str(),
        &std::fs::read_to_string(&doc1_path).unwrap(),
        "quarto",
    );
    server.open_document(
        doc2_uri.as_str(),
        &std::fs::read_to_string(&doc2_path).unwrap(),
        "quarto",
    );

    server.edit_document(
        doc2_uri.as_str(),
        vec![full_document_change("[ref]: https://example.org\n")],
    );

    let result = server.goto_definition(doc1_uri.as_str(), 0, 12);
    let Some(GotoDefinitionResponse::Scalar(location)) = result else {
        panic!("Expected scalar location response");
    };
    assert_eq!(location.uri, doc2_uri);
}

#[test]
fn test_incremental_edit_multiple_changes_single_notification() {
    let mut server = TestLspServer::new();

    // Open a document
    server.open_document("file:///test.qmd", "Line 1\nLine 2\nLine 3", "quarto");
    // Apply multiple changes in a single notification
    server.edit_document(
        "file:///test.qmd",
        vec![
            incremental_change(0, 0, 0, 0, "Inserted line 1\nInserted line 2\n"),
            incremental_change(4, 0, 4, 6, "Line 3 updated"),
        ],
    );

    let content = server.get_document_content("file:///test.qmd");
    assert_eq!(
        content,
        Some("Inserted line 1\nInserted line 2\nLine 1\nLine 2\nLine 3 updated".to_string())
    );

    let tree_after = server
        .get_document_tree("file:///test.qmd")
        .expect("tree after edit");
    let expected = panache_dev::parse(
        "Inserted line 1\nInserted line 2\nLine 1\nLine 2\nLine 3 updated",
        None,
    );
    assert_eq!(tree_after.text_range(), expected.text_range());
    assert_eq!(tree_after.to_string(), expected.to_string());
}

#[test]
fn test_incremental_edit_multiline() {
    let mut server = TestLspServer::new();

    // Open a document
    server.open_document(
        "file:///test.qmd",
        "Line 1\nLine 2\nLine 3\nLine 4",
        "quarto",
    );

    // Delete lines 2-3
    server.edit_document("file:///test.qmd", vec![incremental_change(1, 0, 3, 0, "")]);

    // Verify the edit
    let content = server.get_document_content("file:///test.qmd");
    assert_eq!(content, Some("Line 1\nLine 4".to_string()));
}

#[test]
fn test_multiple_documents() {
    let mut server = TestLspServer::new();

    // Open two documents
    server.open_document("file:///doc1.qmd", "# Doc 1", "quarto");
    server.open_document("file:///doc2.qmd", "# Doc 2", "quarto");

    // Edit both
    server.edit_document(
        "file:///doc1.qmd",
        vec![full_document_change("# Modified 1")],
    );
    server.edit_document(
        "file:///doc2.qmd",
        vec![full_document_change("# Modified 2")],
    );

    // Verify both were updated independently
    assert_eq!(
        server.get_document_content("file:///doc1.qmd"),
        Some("# Modified 1".to_string())
    );
    assert_eq!(
        server.get_document_content("file:///doc2.qmd"),
        Some("# Modified 2".to_string())
    );
}

#[test]
fn test_incremental_edit_preserves_yaml_frontmatter_document_symbol() {
    let mut server = TestLspServer::new();
    let content = "---\ntitle: Old\n---\n\n# Heading\n";
    server.open_document("file:///test.qmd", content, "quarto");

    let before = server
        .get_symbols("file:///test.qmd")
        .expect("symbols before edit");
    let DocumentSymbolResponse::Nested(before_symbols) = before else {
        panic!("Expected nested symbols");
    };
    assert!(
        before_symbols
            .iter()
            .any(|symbol| symbol.name == "YAML Frontmatter"),
        "Expected YAML frontmatter symbol before edit"
    );

    server.edit_document(
        "file:///test.qmd",
        vec![incremental_change(1, 7, 1, 10, "Updated Title")],
    );

    let after = server
        .get_symbols("file:///test.qmd")
        .expect("symbols after edit");
    let DocumentSymbolResponse::Nested(after_symbols) = after else {
        panic!("Expected nested symbols");
    };
    let yaml_symbol = after_symbols
        .iter()
        .find(|symbol| symbol.name == "YAML Frontmatter")
        .expect("yaml symbol after edit");
    assert_eq!(yaml_symbol.range.start.line, 0);
    assert!(
        yaml_symbol.range.end.line >= 2,
        "frontmatter symbol should still span the YAML block"
    );
}

#[test]
fn test_incremental_edit_multiple_changes_with_utf16_positions() {
    let mut server = TestLspServer::new();

    server.open_document("file:///utf16.qmd", "Title\nemoji: 😀\nRésumé\n", "quarto");

    server.edit_document(
        "file:///utf16.qmd",
        vec![
            incremental_change(1, 7, 1, 9, "😎"),
            incremental_change(2, 1, 2, 2, "e"),
        ],
    );

    let content = server.get_document_content("file:///utf16.qmd");
    assert_eq!(content, Some("Title\nemoji: 😎\nResumé\n".to_string()));

    let tree_after = server
        .get_document_tree("file:///utf16.qmd")
        .expect("tree after utf16 edit");
    let expected = panache_dev::parse("Title\nemoji: 😎\nResumé\n", None);
    assert_eq!(tree_after.to_string(), expected.to_string());
}

#[test]
fn test_incremental_edit_many_changes_in_one_notification_match_full_parse() {
    let mut server = TestLspServer::new();

    server.open_document("file:///cap.qmd", "aaaaaaaaaa\n", "quarto");

    server.edit_document(
        "file:///cap.qmd",
        vec![
            incremental_change(0, 0, 0, 1, "b"),
            incremental_change(0, 1, 0, 2, "c"),
            incremental_change(0, 2, 0, 3, "d"),
            incremental_change(0, 3, 0, 4, "e"),
            incremental_change(0, 4, 0, 5, "f"),
            incremental_change(0, 5, 0, 6, "g"),
            incremental_change(0, 6, 0, 7, "h"),
            incremental_change(0, 7, 0, 8, "i"),
            incremental_change(0, 8, 0, 9, "j"),
        ],
    );

    let content = server.get_document_content("file:///cap.qmd");
    assert_eq!(content, Some("bcdefghija\n".to_string()));

    let tree_after = server
        .get_document_tree("file:///cap.qmd")
        .expect("tree after cap edit");
    let expected = panache_dev::parse("bcdefghija\n", None);
    assert_eq!(tree_after.to_string(), expected.to_string());
}

#[test]
fn test_incremental_edit_multiple_descending_changes_match_full_parse() {
    let temp_dir = tempfile::TempDir::new().unwrap();
    let root_uri = Uri::from_file_path(temp_dir.path()).unwrap();
    let mut server = TestLspServer::new();

    server.initialize_with_options(
        root_uri.as_str(),
        Some(json!({
            "settings": {
                "panache": {
                    "experimental": {
                        "incrementalParsing": true
                    }
                }
            }
        })),
    );

    server.open_document("file:///coalesce.qmd", "abcdef\n", "quarto");

    server.edit_document(
        "file:///coalesce.qmd",
        vec![
            incremental_change(0, 3, 0, 4, "X"),
            incremental_change(0, 1, 0, 2, "Y"),
        ],
    );

    let content = server.get_document_content("file:///coalesce.qmd");
    assert_eq!(content, Some("aYcXef\n".to_string()));

    let tree_after = server
        .get_document_tree("file:///coalesce.qmd")
        .expect("tree after coalesced multi edit");
    let expected = panache_dev::parse("aYcXef\n", None);
    assert_eq!(tree_after.to_string(), expected.to_string());
}

#[test]
fn test_incremental_edit_setext_heading_transition_matches_full_parse() {
    let mut server = TestLspServer::new();

    server.open_document("file:///setext.qmd", "Intro\nSecond\n\nTail\n", "quarto");

    server.edit_document(
        "file:///setext.qmd",
        vec![incremental_change(1, 6, 1, 6, "\n-----")],
    );

    let content = server.get_document_content("file:///setext.qmd");
    assert_eq!(content, Some("Intro\nSecond\n-----\n\nTail\n".to_string()));

    let tree_after = server
        .get_document_tree("file:///setext.qmd")
        .expect("tree after setext edit");
    let expected = panache_dev::parse("Intro\nSecond\n-----\n\nTail\n", None);
    assert_eq!(tree_after.to_string(), expected.to_string());
}

#[test]
fn test_incremental_edit_lazy_blockquote_transition_matches_full_parse() {
    let mut server = TestLspServer::new();

    server.open_document(
        "file:///blockquote.qmd",
        "> quoted\nlazy\n\nnext\n",
        "quarto",
    );

    server.edit_document(
        "file:///blockquote.qmd",
        vec![incremental_change(1, 0, 1, 4, "> line")],
    );

    let content = server.get_document_content("file:///blockquote.qmd");
    assert_eq!(content, Some("> quoted\n> line\n\nnext\n".to_string()));

    let tree_after = server
        .get_document_tree("file:///blockquote.qmd")
        .expect("tree after blockquote edit");
    let expected = panache_dev::parse("> quoted\n> line\n\nnext\n", None);
    assert_eq!(tree_after.to_string(), expected.to_string());
}

#[test]
fn test_incremental_edit_frontmatter_delimiter_with_experimental_mode() {
    // Needs the incremental flag on; the environment override can force it
    // off for a flag-off suite run.
    if incremental_parsing_forced_off() {
        return;
    }
    let temp_dir = tempfile::TempDir::new().unwrap();
    let root_uri = Uri::from_file_path(temp_dir.path()).unwrap();
    let mut server = TestLspServer::new();

    server.initialize_with_options(
        root_uri.as_str(),
        Some(json!({
            "settings": {
                "panache": {
                    "experimental": {
                        "incrementalParsing": true
                    }
                }
            }
        })),
    );
    assert!(server.experimental_incremental_parsing_enabled());

    server.open_document(
        "file:///frontmatter.qmd",
        "---\ntitle: Demo\n---\n\n# Intro\n\nalpha\n",
        "quarto",
    );

    server.edit_document(
        "file:///frontmatter.qmd",
        vec![incremental_change(0, 0, 0, 3, "----")],
    );

    let expected_text = "----\ntitle: Demo\n---\n\n# Intro\n\nalpha\n";
    let content = server.get_document_content("file:///frontmatter.qmd");
    assert_eq!(content, Some(expected_text.to_string()));

    let tree_after = server
        .get_document_tree("file:///frontmatter.qmd")
        .expect("tree after frontmatter delimiter edit");
    let expected = panache_dev::parse(expected_text, None);
    assert_eq!(tree_after.to_string(), expected.to_string());
}

#[test]
fn test_incremental_edit_deleting_heading_boundary_with_experimental_mode() {
    // Needs the incremental flag on; the environment override can force it
    // off for a flag-off suite run.
    if incremental_parsing_forced_off() {
        return;
    }
    let temp_dir = tempfile::TempDir::new().unwrap();
    let root_uri = Uri::from_file_path(temp_dir.path()).unwrap();
    let mut server = TestLspServer::new();

    server.initialize_with_options(
        root_uri.as_str(),
        Some(json!({
            "settings": {
                "panache": {
                    "experimental": {
                        "incrementalParsing": true
                    }
                }
            }
        })),
    );
    assert!(server.experimental_incremental_parsing_enabled());

    let initial = "# Intro\n\nalpha\n\n# Middle\n\nbeta\n\n# End\n\nomega\n";
    server.open_document("file:///headings.qmd", initial, "quarto");

    server.edit_document(
        "file:///headings.qmd",
        vec![incremental_change(8, 0, 10, 0, "")],
    );

    let expected_text = "# Intro\n\nalpha\n\n# Middle\n\nbeta\n\nomega\n";
    let content = server.get_document_content("file:///headings.qmd");
    assert_eq!(content, Some(expected_text.to_string()));

    let tree_after = server
        .get_document_tree("file:///headings.qmd")
        .expect("tree after heading boundary deletion");
    let expected = panache_dev::parse(expected_text, None);
    assert_eq!(tree_after.to_string(), expected.to_string());
}

/// End to end: with the setting on, a keystroke splices against the parse the
/// server already served, and the spliced tree is the one every handler sees.
///
/// The two `get_document_tree` calls are what make this an incremental test at
/// all -- the first demands the parse that becomes the base, the second the
/// parse that reuses it. Without the demand in between, an edit only ever meets
/// a cold cache.
#[test]
fn test_incremental_edit_reuses_the_served_tree_when_enabled() {
    // Needs the incremental flag on; the environment override can force it
    // off for a flag-off suite run.
    if incremental_parsing_forced_off() {
        return;
    }
    let temp_dir = tempfile::TempDir::new().unwrap();
    let root_uri = Uri::from_file_path(temp_dir.path()).unwrap();
    let mut server = TestLspServer::new();

    server.initialize_with_options(
        root_uri.as_str(),
        Some(json!({
            "settings": {
                "panache": {
                    "experimental": {
                        "incrementalParsing": true
                    }
                }
            }
        })),
    );

    let initial = "# One\n\nalpha\n\n# Two\n\nbeta\n\n# Three\n\ngamma\n";
    server.open_document("file:///reuse.qmd", initial, "quarto");

    let before = server
        .get_document_tree("file:///reuse.qmd")
        .expect("tree on open");
    // Own the block so its allocation cannot be freed and its address reused;
    // identity is the only observable that distinguishes a splice from a full
    // parse, because the two produce equal values by construction.
    let first_block = before
        .green()
        .children()
        .next()
        .and_then(|child| child.into_node().map(|node| node.to_owned()))
        .expect("document starts with a block");
    let first_block_addr = green_addr(&first_block);

    server.edit_document(
        "file:///reuse.qmd",
        vec![incremental_change(10, 0, 10, 5, "GAMMA")],
    );

    let expected_text = "# One\n\nalpha\n\n# Two\n\nbeta\n\n# Three\n\nGAMMA\n";
    assert_eq!(
        server.get_document_content("file:///reuse.qmd"),
        Some(expected_text.to_string())
    );

    let after = server
        .get_document_tree("file:///reuse.qmd")
        .expect("tree after edit");
    assert_eq!(
        after.to_string(),
        panache_dev::parse(expected_text, None).to_string(),
    );
    let after_first = after
        .green()
        .children()
        .next()
        .and_then(|child| child.into_node().map(|node| node.to_owned()))
        .expect("document starts with a block");
    assert_eq!(
        green_addr(&after_first),
        first_block_addr,
        "the untouched first block must survive the splice by identity",
    );
}

/// The address of a green node's shared allocation: two handles onto the same
/// allocation report the same address, two independent parses do not.
fn green_addr(node: &rowan::GreenNode) -> usize {
    let data: &rowan::GreenNodeData = node;
    data as *const rowan::GreenNodeData as usize
}

/// An insert *inside* a `\r\n` pair splits a line terminator, which is the case
/// the visible-line-length rule (a trailing `\r` is stripped, a lone one is not)
/// is most likely to get wrong.
#[test]
fn insert_inside_a_crlf_pair_matches_a_full_parse() {
    let mut server = TestLspServer::new();
    server.open_document("file:///crlf.qmd", "alpha\r\nbeta\r\n", "quarto");

    // Column 5 is the end of the visible line, i.e. between `a` and `\r`.
    server.edit_document(
        "file:///crlf.qmd",
        vec![incremental_change(0, 5, 0, 5, "X")],
    );

    let expected = "alphaX\r\nbeta\r\n";
    assert_eq!(
        server.get_document_content("file:///crlf.qmd"),
        Some(expected.to_string())
    );
    let tree = server
        .get_document_tree("file:///crlf.qmd")
        .expect("tree after edit");
    assert_eq!(
        tree.to_string(),
        panache_dev::parse(expected, None).to_string()
    );
}

/// An edit that both sits next to an astral character and adds a line: the
/// wide-line flags shift *and* the joined lines must be re-derived, together.
#[test]
fn insert_beside_an_astral_char_that_also_adds_a_line() {
    let mut server = TestLspServer::new();
    server.open_document("file:///wide.qmd", "a😀b\nplain\n", "quarto");

    // After `a😀` (one UTF-16 unit for `a`, two for the emoji).
    server.edit_document(
        "file:///wide.qmd",
        vec![incremental_change(0, 3, 0, 3, "\nnew")],
    );

    let expected = "a😀\nnewb\nplain\n";
    assert_eq!(
        server.get_document_content("file:///wide.qmd"),
        Some(expected.to_string())
    );
    // The positions below are only meaningful if the index shifted correctly.
    server.edit_document(
        "file:///wide.qmd",
        vec![incremental_change(2, 0, 2, 5, "PLAIN")],
    );
    let expected = "a😀\nnewb\nPLAIN\n";
    assert_eq!(
        server.get_document_content("file:///wide.qmd"),
        Some(expected.to_string())
    );
    let tree = server
        .get_document_tree("file:///wide.qmd")
        .expect("tree after edits");
    assert_eq!(
        tree.to_string(),
        panache_dev::parse(expected, None).to_string()
    );
}

/// One notification whose first change creates lines the second change then
/// targets. Each change resolves against the text its predecessors produced, so
/// the index must be patched between them, not resolved from the text the
/// notification arrived against.
#[test]
fn a_later_change_targets_lines_an_earlier_one_created() {
    let mut server = TestLspServer::new();
    server.open_document("file:///batch.qmd", "one\ntwo\n", "quarto");

    server.edit_document(
        "file:///batch.qmd",
        vec![
            incremental_change(0, 3, 0, 3, "\nAAA\nBBB"),
            // Line 2 is `BBB`, which only exists because of the change above.
            incremental_change(2, 0, 2, 3, "CCC"),
        ],
    );

    let expected = "one\nAAA\nCCC\ntwo\n";
    assert_eq!(
        server.get_document_content("file:///batch.qmd"),
        Some(expected.to_string())
    );
    let tree = server
        .get_document_tree("file:///batch.qmd")
        .expect("tree after batch");
    assert_eq!(
        tree.to_string(),
        panache_dev::parse(expected, None).to_string()
    );
}

/// A whole-document replacement followed by a ranged change in the same
/// notification: per the protocol the ranged change resolves against the
/// replacement, not against the text the notification arrived against.
#[test]
fn full_replace_then_ranged_change_in_one_batch() {
    let mut server = TestLspServer::new();
    server.open_document("file:///mixed.qmd", "original\ncontent\n", "quarto");

    server.edit_document(
        "file:///mixed.qmd",
        vec![
            full_document_change("# Fresh\n\nbody text\n"),
            incremental_change(2, 0, 2, 4, "BODY"),
        ],
    );

    let expected = "# Fresh\n\nBODY text\n";
    assert_eq!(
        server.get_document_content("file:///mixed.qmd"),
        Some(expected.to_string())
    );
    let tree = server
        .get_document_tree("file:///mixed.qmd")
        .expect("tree after mixed batch");
    assert_eq!(
        tree.to_string(),
        panache_dev::parse(expected, None).to_string()
    );
}
