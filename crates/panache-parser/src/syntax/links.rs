//! Link and image AST node wrappers.

use super::ast::support;
use super::{AstNode, PanacheLanguage, SyntaxKind, SyntaxNode};

pub struct Link(SyntaxNode);

impl AstNode for Link {
    type Language = PanacheLanguage;

    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::LINK
    }

    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self(syntax))
        } else {
            None
        }
    }

    fn syntax(&self) -> &SyntaxNode {
        &self.0
    }
}

impl Link {
    /// Returns the link text node.
    pub fn text(&self) -> Option<LinkText> {
        support::child(&self.0)
    }

    /// Returns the link destination node.
    pub fn dest(&self) -> Option<LinkDest> {
        support::child(&self.0)
    }

    /// Returns the reference label for reference-style links.
    pub fn reference(&self) -> Option<LinkRef> {
        support::child(&self.0)
    }
}

pub struct AutoLink(SyntaxNode);

impl AstNode for AutoLink {
    type Language = PanacheLanguage;

    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::AUTO_LINK
    }

    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self(syntax))
        } else {
            None
        }
    }

    fn syntax(&self) -> &SyntaxNode {
        &self.0
    }
}

impl AutoLink {
    /// Returns the autolink target text without angle brackets.
    pub fn target(&self) -> String {
        self.0
            .children_with_tokens()
            .filter_map(|it| it.into_token())
            .filter(|token| token.kind() == SyntaxKind::TEXT)
            .map(|token| token.text().to_string())
            .collect()
    }
}

pub struct LinkText(SyntaxNode);

impl AstNode for LinkText {
    type Language = PanacheLanguage;

    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::LINK_TEXT
    }

    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self(syntax))
        } else {
            None
        }
    }

    fn syntax(&self) -> &SyntaxNode {
        &self.0
    }
}

impl LinkText {
    /// Returns the text content with line breaks represented by spaces.
    pub fn text_content(&self) -> String {
        let mut text = String::new();
        for token in super::ast::visible_text_tokens(&self.0) {
            match token.kind() {
                SyntaxKind::TEXT => text.push_str(token.text()),
                SyntaxKind::NEWLINE | SyntaxKind::HARD_LINE_BREAK => text.push(' '),
                _ => {}
            }
        }
        text
    }

    /// Returns the source label without container prefixes, used for
    /// reference-label matching.
    ///
    /// This preserves inline markup, which [`text_content`](Self::text_content)
    /// omits. That matters for shortcut/collapsed reference links whose
    /// label parses as inline structure (e.g. a code span `` [`insta`] ``):
    /// the reference definition stores its label as raw text, and the parser's
    /// refdef map matches on raw text, so usage-side label extraction must do
    /// the same or the labels won't compare equal.
    pub fn raw_label(&self) -> String {
        super::ast::raw_text(&self.0)
    }
}

pub struct LinkDest(SyntaxNode);

impl AstNode for LinkDest {
    type Language = PanacheLanguage;

    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::LINK_DEST
    }

    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self(syntax))
        } else {
            None
        }
    }

    fn syntax(&self) -> &SyntaxNode {
        &self.0
    }
}

impl LinkDest {
    pub fn url_node(&self) -> Option<LinkDestUrl> {
        support::child(&self.0)
    }

    pub fn title_node(&self) -> Option<LinkDestTitle> {
        support::child(&self.0)
    }

    /// Returns the URL/destination as a string, excluding link delimiters.
    pub fn url(&self) -> String {
        self.0.text().to_string()
    }

    /// Returns the URL without parentheses.
    pub fn url_content(&self) -> String {
        if let Some(url) = self.url_node() {
            return url.value();
        }
        let text = self.0.text().to_string();
        text.trim_start_matches('(')
            .trim_end_matches(')')
            .to_string()
    }

    pub fn title(&self) -> Option<String> {
        self.title_node().map(|title| title.value())
    }

    pub fn url_range(&self) -> Option<rowan::TextRange> {
        self.url_node().map(|url| url.value_range())
    }

    pub fn title_range(&self) -> Option<rowan::TextRange> {
        self.title_node().map(|title| title.value_range())
    }

