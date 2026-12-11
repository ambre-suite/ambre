//! The entry point of the board reader, and the arena its two readers fill.

use ambre_client_core::FileBytes;
use ambre_core::index::{IdxVec, Pos};
use ambre_core::{FileRefusal, Payload};

use crate::boards::{
    BoardDepth, BoardFormat, BoardItem, BoardKind, BoardLink, BoardLoss, BoardNode, BoardTree,
};
use crate::engine::board::figma::figma;
use crate::engine::board::miro::miro;
use crate::engine::board::values::rect;
use crate::engine::json::{self, Json};

/// The deepest node the module walks. Toile refuses a board far shallower
/// than this (`Limits::max_depth`), so the bound only keeps a hostile file
/// from looping through a cycle of Miro parents.
pub(super) const MAX_DEPTH: usize = 256;

/// The board of the export `data`, Figma or Miro, told apart by its keys.
///
/// # Errors
///
/// [`FileRefusal::Malformed`] when the bytes are no JSON, and
/// [`FileRefusal::OtherDocument`] for JSON that is neither export.
pub(in crate::engine) fn read(data: &Payload<FileBytes>) -> Result<BoardTree, FileRefusal> {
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
pub(super) struct Build {
    pub(super) nodes: IdxVec<BoardNode, BoardItem>,
    pub(super) losses: Vec<BoardLoss>,
    pub(super) depth: BoardDepth,
}

impl Build {
    pub(super) fn new() -> Self {
        let mut nodes = IdxVec::new();
        nodes.push(BoardItem::new(BoardKind::Root, rect(None)));
        Self {
            nodes,
            losses: Vec::new(),
            depth: BoardDepth::Within,
        }
    }

    /// Append `item` under `parent`, and return its position.
    pub(super) fn push(&mut self, parent: Pos<BoardNode>, item: BoardItem) -> Pos<BoardNode> {
        let at = self.nodes.push(item);
        if let Some(parent) = self.nodes.get_mut(parent) {
            parent.children.push(at);
        }
        at
    }

    pub(super) fn finish(self, links: Vec<BoardLink>, format: BoardFormat) -> BoardTree {
        BoardTree::new(self.nodes, links, self.losses, format, self.depth)
    }
}

/// The tests of the board readers.
#[cfg(test)]
#[path = "read_tests.rs"]
mod tests;
