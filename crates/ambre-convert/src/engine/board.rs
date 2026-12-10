//! The board reader of the boards module: a Figma or a Miro export to its
//! board (`crate::boards`).
//!
//! Each export is the JSON of a documented REST answer, read here into the
//! tree of the module's own JSON reader (`super::json`). The two tools write many optional keys. A key the
//! reader does not know is no error: the reader takes what it maps, and names
//! the rest in the board's losses. The JSON reader caps its nesting at 128,
//! so a hostile file never grows the module's stack through the parser.

use ambre_client_core::FileBytes;
use ambre_core::index::{IdxVec, Pos};
use ambre_core::{FileRefusal, Payload};

use super::json::{self, Json};
use crate::boards::{
    BoardDepth, BoardFormat, BoardItem, BoardKind, BoardLink, BoardLoss, BoardNode, BoardTree,
};
use crate::engine::board::figma::figma;
use crate::engine::board::miro::miro;
use crate::engine::board::values::rect;

/// The Figma reader.
mod figma;
/// The Miro reader.
mod miro;
/// The values both readers share.
mod values;

/// The deepest node the module walks. Toile refuses a board far shallower
/// than this (`Limits::max_depth`), so the bound only keeps a hostile file
/// from looping through a cycle of Miro parents.
const MAX_DEPTH: usize = 256;

/// The board of the export `data`, Figma or Miro, told apart by its keys.
///
/// # Errors
///
/// [`FileRefusal::Malformed`] when the bytes are no JSON, and
/// [`FileRefusal::OtherDocument`] for JSON that is neither export.
pub(super) fn read(data: &Payload<FileBytes>) -> Result<BoardTree, FileRefusal> {
    let root = json::parse(data).map_err(|refusal| match refusal {
        json::JsonRefusal::Malformed => FileRefusal::Malformed,
        json::JsonRefusal::TooDeep => FileRefusal::PastBound,
    })?;
    if let Some(document) = root.get("document").filter(|d| d.get("type").is_some()) {
        return Ok(figma(document));
    }
    if root.get("data").is_some_and(Json::is_array) {
        return Ok(miro(&root));
    }
    Err(FileRefusal::OtherDocument)
}

/// The arena under construction, shared by the two readers.
struct Build {
    nodes: IdxVec<BoardNode, BoardItem>,
    losses: Vec<BoardLoss>,
    depth: BoardDepth,
}

impl Build {
    fn new() -> Self {
        let mut nodes = IdxVec::new();
        nodes.push(BoardItem::new(BoardKind::Root, rect(None)));
        Self {
            nodes,
            losses: Vec::new(),
            depth: BoardDepth::Within,
        }
    }

    /// Append `item` under `parent`, and return its position.
    fn push(&mut self, parent: Pos<BoardNode>, item: BoardItem) -> Pos<BoardNode> {
        let at = self.nodes.push(item);
        if let Some(parent) = self.nodes.get_mut(parent) {
            parent.children.push(at);
        }
        at
    }

    fn finish(self, links: Vec<BoardLink>, format: BoardFormat) -> BoardTree {
        BoardTree::new(self.nodes, links, self.losses, format, self.depth)
    }
}

// -----------------------------------------------------------------------------
// Figma
// -----------------------------------------------------------------------------

// -----------------------------------------------------------------------------
// Miro
// -----------------------------------------------------------------------------

// -----------------------------------------------------------------------------
// Shared readers
// -----------------------------------------------------------------------------

/// The tests of the board readers.
#[cfg(test)]
#[path = "board_tests.rs"]
mod tests;
