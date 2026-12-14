use std::collections::HashMap;
use std::fs;
use std::io::{self, IsTerminal, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

use clap::Parser;
use similar::{ChangeTag, TextDiff};

use crate::linter::fix::apply_fixes;
use serde_json::json;

// The development crate also compiles this runtime for in-process tests.
include!("runtime.rs");

mod cache;
mod cli;
mod diagnostic_renderer;
mod inspect;
mod io_context;
use crate::config::{Flavor, WrapMode};
use cache::{
    CachedLintDocument, CliCache, FormatCacheMode, FormatStoreArgs, global_cache_base_dir,
    resolve_cache_dir_for_cli,
};
use cli::{Cli, CliFlavor, ColorMode, Commands, DebugChecks, DebugCommands, ParseOutput};
use diagnostic_renderer::print_diagnostics;
use io_context::IoResultExt;

impl From<CliFlavor> for Flavor {
    fn from(value: CliFlavor) -> Self {
        match value {
            CliFlavor::Pandoc => Flavor::Pandoc,
            CliFlavor::Quarto => Flavor::Quarto,
            CliFlavor::RMarkdown => Flavor::RMarkdown,
            CliFlavor::Gfm => Flavor::Gfm,
            CliFlavor::Jupyter => Flavor::Jupyter,
            CliFlavor::CommonMark => Flavor::CommonMark,
            CliFlavor::MultiMarkdown => Flavor::MultiMarkdown,
            CliFlavor::Mdsvex => Flavor::Mdsvex,
            CliFlavor::Myst => Flavor::Myst,
            CliFlavor::Hugo => Flavor::Hugo,
            CliFlavor::VitePress => Flavor::VitePress,
        }
    }
}

/// Apply CLI `-o key=value` overrides on top of a loaded config.
fn apply_cli_overrides(cfg: &mut crate::Config, overrides: &[String]) -> Result<(), String> {
    let mut extension_overrides: std::collections::HashMap<String, bool> =
        std::collections::HashMap::new();
    for raw in overrides {
        let (key, value) = raw
            .split_once('=')
            .ok_or_else(|| format!("invalid --option `{raw}`: expected key=value"))?;
        let key = key.trim();
        let value = value.trim();
        match key {
            "line-width" | "math-line-width" => {
                let width: std::num::NonZeroUsize = value.parse().map_err(|_| {
                    format!("invalid value for `{key}`: `{value}` (expected positive integer)")
                })?;
                if key == "line-width" {
                    cfg.line_width = width.get();
                } else {
                    cfg.math_line_width = Some(width);
                }
            }
            "wrap" => {
                let mode = match value {
                    "reflow" => WrapMode::Reflow,
                    "sentence" => WrapMode::Sentence,
                    "sentence-wrap" => WrapMode::SentenceWrap,
                    "semantic" => WrapMode::Semantic,
                    "semantic-wrap" => WrapMode::SemanticWrap,
                    "preserve" => WrapMode::Preserve,
                    other => {
                        return Err(format!(
                            "invalid value for `wrap`: `{other}` (expected one of: reflow, sentence, sentence-wrap, semantic, semantic-wrap, preserve)"
                        ));
                    }
                };
                cfg.wrap = Some(mode);
            }
            "smart-punctuation" => {
                cfg.smart_punctuation = Some(match value {
                    "preserve" => crate::config::SmartPunctuation::Preserve,
                    "ascii" => crate::config::SmartPunctuation::Ascii,
                    "unicode" => crate::config::SmartPunctuation::Unicode,
                    other => {
                        return Err(format!(
                            "invalid value for `smart-punctuation`: `{other}` (expected one of: preserve, ascii, unicode)"
                        ));
                    }
                });
            }
            "table-indent" => {
                let indent: usize = value.parse().map_err(|_| {
                    format!(
                        "invalid value for `table-indent`: `{value}` (expected an integer 0, 1, 2, or 3)"
                    )
                })?;
                if indent > 3 {
                    return Err(format!(
                        "invalid value for `table-indent`: `{indent}` (expected 0, 1, 2, or 3)"
                    ));
                }
                cfg.table_indent = indent;
            }
            ext_key if ext_key.starts_with("extensions.") => {
                let name = ext_key["extensions.".len()..].trim();
                if name.is_empty() {
                    return Err(format!(
                        "invalid --option `{raw}`: missing extension name after `extensions.`"
                    ));
                }
                crate::config::validate_extension_name(name, "--option")?;
                let bool_value = match value.to_ascii_lowercase().as_str() {
                    "true" | "1" | "yes" | "on" => true,
                    "false" | "0" | "no" | "off" => false,
                    _ => {
                        return Err(format!(
                            "invalid value for `{ext_key}`: `{value}` (expected boolean: true/false)"
                        ));
                    }
                };
                extension_overrides.insert(name.to_string(), bool_value);
            }
            other => {
                return Err(format!(
                    "unknown config key in --option: `{other}` (supported: line-width, math-line-width, wrap, table-indent, smart-punctuation, extensions.<name>)"
                ));
            }
        }
    }
    if !extension_overrides.is_empty() {
        cfg.extensions.apply_overrides(extension_overrides.clone());
        cfg.formatter_extensions
            .apply_overrides(extension_overrides);
    }
    Ok(())
}

/// Supported file extensions for formatting
const SUPPORTED_EXTENSIONS: &[&str] = &[
    "md",
    "qmd",
    "Rmd",
    "rmd",
    "Rmarkdown",
    "rmarkdown",
    "markdown",
    "mdown",
    "mkd",
    // mdsvex: bare `.svx`. The compound `.svelte.md` ends in `.md`, so it is
    // already accepted by the `md` entry above.
    "svx",
];

fn format_input(
    input: &str,
    cfg: &crate::Config,
    range: Option<(usize, usize)>,
    path: Option<&Path>,
) -> io::Result<String> {
    if path.is_some_and(crate::notebook::is_notebook_path) {
        if range.is_some() {
            return Err(io::Error::other(
                "--range is not supported for notebooks; format a cell in your editor",
            ));
        }
        crate::format_notebook(input, cfg).map_err(|e| {
            io::Error::other(format!("{}: {e}", path.expect("notebook path").display()))
        })
    } else {
        Ok(format(input, Some(cfg.clone()), range))
    }
}

fn init_logger(debug_log: Option<&Path>) {
    let Some(path) = debug_log else {
        env_logger::Builder::from_default_env().init();
        return;
    };

    let mut builder = env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("panache=debug"),
    );
    if let Ok(file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        builder.target(env_logger::Target::Pipe(Box::new(file)));
    }
    builder.format_timestamp_millis();
    builder.init();
    log::info!("LSP debug logging enabled at {}", path.display());
}

fn init_lsp_debug_log() -> io::Result<PathBuf> {
    let mut base = dirs::state_dir().unwrap_or_else(|| PathBuf::from("."));
    base.push("panache");
    fs::create_dir_all(&base).with_path(&base)?;
    base.push("lsp-debug.log");
    Ok(base)
}

struct PathFilters {
    anchor: PathBuf,
    exclude: crate::config::GlobMatcher,
    exclude_directories: crate::config::GlobMatcher,
    include: crate::config::GlobMatcher,
}

fn effective_exclude_patterns(cfg: &crate::Config) -> Vec<String> {
    let mut patterns = cfg.exclude.clone().unwrap_or_else(|| {
        crate::config::DEFAULT_EXCLUDE_PATTERNS
            .iter()
            .map(|s| s.to_string())
            .collect()
    });
    patterns.extend(cfg.extend_exclude.iter().cloned());
    patterns
}

fn effective_include_patterns(cfg: &crate::Config) -> Vec<String> {
    let mut patterns = cfg.include.clone().unwrap_or_else(|| {
        crate::config::DEFAULT_INCLUDE_PATTERNS
            .iter()
            .map(|s| s.to_string())
            .collect()
    });
    patterns.extend(cfg.extend_include.iter().cloned());
    patterns
}

impl PathFilters {
    fn new(cfg: &crate::Config, anchor: PathBuf, notebooks: bool) -> io::Result<Self> {
        let exclude = effective_exclude_patterns(cfg);
        let mut include = effective_include_patterns(cfg);
        if notebooks && cfg.include.is_none() {
            include.push("**/*.ipynb".into());
        }
        Ok(Self {
            anchor,
            exclude: crate::config::GlobMatcher::build(&exclude).map_err(io::Error::other)?,
            exclude_directories: crate::config::GlobMatcher::build_directory_excludes(&exclude)
                .map_err(io::Error::other)?,
            include: crate::config::GlobMatcher::build(&include).map_err(io::Error::other)?,
        })
    }

    fn relative(&self, path: &Path) -> PathBuf {
        relative_path_from_root(path, &self.anchor).unwrap_or_else(|| path.to_path_buf())
    }
}

struct WalkFilters {
    config: Option<PathBuf>,
    isolated: bool,
    root: PathBuf,
    notebooks: bool,
    directories: HashMap<PathBuf, Arc<PathFilters>>,
    error: Option<io::Error>,
}

impl WalkFilters {
    fn for_directory(&mut self, directory: &Path) -> io::Result<&PathFilters> {
        let directory = if self.isolated || self.config.is_some() {
            self.root.clone()
        } else {
            directory.to_path_buf()
        };
        if !self.directories.contains_key(&directory) {
            let inherited = directory
                .parent()
                .and_then(|parent| self.directories.get(parent))
                .filter(|_| {
                    !directory.join(".git").exists()
                        && crate::config::local_project_config(&directory).is_none()
                });
            let filters = if let Some(inherited) = inherited {
                Arc::clone(inherited)
            } else {
                let (cfg, source) = load_config_for_cli(
                    self.config.as_deref(),
                    self.isolated,
                    None,
                    &directory,
                    None,
                    None,
                )?;
                let anchor = crate::config::anchor_dir(&source, &self.root);
                Arc::new(PathFilters::new(&cfg, anchor, self.notebooks)?)
            };
            self.directories.insert(directory.clone(), filters);
        }
        Ok(&self.directories[&directory])
    }
}

fn relative_path_from_root(path: &Path, root: &Path) -> Option<PathBuf> {
    if let Ok(rel) = path.strip_prefix(root) {
        return Some(rel.to_path_buf());
    }
    if let Ok(absolute) = std::path::absolute(path)
        && let Ok(rel) = absolute.strip_prefix(root)
    {
        return Some(rel.to_path_buf());
    }
    let canonical_path = path.canonicalize().ok()?;
    let canonical_root = root.canonicalize().ok()?;
    canonical_path
        .strip_prefix(&canonical_root)
        .ok()
        .map(Path::to_path_buf)
}

/// Expand paths to include all supported files, recursively handling directories
fn expand_paths(
    paths: &[PathBuf],
    config: Option<&Path>,
    isolated: bool,
    force_exclude: bool,
    accept_any_extension: bool,
    notebooks: bool,
) -> io::Result<Vec<PathBuf>> {
    use ignore::WalkBuilder;

    let mut files = Vec::new();
    if let Some(config) = config {
        load_config_for_cli(Some(config), isolated, None, Path::new("."), None, None)?;
    }

    for path in paths {
        let root = target_directory(path)?;
        let mut filters = WalkFilters {
            config: config.map(Path::to_path_buf),
            isolated,
            root: root.clone(),
            notebooks,
            directories: HashMap::new(),
            error: None,
        };

        if path.is_file() {
            let filters = filters.for_directory(&root)?;
            let rel_path = relative_path_from_root(path, &filters.anchor)
                .or_else(|| path.file_name().map(PathBuf::from))
                .unwrap_or_else(|| path.to_path_buf());
            let rel = rel_path.to_string_lossy().replace('\\', "/");
            if force_exclude && filters.exclude.is_match(&rel) {
                continue;
            }
            if crate::notebook::is_notebook_path(path) {
                if notebooks {
                    files.push(path.clone());
                } else {
                    return Err(io::Error::other("notebooks support formatting only"));
                }
            } else if accept_any_extension {
                files.push(path.clone());
            } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                if SUPPORTED_EXTENSIONS.contains(&ext) {
                    files.push(path.clone());
                } else {
                    eprintln!(
                        "Warning: Skipping unsupported file type: {}",
                        path.display()
                    );
                }
            } else {
                eprintln!(
                    "Warning: Skipping file without extension: {}",
                    path.display()
                );
            }
        } else if path.is_dir() {
            filters.for_directory(&root)?;
            let filters = Arc::new(Mutex::new(filters));
            let directory_filters = Arc::clone(&filters);
            let walker = WalkBuilder::new(path)
                .hidden(false)
                .git_ignore(true)
                .git_global(true)
                .filter_entry(move |entry| {
                    if !entry.file_type().is_some_and(|kind| kind.is_dir()) {
                        return true;
                    }
                    let directory = entry.path().parent().unwrap_or(Path::new("."));
                    let mut state = directory_filters.lock().unwrap();
                    if state.error.is_some() {
                        return false;
                    }
                    // The parent decides whether this subtree can be entered.
                    match state.for_directory(directory) {
                        Ok(filters) => {
                            let relative = filters.relative(entry.path());
                            let relative = relative.to_string_lossy().replace('\\', "/");
                            !filters.exclude_directories.is_match(&relative)
                        }
                        Err(error) => {
                            state.error = Some(error);
                            false
                        }
                    }
                })
                .build();

            for entry in walker {
                let mut state = filters.lock().unwrap();
                if let Some(error) = state.error.take() {
                    return Err(error);
                }
                let entry = entry.map_err(io::Error::other)?;
                let entry_path = entry.path();
                if entry.file_type().is_some_and(|kind| kind.is_dir()) {
                    state.for_directory(entry_path)?;
                    continue;
                }
                let directory = entry_path.parent().unwrap_or(Path::new("."));
                let filters = state.for_directory(directory)?;
                let relative = filters.relative(entry_path);
                let rel = relative.to_string_lossy().replace('\\', "/");
                if filters.exclude.is_match(&rel) || !filters.include.is_match(&rel) {
                    continue;
                }
                if !notebooks && crate::notebook::is_notebook_path(entry_path) {
                    continue;
                }
                if entry_path.is_file() {
                    files.push(entry_path.to_path_buf());
                }
            }
            if let Some(error) = filters.lock().unwrap().error.take() {
                return Err(error);
            }
        } else {
            eprintln!("Warning: Path not found: {}", path.display());
        }
    }

    Ok(files)
}

/// Effective worker count for processing `n_files` items. Returns 1 when
/// `n_files <= 1` (no point spinning up rayon for one item) or when the user
/// explicitly forces serial via `--jobs 1`. A `cli_jobs` of 0 means auto:
/// fall back to `available_parallelism()`.
fn effective_parallelism(cli_jobs: usize, n_files: usize) -> usize {
    if n_files <= 1 || cli_jobs == 1 {
        return 1;
    }
    if cli_jobs > 0 {
        return cli_jobs.min(n_files);
    }
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(n_files)
}