    pub fn range_text<'a>(&self, source: &'a str) -> &'a str {
        range_text(source, self.0.text_range())
    }

    pub fn url_range_text<'a>(&self, source: &'a str) -> &'a str {
        self.url_range()
            .map(|range| range_text(source, range))
            .unwrap_or_default()
    }

    pub fn title_range_text(&self, source: &str) -> Option<String> {
        self.title_range()
            .map(|range| range_text(source, range).to_string())
    }

    /// Returns the range for a hash-anchor id within destination text (without '#').
    pub fn hash_anchor_id_range(&self) -> Option<rowan::TextRange> {
        let text = self.url_content();
        let hash_idx = text.find('#')?;
        let after_hash = &text[hash_idx + 1..];
        let id_len = after_hash
            .chars()
            .take_while(|ch| !ch.is_whitespace() && *ch != ')')
            .map(char::len_utf8)
            .sum::<usize>();
        if id_len == 0 {
            return None;
        }
        let url_range = self.url_range()?;
        let start = url_range.start() + rowan::TextSize::from((hash_idx + 1) as u32);
        let end = start + rowan::TextSize::from(id_len as u32);
        Some(rowan::TextRange::new(start, end))
    }

    /// Returns the hash-anchor id within destination text (without '#').
    pub fn hash_anchor_id(&self) -> Option<String> {
        let text = self.url_content();
        let hash_idx = text.find('#')?;
        let after_hash = &text[hash_idx + 1..];
        let id_len = after_hash
            .chars()
            .take_while(|ch| !ch.is_whitespace() && *ch != ')')
            .map(char::len_utf8)
            .sum::<usize>();
        if id_len == 0 {
            return None;
        }
        Some(after_hash[..id_len].to_string())
    }
}

pub struct LinkDestUrl(SyntaxNode);

impl AstNode for LinkDestUrl {
    type Language = PanacheLanguage;

    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::LINK_DEST_URL
    }

    fn cast(syntax: SyntaxNode) -> Option<Self> {
        Self::can_cast(syntax.kind()).then(|| Self(syntax))
    }

    fn syntax(&self) -> &SyntaxNode {
        &self.0
    }
}

impl LinkDestUrl {
    pub fn value(&self) -> String {
        child_text(&self.0, SyntaxKind::TEXT)
    }

    pub fn value_range(&self) -> rowan::TextRange {
        child_text_range(&self.0, SyntaxKind::TEXT).unwrap_or_else(|| {
            let marker_end = self
                .0
                .children_with_tokens()
                .filter_map(|element| element.into_token())
                .find(|token| token.kind() == SyntaxKind::LINK_DEST_URL_MARKER)
                .map_or(self.0.text_range().start(), |token| {
                    token.text_range().end()
                });
            rowan::TextRange::empty(marker_end)
        })
    }
}

pub struct LinkDestTitle(SyntaxNode);

impl AstNode for LinkDestTitle {
    type Language = PanacheLanguage;

    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::LINK_DEST_TITLE
    }

    fn cast(syntax: SyntaxNode) -> Option<Self> {
        Self::can_cast(syntax.kind()).then(|| Self(syntax))
    }

    fn syntax(&self) -> &SyntaxNode {
        &self.0
    }
}

impl LinkDestTitle {
    pub fn value(&self) -> String {
        child_text(&self.0, SyntaxKind::TEXT)
    }

    pub fn value_range(&self) -> rowan::TextRange {
        child_text_range(&self.0, SyntaxKind::TEXT).unwrap_or_else(|| {
            let marker_end = self
                .0
                .children_with_tokens()
                .filter_map(|element| element.into_token())
                .find(|token| token.kind() == SyntaxKind::LINK_DEST_TITLE_MARKER)
                .map_or(self.0.text_range().start(), |token| {
                    token.text_range().end()
                });
            rowan::TextRange::empty(marker_end)
        })
    }
}

fn child_text(node: &SyntaxNode, kind: SyntaxKind) -> String {
    node.children_with_tokens()
        .filter_map(|element| element.into_token())
        .filter(|token| token.kind() == kind)
        .map(|token| token.text().to_string())
        .collect()
}

