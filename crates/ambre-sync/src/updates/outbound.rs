//! An update the Logic thread hands is sealed and sent, or buffered while
//! the session or the document is not ready. A refused or failed delta is
//! sent again within its retry budget.

use super::*;

impl SyncState {
    /// Replays updates that were buffered before the session/document were ready
    /// (see [`pending_pre_session_updates`](Self::pending_pre_session_updates)).
    /// Drains only the entries for `document_id`, preserving their order.
    pub(crate) fn flush_pre_session_updates(&mut self, document_id: Id<Document>) {
        if self.signing_key.is_none() {
            return;
        }
        // What an earlier session of the document held for its creation is
        // older than any edit queued here (`SYNC-380`).
        let held = self
            .documents
            .get_mut(&document_id)
            .filter(|doc| doc.existence == crate::Existence::OnRelay)
            .map(|doc| std::mem::take(&mut doc.pending_updates))
            .unwrap_or_default();
        for body in held {
            self.send_body(document_id, body);
        }
        let (drained, kept) = std::mem::take(&mut self.pending_pre_session_updates)
            .into_iter()
            .partition::<Vec<_>, _>(|(doc, ..)| *doc == document_id);
        self.pending_pre_session_updates = kept;
        if !drained.is_empty() {
            crate::log::info!(
                "[Sync] flushing {} buffered pre-session update(s) doc={document_id}",
                drained.len()
            );
        }
        for (_, payload, summary) in drained {
            self.send_summarized_update(document_id, payload, summary);
        }
    }

    /// An update with no summary, as most tests send one.
    #[cfg(test)]
    pub(crate) fn handle_send_update(&mut self, document_id: Id<Document>, payload: Vec<u8>) {
        self.send_summarized_update(document_id, payload.into(), None);
    }

    /// Sends a delta the Logic thread wrote, with the summary of what it
    /// holds sealed beside it (`SYNC-113`).
    pub(crate) fn send_summarized_update(
        &mut self,
        document_id: Id<Document>,
        payload: ambre_core::Payload<ambre_core::DeltaBytes>,
        summary: Option<ActivitySummary>,
    ) {
        if self.signing_key.is_none() {
            // Session not established yet (for example an edit landed in the gap between
            // an F5 and DevLogin completing). Buffer instead of dropping; flushed
            // once the document opens (see `pending_pre_session_updates`).
            crate::log::info!(
                "[Sync] SendUpdate before session ready, buffering doc={document_id}"
            );
            self.pending_pre_session_updates
                .push((document_id, payload, summary));
            return;
        }
        // The relay has not answered the open yet, or its replay is still on
        // the way with an earlier edit queued. The edit waits its turn
        // (`SYNC-379`): dropped, it would leave each later one unreadable.
        if self.opening.contains_key(&document_id)
            || self
                .pending_pre_session_updates
                .iter()
                .any(|(doc, ..)| *doc == document_id)
        {
            crate::log::debug!("[Sync] SendUpdate before the open landed, held doc={document_id}");
            self.pending_pre_session_updates
                .push((document_id, payload, summary));
            return;
        }
        // The nonce rides inside the ciphertext, ahead of the delta
        // (`SYNC-112`). A document opened with no identity has written nothing
        // the Logic thread would send.
        let Some(nonce) = self.session_nonces.get(&document_id) else {
            if !self.documents.contains_key(&document_id) {
                // No session of this document: the update cannot reach the
                // relay, so the refusal is said aloud (`SYNC-069`).
                self.send_to_logic(LogicEvent::SyncWarning {
                    document_id,
                    code: SyncWarningCode::UpdateRefused,
                });
                return;
            }
            crate::log::warning!(
                "[Sync] SendUpdate with no session nonce doc={document_id}, dropped"
            );
            return;
        };
        let summary = summary.as_ref().map(ActivitySummary::to_sealed);
        self.send_update_body(document_id, *nonce, summary.as_ref(), &payload);
    }

