//! Format subcommand tests

use assert_cmd::cargo::cargo_bin_cmd;
use predicates::prelude::*;
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::thread;
use std::time::Duration;
use tempfile::TempDir;

#[test]
fn test_format_stdin_to_stdout() {
    cargo_bin_cmd!("panache")
        .arg("format")
        .write_stdin("# Heading\n\nParagraph.")
        .assert()
        .success()
        .stdout(predicate::str::contains("# Heading"))
        .stdout(predicate::str::contains("Paragraph."));
}

#[test]
fn vitepress_flavor_formats_container_bodies() {
    let input = "::: info Note\nKeep the fence and\njoin this paragraph.\n:::\n";
    let expected = "::: info Note\nKeep the fence and join this paragraph.\n:::\n";
    cargo_bin_cmd!("panache")
        .args([
            "format",
            "--isolated",
            "--no-cache",
            "--flavor",
            "vitepress",
        ])
        .write_stdin(input)
        .assert()
        .success()
        .stdout(expected);

    let project = TempDir::new().unwrap();
    fs::write(
        project.path().join("panache.toml"),
        "flavor = \"commonmark\"\n[flavors]\nvitepress = [\"docs/*.md\"]\n",
    )
    .unwrap();
    cargo_bin_cmd!("panache")
        .current_dir(project.path())
        .args(["format", "--no-cache", "--stdin-filename", "docs/guide.md"])
        .write_stdin(input)
        .assert()
        .success()
        .stdout(expected);
}

#[test]
fn vitepress_reflow_does_not_create_a_closing_fence() {
    let input = "::: info\naaaaaaaaaa :::\n:::\n";
    cargo_bin_cmd!("panache")
        .args([
            "format",
            "--isolated",
            "--flavor",
            "vitepress",
            "-o",
            "line-width=10",
        ])
        .write_stdin(input)
        .assert()
        .success()
        .stdout(input);
}

#[test]
fn test_format_stdin_preserves_punctuation_by_default() {
    let input = "„Hallo“ ”Hej” “hello” ‘hi’ it's it’s -- --- ... – — …\n";
    for flavor in [
        "pandoc",
        "quarto",
        "rmarkdown",
        "commonmark",
        "gfm",
        "multimarkdown",
        "hugo",
        "mdsvex",
        "myst",
    ] {
        cargo_bin_cmd!("panache")
            .args(["format", "--isolated", "--no-cache", "--flavor", flavor])
            .write_stdin(input)
            .assert()
            .success()
            .stdout(input);
    }
}

#[test]
fn test_format_punctuation_options_override_config() {
    let temp_dir = TempDir::new().unwrap();
    let config_path = temp_dir.path().join("panache.toml");
    fs::write(&config_path, "[format]\nsmart-punctuation = \"ascii\"\n").unwrap();
    let input = "He said \"hi\" -- it’s fine…\n";
    for (mode, expected) in [
        (None, "He said \"hi\" -- it's fine...\n"),
        (Some("preserve"), input),
        (Some("unicode"), "He said “hi” – it’s fine…\n"),
    ] {
        let mut command = cargo_bin_cmd!("panache");
        command
            .args(["format", "--no-cache", "--flavor", "pandoc", "--config"])
            .arg(&config_path);
        if let Some(mode) = mode {
            command.args(["-o", &format!("smart-punctuation={mode}")]);
        }
        command
            .write_stdin(input)
            .assert()
            .success()
            .stdout(expected);
    }
}

