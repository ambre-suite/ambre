//! An update the relay forwards is ingested once. It is applied when its parent
//! snapshot is known or no number is missing below it, and quarantined
//! otherwise (`ambre-spec-delta-order.md`). A delta whose signer no
//! writer names waits sealed for the next listing (`SYNC-211`).

use super::*;

impl SyncState {
    /// Ingest one server-sequenced [`Update`]. It is decrypted and delivered
    /// at once when its parent snapshot is known, or when no number is missing
    /// below it (`SYNC-083`). Otherwise it is held in quarantine until one of
    /// the two comes. An update that fills a hole releases what waited on it.
    pub(crate) fn receive_update(&mut self, seq: Seq<Relay>, update: Update) {
        let document_id = update.public_data.document_id;
        let mut opened: Vec<_> = self.ingest_update(seq, update).into_iter().collect();
        opened.extend(self.release_reached(document_id));
        self.deliver_each(document_id, opened);
    }

    /// Bookkeeping + decrypt for one server-sequenced [`Update`], WITHOUT
    /// delivering it to Logic. Returns the decrypted result when the update is
    /// ready to deliver (`SYNC-083`). `None` when it was held
    /// in quarantine, or the doc is not open. Split out of [`receive_update`] so a
    /// batched replay ([`WsServerMsg::MissingUpdates`]) can collect many decrypted
    /// payloads and deliver them as one [`LogicEvent::RemoteUpdateBatch`].
    pub(crate) fn ingest_update(
        &mut self,
        seq: Seq<Relay>,
        update: Update,
    ) -> Option<Result<SignedDelta, pipeline::PipelineError>> {
        let document_id = update.public_data.document_id;
        // The per-author clock counter is not persisted across a reload. After F5
        // it restarts at 0 and would re-emit a clock the server already consumed
        // (CLOCK_MISMATCH). The server echoes our own updates back to us. Every
        // update authored by THIS client is treated as a high-water-mark, and
        // `local_clock` is advanced past it. The next `seal_update` then
        // continues from the right value.
        //
        // The relay can forge a frame that names this client's key. An echo
        // moves the clock, confirms a sent delta and settles a release, so it
        // counts only under a signature that verifies (audit `W207`).
        let authored_by_us = self.signing_key.as_ref().is_some_and(|sk| {
            sk.verifying_key().to_bytes() == *update.public_data.pub_key.as_array()
        }) && pipeline::update_signed(&update);
        // An evicted document counts the update and loads nothing
        // (`RESID-014`, `RESID-016`).
        if self.count_light(seq, &update) {
            return None;
        }
        let Some(doc_state) = self.documents.get_mut(&document_id) else {
            crate::log::warning!("Sync: Update for unopened doc {document_id:?}, dropping");
            return None;
        };
        if !doc_state.first_arrival(seq) {
            crate::log::debug!(
                "[Sync] dropping a second copy of seq={} doc={document_id}",
                seq.get()
            );
            return None;
        }
        doc_state.last_seq = seq;
        doc_state.numbers.arrive(seq);
        // A peer's head past the log this client read asks for the log
        // again (`SYNC-207`). Our own head names nothing new.
        if !authored_by_us {
            self.note_signed_head(crate::withheld::HeadFrame::Update(&update));
        }
        let doc_state = self.documents.get_mut(&document_id)?;
        if authored_by_us {
            doc_state.local_clock = doc_state.local_clock.max(update.public_data.clock);
            // The echo is the relay's receipt: that frame and every earlier
            // one need no resend (`SYNC-129`). Another session of this user
            // signs its own deltas, so its echo confirms nothing (`SYNC-148`).
            let change = doc_state.rekey.confirm(&update.signature);
            let released = doc_state.released.is_some();
            self.tell_sending(document_id, change);
            // The relay answers: what waited behind a failure leaves.
            self.start_queue(document_id);
            // A release waiting on this echo lands now (`RESID-009`).
            if released {
                self.settle_release(document_id);
            }
        }
        // A release that just landed turned the document light.
        let doc_state = self.documents.get_mut(&document_id)?;

        let snapshot_id = update.public_data.snapshot_id;
        // Each delta is signed on its own, and the relay numbers them all. So
        // one whose parent this client never sees waits only for a number
        // that is missing below it (`SYNC-083`).
        if doc_state.known_snapshots.contains(&snapshot_id) || doc_state.numbers.through() >= seq {
            // A walk owed holds every delta, whoever signed it (`SYNC-232`).
            if !matches!(doc_state.gate, crate::channels::LogGate::Open)
                || !doc_state.writers.admits(&update.public_data.pub_key)
            {
                self.hold_unvouched(document_id, [(seq, update)]);
                return None;
            }
            let opened = doc_state.open_signed_update(&update, seq);
            crate::log::info!(
                "[Sync->Logic] decrypted update doc={document_id} seq={} clock={} size={}",
                seq.get(),
                update.public_data.clock.get(),
                opened.as_ref().map_or(0, |d| d.payload.len().get()),
            );
            // A writer behind the log is read off a delta that opened alone:
            // its signature and its writer are checked (`SYNC-298`).
            if opened.is_ok() {
                self.note_writer_behind(seq, &update);
            }
            return Some(opened);
        }

        doc_state
            .quarantine
            .entry(snapshot_id)
            .or_default()
            .push((seq, update));
        crate::log::debug!(
            "[Sync] quarantined update doc={document_id} seq={} snapshot={snapshot_id:?}",
            seq.get(),
        );
        self.ask_missing_history(document_id);
        self.enforce_quarantine_bounds(document_id);
        None
    }