    /// Builds the body of a delta this client writes and sends it.
    fn send_update_body(
        &mut self,
        document_id: Id<Document>,
        nonce: FixedBytes<SessionNonce>,
        summary: Option<&ambre_core::activity::ActivitySummary>,
        delta: &ambre_core::Payload<ambre_core::DeltaBytes>,
    ) {
        match pipeline::update_body(&nonce, summary, delta) {
            Ok(body) => self.send_body(document_id, body),
            Err(error) => {
                crate::log::warning!("[Sync] update body refused doc={document_id}: {error}")
            }
        }
    }

    /// Sends what an earlier session of this user wrote and never sent. The
    /// body carries that session's nonce, so a reader derives the PeerID that
    /// wrote it (`AUTHOR-028`).
    pub(crate) fn handle_send_unsent(
        &mut self,
        document_id: Id<Document>,
        payload: ambre_core::Payload<ambre_core::DeltaBytes>,
        nonce: FixedBytes<SessionNonce>,
    ) {
        if self.signing_key.is_none() {
            // Sent after the document is ready, so after the session is.
            crate::log::warning!(
                "[Sync] SendUnsent before session ready doc={document_id}, dropped"
            );
            return;
        }
        // What an earlier session left unsent is replayed with no summary:
        // the Logic thread no longer knows what it held.
        self.send_update_body(document_id, nonce, None, &payload);
    }

    /// Seals an update body and sends it, or holds it while the document is
    /// created or owes a rotation. The body carries its nonce, so a frame
    /// sent again later keeps the PeerID it was written under.
    pub(crate) fn send_body(&mut self, document_id: Id<Document>, body: UpdateFrame) {
        self.send_in_turn(document_id, body, Turn::Last);
    }

