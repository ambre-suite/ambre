//! The remote side of the data plane: signed deltas, ephemerals, the peers of
//! a document and the snapshots that compact it.

use super::*;

impl LogicState {
    /// Apply a remote delta only when every operation it carries was written
    /// under the PeerID of its signer (`AUTHOR-012`). A refused delta changes
    /// nothing (`AUTHOR-014`). The log names the document and the signer and
    /// never a byte of the payload (`ZK-001`).
    pub(crate) fn apply_signed(&mut self, document_id: Id<Document>, delta: &SignedDelta) {
        // A channel document runs the engine's own check, which reads what
        // each operation writes (the Murmure engine spec).
        if !self.docs.contains_key(&document_id)
            && self.murmure_signed(document_id, std::slice::from_ref(delta))
        {
            return;
        }
        let own = authored_by(&delta.payload, delta.peer);
        let unclaimed = own && self.peer_unclaimed(document_id, delta, None);
        self.record_seq(document_id, delta, unclaimed.then_some(&delta.payload));
        if !own {
            tracing::warn!(
                "Logic: refused a delta on doc {document_id}: an operation is not its signer's \
                 (user {:?})",
                delta.user
            );
            return;
        }
        if !unclaimed {
            tracing::warn!(
                "Logic: refused a delta on doc {document_id}: another session holds its PeerID \
                 (user {:?})",
                delta.user
            );
            return;
        }
        // A space checks each operation with its signer, now or once it
        // opens (`AUTHOR-037`).
        if !self.docs.contains_key(&document_id)
            && self.murmure_space_signed(document_id, std::slice::from_ref(delta))
        {
            return;
        }
        self.admit_signer(document_id, delta);
        self.apply_remote(
            document_id,
            delta.seq,
            LoroPayloadRef::Delta(&delta.payload),
        );
        self.track_waiting(document_id, &[(delta.seq, &delta.payload)]);
    }

    /// Whether no other session holds the PeerID of `delta` in the document
    /// (`AUTHOR-032`). `in_batch` is the nonce an earlier delta of the same
    /// replay registered under that PeerID, which the document does not hold
    /// yet. A document this thread does not hold is the Murmure engine's: an
    /// open space reads its own registry (`AUTHOR-033`).
    ///
    /// A document this thread holds reads the signers of the deltas it
    /// accepted first, queued in a replay or not (`AUTHOR-040`). A rewrite
    /// of the registry key lifts none of them (audit `W430`). The registry
    /// answers for a PeerID no accepted delta named, such as one a snapshot
    /// folded.
    fn peer_unclaimed(
        &mut self,
        document_id: Id<Document>,
        delta: &SignedDelta,
        in_batch: Option<&FixedBytes<SessionNonce>>,
    ) -> bool {
        if let Some(doc) = self.docs.get(&document_id) {
            return match doc.state.signers().claim(delta.peer, &delta.nonce) {
                Claim::Same => true,
                Claim::Taken => false,
                Claim::Free => crate::peer_unclaimed(doc.state.crdt(), delta.peer, &delta.nonce),
            };
        }
        if let Some(nonce) = in_batch {
            return *nonce == delta.nonce;
        }
        self.murmure_peer_unclaimed(document_id, delta.peer, &delta.nonce)
    }

    /// Record the signer of an accepted delta on the document this thread
    /// holds, before its import runs (`AUTHOR-040`).
    fn admit_signer(&mut self, document_id: Id<Document>, delta: &SignedDelta) {
        if let Some(doc) = self.docs.get_mut(&document_id) {
            doc.state.admit_signer(delta);
        }
    }

    /// Note what the deltas just applied wait on, and drop what the document
    /// now holds. A document left waiting for good is reported (`AUTHOR-025`).
    pub(crate) fn track_waiting(
        &mut self,
        document_id: Id<Document>,
        applied: &[(Seq<Relay>, &ambre_core::Payload<ambre_core::DeltaBytes>)],
    ) {
        let Some(doc) = self.docs.get_mut(&document_id) else {
            return;
        };
        let crdt = doc.state.crdt();
        for (seq, payload) in applied {
            doc.waiting.note(*seq, payload, crdt);
        }
        doc.waiting.settle(crdt);
        doc.ledger.pend(doc.waiting.first());
        self.report_stalled(document_id);
    }

