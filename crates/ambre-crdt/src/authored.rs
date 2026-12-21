//! The user each authored field of a document binds to
//! (`ambre-spec-op-authorship.md section 3`, `AUTHOR-039`).
//!
//! An application stores the author of a comment, a reply, a suggestion or a
//! reaction in a field the writer fills. A writer can fill it with the
//! identifier of another member, and the delta check passes: the operation
//! sits under the writer's own PeerID. So no reader trusts the field alone.
//!
//! The PeerID that created a container never changes, and Loro names the
//! last writer of each key and of each character. Each of those PeerIDs
//! resolves to one user through the signer the Sync worker verified: for its
//! delta, or for its registry entry (`AUTHOR-043`). A field binds to its user only when
//! every write to it resolves to that user. Every peer holds the same
//! operations, so every peer reaches the same verdict (`AUTHOR-007`).
//!
//! The same walk answers whether a container holds an operation of another
//! peer, which an undo asks before it removes one (`UNDO-026`).

use crate::Fields;
use ambre_core::FixedBytes;
use ambre_core::PeerId;
use ambre_core::authorship::{PeerEntry, SessionNonce};
use ambre_core::crdt::CrdtName as _;
use ambre_core::crdt::FieldKey;
use ambre_core::hash::HashMap;
use ambre_core::id::{Id, User};
use loro::{
    Container, ContainerID, ContainerTrait as _, LoroDoc, LoroMap, LoroValue, ValueOrContainer,
};

/// What the Sync worker verified for one PeerID: the user its signing key
/// resolves to, and the nonce of the session that wrote it first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Signed {
    /// The member the signing key resolves to, `None` for a stranger
    /// (`AUTHOR-013`).
    user: Option<Id<User>>,
    /// The nonce of the first accepted delta under the PeerID (`AUTHOR-040`).
    nonce: FixedBytes<SessionNonce>,
}

/// The verdict on the PeerID of a delta, against the deltas accepted before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Claim {
    /// No delta accepted before named the PeerID.
    Free,
    /// The PeerID belongs to the session that sent this delta.
    Same,
    /// Another session sent the first delta under the PeerID
    /// (`AUTHOR-040`).
    Taken,
}

/// The signers of the deltas a document accepted, one per PeerID.
///
/// Each entry comes from a delta whose signature the Sync worker verified, so
/// no write to the document changes it. The registry is document content, and
/// a writer can rewrite any of its keys (audit `W430`). The first accepted
/// delta of a PeerID claims it, in the relay's order, whether or not its
/// import has run (audit `W431`).
#[derive(Debug, Default, Clone)]
pub struct Signers {
    by_peer: HashMap<PeerId, Signed>,
}

impl Signers {
    /// The verdict on a delta under `peer` from the session of `nonce`,
    /// against the deltas accepted before it. Nothing is recorded.
    #[must_use]
    pub fn claim(&self, peer: PeerId, nonce: &FixedBytes<SessionNonce>) -> Claim {
        match self.by_peer.get(&peer) {
            None => Claim::Free,
            Some(signed) if signed.nonce == *nonce => Claim::Same,
            Some(_) => Claim::Taken,
        }
    }

    /// Record an accepted delta under `peer`. The first session keeps the
    /// PeerID, so a later call for another nonce changes nothing.
    pub fn admit(&mut self, peer: PeerId, user: Option<Id<User>>, nonce: FixedBytes<SessionNonce>) {
        self.by_peer.entry(peer).or_insert(Signed { user, nonce });
    }

    /// The registry entries of `doc` no signer answers for yet, each with its
    /// PeerID. The Sync worker checks them once a document opened from a
    /// snapshot or its local copy (`AUTHOR-043`).
    ///
    /// An entry counts only when the session of its own PeerID wrote it last:
    /// no session writes the entry of another (`AUTHOR-011`). The PeerID of
    /// `doc` itself resolves to its own user, and is left out.
    #[must_use]
    pub fn unvouched(&self, doc: &LoroDoc) -> Vec<(PeerId, PeerEntry)> {
        let registry = doc.get_map(ambre_core::crdt::FoundationRoot::Peers.as_str());
        let mut entries = Vec::new();
        registry.for_each(|key, value| {
            let Some(writer) = registry.get_last_editor(key) else {
                return;
            };
            let peer = PeerId::new(writer);
            // The key names the PeerID that wrote it, in the one spelling
            // the registry uses, so no key is parsed.
            if writer == doc.peer_id()
                || ambre_core::PeerKey::of(peer).as_str() != key
                || self.by_peer.contains_key(&peer)
            {
                return;
            }
            if let ValueOrContainer::Value(LoroValue::Binary(bytes)) = value
                && let Some(entry) = PeerEntry::from_bytes(&bytes)
            {
                entries.push((peer, entry));
            }
        });
        entries
    }