    /// As [`Self::send_body`], for a body whose turn is `turn`.
    fn send_in_turn(&mut self, document_id: Id<Document>, body: UpdateFrame, turn: Turn) {
        // Each arm that drops the frame wipes it (`UpdateFrame::wipe`).
        let (Some(signing_key), Some(pub_key)) = (self.signing_key.clone(), self.author_pub_key())
        else {
            body.wipe();
            return;
        };
        let connected = self.ws_connected();
        let held = self.inbound_held == crate::InboundHold::Held;
        // The storage cap holds the document: the edit waits, unsealed, behind
        // the deltas the relay refused (`SYNC-338`).
        if let Some(held) = self
            .documents
            .get_mut(&document_id)
            .and_then(|d| d.capped.as_mut())
        {
            held.push(body);
            return;
        }
        // Lazy server creation: a local-only doc materializes on its first update.
        // Buffer the body and fire the create POST once; the buffer is flushed
        // in order from the `DocumentMaterialized` handler.
        if self
            .documents
            .get(&document_id)
            .is_some_and(|d| d.existence == crate::Existence::LocalOnly)
        {
            if let Some(doc_state) = self.documents.get_mut(&document_id) {
                doc_state.pending_updates.push(body);
            }
            self.trigger_lazy_create(document_id);
            return;
        }
        let Some(doc_state) = self.documents.get_mut(&document_id) else {
            // No session of this document: the update cannot reach the relay,
            // so the refusal is said aloud (`SYNC-069`).
            crate::log::warning!("[Sync] SendUpdate for unknown doc {document_id:?}");
            body.wipe();
            self.send_to_logic(LogicEvent::SyncWarning {
                document_id,
                code: SyncWarningCode::UpdateRefused,
            });
            return;
        };
        // A delta refused by name holds the document: a later one would build
        // on an edit the relay lacks (`SYNC-156`).
        if doc_state.rekey.holds_refused() {
            crate::log::debug!("[Sync] edit held: doc={document_id} has a refused delta");
            body.wipe();
            return;
        }
        // One operation past the bound of the relay cannot be cut. The relay
        // would close the socket on it, and a queue would send it at each
        // reconnect (`SYNC-426`).
        if body.len() > LARGEST_BODY {
            crate::log::warning!("[Sync] edit too large for the relay: doc={document_id}");
            body.wipe();
            let change = doc_state.rekey.edit_lost();
            self.tell_sending(document_id, change);
            return;
        }
        // With no socket, a relay that fails or a full log, the edit waits its
        // turn unsealed (`SYNC-424`). A hold of ours keeps the sealed envelopes
        // for the reopen instead (`SYNC-059`).
        let offline = !connected && !held;
        if turn == Turn::Last && (offline || doc_state.rekey.must_wait()) {
            doc_state.rekey.wait_turn(body);
            return;
        }
        // A walk of the log owed holds the edit unsealed: the key may be
        // the relay's (`SYNC-232`). Past its bound, the walk drops what it
        // held, and the document sends nothing more until it reopens
        // (`SYNC-234`).
        let body = match doc_state.gate.hold(body) {
            crate::channels::Hold::Seal(body) => body,
            crate::channels::Hold::Held | crate::channels::Hold::Ended => return,
            crate::channels::Hold::Overflow => {
                crate::log::warning!(
                    "[Sync] edits dropped: doc={document_id} walks its log too long"
                );
                let change = doc_state.rekey.edit_lost();
                self.tell_sending(document_id, change);
                return;
            }
        };
        // An owed rotation is paid before any frame: the edit waits unsealed,
        // and takes its clock once the new key lands (`SYNC-128`).
        if doc_state.rekey.owes() {
            if doc_state.rekey.hold(body) {
                self.start_settle(document_id);
            }
            return;
        }
        // A peer signed a log head this client's log does not pass through.
        // The edit waits unsealed while the head is under check: a hidden
        // revoke may have retired the key it would take (`SYNC-220`). It
        // comes after the owed rotation, whose waiting edits come back
        // through here, so the two holds keep the order of the edits.
        if doc_state.head_watch.holds_edits() {
            crate::log::debug!("[Sync] edit held: doc={document_id} checks a signed log head");
            doc_state.head_watch.hold(body);
            return;
        }
        doc_state.local_clock = doc_state.local_clock.next();
        let clock = doc_state.local_clock;
        let Some((key_id, signature)) =
            self.seal_and_send(document_id, clock, &body, &signing_key, pub_key)
        else {
            body.wipe();
            return;
        };
        let sent = SentFrame {
            clock,
            key_id,
            signature,
            payload: body,
        };
        match self.documents.get_mut(&document_id) {
            Some(doc_state) => doc_state.rekey.record_sent(sent),
            None => sent.payload.wipe(),
        }
    }

    /// Seals an update `body` at `clock` under the current key and sends it.
    /// Returns the key it was sealed under and its signature, `None` when the
    /// seal failed.
    fn seal_and_send(
        &self,
        document_id: Id<Document>,
        clock: Seq<DeltaAuthor>,
        body: &UpdateFrame,
        signing_key: &SigningKey,
        pub_key: FixedBytes<PublicKey>,
    ) -> Option<(FixedBytes<KeyId>, FixedBytes<Signature>)> {
        let doc_state = self.documents.get(&document_id)?;
        if doc_state.rekey.holds_refused() {
            return None;
        }
        // The one door of an update to the key (`SYNC-234`).
        let doc_key = doc_state.sealing_key().ok()?;
        let key_id = doc_key.id();
        let public_data = UpdatePublicData {
            document_id,
            pub_key,
            key_id,
            snapshot_id: doc_state.current_snapshot_id,
            clock,
            // The head of the log this client last read (`SYNC-206`).
            log_head: doc_state.head_watch.head(),
            // The entry that head names, which proves it (`SYNC-218`).
            log_entry: doc_state.head_watch.head_entry(),
        };
        // A Murmure update takes a size from the buckets, so its length tells
        // the relay nothing of the message it carries (`ZK-067`).
        let padding = match doc_state.doc_type {
            DocType::Murmure => pipeline::Padding::Buckets,
            _ => pipeline::Padding::Exact,
        };
        match pipeline::update_frame(body, public_data, doc_key, signing_key, padding) {
            Ok(frame) => {
                crate::log::info!("[Sync] seal_update ok doc={document_id} clock={clock}");
                self.ws_send_sealed(&frame);
                frame
                    .update_signature()
                    .map(|signature| (key_id, signature))
            }
            Err(e) => {
                crate::log::error!("[Sync] SendUpdate seal failed for {document_id:?}: {e}");
                None
            }
        }
    }