    /// Asks the relay for the history a held update waits on, once per hole
    /// (`SYNC-031`). A closed socket asks nothing: the next one asks for every
    /// document as it opens.
    fn ask_missing_history(&mut self, document_id: Id<Document>) {
        if !self.ws_connected() {
            return;
        }
        let hole = self
            .documents
            .get_mut(&document_id)
            .and_then(|doc| doc.numbers.ask());
        if let Some(after_seq) = hole {
            self.ws_send(&WsClientMsg::RequestMissing {
                document_id,
                after_seq,
            });
        }
    }

    /// Hands Logic each opened update as one event.
    fn deliver_each(
        &mut self,
        document_id: Id<Document>,
        opened: Vec<Result<SignedDelta, pipeline::PipelineError>>,
    ) {
        for opened in opened {
            self.deliver_remote(document_id, Some(opened), |delta| {
                LogicEvent::RemoteUpdate { document_id, delta }
            });
        }
    }

    /// Keep a document's quarantine within [`QUARANTINE_LIMIT`] and
    /// [`QUARANTINE_BYTES`]: drop the oldest update (by `clock`) past either
    /// cap, raising a `SyncWarning` (`SYNC-276`).
    pub(crate) fn enforce_quarantine_bounds(&mut self, document_id: Id<Document>) {
        let Some(doc_state) = self.documents.get_mut(&document_id) else {
            return;
        };

        let mut dropped = false;
        // One large update may take several old ones out (audit `W206`).
        while doc_state.quarantine_overflows() {
            // Drop the globally oldest quarantined update (smallest clock).
            let oldest = doc_state
                .quarantine
                .iter()
                .filter_map(|(snap, updates)| {
                    updates
                        .iter()
                        .enumerate()
                        .min_by_key(|(_, (_, u))| u.public_data.clock.get())
                        .map(|(idx, (_, u))| (*snap, idx, u.public_data.clock.get()))
                })
                .min_by_key(|&(_, _, clock)| clock);

            let Some((snap, idx, clock)) = oldest else {
                break;
            };
            if let Some(updates) = doc_state.quarantine.get_mut(&snap) {
                updates.remove(idx);
                if updates.is_empty() {
                    doc_state.quarantine.remove(&snap);
                }
            }
            crate::log::warning!(
                "Sync: quarantine overflow on {document_id:?}, dropped oldest update (clock {clock})"
            );
            dropped = true;
        }
        if dropped {
            self.send_to_logic(LogicEvent::SyncWarning {
                document_id,
                code: SyncWarningCode::QuarantineOverflow,
            });
        }
    }

    /// Mark `snapshot_id` as known for `document_id` and release any updates that
    /// were quarantined waiting for it, in ascending `clock` order.
    pub(crate) fn snapshot_known(&mut self, document_id: Id<Document>, snapshot_id: Id<Snapshot>) {
        let Some(doc_state) = self.documents.get_mut(&document_id) else {
            crate::log::warning!("Sync: SnapshotAvailable for unopened doc {document_id:?}");
            return;
        };
        doc_state.known_snapshots.insert(snapshot_id);
        doc_state.current_snapshot_id = snapshot_id;
        self.release_quarantine(document_id, snapshot_id);
    }
}

impl SyncState {
    /// Decrypt and deliver every update quarantined under `snapshot_id`, oldest
    /// `clock` first.
    pub(crate) fn release_quarantine(
        &mut self,
        document_id: Id<Document>,
        snapshot_id: Id<Snapshot>,
    ) {
        let mut pending = {
            let Some(doc_state) = self.documents.get_mut(&document_id) else {
                return;
            };
            doc_state
                .quarantine
                .remove(&snapshot_id)
                .unwrap_or_default()
        };
        ambre_core::order::sort_by_seq(&mut pending, |(_, u)| u.public_data.clock);
        let opened = self.open_released(document_id, pending);
        self.deliver_each(document_id, opened);
    }

