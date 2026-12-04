//! Shared utilities for parser implementation.
//!
//! This module contains utilities used by both block and inline parsers,
//! including attribute parsing, text buffering, container management, etc.

#[path = "utils/attributes.rs"]
pub mod attributes; // Public for use in inline parser and formatter
#[path = "utils/chunk_options.rs"]
pub mod chunk_options; // Public for hashpipe formatter
#[path = "utils/container_stack.rs"]
pub mod container_stack;
#[path = "utils/graft.rs"]
pub(crate) mod graft;
#[path = "utils/helpers.rs"]
pub mod helpers;
#[path = "utils/inline_emission.rs"]
pub mod inline_emission;
#[path = "utils/marker_utils.rs"]
pub mod marker_utils;
#[path = "utils/raw_html.rs"]
pub(crate) mod raw_html;
#[path = "utils/text_buffer.rs"]
pub mod text_buffer;
#[path = "utils/tree_copy.rs"]
pub(crate) mod tree_copy;
#[path = "utils/yaml_regions.rs"]
pub mod yaml_regions;