    /// The user the signer of `peer` resolves to: `None` when no accepted
    /// delta named `peer`, `Some(None)` for a signer the directory does not
    /// name.
    #[must_use]
    fn user(&self, peer: PeerId) -> Option<Option<Id<User>>> {
        self.by_peer.get(&peer).map(|signed| signed.user)
    }
}

/// The resolution of each PeerID of one document to its user.
///
/// A PeerID resolves, in this order:
/// 1. to `own` when it is the PeerID of this session;
/// 2. to the signer the Sync worker verified: for the PeerID of an accepted
///    delta, or for a registry entry it vouched for (`AUTHOR-043`).
///
/// A registry entry alone resolves nobody. It is document content, and a
/// writer fills the entry of its own PeerID with any user (audit `W700`). The
/// PeerIDs a snapshot or the local copy folded resolve once the Sync worker
/// checked their entries' signatures, read from [`Signers::unvouched`].
pub struct Binder<'a> {
    doc: &'a LoroDoc,
    own: Option<Id<User>>,
    signers: &'a Signers,
    writers: &'a ContainerWriters,
    /// The history of the file this reader opened the document from, when it
    /// did (`AUTHOR-045`). `None` for every other document.
    file_history: Option<loro::VersionVector>,
}

/// What an authored map binds to (`AUTHOR-039`, `AUTHOR-045`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bound {
    /// Every write resolves to this user.
    Verified(Id<User>),
    /// Every write is of the history of the file this reader opened, by
    /// PeerIDs nothing resolves. The map shows under the name it stores,
    /// marked as not verified, and never counts as anyone's.
    Unverified,
    /// Nothing binds the map: it shows under no one.
    Nobody,
}

/// The PeerIDs that wrote inside each container of one document, a
/// deletion included (audit `W703`).
///
/// A deletion leaves no character to name its writer, so the index reads the
/// operation log. It reads only the part it has not read yet: each read
/// costs the operations written since the last one. A log that is no longer
/// a continuation of the one read, as after a document is replaced, is read
/// again whole.
#[derive(Debug, Default)]
pub struct ContainerWriters {
    index: std::cell::RefCell<TouchIndex>,
}

#[derive(Debug, Default)]
struct TouchIndex {
    /// The operations read so far.
    read: loro::VersionVector,
    /// The PeerIDs that wrote inside each container, without repeats.
    by_container: HashMap<ContainerID, Vec<PeerId>>,
}

impl ContainerWriters {
    /// The PeerIDs that wrote inside `id` in `doc`, its own operations only.
    #[must_use]
    pub fn writers(&self, doc: &LoroDoc, id: &ContainerID) -> Vec<PeerId> {
        let mut index = self.index.borrow_mut();
        let now = doc.oplog_vv();
        if !matches!(
            index.read.partial_cmp(&now),
            Some(std::cmp::Ordering::Less | std::cmp::Ordering::Equal)
        ) {
            *index = TouchIndex::default();
        }
        for (peer, end) in now.iter() {
            let start = index.read.get(peer).copied().unwrap_or(0);
            if *end <= start {
                continue;
            }
            // The export reads the log as it stands. A call that commits
            // first, as `get_changed_containers_in` does, would close the
            // transaction of the command that reads the binder, and split
            // its undo step.
            let changes = doc.export_json_in_id_span(loro::IdSpan::new(*peer, start, *end));
            for op in changes.iter().flat_map(|change| change.ops.iter()) {
                let writers = index.by_container.entry(op.container.clone()).or_default();
                if !writers.iter().any(|w| w.get() == *peer) {
                    writers.push(PeerId::new(*peer));
                }
            }
        }
        index.read = now;
        index.by_container.get(id).cloned().unwrap_or_default()
    }
}