    /// Tell the user, once, that a delta waits on an operation no delta
    /// carries (`AUTHOR-025`). Only after the replay: before it, the
    /// operation may still be on its way.
    pub(crate) fn report_stalled(&mut self, document_id: Id<Document>) {
        let Some(doc) = self.docs.get_mut(&document_id) else {
            return;
        };
        if doc.ready == Readiness::Opening || !doc.waiting.stalled(doc.ledger.settled_end()) {
            return;
        }
        tracing::warn!(
            "Logic: doc {document_id} holds a delta waiting on an operation no delta carries"
        );
        self.send_to_ui(UiEvent::SyncWarning {
            document_id,
            code: SyncWarningCode::DocumentUnreadable,
        });
    }

    /// Note the relay's number of a delta, and what it carries when it was
    /// accepted. A snapshot check reads which deltas a horizon covers from
    /// it (`AUTHOR-016`). A space refuses a delta whose signer the directory
    /// does not name, so that delta is noted as missing (`AUTHOR-047`). The
    /// other documents this thread holds accept it.
    fn record_seq(
        &mut self,
        document_id: Id<Document>,
        delta: &SignedDelta,
        payload: Option<&ambre_core::Payload<ambre_core::DeltaBytes>>,
    ) {
        if let Some(doc) = self.docs.get_mut(&document_id) {
            doc.ledger.record(delta.seq, payload);
            if let Some(payload) = payload {
                doc.relay_saw(LoroPayloadRef::Delta(payload));
            }
        } else if delta.user.is_none() {
            self.murmure_withheld(document_id, delta);
        } else {
            self.murmure_seq(document_id, delta.seq, payload);
        }
    }

    /// The batch form of [`apply_signed`](Self::apply_signed): each delta is
    /// checked on its own, and only the refused ones are left out.
    pub(crate) fn apply_signed_batch(
        &mut self,
        document_id: Id<Document>,
        deltas: Vec<SignedDelta>,
    ) {
        if !self.docs.contains_key(&document_id) && self.murmure_signed(document_id, &deltas) {
            return;
        }
        let last = deltas.iter().map(|delta| delta.seq).max();
        // The nonce of the first session each PeerID of the batch accepted: a
        // later delta of the batch reads it before the registry holds it.
        let mut batch_nonces: HashMap<ambre_core::PeerId, FixedBytes<SessionNonce>> =
            HashMap::new();
        let accepted: Vec<SignedDelta> = deltas
            .into_iter()
            .filter_map(|delta| {
                let own = authored_by(&delta.payload, delta.peer);
                let unclaimed =
                    own && self.peer_unclaimed(document_id, &delta, batch_nonces.get(&delta.peer));
                self.record_seq(document_id, &delta, unclaimed.then_some(&delta.payload));
                if unclaimed {
                    batch_nonces
                        .entry(delta.peer)
                        .or_insert_with(|| delta.nonce);
                    // The claim holds from acceptance, so a live delta read
                    // before the replay lands meets it (audit `W431`).
                    self.admit_signer(document_id, &delta);
                    Some(delta)
                } else {
                    tracing::warn!(
                        "Logic: refused a replayed delta on doc {document_id}: an operation is \
                         not its signer's, or another session holds its PeerID (user {:?})",
                        delta.user
                    );
                    None
                }
            })
            .collect();
        // A batch is a page of the replay, and the relay names there every
        // delta it holds up to its last one.
        if let (Some(doc), Some(last)) = (self.docs.get_mut(&document_id), last) {
            doc.ledger.answer(last);
        }
        if accepted.is_empty() {
            return;
        }
        // A replay queues on an open document only. A space document takes
        // the whole batch now. A channel's never reaches here.
        if !self.docs.contains_key(&document_id) {
            // A space checks each operation with its signer, now or once it
            // opens (`AUTHOR-037`).
            if self.murmure_space_signed(document_id, &accepted) {
                return;
            }
            let borrowed: Vec<LoroPayloadRef<'_>> = accepted
                .iter()
                .map(|delta| LoroPayloadRef::Delta(&delta.payload))
                .collect();
            if !self.murmure_replay(document_id, &borrowed) {
                tracing::warn!(
                    "Logic: replay for unopened doc {document_id} ({} delta(s)), dropping",
                    accepted.len()
                );
            }
            return;
        }
        // One slice now, the rest one a pass (`SYNC-131`).
        self.replay(
            document_id,
            accepted
                .into_iter()
                .map(|delta| (delta.seq, delta.payload))
                .collect(),
        );
    }

