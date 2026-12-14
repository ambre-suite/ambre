//! The marker an undo of a tree node's creation writes into the node's map.

use super::*;

/// The marker an undo of a tree node's creation writes into the node's map,
/// so the node hides and keeps its identity. A redo takes the marker off.
/// The application names the key and computes the value when the undo runs.
#[derive(Clone)]
pub struct Hide {
    /// The key of the node map the marker sits under.
    pub key: InternalString,
    /// The value the marker takes, read from the document when the undo runs.
    pub value: fn(&LoroDoc) -> LoroValue,
    /// The container that holds the node's content outside its map, when the
    /// application keeps one. The commit that creates the node creates that
    /// content too. An undo hides it with the node, and the step keeps no
    /// write of that commit into it.
    pub body: fn(TreeID) -> Option<ContainerID>,
}

impl std::fmt::Debug for Hide {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Hide")
            .field("key", &self.key)
            .finish_non_exhaustive()
    }
}