impl<'a> Binder<'a> {
    /// The binder of `doc`, where this session writes as `own`.
    #[must_use]
    pub fn new(
        doc: &'a LoroDoc,
        own: Option<Id<User>>,
        signers: &'a Signers,
        writers: &'a ContainerWriters,
    ) -> Self {
        Self {
            doc,
            own,
            signers,
            writers,
            file_history: None,
        }
    }

    /// This binder, for a reader who opened the document from a file whose
    /// history is `history` (`AUTHOR-045`).
    #[must_use]
    pub fn with_file_history(mut self, history: Option<loro::VersionVector>) -> Self {
        self.file_history = history;
        self
    }

    /// Whether `peer` wrote only inside the history of the file this reader
    /// opened, and resolves to nobody (`AUTHOR-045`). A PeerID with an
    /// operation past that history fails: a peer that reuses it after the
    /// file is a writer like any other.
    fn of_file(&self, peer: PeerId) -> bool {
        let Some(history) = &self.file_history else {
            return false;
        };
        let held = history.get(&peer.get()).copied().unwrap_or(0);
        let now = self.doc.oplog_vv().get(&peer.get()).copied().unwrap_or(0);
        held > 0 && now <= held && self.user_of(peer).is_none()
    }

    /// What `map` binds to: [`Binder::author`], or, for a map of the history
    /// of the file this reader opened, [`Bound::Unverified`]
    /// (`AUTHOR-045`).
    #[must_use]
    pub fn bound<K: FieldKey>(&self, map: &Fields<K>, keys: &[K]) -> Bound {
        if let Some(user) = self.author(map, keys) {
            return Bound::Verified(user);
        }
        let from_file = match map.map().id() {
            ContainerID::Normal { peer, .. } => self.of_file(PeerId::new(peer)),
            ContainerID::Root { .. } => false,
        };
        let file_peer = |peer: PeerId| self.of_file(peer);
        let all = from_file
            && keys.iter().all(|key| {
                key_written_by(map.map(), key.as_str(), &file_peer)
                    && match map.map().get(key.as_str()) {
                        Some(ValueOrContainer::Container(container)) => {
                            self.untouched(&container, &file_peer)
                        }
                        _ => true,
                    }
            });
        if all {
            Bound::Unverified
        } else {
            Bound::Nobody
        }
    }

    /// Whether every write to `container`, and inside it, resolves to the
    /// reader of this binder: a register this session alone wrote.
    #[must_use]
    pub fn written_by_reader(&self, container: &Container) -> bool {
        let Some(own) = self.own else {
            return false;
        };
        let by_reader = |peer: PeerId| self.user_of(peer) == Some(own);
        let created = match container.id() {
            ContainerID::Normal { peer, .. } => by_reader(PeerId::new(peer)),
            ContainerID::Root { .. } => false,
        };
        created && written_by(container, &by_reader) && self.untouched(container, &by_reader)
    }

    /// The user `peer` resolves to, `None` when nothing resolves it
    /// (`AUTHOR-006`).
    #[must_use]
    pub fn user_of(&self, peer: PeerId) -> Option<Id<User>> {
        if peer.get() == self.doc.peer_id() {
            return self.own;
        }
        self.signers.user(peer).flatten()
    }

    /// The user the PeerID that created `id` resolves to. A root container
    /// has no creator, and resolves to nobody.
    #[must_use]
    pub fn creator(&self, id: &ContainerID) -> Option<Id<User>> {
        match id {
            ContainerID::Normal { peer, .. } => self.user_of(PeerId::new(*peer)),
            ContainerID::Root { .. } => None,
        }
    }