    /// Apply a remote CRDT delta, or a snapshot whose contents are trusted,
    /// to a document and forward viewport events. `seq` is where the relay
    /// placed it: the update's number, or the last one the snapshot folds in.
    /// Only a channel reads it.
    pub(crate) fn apply_remote(
        &mut self,
        document_id: Id<Document>,
        seq: Seq<Relay>,
        payload: LoroPayloadRef<'_>,
    ) {
        self.settle_import(document_id);
        // A document no entry of `docs` names may belong to an open channel.
        if !self.docs.contains_key(&document_id) && self.murmure_remote(document_id, seq, payload) {
            return;
        }
        let Some(doc) = self.docs.get_mut(&document_id).map(|d| &mut d.state) else {
            tracing::warn!(
                "Logic: apply_remote for unopened doc {document_id} ({} bytes), dropping",
                payload.as_bytes().len()
            );
            return;
        };
        let (events, persist): (Vec<AppEvent>, bool) = match doc {
            DocState::Trame(state) => {
                let events = match payload {
                    LoroPayloadRef::Delta(delta) => state.apply_remote(delta),
                    LoroPayloadRef::Snapshot(snapshot) => state.apply_remote_snapshot(snapshot),
                };
                // Persist the merged state locally whenever the remote delta
                // actually changed the document (it emitted display events). A
                // refresh then restores it even for a client that only ever
                // receives, never edits. Otherwise such a client has no local
                // snapshot and depends entirely on a fresh server replay.
                let persist = !events.is_empty();
                (events.into_iter().map(AppEvent::Trame).collect(), persist)
            }
            DocState::Toile(state) => {
                let events = match payload {
                    LoroPayloadRef::Delta(delta) => state.apply_remote(delta),
                    LoroPayloadRef::Snapshot(snapshot) => state.apply_remote_snapshot(snapshot),
                };
                let persist = !events.is_empty();
                (events.into_iter().map(AppEvent::Toile).collect(), persist)
            }
            DocState::Prose(state) => {
                let events = match payload {
                    LoroPayloadRef::Delta(delta) => state.apply_remote(delta),
                    LoroPayloadRef::Snapshot(snapshot) => state.apply_remote_snapshot(snapshot),
                };
                let persist = !events.is_empty();
                (events.into_iter().map(AppEvent::Prose).collect(), persist)
            }
        };
        for event in events {
            self.tell_view(document_id, UiEvent::Viewport { document_id, event });
        }
        if persist {
            // A delta joins the local log. A snapshot holds the whole document,
            // so the store takes one of its own.
            match payload {
                LoroPayloadRef::Delta(delta) => self.owe_delta(document_id, delta.clone()),
                LoroPayloadRef::Snapshot(_) => self.owe_snapshot(document_id),
            }
            self.owe_layout(document_id);
        }
        self.send_kept_text(document_id);
    }

    /// Send the letters an import put back in a joined paragraph of a Prose
    /// document (`4-Prose/features/ambre-spec-prose-text-editing.md` section
    /// 3). They are operations of this session, so `SYNC-101` holds: no
    /// operation of a peer leaves again.
    fn send_kept_text(&mut self, document_id: Id<Document>) {
        let Some(doc) = self.docs.get_mut(&document_id) else {
            return;
        };
        if !doc.role.can_write_document() {
            return;
        }
        let DocState::Prose(state) = &mut doc.state else {
            return;
        };
        let outcome = state.take_kept_text();
        let display = outcome.display.into_iter().map(AppEvent::Prose).collect();
        self.dispatch_outcome(document_id, display, outcome.update, None, Vec::new());
    }

    /// Apply a batch of remote deltas (one slice of a history replay) as one
    /// merge+reseed, so the UI repaints once instead of once per delta. Mirrors
    /// [`apply_remote`] for the local-persist and viewport-forward tail.
    ///
    /// It settles a board's import, never the replay it is a slice of. A
    /// channel or space document never queues a replay, so it never comes here.
    pub(crate) fn merge_batch(
        &mut self,
        document_id: Id<Document>,
        payloads: &[ambre_core::Payload<ambre_core::DeltaBytes>],
    ) {
        self.settle_board_import(document_id);
        let Some(doc) = self.docs.get_mut(&document_id).map(|d| &mut d.state) else {
            tracing::warn!(
                "Logic: merge_batch for unopened doc {document_id} ({} delta(s)), dropping",
                payloads.len()
            );
            return;
        };
        let (events, persist): (Vec<AppEvent>, bool) = match doc {
            DocState::Trame(state) => {
                let events = state.apply_remote_batch(payloads);
                let persist = !events.is_empty();
                (events.into_iter().map(AppEvent::Trame).collect(), persist)
            }
            DocState::Toile(state) => {
                let events = state.apply_remote_batch(payloads);
                let persist = !events.is_empty();
                (events.into_iter().map(AppEvent::Toile).collect(), persist)
            }
            DocState::Prose(state) => {
                let events = state.apply_remote_batch(payloads);
                let persist = !events.is_empty();
                (events.into_iter().map(AppEvent::Prose).collect(), persist)
            }
        };
        for event in events {
            self.tell_view(document_id, UiEvent::Viewport { document_id, event });
        }
        if persist {
            self.owe_snapshot(document_id);
            self.owe_layout(document_id);
        }
        self.send_kept_text(document_id);
    }