fn child_text_range(node: &SyntaxNode, kind: SyntaxKind) -> Option<rowan::TextRange> {
    let mut tokens = node
        .children_with_tokens()
        .filter_map(|element| element.into_token())
        .filter(|token| token.kind() == kind);
    let first = tokens.next()?.text_range();
    let end = tokens
        .last()
        .map_or(first.end(), |token| token.text_range().end());
    Some(rowan::TextRange::new(first.start(), end))
}

fn range_text(source: &str, range: rowan::TextRange) -> &str {
    let start: usize = range.start().into();
    let end: usize = range.end().into();
    &source[start..end]
}

pub struct LinkRef(SyntaxNode);

impl AstNode for LinkRef {
    type Language = PanacheLanguage;

    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::LINK_REF
    }

    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self(syntax))
        } else {
            None
        }
    }

    fn syntax(&self) -> &SyntaxNode {
        &self.0
    }
}

impl LinkRef {
    /// Returns the reference label text.
    pub fn label(&self) -> String {
        self.0
            .children_with_tokens()
            .filter_map(|it| it.into_token())
            .filter(|token| token.kind() == SyntaxKind::TEXT)
            .map(|token| token.text().to_string())
            .collect()
    }

    /// Returns the text range for the reference label (without brackets).
    pub fn label_range(&self) -> Option<rowan::TextRange> {
        self.0
            .children_with_tokens()
            .filter_map(|it| it.into_token())
            .find(|token| token.kind() == SyntaxKind::TEXT)
            .map(|token| token.text_range())
    }

    /// Returns the text range for the label value (without brackets).
    pub fn label_value_range(&self) -> Option<rowan::TextRange> {
        self.label_range()
    }
}

pub struct ImageLink(SyntaxNode);

impl AstNode for ImageLink {
    type Language = PanacheLanguage;

    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::IMAGE_LINK
    }

    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self(syntax))
        } else {
            None
        }
    }

    fn syntax(&self) -> &SyntaxNode {
        &self.0
    }
}

impl ImageLink {
    /// Returns the alt text node.
    pub fn alt(&self) -> Option<ImageAlt> {
        support::child(&self.0)
    }

    /// Returns the image destination.
    pub fn dest(&self) -> Option<LinkDest> {
        support::child(&self.0)
    }

    /// Returns the reference label for reference-style images.
    pub fn reference(&self) -> Option<LinkRef> {
        support::child(&self.0)
    }

    /// Returns the reference label text for reference-style images.
    pub fn reference_label(&self) -> Option<String> {
        self.reference().map(|link_ref| link_ref.label())
    }

    /// Returns the text range for the reference label in reference-style images.
    pub fn reference_label_range(&self) -> Option<rowan::TextRange> {
        self.reference().and_then(|link_ref| link_ref.label_range())
    }
}

pub struct ImageAlt(SyntaxNode);

impl AstNode for ImageAlt {
    type Language = PanacheLanguage;

    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::IMAGE_ALT
    }

    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self(syntax))
        } else {
            None
        }
    }

    fn syntax(&self) -> &SyntaxNode {
        &self.0
    }
}

impl ImageAlt {
    /// Returns the source label, preserving inline markup and omitting
    /// container prefixes.
    pub fn raw_label(&self) -> String {
        super::ast::raw_text(&self.0)
    }

    /// Whether this description is rendered as a figure caption.
    pub fn is_figure_caption(&self) -> bool {
        self.0
            .parent()
            .and_then(ImageLink::cast)
            .and_then(|image| image.syntax().parent())
            .and_then(Figure::cast)
            .is_some()
    }

    /// Returns the alt text content.
    pub fn text(&self) -> String {
        super::ast::visible_text_tokens(&self.0)
            .filter(|token| token.kind() == SyntaxKind::TEXT)
            .map(|token| token.text().to_string())
            .collect()
    }
}

pub struct Figure(SyntaxNode);