    /// The user an authored map binds to (`AUTHOR-039`).
    ///
    /// The map binds to the user its creating PeerID resolves to. It binds to
    /// nobody when a write to one of `keys`, or inside a container one of
    /// them holds, resolves to another user. A deletion inside such a
    /// container counts as a write (audit `W703`). A key absent from the map
    /// is skipped: its reader finds no value to show.
    #[must_use]
    pub fn author<K: FieldKey>(&self, map: &Fields<K>, keys: &[K]) -> Option<Id<User>> {
        let user = self.creator(&map.map().id())?;
        let by_user = |peer: PeerId| self.user_of(peer) == Some(user);
        keys.iter()
            .all(|key| {
                key_written_by(map.map(), key.as_str(), &by_user)
                    && match map.map().get(key.as_str()) {
                        Some(ValueOrContainer::Container(container)) => {
                            self.untouched(&container, &by_user)
                        }
                        _ => true,
                    }
            })
            .then_some(user)
    }

    /// Whether every PeerID that wrote inside `container`, or inside a
    /// container it holds, is one `accept` takes. Each deletion counts.
    fn untouched(&self, container: &Container, accept: &dyn Fn(PeerId) -> bool) -> bool {
        let inner = |value: ValueOrContainer| match value {
            ValueOrContainer::Container(child) => self.untouched(&child, accept),
            ValueOrContainer::Value(_) => true,
        };
        self.writers
            .writers(self.doc, &container.id())
            .into_iter()
            .all(accept)
            && match container {
                Container::Map(map) => map.keys().all(|key| map.get(&key).is_none_or(inner)),
                Container::List(list) => (0..list.len()).all(|at| list.get(at).is_none_or(inner)),
                Container::MovableList(list) => {
                    (0..list.len()).all(|at| list.get(at).is_none_or(inner))
                }
                _ => true,
            }
    }

    /// The user the last write to `key` of `map` resolves to, `None` for an
    /// absent key.
    #[must_use]
    pub fn writer(&self, map: &LoroMap, key: &str) -> Option<Id<User>> {
        map.get_last_editor(key)
            .and_then(|peer| self.user_of(PeerId::new(peer)))
    }
}

/// Whether every write to `key` of `map` is of a PeerID `accept` takes: the
/// key itself, and every write inside the container it holds.
fn key_written_by(map: &LoroMap, key: &str, accept: &dyn Fn(PeerId) -> bool) -> bool {
    match map.get(key) {
        None => true,
        Some(value) => {
            map.get_last_editor(key)
                .is_some_and(|peer| accept(PeerId::new(peer)))
                && value_written_by(&value, accept)
        }
    }
}

/// Whether every write inside `value` is of a PeerID `accept` takes. A plain
/// value holds no write of its own.
fn value_written_by(value: &ValueOrContainer, accept: &dyn Fn(PeerId) -> bool) -> bool {
    match value {
        ValueOrContainer::Value(_) => true,
        ValueOrContainer::Container(container) => written_by(container, accept),
    }
}

/// Whether every operation `container` holds is of a PeerID `accept` takes.
///
/// The walk reads each key, character and list item by the PeerID that
/// wrote it last. A deletion leaves no writer,
/// so it is not read. A tree, a counter or an unknown container proves
/// nothing, so it answers `false` unless it is empty. A caller that removes
/// on a `true` then removes nothing the walk could not read.
#[must_use]
pub fn written_by(container: &Container, accept: &dyn Fn(PeerId) -> bool) -> bool {
    match container {
        Container::Map(map) => map
            .keys()
            .all(|key| key_written_by(map, key.as_str(), accept)),
        Container::Text(text) => (0..text.len_unicode()).all(|at| {
            text.get_editor_at_unicode_pos(at)
                .is_some_and(|peer| accept(PeerId::new(peer)))
        }),
        Container::List(list) => (0..list.len()).all(|at| {
            list.get_id_at(at)
                .is_some_and(|id| accept(PeerId::new(id.peer)))
                && list
                    .get(at)
                    .is_none_or(|value| value_written_by(&value, accept))
        }),
        Container::MovableList(list) => (0..list.len()).all(|at| {
            list.get_creator_at(at)
                .is_some_and(|peer| accept(PeerId::new(peer)))
                && list
                    .get_last_editor_at(at)
                    .is_some_and(|peer| accept(PeerId::new(peer)))
                && list
                    .get(at)
                    .is_none_or(|value| value_written_by(&value, accept))
        }),
        Container::Tree(tree) => tree.is_empty(),
        _ => false,
    }
}

/// The unit tests of the binding.
#[cfg(test)]
#[path = "authored_tests.rs"]
mod tests;
