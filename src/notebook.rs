use crate::Config;
use panache_formatter::notebook::{NotebookError, map_markdown_sources};

pub use panache_formatter::notebook::{
    is_notebook_path, notebook_without_markdown, visit_markdown_sources,
};

/// Format Markdown cells using the supplied, already resolved configuration.
/// Every byte outside changed `source` values is retained verbatim.
pub fn format_notebook(input: &str, config: &Config) -> Result<String, NotebookError> {
    map_markdown_sources(input, |text| {
        crate::format(text, Some(config.clone()), None)
    })
}

/// Reconstruct the notebook from each Markdown cell's lossless syntax tree.
#[doc(hidden)]
pub fn reparse_notebook(input: &str, config: &Config) -> Result<String, NotebookError> {
    map_markdown_sources(input, |text| {
        crate::parse(text, Some(config.clone())).text().to_string()
    })
}
