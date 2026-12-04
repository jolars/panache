//! Paragraph handling utilities.
//!
//! Note: Most paragraph logic is in the main Parser since paragraphs
//! are tightly integrated with container handling.

use crate::options::ParserOptions;

use crate::parser::blocks::container_prefix::{ContainerPrefix, StripOp};
use crate::parser::blocks::raw_blocks::{extract_environment_name, is_inline_math_environment};
use crate::parser::utils::container_stack::OpenDisplayMath;
use crate::parser::utils::helpers::is_blank_line;

fn dollar_run(trimmed: &str) -> Option<(usize, &str)> {
    let run_len = trimmed.bytes().take_while(|b| *b == b'$').count();
    if run_len < 2 {
        return None;
    }
    Some((run_len, &trimmed[run_len..]))
}

/// Scan a paragraph line for bracket math delimiters and return the open state
/// after the line.
///
/// Mirrors the inline parsers (`try_parse_single_backslash_display_math` /
/// `try_parse_double_backslash_display_math`): delimiters may share a line
/// with content, the double form wins at a position when both extensions are
/// enabled, and there is no escape handling inside an open region.
fn scan_bracket_delimiters(
    line: &str,
    mut state: Option<OpenDisplayMath>,
    config: &ParserOptions,
) -> Option<OpenDisplayMath> {
    let single = config.extensions.tex_math_single_backslash;
    let double = config.extensions.tex_math_double_backslash;
    if !single && !double {
        return state;
    }

    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match state {
            None => {
                if bytes[i] == b'`' {
                    let run = bytes[i..].iter().take_while(|&&byte| byte == b'`').count();
                    i += crate::parser::inlines::code_spans::try_parse_code_span(&line[i..])
                        .map_or(run, |(len, ..)| len);
                } else if double && bytes[i..].starts_with(br"\\[") {
                    state = Some(OpenDisplayMath::DoubleBrackets);
                    i += 3;
                } else if single && bytes[i..].starts_with(br"\[") {
                    state = Some(OpenDisplayMath::SingleBrackets);
                    i += 2;
                } else if bytes[i] == b'\\'
                    && let Some((len, ..)) =
                        crate::parser::inlines::escapes::try_parse_escape(&line[i..])
                {
                    i += len;
                } else {
                    i += 1;
                }
            }
            Some(OpenDisplayMath::SingleBrackets) => {
                if bytes[i..].starts_with(br"\]") {
                    state = None;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            Some(OpenDisplayMath::DoubleBrackets) => {
                if bytes[i..].starts_with(br"\\]") {
                    state = None;
                    i += 3;
                } else {
                    i += 1;
                }
            }
            Some(OpenDisplayMath::Dollars(_) | OpenDisplayMath::Jupyter) => return state,
        }
    }
    state
}

/// Track multi-line math regions (`$$ ... $$`, `\[ ... \]`, `\\[ ... \\]`)
/// across buffered lines, or note a possible Jupyter math opener.
///
/// While a region of one delimiter kind is open, delimiters of the other
/// kinds are content and are ignored; only the matching closer changes state.
/// Jupyter instead verifies pending candidates through its inline matcher.
///
pub(in crate::parser) fn update_display_math_state(
    line_no_newline: &str,
    open_display_math: &mut Option<OpenDisplayMath>,
    config: &ParserOptions,
) {
    if config.extensions.tex_math_jupyter {
        if line_no_newline.trim().is_empty() {
            *open_display_math = None;
        } else if crate::parser::inlines::math::pending_jupyter_math(line_no_newline) {
            // Do not approximate Jupyter's brace depth, code spans, or bare
            // environments here. The continuation hook uses the same matcher
            // as inline emission before holding any following line.
            *open_display_math = Some(OpenDisplayMath::Jupyter);
        }
        return;
    }
    match *open_display_math {
        Some(OpenDisplayMath::Dollars(open_len)) => {
            let trimmed = line_no_newline.trim();
            if open_len < 4 && trimmed.contains("$$") {
                // The inline display matcher accepts a closer on a content line.
                *open_display_math = None;
                return;
            }
            if let Some((run_len, rest)) = dollar_run(trimmed) {
                let is_pure_dollars = rest.is_empty();
                let is_quarto_equation_attr_closer = rest.starts_with(char::is_whitespace) && {
                    let attr = rest.trim_start();
                    attr.starts_with('{') && attr.ends_with('}')
                };
                if (is_pure_dollars || is_quarto_equation_attr_closer) && run_len >= open_len {
                    *open_display_math = None;
                }
            }
        }
        Some(OpenDisplayMath::SingleBrackets | OpenDisplayMath::DoubleBrackets) => {
            *open_display_math =
                scan_bracket_delimiters(line_no_newline, *open_display_math, config);
        }
        None => {
            let trimmed = line_no_newline.trim_start();
            if config.extensions.tex_math_dollars
                && let Some((run_len, rest)) = dollar_run(trimmed)
                && (rest.trim_end().is_empty()
                    || (config.extensions.tex_math_gfm
                        && run_len < 4
                        && crate::parser::inlines::math::try_parse_display_math(trimmed).is_none()))
            {
                *open_display_math = Some(OpenDisplayMath::Dollars(run_len));
            } else {
                *open_display_math = scan_bracket_delimiters(line_no_newline, None, config);
            }
        }
        Some(OpenDisplayMath::Jupyter) => unreachable!("Jupyter state requires its extension"),
    }
}

/// A paragraph's stripped lookahead, scanned monotonically across math spans.
/// The owning buffer drops this cache when it is cleared or split, so another
/// paragraph cannot inherit its inline context.
#[derive(Debug, Clone)]
pub(crate) struct JupyterMathLookahead {
    text: String,
    first_line: usize,
    offsets: Vec<usize>,
    cursor: usize,
    ops: Vec<StripOp>,
    lazy_blockquote_gobble: bool,
}

impl JupyterMathLookahead {
    pub(crate) fn new<'a>(
        mut text: String,
        first_line: usize,
        prefix: &ContainerPrefix,
        following: impl Iterator<Item = &'a str>,
    ) -> Self {
        let mut offsets = vec![text.len()];
        for line in following
            .map(|line| prefix.strip(line))
            .take_while(|line| !is_blank_line(line))
        {
            text.push_str(line);
            offsets.push(text.len());
        }
        Self {
            text,
            first_line,
            offsets,
            cursor: 0,
            ops: prefix.ops().to_vec(),
            lazy_blockquote_gobble: prefix.lazy_blockquote_gobble,
        }
    }

    pub(crate) fn contains(&self, line: usize, prefix: &ContainerPrefix) -> bool {
        line >= self.first_line
            && line - self.first_line < self.offsets.len()
            && self.ops == prefix.ops()
            && self.lazy_blockquote_gobble == prefix.lazy_blockquote_gobble
    }

    /// Find math crossing the start of `line`, retaining the verified cursor
    /// so neither earlier spans nor the accumulated buffer need to be rescanned.
    pub(crate) fn closing_line(&mut self, line: usize) -> Option<usize> {
        let boundary = *self.offsets.get(line.checked_sub(self.first_line)?)?;
        while self.cursor < boundary {
            let rest = &self.text[self.cursor..];
            if matches!(rest.as_bytes()[0], b'$' | b'\\')
                && let Some((len, ..)) = crate::parser::inlines::math::jupyter_math(rest)
            {
                self.cursor += len;
                if self.cursor > boundary {
                    return Some(
                        self.first_line + self.offsets.partition_point(|&at| at < self.cursor) - 1,
                    );
                }
                continue;
            }
            if rest.starts_with("$$") {
                self.cursor += 2;
                continue;
            }
            if rest.starts_with('`')
                && let Some((len, ..)) =
                    crate::parser::inlines::code_spans::try_parse_code_span(rest)
            {
                self.cursor += len;
                continue;
            }
            self.cursor += if let Some(after_escape) = rest.strip_prefix('\\') {
                1 + after_escape.chars().next().map_or(0, char::len_utf8)
            } else {
                rest.chars().next().expect("character boundary").len_utf8()
            };
        }
        None
    }
}

fn extract_end_environment_name(line: &str) -> Option<&str> {
    let trimmed = line.trim_start();
    if !trimmed.starts_with("\\end{") {
        return None;
    }
    let rest = &trimmed[5..];
    let close = rest.find('}')?;
    let name = &rest[..close];
    if name.is_empty() {
        return None;
    }
    Some(name)
}

pub(in crate::parser) fn update_inline_math_environments(
    line: &str,
    open_inline_math_envs: &mut Vec<String>,
) {
    if let Some(env_name) = extract_environment_name(line)
        && is_inline_math_environment(env_name)
    {
        if !super::raw_blocks::tex_line_has_closer(line, &format!(r"\end{{{env_name}}}")) {
            open_inline_math_envs.push(env_name.to_string());
        }
    } else if let Some(open) = open_inline_math_envs.last()
        && extract_end_environment_name(line) == Some(open.as_str())
    {
        open_inline_math_envs.pop();
    }
}