    /// Seals the refused frames again under the current key, at their own
    /// clocks and in order (`SYNC-129`). Then the edits that waited for the key
    /// take the next clocks. A walk of the log owed holds the refused frames
    /// until its answer, as it holds the edits (`SYNC-234`).
    pub(crate) fn resend_refused(
        &mut self,
        document_id: Id<Document>,
        refused: Vec<(Seq<DeltaAuthor>, UpdateFrame)>,
        waiting: Vec<UpdateFrame>,
    ) {
        let refused = match self.documents.get_mut(&document_id) {
            Some(doc_state) => doc_state.gate.hold_resend(refused),
            None => refused,
        };
        if let (Some(signing_key), Some(pub_key)) =
            (self.signing_key.clone(), self.author_pub_key())
        {
            for (clock, body) in refused {
                if let Some((_, signature)) =
                    self.seal_and_send(document_id, clock, &body, &signing_key, pub_key)
                    && let Some(doc_state) = self.documents.get_mut(&document_id)
                {
                    doc_state.rekey.resealed(clock, signature);
                }
            }
        }
        for body in waiting {
            self.send_in_turn(document_id, body, Turn::First);
        }
    }

    /// The relay refused our delta signed `signature` for its clock: another
    /// session of this user took it first (`SRV-037`). The answer lifts the
    /// relay's fence on this socket (`SRV-169`). The delta and every later one
    /// then leave again in order, from the `expected` clock on (`SYNC-147`).
    pub(crate) fn handle_clock_refused(
        &mut self,
        document_id: Id<Document>,
        expected: Seq<DeltaAuthor>,
        signature: FixedBytes<Signature>,
    ) {
        // Answered even when no delta here carries it, so a delta this log
        // forgot never leaves the fence standing.
        self.ws_send(&WsClientMsg::ClockResync {
            document_id,
            signature,
        });
        let Some(doc_state) = self.documents.get_mut(&document_id) else {
            return;
        };
        // A clock at or below one the relay echoed back is refused, and the
        // deltas keep their clocks (`SYNC-361`, audit `W634`).
        if !doc_state.rekey.admits_clock(expected) {
            crate::log::warning!(
                "[Sync] doc={document_id}: the relay asked for clock {expected}, at or below one it echoed; kept"
            );
            return;
        }
        let Some(bodies) = doc_state.rekey.clock_refused(&signature, expected) else {
            return;
        };
        crate::log::info!(
            "[Sync] clock refused doc={document_id}, {} delta(s) leave again from {expected}",
            bodies.len()
        );
        // The clocks of the deltas taken back are void: the relay took none.
        doc_state.local_clock = expected.before();
        for body in bodies {
            self.send_in_turn(document_id, body, Turn::First);
        }
    }

    /// The relay refused our delta signed `signature` before sequencing it
    /// (`SRV-185`). It leaves the unconfirmed log with every later delta, and
    /// the document holds every edit from here until it reopens. The first
    /// refusal is reported, so the user learns the relay lacks an edit
    /// (`SYNC-155`, `SYNC-156`).
    pub(crate) fn handle_delta_refused(
        &mut self,
        document_id: Id<Document>,
        signature: FixedBytes<Signature>,
        code: ambre_core::RefusalCode,
    ) {
        match code {
            ambre_core::RefusalCode::InternalError => {
                self.handle_delta_failed(document_id, signature);
            }
            ambre_core::RefusalCode::SegmentLocked => {
                self.handle_delta_locked(document_id, &signature);
            }
            ambre_core::RefusalCode::StorageFull => {
                self.handle_delta_capped(document_id, &signature);
            }
            _ => self.hold_refused(document_id, &signature, code),
        }
    }