    /// Apply a remote ephemeral payload to a document and forward presence events.
    /// `from_user_id` is the sender's canonical `Id<User>`, resolved from the
    /// authenticated `pub_key` in `ambre-sync` so presence cannot be spoofed.
    /// A sample of the local user reaches no application's presence, on any
    /// device (`PRESENCE-018`): this is the one filter of the suite.
    pub(crate) fn apply_ephemeral(
        &mut self,
        document_id: Id<Document>,
        from_user_id: Id<User>,
        payload: &ambre_core::Payload<ambre_core::EphemeralBytes>,
    ) {
        let Some(doc) = self.docs.get_mut(&document_id).map(|d| &mut d.state) else {
            return;
        };
        // The local user's own sample: the relay's echo, or another device of
        // theirs. No application paints it (`PRESENCE-018`). Its session
        // still runs, so a sweep keeps what that session can undo.
        let own = self.my_user_id == Some(from_user_id);
        let events: Vec<AppEvent> = match doc {
            DocState::Trame(state) if own => {
                state.note_live(from_user_id);
                Vec::new()
            }
            DocState::Prose(state) if own => {
                state.note_live(from_user_id);
                Vec::new()
            }
            DocState::Toile(_) if own => Vec::new(),
            // Trame draws no collaborator yet, and keeps who has a session
            // open for its sweep.
            DocState::Trame(state) => {
                state.note_live(from_user_id);
                state
                    .apply_ephemeral(payload)
                    .into_iter()
                    .map(AppEvent::Trame)
                    .collect()
            }
            DocState::Toile(state) => state
                .apply_ephemeral(from_user_id, payload)
                .into_iter()
                .map(AppEvent::Toile)
                .collect(),
            DocState::Prose(state) => state
                .apply_ephemeral(from_user_id, payload)
                .into_iter()
                .map(AppEvent::Prose)
                .collect(),
        };
        for event in events {
            self.tell_view(document_id, UiEvent::Presence { document_id, event });
        }
        // A Prose or a Trame session answers each newcomer once, so a silent
        // one is known to it (`ambre-spec-prose-schema.md` section 2).
        let greeting = match self.docs.get_mut(&document_id).map(|d| &mut d.state) {
            Some(DocState::Prose(state)) => state.take_greeting(),
            Some(DocState::Trame(state)) => state.take_greeting(),
            _ => None,
        };
        if let Some(payload) = greeting {
            self.send_to_sync(SyncCommand::SendEphemeral {
                document_id,
                payload,
            });
        }
        self.tell_peers(document_id);
    }

    /// Hand the view the collaborators of a document when the set changed
    /// (`CHROME-264`). Ephemeral throughout: the set comes from presence and
    /// touches neither the CRDT nor the history.
    pub(crate) fn tell_peers(&mut self, document_id: Id<Document>) {
        let Some(doc) = self.docs.get_mut(&document_id) else {
            return;
        };
        let peers = doc.state.live_peers();
        if peers == doc.peers_told {
            return;
        }
        doc.peers_told.clone_from(&peers);
        self.send_to_ui(UiEvent::Peers { document_id, peers });
    }

    /// Tell the other Prose or Trame sessions on a document that this one is
    /// open, once it is ready (`ambre-spec-prose-schema.md` section 2).
    pub(crate) fn announce(&mut self, document_id: Id<Document>) {
        let frame = match self.docs.get_mut(&document_id).map(|d| &mut d.state) {
            Some(DocState::Prose(state)) => state.announce(),
            Some(DocState::Trame(state)) => Some(state.announce()),
            _ => None,
        };
        if let Some(payload) = frame {
            self.send_to_sync(SyncCommand::SendEphemeral {
                document_id,
                payload,
            });
        }
    }

