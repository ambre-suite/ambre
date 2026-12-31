//! The root containers a document holds, known without opening them
//! (`features/ambre-spec-prose-pagination.md section 2`, `PROSE-142`).
//!
//! Loro 1.13 reads the presence of a root only two ways. Opening the root
//! attaches it when it is absent. Building its value walks the whole tree,
//! which `PROSE-140` refuses. So the Logic thread notes each root as the
//! operations it commits and imports reach it. A read asks this set first,
//! and an absent root reads as an empty view, with the document untouched.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError};

use ambre_core::crdt::CrdtName as _;
use loro::event::DiffEvent;
use loro::{ContainerID, ContainerType, Frontiers, ID, LoroDoc, Subscription};

use crate::logic::document::Root;

type Found = Arc<Mutex<HashSet<Root>>>;

/// The roots of one document that its operations created, kept current by a
/// subscription to every commit and every import (`PROSE-142`).
///
/// The set only grows. A root a peer created stays in the history, so no later
/// change removes it.
pub struct Roots {
    found: Found,
    /// Held so the subscription lives as long as the set.
    _subscription: Subscription,
}

impl Roots {
    /// Note the roots of `document` from now on, and the roots its committed
    /// history already holds.
    ///
    /// The scan of the history commits the pending transaction, so the caller
    /// watches a document with none: at construction, before the first write.
    /// The scan reads the operations, so a shallow history hides the roots
    /// written before its start. Watch before the first import of one.
    pub(crate) fn watch(document: &LoroDoc) -> Self {
        let found: Found = Arc::default();
        let sink = Arc::clone(&found);
        // The subscription comes first, so no commit falls between the scan
        // and the first event.
        let subscription = document.subscribe_root(Arc::new(move |event: DiffEvent<'_>| {
            let mut roots = sink.lock().unwrap_or_else(PoisonError::into_inner);
            for change in &event.events {
                // The path starts at the root of the container written to.
                let root = change.path.first().map_or(change.target, |(id, _)| id);
                roots.extend(root_named(root));
            }
        }));
        // The document holds both ends, so Loro fails on a corrupt block alone.
        // The roots of that block then read as absent.
        let history = document
            .try_find_id_spans_between(&Frontiers::default(), &document.oplog_frontiers())
            .unwrap_or_default();
        // The read below commits a pending transaction. The commit runs the
        // subscriber above, which takes the lock. So the reads come first.
        let mut written_roots = Vec::new();
        for (peer, span) in history.forward.iter() {
            let Ok(len) = usize::try_from(span.end.saturating_sub(span.start)) else {
                continue;
            };
            let written = document.get_changed_containers_in(ID::new(*peer, span.start), len);
            written_roots.extend(written.iter().filter_map(root_named));
        }
        found
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend(written_roots);
        Self {
            found,
            _subscription: subscription,
        }
    }

    /// Whether an operation of the document reached `root`. A reader opens
    /// `root` only when it did, so the read attaches nothing (`PROSE-142`).
    #[must_use]
    pub(crate) fn holds(&self, root: Root) -> bool {
        self.found
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contains(&root)
    }
}

impl std::fmt::Debug for Roots {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let found = self.found.lock().unwrap_or_else(PoisonError::into_inner);
        f.debug_struct("Roots").field("found", &*found).finish()
    }
}

/// The root of the schema `id` names: the same name and the same kind. A
/// container of another kind under a schema name is not that root.
fn root_named(id: &ContainerID) -> Option<Root> {
    let ContainerID::Root {
        name,
        container_type,
    } = id
    else {
        return None;
    };
    Root::ALL
        .iter()
        .copied()
        .find(|root| root.as_str() == name.as_str() && root.kind() == *container_type)
}

impl Root {
    /// The kind of container the schema opens under this name.
    pub(crate) const fn kind(self) -> ContainerType {
        match self {
            Self::Blocks => ContainerType::Tree,
            Self::Meta | Self::Styles | Self::Annots => ContainerType::Map,
        }
    }
}

/// The unit tests of the `roots` module.
#[cfg(test)]
#[path = "roots_tests.rs"]
mod tests;