    /// The relay refused our delta signed `signature` on the storage cap of
    /// the owner of the document (`SRV-384`). It and every later delta stay
    /// on this device, unsealed and in order, and nothing more leaves until
    /// the cap has room (`SYNC-338`). The first hold is reported.
    fn handle_delta_capped(
        &mut self,
        document_id: Id<Document>,
        signature: &FixedBytes<Signature>,
    ) {
        let Some(doc_state) = self.documents.get_mut(&document_id) else {
            return;
        };
        let Some((clock, bodies)) = doc_state.rekey.delta_capped(signature) else {
            return;
        };
        doc_state.local_clock = clock.before();
        let answered = doc_state.rekey.answered();
        let first = doc_state.capped.is_none();
        // A channel takes its messages back, and drops this hold once it has
        // (`SYNC-340`): the deltas go to the Logic thread, unsealed.
        let channel = (doc_state.doc_type == DocType::Murmure).then(|| {
            bodies
                .iter()
                .filter_map(|body| pipeline::split_update_body(body.clone()).ok())
                .map(|body| body.delta)
                .collect::<Vec<_>>()
        });
        let held = doc_state.capped.get_or_insert_with(Vec::new);
        // A body the cap held before comes after the ones the relay saw.
        let earlier = std::mem::replace(held, bodies);
        held.extend(earlier);
        crate::log::warning!("[Sync] delta refused on the storage cap doc={document_id}");
        self.tell_sending(document_id, answered);
        if let Some(deltas) = channel {
            self.send_to_logic(LogicEvent::DeltasCapped {
                document_id,
                deltas,
            });
        } else if first {
            self.send_to_logic(LogicEvent::SyncWarning {
                document_id,
                code: SyncWarningCode::StorageFull,
            });
        }
    }

    /// The relay refused `upload` of `document_id` on the storage cap
    /// (`SYNC-341`). It waits with the deltas the cap held, a newer snapshot
    /// in place of an older one. A file of a document no channel holds is
    /// reported as a held change; a channel's composer shows it uploading.
    pub(crate) fn hold_capped_upload(
        &mut self,
        document_id: Id<Document>,
        upload: crate::CappedUpload,
    ) {
        let Some(doc_state) = self.documents.get_mut(&document_id) else {
            return;
        };
        let snapshot = matches!(upload, crate::CappedUpload::Snapshot { .. });
        if snapshot {
            doc_state
                .capped_uploads
                .retain(|held| !matches!(held, crate::CappedUpload::Snapshot { .. }));
        }
        doc_state.capped_uploads.push(upload);
        crate::log::warning!("[Sync] upload refused on the storage cap doc={document_id}");
        if !snapshot && doc_state.doc_type != DocType::Murmure {
            self.send_to_logic(LogicEvent::SyncWarning {
                document_id,
                code: SyncWarningCode::StorageFull,
            });
        }
    }

    /// The channel of `document_id` took back what the storage cap held of
    /// it, so the hold ends with nothing sent (`SYNC-340`). What its
    /// session writes next carries the same operations.
    pub(crate) fn drop_capped(&mut self, document_id: Id<Document>) {
        let Some(doc_state) = self.documents.get_mut(&document_id) else {
            return;
        };
        for body in doc_state.capped.take().into_iter().flatten() {
            body.wipe();
        }
    }

