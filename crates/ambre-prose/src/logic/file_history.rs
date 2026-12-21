//! The history of the file a reader opened a document from (`AUTHOR-045`).
//!
//! A document opened from a `.ambre` file holds the operations of peers no
//! signer vouches for: the file came from outside the relay. Their comments,
//! replies and suggestions then bind to no one (`AUTHOR-043`). The reader who
//! opened the file keeps its history in the `meta` register, under its own
//! session. That reader then reads each such entry under the name it stores,
//! marked as not verified. Every other reader, and this one once a peer of
//! the file writes again, reads it as before.

use loro::{Container, LoroMap, ValueOrContainer};

use crate::logic::document::{self, MetaKey};
use crate::logic::outcome::ProseOutcome;

use super::ProseState;

impl ProseState {
    /// Keep the history the document holds as the history of the file this
    /// reader opened it from (`AUTHOR-045`). Each PeerID of another session
    /// goes in with the count of its operations. A document still empty
    /// keeps nothing: its content has not landed, so the ask is dropped and
    /// the entries stay hidden.
    pub(super) fn keep_file_history(&mut self) -> ProseOutcome {
        let held = self.doc.oplog_vv();
        let peers: Vec<(u64, i32)> = held
            .iter()
            .filter(|(peer, _)| **peer != self.peer.get())
            .map(|(peer, end)| (*peer, *end))
            .collect();
        if peers.is_empty() {
            return ProseOutcome::nothing();
        }
        let meta = document::meta(&self.doc);
        let history = match meta.insert_container(MetaKey::FileHistory, LoroMap::new()) {
            Ok(history) => history,
            Err(e) => return Self::err_write(e),
        };
        for (peer, end) in peers {
            let key = ambre_core::PeerKey::of(ambre_core::PeerId::new(peer));
            if let Err(e) = history.insert(key.as_str(), i64::from(end)) {
                return Self::err_write(e);
            }
        }
        self.doc
            .set_next_commit_origin(ambre_core::crdt::CommitOrigin::Stamp.as_str());
        self.commit_with(Vec::new())
    }

    /// The history of the file this reader opened the document from, or
    /// `None` when it opened none. A register another session wrote into
    /// counts for no one (`AUTHOR-045`).
    pub(super) fn file_history(&self) -> Option<loro::VersionVector> {
        let Some(ValueOrContainer::Container(Container::Map(history))) =
            document::meta(&self.doc).get(MetaKey::FileHistory)
        else {
            return None;
        };
        let plain = ambre_crdt::authored::Binder::new(
            &self.doc,
            self.my_user_id,
            &self.signers,
            &self.container_writers,
        );
        if !plain.written_by_reader(&Container::Map(history.clone())) {
            return None;
        }
        let mut kept = loro::VersionVector::new();
        for peer in self.doc.oplog_vv().keys() {
            let key = ambre_core::PeerKey::of(ambre_core::PeerId::new(*peer));
            if let Some(ValueOrContainer::Value(loro::LoroValue::I64(end))) =
                history.get(key.as_str())
                && let Ok(end) = i32::try_from(end)
            {
                kept.insert(*peer, end);
            }
        }
        Some(kept)
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "file_history_tests.rs"]
mod tests;
