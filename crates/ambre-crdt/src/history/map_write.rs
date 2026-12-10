//! One key a commit wrote, and its replay.

use super::*;

/// One key a commit wrote, with its value on each side of the commit.
#[derive(Debug, Clone)]
pub(super) struct MapWrite {
    pub(super) map: ContainerID,
    pub(super) key: InternalString,
    /// The value before the commit, `None` for an absent key.
    pub(super) before: Option<Held>,
    /// The value after the commit, `None` for an absent key.
    pub(super) after: Option<Held>,
}

/// The live map `id` names, `None` for any other container or for a map a
/// peer deleted.
fn live_map(doc: &LoroDoc, id: &ContainerID) -> Option<LoroMap> {
    match doc.get_container(id.clone()) {
        Some(Container::Map(map)) if !map.is_deleted() => Some(map),
        _ => None,
    }
}

impl MapWrite {
    /// Replay the write into `doc`. A key a later write changed keeps that
    /// write: the step reverts this peer's work and never a peer's
    /// (`UNDO-007`). A map a peer deleted, or replaced, takes nothing: an undo
    /// never raises a container a peer removed.
    ///
    /// `roots` holds the handle of each root map the step already reached.
    /// A root map is never deleted or renamed. So one lookup serves each of
    /// its keys, and a block of lines writes a thousand keys into one map.
    pub(super) fn write(
        &mut self,
        doc: &LoroDoc,
        undo: Direction,
        renames: &mut Renames,
        roots: &mut HashMap<ContainerID, Option<LoroMap>>,
    ) {
        let id = renames.resolve(&self.map);
        let nested;
        let map = if matches!(id, ContainerID::Root { .. }) {
            match roots.entry(id).or_insert_with_key(|id| live_map(doc, id)) {
                Some(map) => &*map,
                None => return,
            }
        } else {
            match live_map(doc, &id) {
                Some(map) => {
                    nested = map;
                    &nested
                }
                None => return,
            }
        };
        let Self {
            key, before, after, ..
        } = self;
        let (from, to) = match undo {
            Direction::Back => (after, before),
            Direction::Forward => (before, after),
        };
        let now = map.get(key).map(|value| match value {
            loro::ValueOrContainer::Value(value) => value,
            loro::ValueOrContainer::Container(container) => LoroValue::Container(container.id()),
        });
        let same = match from {
            None => now.is_none(),
            Some(held) => held.is(now.as_ref(), renames),
        };
        if !same {
            return;
        }
        // A container that leaves is captured as it stands, so the replay
        // that brings it back brings what it held.
        if let Some(Held::Container(shot)) = from {
            shot.body = Shot::from_doc(doc, &renames.resolve(&shot.id)).body;
        }
        match to {
            None => {
                let _ = map.delete(key);
            }
            Some(held) => attach(&Parent::Map(map, key.as_str()), held, renames),
        }
    }
}