    /// Sends again, from the first, every delta the storage cap held
    /// (`SYNC-339`). A read of the limits that shows room under the cap
    /// calls it, and so does a retry the user asks for.
    pub(crate) fn release_capped(&mut self) {
        let uploads: Vec<(Id<Document>, Vec<crate::CappedUpload>)> = self
            .documents
            .iter_mut()
            .filter(|(_, d)| !d.capped_uploads.is_empty())
            .map(|(id, d)| (*id, std::mem::take(&mut d.capped_uploads)))
            .collect();
        for (document_id, held) in uploads {
            for upload in held {
                match upload {
                    crate::CappedUpload::Snapshot {
                        payload,
                        covered_seq,
                    } => self.handle_send_snapshot(document_id, payload, covered_seq),
                    crate::CappedUpload::Media { id, data } => {
                        self.handle_upload_media(id, document_id, data);
                    }
                }
            }
        }
        let held: Vec<(Id<Document>, Vec<pipeline::UpdateFrame>)> = self
            .documents
            .iter_mut()
            .filter_map(|(id, d)| d.capped.take().map(|bodies| (*id, bodies)))
            .collect();
        for (document_id, bodies) in held {
            crate::log::info!(
                "[Sync] {} delta(s) the cap held leave again doc={document_id}",
                bodies.len()
            );
            for body in bodies {
                self.send_body(document_id, body);
            }
        }
    }

    /// The relay refused our delta signed `signature` for the lock of its
    /// segment (`SRV-115`). It and every later delta of the document return
    /// to the Logic thread, which moves their new messages to the active
    /// segment (`SYNC-165`). The document is not held.
    fn handle_delta_locked(
        &mut self,
        document_id: Id<Document>,
        signature: &FixedBytes<Signature>,
    ) {
        let Some(doc_state) = self.documents.get_mut(&document_id) else {
            return;
        };
        let Some(bodies) = doc_state.rekey.delta_locked(signature) else {
            return;
        };
        let answered = doc_state.rekey.answered();
        self.tell_sending(document_id, answered);
        let deltas = bodies
            .into_iter()
            .filter_map(|body| pipeline::split_update_body(body).ok())
            .map(|body| body.delta)
            .collect();
        crate::log::warning!("[Sync] delta refused for a locked segment doc={document_id}");
        self.send_to_logic(LogicEvent::DeltasLocked {
            document_id,
            deltas,
        });
    }

    /// Drops the delta signed `signature` and every later one, and holds the
    /// document. The first hold is reported (`SYNC-155`, `SYNC-156`).
    fn hold_refused(
        &mut self,
        document_id: Id<Document>,
        signature: &FixedBytes<Signature>,
        code: ambre_core::RefusalCode,
    ) {
        let Some(doc_state) = self.documents.get_mut(&document_id) else {
            return;
        };
        let change = doc_state.rekey.delta_refused(signature);
        if change == Change::Turned {
            crate::log::warning!("[Sync] delta refused doc={document_id}: {code}");
        }
        self.tell_sending(document_id, change);
    }

    /// Tells the Logic thread how the edits of `document_id` leave from now
    /// on, when an answer of the relay turned it (`BUS-070`).
    pub(super) fn tell_sending(&self, document_id: Id<Document>, change: Change) {
        if change == Change::Same {
            return;
        }
        if let Some(doc_state) = self.documents.get(&document_id) {
            self.send_to_logic(LogicEvent::Sending {
                document_id,
                sending: doc_state.rekey.sending(),
            });
        }
    }

