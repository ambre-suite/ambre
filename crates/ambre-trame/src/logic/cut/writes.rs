//! The writes of a move or of a rename, read whole from before it and then
//! applied.

use loro::{LoroMap, LoroValue};

/// When a write of a move goes, against the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::logic) enum Step {
    /// A value over the one its key holds.
    Put,
    /// A key that goes.
    Clear,
    /// A value of the block. It takes a free key only: a data rule wider than
    /// the block stays on a key both open on, since it rules more cells.
    Land,
}

/// The writes of one move. Each one goes to its map, under its key.
#[derive(Default)]
pub(in crate::logic) struct Writes(Vec<(Step, LoroMap, String, LoroValue)>);

impl Writes {
    #[inline(never)]
    pub(in crate::logic) fn add(&mut self, step: Step, map: &LoroMap, key: &str, value: LoroValue) {
        self.0.push((step, map.clone(), key.to_owned(), value));
    }

    /// Take the writes of `other` too.
    pub(super) fn append(&mut self, mut other: Self) {
        self.0.append(&mut other.0);
    }

    /// Write them all, uncommitted, in the order of [`Step`].
    pub(in crate::logic) fn apply(&self) {
        for step in [Step::Put, Step::Clear, Step::Land] {
            for (_, map, key, value) in self.0.iter().filter(|write| write.0 == step) {
                let _ = match step {
                    Step::Clear => map.delete(key),
                    Step::Land if map.get(key).is_some() => Ok(()),
                    Step::Put | Step::Land => map.insert(key, value.clone()),
                };
            }
        }
    }
}
