//! The flags the note of an import and the carried step read.

ambre_core::define_flag! {
    /// Whether the imports since the last take wrote only where the carried
    /// path can follow.
    pub(in crate::logic) enum Reach {
        /// Every change landed in a container the note places.
        Placed,
        /// A change landed where the note cannot follow it. That is the sheet
        /// list, the tab order, a defined name or the schema register. A
        /// container no family names, or a nested one, counts too.
        Whole,
    }
}

ambre_core::define_flag! {
    /// Whether a remote batch inserted, deleted or moved a line of a sheet.
    pub(in crate::logic) enum Lines {
        /// Each line kept its place.
        Kept,
        /// A line moved, and took along the ranges and columns that name it.
        Moved,
    }
}

ambre_core::define_flag! {
    /// Whether the subscription notes a local commit as it notes an import.
    pub(in crate::logic) enum LocalNote {
        /// A local commit keeps the caches on its own path.
        Ignored,
        /// An undo or a redo runs: its commit is noted, so the tail carries
        /// the engine by what it wrote, as after a remote batch.
        Noted,
    }
}

/// The path a remote batch takes, for the test that holds the carried engine
/// against a full rebuild (`TRAME-282`).
#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::logic) enum RemotePath {
    /// The engine carried by what the batch wrote.
    Carry,
    /// The reference model: a full reseed after every batch.
    Reseed,
}

ambre_core::define_flag! {
    /// When the carried step compiles again the formulas that read positions.
    pub(in crate::logic) enum Readers {
        /// When the batch moved a line of the sheet on screen.
        OnMove,
        /// Always: an undo or a redo. A local write that adds a line leaves
        /// a formula reading a position the line now holds, which a reseed
        /// would bind to the line. The history step binds it too, so the
        /// engine equals a reseed after it (`TRAME-285`).
        Always,
    }
}