impl AstNode for Figure {
    type Language = PanacheLanguage;

    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::FIGURE
    }

    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self(syntax))
        } else {
            None
        }
    }

    fn syntax(&self) -> &SyntaxNode {
        &self.0
    }
}

impl Figure {
    /// Returns the image link within the figure.
    pub fn image(&self) -> Option<ImageLink> {
        support::child(&self.0)
    }
}

/// A bracket-shape pattern (`[foo]`, `[text][label]`, `[text][]`,
/// `![alt]`, ...) that did not resolve as a link or image — i.e. no
/// matching reference definition was found.
///
/// Distinct from `Link` / `ImageLink` so downstream tools (linter, LSP,
/// formatter, salsa, pandoc-ast projector) can attach behavior to
/// unresolved bracket-shape patterns without the parser having to lie
/// about resolution. Use `is_image()` to discriminate `[foo]` from
/// `![foo]` shapes.
pub struct UnresolvedReference(SyntaxNode);

impl AstNode for UnresolvedReference {
    type Language = PanacheLanguage;

    fn can_cast(kind: SyntaxKind) -> bool {
        kind == SyntaxKind::UNRESOLVED_REFERENCE
    }

    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self(syntax))
        } else {
            None
        }
    }

    fn syntax(&self) -> &SyntaxNode {
        &self.0
    }
}

impl UnresolvedReference {
    /// The link's bracket text as parsed inline children, excluding images.
    pub fn text_node(&self) -> Option<LinkText> {
        support::child(&self.0)
    }

    /// `true` if this is an image-shape reference (`![alt]...`),
    /// `false` for a link-shape reference (`[text]...`). Determined
    /// from the leading byte of the node's source text.
    pub fn is_image(&self) -> bool {
        self.0.text().to_string().as_bytes().first() == Some(&b'!')
    }

    /// The visible bracket text, excluding inline markup and HTML attributes.
    pub fn text(&self) -> String {
        if let Some(link_text) = support::child::<LinkText>(&self.0) {
            return link_text.text_content();
        }
        if let Some(image_alt) = support::child::<ImageAlt>(&self.0) {
            return image_alt.text();
        }
        super::ast::visible_text_tokens(&self.0)
            .filter(|token| token.kind() == SyntaxKind::TEXT)
            .map(|token| token.text().to_string())
            .collect()
    }

    /// The raw bracket text used to match shortcut and collapsed labels.
    pub fn raw_label(&self) -> String {
        if let Some(text) = self.text_node() {
            return text.raw_label();
        }
        if let Some(alt) = support::child::<ImageAlt>(&self.0) {
            return alt.raw_label();
        }
        self.text()
    }

    /// The reference label for full / collapsed forms
    /// (`[text][label]` → `Some("label")`; `[text][]` → `Some("text")`;
    /// `[text]` shortcut → `None`).
    pub fn label(&self) -> Option<String> {
        support::child::<LinkRef>(&self.0).map(|r| r.label())
    }

    /// Source range of the node.
    pub fn text_range(&self) -> rowan::TextRange {
        self.0.text_range()
    }
}

/// A Pandoc wikilink: `[[url]]`, `[[url|title]]`, `![[url]]`,
/// `![[url|title]]`. Both `WIKI_LINK` and `IMAGE_WIKI_LINK` cast to this
/// wrapper; discriminate with [`WikiLink::is_image`]. The URL and (when
/// present) title are flat raw-text spans — wikilink children are not
/// recursively parsed for inline markup, matching pandoc behavior.
pub struct WikiLink(SyntaxNode);

impl AstNode for WikiLink {
    type Language = PanacheLanguage;

    fn can_cast(kind: SyntaxKind) -> bool {
        matches!(kind, SyntaxKind::WIKI_LINK | SyntaxKind::IMAGE_WIKI_LINK)
    }

    fn cast(syntax: SyntaxNode) -> Option<Self> {
        if Self::can_cast(syntax.kind()) {
            Some(Self(syntax))
        } else {
            None
        }
    }

    fn syntax(&self) -> &SyntaxNode {
        &self.0
    }
}