/// Per-file share of the shared external-tool budget when the outer pool
/// processes `workers` files concurrently.
///
/// The shared budget ([`crate::init_external_tool_budget`]) caps the *global*
/// live-subprocess count, so each in-flight file may dispatch up to its share
/// without the total ever exceeding the user-configured ceiling. Splitting the
/// budget — rather than forcing 1-per-file — lets a handful of files still
/// saturate it (3 files, budget 8 → 3 each; the budget then caps live
/// subprocesses at 8), while a large batch collapses to 1-per-file
/// (`workers >= budget`) and avoids oversubscribing threads across many inner
/// pools.
fn per_file_external_parallel(budget: usize, workers: usize) -> usize {
    budget.div_ceil(workers.max(1)).max(1)
}

/// Build a rayon thread pool sized to `n` workers.
fn build_pool(n: usize) -> rayon::ThreadPool {
    rayon::ThreadPoolBuilder::new()
        .num_threads(n)
        .thread_name(|i| format!("panache-worker-{i}"))
        .build()
        .expect("failed to build rayon thread pool")
}

/// Parse a range string like "5:10" into (start_line, end_line)
fn parse_range(range_str: &str) -> Result<(usize, usize), String> {
    let parts: Vec<&str> = range_str.split(':').collect();
    if parts.len() != 2 {
        return Err(format!(
            "Invalid range format '{}'. Expected START:END (e.g., 5:10)",
            range_str
        ));
    }

    let start = parts[0]
        .parse::<usize>()
        .map_err(|_| format!("Invalid start line '{}'", parts[0]))?;
    let end = parts[1]
        .parse::<usize>()
        .map_err(|_| format!("Invalid end line '{}'", parts[1]))?;

    if start == 0 || end == 0 {
        return Err("Line numbers must be 1-indexed (start from 1)".to_string());
    }

    if start > end {
        return Err(format!(
            "Start line ({}) must be less than or equal to end line ({})",
            start, end
        ));
    }

    Ok((start, end))
}

fn read_all(path: Option<&PathBuf>) -> io::Result<String> {
    match path {
        Some(p) => fs::read_to_string(p).with_path(p),
        None => {
            let mut buf = String::new();
            io::stdin().read_to_string(&mut buf)?;
            Ok(buf)
        }
    }
}

/// Exit with a clap-rendered usage error for `subcommand` (its own `Usage:`
/// line, the `--help` pointer, and clap's exit code 2), so an argument mistake
/// we diagnose ourselves is spelled exactly like one clap caught.
/// `subcommand` is a space-separated path, so a nested command (`debug format`)
/// reports its own usage rather than its parent's.
fn usage_error(subcommand: &str, kind: clap::error::ErrorKind, message: &str) -> ! {
    let mut cmd = <Cli as clap::CommandFactory>::command();
    for name in subcommand.split_whitespace() {
        cmd = match cmd.find_subcommand(name) {
            Some(sub) => sub.clone(),
            None => <Cli as clap::CommandFactory>::command(),
        };
    }
    // Fetched off a freshly built `Command`, the subcommand has no bin name yet,
    // so name it or the usage line reads `Usage: format …`.
    cmd.bin_name(format!("panache {subcommand}"))
        .error(kind, message)
        .exit()
}

/// The "nothing to read" usage errors, one per subcommand. Each names `-` so the
/// way out of the trap rides in the message that reports it.
const FORMAT_MISSING_INPUT: &str =
    "no input paths; pass files or directories to format, or `-` to read from stdin";
const LINT_MISSING_INPUT: &str =
    "no input paths; pass files or directories to lint, or `-` to read from stdin";
const DEBUG_FORMAT_MISSING_INPUT: &str =
    "no input paths; pass files or directories to check, or `-` to read from stdin";
const PARSE_MISSING_INPUT: &str = "no input path; pass a file to parse, or `-` to read from stdin";

/// A positional-argument mistake, rendered as a clap usage error by
/// [`normalize_input_paths_or_exit`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InputError {
    /// `-` was mixed with file paths; there is no sane order to read them in.
    StdinWithPaths,
    /// Nothing to read: no paths, and stdin is an interactive terminal.
    NoInput,
}

/// Treat the `-` argument as the conventional Unix stdin sentinel: collapse
/// `["-"]` to an empty list (which the subcommands already interpret as
/// "read from stdin"). Mixing `-` with real paths is ambiguous, so reject it.
///
/// An *empty* list means stdin too, but implicitly, and that is the one case
/// that can strand a user at a prompt. Bare `panache format` reads stdin,
/// matching rustfmt/gofmt/clang-format: right behind a pipe, and a trap at a
/// terminal, where a new user expecting the current directory to be formatted
/// instead sees the process hang on a terminal it is quietly reading. So no
/// paths *and* an interactive stdin is a usage error naming `-`, while an
/// explicit `-` is never gated — that is the spelling for asking on purpose.
///
/// The terminal check is the whole gate, and it is deliberately narrow: it can
/// only fire where a human is typing, never behind a pipe, a redirect, a
/// heredoc, or a CI runner, so no scripted invocation changes behavior. Taking
/// `stdin_is_terminal` as an argument (as `resolve_color` does for stdout) keeps
/// the decision testable without a pty.
fn normalize_input_paths(
    files: Vec<PathBuf>,
    stdin_is_terminal: bool,
) -> Result<Vec<PathBuf>, InputError> {
    let has_dash = files.iter().any(|p| p.as_os_str() == "-");
    if !has_dash {
        if files.is_empty() && stdin_is_terminal {
            return Err(InputError::NoInput);
        }
        return Ok(files);
    }
    if files.len() > 1 {
        return Err(InputError::StdinWithPaths);
    }
    Ok(Vec::new())
}

/// Same convention as [`normalize_input_paths`] for the `parse` subcommand,
/// which takes a single optional path.
fn normalize_parse_path(
    file: Option<PathBuf>,
    stdin_is_terminal: bool,
) -> Result<Option<PathBuf>, InputError> {
    match file {
        Some(p) if p.as_os_str() == "-" => Ok(None),
        None if stdin_is_terminal => Err(InputError::NoInput),
        other => Ok(other),
    }
}

/// [`normalize_input_paths`] against the real stdin, exiting on a usage mistake.
/// `missing` spells the "nothing to read" case in the subcommand's own terms.
fn normalize_input_paths_or_exit(
    files: Vec<PathBuf>,
    subcommand: &str,
    missing: &str,
) -> Vec<PathBuf> {
    match normalize_input_paths(files, io::stdin().is_terminal()) {
        Ok(files) => files,
        Err(err) => input_usage_error(subcommand, missing, err),
    }
}

/// [`normalize_parse_path`] against the real stdin, exiting on a usage mistake.
fn normalize_parse_path_or_exit(file: Option<PathBuf>) -> Option<PathBuf> {
    match normalize_parse_path(file, io::stdin().is_terminal()) {
        Ok(file) => file,
        Err(err) => input_usage_error("parse", PARSE_MISSING_INPUT, err),
    }
}

fn input_usage_error(subcommand: &str, missing: &str, err: InputError) -> ! {
    match err {
        InputError::StdinWithPaths => usage_error(
            subcommand,
            clap::error::ErrorKind::ArgumentConflict,
            "'-' (stdin) cannot be combined with file path arguments",
        ),
        InputError::NoInput => usage_error(
            subcommand,
            clap::error::ErrorKind::MissingRequiredArgument,
            missing,
        ),
    }
}

fn file_count_label(count: usize, singular: &str, plural: &str) -> String {
    if count == 1 {
        format!("{count} {singular}")
    } else {
        format!("{count} {plural}")
    }
}

fn remove_dir_if_exists(path: &Path) -> io::Result<bool> {
    let mut attempt: usize = 0;
    loop {
        match fs::remove_dir_all(path) {
            Ok(()) => return Ok(true),
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(err) => {
                if !should_retry_remove(&err, attempt) {
                    return Err(err).with_path(path);
                }
                std::thread::sleep(std::time::Duration::from_millis(25u64 << attempt));
                attempt += 1;
            }
        }
    }
}

// Windows AV / Search Indexer can briefly hold open handles on freshly-written
// files, surfacing as PermissionDenied from `remove_dir_all`. Back off and try
// again before giving up.
#[cfg(windows)]
fn should_retry_remove(err: &io::Error, attempt: usize) -> bool {
    attempt < 5 && err.kind() == io::ErrorKind::PermissionDenied
}

#[cfg(not(windows))]
fn should_retry_remove(_err: &io::Error, _attempt: usize) -> bool {
    false
}

/// Walk `path` and return `(file_count, total_bytes)` for every regular file beneath it.
/// Returns `None` if the directory does not exist. Inaccessible entries are skipped.
fn summarize_dir(path: &Path) -> io::Result<Option<(usize, u64)>> {
    if !path.exists() {
        return Ok(None);
    }
    let mut files = 0usize;
    let mut bytes = 0u64;
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = match fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(err) if err.kind() == io::ErrorKind::NotFound => continue,
            Err(err) => return Err(err).with_path(&dir),
        };
        for entry in entries.flatten() {
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_dir() {
                stack.push(entry.path());
            } else if file_type.is_file()
                && let Ok(meta) = entry.metadata()
            {
                files += 1;
                bytes = bytes.saturating_add(meta.len());
            }
        }
    }
    Ok(Some((files, bytes)))
}

/// Format a byte count using IEC binary units (KiB/MiB/GiB), or plain bytes under 1 KiB.
fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    let bytes_f = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes_f < KIB * KIB {
        format!("{:.1} KiB", bytes_f / KIB)
    } else if bytes_f < KIB * KIB * KIB {
        format!("{:.2} MiB", bytes_f / (KIB * KIB))
    } else {
        format!("{:.2} GiB", bytes_f / (KIB * KIB * KIB))
    }
}

fn format_clean_summary(summary: Option<(usize, u64)>) -> String {
    match summary {
        Some((files, bytes)) => {
            let file_word = if files == 1 { "file" } else { "files" };
            format!(" ({files} {file_word}, {})", format_bytes(bytes))
        }
        None => String::new(),
    }
}

fn open_cli_cache_best_effort(
    cfg: &crate::Config,
    explicit_config: Option<&Path>,
    start_dir: &Path,
) -> Option<CliCache> {
    match CliCache::open(cfg, explicit_config, start_dir) {
        Ok(cache) => cache,
        Err(err) => {
            log::warn!("Disabling CLI cache for this run: {err}");
            None
        }
    }
}

fn start_dir_for(input_path: Option<&Path>) -> io::Result<PathBuf> {
    if let Some(p) = input_path {
        Ok(p.parent().unwrap_or(Path::new(".")).to_path_buf())
    } else {
        std::env::current_dir()
    }
}

fn target_directory(path: &Path) -> io::Result<PathBuf> {
    if path.is_dir() {
        Ok(path.to_path_buf())
    } else {
        start_dir_for(Some(path))
    }
}

fn has_explicit_file_targets(paths: &[PathBuf]) -> bool {
    paths.iter().any(|path| !path.is_dir())
}

fn load_config_for_cli(
    config_path: Option<&Path>,
    isolated: bool,
    cli_cache_dir: Option<&Path>,
    start_dir: &Path,
    input_path: Option<&Path>,
    flavor_override: Option<Flavor>,
) -> io::Result<(crate::Config, crate::config::ConfigSource)> {
    let (cfg, source, _) = load_config_for_cli_with_chain(
        config_path,
        isolated,
        cli_cache_dir,
        start_dir,
        input_path,
        flavor_override,
    )?;
    Ok((cfg, source))
}

fn load_config_for_cli_with_chain(
    config_path: Option<&Path>,
    isolated: bool,
    cli_cache_dir: Option<&Path>,
    start_dir: &Path,
    input_path: Option<&Path>,
    flavor_override: Option<Flavor>,
) -> io::Result<(crate::Config, crate::config::ConfigSource, Vec<PathBuf>)> {
    let mut loaded = if !isolated {
        crate::config::load_with_chain(config_path, start_dir, input_path, flavor_override)?
    } else {
        let mut cfg = crate::Config::default();
        // Delegate to the canonical flavor defaults so `--isolated` stays in
        // lockstep with the config-file path (notably mdsvex's `.svx` and the
        // compound `.svelte.md`); a reduced match here previously omitted them.
        let isolated_flavor = flavor_override
            .or_else(|| input_path.and_then(|p| crate::config::detect_flavor_from_path(p, &cfg)));

        if let Some(flavor) = isolated_flavor {
            cfg.flavor = flavor;
            cfg.extensions = crate::config::Extensions::for_flavor(flavor);
            cfg.formatter_extensions = crate::config::FormatterExtensions::for_flavor(flavor);
        }
        (cfg, crate::config::ConfigSource::None, Vec::new())
    };

    if let Some(cache_dir) = cli_cache_dir {
        loaded.0.cache_dir = Some(cache_dir.to_string_lossy().to_string());
    }

    Ok(loaded)
}

fn color_enabled(mode: ColorMode, no_color: bool) -> bool {
    resolve_color(
        mode,
        no_color,
        std::env::var_os("NO_COLOR").is_some(),
        std::env::var_os("TERM").as_deref(),
        io::stdout().is_terminal(),
    )
}

fn resolve_color(
    mode: ColorMode,
    no_color_flag: bool,
    no_color_env: bool,
    term_env: Option<&std::ffi::OsStr>,
    stdout_is_terminal: bool,
) -> bool {
    if no_color_flag {
        return false;
    }
    match mode {
        ColorMode::Always => true,
        ColorMode::Never => false,
        ColorMode::Auto => {
            if no_color_env {
                return false;
            }
            match term_env {
                Some(term) if term == "dumb" => return false,
                None => return false,
                _ => {}
            }
            stdout_is_terminal
        }
    }
}