    /// A peer stopped watching a document (`PRESENCE-014`): drop them from the
    /// document's live set and hand the view the set that remains. Ephemeral
    /// throughout -- nothing here touches the CRDT or the history.
    pub(crate) fn peer_left(&mut self, document_id: Id<Document>, user_id: Id<User>) {
        let Some(doc) = self.docs.get_mut(&document_id).map(|d| &mut d.state) else {
            return;
        };
        let events: Vec<AppEvent> = match doc {
            // Trame draws no peer yet, and forgets the user for its sweep.
            DocState::Trame(state) => {
                state.drop_live(user_id);
                Vec::new()
            }
            DocState::Toile(state) => state
                .peer_left(user_id)
                .into_iter()
                .map(AppEvent::Toile)
                .collect(),
            DocState::Prose(state) => state
                .drop_presence(user_id)
                .into_iter()
                .map(AppEvent::Prose)
                .collect(),
        };
        for event in events {
            self.tell_view(document_id, UiEvent::Presence { document_id, event });
        }
        self.tell_peers(document_id);
    }

    /// The snapshot for compaction, and the last delta it folds in. No number
    /// is missing up to that delta, and no delta up to it still waits
    /// (`SRV-083`, `AUTHOR-052`).
    pub(crate) fn export_covered_snapshot(
        &self,
        document_id: Id<Document>,
    ) -> Option<(ambre_core::Payload<ambre_core::SnapshotBytes>, Seq<Relay>)> {
        let doc = self.docs.get(&document_id)?;
        Some((doc.state.export_snapshot(), doc.ledger.contiguous_end()))
    }

    /// Remove for good what an ended session hid, as an edit of this
    /// session. That is the hidden Prose blocks (`ambre-spec-prose-schema.md`
    /// section 2), or the hidden Trame lines, one slice per pass (the Trame
    /// rows-and-columns spec, section 3). It waits for the session identity,
    /// since a write under the provisional PeerID never travels. A viewer
    /// writes nothing, so it sweeps nothing.
    pub(crate) fn sweep_hidden(&mut self, document_id: Id<Document>) {
        let Some(doc) = self.docs.get_mut(&document_id) else {
            return;
        };
        if doc.identity.is_none() || !doc.role.can_write_document() {
            return;
        }
        let state = match &mut doc.state {
            DocState::Prose(state) => state,
            DocState::Trame(state) => {
                // The pass loop takes each slice (`ARCH-030`).
                state.start_sweep();
                return;
            }
            DocState::Toile(_) => return,
        };
        let outcome = state.sweep_hidden();
        let display = outcome.display.into_iter().map(AppEvent::Prose).collect();
        self.dispatch_outcome(document_id, display, outcome.update, None, Vec::new());
    }

    /// Import a snapshot whose contents are trusted, and count the deltas a
    /// later snapshot must hold from its horizon on (`AUTHOR-015`).
    pub(crate) fn adopt_snapshot(
        &mut self,
        document_id: Id<Document>,
        payload: &ambre_core::Payload<ambre_core::SnapshotBytes>,
        covered: Seq<Relay>,
    ) {
        self.apply_remote(document_id, covered, LoroPayloadRef::Snapshot(payload));
        if let Some(doc) = self.docs.get_mut(&document_id) {
            let base = doc.state.crdt().oplog_vv();
            doc.ledger.reset(covered, base);
            doc.relay_saw(LoroPayloadRef::Snapshot(payload));
        } else {
            self.murmure_snapshot_served(document_id, covered, payload);
        }
        self.track_waiting(document_id, &[]);
    }

    /// Check a snapshot against the deltas this client holds, and answer the
    /// verdict to Sync (`AUTHOR-016`, `AUTHOR-017`, `AUTHOR-022`). The live
    /// document is only read (`AUTHOR-018`). A match on a pending snapshot
    /// folds the deltas it covers into the ledger's base.
    pub(crate) fn check_pending_snapshot(
        &mut self,
        document_id: Id<Document>,
        snapshot_id: Id<Snapshot>,
        covered: Seq<Relay>,
        payload: &ambre_core::Payload<ambre_core::SnapshotBytes>,
        purpose: SnapshotPurpose,
    ) {
        // One verdict per question, whoever holds the document: the open that
        // held the snapshot back is ready only once it lands (`AUTHOR-050`).
        let verdict = match self.docs.get_mut(&document_id) {
            Some(doc) => {
                let verdict = snapshot_check::check_snapshot(
                    doc.state.crdt(),
                    &doc.ledger,
                    &doc.waiting,
                    payload,
                    covered,
                    purpose,
                );
                if purpose == SnapshotPurpose::Confirm
                    && matches!(verdict, SnapshotVerdict::Match { .. })
                {
                    doc.ledger.fold_through(covered);
                }
                verdict
            }
            None => self.murmure_check_snapshot(document_id, covered, payload, purpose),
        };
        self.send_to_sync(SyncCommand::SnapshotVerdict {
            document_id,
            snapshot_id,
            purpose,
            verdict,
        });
    }
}
