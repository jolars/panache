use crate::config::WrapMode;
use crate::formatter::Formatter;
use crate::formatter::core::BlockquoteContext;
use crate::formatter::preserve::{
    lazy_code_quote_prefixes, preserve_lines, preserve_lines_unprefixed,
};
use crate::formatter::utils::is_block_element;
use crate::syntax::{Alert, AstNode, HtmlBlock, MystDirective, SyntaxKind, SyntaxNode};
use panache_parser::parser::blocks::definition_lists::try_parse_definition_marker;

impl Formatter {
    pub(super) fn format_block_quote(&mut self, node: &SyntaxNode, indent: usize) {
        log::trace!("Formatting blockquote");
        let depth = node
            .ancestors()
            .take_while(|ancestor| {
                !matches!(
                    ancestor.kind(),
                    SyntaxKind::LIST_ITEM
                        | SyntaxKind::DEFINITION
                        | SyntaxKind::FOOTNOTE_DEFINITION
                        | SyntaxKind::VITEPRESS_CONTAINER
                )
            })
            .filter(|ancestor| ancestor.kind() == SyntaxKind::BLOCK_QUOTE)
            .count()
            .max(1);

        let base_indent = " ".repeat(indent);
        let content_prefix = format!("{}{}", base_indent, "> ".repeat(depth)); // includes trailing space
        let blank_prefix = content_prefix.trim_end().to_string(); // no trailing space

        let wrap_mode = self.config.wrap.clone().unwrap_or(WrapMode::Reflow);
        let blockquote_children: Vec<_> = node.children().collect();
        let saved_blockquote_context = self.blockquote_context.clone();
        self.blockquote_context = Some(BlockquoteContext {
            in_list_continuation: false,
        });

        for child in &blockquote_children {
            match child.kind() {
                SyntaxKind::BLOCK_QUOTE_MARKER => continue,

                SyntaxKind::PARAGRAPH | SyntaxKind::PLAIN => {
                    if self.config.dialect() == panache_parser::Dialect::Pandoc
                        && let Some(first) = child.first_token()
                        && let Some(padding) = first.prev_token()
                        && padding
                            .prev_token()
                            .is_some_and(|marker| marker.kind() == SyntaxKind::BLOCK_QUOTE_MARKER)
                        && ((padding.text() == "\t" && first.text().starts_with(' '))
                            || (padding.text() == " " && first.text().starts_with("\t ")))
                        && !node.ancestors().any(|ancestor| {
                            matches!(
                                ancestor.kind(),
                                SyntaxKind::LIST_ITEM
                                    | SyntaxKind::DEFINITION
                                    | SyntaxKind::FOOTNOTE_DEFINITION
                            )
                        })
                    {
                        // Pandoc can read tab-indented quote text as code
                        // when tabs are preserved. Keep the padding and the
                        // original line breaks to preserve the input's
                        // meaning in either Pandoc reader mode. Inside a
                        // container the marker can move to a different tab
                        // stop, so use the normal prose layout there.
                        self.output.push_str(&blank_prefix);
                        self.output.push_str(padding.text());
                        self.output.push_str(&child.text().to_string());
                        if !self.output.ends_with('\n') {
                            self.output.push('\n');
                        }
                        continue;
                    }
                    let saved_math_width = self.config.math_line_width;
                    self.config.math_line_width =
                        saved_math_width.map(|width| width.saturating_sub(content_prefix.len()));
                    let mut lines = match wrap_mode {
                        WrapMode::Preserve => preserve_lines_unprefixed(child, &self.config),
                        WrapMode::Reflow => {
                            let width = self.config.line_width.saturating_sub(content_prefix.len());
                            self.wrapped_lines_for_paragraph(child, width)
                        }
                        WrapMode::Sentence
                        | WrapMode::SentenceWrap
                        | WrapMode::Semantic
                        | WrapMode::SemanticWrap => {
                            let width = self.config.line_width.saturating_sub(content_prefix.len());
                            self.sentence_lines_for_paragraph(child, &[width])
                        }
                    };
                    self.config.math_line_width = saved_math_width;
                    self.guard_reference_definition_start(&mut lines);
                    if self.config.dialect() == panache_parser::Dialect::Pandoc
                        && child
                            .prev_sibling()
                            .is_some_and(|prev| prev.kind() == SyntaxKind::LIST)
                        && lines
                            .first()
                            .is_some_and(|line| try_parse_definition_marker(line).is_some())
                    {
                        // The escaped marker would be lazy list-item prose
                        // without a blank line to close the list first.
                        self.output.push_str(&blank_prefix);
                        self.output.push('\n');
                    }
                    let para_start = self.output.len();
                    let mut literal_prefixes = if wrap_mode == WrapMode::Preserve
                        && self.config.dialect() == panache_parser::Dialect::CommonMark
                    {
                        lazy_code_quote_prefixes(child, depth)
                    } else {
                        Vec::new()
                    }
                    .into_iter()
                    .peekable();
                    for (index, line) in lines.iter().enumerate() {
                        if literal_prefixes
                            .peek()
                            .is_some_and(|(line, _)| *line == index)
                        {
                            let (_, prefix) = literal_prefixes.next().unwrap();
                            self.output.push_str(&prefix);
                            self.output.push_str(line);
                            self.output.push('\n');
                            continue;
                        }
                        if matches!(wrap_mode, WrapMode::Preserve) && line.is_empty() {
                            self.output.push_str(&blank_prefix);
                        } else {
                            self.output.push_str(&content_prefix);
                            if index == 0
                                && super::paragraphs::needs_inline_html_indent(
                                    child,
                                    line,
                                    &self.config,
                                )
                            {
                                self.output.push(' ');
                            }
                            // Reflow can expose a literal div fence at the
                            // start of an indented quote paragraph.
                            if index == 0
                                && self.config.parser_extensions.fenced_divs
                                && super::inline_layout::looks_like_div_fence_line(line)
                                && child
                                    .first_token()
                                    .is_some_and(|token| token.text().starts_with('\t'))
                            {
                                self.output.push('\\');
                            }
                            // The quote prefix can hide the source indentation
                            // that kept this underline in the paragraph.
                            if index > 0
                                && line.starts_with(['-', '='])
                                && panache_parser::parser::blocks::headings::try_parse_setext_heading(
                                    &["text\n", line], 0,
                                ).is_some()
                            {
                                self.output.push('\\');
                            }
                            self.output.push_str(line);
                        }
                        self.output.push('\n');
                    }
                    self.guard_definition_marker_start(para_start, 0);
                }
                SyntaxKind::ALERT => {
                    let alert = Alert::cast(child.clone()).expect("alert");
                    let marker = alert.marker().expect("alert marker");
                    self.output.push_str(&content_prefix);
                    self.output.push_str(&marker);
                    if let Some(title) = alert.title() {
                        self.output.push(' ');
                        self.output.push_str(title.text());
                    }
                    self.output.push('\n');

                    for alert_child in child.children() {
                        match alert_child.kind() {
                            SyntaxKind::PARAGRAPH => match wrap_mode {
                                WrapMode::Preserve => {
                                    for line in preserve_lines(&alert_child, &self.config) {
                                        if line.is_empty() {
                                            self.output.push_str(content_prefix.trim_end());
                                        } else {
                                            self.output.push_str(&content_prefix);
                                            self.output.push_str(&line);
                                        }
                                        self.output.push('\n');
                                    }
                                }
                                WrapMode::Reflow => {
                                    let width =
                                        self.config.line_width.saturating_sub(content_prefix.len());
                                    for line in
                                        self.wrapped_lines_for_paragraph(&alert_child, width)
                                    {
                                        self.output.push_str(&content_prefix);
                                        self.output.push_str(&line);
                                        self.output.push('\n');
                                    }
                                }
                                WrapMode::Sentence
                                | WrapMode::SentenceWrap
                                | WrapMode::Semantic
                                | WrapMode::SemanticWrap => {
                                    let width =
                                        self.config.line_width.saturating_sub(content_prefix.len());
                                    let lines =
                                        self.sentence_lines_for_paragraph(&alert_child, &[width]);
                                    for line in lines {
                                        self.output.push_str(&content_prefix);
                                        self.output.push_str(&line);
                                        self.output.push('\n');
                                    }
                                }
                            },
                            SyntaxKind::BLANK_LINE => {
                                self.output.push_str(&blank_prefix);
                                self.output.push('\n');
                            }
                            SyntaxKind::CODE_BLOCK => {
                                let rendered = self.render_to_buffer(&alert_child, indent, 0);
                                self.append_blockquote_prefixed_block(
                                    &rendered,
                                    &content_prefix,
                                    &blank_prefix,
                                    None,
                                );
                            }
                            _ => {
                                let rendered = self.render_to_buffer(
                                    &alert_child,
                                    indent,
                                    content_prefix.len(),
                                );
                                self.append_blockquote_prefixed_nested_block(
                                    &rendered,
                                    &base_indent,
                                    &content_prefix,
                                    &blank_prefix,
                                );
                            }
                        }
                    }
                }
                SyntaxKind::BLANK_LINE => {
                    self.output.push_str(&blank_prefix);
                    self.output.push('\n');
                }
                SyntaxKind::HORIZONTAL_RULE => {
                    let commonmark = self.config.dialect() == panache_parser::Dialect::CommonMark;
                    if child.prev_sibling().is_some_and(|prev| match prev.kind() {
                        SyntaxKind::LINE_BLOCK
                        | SyntaxKind::REFERENCE_DEFINITION
                        | SyntaxKind::HUGO_SHORTCODE_BLOCK
                        | SyntaxKind::SVELTE_BLOCK => true,
                        SyntaxKind::PARAGRAPH | SyntaxKind::PLAIN => commonmark,
                        SyntaxKind::FOOTNOTE_DEFINITION => !commonmark,
                        SyntaxKind::HORIZONTAL_RULE => !commonmark,
                        SyntaxKind::TEX_BLOCK if !commonmark => {
                            prev.text().to_string().lines().count() == 1
                        }
                        kind if !commonmark && HtmlBlock::can_cast(kind) => {
                            // Pandoc lets a single-line comment or PI be
                            // the text of a Setext heading.
                            let raw = crate::syntax::text_without_line_prefixes(&prev);
                            let raw = raw.trim_start();
                            (raw.starts_with("<!--") || raw.starts_with("<?"))
                                && raw.lines().count() == 1
                        }
                        _ => false,
                    }) {
                        self.output.push_str(&blank_prefix);
                        self.output.push('\n');
                    }
                    self.output.push_str(&content_prefix);
                    let available_width =
                        self.config.line_width.saturating_sub(content_prefix.len());
                    if !commonmark
                        && child.prev_sibling().is_some_and(|prev| {
                            prev.kind() == SyntaxKind::FOOTNOTE_DEFINITION && {
                                let text = prev.text().to_string();
                                let text = text.trim_end();
                                text.ends_with("]:") && !text.contains('\n')
                            }
                        })
                    {
                        self.output.push_str("* * *");
                    } else {
                        self.output
                            .push_str(&self.horizontal_rule_text(available_width));
                    }
                    self.output.push('\n');
                }
                SyntaxKind::HEADING => {
                    let heading_text = self.format_heading(child, 0);
                    for line in heading_text.lines() {
                        self.output.push_str(&content_prefix);
                        self.output.push_str(line);
                        self.output.push('\n');
                    }
                    if let Some(next) = child.next_sibling()
                        && next.kind() != SyntaxKind::BLANK_LINE
                        && (is_block_element(next.kind())
                            || (self.config.dialect() == panache_parser::Dialect::Pandoc
                                && next.kind() == SyntaxKind::HORIZONTAL_RULE))
                    {
                        self.output.push_str(&blank_prefix);
                        self.output.push('\n');
                    }
                }
                SyntaxKind::LIST => {
                    let list_output = self.render_to_buffer(child, 0, content_prefix.len());

                    let ends_in_list_continuation = self.append_blockquote_prefixed_list_output(
                        &list_output,
                        &base_indent,
                        &content_prefix,
                        &blank_prefix,
                    );
                    if let Some(ctx) = self.blockquote_context.as_mut() {
                        ctx.in_list_continuation = ends_in_list_continuation;
                    }
                }
                SyntaxKind::CODE_BLOCK => {
                    // A sibling fence can become list content after moving
                    // the preceding list marker to the quote's content column.
                    let fence_after_list = self.config.dialect()
                        == panache_parser::Dialect::CommonMark
                        && child
                            .children()
                            .any(|node| node.kind() == SyntaxKind::CODE_FENCE_OPEN)
                        && child
                            .siblings(rowan::Direction::Prev)
                            .skip(1)
                            .find(|prev| prev.kind() != SyntaxKind::BLANK_LINE)
                            .is_some_and(|prev| prev.kind() == SyntaxKind::LIST);
                    let leading_indent = (!fence_after_list
                        && !super::code_blocks::is_unclosed_fenced_code_block(child))
                    .then(|| Self::code_block_leading_indent(child));
                    let code_output = self.render_to_buffer(child, indent, 0);

                    self.append_blockquote_prefixed_block(
                        &code_output,
                        &content_prefix,
                        &blank_prefix,
                        leading_indent.as_deref(),
                    );
                    if let Some(ctx) = self.blockquote_context.as_mut() {
                        ctx.in_list_continuation = false;
                    }
                }
                SyntaxKind::DISPLAY_MATH => {
                    let rendered = self.render_to_buffer(child, 0, content_prefix.len());
                    let rendered = if child
                        .prev_sibling()
                        .is_none_or(|prev| prev.kind() == SyntaxKind::BLANK_LINE)
                    {
                        // Display math supplies a leading separator in a
                        // fresh buffer. The quote already owns that spacing.
                        rendered.strip_prefix('\n').unwrap_or(&rendered)
                    } else {
                        &rendered
                    };
                    self.append_blockquote_prefixed_block(
                        rendered,
                        &content_prefix,
                        &blank_prefix,
                        None,
                    );
                    if let Some(ctx) = self.blockquote_context.as_mut() {
                        ctx.in_list_continuation = false;
                    }
                }
                SyntaxKind::HTML_BLOCK
                | SyntaxKind::HTML_BLOCK_RAW
                | SyntaxKind::HTML_BLOCK_DIV => {
                    let html_output = self.render_to_buffer(child, indent, 0);
                    self.append_blockquote_prefixed_block(
                        &html_output,
                        &content_prefix,
                        &blank_prefix,
                        None,
                    );
                    if let Some(ctx) = self.blockquote_context.as_mut() {
                        ctx.in_list_continuation = false;
                    }
                }
                SyntaxKind::HUGO_SHORTCODE_BLOCK => {
                    let rendered = crate::syntax::text_without_line_prefixes(child);
                    for line in rendered.split_inclusive('\n') {
                        self.output.push_str(&content_prefix);
                        self.output.push_str(line);
                    }
                    if !self.output.ends_with('\n') {
                        self.output.push('\n');
                    }
                }
                SyntaxKind::VITEPRESS_CONTAINER
                | SyntaxKind::VITEPRESS_SNIPPET
                | SyntaxKind::VITEPRESS_TOC => {
                    let rendered = self.render_to_buffer(child, 0, content_prefix.len());
                    self.append_blockquote_prefixed_block(
                        &rendered,
                        &content_prefix,
                        &blank_prefix,
                        None,
                    );
                    if let Some(ctx) = self.blockquote_context.as_mut() {
                        ctx.in_list_continuation = false;
                    }
                }
                SyntaxKind::MYST_DIRECTIVE
                    if MystDirective::cast(child.clone())
                        .is_some_and(|directive| directive.body().is_some()) =>
                {
                    let rendered = self.render_to_buffer(child, 0, content_prefix.len());
                    // A literal `>` in the body is content, so every line
                    // still needs the enclosing blockquote prefix.
                    self.append_blockquote_prefixed_block(
                        &rendered,
                        &content_prefix,
                        &blank_prefix,
                        None,
                    );
                    if let Some(ctx) = self.blockquote_context.as_mut() {
                        ctx.in_list_continuation = false;
                    }
                }
                SyntaxKind::TEX_BLOCK => {
                    let tex_output = self.render_to_buffer(child, indent, 0);

                    self.append_blockquote_prefixed_block(
                        &tex_output,
                        &content_prefix,
                        &blank_prefix,
                        None,
                    );
                }
                SyntaxKind::PIPE_TABLE
                | SyntaxKind::GRID_TABLE
                | SyntaxKind::SIMPLE_TABLE
                | SyntaxKind::MULTILINE_TABLE => {
                    let saved_prefix = self.config.table_quote_prefix.replace(content_prefix.len());
                    let table_output = self.render_to_buffer(child, 0, 0);
                    self.config.table_quote_prefix = saved_prefix;

                    let min_indent = table_output
                        .lines()
                        .filter(|line| !line.trim().is_empty())
                        .map(|line| line.len() - line.trim_start().len())
                        .min()
                        .unwrap_or(0);
                    let dedented: String = table_output
                        .lines()
                        .map(|line| {
                            if line.trim().is_empty() {
                                String::new()
                            } else {
                                line[min_indent..].to_string()
                            }
                        })
                        .collect::<Vec<_>>()
                        .join("\n");

                    self.append_blockquote_prefixed_block(
                        &dedented,
                        &content_prefix,
                        &blank_prefix,
                        None,
                    );
                    if let Some(ctx) = self.blockquote_context.as_mut() {
                        ctx.in_list_continuation = false;
                    }
                }
                SyntaxKind::LINE_BLOCK | SyntaxKind::REFERENCE_DEFINITION => {
                    let rendered = self.render_to_buffer(child, 0, 0);

                    self.append_blockquote_prefixed_block(
                        &rendered,
                        &content_prefix,
                        &blank_prefix,
                        None,
                    );
                    if let Some(ctx) = self.blockquote_context.as_mut() {
                        ctx.in_list_continuation = false;
                    }
                }
                SyntaxKind::DEFINITION_LIST => {
                    let def_output = self.render_to_buffer(child, 0, content_prefix.len());

                    self.append_blockquote_prefixed_block(
                        &def_output,
                        &content_prefix,
                        &blank_prefix,
                        None,
                    );
                    if let Some(ctx) = self.blockquote_context.as_mut() {
                        ctx.in_list_continuation = false;
                    }
                }
                SyntaxKind::BLOCK_QUOTE => {
                    self.format_node_sync(child, indent);
                    if let Some(ctx) = self.blockquote_context.as_mut() {
                        ctx.in_list_continuation = false;
                    }
                }
                _ => {
                    let rendered = self.render_to_buffer(child, 0, content_prefix.len());

                    let rendered = if child.kind() == SyntaxKind::DISPLAY_MATH
                        && self.config.parser_extensions.tex_math_gfm
                        && child
                            .prev_sibling()
                            .is_none_or(|prev| prev.kind() == SyntaxKind::BLANK_LINE)
                    {
                        rendered.strip_prefix('\n').unwrap_or(&rendered)
                    } else {
                        &rendered
                    };

                    self.append_blockquote_prefixed_nested_block(
                        rendered,
                        &base_indent,
                        &content_prefix,
                        &blank_prefix,
                    );
                    if let Some(ctx) = self.blockquote_context.as_mut() {
                        ctx.in_list_continuation = false;
                    }
                }
            }
        }
        self.blockquote_context = saved_blockquote_context;
    }
}