    /// The relay failed to sequence our delta signed `signature` through a
    /// fault of its own (`SRV-186`). It leaves again after a delay that
    /// doubles at each failure since the last echo, up to a period it keeps
    /// until the relay answers. The page then hears that the edits wait
    /// (`SYNC-159`).
    fn handle_delta_failed(&mut self, document_id: Id<Document>, signature: FixedBytes<Signature>) {
        let Some(doc_state) = self.documents.get_mut(&document_id) else {
            return;
        };
        // A number issued for a delta this log forgot is never armed, and
        // the next failure takes the one after it: only order is compared.
        let ticket = self.resend_ticket.issue();
        let Some(failure) = doc_state.rekey.failed(&signature, ticket) else {
            // A delta this log forgot, or one behind a delta that waits: answer,
            // so the fence never stands.
            self.ws_send(&WsClientMsg::ClockResync {
                document_id,
                signature,
            });
            return;
        };
        let change = if failure > RESEND_RETRY_LIMIT {
            doc_state.rekey.retries()
        } else {
            Change::Same
        };
        crate::log::warning!("[Sync] delta failed doc={document_id} (failure {failure})");
        self.tell_sending(document_id, change);
        let retry = SyncEvent::ResendRetry {
            document_id,
            ticket,
        };
        self.arm_event_timer(retry, resend_retry_delay(failure));
    }

    /// A resend timer fired. Unless a later failure or a refusal made it
    /// stale, the answer lifts the relay's fence (`SRV-169`). Then the failed
    /// delta and every later one leave again from its own clock, which the
    /// relay never took (`SYNC-159`).
    pub(crate) fn resend_failed(
        &mut self,
        document_id: Id<Document>,
        ticket: ambre_core::Seq<crate::generation::ResendTicket>,
    ) {
        let Some(doc_state) = self.documents.get_mut(&document_id) else {
            return;
        };
        let Some((signature, clock, bodies)) = doc_state.rekey.resend_failed(ticket) else {
            return;
        };
        doc_state.local_clock = clock.before();
        crate::log::info!(
            "[Sync] resend doc={document_id}, {} delta(s) leave again from {clock}",
            bodies.len()
        );
        self.ws_send(&WsClientMsg::ClockResync {
            document_id,
            signature,
        });
        // One batch asks the relay enough. The others follow its first echo.
        if let Some(doc_state) = self.documents.get_mut(&document_id) {
            doc_state.rekey.wait_first(bodies);
        }
        self.send_batch(document_id);
    }

    /// A replay of `document_id` told what the relay holds. The deltas a
    /// dropped socket lost leave again, then the edits made since
    /// (`SYNC-424`).
    pub(crate) fn link_back(&mut self, document_id: Id<Document>) {
        let Some(doc_state) = self.documents.get_mut(&document_id) else {
            return;
        };
        if let Some(first) = doc_state.rekey.link_back() {
            doc_state.local_clock = first.before();
        }
        self.start_queue(document_id);
    }

    /// The timer of the queue of `document_id` fired.
    pub(crate) fn queue_due(&mut self, document_id: Id<Document>) {
        if let Some(doc_state) = self.documents.get_mut(&document_id) {
            doc_state.rekey.queue_due();
        }
        self.start_queue(document_id);
    }

    /// Sends the edits that waited their turn, a batch each period, unless a
    /// timer paces them already or the relay still takes none.
    pub(super) fn start_queue(&mut self, document_id: Id<Document>) {
        let starts = self
            .documents
            .get_mut(&document_id)
            .is_some_and(|doc_state| doc_state.rekey.starts_queue());
        if starts {
            self.send_batch(document_id);
            self.arm_event_timer(SyncEvent::QueueDue { document_id }, QUEUE_PERIOD);
        }
    }

    fn send_batch(&mut self, document_id: Id<Document>) {
        let Some(doc_state) = self.documents.get_mut(&document_id) else {
            return;
        };
        for body in doc_state.rekey.next_batch() {
            self.send_in_turn(document_id, body, Turn::First);
        }
    }
}

/// The time between two batches of the edits that waited their turn
/// (`ambre-spec-budgets.md section 8`).
const QUEUE_PERIOD: ambre_core::TimeSpan<ambre_core::Ms> =
    ambre_core::TimeSpan::<ambre_core::Ms>::new(1_000);

/// Where a body leaves among those of its document.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Turn {
    /// Behind every edit that waits.
    Last,
    /// Now: it left once already, or it is the next of the queue.
    First,
}