#[test]
fn test_format_simple_file() {
    let temp_dir = TempDir::new().unwrap();
    let test_file = temp_dir.path().join("test.qmd");
    fs::write(&test_file, "# Heading\n\nParagraph.").unwrap();

    cargo_bin_cmd!("panache")
        .args(["format", test_file.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("Formatted"));

    let content = fs::read_to_string(&test_file).unwrap();
    assert!(content.contains("# Heading"));
}

#[test]
fn test_format_check_formatted() {
    let temp_dir = TempDir::new().unwrap();
    let test_file = temp_dir.path().join("test.qmd");
    fs::write(&test_file, "# Heading\n\nParagraph.\n").unwrap();

    cargo_bin_cmd!("panache")
        .args(["format", "--check", test_file.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("correctly formatted"));
}

#[test]
fn test_format_check_unformatted() {
    let temp_dir = TempDir::new().unwrap();
    let test_file = temp_dir.path().join("test.qmd");
    fs::write(
        &test_file,
        "# Heading\n\nThis is a very long line that exceeds the default line width of 80 characters and should be wrapped when formatted.",
    )
    .unwrap();

    cargo_bin_cmd!("panache")
        .args(["format", "--check", test_file.to_str().unwrap()])
        .assert()
        .failure()
        .stdout(predicate::str::contains("Diff in"));
}

#[test]
fn test_format_check_diff_output() {
    cargo_bin_cmd!("panache")
        .arg("format")
        .arg("--check")
        .write_stdin("# Heading\n\nThis is a very long line that exceeds the default line width of 80 characters and should be wrapped.")
        .assert()
        .failure()
        .stdout(predicate::str::contains("Diff in"))
        .stdout(predicate::str::contains("-"))
        .stdout(predicate::str::contains("+"));
}

#[test]
fn test_format_with_config() {
    let temp_dir = TempDir::new().unwrap();
    let test_file = temp_dir.path().join("test.qmd");
    let config_file = temp_dir.path().join(".panache.toml");

    fs::write(&test_file, "# Heading\n\nThis is a very long line that will be wrapped at 60 characters instead of 80.").unwrap();
    fs::write(&config_file, "line-width = 60").unwrap();

    cargo_bin_cmd!("panache")
        .args([
            "format",
            "--config",
            config_file.to_str().unwrap(),
            test_file.to_str().unwrap(),
        ])
        .assert()
        .success();

    let content = fs::read_to_string(&test_file).unwrap();
    // Verify the file was formatted (content should have changed from original)
    // The long line should have been wrapped
    assert!(content.contains("# Heading"), "Should preserve heading");
    // Just verify the file was processed, actual wrapping logic is tested elsewhere
}

#[test]
fn test_deprecated_experimental_format_math_warns() {
    let temp_dir = TempDir::new().unwrap();
    let config_file = temp_dir.path().join("panache.toml");
    fs::write(&config_file, "[experimental]\nformat-math = true\n").unwrap();

    cargo_bin_cmd!("panache")
        .args(["format", "--config", config_file.to_str().unwrap()])
        .write_stdin("$a+b$\n")
        .assert()
        .success()
        .stdout("$a + b$\n")
        .stderr(predicate::str::contains(
            "`[experimental] format-math` is deprecated",
        ))
        .stderr(predicate::str::contains("use `[format] math`"));
}

#[test]
fn test_deprecated_flavor_overrides_warns_with_removal_policy() {
    let temp_dir = TempDir::new().unwrap();
    let config_file = temp_dir.path().join("panache.toml");
    fs::write(
        &config_file,
        "[flavor-overrides]\n\"README.md\" = \"gfm\"\n",
    )
    .unwrap();

    cargo_bin_cmd!("panache")
        .args(["format", "--config", config_file.to_str().unwrap()])
        .write_stdin("text\n")
        .assert()
        .success()
        .stdout("text\n")
        .stderr(predicate::str::contains(
            "`[flavor-overrides]` is deprecated; use `[flavors]`",
        ))
        .stderr(predicate::str::contains(
            "major release on or after 2027-03-08",
        ));
}

#[test]
fn test_format_multiple_files() {
    let temp_dir = TempDir::new().unwrap();
    let file1 = temp_dir.path().join("test1.qmd");
    let file2 = temp_dir.path().join("test2.qmd");

    fs::write(&file1, "# File 1\n\nContent.").unwrap();
    fs::write(&file2, "# File 2\n\nContent.").unwrap();

    cargo_bin_cmd!("panache")
        .args(["format", file1.to_str().unwrap(), file2.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("test1.qmd"))
        .stdout(predicate::str::contains("test2.qmd"));
}

#[test]
fn test_format_directory() {
    let temp_dir = TempDir::new().unwrap();
    let file1 = temp_dir.path().join("test1.qmd");
    let file2 = temp_dir.path().join("test2.md");

    fs::write(&file1, "# File 1\n\nContent.").unwrap();
    fs::write(&file2, "# File 2\n\nContent.").unwrap();

    cargo_bin_cmd!("panache")
        .args(["format", temp_dir.path().to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("test1.qmd"))
        .stdout(predicate::str::contains("test2.md"));
}

#[test]
fn test_format_directory_respects_exclude_config() {
    let temp_dir = TempDir::new().unwrap();
    let config = temp_dir.path().join(".panache.toml");
    let included = temp_dir.path().join("doc.qmd");
    let excluded_dir = temp_dir.path().join("tests");
    let excluded = excluded_dir.join("snapshot.md");
    fs::create_dir_all(&excluded_dir).unwrap();
    fs::write(
        &config,
        r#"
exclude = ["tests/"]
"#,
    )
    .unwrap();
    fs::write(&included, "# Included\n\nParagraph.\n").unwrap();
    fs::write(&excluded, "# Excluded\n\nParagraph.\n").unwrap();

    cargo_bin_cmd!("panache")
        .current_dir(temp_dir.path())
        .args(["format", temp_dir.path().to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("1 file left unchanged"))
        .stdout(predicate::str::contains("snapshot.md").not());
}

#[test]
fn test_format_directory_respects_exclude_in_dot_config() {
    // A `.config/panache.toml` must behave like a top-level config: its exclude
    // globs anchor at the project root, so `tests/` excludes `tests/snapshot.md`
    // without needing a `../` prefix.
    let temp_dir = TempDir::new().unwrap();
    let config_dir = temp_dir.path().join(".config");
    fs::create_dir_all(&config_dir).unwrap();
    let config = config_dir.join("panache.toml");
    let included = temp_dir.path().join("doc.qmd");
    let excluded_dir = temp_dir.path().join("tests");
    let excluded = excluded_dir.join("snapshot.md");
    fs::create_dir_all(&excluded_dir).unwrap();
    fs::write(
        &config,
        r#"
exclude = ["tests/"]
"#,
    )
    .unwrap();
    fs::write(&included, "# Included\n\nParagraph.\n").unwrap();
    fs::write(&excluded, "# Excluded\n\nParagraph.\n").unwrap();

    cargo_bin_cmd!("panache")
        .current_dir(temp_dir.path())
        .args(["format", temp_dir.path().to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("1 file left unchanged"))
        .stdout(predicate::str::contains("snapshot.md").not());
}

#[test]
fn test_format_directory_reports_only_changed_files_and_summary() {
    let temp_dir = TempDir::new().unwrap();
    let changed = temp_dir.path().join("changed.qmd");
    let unchanged = temp_dir.path().join("unchanged.qmd");

    fs::write(
        &changed,
        "# Heading\n\nThis is a very long line that exceeds the default line width of 80 characters and should be wrapped when formatted.",
    )
    .unwrap();
    fs::write(&unchanged, "# Unchanged\n\nParagraph.\n").unwrap();

    cargo_bin_cmd!("panache")
        .args(["format", temp_dir.path().to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("Formatted").and(predicate::str::contains("changed.qmd")))
        .stdout(predicate::str::contains("unchanged.qmd").not())
        .stdout(predicate::str::contains(
            "1 file reformatted, 1 file left unchanged",
        ));
}

#[test]
fn test_format_directory_all_unchanged_prints_summary_only() {
    let temp_dir = TempDir::new().unwrap();
    let file1 = temp_dir.path().join("a.qmd");
    let file2 = temp_dir.path().join("b.md");

    fs::write(&file1, "# A\n\nParagraph.\n").unwrap();
    fs::write(&file2, "# B\n\nParagraph.\n").unwrap();

    cargo_bin_cmd!("panache")
        .args(["format", temp_dir.path().to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("Formatted").not())
        .stdout(predicate::str::contains("2 files left unchanged"));
}

#[test]
fn test_format_directory_include_patterns_resolve_from_config_root() {
    let temp_dir = TempDir::new().unwrap();
    let docs_dir = temp_dir.path().join("docs");
    let root_file = docs_dir.join("index.qmd");
    let nested_dir = docs_dir.join("guides");
    let nested_file = nested_dir.join("intro.qmd");
    let config = temp_dir.path().join(".panache.toml");

    fs::create_dir_all(&nested_dir).unwrap();
    fs::write(&root_file, "# Root\n\nParagraph.\n").unwrap();
    fs::write(&nested_file, "# Nested\n\nParagraph.\n").unwrap();
    fs::write(&config, "include = [\"docs/**/*.qmd\"]\n").unwrap();

    cargo_bin_cmd!("panache")
        .current_dir(temp_dir.path())
        .args(["format", "--check", "docs"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "All 2 files are correctly formatted",
        ));
}

#[test]
fn test_format_explicit_file_force_exclude_noops_when_all_filtered() {
    let temp_dir = TempDir::new().unwrap();
    let config = temp_dir.path().join(".panache.toml");
    let excluded_dir = temp_dir.path().join("tests");
    let excluded = excluded_dir.join("snapshot.md");
    fs::create_dir_all(&excluded_dir).unwrap();
    fs::write(
        &config,
        r#"
exclude = ["tests/"]
"#,
    )
    .unwrap();
    fs::write(&excluded, "# Excluded\n\nParagraph.\n").unwrap();

    cargo_bin_cmd!("panache")
        .current_dir(temp_dir.path())
        .args(["format", "--force-exclude", excluded.to_str().unwrap()])
        .assert()
        .success();
}

#[test]
fn test_format_unsupported_extension() {
    let temp_dir = TempDir::new().unwrap();
    let test_file = temp_dir.path().join("test.txt");
    fs::write(&test_file, "content").unwrap();

    cargo_bin_cmd!("panache")
        .args(["format", test_file.to_str().unwrap()])
        .assert()
        .failure()
        .stderr(predicate::str::contains("Skipping unsupported file type"));
}

#[test]
fn test_format_directory_with_no_supported_files_is_noop() {
    let temp_dir = TempDir::new().unwrap();
    let test_file = temp_dir.path().join("note.txt");
    fs::write(&test_file, "content\n").unwrap();

    cargo_bin_cmd!("panache")
        .args(["format", temp_dir.path().to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("No supported files found"));
}

#[test]
fn test_format_missing_file() {
    cargo_bin_cmd!("panache")
        .args(["format", "/nonexistent/file.qmd"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("not found"));
}

#[test]
fn test_format_range() {
    cargo_bin_cmd!("panache")
        .arg("format")
        .arg("--range")
        .arg("2:3")
        .write_stdin("# Heading\n\nThis is a very long paragraph that should be wrapped.\n\nAnother paragraph.")
        .assert()
        .success();
}

#[test]
fn test_format_invalid_range() {
    cargo_bin_cmd!("panache")
        .arg("format")
        .arg("--range")
        .arg("invalid")
        .write_stdin("# Heading\n\nParagraph.")
        .assert()
        .failure()
        .stderr(predicate::str::contains("Invalid range format"));
}

#[test]
fn test_format_stdin_filename_infers_quarto_flavor() {
    cargo_bin_cmd!("panache")
        .args(["format", "--stdin-filename", "doc.qmd"])
        .write_stdin("```{r, echo=FALSE}\n1 + 1\n```\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("#| echo: false"));
}

#[test]
fn test_format_flavor_quarto_enables_quarto_sugar() {
    cargo_bin_cmd!("panache")
        .args(["format", "--flavor", "quarto"])
        .write_stdin("```{r, echo=FALSE}\n1 + 1\n```\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("#| echo: false"));
}

#[test]
fn test_format_flavor_overrides_stdin_filename() {
    // --stdin-filename suggests Quarto, but --flavor pandoc wins, so the Quarto
    // code-cell sugar (#| options) should NOT be emitted.
    cargo_bin_cmd!("panache")
        .args([
            "format",
            "--flavor",
            "pandoc",
            "--stdin-filename",
            "doc.qmd",
        ])
        .write_stdin("```{r, echo=FALSE}\n1 + 1\n```\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("#| echo: false").not());
}

#[test]
fn test_format_flavor_overrides_discovered_config() {
    let temp_dir = TempDir::new().unwrap();
    let config_file = temp_dir.path().join(".panache.toml");
    fs::write(&config_file, "flavor = \"quarto\"").unwrap();

    cargo_bin_cmd!("panache")
        .current_dir(temp_dir.path())
        .args(["format", "--flavor", "pandoc"])
        .write_stdin("```{r, echo=FALSE}\n1 + 1\n```\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("#| echo: false").not());
}

#[test]
fn test_format_flavor_accepts_unsupported_extension_for_explicit_path() {
    // The original use case from #262: a .txt file containing markdown.
    // Without --flavor the file is rejected; with --flavor it is processed.
    let temp_dir = TempDir::new().unwrap();
    let test_file = temp_dir.path().join("notes.txt");
    fs::write(&test_file, "# Heading\n\nParagraph.\n").unwrap();

    cargo_bin_cmd!("panache")
        .args([
            "format",
            "--flavor",
            "pandoc",
            "--check",
            test_file.to_str().unwrap(),
        ])
        .assert()
        .success();

    cargo_bin_cmd!("panache")
        .args(["format", "--check", test_file.to_str().unwrap()])
        .assert()
        .failure()
        .stderr(predicate::str::contains("unsupported file type"));
}

#[test]
fn test_format_flavor_invalid_value_errors() {
    cargo_bin_cmd!("panache")
        .args(["format", "--flavor", "bogus"])
        .write_stdin("# Heading\n")
        .assert()
        .failure()
        .stderr(predicate::str::contains("invalid value"));
}

#[test]
fn test_format_color_always_shows_ansi_diff() {
    cargo_bin_cmd!("panache")
        .args(["format", "--check", "--color", "always"])
        .write_stdin("# Heading\n\nThis is a very long line that exceeds the default line width of 80 characters and should be wrapped.")
        .assert()
        .failure()
        .stdout(predicate::str::contains("\u{1b}[31m"))
        .stdout(predicate::str::contains("\u{1b}[32m"));
}

#[test]
fn test_format_no_color_disables_ansi_diff() {
    cargo_bin_cmd!("panache")
        .args(["format", "--check", "--color", "always", "--no-color"])
        .write_stdin("# Heading\n\nThis is a very long line that exceeds the default line width of 80 characters and should be wrapped.")
        .assert()
        .failure()
        .stdout(predicate::str::contains("\u{1b}[").not());
}

#[test]
fn test_format_stdin_uses_discovered_config_without_isolated() {
    let temp_dir = TempDir::new().unwrap();
    let config_file = temp_dir.path().join(".panache.toml");
    fs::write(&config_file, "flavor = \"quarto\"").unwrap();

    cargo_bin_cmd!("panache")
        .current_dir(temp_dir.path())
        .arg("format")
        .write_stdin("```{r, echo=FALSE}\n1 + 1\n```\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("#| echo: false"));
}

#[test]
fn test_format_isolated_ignores_discovered_config_for_stdin() {
    let temp_dir = TempDir::new().unwrap();
    let config_file = temp_dir.path().join(".panache.toml");
    fs::write(&config_file, "flavor = \"quarto\"").unwrap();

    cargo_bin_cmd!("panache")
        .current_dir(temp_dir.path())
        .args(["format", "--isolated"])
        .write_stdin("```{r, echo=FALSE}\n1 + 1\n```\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("#| echo: false").not());
}

#[test]
fn test_format_isolated_flavor_applies_formatter_extensions() {
    cargo_bin_cmd!("panache")
        .args(["--flavor", "gfm", "--isolated", "--quiet", "format"])
        .write_stdin("alpha—beta; gamma–delta; wait… really?\n")
        .assert()
        .success()
        .stdout("alpha—beta; gamma–delta; wait… really?\n");
}

#[test]
fn test_format_check_cache_reuse_and_config_invalidation() {
    let temp_dir = TempDir::new().unwrap();
    let test_file = temp_dir.path().join("test.qmd");
    let cache_dir = temp_dir.path().join(".panache-cache");
    let cache_file = cache_dir.join("cli-cache-v1.bin");
    let config = temp_dir.path().join(".panache.toml");

    fs::write(&test_file, "# Heading\n\nParagraph.\n").unwrap();

    cargo_bin_cmd!("panache")
        .args([
            "--cache-dir",
            cache_dir.to_str().unwrap(),
            "format",
            "--check",
            test_file.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("correctly formatted"));
    assert!(cache_file.exists(), "expected cache file to be created");

    let first_modified = fs::metadata(&cache_file).unwrap().modified().unwrap();

    cargo_bin_cmd!("panache")
        .args([
            "--cache-dir",
            cache_dir.to_str().unwrap(),
            "format",
            "--check",
            test_file.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("correctly formatted"));

    let second_modified = fs::metadata(&cache_file).unwrap().modified().unwrap();
    assert_eq!(
        first_modified, second_modified,
        "cache file should not be rewritten on a no-change rerun"
    );

    thread::sleep(Duration::from_millis(5));
    fs::write(&config, "line-width = 120\n").unwrap();

    cargo_bin_cmd!("panache")
        .args([
            "--cache-dir",
            cache_dir.to_str().unwrap(),
            "format",
            "--check",
            "--config",
            config.to_str().unwrap(),
            test_file.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("correctly formatted"));

    let third_modified = fs::metadata(&cache_file).unwrap().modified().unwrap();
    assert!(
        third_modified > second_modified,
        "cache file should be rewritten after config fingerprint changes"
    );
}

#[test]
fn test_format_no_cache_skips_cache_file_creation() {
    let temp_dir = TempDir::new().unwrap();
    let test_file = temp_dir.path().join("test.qmd");
    let cache_dir = temp_dir.path().join(".panache-cache");
    let cache_file = cache_dir.join("cli-cache-v1.bin");
    fs::write(&test_file, "# Heading\n\nParagraph.\n").unwrap();

    cargo_bin_cmd!("panache")
        .args([
            "--no-cache",
            "--cache-dir",
            cache_dir.to_str().unwrap(),
            "format",
            "--check",
            test_file.to_str().unwrap(),
        ])
        .assert()
        .success();

    assert!(
        !cache_file.exists(),
        "--no-cache should disable cache reads and writes"
    );
}

#[cfg(unix)]
#[test]
fn test_format_ignores_unwritable_global_cache_dir() {
    let temp_dir = TempDir::new().unwrap();
    let test_file = temp_dir.path().join("test.qmd");
    let cache_home = temp_dir.path().join("cache-home");
    fs::create_dir_all(&cache_home).unwrap();
    fs::write(&test_file, "# Heading\n\nParagraph.\n").unwrap();

    let mut perms = fs::metadata(&cache_home).unwrap().permissions();
    perms.set_mode(0o500);
    fs::set_permissions(&cache_home, perms).unwrap();

    cargo_bin_cmd!("panache")
        .env("XDG_CACHE_HOME", &cache_home)
        .args(["format", "--check", test_file.to_str().unwrap()])
        .assert()
        .success();

    let mut restore = fs::metadata(&cache_home).unwrap().permissions();
    restore.set_mode(0o700);
    fs::set_permissions(&cache_home, restore).unwrap();
}

#[test]
fn test_format_quiet_suppresses_reformatted_message() {
    let temp_dir = TempDir::new().unwrap();
    let test_file = temp_dir.path().join("test.qmd");
    fs::write(&test_file, "# Heading\n\nParagraph.").unwrap();

    cargo_bin_cmd!("panache")
        .args(["format", "--quiet", test_file.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::is_empty());

    let content = fs::read_to_string(&test_file).unwrap();
    assert!(content.contains("# Heading"));
}

#[test]
fn test_format_quiet_short_alias() {
    let temp_dir = TempDir::new().unwrap();
    let test_file = temp_dir.path().join("test.qmd");
    fs::write(&test_file, "# Heading\n\nParagraph.\n").unwrap();

    cargo_bin_cmd!("panache")
        .args(["format", "-q", test_file.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::is_empty());
}

#[test]
fn test_format_quiet_suppresses_unchanged_summary() {
    let temp_dir = TempDir::new().unwrap();
    let test_file = temp_dir.path().join("test.qmd");
    fs::write(&test_file, "# Heading\n\nParagraph.\n").unwrap();

    cargo_bin_cmd!("panache")
        .args(["format", "--quiet", test_file.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::is_empty());
}

#[test]
fn test_format_quiet_check_suppresses_correctly_formatted() {
    let temp_dir = TempDir::new().unwrap();
    let test_file = temp_dir.path().join("test.qmd");
    fs::write(&test_file, "# Heading\n\nParagraph.\n").unwrap();

    cargo_bin_cmd!("panache")
        .args(["format", "--check", "--quiet", test_file.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::is_empty());
}

/// `--quiet` trades the diff for the file list plus a summary. It is never
/// silent on failure: `--check` writes nothing, so leaving the user with only an
/// exit code would say nothing about *which* files are unformatted.
#[test]
fn test_format_quiet_check_lists_files_without_the_diff() {
    let temp_dir = TempDir::new().unwrap();
    let test_file = temp_dir.path().join("test.qmd");
    fs::write(
        &test_file,
        "# Heading\n\nThis is a very long line that exceeds the default line width of 80 characters and should be wrapped when formatted.",
    )
    .unwrap();

    cargo_bin_cmd!("panache")
        .args(["format", "--check", "--quiet", test_file.to_str().unwrap()])
        .assert()
        .failure()
        .stdout(predicate::str::contains("would reformat"))
        .stdout(predicate::str::contains(
            "1 of 1 file(s) would be reformatted",
        ))
        .stdout(predicate::str::contains("Diff in").not());
}

#[test]
fn test_format_check_prints_diff_without_quiet() {
    let temp_dir = TempDir::new().unwrap();
    let test_file = temp_dir.path().join("test.qmd");
    fs::write(
        &test_file,
        "# Heading\n\nThis is a very long line that exceeds the default line width of 80 characters and should be wrapped when formatted.",
    )
    .unwrap();

    cargo_bin_cmd!("panache")
        .args(["format", "--check", test_file.to_str().unwrap()])
        .assert()
        .failure()
        .stdout(predicate::str::contains("Diff in"));
}

#[test]
fn test_format_quiet_stdin_still_outputs_formatted_content() {
    cargo_bin_cmd!("panache")
        .args(["format", "--quiet"])
        .write_stdin("# Heading\n\nParagraph.")
        .assert()
        .success()
        .stdout(predicate::str::contains("# Heading"))
        .stdout(predicate::str::contains("Paragraph."));
}

#[test]
fn test_format_quiet_global_flag_before_subcommand() {
    let temp_dir = TempDir::new().unwrap();
    let test_file = temp_dir.path().join("test.qmd");
    fs::write(&test_file, "# Heading\n\nParagraph.\n").unwrap();

    cargo_bin_cmd!("panache")
        .args(["--quiet", "format", test_file.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::is_empty());
}

#[test]
fn test_format_dash_reads_stdin() {
    cargo_bin_cmd!("panache")
        .args(["format", "-"])
        .write_stdin("# Heading\n\nParagraph.")
        .assert()
        .success()
        .stdout(predicate::str::contains("# Heading"))
        .stdout(predicate::str::contains("Paragraph."));
}

#[test]
fn test_format_dash_with_stdin_filename_infers_flavor() {
    // .qmd flavor enables Quarto code-cell sugar (#| options).
    cargo_bin_cmd!("panache")
        .args(["format", "--stdin-filename", "doc.qmd", "-"])
        .write_stdin("```{r, echo=FALSE}\n1 + 1\n```\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("#| echo: false"));
}

#[test]
fn test_format_dash_mixed_with_path_errors() {
    let temp_dir = TempDir::new().unwrap();
    let test_file = temp_dir.path().join("test.qmd");
    fs::write(&test_file, "# Heading\n").unwrap();

    cargo_bin_cmd!("panache")
        .args(["format", "-", test_file.to_str().unwrap()])
        .assert()
        .failure()
        .stderr(predicate::str::contains(
            "'-' (stdin) cannot be combined with file path arguments",
        ));
}

// Long input that wraps differently at width 40 vs width 80. At 40, "wraps."
// lands on its own line; at 80, the whole sentence fits on one line.
const WRAP_PROBE: &str = "This is a sentence that fits on one line at width 80 but wraps.\n";

#[test]
fn test_format_option_line_width_overrides_default() {
    let assert = cargo_bin_cmd!("panache")
        .args(["format", "-o", "line-width=40"])
        .write_stdin(WRAP_PROBE)
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout).into_owned();
    assert!(
        stdout.lines().all(|line| line.chars().count() <= 40),
        "expected all lines <= 40 chars, got:\n{stdout}"
    );
    assert!(
        stdout.lines().count() >= 2,
        "expected wrapping to produce >=2 lines, got:\n{stdout}"
    );
}

#[test]
fn test_format_option_line_width_overrides_config() {
    let temp_dir = TempDir::new().unwrap();
    let test_file = temp_dir.path().join("test.md");
    let config_file = temp_dir.path().join(".panache.toml");
    fs::write(&test_file, WRAP_PROBE).unwrap();
    fs::write(&config_file, "line-width = 200\n").unwrap();

    cargo_bin_cmd!("panache")
        .args([
            "format",
            "--config",
            config_file.to_str().unwrap(),
            "-o",
            "line-width=40",
            test_file.to_str().unwrap(),
        ])
        .assert()
        .success();

    let content = fs::read_to_string(&test_file).unwrap();
    assert!(
        content.lines().all(|line| line.chars().count() <= 40),
        "-o line-width=40 should beat config line-width=200, got:\n{content}"
    );
}

#[test]
fn test_format_option_line_width_rejects_zero() {
    cargo_bin_cmd!("panache")
        .args(["format", "-o", "line-width=0"])
        .write_stdin("# Heading\n")
        .assert()
        .failure()
        .stderr(predicate::str::contains("line-width"));
}

#[test]
fn test_format_option_math_line_width_overrides_config() {
    let temp_dir = TempDir::new().unwrap();
    let config_file = temp_dir.path().join("panache.toml");
    fs::write(&config_file, "[format]\nmath-line-width = 16\n").unwrap();

    cargo_bin_cmd!("panache")
        .args([
            "--config",
            config_file.to_str().unwrap(),
            "format",
            "--stdin-filename",
            "doc.qmd",
            "-o",
            "math-line-width=23",
            "-",
        ])
        .write_stdin("$$\naa = bbbbbb = ccccccc\n$$\n")
        .assert()
        .success()
        .stdout("$$\n  aa = bbbbbb = ccccccc\n$$\n");
}

#[test]
fn test_format_option_wrap_preserve_keeps_existing_breaks() {
    let input = "First short line.\nSecond short line.\n";
    let assert = cargo_bin_cmd!("panache")
        .args(["format", "-o", "wrap=preserve"])
        .write_stdin(input)
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout).into_owned();
    assert!(
        stdout.contains("First short line.\nSecond short line."),
        "-o wrap=preserve should keep both breaks, got:\n{stdout}"
    );
}

#[test]
fn test_format_option_rejects_unknown_key() {
    cargo_bin_cmd!("panache")
        .args(["format", "-o", "not-a-real-key=42"])
        .write_stdin("# Heading\n")
        .assert()
        .failure()
        .stderr(predicate::str::contains("not-a-real-key"));
}

#[test]
fn test_format_option_rejects_unknown_extension_with_suggestion() {
    cargo_bin_cmd!("panache")
        .args([
            "format",
            "--isolated",
            "--flavor",
            "pandoc",
            "-o",
            "extensions.east-asian-line-breaks=true",
            "-o",
            "extensions.west-asian-line-breaks=true",
            "-o",
            "wrap=preserve",
        ])
        .write_stdin("# Heading\n")
        .assert()
        .code(2)
        .stdout("")
        .stderr(predicate::str::contains(
            "unknown extension `west-asian-line-breaks` in --option",
        ))
        .stderr(predicate::str::contains(
            "did you mean `east-asian-line-breaks`?",
        ));
}

#[test]
fn test_format_option_rejects_unknown_extension_without_changing_file() {
    let temp_dir = TempDir::new().unwrap();
    let test_file = temp_dir.path().join("test.md");
    let input = "#   Heading\n";
    fs::write(&test_file, input).unwrap();

    cargo_bin_cmd!("panache")
        .args([
            "format",
            "--isolated",
            "--no-cache",
            "-o",
            "extensions.not-a-real-extension=false",
        ])
        .arg(&test_file)
        .assert()
        .code(2)
        .stdout("")
        .stderr(predicate::str::contains(
            "unknown extension `not-a-real-extension` in --option",
        ))
        .stderr(predicate::str::contains("did you mean").not());

    assert_eq!(fs::read_to_string(&test_file).unwrap(), input);
}

#[test]
fn test_format_option_rejects_missing_equals() {
    cargo_bin_cmd!("panache")
        .args(["format", "-o", "line-width"])
        .write_stdin("# Heading\n")
        .assert()
        .failure()
        .stderr(predicate::str::contains("key=value"));
}

#[test]
fn test_format_option_repeatable() {
    let input = "First short line.\nSecond short line.\n";
    let assert = cargo_bin_cmd!("panache")
        .args(["format", "-o", "line-width=40", "-o", "wrap=preserve"])
        .write_stdin(input)
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&assert.get_output().stdout).into_owned();
    assert!(
        stdout.contains("First short line.\nSecond short line."),
        "wrap=preserve should still preserve breaks even with line-width=40, got:\n{stdout}"
    );
}

#[test]
fn test_format_dot_config_exclude_anchors_at_project_root_off_cwd() {
    // A `.config/panache.toml` exclude anchors at the project root (the dir
    // above `.config/`) even when the process cwd is elsewhere — the anchor
    // follows the config, not the cwd.
    let project = TempDir::new().unwrap();
    let elsewhere = TempDir::new().unwrap();
    fs::create_dir_all(project.path().join(".git")).unwrap();
    fs::create_dir_all(project.path().join(".config")).unwrap();
    fs::write(
        project.path().join(".config").join("panache.toml"),
        "exclude = [\"tests/\"]\n",
    )
    .unwrap();
    fs::write(project.path().join("doc.qmd"), "# Included\n\nParagraph.\n").unwrap();
    let excluded_dir = project.path().join("tests");
    fs::create_dir_all(&excluded_dir).unwrap();
    fs::write(
        excluded_dir.join("snapshot.md"),
        "# Excluded\n\nParagraph.\n",
    )
    .unwrap();

    cargo_bin_cmd!("panache")
        .current_dir(elsewhere.path())
        .args(["format", project.path().to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("1 file left unchanged"))
        .stdout(predicate::str::contains("snapshot.md").not());
}

#[test]
fn test_format_explicit_config_exclude_anchors_at_config_dir() {
    // `--config <dir>/panache.toml` excludes resolve relative to <dir>, not the
    // process cwd (today's behavior would anchor at cwd).
    let project = TempDir::new().unwrap();
    let elsewhere = TempDir::new().unwrap();
    let config = project.path().join("panache.toml");
    fs::write(&config, "exclude = [\"tests/\"]\n").unwrap();
    fs::write(project.path().join("doc.qmd"), "# Included\n\nParagraph.\n").unwrap();
    let excluded_dir = project.path().join("tests");
    fs::create_dir_all(&excluded_dir).unwrap();
    fs::write(
        excluded_dir.join("snapshot.md"),
        "# Excluded\n\nParagraph.\n",
    )
    .unwrap();

    cargo_bin_cmd!("panache")
        .current_dir(elsewhere.path())
        .args([
            "format",
            "--config",
            config.to_str().unwrap(),
            project.path().to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("1 file left unchanged"))
        .stdout(predicate::str::contains("snapshot.md").not());
}

#[test]
fn test_format_subdir_target_anchors_at_discovered_config_off_cwd() {
    // Targeting a subdirectory from an unrelated cwd still anchors include
    // globs at the discovered config's dir (the project root), so dropping the
    // old cwd fallback does not regress subdir runs.
    let project = TempDir::new().unwrap();
    let elsewhere = TempDir::new().unwrap();
    fs::create_dir_all(project.path().join(".git")).unwrap();
    let docs = project.path().join("docs");
    let nested = docs.join("guides");
    fs::create_dir_all(&nested).unwrap();
    fs::write(
        project.path().join("panache.toml"),
        "include = [\"docs/**/*.qmd\"]\n",
    )
    .unwrap();
    fs::write(docs.join("index.qmd"), "# Root\n\nParagraph.\n").unwrap();
    fs::write(nested.join("intro.qmd"), "# Nested\n\nParagraph.\n").unwrap();

    cargo_bin_cmd!("panache")
        .current_dir(elsewhere.path())
        .args(["format", "--check", docs.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "All 2 files are correctly formatted",
        ));
}

#[test]
fn test_format_global_xdg_config_exclude_anchors_at_traversal_dir() {
    // The global XDG config has no project location, so its exclude globs
    // resolve relative to the directory being traversed.
    let project = TempDir::new().unwrap();
    let xdg = TempDir::new().unwrap();
    fs::create_dir_all(project.path().join(".git")).unwrap();
    let xdg_panache = xdg.path().join("panache");
    fs::create_dir_all(&xdg_panache).unwrap();
    fs::write(xdg_panache.join("config.toml"), "exclude = [\"tests/\"]\n").unwrap();
    fs::write(project.path().join("doc.qmd"), "# Included\n\nParagraph.\n").unwrap();
    let excluded_dir = project.path().join("tests");
    fs::create_dir_all(&excluded_dir).unwrap();
    fs::write(
        excluded_dir.join("snapshot.md"),
        "# Excluded\n\nParagraph.\n",
    )
    .unwrap();

    cargo_bin_cmd!("panache")
        .current_dir(project.path())
        .env("XDG_CONFIG_HOME", xdg.path())
        .args(["format", project.path().to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicate::str::contains("1 file left unchanged"))
        .stdout(predicate::str::contains("snapshot.md").not());
}

#[test]
fn test_format_discovers_parent_config_from_relative_target() {
    // Issue #441: `panache format --check .` inside a subdirectory must
    // discover a `panache.toml` in an ancestor directory. With the parent
    // config's `wrap = "preserve"` the manual line break survives; without it
    // the default reflow joins the lines and `--check` fails.
    let temp_dir = TempDir::new().unwrap();
    fs::create_dir(temp_dir.path().join(".git")).unwrap();
    fs::write(
        temp_dir.path().join("panache.toml"),
        "[format]\nwrap = \"preserve\"\n",
    )
    .unwrap();
    let subdir = temp_dir.path().join("subdir");
    fs::create_dir(&subdir).unwrap();
    fs::write(subdir.join("doc.md"), "Alpha\nbravo.\n").unwrap();

    cargo_bin_cmd!("panache")
        .current_dir(&subdir)
        .args(["format", "--no-cache", "--check", "."])
        .assert()
        .success();
}

#[test]
fn notebook_format_check_discovery_and_stdin() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("test.ipynb");
    let input = r##"{"nbformat":4,"nbformat_minor":0,"cells":[{"cell_type":"markdown","source":"#   Hello"},{"cell_type":"code","source":"x=  1"}]}"##;
    fs::write(&path, input).unwrap();
    cargo_bin_cmd!("panache")
        .args(["format", "--isolated", "--no-cache", "--check"])
        .arg(&path)
        .assert()
        .code(1);
    assert_eq!(fs::read_to_string(&path).unwrap(), input);
    cargo_bin_cmd!("panache")
        .args(["format", "--isolated", "--no-cache"])
        .arg(dir.path())
        .assert()
        .success();
    let output = fs::read_to_string(&path).unwrap();
    assert_eq!(output, input.replace("#   Hello", "# Hello\\n"));
    cargo_bin_cmd!("panache")
        .args(["format", "--isolated", "--no-cache", "--check"])
        .arg(&path)
        .assert()
        .success();
    cargo_bin_cmd!("panache")
        .args(["format", "--isolated", "--stdin-filename", "test.ipynb"])
        .write_stdin(input)
        .assert()
        .success()
        .stdout(output);
    cargo_bin_cmd!("panache")
        .args(["format", "--isolated", "--range", "1:2"])
        .arg(&path)
        .assert()
        .failure()
        .stderr(predicate::str::contains("--range"));
    cargo_bin_cmd!("panache")
        .args(["lint", "--isolated", "--no-cache"])
        .arg(&path)
        .assert()
        .failure()
        .stderr(predicate::str::contains("formatting only"));
}

#[test]
fn notebook_checkpoints_and_invalid_sources_are_not_rewritten() {
    let dir = TempDir::new().unwrap();
    let checkpoints = dir.path().join(".ipynb_checkpoints");
    fs::create_dir(&checkpoints).unwrap();
    let path = checkpoints.join("test.ipynb");
    let invalid =
        r#"{"nbformat":4,"nbformat_minor":0,"cells":[{"cell_type":"markdown","source":[1]}]}"#;
    fs::write(&path, invalid).unwrap();
    cargo_bin_cmd!("panache")
        .args(["format", "--isolated", "--no-cache"])
        .arg(dir.path())
        .assert()
        .success();
    assert_eq!(fs::read_to_string(&path).unwrap(), invalid);
    cargo_bin_cmd!("panache")
        .args(["format", "--isolated", "--no-cache"])
        .arg(&path)
        .assert()
        .failure()
        .stderr(predicate::str::contains("cell 1"));
    assert_eq!(fs::read_to_string(&path).unwrap(), invalid);
}

#[test]
fn notebook_container_detection_is_independent_of_flavor_override() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("test.ipynb");
    let input = r##"{"nbformat":4,"nbformat_minor":0,"cells":[{"cell_type":"markdown","source":"#   Hello"}]}"##;
    fs::write(&path, input).unwrap();
    cargo_bin_cmd!("panache")
        .args([
            "format",
            "--isolated",
            "--no-cache",
            "--flavor",
            "commonmark",
        ])
        .arg(&path)
        .assert()
        .success();
    let parsed: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    assert_eq!(parsed["cells"][0]["source"], "# Hello\n");
    cargo_bin_cmd!("panache")
        .args(["format", "--isolated", "--flavor", "jupyter"])
        .write_stdin("#   Hello")
        .assert()
        .success()
        .stdout("# Hello\n");
}

#[test]
fn width_aware_wrapping_preserves_markup_and_yaml_whitespace() {
    for mode in ["sentence-wrap", "semantic-wrap"] {
        for (flavor, width, input, expected) in [
            (
                "commonmark",
                "12",
                "Text before <div> some words </div> and after. New words.\n",
                "Text before <div>\n",
            ),
            (
                "pandoc",
                "12",
                "| Header |\n| --- |\n| value |\n\n: [Example](<a path>) and words.\n",
                "[Example](<a path>)",
            ),
            (
                "pandoc",
                "20",
                "> > > | Header |\n> > > | --- |\n> > > | value |\n> > >\n> > > : A long caption with more words.\n",
                "> > > : A long\n> > >   caption",
            ),
            (
                "pandoc",
                "12",
                "---\nmsg: longer\u{a0}text. Another phrase.\n---\n",
                "longer\u{a0}text.\n",
            ),
            (
                "pandoc",
                "40",
                "---\nmsg: >-\n  This item has  two words that should stay together. The next sentence can wrap too.\n---\n",
                "has  two words that should\n",
            ),
            (
                "pandoc",
                "7",
                "---\nmsg: >-\n  宮田 宮田\n---\n",
                "  宮田\n  宮田\n",
            ),
            (
                "pandoc",
                "12",
                "---\nmsg: >-\n  Before a literal line.\n  \tliteral\n  After the literal line.\n---\n",
                "line.\n  \tliteral\n",
            ),
        ] {
            cargo_bin_cmd!("panache")
                .args([
                    "--isolated",
                    "--flavor",
                    flavor,
                    "format",
                    "-o",
                    &format!("wrap={mode}"),
                    "-o",
                    &format!("line-width={width}"),
                    "-",
                ])
                .write_stdin(input)
                .assert()
                .success()
                .stdout(predicate::str::contains(expected));
        }
    }
}

#[test]
fn math_line_width_accounts_for_a_quote_prefix() {
    cargo_bin_cmd!("panache")
        .args([
            "--isolated",
            "--flavor",
            "quarto",
            "format",
            "-o",
            "math-line-width=23",
            "-",
        ])
        .write_stdin("> $$\n> aa = bbbbbb = ccccccc\n> $$\n")
        .assert()
        .success()
        .stdout("> $$\n>   aa = bbbbbb\n>      = ccccccc\n> $$\n");
}

#[test]
fn test_walk_uses_each_inputs_exclusions_independent_of_argument_order() {
    let dir = TempDir::new().unwrap();
    for (project, excluded) in [("a", "'foo.md'"), ("b", "'bar.md', 'extra.md'")] {
        let project = dir.path().join(project);
        fs::create_dir(&project).unwrap();
        fs::write(
            project.join("panache.toml"),
            format!("exclude = [{excluded}]\n"),
        )
        .unwrap();
        for name in ["foo.md", "bar.md"] {
            fs::write(project.join(name), "# Heading\n\nOne\nparagraph.\n").unwrap();
        }
    }

    fs::write(
        dir.path().join("b/extra.md"),
        "# Heading\n\nOne\nparagraph.\n",
    )
    .unwrap();

    for paths in [["a", "b"], ["b", "a"]] {
        cargo_bin_cmd!("panache")
            .current_dir(dir.path())
            .args(["debug", "format", "--json"])
            .args(paths)
            .assert()
            .success()
            .stdout(predicate::str::contains("\"files_checked\": 2"));

        cargo_bin_cmd!("panache")
            .current_dir(dir.path())
            .args(["format", "--no-cache", "--check", "--quiet"])
            .args(paths)
            .assert()
            .code(1)
            .stdout(predicate::str::contains(
                std::path::Path::new("a")
                    .join("bar.md")
                    .display()
                    .to_string(),
            ))
            .stdout(predicate::str::contains(
                std::path::Path::new("b")
                    .join("foo.md")
                    .display()
                    .to_string(),
            ))
            .stdout(
                predicate::str::contains(
                    std::path::Path::new("a")
                        .join("foo.md")
                        .display()
                        .to_string(),
                )
                .not(),
            )
            .stdout(
                predicate::str::contains(
                    std::path::Path::new("b")
                        .join("bar.md")
                        .display()
                        .to_string(),
                )
                .not(),
            );

        cargo_bin_cmd!("panache")
            .current_dir(dir.path())
            .args(["lint", "--no-cache"])
            .args(paths)
            .assert()
            .success()
            .stdout(predicate::str::contains("No issues found in 2 file(s)"));
    }

    cargo_bin_cmd!("panache")
        .current_dir(dir.path())
        .args([
            "format",
            "--no-cache",
            "--force-exclude",
            "--check",
            "a/foo.md",
            "b/bar.md",
        ])
        .assert()
        .success();
}

#[test]
fn test_walk_prunes_excluded_subtrees_before_reading_configs() {
    let dir = TempDir::new().unwrap();
    let root = dir.path();
    for folder in ["nested", "pruned", "nested/skipped"] {
        fs::create_dir_all(root.join(folder)).unwrap();
    }
    fs::write(root.join("panache.toml"), "exclude = ['pruned/']\n").unwrap();
    fs::write(
        root.join("nested/panache.toml"),
        "exclude = ['skipped/']\ninclude = ['*.txt']\n",
    )
    .unwrap();
    fs::write(root.join("pruned/panache.toml"), "[broken").unwrap();
    fs::write(root.join("nested/skipped/panache.toml"), "[broken").unwrap();
    for name in ["root.md", "nested/keep.txt", "nested/skip.md"] {
        fs::write(root.join(name), "# Heading\n\nOne\nparagraph.\n").unwrap();
    }

    cargo_bin_cmd!("panache")
        .current_dir(root)
        .args(["format", "--no-cache", "."])
        .assert()
        .success();

    for name in ["root.md", "nested/keep.txt"] {
        assert_eq!(
            fs::read_to_string(root.join(name)).unwrap(),
            "# Heading\n\nOne paragraph.\n"
        );
    }
    assert_eq!(
        fs::read_to_string(root.join("nested/skip.md")).unwrap(),
        "# Heading\n\nOne\nparagraph.\n"
    );
}