impl WikiLink {
    /// `true` if this is an image wikilink (`![[...]]`), `false` for a
    /// regular wikilink (`[[...]]`).
    pub fn is_image(&self) -> bool {
        self.0.kind() == SyntaxKind::IMAGE_WIKI_LINK
    }

    /// The URL slot text. Always present in a well-formed wikilink.
    pub fn url(&self) -> Option<String> {
        self.0
            .children()
            .find(|n| n.kind() == SyntaxKind::WIKI_LINK_URL)
            .map(|n| n.text().to_string())
    }

    /// The title slot text. `None` for the pipe-less `[[url]]` form.
    pub fn title(&self) -> Option<String> {
        self.0
            .children()
            .find(|n| n.kind() == SyntaxKind::WIKI_LINK_TITLE)
            .map(|n| n.text().to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::{AstNode, ImageLink, Link, UnresolvedReference};

    #[test]
    fn raw_reference_labels_omit_container_prefixes_and_preserve_markup() {
        for definition in ["", "\n[*hello* world]: /url\n"] {
            for prefix in ["", "!"] {
                let input = format!("> {prefix}[*hello* \n> world]\n{definition}");
                let tree = crate::parse(&input, None);
                assert_eq!(tree.text().to_string(), input);
                let label = if let Some(unresolved) =
                    tree.descendants().find_map(UnresolvedReference::cast)
                {
                    unresolved.raw_label()
                } else if let Some(image) = tree.descendants().find_map(ImageLink::cast) {
                    image.alt().unwrap().raw_label()
                } else {
                    tree.descendants()
                        .find_map(Link::cast)
                        .unwrap()
                        .text()
                        .unwrap()
                        .raw_label()
                };
                assert_eq!(
                    label.split_whitespace().collect::<Vec<_>>().join(" "),
                    "*hello* world"
                );
            }
        }
    }

    #[test]
    fn image_reference_label_and_range_are_extracted() {
        let input = "![Alt text][img]\n\n[img]: /url\n";
        let tree = crate::parse(input, None);
        let image = tree
            .descendants()
            .find_map(ImageLink::cast)
            .expect("image link");

        assert_eq!(image.reference_label().as_deref(), Some("img"));

        let range = image.reference_label_range().expect("label range");
        let start: usize = range.start().into();
        let end: usize = range.end().into();
        assert_eq!(&input[start..end], "img");
    }

    #[test]
    fn unresolved_image_reference_label_is_extracted() {
        let input = "![Alt text][img]";
        let tree = crate::parse(input, None);
        let unresolved = tree
            .descendants()
            .find_map(UnresolvedReference::cast)
            .expect("unresolved reference");

        assert!(unresolved.is_image(), "expected image-shape unresolved ref");
        assert_eq!(unresolved.label().as_deref(), Some("img"));
    }

    #[test]
    fn unresolved_link_reference_label_is_extracted() {
        let input = "[link text][missing]";
        let tree = crate::parse(input, None);
        let unresolved = tree
            .descendants()
            .find_map(UnresolvedReference::cast)
            .expect("unresolved reference");

        assert!(!unresolved.is_image(), "expected link-shape unresolved ref");
        assert_eq!(unresolved.label().as_deref(), Some("missing"));
    }

    #[test]
    fn unresolved_shortcut_reference_has_no_label() {
        let input = "[no refdef]";
        let tree = crate::parse(input, None);
        let unresolved = tree
            .descendants()
            .find_map(UnresolvedReference::cast)
            .expect("unresolved reference");

        assert!(!unresolved.is_image());
        assert!(unresolved.label().is_none());
    }

    #[test]
    fn unresolved_reference_keeps_raw_label_separate_from_visible_text() {
        for prefix in ["", "!"] {
            let input = format!("{prefix}[<span class=\"badge\">Title</span>]");
            let tree = crate::parse(&input, None);
            let unresolved = tree
                .descendants()
                .find_map(UnresolvedReference::cast)
                .expect("unresolved reference");

            assert_eq!(unresolved.text(), "Title");
            assert_eq!(unresolved.raw_label(), "<span class=\"badge\">Title</span>");
        }
    }
}
