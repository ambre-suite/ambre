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

/// A delta the relay delivers at `seq` on a document that holds `snapshot`. It
/// waits on a write of its own signer that nobody ever sent.
#[cfg(test)]
pub(super) fn waiting_delta(seq: u64, snapshot: &[u8]) -> ambre_bus::SignedDelta {
    let doc = loro::LoroDoc::new();
    doc.import(snapshot).expect("the document");
    doc.set_peer_id(0x5CAF).expect("a PeerID");
    use ambre_core::crdt::CrdtName as _;
    let write = |value: i64| {
        doc.get_map(ambre_core::crdt::FoundationRoot::Meta.as_str())
            .insert("note", value)
            .expect("a write");
        doc.commit();
        doc.oplog_vv()
    };
    let unsent = write(1);
    write(2);
    let delta = doc
        .export(loro::ExportMode::updates(&unsent))
        .expect("an export");
    remote_delta(seq, delta.into())
}

/// The documents `events` tell the user something is missing from.
#[cfg(test)]
pub(super) fn unreadable(
    events: Vec<crate::app::UiEvent>,
) -> Vec<ambre_core::id::Id<ambre_core::id::Document>> {
    events
        .into_iter()
        .filter_map(|event| match event {
            crate::app::UiEvent::SyncWarning {
                document_id,
                code: ambre_bus::sync_warning::SyncWarningCode::DocumentUnreadable,
            } => Some(document_id),
            _ => None,
        })
        .collect()
}

/// The deltas a relay keeps for one document, under its two trims. The rules
/// are those `purge_superseded_updates` runs, held by the database tests of
/// `SRV-127` and `SRV-130`.
#[cfg(test)]
#[derive(Default)]
pub(super) struct KeptDeltas(Vec<ambre_bus::SignedDelta>);

#[cfg(test)]
impl KeptDeltas {
    /// Number `payload`, which the session `peer` signed, after every delta
    /// so far, and keep it.
    pub(super) fn push(
        &mut self,
        peer: ambre_core::PeerId,
        payload: ambre_core::Payload<ambre_core::DeltaBytes>,
    ) {
        let seq = self.0.last().map_or(1, |last| last.seq.get() + 1);
        self.0.push(ambre_bus::SignedDelta {
            peer,
            user: Some(test_entry(peer).user),
            ..remote_delta(seq, payload)
        });
    }

    /// The deltas past `covered`, as a client reads them whose directory
    /// names each signer but `unnamed`.
    pub(super) fn past(
        &self,
        covered: ambre_core::Seq<ambre_core::Relay>,
        unnamed: Option<ambre_core::PeerId>,
    ) -> Vec<ambre_bus::SignedDelta> {
        let read = |delta: &ambre_bus::SignedDelta| ambre_bus::SignedDelta {
            user: delta.user.filter(|_| Some(delta.peer) != unnamed),
            ..delta.clone()
        };
        self.0
            .iter()
            .filter(|delta| delta.seq > covered)
            .map(read)
            .collect()
    }

    /// Drop what a snapshot another member confirmed covers (`SRV-127`).
    pub(super) fn trim_confirmed(&mut self, covered: ambre_core::Seq<ambre_core::Relay>) {
        self.0.retain(|delta| delta.seq > covered);
    }

    /// Drop the deltas of `author` under the snapshot they confirmed alone
    /// (`SRV-130`).
    pub(super) fn trim_self(
        &mut self,
        covered: ambre_core::Seq<ambre_core::Relay>,
        author: ambre_core::PeerId,
    ) {
        self.0
            .retain(|delta| delta.seq > covered || delta.peer != author);
    }
}