    /// Takes every held update with no number missing below it out of the
    /// quarantine, and opens each one in the order of the relay (`SYNC-083`).
    pub(crate) fn release_reached(
        &mut self,
        document_id: Id<Document>,
    ) -> Vec<Result<SignedDelta, pipeline::PipelineError>> {
        let Some(doc_state) = self.documents.get_mut(&document_id) else {
            return Vec::new();
        };
        let through = doc_state.numbers.through();
        let mut reached = Vec::new();
        doc_state.quarantine.retain(|_, held| {
            reached.extend(held.extract_if(.., |(seq, _)| *seq <= through));
            !held.is_empty()
        });
        ambre_core::order::sort_by_seq(&mut reached, |(seq, _)| *seq);
        self.open_released(document_id, reached)
    }

    /// Opens `pending`, taken out of the quarantine, in its order. An update
    /// whose signer no writer names waits for the next listing.
    fn open_released(
        &mut self,
        document_id: Id<Document>,
        pending: Vec<(Seq<Relay>, Update)>,
    ) -> Vec<Result<SignedDelta, pipeline::PipelineError>> {
        let (results, unvouched): (Vec<Result<SignedDelta, pipeline::PipelineError>>, Vec<_>) = {
            let Some(doc_state) = self.documents.get(&document_id) else {
                return Vec::new();
            };
            let open = matches!(doc_state.gate, crate::channels::LogGate::Open);
            let (admitted, unvouched): (Vec<_>, Vec<_>) = pending
                .into_iter()
                .partition(|(_, u)| open && doc_state.writers.admits(&u.public_data.pub_key));
            let results = admitted
                .iter()
                .map(|(seq, u)| doc_state.open_signed_update(u, *seq))
                .collect();
            (results, unvouched)
        };
        self.hold_unvouched(document_id, unvouched);
        results
    }

    /// Holds `updates`, whose signer no writer of the latest walk names,
    /// until a listing asked after each arrived answers (`SYNC-211`). A
    /// newcomer's first delta can outrun the word that adds them, after a
    /// reconnect above all.
    pub(crate) fn hold_unvouched(
        &mut self,
        document_id: Id<Document>,
        updates: impl IntoIterator<Item = (Seq<Relay>, Update)>,
    ) {
        let Some(doc_state) = self.documents.get_mut(&document_id) else {
            return;
        };
        // A delta held while the log walks again waits for that walk alone.
        let seen = doc_state
            .gate
            .floor()
            .unwrap_or_else(|| doc_state.directory_asked.latest());
        doc_state
            .unvouched
            .extend(updates.into_iter().map(|(seq, update)| crate::Unvouched {
                seen,
                seq,
                update,
            }));
        if !crate::trim_held(&mut doc_state.unvouched).is_zero() {
            self.send_to_logic(LogicEvent::SyncWarning {
                document_id,
                code: SyncWarningCode::WriterRefused,
            });
        }
        self.ask_for_unvouched(document_id);
    }

    /// Lists the members again when a held delta arrived after the latest
    /// listing was asked, so the answer can name its signer. A listing still
    /// in flight is waited for, and its answer asks again for what it left.
    /// A replay of many deltas thus costs two listings, not one per delta.
    fn ask_for_unvouched(&mut self, document_id: Id<Document>) {
        let waits = self.documents.get(&document_id).is_some_and(|doc| {
            let latest = doc.directory_asked.latest();
            doc.directory_held >= latest && doc.unvouched.iter().any(|held| held.seen >= latest)
        });
        if waits {
            self.handle_list_document_members(None, document_id);
        }
    }

    /// Settles each delta held before the listing `asked` was sent, once its
    /// answer replaced the writers (`SYNC-211`). A delta its signer now passes
    /// reaches Logic, and any other is refused (`SYNC-211`).
    ///
    /// A document of a channel keeps each delta it refuses as no writer's,
    /// sealed. A later walk of its log under the rule of a space decides it
    /// again (`SYNC-230`).
    pub(crate) fn settle_unvouched(
        &mut self,
        document_id: Id<Document>,
        asked: ambre_core::Seq<crate::generation::Listing>,
    ) {
        let of_channel = self.channel_metas.contains_key(&document_id);
        let Some(doc_state) = self.documents.get_mut(&document_id) else {
            return;
        };
        // An older answer settles nothing while a walk is owed: only its own
        // answer decides what the document held (`SYNC-232`).
        if !matches!(doc_state.gate, crate::channels::LogGate::Open) {
            return;
        }
        let (due, kept): (Vec<crate::Unvouched>, Vec<crate::Unvouched>) =
            std::mem::take(&mut doc_state.unvouched)
                .into_iter()
                .partition(|held| held.seen < asked);
        doc_state.unvouched = kept;
        let mut results = Vec::with_capacity(due.len());
        for held in due {
            let opened = doc_state.open_signed_update(&held.update, held.seq);
            if of_channel && matches!(opened, Err(pipeline::PipelineError::NotAWriter)) {
                doc_state.refused.push(held);
            }
            results.push(opened);
        }
        crate::trim_held(&mut doc_state.refused);
        for opened in results {
            self.deliver_remote(document_id, Some(opened), |delta| {
                LogicEvent::RemoteUpdate { document_id, delta }
            });
        }
        self.ask_for_unvouched(document_id);
    }
}
