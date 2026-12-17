//! The helpers the host tests of the crate share: a test peer, a test link, an
//! identified channel and a remote delta.

use super::*;

/// [`authored_by`] for a payload of either form: a binary update, or the JSON
/// update a segment delta travels as (the Murmure messages spec).
#[cfg(test)]
pub(super) fn sent_by(payload: &[u8], peer: ambre_core::PeerId) -> bool {
    authored_by(&payload.to_vec().into(), peer)
        || serde_json::from_slice::<loro::json::JsonSchema>(payload).is_ok_and(|update| {
            !update.changes.is_empty() && update.changes.iter().all(|c| c.id.peer == peer.get())
        })
}

#[cfg(test)]
impl LogicState {
    /// Open a document as the client does, Sync's answer included: the
    /// `OpenDocument`, then the session identity Sync issues for it.
    pub(crate) fn open_with_identity(&mut self, document_id: Id<Document>, doc_type: DocType) {
        self.handle_logic_command(LogicCommand::OpenDocument {
            document_id,
            doc_type,
        });
        self.grant_identity(document_id);
    }

    /// The session identity Sync would issue for `document_id`, under a PeerID
    /// no other call of this test binary hands out.
    pub(crate) fn grant_identity(&mut self, document_id: Id<Document>) -> ambre_core::PeerId {
        let peer = test_peer();
        self.handle_logic_event(LogicEvent::SessionIdentity {
            document_id,
            peer,
            entry: test_entry(peer),
            nonce: FixedBytes::from_array([0; 16]),
        });
        peer
    }
}

#[cfg(test)]
impl LogicState {
    /// Name the signed-in user on this thread and in the Murmure runtime,
    /// with none of the effects of a session that begins.
    pub(crate) fn set_user(&mut self, user_id: Id<User>) {
        self.my_user_id = Some(user_id);
        self.rt_mut().set_user(user_id);
    }

    /// Hold an open channel, as the staged open does, without the relay's
    /// round trips. Each document is under its session identity, and the
    /// relay already holds it.
    pub(crate) fn hold_channel(&mut self, channel: ambre_murmure::ChannelState) {
        let documents = channel.document_ids();
        self.rt_mut()
            .channels_mut()
            .insert(channel.channel_id(), channel);
        for document_id in documents {
            self.grant_identity(document_id);
            self.rt_mut().forget_unsent(document_id);
        }
    }
}

/// A PeerID no other call of this test binary hands out.
#[cfg(test)]
pub(super) fn test_peer() -> ambre_core::PeerId {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0x1000);
    ambre_core::PeerId::new(NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
}

/// A registry entry for `peer`, as Sync would issue it; no test reads its
/// signature.
#[cfg(test)]
pub(super) fn test_entry(peer: ambre_core::PeerId) -> ambre_core::PeerEntry {
    let mut user = [0; 16];
    user[..8].copy_from_slice(&peer.get().to_le_bytes());
    ambre_core::PeerEntry {
        user: Id::<User>::from_bytes(user),
        nonce: FixedBytes::from_array([0; 16]),
        signature: FixedBytes::from_array([0; 64]),
    }
}

/// `channel` with every document under a session identity of its own, as
/// another client writing it would hold it.
#[cfg(test)]
pub(super) fn identified(mut channel: ambre_murmure::ChannelState) -> ambre_murmure::ChannelState {
    for document_id in channel.document_ids() {
        let peer = test_peer();
        channel
            .adopt_session(
                document_id,
                peer,
                ambre_core::Payload::<ambre_core::PeerEntryBytes>::new(
                    peer.get().to_le_bytes().to_vec(),
                ),
            )
            .expect("adopt");
    }
    channel
}

/// An outbound link for a test, wide enough that no test fills it. No thread
/// binds its bell, so a full one hands the value back instead of parking.
#[cfg(test)]
pub(super) fn test_link<T>() -> (WorkerSender<T>, Receiver<T>) {
    ambre_bus::conduit::to_main(
        ambre_core::Bounded::<ambre_bus::conduit::ChannelSlots>::of::<4096>(),
        &Doorbell::new(),
    )
}

/// A delta the relay delivers at `seq`, signed under the one PeerID its
/// operations carry, as Sync would hand it over. Its signer is the user
/// [`test_entry`] names for that PeerID. A Murmure engine refuses a delta
/// whose signer the directory does not name.
#[cfg(test)]
pub(super) fn remote_delta(
    seq: u64,
    payload: ambre_core::Payload<ambre_core::DeltaBytes>,
) -> ambre_bus::SignedDelta {
    let peer = loro::LoroDoc::decode_import_blob_meta(payload.as_bytes(), false)
        .ok()
        .and_then(|meta| meta.partial_end_vv.keys().next().copied())
        .unwrap_or_default();
    ambre_bus::SignedDelta {
        seq: ambre_core::Seq::<ambre_core::Relay>::new(seq),
        payload,
        nonce: FixedBytes::from_array([0; 16]),
        peer: ambre_core::PeerId::new(peer),
        user: Some(test_entry(ambre_core::PeerId::new(peer)).user),
        summary: None,
    }
}
