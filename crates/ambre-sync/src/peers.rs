//! The check of the peer registry entries a document folded (`AUTHOR-043`).
//!
//! A registry entry is document content: a writer fills the entry of their
//! own PeerID with any user (audit `W700`). The Logic thread holds no signing
//! key, so it sends this worker the entries a snapshot or its local copy
//! folded. The verdict reads the directory of the open's walk alone.

use super::*;

impl SyncState {
    /// Answer the Logic thread with the entries whose signature checks under
    /// a key the directory binds to the user they name. A document closed
    /// since answers nothing, and neither does a check no entry passes.
    ///
    /// A document the relay does not hold has no directory, and its one
    /// member is the signed-in user. The key of this session answers for that
    /// user there (`AUTHOR-044`).
    pub(crate) fn check_peers(
        &mut self,
        document_id: Id<Document>,
        entries: Vec<(ambre_core::PeerId, ambre_core::PeerEntry)>,
    ) {
        let Some(doc) = self.documents.get(&document_id) else {
            return;
        };
        let own = match (doc.existence, &self.signing_key, self.user_id) {
            (crate::Existence::LocalOnly, Some(key), Some(user)) => Some((
                ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array(
                    key.verifying_key().to_bytes(),
                ),
                user,
            )),
            _ => None,
        };
        let signs = |entry: &ambre_core::PeerEntry, peer, key, user| {
            user == entry.user && ambre_crypto::peer::entry_resolves(entry, document_id, peer, key)
        };
        let vouched: Vec<_> = entries
            .into_iter()
            .filter(|(peer, entry)| {
                // A user may hold several keys: any one of them that signed
                // the entry vouches for it.
                // A past member's words stay in the document (`AUTHOR-048`).
                doc.signing_keys
                    .iter()
                    .chain(doc.writers.members())
                    .any(|(key, user)| signs(entry, *peer, key, *user))
                    || own
                        .as_ref()
                        .is_some_and(|(key, user)| signs(entry, *peer, key, *user))
            })
            .collect();
        if !vouched.is_empty() {
            self.send_to_logic(LogicEvent::PeersVouched {
                document_id,
                entries: vouched,
            });
        }
    }
}
