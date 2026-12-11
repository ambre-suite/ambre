//! HTML into the blocks a paste writes (`features/ambre-spec-prose-clipboard.md`).
//!
//! It runs in the markup module, beside the tree builder, so the Main
//! instance links neither the walk nor the style parser
//! (`ambre-spec-budgets.md section 5`). It answers the blocks Prose's own copy
//! writes and the tables between them, and Prose checks each mark again on
//! the paste. A value
//! this walk keeps already passes that check, so the two never disagree.
//!
//! The tree builder closes implied tags as a browser does. The walk then keeps
//! what an allowlist names: the block elements, the inline elements that are
//! formatting, and a few style declarations. Everything else is dropped, a
//! script and a remote reference included, so nothing a page carries runs or
//! loads. The walk holds its own stack, so a deep tree never recurses.

use ambre_core::{Count, FontSize, NarrowCount, Rgb, Rgba};
use ambre_prose_form::clip::{ClipBlock, ClipItem};
use ambre_prose_form::{DroppedElement, FormReport, MarkKey};

use crate::engine::prose::html_read::marks::FONT_SIZE_MAX;
use crate::engine::prose::html_read::state::{EmptyBlock, Reader};
use crate::engine::prose::html_read::table::items;
use crate::markup::{HtmlAttr, HtmlTree, attr};

/// The marks of a run, from its tags and its style.
mod marks;
/// The reader and its stacks.
mod state;
/// The tables of a paste and their grid.
mod table;
/// The allowlist of elements.
mod tags;
/// The walk of the tree.
mod walk;

/// The marks a paste sets, each spelled as the key Prose's registry declares
/// it (`ambre-spec-prose-schema.md section 3`).
#[derive(Clone, Copy, PartialEq, Eq)]
enum MarkRoot {
    Bold,
    Italic,
    Underline,
    Strike,
    Superscript,
    Subscript,
    Code,
    Link,
    Ink,
    Highlight,
    FontSize,
    FontFamily,
}

impl MarkRoot {
    /// The key the document stores the mark under.
    const fn as_str(self) -> &'static str {
        match self {
            Self::Bold => "b",
            Self::Italic => "i",
            Self::Underline => "u",
            Self::Strike => "s",
            Self::Superscript => "sup",
            Self::Subscript => "sub",
            Self::Code => "c",
            Self::Link => "a",
            Self::Ink => "fg",
            Self::Highlight => "bg",
            Self::FontSize => "fs",
            Self::FontFamily => "ff",
        }
    }

    fn key(self) -> MarkKey {
        MarkKey::from(self.as_str())
    }
}

/// The value of one mark, in the spelling the document stores.
type MarkValue = String;

/// The list nesting of a block a document read. It is zero outside a list,
/// one in a list, and two in a list inside an item.
pub enum ListNesting {}

impl NarrowCount for ListNesting {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ListNesting");
}

// A nesting is held to the depth a Markdown list is held to.
impl ambre_core::Recounts<super::md_read::ListDepth> for ListNesting {}

/// A document read whole, for an import. The blocks are the ones a paste of
/// the same document reads (`PROSE-IO-025`). The import also reads the list
/// nesting of each block, and what the walk left out.
pub struct DocumentRead {
    pub blocks: Vec<ClipBlock>,
    /// The nesting of each block of `blocks`, in order.
    pub nesting: Vec<Count<ListNesting>>,
    /// Each element the walk dropped or flattened (`PROSE-IO-005`).
    pub losses: FormReport,
}

/// Read the tree of an HTML document into the items a paste writes. The
/// markup module builds the tree (`ambre_convert::markup::HtmlTree`). A
/// document with no text reads as no item, and so does one the module found
/// nested past its bound.
///
/// An outermost table reads as a table laid out on its grid
/// (`PROSE-UI-225`). A table inside a cell, and one wider than
/// [`COLUMNS_MAX`](state::COLUMNS_MAX), read as one block or more per cell.
pub fn read(tree: &HtmlTree) -> Vec<ClipItem> {
    let mut reader = Reader::default();
    reader.walk(tree);
    reader.flush(EmptyBlock::Drop);
    items(reader.blocks, reader.tables)
}

/// Read the tree of an HTML document whole: the walk [`read`] runs, and what
/// it saw on the way. A paste reads the blocks alone.
pub fn read_document(tree: &HtmlTree) -> DocumentRead {
    let mut reader = Reader::default();
    reader.walk(tree);
    reader.flush(EmptyBlock::Drop);
    DocumentRead {
        blocks: reader.blocks,
        nesting: reader.nesting,
        losses: reader.losses,
    }
}

/// The loss an element the walk skips whole stands for. `None` names one
/// that carries no content: a title, a template or a metadata element.
fn skipped_loss(tag: &str, attrs: &[HtmlAttr]) -> Option<DroppedElement> {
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

/// The spelling a pasted size lands in, as Prose's paste reads a size. One
/// past the cap lands at the cap (`CANVAS-088`), and one under a point lands
/// at none.
pub(super) fn pasted_size(size: FontSize) -> Option<String> {
    let points = size.points().min(FONT_SIZE_MAX.points());
    if points < 1.0 {
        return None;
    }
    // A pasted size is a whole number of half points. So it is spelled as
    // the shortest decimal that reads back as it, as Prose's grammar spells
    // a size. The module thus links no float formatter.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the size is a whole number of half points in one to 1638 points"
    )]
    let halves = (points * 2.0).round() as u32;
    Some(if halves.is_multiple_of(2) {
        (halves / 2).to_string()
    } else {
        format!("{}.5", halves / 2)
    })
}

/// The one spelling a colour is stored as: six digits when opaque, eight
/// otherwise, in lower case, as Prose's mark grammar spells it.
pub(super) fn canonical_color(rgba: Rgba) -> String {
    match rgba.channels() {
        [_, _, _, 0xFF] => format!("#{:06x}", rgba.rgb().bits()),
        _ => format!("#{:08x}", rgba.bits()),
    }
}

/// A colour of six or eight hexadecimal digits, the six-digit one opaque.
pub(super) fn parse_hex(digits: &str) -> Option<Rgba> {
    if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let bits = u32::from_str_radix(digits, 16).ok()?;
    match digits.len() {
        6 => Some(Rgb::from_bits(bits).to_rgba(ambre_core::Alpha::OPAQUE)),
        8 => Some(Rgba::from_bits(bits)),
        _ => None,
    }
}