fn print_diff(file_path: &str, original: &str, formatted: &str, use_color: bool) {
    let diff = TextDiff::from_lines(original, formatted);

    for (idx, group) in diff.grouped_ops(3).iter().enumerate() {
        if idx > 0 {
            println!("---");
        }

        // Print header similar to rustfmt
        println!("Diff in {}:{}:", file_path, group[0].old_range().start + 1);

        for op in group {
            for change in diff.iter_changes(op) {
                let (sign, style) = match change.tag() {
                    ChangeTag::Delete => ("-", "\x1b[31m"), // red
                    ChangeTag::Insert => ("+", "\x1b[32m"), // green
                    ChangeTag::Equal => (" ", "\x1b[0m"),   // normal
                };

                if use_color {
                    print!("{}{}{}", style, sign, change.value());
                } else {
                    print!("{}{}", sign, change.value());
                }

                // Reset color at end of line if it was colored
                if use_color && change.tag() != ChangeTag::Equal {
                    print!("\x1b[0m");
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
enum CheckKind {
    Losslessness,
    Idempotency,
}

impl CheckKind {
    fn label(self) -> &'static str {
        match self {
            CheckKind::Losslessness => "losslessness",
            CheckKind::Idempotency => "idempotency",
        }
    }
}

fn sanitize_path_for_filename(path: &str) -> String {
    path.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

#[derive(Clone)]
struct DebugFailure {
    kind: CheckKind,
    left: String,
    right: String,
}

fn build_debug_failure_report(
    checks: DebugChecks,
    files_checked: usize,
    failures: &[(String, DebugFailure)],
) -> String {
    let mut out = String::new();
    out.push_str("# Debug-format regression report\n\n");
    out.push_str(&format!(
        "- Checks: `{}`\n- Files checked: {}\n- Failures: {}\n\n",
        format!("{:?}", checks).to_lowercase(),
        files_checked,
        failures.len()
    ));

    if failures.is_empty() {
        out.push_str("All checks passed.\n");
        return out;
    }

    out.push_str("## Failures\n\n");
    for (idx, (file, failure)) in failures.iter().enumerate() {
        let diff = TextDiff::from_lines(&failure.left, &failure.right);
        let location_line = diff
            .grouped_ops(0)
            .first()
            .and_then(|group| group.first().map(|op| op.old_range().start + 1))
            .unwrap_or(1);

        out.push_str(&format!(
            "### {}. `{}` ({})\n\n",
            idx + 1,
            file,
            failure.kind.label()
        ));
        out.push_str(&format!("- Approx. diff start line: {}\n\n", location_line));
        out.push_str("```diff\n");
        for change in diff.iter_all_changes() {
            let sign = match change.tag() {
                ChangeTag::Delete => "-",
                ChangeTag::Insert => "+",
                ChangeTag::Equal => " ",
            };
            out.push_str(sign);
            out.push_str(change.value());
        }
        out.push_str("```\n\n");
    }

    out
}

#[derive(Default)]
struct DebugRunArtifacts {
    losslessness: Option<(String, String)>,
    idempotency: Option<(String, String, String)>,
    failures: Vec<DebugFailure>,
}

fn write_debug_artifacts(
    dump_dir: &Path,
    stem: &str,
    artifacts: &DebugRunArtifacts,
    dump_passes: bool,
) -> io::Result<()> {
    fs::create_dir_all(dump_dir).with_path(dump_dir)?;

    // The artifact paths are built inline, so route every write through a
    // helper rather than binding each one just to name it in the error.
    let write = |name: String, contents: &str| -> io::Result<()> {
        let path = dump_dir.join(name);
        fs::write(&path, contents).with_path(&path)
    };

    if let Some((input, tree_text)) = artifacts.losslessness.as_ref()
        && (dump_passes
            || artifacts
                .failures
                .iter()
                .any(|failure| matches!(failure.kind, CheckKind::Losslessness)))
    {
        write(format!("{stem}.losslessness.input.txt"), input)?;
        write(format!("{stem}.losslessness.parsed.txt"), tree_text)?;
    }

    if let Some((input, once, twice)) = artifacts.idempotency.as_ref()
        && (dump_passes
            || artifacts
                .failures
                .iter()
                .any(|failure| matches!(failure.kind, CheckKind::Idempotency)))
    {
        write(format!("{stem}.idempotency.input.txt"), input)?;
        write(format!("{stem}.idempotency.once.txt"), once)?;
        write(format!("{stem}.idempotency.twice.txt"), twice)?;
    }

    for failure in &artifacts.failures {
        let kind = failure.kind.label();
        write(format!("{stem}.{kind}.left.txt"), &failure.left)?;
        write(format!("{stem}.{kind}.right.txt"), &failure.right)?;
    }

    Ok(())
}

fn run_debug_checks_for_content(
    input: &str,
    cfg: &crate::Config,
    checks: DebugChecks,
    target_label: &str,
    path: Option<&Path>,
) -> io::Result<DebugRunArtifacts> {
    let notebook = path.is_some_and(crate::notebook::is_notebook_path);
    let notebook_error = |error| io::Error::other(format!("{target_label}: {error}"));
    let check_losslessness = matches!(checks, DebugChecks::Losslessness | DebugChecks::All);
    let check_idempotency = matches!(checks, DebugChecks::Idempotency | DebugChecks::All);
    let mut artifacts = DebugRunArtifacts::default();
    log::debug!(
        "debug format: start checks={} target={}",
        format!("{:?}", checks).to_lowercase(),
        target_label
    );

    if check_losslessness {
        log::debug!("debug format: losslessness start target={}", target_label);
        let tree_text = if notebook {
            crate::notebook::reparse_notebook(input, cfg).map_err(notebook_error)?
        } else {
            parse(input, Some(cfg.clone())).text().to_string()
        };
        artifacts.losslessness = Some((input.to_string(), tree_text.clone()));
        if input != tree_text {
            artifacts.failures.push(DebugFailure {
                kind: CheckKind::Losslessness,
                left: input.to_string(),
                right: tree_text,
            });
        }
        log::debug!("debug format: losslessness end target={}", target_label);
    }

    let check_container = notebook && check_losslessness;
    if check_idempotency || check_container {
        log::debug!(
            "debug format: first format pass start target={}",
            target_label
        );
        let once = format_input(input, cfg, None, path)?;
        log::debug!(
            "debug format: first format pass end target={}",
            target_label
        );
        if check_container {
            let mask = |content| {
                crate::notebook::notebook_without_markdown(content).map_err(notebook_error)
            };
            let before = mask(input)?;
            let after = mask(&once)?;
            if before != after {
                artifacts.failures.push(DebugFailure {
                    kind: CheckKind::Losslessness,
                    left: before,
                    right: after,
                });
            }
        }

        if check_idempotency {
            log::debug!(
                "debug format: idempotency pass2 start target={}",
                target_label
            );
            let twice = format_input(&once, cfg, None, path)?;
            log::debug!(
                "debug format: idempotency pass2 end target={}",
                target_label
            );
            artifacts.idempotency = Some((input.to_string(), once.clone(), twice.clone()));
            if once != twice {
                artifacts.failures.push(DebugFailure {
                    kind: CheckKind::Idempotency,
                    left: once,
                    right: twice,
                });
            }
        }
    }

    log::debug!(
        "debug format: end target={} failures={}",
        target_label,
        artifacts.failures.len()
    );
    Ok(artifacts)
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        // `Result`'s own `Termination` renders the error with `Debug`, which
        // leaks the `io::Error` wrapper (`Custom { kind: InvalidData, .. }`).
        // Print `Display` instead so the user sees only the message, and keep
        // the exit code `Result` would have produced.
        Err(err) => {
            eprintln!("Error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> io::Result<()> {
    let cli = Cli::parse();
    let use_color = color_enabled(cli.color, cli.no_color);
    crate::set_warning_color_override(use_color);
    let debug_log = match &cli.command {
        Commands::Lsp { debug } if *debug => Some(init_lsp_debug_log()?),
        _ => None,
    };
    init_logger(debug_log.as_deref());

    match cli.command {
        Commands::Inspect { file, json, option } => {
            let input_path = file.as_deref().or(cli.stdin_filename.as_deref());
            if input_path.is_some_and(crate::notebook::is_notebook_path) {
                return Err(io::Error::other("notebooks support formatting only"));
            }
            let start_dir = start_dir_for(input_path)?;
            let (mut cfg, source, chain) = load_config_for_cli_with_chain(
                cli.config.as_deref(),
                cli.isolated,
                cli.cache_dir.as_deref(),
                &start_dir,
                input_path,
                cli.flavor.map(Flavor::from),
            )?;
            apply_cli_overrides(&mut cfg, &option).map_err(io::Error::other)?;
            inspect::write_report(io::stdout().lock(), &cfg, &source, &chain, json)
        }
        Commands::Parse { file, to, json } => {
            let file = normalize_parse_path_or_exit(file);
            let input_path = file.as_deref().or(cli.stdin_filename.as_deref());
            if input_path.is_some_and(crate::notebook::is_notebook_path) {
                return Err(io::Error::other("notebooks support formatting only"));
            }
            let start_dir = start_dir_for(input_path)?;
            let (cfg, cfg_source) = load_config_for_cli(
                cli.config.as_deref(),
                cli.isolated,
                cli.cache_dir.as_deref(),
                &start_dir,
                input_path,
                cli.flavor.map(Flavor::from),
            )?;

            if let Some(path) = cfg_source.path() {
                log::debug!("Using config from: {}", path.display());
            } else {
                log::debug!("Using default config");
            }

            let input = read_all(file.as_ref())?;
            let parser_options = cfg.parser_options();
            let tree = parse(&input, Some(cfg));
            if let Some(json_path) = json {
                let json_value = crate::syntax::cst_to_json(&tree);
                let json_output =
                    serde_json::to_string_pretty(&json_value).map_err(io::Error::other)?;
                fs::write(&json_path, json_output).with_path(&json_path)?;
            }
            if !cli.quiet {
                match to {
                    ParseOutput::Cst => println!("{:#?}", tree),
                    ParseOutput::PandocAst => {
                        println!(
                            "{}",
                            crate::parser::to_pandoc_ast_with_options(&tree, &parser_options)
                        );
                    }
                    ParseOutput::PandocJson => {
                        println!(
                            "{}",
                            crate::parser::to_pandoc_json_with_options(&tree, &parser_options)
                        );
                    }
                }
            }
            Ok(())
        }
        Commands::Format {
            files,
            check,
            range,
            force_exclude,
            option,
        } => {
            let files = normalize_input_paths_or_exit(files, "format", FORMAT_MISSING_INPUT);
            // Parse range if provided (only valid for single file or stdin)
            let parsed_range = if let Some(range_str) = range {
                if files.len() > 1 {
                    eprintln!("Error: --range cannot be used with multiple files");
                    std::process::exit(1);
                }
                match parse_range(&range_str) {
                    Ok(r) => Some(r),
                    Err(e) => {
                        eprintln!("Error: {}", e);
                        std::process::exit(1);
                    }
                }
            } else {
                None
            };

            // Handle stdin case
            if files.is_empty() {
                let start_dir = start_dir_for(cli.stdin_filename.as_deref())?;
                let (mut cfg, cfg_source) = load_config_for_cli(
                    cli.config.as_deref(),
                    cli.isolated,
                    cli.cache_dir.as_deref(),
                    &start_dir,
                    cli.stdin_filename.as_deref(),
                    cli.flavor.map(Flavor::from),
                )?;
                if let Err(err) = apply_cli_overrides(&mut cfg, &option) {
                    eprintln!("Error: {err}");
                    std::process::exit(2);
                }

                if let Some(path) = cfg_source.path() {
                    log::debug!("Using config from: {}", path.display());
                } else {
                    log::debug!("Using default config");
                }

                let input = read_all(None)?;
                let output =
                    format_input(&input, &cfg, parsed_range, cli.stdin_filename.as_deref())?;

                if check {
                    if input != output {
                        print_diff("<stdin>", &input, &output, use_color);
                        std::process::exit(1);
                    }
                } else {
                    // Stdin: output to stdout
                    print!("{output}");
                }

                return Ok(());
            }

            // Expand paths (handle directories)
            // The shared cache uses a stable anchor for the invocation.
            let traversal_anchor = files.iter().min().map(PathBuf::as_path);
            let traversal_start_dir = match traversal_anchor {
                Some(path) => target_directory(path)?,
                None => start_dir_for(None)?,
            };
            let (traversal_cfg, _) = load_config_for_cli(
                cli.config.as_deref(),
                cli.isolated,
                cli.cache_dir.as_deref(),
                &traversal_start_dir,
                traversal_anchor,
                cli.flavor.map(Flavor::from),
            )?;
            let expanded_files = expand_paths(
                &files,
                cli.config.as_deref(),
                cli.isolated,
                force_exclude,
                cli.flavor.is_some(),
                true,
            )?;
            let mut cache = if cli.no_cache || !traversal_cfg.cache {
                None
            } else {
                open_cli_cache_best_effort(
                    &traversal_cfg,
                    cli.config.as_deref(),
                    &traversal_start_dir,
                )
            };

            if expanded_files.is_empty() {
                if force_exclude {
                    return Ok(());
                }
                if has_explicit_file_targets(&files) {
                    eprintln!("Error: No supported files found");
                    std::process::exit(1);
                }
                if !cli.quiet {
                    println!("No supported files found");
                }
                return Ok(());
            }

            // Per-file work runs either serially or across a rayon pool. Inner
            // external-formatter parallelism is forced to 1 when running multiple
            // files in parallel — benchmarks showed nested rayon pools over-
            // subscribe the CPU once the outer loop saturates cores.
            let workers = effective_parallelism(cli.jobs, expanded_files.len());
            let parallel = workers > 1;

            struct FormatOutcome {
                file_path: PathBuf,
                input: String,
                output: String,
            }

            let cache_shared: Option<Arc<Mutex<CliCache>>> =
                cache.take().map(|c| Arc::new(Mutex::new(c)));

            let process_file = |file_path: &PathBuf| -> io::Result<FormatOutcome> {
                let start_dir = file_path.parent().unwrap_or(Path::new(".")).to_path_buf();
                let (mut cfg, cfg_source) = load_config_for_cli(
                    cli.config.as_deref(),
                    cli.isolated,
                    cli.cache_dir.as_deref(),
                    &start_dir,
                    Some(file_path),
                    cli.flavor.map(Flavor::from),
                )?;
                if let Err(err) = apply_cli_overrides(&mut cfg, &option) {
                    eprintln!("Error: {err}");
                    std::process::exit(2);
                }
                // Size the shared external-tool budget from the user-configured
                // value, then split that ceiling across the files processed
                // concurrently so a few files can saturate it while a large
                // batch stays at ~1-per-file.
                crate::init_external_tool_budget(cfg.external_max_parallel);
                if parallel {
                    cfg.external_max_parallel =
                        per_file_external_parallel(cfg.external_max_parallel, workers);
                }

                if let Some(path) = cfg_source.path() {
                    log::debug!("Using config from: {}", path.display());
                } else {
                    log::debug!("Using default config");
                }

                let input = fs::read_to_string(file_path).with_path(file_path)?;
                let mode = if check {
                    FormatCacheMode::Check
                } else {
                    FormatCacheMode::Write
                };

                let output = if parsed_range.is_none() {
                    if let Some(cache_handle) = cache_shared.as_ref() {
                        let file_fingerprint = CliCache::file_fingerprint(&input);
                        let config_fingerprint = CliCache::config_fingerprint(&cfg);
                        let tool_fingerprint = CliCache::tool_fingerprint();
                        let cached = {
                            let guard = cache_handle.lock().unwrap();
                            if guard.supports_format_mode(&cfg, mode) {
                                guard
                                    .get_format(
                                        file_path,
                                        mode,
                                        &file_fingerprint,
                                        &config_fingerprint,
                                        &tool_fingerprint,
                                    )
                                    .map(|hit| hit.1)
                            } else {
                                None
                            }
                        };
                        if let Some(cached) = cached {
                            cached
                        } else {
                            let output = format_input(&input, &cfg, parsed_range, Some(file_path))?;
                            let mut guard = cache_handle.lock().unwrap();
                            if guard.supports_format_mode(&cfg, mode) {
                                let unchanged = input == output;
                                guard.put_format(
                                    file_path,
                                    mode,
                                    FormatStoreArgs {
                                        file_fingerprint,
                                        config_fingerprint,
                                        tool_fingerprint,
                                        unchanged,
                                        output: output.clone(),
                                    },
                                );
                            }
                            output
                        }
                    } else {
                        format_input(&input, &cfg, parsed_range, Some(file_path))?
                    }
                } else {
                    format_input(&input, &cfg, parsed_range, Some(file_path))?
                };

                Ok(FormatOutcome {
                    file_path: file_path.clone(),
                    input,
                    output,
                })
            };

            let outcomes: Vec<io::Result<FormatOutcome>> = if parallel {
                use rayon::prelude::*;
                let pool = build_pool(workers);
                pool.install(|| expanded_files.par_iter().map(&process_file).collect())
            } else {
                expanded_files.iter().map(&process_file).collect()
            };

            // Recover the cache for the final flush.
            if let Some(handle) = cache_shared {
                cache = Some(
                    Arc::try_unwrap(handle)
                        .map_err(|_| {
                            io::Error::other("cache Arc still shared after parallel pass")
                        })?
                        .into_inner()
                        .map_err(|e| io::Error::other(format!("cache mutex poisoned: {e}")))?,
                );
            }

            // Sequential post-pass: emit messages, write files, tally counters.
            // Keeps output deterministic in input order.
            let mut all_formatted = true;
            let mut reformatted_count = 0usize;
            let mut unchanged_count = 0usize;
            let mut changed_count = 0usize;
            for outcome in outcomes {
                let o = outcome?;
                if check {
                    if o.input != o.output {
                        // `--check` writes nothing, so the diff is normally the
                        // only account of what would change; `--quiet` trades it
                        // for the file list plus a summary, for callers (a CI
                        // step over a wholly unformatted project) that would
                        // drown in hunks.
                        if cli.quiet {
                            println!("would reformat {}", o.file_path.display());
                        } else {
                            let file_name = o.file_path.to_str().unwrap_or("<unknown>");
                            print_diff(file_name, &o.input, &o.output, use_color);
                        }
                        changed_count += 1;
                        all_formatted = false;
                    } else if expanded_files.len() == 1 && !cli.quiet {
                        println!("{} is correctly formatted", o.file_path.display());
                    }
                } else if o.input != o.output {
                    fs::write(&o.file_path, &o.output).with_path(&o.file_path)?;
                    if !cli.quiet {
                        println!("Formatted {}", o.file_path.display());
                    }
                    reformatted_count += 1;
                } else {
                    unchanged_count += 1;
                }
            }

            if check {
                if all_formatted {
                    if expanded_files.len() > 1 && !cli.quiet {
                        println!("All {} files are correctly formatted", expanded_files.len());
                    }
                } else {
                    if cli.quiet {
                        // The list above carries no totals of its own, so the
                        // summary is what tells you how much of the tree is
                        // unformatted.
                        println!(
                            "{} of {} file(s) would be reformatted",
                            changed_count,
                            expanded_files.len()
                        );
                    }
                    std::process::exit(1);
                }
            } else if !cli.quiet {
                if reformatted_count == 0 {
                    println!(
                        "{}",
                        file_count_label(
                            unchanged_count,
                            "file left unchanged",
                            "files left unchanged"
                        )
                    );
                } else {
                    println!(
                        "{}, {}",
                        file_count_label(
                            reformatted_count,
                            "file reformatted",
                            "files reformatted"
                        ),
                        file_count_label(
                            unchanged_count,
                            "file left unchanged",
                            "files left unchanged"
                        )
                    );
                }
            }
            if let Some(cache_ref) = cache.as_mut() {
                cache_ref.save_if_dirty()?;
            }

            Ok(())
        }
        Commands::Clean { all, dry_run } => {
            let start_dir = start_dir_for(None)?;
            let (cfg, _) = load_config_for_cli(
                cli.config.as_deref(),
                cli.isolated,
                cli.cache_dir.as_deref(),
                &start_dir,
                None,
                cli.flavor.map(Flavor::from),
            )?;

            let report_clean = |message: String| {
                if !cli.quiet {
                    println!("{message}");
                }
            };

            let summarize = |path: &Path| -> io::Result<Option<(usize, u64)>> {
                if dry_run || cli.verbose {
                    summarize_dir(path)
                } else {
                    Ok(None)
                }
            };

            let removed_verb = if dry_run { "Would remove" } else { "Removed" };
            let act = |path: &Path| -> io::Result<bool> {
                if dry_run {
                    Ok(path.exists())
                } else {
                    remove_dir_if_exists(path)
                }
            };

            if all {
                if cfg.cache_dir.is_some() {
                    let cache_dir =
                        resolve_cache_dir_for_cli(&cfg, cli.config.as_deref(), &start_dir)?;
                    let summary = summarize(&cache_dir)?;
                    let removed = act(&cache_dir)?;
                    if removed {
                        report_clean(format!(
                            "{removed_verb} cache directory {}{}",
                            cache_dir.display(),
                            format_clean_summary(summary)
                        ));
                    } else {
                        report_clean(format!(
                            "No cache directory found at {}",
                            cache_dir.display()
                        ));
                    }
                } else if let Some(global_base) = global_cache_base_dir() {
                    let summary = summarize(&global_base)?;
                    let removed = act(&global_base)?;
                    if removed {
                        report_clean(format!(
                            "{removed_verb} all cache buckets at {}{}",
                            global_base.display(),
                            format_clean_summary(summary)
                        ));
                    } else {
                        report_clean(format!(
                            "No cache buckets found at {}",
                            global_base.display()
                        ));
                    }
                } else {
                    let cache_dir =
                        resolve_cache_dir_for_cli(&cfg, cli.config.as_deref(), &start_dir)?;
                    let summary = summarize(&cache_dir)?;
                    let removed = act(&cache_dir)?;
                    if removed {
                        report_clean(format!(
                            "{removed_verb} cache directory {}{}",
                            cache_dir.display(),
                            format_clean_summary(summary)
                        ));
                    } else {
                        report_clean(format!(
                            "No cache directory found at {}",
                            cache_dir.display()
                        ));
                    }
                }
            } else {
                let cache_dir = resolve_cache_dir_for_cli(&cfg, cli.config.as_deref(), &start_dir)?;
                let summary = summarize(&cache_dir)?;
                let removed = act(&cache_dir)?;
                if removed {
                    report_clean(format!(
                        "{removed_verb} cache directory {}{}",
                        cache_dir.display(),
                        format_clean_summary(summary)
                    ));
                } else {
                    report_clean(format!(
                        "No cache directory found at {}",
                        cache_dir.display()
                    ));
                }
            }

            Ok(())
        }
        Commands::Debug { command } => match command {
            DebugCommands::Format {
                files,
                checks,
                json,
                report,
                dump_dir,
                dump_passes,
                force_exclude,
            } => {
                if json && report {
                    eprintln!("Error: --json and --report cannot be used together");
                    std::process::exit(1);
                }
                if dump_passes && dump_dir.is_none() {
                    eprintln!("Error: --dump-passes requires --dump-dir <DIR>");
                    std::process::exit(1);
                }

                let files = normalize_input_paths_or_exit(
                    files,
                    "debug format",
                    DEBUG_FORMAT_MISSING_INPUT,
                );
                let use_stdin = files.is_empty();
                let targets = if use_stdin {
                    vec![]
                } else {
                    expand_paths(
                        &files,
                        cli.config.as_deref(),
                        cli.isolated,
                        force_exclude,
                        cli.flavor.is_some(),
                        true,
                    )?
                };

                if !use_stdin && targets.is_empty() {
                    if has_explicit_file_targets(&files) {
                        eprintln!("Error: No supported files found");
                        std::process::exit(1);
                    }
                    if json {
                        let output = json!({
                            "checks": format!("{:?}", checks).to_lowercase(),
                            "files_checked": 0,
                            "failure_count": 0,
                            "failures": Vec::<serde_json::Value>::new(),
                        });
                        println!(
                            "{}",
                            serde_json::to_string_pretty(&output).map_err(io::Error::other)?
                        );
                    } else if !cli.quiet {
                        println!("No supported files found");
                    }
                    return Ok(());
                }

                let mut files_checked = 0usize;
                let mut failure_count = 0usize;
                let mut json_failures = Vec::new();
                let mut collected_failures: Vec<(String, DebugFailure)> = Vec::new();

                if use_stdin {
                    let start_dir = start_dir_for(cli.stdin_filename.as_deref())?;
                    let (cfg, _) = load_config_for_cli(
                        cli.config.as_deref(),
                        cli.isolated,
                        cli.cache_dir.as_deref(),
                        &start_dir,
                        cli.stdin_filename.as_deref(),
                        cli.flavor.map(Flavor::from),
                    )?;
                    let input = read_all(None)?;
                    files_checked += 1;

                    let artifacts = run_debug_checks_for_content(
                        &input,
                        &cfg,
                        checks,
                        "<stdin>",
                        cli.stdin_filename.as_deref(),
                    )?;
                    if let Some(dir) = dump_dir.as_ref() {
                        write_debug_artifacts(dir, "stdin", &artifacts, dump_passes)?;
                    }

                    for failure in &artifacts.failures {
                        failure_count += 1;
                        if !json && !report {
                            eprintln!("Debug check failed ({}) in <stdin>", failure.kind.label());
                            print_diff("<stdin>", &failure.left, &failure.right, use_color);
                        }
                        json_failures.push(json!({
                            "file": "<stdin>",
                            "kind": failure.kind.label(),
                        }));
                        if report {
                            collected_failures.push(("<stdin>".to_string(), failure.clone()));
                        }
                    }
                } else {
                    for file_path in &targets {
                        let start_dir = file_path.parent().unwrap_or(Path::new(".")).to_path_buf();
                        let (cfg, _) = load_config_for_cli(
                            cli.config.as_deref(),
                            cli.isolated,
                            cli.cache_dir.as_deref(),
                            &start_dir,
                            Some(file_path),
                            cli.flavor.map(Flavor::from),
                        )?;
                        let input = fs::read_to_string(file_path).with_path(file_path)?;
                        files_checked += 1;
                        let file_label = file_path.to_str().unwrap_or("<unknown>");

                        let artifacts = run_debug_checks_for_content(
                            &input,
                            &cfg,
                            checks,
                            file_label,
                            Some(file_path),
                        )?;
                        if let Some(dir) = dump_dir.as_ref() {
                            let safe = sanitize_path_for_filename(file_label);
                            write_debug_artifacts(dir, &safe, &artifacts, dump_passes)?;
                        }

                        for failure in &artifacts.failures {
                            failure_count += 1;
                            if !json && !report {
                                eprintln!(
                                    "Debug check failed ({}) in {}",
                                    failure.kind.label(),
                                    file_label
                                );
                                print_diff(file_label, &failure.left, &failure.right, use_color);
                            }
                            json_failures.push(json!({
                                "file": file_label,
                                "kind": failure.kind.label(),
                            }));
                            if report {
                                collected_failures.push((file_label.to_string(), failure.clone()));
                            }
                        }
                    }
                }

                if json {
                    let output = json!({
                        "checks": format!("{:?}", checks).to_lowercase(),
                        "files_checked": files_checked,
                        "failure_count": failure_count,
                        "failures": json_failures,
                    });
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&output).map_err(io::Error::other)?
                    );
                } else if report {
                    let markdown =
                        build_debug_failure_report(checks, files_checked, &collected_failures);
                    println!("{markdown}");
                } else if failure_count == 0 && !cli.quiet {
                    println!(
                        "All checks passed (checks: {}, files: {})",
                        format!("{:?}", checks).to_lowercase(),
                        files_checked
                    );
                }

                if dump_passes
                    && !json
                    && !cli.quiet
                    && let Some(dir) = dump_dir.as_ref()
                {
                    eprintln!("Wrote debug artifacts to {}", dir.display());
                }

                if failure_count > 0 && !json && !report && !cli.quiet && dump_dir.is_none() {
                    eprintln!(
                        "Tip: rerun with --dump-dir <DIR> --dump-passes to inspect input, parse, and format passes."
                    );
                }

                if failure_count > 0 {
                    std::process::exit(1);
                }
                Ok(())
            }
        },
        #[cfg(feature = "lsp")]
        Commands::Lsp { .. } => {
            crate::lsp::run()?;
            Ok(())
        }
        Commands::Lint {
            files,
            check,
            select,
            extend_select,
            ignore,
            fix,
            unsafe_fixes,
            message_format,
            force_exclude,
        } => {
            if cli
                .stdin_filename
                .as_deref()
                .is_some_and(crate::notebook::is_notebook_path)
            {
                return Err(io::Error::other("notebooks support formatting only"));
            }
            let load_lint_config = |start_dir: &Path, input_path: Option<&Path>| {
                let (mut cfg, source) = load_config_for_cli(
                    cli.config.as_deref(),
                    cli.isolated,
                    cli.cache_dir.as_deref(),
                    start_dir,
                    input_path,
                    cli.flavor.map(Flavor::from),
                )?;
                cfg.lint
                    .apply_overrides(select.as_deref(), &extend_select, ignore.as_deref());
                Ok::<_, io::Error>((cfg, source))
            };
            let load_manifest_config = |path: &Path| {
                load_lint_config(path.parent().unwrap_or(Path::new(".")), Some(path))
                    .map(|(cfg, _)| cfg)
            };
            if check {
                eprintln!(
                    "Warning: the `--check` flag is deprecated; linting exits non-zero on \
                     violations by default. The flag is now a no-op."
                );
            }
            let files = normalize_input_paths_or_exit(files, "lint", LINT_MISSING_INPUT);
            // Quarto project manifests (`_quarto.yml` / `_metadata.yml`) are
            // standalone YAML, not markdown documents. Pull explicit manifest
            // targets out of the normal document pipeline and validate them
            // against the Quarto schema directly. The filename detects as Quarto
            // (see `detect_flavor`), so schema validation applies unless an
            // explicit `--flavor` overrides it — matching how a `.qmd` behaves.
            let (manifest_files, files): (Vec<PathBuf>, Vec<PathBuf>) = files
                .into_iter()
                .partition(|p| crate::linter::quarto_schema::manifest_schema_root(p).is_some());
            // Handle stdin case
            if files.is_empty() && manifest_files.is_empty() {
                let start_dir = start_dir_for(cli.stdin_filename.as_deref())?;
                let (cfg, cfg_source) =
                    load_lint_config(&start_dir, cli.stdin_filename.as_deref())?;

                if let Some(path) = cfg_source.path() {
                    log::debug!("Using config from: {}", path.display());
                } else {
                    log::debug!("Using default config");
                }

                let input = read_all(None)?;
                let tree = parse(&input, Some(cfg.clone()));
                let stdin_path = cli
                    .stdin_filename
                    .as_deref()
                    .unwrap_or(Path::new("stdin.md"));
                let metadata = crate::metadata::extract_project_metadata(&tree, stdin_path).ok();
                let mut included_documents = Vec::new();
                let execution_documents = if let Some(filename) = cli.stdin_filename.as_deref() {
                    let absolute = crate::linter::execution_context::normalize_path(
                        &std::path::absolute(filename)?,
                    );
                    lint_stdin_execution(&input, &cfg, &absolute, |candidate| {
                        load_lint_config(
                            candidate.parent().unwrap_or(Path::new(".")),
                            Some(candidate),
                        )
                        .map(|(cfg, _)| cfg)
                    })?
                } else {
                    None
                };
                let mut diagnostics = if let Some(documents) = execution_documents {
                    let path = crate::linter::execution_context::normalize_path(
                        &std::path::absolute(stdin_path)?,
                    );
                    let mut own = Vec::new();
                    for document in documents {
                        if document.path == path {
                            own = document.diagnostics;
                        } else {
                            included_documents.push(document);
                        }
                    }
                    own
                } else {
                    crate::linter::lint_with_external_sync_and_metadata(
                        &tree,
                        &input,
                        &cfg,
                        metadata.as_ref(),
                    )
                };
                let db = crate::salsa::SalsaDb::default();
                let yaml_diags = crate::salsa::built_in_lint_plan(
                    &db,
                    crate::salsa::FileText::from_str(&db, input.clone()),
                    crate::salsa::FileConfig::new(&db, cfg.clone()),
                )
                .diagnostics
                .iter()
                .filter(|d| d.code == "yaml-parse-error")
                .cloned()
                .collect::<Vec<_>>();
                merge_missing_diagnostics(&mut diagnostics, yaml_diags);

                if diagnostics.is_empty()
                    && included_documents
                        .iter()
                        .all(|doc| doc.diagnostics.is_empty())
                {
                    if !cli.quiet {
                        println!("No issues found");
                    }
                    return Ok(());
                }

                if fix {
                    let fixed = apply_fixes(&input, &diagnostics, unsafe_fixes);
                    print!("{}", fixed.output);
                    let unsafe_skipped = if unsafe_fixes {
                        0
                    } else {
                        count_unsafe_fixes(&diagnostics)
                    };
                    if unsafe_skipped > 0 && !cli.quiet {
                        eprintln!("{}", unsafe_fixes_hint(unsafe_skipped));
                    }
                    if fixed.conflicted > 0 && !cli.quiet {
                        eprintln!("{}", conflicting_fixes_hint(fixed.conflicted));
                    }
                    // `--fix` retains an exit code of 0: the fixes were written to
                    // stdout. Only the reporting mode signals violations via exit code.
                    return Ok(());
                }

                if !cli.quiet {
                    print_diagnostics(
                        &diagnostics,
                        None,
                        Some(&input),
                        use_color,
                        message_format,
                        true,
                    );
                }

                if !cli.quiet {
                    for document in included_documents {
                        print_diagnostics(
                            &document.diagnostics,
                            Some(&document.path),
                            Some(&document.input),
                            use_color,
                            message_format,
                            true,
                        );
                    }
                }

                // Reporting mode exits non-zero whenever violations are found.
                std::process::exit(1);
            }

            // Expand paths (handle directories)
            // The shared cache uses a stable anchor for the invocation.
            let traversal_anchor = files.iter().min().map(PathBuf::as_path);
            let traversal_start_dir = match traversal_anchor {
                Some(path) => target_directory(path)?,
                None => start_dir_for(None)?,
            };
            let (traversal_cfg, _) = load_lint_config(&traversal_start_dir, traversal_anchor)?;
            let expanded_files = expand_paths(
                &files,
                cli.config.as_deref(),
                cli.isolated,
                force_exclude,
                cli.flavor.is_some(),
                false,
            )?;
            let mut cache = if cli.no_cache || !traversal_cfg.cache {
                None
            } else {
                open_cli_cache_best_effort(
                    &traversal_cfg,
                    cli.config.as_deref(),
                    &traversal_start_dir,
                )
            };

            if expanded_files.is_empty() && manifest_files.is_empty() {
                if force_exclude {
                    return Ok(());
                }
                if has_explicit_file_targets(&files) {
                    eprintln!("Error: No supported files found");
                    std::process::exit(1);
                }
                if !cli.quiet {
                    println!("No supported files found");
                }
                return Ok(());
            }

            let workers = effective_parallelism(cli.jobs, expanded_files.len());
            let parallel = workers > 1;

            let cache_shared: Option<Arc<Mutex<CliCache>>> =
                cache.take().map(|c| Arc::new(Mutex::new(c)));

            // Prepared work for one file: a cache hit (ready outcome), a failure,
            // or a job whose document + project were loaded into the group's
            // shared database in the writer phase, ready to lint read-only in the
            // parallel reader phase.
            struct PreparedJob {
                idx: usize,
                file_path: PathBuf,
                input: String,
                cfg: crate::Config,
                file_config: crate::salsa::FileConfig,
                file_text: crate::salsa::FileText,
                cache_store: Option<(String, String, String)>,
            }
            enum Prepared {
                Cached(usize, Box<LintOutcome>),
                Failed(usize, io::Error),
                Job(Box<PreparedJob>),
            }

            // Writer phase for one file (sequential per group): load config, read
            // input, consult the cache, and on a miss register the file and eagerly
            // load its project's referenced files into the shared `db`. All salsa
            // writes for a group happen here, on one thread.
            let prepare = |idx: usize,
                           file_path: &Path,
                           db: &mut crate::salsa::SalsaDb,
                           intern: &mut Vec<(crate::Config, crate::salsa::FileConfig)>,
                           defer_cache: bool|
             -> Prepared {
                let mut load = || -> io::Result<Prepared> {
                    let absolute_path = crate::linter::execution_context::normalize_path(
                        &std::path::absolute(file_path)?,
                    );
                    let file_path = absolute_path.as_path();
                    let start_dir = file_path.parent().unwrap_or(Path::new(".")).to_path_buf();
                    let (mut cfg, cfg_source) = load_lint_config(&start_dir, Some(file_path))?;
                    // Size the shared external-tool budget from the user-configured
                    // value, then split it across the files processed concurrently.
                    crate::init_external_tool_budget(cfg.external_max_parallel);
                    if parallel {
                        cfg.external_max_parallel =
                            per_file_external_parallel(cfg.external_max_parallel, workers);
                    }
                    if let Some(path) = cfg_source.path() {
                        log::debug!("Using config from: {}", path.display());
                    } else {
                        log::debug!("Using default config");
                    }

                    let input = fs::read_to_string(file_path).with_path(file_path)?;

                    let (supports, fingerprints, cached_docs) =
                        if let Some(cache_handle) = cache_shared.as_ref() {
                            let ff = CliCache::file_fingerprint(&input);
                            let cf = CliCache::config_fingerprint(&cfg);
                            let tf = CliCache::tool_fingerprint();
                            let guard = cache_handle.lock().unwrap();
                            let supports = guard.supports_lint(&cfg);
                            // Quarto external results depend on parent membership as
                            // well as this file. Consult their cache after discovery.
                            let hit = if supports && !defer_cache {
                                guard
                                    .get_lint(file_path, &ff, &cf, &tf)
                                    .filter(|docs| cached_lint_documents_are_fresh(docs))
                            } else {
                                None
                            };
                            (supports, Some((ff, cf, tf)), hit)
                        } else {
                            (false, None, None)
                        };

                    if let Some(docs) = cached_docs {
                        let documents = docs
                            .iter()
                            .map(linted_document_from_cached)
                            .collect::<Vec<_>>();
                        return Ok(Prepared::Cached(
                            idx,
                            Box::new(build_lint_outcome(file_path, documents)),
                        ));
                    }

                    // Miss: reuse a value-equal `FileConfig` handle so per-project
                    // salsa memos (project_graph, project_symbol_index) hit across
                    // files, then register + eagerly load the project.
                    let file_config = match intern.iter().find(|(c, _)| c == &cfg) {
                        Some((_, handle)) => *handle,
                        None => {
                            let handle = crate::salsa::FileConfig::new(db, cfg.clone());
                            intern.push((cfg.clone(), handle));
                            handle
                        }
                    };
                    // Register the file; the project's referenced files are loaded
                    // once per group (below), not per file.
                    let file_text = db.update_file_text(file_path.to_path_buf(), input.clone());
                    Ok(Prepared::Job(Box::new(PreparedJob {
                        idx,
                        file_path: file_path.to_path_buf(),
                        input,
                        cfg,
                        file_config,
                        file_text,
                        cache_store: if supports { fingerprints } else { None },
                    })))
                };
                match load() {
                    Ok(prepared) => prepared,
                    Err(err) => Prepared::Failed(idx, err),
                }
            };

            // Lint every file in one project group. The writer phase loads the
            // whole project once into a shared database; the cross-document graph
            // is then computed once (it is keyed on the root file, so a per-file
            // call would recompute it N times — the O(n^2) hot spot); finally the
            // reader phase lints each file in parallel on cloned, read-only
            // handles (every referenced file is already loaded, so no salsa write
            // happens to cancel a concurrent read).
            let process_group =
                |files: &[(usize, PathBuf)]| -> Vec<(usize, io::Result<LintOutcome>)> {
                    use rayon::prelude::*;

                    let mut db = crate::salsa::SalsaDb::default();
                    let mut intern: Vec<(crate::Config, crate::salsa::FileConfig)> = Vec::new();
                    let mut results: Vec<(usize, io::Result<LintOutcome>)> = Vec::new();
                    let mut jobs: Vec<PreparedJob> = Vec::new();

                    let is_project = files.first().is_some_and(|(_, p)| {
                        let canonical = p.canonicalize().unwrap_or_else(|_| p.clone());
                        crate::includes::find_project_roots(&canonical)
                            .quarto_first()
                            .is_some()
                    });
                    // A cached partial must still participate in discovering a
                    // selected parent's context, even under a different flavor.
                    let defer_cache = is_project
                        || files.iter().any(|(_, path)| {
                            load_lint_config(path.parent().unwrap_or(Path::new(".")), Some(path))
                                .is_ok_and(|(cfg, _)| cfg.flavor == Flavor::Quarto)
                        });
                    for (idx, file_path) in files {
                        match prepare(*idx, file_path, &mut db, &mut intern, defer_cache) {
                            Prepared::Cached(i, outcome) => results.push((i, Ok(*outcome))),
                            Prepared::Failed(i, err) => results.push((i, Err(err))),
                            Prepared::Job(job) => jobs.push(*job),
                        }
                    }

                    // Load the project's referenced files once per distinct config
                    // (projects are almost always single-config), rather than once per
                    // file. `load_referenced_files` enumerates + loads every project
                    // document and include, and `project_structure` memoizes on the
                    // root file, so a single call covers the whole project — the O(n^2)
                    // fix. Any file not covered (e.g. a non-render-target sibling with
                    // its own includes) is loaded individually so the parallel reader
                    // never has to mint a `FileText` (a write) for an unloaded include.
                    {
                        let mut loaded_by_config: Vec<(
                            crate::salsa::FileConfig,
                            std::collections::HashSet<PathBuf>,
                        )> = Vec::new();
                        for job in &jobs {
                            let covered = loaded_by_config
                                .iter()
                                .find(|(c, _)| *c == job.file_config)
                                .is_some_and(|(_, set)| set.contains(&job.file_path));
                            if covered {
                                continue;
                            }
                            let loaded = db.load_referenced_files(
                                job.file_text,
                                job.file_config,
                                job.file_path.clone(),
                            );
                            match loaded_by_config
                                .iter_mut()
                                .find(|(c, _)| *c == job.file_config)
                            {
                                Some((_, set)) => set.extend(loaded),
                                None => loaded_by_config.push((job.file_config, loaded)),
                            }
                        }
                    }

                    // Precompute the project's cross-document diagnostics once per
                    // distinct config (projects are almost always single-config).
                    let mut graph_by_config: Vec<(
                        crate::salsa::FileConfig,
                        ProjectGraphDiagnostics,
                    )> = Vec::new();
                    if is_project {
                        for job in &jobs {
                            if graph_by_config.iter().any(|(c, _)| *c == job.file_config) {
                                continue;
                            }
                            let mut map: ProjectGraphDiagnostics = std::collections::HashMap::new();
                            for entry in crate::salsa::project_graph::accumulated::<
                                crate::salsa::GraphDiagnostic,
                            >(
                                &db, job.file_text, job.file_config
                            ) {
                                map.entry(entry.0.path.clone())
                                    .or_default()
                                    .push(entry.0.diagnostic.clone());
                            }
                            graph_by_config.push((job.file_config, map));
                        }
                    }

                    let execution_batch = if is_project
                        || jobs.iter().any(|job| job.cfg.flavor == Flavor::Quarto)
                    {
                        let selected = jobs
                            .iter()
                            .map(|job| (job.file_path.clone(), job.file_config))
                            .collect::<Vec<_>>();
                        prepare_execution_batch(&mut db, &selected, |path| {
                            load_lint_config(path.parent().unwrap_or(Path::new(".")), Some(path))
                                .map(|(config, _)| config)
                        })
                    } else {
                        Ok(None)
                    };
                    let execution_batch = match execution_batch {
                        Ok(batch) => batch,
                        Err(error) => {
                            results
                                .extend(jobs.iter().map(|job| {
                                    (job.idx, Err(io::Error::other(error.to_string())))
                                }));
                            return results;
                        }
                    };
                    let execution_results = std::sync::OnceLock::new();
                    let execution_key = execution_batch.as_ref().map(|batch| batch.fingerprint());
                    // A partial's own config can omit linters while its parents
                    // still read tool-owned configuration outside the cache key.
                    let cache_supports_execution = execution_batch
                        .as_ref()
                        .is_none_or(|batch| !batch.uses_project_config());

                    let graph_ref = &graph_by_config;
                    // `SalsaDb` is `!Sync` (its query stack is a `RefCell`), so each
                    // reader task gets its own cloned handle (cheap: the storage is
                    // `Arc`-shared, so all the writer-phase memos are visible). This
                    // mirrors the LSP's per-worker `db.clone()` snapshot model.
                    let lint_job = |job: &PreparedJob,
                                    db: crate::salsa::SalsaDb|
                     -> (usize, io::Result<LintOutcome>) {
                        let graph_diags = if is_project {
                            graph_ref
                                .iter()
                                .find(|(c, _)| *c == job.file_config)
                                .map(|(_, map)| map)
                        } else {
                            None
                        };
                        let cache_keys = job
                            .cache_store
                            .as_ref()
                            .filter(|_| cache_supports_execution)
                            .map(|(ff, cf, tf)| {
                                (
                                    ff.clone(),
                                    match &execution_key {
                                        Some(key) => format!("{cf}:{key}"),
                                        None => cf.clone(),
                                    },
                                    tf.clone(),
                                )
                            });
                        if let (Some(cache), Some((ff, cf, tf))) =
                            (cache_shared.as_ref(), cache_keys.as_ref())
                            && let Some(cached) = cache
                                .lock()
                                .unwrap()
                                .get_lint(&job.file_path, ff, cf, tf)
                                .filter(|docs| cached_lint_documents_are_fresh(docs))
                        {
                            let docs = cached.iter().map(linted_document_from_cached).collect();
                            return (job.idx, Ok(build_lint_outcome(&job.file_path, docs)));
                        }
                        let lint_result = if let Some(batch) = &execution_batch {
                            let external = execution_results.get_or_init(|| batch.run());
                            lint_execution_sources(
                                &job.file_path,
                                job.file_config,
                                &db,
                                batch,
                                external,
                                graph_diags,
                            )
                        } else {
                            let mut traversal = IncludeLintTraversal {
                                db: &db,
                                config: &job.cfg,
                                file_config: job.file_config,
                                graph_diags,
                                documents: Vec::new(),
                                visited: std::collections::HashSet::new(),
                                active: std::collections::HashSet::new(),
                            };
                            traversal.lint_document(
                                &job.file_path,
                                &job.input,
                                Some(job.file_text),
                            );
                            Ok(traversal.documents)
                        };
                        match lint_result {
                            Ok(documents) => {
                                if let (Some(cache_handle), Some((ff, cf, tf))) =
                                    (cache_shared.as_ref(), cache_keys.as_ref())
                                {
                                    let mut guard = cache_handle.lock().unwrap();
                                    if guard.supports_lint(&job.cfg)
                                        && execution_results
                                            .get()
                                            .is_none_or(|result| result.successful)
                                    {
                                        let cached_docs = documents
                                            .iter()
                                            .map(cached_lint_document_from_linted)
                                            .collect::<Vec<_>>();
                                        guard.put_lint(
                                            &job.file_path,
                                            ff.clone(),
                                            cf.clone(),
                                            tf.clone(),
                                            cached_docs,
                                        );
                                    }
                                }
                                (job.idx, Ok(build_lint_outcome(&job.file_path, documents)))
                            }
                            Err(err) => (job.idx, Err(err)),
                        }
                    };

                    let job_dbs: Vec<crate::salsa::SalsaDb> =
                        jobs.iter().map(|_| db.clone()).collect();
                    let job_results: Vec<(usize, io::Result<LintOutcome>)> = if parallel {
                        jobs.par_iter()
                            .zip(job_dbs.into_par_iter())
                            .map(|(job, job_db)| lint_job(job, job_db))
                            .collect()
                    } else {
                        jobs.iter()
                            .zip(job_dbs)
                            .map(|(job, job_db)| lint_job(job, job_db))
                            .collect()
                    };
                    results.extend(job_results);
                    results
                };

            // Group files by the project they belong to. One shared database per
            // project lets `project_structure`, `project_graph`, and
            // `project_symbol_index` (plus every document's parse) be computed
            // once for the whole project instead of once per file. Files with
            // no project share a group so explicit parents and partials can be
            // recognized across the selected paths. Reader jobs still run in
            // parallel within each group.
            let group_key = |file_path: &Path| -> PathBuf {
                let canonical = file_path
                    .canonicalize()
                    .unwrap_or_else(|_| file_path.to_path_buf());
                crate::includes::find_project_roots(&canonical)
                    .quarto_first()
                    .unwrap_or_default()
            };
            let mut group_map: std::collections::HashMap<PathBuf, Vec<(usize, PathBuf)>> =
                std::collections::HashMap::new();
            for (idx, file_path) in expanded_files.iter().enumerate() {
                group_map
                    .entry(group_key(file_path))
                    .or_default()
                    .push((idx, file_path.clone()));
            }
            let groups: Vec<Vec<(usize, PathBuf)>> = group_map.into_values().collect();

            let mut indexed: Vec<(usize, io::Result<LintOutcome>)> = if parallel {
                use rayon::prelude::*;
                let pool = build_pool(workers);
                pool.install(|| groups.par_iter().flat_map(|g| process_group(g)).collect())
            } else {
                groups.iter().flat_map(|g| process_group(g)).collect()
            };
            indexed.sort_by_key(|(idx, _)| *idx);
            let outcomes: Vec<io::Result<LintOutcome>> =
                indexed.into_iter().map(|(_, outcome)| outcome).collect();

            if let Some(handle) = cache_shared {
                cache = Some(
                    Arc::try_unwrap(handle)
                        .map_err(|_| {
                            io::Error::other("cache Arc still shared after parallel pass")
                        })?
                        .into_inner()
                        .map_err(|e| io::Error::other(format!("cache mutex poisoned: {e}")))?,
                );
            }

            let mut any_issues = false;
            let mut total_issues = 0;
            // De-duplicate reported files by path. An include partial can be
            // both an explicit walk target and a dependency of several parents;
            // without this it would be reported once standalone plus once per
            // includer. Seed with every explicit target so a target that is also
            // an include is reported only from its own `root_doc`. Canonicalize
            // because include resolution yields non-normalized paths
            // (e.g. `.../revealjs/../_partial.md`) a raw compare would miss.
            let canonical_path =
                |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
            let mut reported_paths: std::collections::HashSet<PathBuf> =
                expanded_files.iter().map(|p| canonical_path(p)).collect();
            for outcome in outcomes {
                let LintOutcome {
                    file_path,
                    root_doc,
                    included_docs,
                } = outcome?;

                let Some(root_doc) = root_doc else {
                    continue;
                };

                if !root_doc.diagnostics.is_empty() {
                    any_issues = true;
                    total_issues += root_doc.diagnostics.len();

                    if fix {
                        let fixable = root_doc
                            .diagnostics
                            .iter()
                            .filter(|d| fix_will_apply(d, unsafe_fixes))
                            .count();
                        // Diagnostics left unfixed: no applicable fix, plus
                        // unsafe fixes skipped because --unsafe-fixes wasn't
                        // passed. These are still reported to the user.
                        let remaining: Vec<_> = root_doc
                            .diagnostics
                            .iter()
                            .filter(|d| !fix_will_apply(d, unsafe_fixes))
                            .cloned()
                            .collect();
                        // The summary's "no auto-fix available" count is only
                        // the genuinely unfixable diagnostics; an available-but-
                        // skipped unsafe fix is surfaced by the hint instead.
                        let no_fix_count = root_doc
                            .diagnostics
                            .iter()
                            .filter(|d| d.fix.is_none())
                            .count();
                        let unsafe_skipped = if unsafe_fixes {
                            0
                        } else {
                            count_unsafe_fixes(&root_doc.diagnostics)
                        };
                        let mut conflicted = 0;
                        if fixable > 0 {
                            let fixed =
                                apply_fixes(&root_doc.input, &root_doc.diagnostics, unsafe_fixes);
                            conflicted = fixed.conflicted;
                            fs::write(&file_path, fixed.output).with_path(&file_path)?;
                        }
                        // Conflicting fixes were counted as fixable but did
                        // not land, so keep the summary honest.
                        let fixable = fixable.saturating_sub(conflicted);
                        if !remaining.is_empty() && !cli.quiet {
                            print_diagnostics(
                                &remaining,
                                Some(file_path.as_path()),
                                Some(&root_doc.input),
                                use_color,
                                message_format,
                                false,
                            );
                        }
                        if !cli.quiet {
                            print_fix_summary(fixable, no_fix_count, &file_path);
                            if unsafe_skipped > 0 {
                                println!("{}", unsafe_fixes_hint(unsafe_skipped));
                            }
                            if conflicted > 0 {
                                println!("{}", conflicting_fixes_hint(conflicted));
                            }
                        }
                    } else if !cli.quiet {
                        print_diagnostics(
                            &root_doc.diagnostics,
                            Some(file_path.as_path()),
                            Some(&root_doc.input),
                            use_color,
                            message_format,
                            true,
                        );
                    }
                }

                for doc in &included_docs {
                    if doc.diagnostics.is_empty() {
                        continue;
                    }
                    // Report each included file at most once, and never a
                    // file already covered as an explicit target.
                    if !reported_paths.insert(canonical_path(&doc.path)) {
                        continue;
                    }
                    any_issues = true;
                    total_issues += doc.diagnostics.len();
                    if !cli.quiet {
                        print_diagnostics(
                            &doc.diagnostics,
                            Some(doc.path.as_path()),
                            Some(&doc.input),
                            use_color,
                            message_format,
                            true,
                        );
                    }
                }
            }
            if let Some(cache_ref) = cache.as_mut() {
                cache_ref.save_if_dirty()?;
            }

            // Validate explicit Quarto manifest targets against the schema. These
            // bypass the document pipeline (and its cache); there are typically
            // only a handful per invocation, so a simple sequential pass is fine.
            for manifest_path in &manifest_files {
                let manifest_doc = match load_manifest_config(manifest_path)
                    .and_then(|cfg| lint_quarto_manifest(manifest_path, &cfg))
                {
                    Ok(doc) => doc,
                    Err(err) => {
                        eprintln!("Error: {}: {}", manifest_path.display(), err);
                        std::process::exit(1);
                    }
                };
                if manifest_doc.diagnostics.is_empty() {
                    continue;
                }
                any_issues = true;
                total_issues += manifest_doc.diagnostics.len();
                if !cli.quiet {
                    // Manifest diagnostics carry no auto-fixes; print them as-is
                    // even under `--fix`.
                    print_diagnostics(
                        &manifest_doc.diagnostics,
                        Some(manifest_path.as_path()),
                        Some(&manifest_doc.input),
                        use_color,
                        message_format,
                        true,
                    );
                }
            }

            // Project-level bibliography defects: when a directory (project) was
            // scanned, check the manifests that contribute to the scanned
            // documents for duplicate keys in their declared bibliographies. A
            // duplicate inside a project-level bibliography is reported once
            // here, against `_quarto.yml`, instead of once per inheriting
            // document. A single-file lint stays quiet about the ambient
            // manifest (no directory in scope); explicit manifest targets are
            // already handled by the loop above.
            if files.iter().any(|p| p.is_dir()) {
                let explicit: std::collections::HashSet<PathBuf> =
                    manifest_files.iter().cloned().collect();
                let mut discovered: std::collections::BTreeSet<PathBuf> =
                    std::collections::BTreeSet::new();
                for doc in &expanded_files {
                    for manifest in crate::metadata::project_manifests_for(doc) {
                        if !explicit.contains(&manifest) {
                            discovered.insert(manifest);
                        }
                    }
                }
                for manifest_path in discovered {
                    let manifest_doc = match load_manifest_config(&manifest_path)
                        .and_then(|cfg| lint_manifest_bibliography(&manifest_path, &cfg))
                    {
                        Ok(doc) => doc,
                        Err(err) => {
                            eprintln!("Error: {}: {}", manifest_path.display(), err);
                            std::process::exit(1);
                        }
                    };
                    if manifest_doc.diagnostics.is_empty() {
                        continue;
                    }
                    any_issues = true;
                    total_issues += manifest_doc.diagnostics.len();
                    if !cli.quiet {
                        print_diagnostics(
                            &manifest_doc.diagnostics,
                            Some(manifest_path.as_path()),
                            Some(&manifest_doc.input),
                            use_color,
                            message_format,
                            true,
                        );
                    }
                }
            }

            let total_files = expanded_files.len() + manifest_files.len();

            if !any_issues && !cli.quiet {
                println!("No issues found in {} file(s)", total_files);
            }

            // Reporting mode exits non-zero whenever violations are found. `--fix`
            // keeps an exit code of 0: it prints its own "Fixed N" summary and
            // rewrites files rather than signalling via the exit code.
            if any_issues && !fix {
                // The summary is emitted even under `--quiet` so CI can surface the
                // count on stderr while stdout stays clean.
                eprintln!(
                    "\nFound {} issue(s) across {} file(s)",
                    total_issues, total_files
                );
                std::process::exit(1);
            }

            Ok(())
        }
    }
}

#[derive(Debug, Clone)]
struct LintedDocument {
    path: PathBuf,
    input: String,
    diagnostics: Vec<crate::linter::Diagnostic>,
}

/// Lint a standalone Quarto project manifest (`_quarto.yml` / `_metadata.yml`)
/// against the Quarto schema. The schema half honors the `quarto-schema` rule
/// toggle (resolved from config near the manifest); YAML parse errors are always
/// reported. The caller guarantees `path` is a recognized manifest.
fn lint_quarto_manifest(path: &Path, cfg: &crate::Config) -> io::Result<LintedDocument> {
    let input = fs::read_to_string(path).with_path(path)?;
    let root = crate::linter::quarto_schema::manifest_schema_root(path)
        .expect("caller only passes recognized manifest paths");
    // The manifest filename detects as Quarto, so `cfg.flavor` is Quarto unless
    // an explicit `--flavor` overrode it; gate the schema half on that (and the
    // rule toggles) so the CLI and LSP agree on when manifests are validated.
    // Type/enum ride the on-by-default `quarto-schema` rule; unknown-key is the
    // opt-in `quarto-schema-unknown-key` rule.
    let quarto = cfg.flavor == Flavor::Quarto;
    let type_enum_enabled = quarto && cfg.lint.is_rule_enabled("quarto-schema");
    let unknown_key_enabled = quarto
        && cfg
            .lint
            .is_rule_explicitly_enabled("quarto-schema-unknown-key");
    let mut diagnostics = crate::linter::quarto_schema::lint_manifest_text(
        &input,
        root,
        type_enum_enabled,
        unknown_key_enabled,
    );
    // A manifest can declare a `bibliography`; check those bibs for duplicate
    // keys here so an explicitly-targeted `_quarto.yml` reports them on itself.
    if cfg.extensions.citations && cfg.lint.is_rule_enabled("citation-keys") {
        diagnostics.extend(
            crate::linter::metadata_diagnostics::manifest_bibliography_diagnostics(path, &input),
        );
        diagnostics.sort_by_key(|d| (d.location.line, d.location.column));
    }
    Ok(LintedDocument {
        path: path.to_path_buf(),
        input,
        diagnostics,
    })
}

/// Lint a project manifest (`_quarto.yml`/`_metadata.yml`) for duplicate keys in
/// the bibliographies it declares, anchored to its own `bibliography:` value(s).
/// Used for manifests discovered during a project (directory) lint, where the
/// manifest itself is not an explicit target.
fn lint_manifest_bibliography(path: &Path, cfg: &crate::Config) -> io::Result<LintedDocument> {
    let input = fs::read_to_string(path).with_path(path)?;
    let diagnostics = if cfg.extensions.citations && cfg.lint.is_rule_enabled("citation-keys") {
        crate::linter::metadata_diagnostics::manifest_bibliography_diagnostics(path, &input)
    } else {
        Vec::new()
    };
    Ok(LintedDocument {
        path: path.to_path_buf(),
        input,
        diagnostics,
    })
}

/// A linted root document plus the included documents discovered underneath it.
struct LintOutcome {
    file_path: PathBuf,
    root_doc: Option<LintedDocument>,
    included_docs: Vec<LintedDocument>,
}

/// Split the flat list of linted documents into the root (matching `file_path`)
/// and its includes, sorting includes by path for deterministic reporting.
fn build_lint_outcome(file_path: &Path, documents: Vec<LintedDocument>) -> LintOutcome {
    let root_doc = documents
        .iter()
        .find(|doc| doc.path.as_path() == file_path)
        .cloned();
    let mut included_docs: Vec<LintedDocument> = documents
        .into_iter()
        .filter(|doc| doc.path.as_path() != file_path)
        .collect();
    included_docs.sort_by(|a, b| a.path.cmp(&b.path));
    LintOutcome {
        file_path: file_path.to_path_buf(),
        root_doc,
        included_docs,
    }
}

/// Cross-document (`project_graph`) diagnostics for a whole project, indexed by
/// the document they apply to. Computed once per project (see the `Commands::Lint`
/// handler) and shared by every file's lint so the O(project) accumulator does
/// not re-run per file.
type ProjectGraphDiagnostics = std::collections::HashMap<PathBuf, Vec<crate::linter::Diagnostic>>;

fn prepare_execution_batch(
    db: &mut crate::salsa::SalsaDb,
    selected: &[(PathBuf, crate::salsa::FileConfig)],
    mut load_config: impl FnMut(&Path) -> io::Result<crate::Config>,
) -> io::Result<Option<crate::linter::execution_context::ExecutionBatch>> {
    use crate::linter::execution_context::{ExecutionBatch, ExecutionRoot, load_execution_sources};
    let mut candidates = std::collections::BTreeMap::new();
    let mut configs = Vec::new();
    for (path, handle) in selected {
        candidates.entry(path.clone()).or_insert(false);
        configs.push((handle.config(db).clone(), *handle));
        if let Some(project) = crate::includes::find_quarto_root(path) {
            for candidate in
                crate::includes::find_project_documents(&project, handle.config(db), false)
            {
                candidates.insert(candidate, true);
            }
        }
    }
    let mut roots = Vec::new();
    for (path, render_target) in candidates {
        let config =
            if let Some((_, handle)) = selected.iter().find(|(selected, _)| *selected == path) {
                *handle
            } else {
                let cfg = load_config(&path)?;
                if let Some((_, handle)) = configs.iter().find(|(seen, _)| *seen == cfg) {
                    *handle
                } else {
                    let handle = crate::salsa::FileConfig::new(db, cfg.clone());
                    configs.push((cfg, handle));
                    handle
                }
            };
        let id = db.intern_file(Some(path.clone()));
        db.load_file_from_disk(id);
        let file = db
            .file_text_if_cached(&path)
            .expect("interned execution root");
        roots.push(ExecutionRoot {
            file,
            config,
            render_target,
        });
    }
    if roots
        .iter()
        .all(|root| root.config.config(db).linters.is_empty())
    {
        return Ok(None);
    }
    let loaded = load_execution_sources(db, &roots);
    let targets = selected
        .iter()
        .map(|(path, _)| path.clone())
        .collect::<Vec<_>>();
    Ok(Some(
        ExecutionBatch::new(db, &roots, &targets).with_read_errors(&loaded.read_errors),
    ))
}

fn lint_stdin_execution(
    input: &str,
    config: &crate::Config,
    filename: &Path,
    load_config: impl FnMut(&Path) -> io::Result<crate::Config>,
) -> io::Result<Option<Vec<LintedDocument>>> {
    use crate::linter::execution_context::normalize_path;
    let path = normalize_path(&std::path::absolute(filename)?);
    let mut db = crate::salsa::SalsaDb::default();
    let file = db.update_file_text(path.clone(), input.to_owned());
    let file_config = crate::salsa::FileConfig::new(&db, config.clone());
    db.load_referenced_files(file, file_config, path.clone());
    let Some(batch) =
        prepare_execution_batch(&mut db, &[(path.clone(), file_config)], load_config)?
    else {
        return Ok(None);
    };
    let results = batch.run();
    lint_execution_sources(&path, file_config, &db, &batch, &results, None).map(Some)
}

fn lint_execution_sources(
    target: &Path,
    config: crate::salsa::FileConfig,
    db: &crate::salsa::SalsaDb,
    batch: &crate::linter::execution_context::ExecutionBatch,
    external: &crate::linter::execution_context::ExecutionResults,
    graph_diags: Option<&ProjectGraphDiagnostics>,
) -> io::Result<Vec<LintedDocument>> {
    use crate::linter::execution_context::normalize_path;
    let mut documents = Vec::new();
    let Some(scope) = batch.scopes.get(&normalize_path(target)) else {
        return Ok(documents);
    };
    let mut local_graph = ProjectGraphDiagnostics::new();
    if graph_diags.is_none()
        && let Some(file) = db.file_text_if_cached(&normalize_path(target))
    {
        for entry in crate::salsa::project_graph::accumulated::<crate::salsa::GraphDiagnostic>(
            db, file, config,
        ) {
            local_graph
                .entry(entry.0.path.clone())
                .or_default()
                .push(entry.0.diagnostic.clone());
        }
    }
    let graph_diags = graph_diags.unwrap_or(&local_graph);
    for path in scope {
        let Some(file) = db.file_text_if_cached(path) else {
            continue;
        };
        let input = file.content_or_empty(db);
        let mut diagnostics = crate::salsa::built_in_lint_plan(db, file, config)
            .diagnostics
            .clone();
        if let Some(graph) = graph_diags.get(path) {
            // Include failures belong to an execution root's path context.
            // The generic project graph resolves partials independently.
            diagnostics.extend(
                graph
                    .iter()
                    .filter(|d| !d.code.starts_with("include-"))
                    .cloned(),
            );
        }
        if let Some(items) = external.diagnostics.get(path) {
            diagnostics.extend(items.iter().cloned());
        }
        diagnostics.sort_by_key(|d| (d.location.line, d.location.column));
        documents.push(LintedDocument {
            path: path.clone(),
            input: input.to_string(),
            diagnostics,
        });
    }
    Ok(documents)
}

struct IncludeLintTraversal<'a> {
    db: &'a crate::salsa::SalsaDb,
    config: &'a crate::Config,
    file_config: crate::salsa::FileConfig,
    graph_diags: Option<&'a ProjectGraphDiagnostics>,
    documents: Vec<LintedDocument>,
    visited: std::collections::HashSet<PathBuf>,
    active: std::collections::HashSet<PathBuf>,
}

impl IncludeLintTraversal<'_> {
    fn lint_document(
        &mut self,
        doc_path: &Path,
        input: &str,
        file_text: Option<crate::salsa::FileText>,
    ) {
        if !self.visited.insert(doc_path.to_path_buf()) {
            return;
        }

        self.active.insert(doc_path.to_path_buf());

        // Reuse the root file's FileText handle so the salsa cache hits across
        // project_graph and built_in_lint_plan. For included files reuse the handle
        // `load_referenced_files` already registered in the VFS, so the queries can
        // resolve the document's path from its `FileText` identity;
        // mint a fresh (pathless) one only as a last resort.
        let file_text = file_text
            .or_else(|| self.db.file_text_if_cached(doc_path))
            .unwrap_or_else(|| crate::salsa::FileText::from_str(self.db, input));

        // Source built-in diagnostics from the salsa-tracked plan rather than
        // running the rule registry a second time in the host. Salsa's plan
        // already covers built-in rules, frontmatter-yaml errors, and the metadata
        // pipeline; the host adds external linters (sync) and project-graph
        // diagnostics on top.
        let plan = crate::salsa::built_in_lint_plan(self.db, file_text, self.file_config).clone();
        let mut diagnostics = plan.diagnostics;
        if !plan.external_jobs.is_empty() {
            diagnostics.extend(run_external_lint_jobs_sync(&plan.external_jobs, input));
            diagnostics.sort_by_key(|d| (d.location.line, d.location.column));
        }

        // Re-materialize the cached tree for the include scan; it is shared with
        // built_in_lint_plan/project_graph via salsa so this is a refcount bump,
        // not a parse.
        let tree = crate::salsa::parsed_tree_root(self.db, file_text, self.file_config);
        let base_dir = doc_path.parent().unwrap_or(Path::new("."));
        let roots = crate::includes::find_project_roots(doc_path);
        let project_root = roots.quarto.clone();
        let resolution = crate::includes::collect_includes(
            &tree,
            input,
            base_dir,
            project_root.as_deref(),
            self.config,
        );

        diagnostics.extend(resolution.diagnostics);
        // Project-graph diagnostics only apply to documents that participate in a
        // project (Quarto/bookdown root) or that pull in includes. For the
        // overwhelmingly common flat-directory case (e.g. linting a folder of
        // standalone .md files) skip the salsa accumulator entirely; this is the
        // dominant per-file cost on large many-file batches.
        if let Some(graph_diags) = self.graph_diags {
            // Project batch: the accumulator was run once for the whole project (it
            // is keyed on the root file, so a per-file call would recompute the
            // same cross-document graph N times — the O(n^2) hot spot). Look up this
            // document's precomputed cross-file diagnostics.
            if let Some(entries) = graph_diags.get(doc_path) {
                diagnostics.extend(entries.iter().cloned());
            }
        } else if roots.quarto.is_some()
            || roots.bookdown.is_some()
            || !resolution.includes.is_empty()
        {
            let graph_diags = crate::salsa::project_graph::accumulated::<
                crate::salsa::GraphDiagnostic,
            >(self.db, file_text, self.file_config);
            for entry in graph_diags {
                if entry.0.path.as_path() == doc_path {
                    diagnostics.push(entry.0.diagnostic.clone());
                }
            }
        }

        for include in &resolution.includes {
            if self.active.contains(&include.path) {
                diagnostics.push(crate::includes::include_cycle_diagnostic(
                    input,
                    include.range,
                    &include.path,
                ));
                continue;
            }
            if self.visited.contains(&include.path) {
                continue;
            }
            match fs::read_to_string(&include.path) {
                Ok(include_input) => {
                    self.lint_document(&include.path, &include_input, None);
                }
                Err(err) => {
                    diagnostics.push(crate::includes::include_read_error_diagnostic(
                        input,
                        include.range,
                        &include.path,
                        &err.to_string(),
                    ));
                }
            }
        }

        diagnostics.sort_by_key(|d| (d.location.line, d.location.column));
        self.documents.push(LintedDocument {
            path: doc_path.to_path_buf(),
            input: input.to_string(),
            diagnostics,
        });

        self.active.remove(doc_path);
    }
}

fn print_fix_summary(fixed: usize, remaining: usize, file: &Path) {
    match (fixed, remaining) {
        (0, 0) => {}
        (0, _) => println!(
            "Found {} issue(s) in {} (no auto-fix available)",
            remaining,
            file.display()
        ),
        (_, 0) => println!("Fixed {} issue(s) in {}", fixed, file.display()),
        (_, _) => println!(
            "Fixed {} issue(s) in {} ({} remaining; no auto-fix available)",
            fixed,
            file.display(),
            remaining
        ),
    }
}

/// Whether a diagnostic's fix would be applied under the current safety mode:
/// it must carry a fix that is either safe or, with `allow_unsafe`, any fix.
fn fix_will_apply(diag: &crate::linter::Diagnostic, allow_unsafe: bool) -> bool {
    use crate::linter::FixSafety;
    diag.fix
        .as_ref()
        .is_some_and(|f| allow_unsafe || f.safety == FixSafety::Safe)
}

/// Number of diagnostics carrying an unsafe fix (regardless of whether it will
/// be applied), used to surface the `--unsafe-fixes` hint.
fn count_unsafe_fixes(diagnostics: &[crate::linter::Diagnostic]) -> usize {
    use crate::linter::FixSafety;
    diagnostics
        .iter()
        .filter(|d| {
            d.fix
                .as_ref()
                .is_some_and(|f| f.safety == FixSafety::Unsafe)
        })
        .count()
}

fn unsafe_fixes_hint(count: usize) -> String {
    format!("{count} unsafe fix(es) available; run with --unsafe-fixes to apply.")
}

fn conflicting_fixes_hint(count: usize) -> String {
    format!("{count} fix(es) overlapped an applied fix and were skipped; re-run to apply.")
}

fn merge_missing_diagnostics(
    diagnostics: &mut Vec<crate::linter::Diagnostic>,
    additional: Vec<crate::linter::Diagnostic>,
) {
    for diag in additional {
        if diagnostics.iter().any(|existing| {
            existing.code == diag.code && existing.location.range == diag.location.range
        }) {
            continue;
        }
        diagnostics.push(diag);
    }
}

/// Synchronously dispatch the external-linter jobs collected by
/// `built_in_lint_plan` and return their diagnostics. Mirrors the LSP path
/// (`diagnostics.rs`), so the CLI and LSP share the same pre-computed plan
/// instead of re-running the rule registry per-host.
fn run_external_lint_jobs_sync(
    jobs: &[crate::salsa::ExternalLintJob],
    input: &str,
) -> Vec<crate::linter::Diagnostic> {
    use crate::linter::external_linters_sync::run_linter_job_sync;

    let mut out = Vec::new();
    for job in jobs {
        match run_linter_job_sync(job, input) {
            Ok(diags) => out.extend(diags),
            Err(err) => log::warn!("External linter '{}' failed: {}", job.linter_name, err),
        }
    }
    out
}

fn cached_lint_documents_are_fresh(documents: &[CachedLintDocument]) -> bool {
    documents.iter().all(|doc| {
        let path = PathBuf::from(&doc.path);
        fs::read_to_string(path).is_ok_and(|current| current == doc.input)
    })
}

fn cached_lint_document_from_linted(doc: &LintedDocument) -> CachedLintDocument {
    CachedLintDocument {
        path: doc.path.to_string_lossy().to_string(),
        input: doc.input.clone(),
        diagnostics: doc
            .diagnostics
            .iter()
            .map(cached_diagnostic_from_runtime)
            .collect(),
    }
}

fn linted_document_from_cached(doc: &CachedLintDocument) -> LintedDocument {
    LintedDocument {
        path: PathBuf::from(&doc.path),
        input: doc.input.clone(),
        diagnostics: doc
            .diagnostics
            .iter()
            .map(runtime_diagnostic_from_cached)
            .collect(),
    }
}

fn cached_diagnostic_from_runtime(diag: &crate::linter::Diagnostic) -> cache::CachedDiagnostic {
    use cache::{
        CachedDiagnostic, CachedDiagnosticNote, CachedDiagnosticNoteKind, CachedDiagnosticOrigin,
        CachedEdit, CachedFix, CachedLocation, CachedSeverity,
    };

    let severity = match diag.severity {
        crate::linter::Severity::Error => CachedSeverity::Error,
        crate::linter::Severity::Warning => CachedSeverity::Warning,
        crate::linter::Severity::Info => CachedSeverity::Info,
    };
    let origin = match diag.origin {
        crate::linter::DiagnosticOrigin::BuiltIn => CachedDiagnosticOrigin::BuiltIn,
        crate::linter::DiagnosticOrigin::External => CachedDiagnosticOrigin::External,
    };
    let notes = diag
        .notes
        .iter()
        .map(|note| CachedDiagnosticNote {
            kind: match note.kind {
                crate::linter::DiagnosticNoteKind::Note => CachedDiagnosticNoteKind::Note,
                crate::linter::DiagnosticNoteKind::Help => CachedDiagnosticNoteKind::Help,
            },
            message: note.message.clone(),
        })
        .collect();
    let fix = diag.fix.as_ref().map(|fix| CachedFix {
        message: fix.message.clone(),
        edits: fix
            .edits
            .iter()
            .map(|edit| CachedEdit {
                start: u32::from(edit.range.start()),
                end: u32::from(edit.range.end()),
                replacement: edit.replacement.clone(),
            })
            .collect(),
        safety: match fix.safety {
            crate::linter::FixSafety::Safe => cache::CachedFixSafety::Safe,
            crate::linter::FixSafety::Unsafe => cache::CachedFixSafety::Unsafe,
        },
    });

    CachedDiagnostic {
        severity,
        location: CachedLocation {
            line: diag.location.line,
            column: diag.location.column,
            start: u32::from(diag.location.range.start()),
            end: u32::from(diag.location.range.end()),
        },
        message: diag.message.clone(),
        code: diag.code.clone(),
        origin,
        notes,
        fix,
    }
}

fn runtime_diagnostic_from_cached(diag: &cache::CachedDiagnostic) -> crate::linter::Diagnostic {
    use rowan::{TextRange, TextSize};

    let severity = match diag.severity {
        cache::CachedSeverity::Error => crate::linter::Severity::Error,
        cache::CachedSeverity::Warning => crate::linter::Severity::Warning,
        cache::CachedSeverity::Info => crate::linter::Severity::Info,
    };
    let origin = match diag.origin {
        cache::CachedDiagnosticOrigin::BuiltIn => crate::linter::DiagnosticOrigin::BuiltIn,
        cache::CachedDiagnosticOrigin::External => crate::linter::DiagnosticOrigin::External,
    };
    let notes = diag
        .notes
        .iter()
        .map(|note| crate::linter::DiagnosticNote {
            kind: match note.kind {
                cache::CachedDiagnosticNoteKind::Note => crate::linter::DiagnosticNoteKind::Note,
                cache::CachedDiagnosticNoteKind::Help => crate::linter::DiagnosticNoteKind::Help,
            },
            message: note.message.clone(),
        })
        .collect();
    let fix = diag.fix.as_ref().map(|fix| crate::linter::Fix {
        message: fix.message.clone(),
        edits: fix
            .edits
            .iter()
            .map(|edit| crate::linter::diagnostics::Edit {
                range: TextRange::new(TextSize::from(edit.start), TextSize::from(edit.end)),
                replacement: edit.replacement.clone(),
            })
            .collect(),
        safety: match fix.safety {
            cache::CachedFixSafety::Safe => crate::linter::FixSafety::Safe,
            cache::CachedFixSafety::Unsafe => crate::linter::FixSafety::Unsafe,
        },
    });

    crate::linter::Diagnostic {
        severity,
        location: crate::linter::Location {
            line: diag.location.line,
            column: diag.location.column,
            range: TextRange::new(
                TextSize::from(diag.location.start),
                TextSize::from(diag.location.end),
            ),
        },
        message: diag.message.clone(),
        code: diag.code.clone(),
        origin,
        notes,
        fix,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ColorMode, InputError, normalize_input_paths, normalize_parse_path,
        per_file_external_parallel, resolve_color,
    };
    use std::ffi::OsStr;
    use std::path::PathBuf;

    fn paths(entries: &[&str]) -> Vec<PathBuf> {
        entries.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn no_paths_reads_stdin_unless_it_is_a_terminal() {
        // Behind a pipe, a redirect, or a CI runner, bare `panache format` keeps
        // reading stdin exactly as rustfmt/gofmt do — the gate cannot reach any
        // scripted invocation.
        assert_eq!(normalize_input_paths(vec![], false), Ok(vec![]));
        // At a prompt there is nothing to read, so it is a usage error instead of
        // a silent wait on the terminal.
        assert_eq!(
            normalize_input_paths(vec![], true),
            Err(InputError::NoInput)
        );
    }

    #[test]
    fn dash_names_stdin_even_at_a_terminal() {
        // The explicit spelling still collapses to the empty "read stdin" list.
        assert_eq!(normalize_input_paths(paths(&["-"]), true), Ok(vec![]));
        assert_eq!(normalize_input_paths(paths(&["-"]), false), Ok(vec![]));
    }

    #[test]
    fn dash_cannot_be_mixed_with_file_paths() {
        assert_eq!(
            normalize_input_paths(paths(&["-", "a.md"]), false),
            Err(InputError::StdinWithPaths)
        );
        assert_eq!(
            normalize_input_paths(paths(&["a.md", "-"]), false),
            Err(InputError::StdinWithPaths)
        );
    }

    #[test]
    fn named_paths_are_passed_through() {
        let named = paths(&["a.md", "docs"]);
        assert_eq!(normalize_input_paths(named.clone(), true), Ok(named));
    }

    #[test]
    fn parse_path_follows_the_same_rules() {
        assert_eq!(
            normalize_parse_path(Some(PathBuf::from("-")), true),
            Ok(None)
        );
        assert_eq!(normalize_parse_path(None, false), Ok(None));
        assert_eq!(normalize_parse_path(None, true), Err(InputError::NoInput));
        let named = Some(PathBuf::from("a.md"));
        assert_eq!(normalize_parse_path(named.clone(), true), Ok(named));
    }

    #[test]
    fn few_files_split_the_budget_to_saturate_it() {
        // 3 files sharing a budget of 8: each dispatches up to 3, so the inner
        // pools can collectively keep the budget (capped at 8) busy.
        assert_eq!(per_file_external_parallel(8, 3), 3);
        // 2 files split an even budget exactly.
        assert_eq!(per_file_external_parallel(8, 2), 4);
    }

    #[test]
    fn many_files_collapse_to_one_per_file() {
        // workers >= budget: no point dispatching more than one per file.
        assert_eq!(per_file_external_parallel(8, 8), 1);
        assert_eq!(per_file_external_parallel(8, 16), 1);
    }

    #[test]
    fn per_file_share_never_drops_below_one() {
        assert_eq!(per_file_external_parallel(1, 4), 1);
        assert_eq!(per_file_external_parallel(0, 4), 1);
        // A degenerate zero worker count must not divide by zero.
        assert_eq!(per_file_external_parallel(4, 0), 4);
    }

    #[test]
    fn auto_disables_color_when_term_is_dumb() {
        assert!(!resolve_color(
            ColorMode::Auto,
            false,
            false,
            Some(OsStr::new("dumb")),
            true,
        ));
    }

    mod apply_fixes {
        use super::super::apply_fixes;
        use crate::linter::diagnostics::{Diagnostic, Edit, Fix, Location};
        use rowan::TextRange;

        fn diag(input: &str, start: u32, end: u32, replacement: &str, safe: bool) -> Diagnostic {
            let range = TextRange::new(start.into(), end.into());
            let edits = vec![Edit {
                range,
                replacement: replacement.to_string(),
            }];
            let fix = if safe {
                Fix::safe("fix", edits)
            } else {
                Fix::unsafe_fix("fix", edits)
            };
            Diagnostic::warning(Location::from_range(range, input), "test", "test").with_fix(fix)
        }

        #[test]
        fn disjoint_fixes_all_apply() {
            let input = "aaa bbb ccc";
            let diagnostics = [
                diag(input, 0, 3, "XXX", true),
                diag(input, 8, 11, "ZZZ", true),
            ];
            let applied = apply_fixes(input, &diagnostics, false);
            assert_eq!(applied.output, "XXX bbb ZZZ");
            assert_eq!(applied.conflicted, 0);
        }

        // Two rules rewriting the same span used to panic while slicing the
        // input (ruff reports both `I001` and `F401` for an unused import).
        #[test]
        fn identical_ranges_apply_once_and_report_the_conflict() {
            let input = "import os\nprint()\n";
            let diagnostics = [
                diag(input, 0, 10, "import os\n\n", true),
                diag(input, 0, 10, "", true),
            ];
            let applied = apply_fixes(input, &diagnostics, false);
            assert_eq!(applied.output, "import os\n\nprint()\n");
            assert_eq!(applied.conflicted, 1);
        }

        #[test]
        fn partially_overlapping_fixes_skip_the_later_one() {
            let input = "aaa bbb ccc";
            let diagnostics = [diag(input, 0, 7, "X", true), diag(input, 4, 11, "Y", true)];
            let applied = apply_fixes(input, &diagnostics, false);
            assert_eq!(applied.output, "X ccc");
            assert_eq!(applied.conflicted, 1);
        }

        // A fix ending exactly where the next begins is not a conflict.
        #[test]
        fn abutting_fixes_both_apply() {
            let input = "aaabbb";
            let diagnostics = [diag(input, 0, 3, "X", true), diag(input, 3, 6, "Y", true)];
            let applied = apply_fixes(input, &diagnostics, false);
            assert_eq!(applied.output, "XY");
            assert_eq!(applied.conflicted, 0);
        }

        // An unsafe fix that is filtered out must not consume the span and
        // push the safe fix into a phantom conflict.
        #[test]
        fn skipped_unsafe_fix_leaves_the_span_free() {
            let input = "aaa bbb";
            let diagnostics = [
                diag(input, 0, 3, "UNSAFE", false),
                diag(input, 0, 3, "SAFE", true),
            ];
            let applied = apply_fixes(input, &diagnostics, false);
            assert_eq!(applied.output, "SAFE bbb");
            assert_eq!(applied.conflicted, 0);

            let applied = apply_fixes(input, &diagnostics, true);
            assert_eq!(applied.output, "UNSAFE bbb");
            assert_eq!(applied.conflicted, 1);
        }
    }

    #[test]
    fn auto_disables_color_when_term_is_unset() {
        assert!(!resolve_color(ColorMode::Auto, false, false, None, true));
    }

    #[test]
    fn auto_enables_color_on_tty_with_real_term() {
        assert!(resolve_color(
            ColorMode::Auto,
            false,
            false,
            Some(OsStr::new("xterm-256color")),
            true,
        ));
    }

    #[test]
    fn auto_disables_color_when_not_a_tty() {
        assert!(!resolve_color(
            ColorMode::Auto,
            false,
            false,
            Some(OsStr::new("xterm-256color")),
            false,
        ));
    }

    #[test]
    fn always_overrides_dumb_term() {
        assert!(resolve_color(
            ColorMode::Always,
            false,
            false,
            Some(OsStr::new("dumb")),
            false,
        ));
    }

    #[test]
    fn no_color_flag_overrides_always() {
        assert!(!resolve_color(
            ColorMode::Always,
            true,
            false,
            Some(OsStr::new("xterm-256color")),
            true,
        ));
    }

    mod format_overrides {
        use crate::apply_cli_overrides;

        fn cfg() -> crate::Config {
            crate::Config::default()
        }

        #[test]
        fn smart_punctuation_overrides_the_configured_mode() {
            let mut c = cfg();
            c.smart_punctuation = Some(crate::config::SmartPunctuation::Preserve);
            apply_cli_overrides(&mut c, &["smart-punctuation=unicode".to_owned()]).unwrap();
            assert_eq!(
                c.smart_punctuation,
                Some(crate::config::SmartPunctuation::Unicode)
            );
            assert!(apply_cli_overrides(&mut c, &["smart-punctuation=auto".to_owned()]).is_err());
        }

        #[test]
        fn extensions_dot_key_toggles_extension() {
            let mut c = cfg();
            assert!(!c.extensions.east_asian_line_breaks);
            assert!(!c.formatter_extensions.east_asian_line_breaks);
            apply_cli_overrides(
                &mut c,
                &["extensions.east-asian-line-breaks=true".to_string()],
            )
            .unwrap();
            assert!(c.extensions.east_asian_line_breaks);
            assert!(c.formatter_extensions.east_asian_line_breaks);
        }

        #[test]
        fn extensions_dot_key_rejects_snake_case_alias() {
            let mut c = cfg();
            let err = apply_cli_overrides(
                &mut c,
                &["extensions.east_asian_line_breaks=true".to_string()],
            )
            .unwrap_err();
            assert!(
                err.contains("unknown extension `east_asian_line_breaks`"),
                "{err}"
            );
            assert!(
                err.contains("did you mean `east-asian-line-breaks`?"),
                "{err}"
            );
        }

        #[test]
        fn extensions_dot_key_toggles_parser_only_extension() {
            let mut c = cfg();
            apply_cli_overrides(&mut c, &["extensions.citations=false".to_string()]).unwrap();
            assert!(!c.extensions.citations);
        }

        #[test]
        fn extensions_dot_key_toggles_formatter_only_extension() {
            let mut c = cfg();
            apply_cli_overrides(&mut c, &["extensions.smart-quotes=true".to_string()]).unwrap();
            assert!(c.formatter_extensions.smart_quotes);
        }

        #[test]
        fn extensions_dot_key_rejects_non_boolean_value() {
            let mut c = cfg();
            let err = apply_cli_overrides(
                &mut c,
                &["extensions.east-asian-line-breaks=maybe".to_string()],
            )
            .unwrap_err();
            assert!(err.contains("expected boolean"), "{err}");
        }

        #[test]
        fn extensions_dot_key_requires_name() {
            let mut c = cfg();
            let err = apply_cli_overrides(&mut c, &["extensions.=true".to_string()]).unwrap_err();
            assert!(err.contains("missing extension name"), "{err}");
        }

        #[test]
        fn unknown_top_level_key_still_errors() {
            let mut c = cfg();
            let err = apply_cli_overrides(&mut c, &["nope=1".to_string()]).unwrap_err();
            assert!(err.contains("unknown config key"), "{err}");
        }

        #[test]
        fn table_indent_override_sets_value() {
            let mut c = cfg();
            assert_eq!(c.table_indent, 2);
            apply_cli_overrides(&mut c, &["table-indent=0".to_string()]).unwrap();
            assert_eq!(c.table_indent, 0);
        }

        #[test]
        fn table_indent_override_rejects_out_of_range_value() {
            let mut c = cfg();
            let err = apply_cli_overrides(&mut c, &["table-indent=4".to_string()]).unwrap_err();
            assert!(err.contains("invalid value for `table-indent`"), "{err}");
        }

        #[test]
        fn table_indent_override_rejects_non_integer_value() {
            let mut c = cfg();
            let err = apply_cli_overrides(&mut c, &["table-indent=flush".to_string()]).unwrap_err();
            assert!(err.contains("invalid value for `table-indent`"), "{err}");
        }
    }
}
