//! The allowlist of the walk: the elements it skips with their content, the
//! blocks it keeps, and the inline elements it reads through.

use ambre_prose_form::DroppedElement;

use crate::markup::{HtmlAttr, attr};

/// Elements whose whole subtree carries nothing a paste keeps.
pub(super) const SKIPPED: [&str; 14] = [
    "head", "script", "style", "template", "noscript", "iframe", "object", "embed", "title",
    "select", "textarea", "button", "canvas", "video",
];

/// Elements that close the block before them and open one of their own.
pub(super) const BLOCKS: [&str; 29] = [
    "p",
    "div",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "li",
    "pre",
    "blockquote",
    "section",
    "article",
    "header",
    "footer",
    "main",
    "aside",
    "nav",
    "figure",
    "figcaption",
    "address",
    "dt",
    "dd",
    "table",
    "tr",
    "td",
    "th",
    "caption",
    "center",
];

/// The block elements an empty instance of which still makes a paragraph.
pub(super) const KEPT_EMPTY: [&str; 11] = [
    "p", "h1", "h2", "h3", "h4", "h5", "h6", "li", "pre", "td", "th",
];

/// Elements the walk reads as their text alone, with no loss to report.
/// Each is structure a block or a mark already stands for, or markup that
/// carries no content. Any element outside this list, [`BLOCKS`], [`SKIPPED`]
/// and the ones [`Reader::enter`](super::state::Reader::enter) reads is reported (`PROSE-IO-005`).
pub(super) const TRANSPARENT: [&str; 50] = [
    "html", "body", "span", "font", "ul", "ol", "br", "input", "b", "strong", "i", "em", "cite",
    "dfn", "var", "u", "ins", "s", "strike", "del", "sup", "sub", "code", "kbd", "samp", "tt", "a",
    "thead", "tbody", "tfoot", "colgroup", "col", "small", "big", "mark", "abbr", "q", "label",
    "time", "wbr", "bdi", "bdo", "data", "nobr", "o:p", "meta", "link", "dl", "picture", "source",
];

/// The loss an element the walk skips whole stands for. `None` names one
/// that carries no content: a title, a template or a metadata element.
pub(super) fn skipped_loss(tag: &str, attrs: &[HtmlAttr]) -> Option<DroppedElement> {
    match tag {
        "script" => Some(DroppedElement::Script),
        "style" => Some(DroppedElement::Stylesheet),
        // A stylesheet, a font or a preload names an address the import
        // never fetches (`PROSE-IO-062`).
        "link" => attr(attrs, "rel")
            .is_some_and(|rel| {
                rel.split_ascii_whitespace().any(|r| {
                    ["stylesheet", "preload", "prefetch", "import"]
                        .iter()
                        .any(|kind| r.eq_ignore_ascii_case(kind))
                })
            })
            .then_some(DroppedElement::Stylesheet),
        "iframe" | "frame" | "frameset" | "object" | "embed" | "canvas" | "video" | "audio"
        | "applet" => Some(DroppedElement::EmbeddedContent),
        "select" | "textarea" | "button" => Some(DroppedElement::FormControl),
        _ => None,
    }
}
