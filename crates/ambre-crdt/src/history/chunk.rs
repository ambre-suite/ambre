//! What one commit wrote, read against the mirror, and whether a step can
//! replay it.

use super::*;

ambre_core::define_flag! {
    /// Whether a commit wrote only what a step can replay.
    pub(super) enum Replayable {
        /// Every write is one a step replays.
        Whole,
        /// A write the history cannot replay. It deleted a tree node, put a
        /// container in a list an earlier commit created, or created a node
        /// with no marker to hide it. Or it changed a container of a kind the
        /// history does not replay.
        Lost,
    }
}

ambre_core::define_flag! {
    /// Whether a list insert puts a new element in or moves one.
    pub(super) enum Motion {
        /// A new element.
        Fresh,
        /// An element the same diff takes out elsewhere.
        Move,
    }
}

/// What one commit wrote, read against the mirror.
#[derive(Debug, Default, Clone)]
pub(super) struct Chunk {
    pub(super) maps: Vec<MapWrite>,
    pub(super) lists: Vec<ListWrite>,
    pub(super) texts: Vec<TextWrite>,
    pub(super) trees: Vec<TreeWrite>,
    /// The containers the commit created, while the commit is read. A write
    /// into one rides its creation by value, so no step keeps it.
    pub(super) born: HashSet<ContainerID>,
}

impl Chunk {
    /// Drop each write into a container the commit created, then the set of
    /// those containers. The creation carries what they hold: an undo takes
    /// it out whole, or hides it. A Prose import so keeps one tree write per commit. It
    /// kept a map write and a text write per paragraph before
    /// (`Prose document, held after an import` row of `ambre-spec-budgets.md`).
    /// The pass runs once the whole commit is read: the order of the
    /// container changes in an event is no part of the rule.
    pub(super) fn settle(&mut self) {
        let born = std::mem::take(&mut self.born);
        self.maps.retain(|write| !born.contains(&write.map));
        self.lists.retain(|write| !born.contains(&write.list));
        self.texts.retain(|write| !born.contains(&write.text));
        self.maps.shrink_to_fit();
        self.lists.shrink_to_fit();
        self.texts.shrink_to_fit();
        for tree in &mut self.trees {
            tree.shrink_to_fit();
        }
        self.trees.shrink_to_fit();
    }

    /// Whether the commit wrote nothing a step replays.
    pub(super) fn is_empty(&self) -> bool {
        self.maps.is_empty()
            && self.lists.is_empty()
            && self.texts.is_empty()
            && self.trees.is_empty()
    }
}
