//! The two entry points of the walk: a paste reads the items, and an import
//! reads the document whole.

use ambre_core::{Count, NarrowCount};
use ambre_prose_form::FormReport;
use ambre_prose_form::clip::{ClipBlock, ClipItem};

use crate::engine::prose::html_read::picture::Pictures;
use crate::engine::prose::html_read::state::{EmptyBlock, Reader};
use crate::engine::prose::html_read::table::items;
use crate::markup::HtmlTree;

/// The list nesting of a block a document read. It is zero outside a list,
/// one in a list, and two in a list inside an item.
pub enum ListNesting {}

impl NarrowCount for ListNesting {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ListNesting");
}

// A nesting is held to the depth a Markdown list is held to.
impl ambre_core::Recounts<crate::engine::prose::md_read::ListDepth> for ListNesting {}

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
/// [`COLUMNS_MAX`](super::state::COLUMNS_MAX), read as one block or more per cell.
/// So does one whose grid holds more than the paste cell bound (`PROSE-163`).
pub fn read(tree: &HtmlTree) -> Vec<ClipItem> {
    let mut reader = Reader {
        pictures: Some(Pictures::of(tree)),
        ..Reader::default()
    };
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
