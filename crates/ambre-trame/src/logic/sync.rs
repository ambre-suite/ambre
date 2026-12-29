// ambre-trame/src/logic/sync.rs.rs
// CRDT delta flush, remote apply, snapshot import/export
//
// Part of the `TrameState` impl, split out of the original logic.rs by concern.
// Submodule of `logic`, so it reaches the private fields/helpers of the parent
// module through the `use super::*` glob.

use ambre_core::LoroPayloadRef;
use ambre_core::id::{Id, Sheet};
use ambre_core::schema::SchemaError;

use super::*;

/// What a merge came in as. The log lines name it, so a failed import says
/// which path drew it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MergeOrigin {
    /// One remote delta.
    Delta,
    /// A remote snapshot.
    Snapshot,
    /// A batch of remote deltas.
    Batch,
    /// A snapshot imported from storage.
    Import,
    /// The plaintext of an `.ambre` file.
    Plaintext,
}

impl std::fmt::Display for MergeOrigin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Delta => "apply_remote",
            Self::Snapshot => "apply_remote_snapshot",
            Self::Batch => "apply_remote_batch",
            Self::Import => "import_snapshot",
            Self::Plaintext => "import_ambre_plaintext",
        })
    }
}

/// Write the registry entry of `peer` under its own origin, which the undo
/// manager excludes (`AUTHOR-009`). Answers the PeerID's counter past the
/// entry, or `None` when the engine refused the write.
fn write_entry(
    doc: &LoroDoc,
    peer: ambre_core::PeerId,
    entry: &ambre_core::PeerEntry,
) -> Option<ambre_core::OpCounter> {
    if let Err(e) = doc
        .get_map(ambre_core::crdt::FoundationRoot::Peers.as_str())
        .insert(ambre_core::PeerKey::of(peer).as_str(), entry.to_bytes())
    {
        tracing::error!("[Logic] the registry entry was refused: {e:?}");
        return None;
    }
    doc.commit_with(
        loro::CommitOptions::new().origin(ambre_core::crdt::CommitOrigin::Peers.as_str()),
    );
    doc.oplog_vv()
        .get(&peer.get())
        .copied()
        .map(ambre_core::OpCounter::new)
}

impl TrameState {
    /// Export any new CRDT ops since `last_exported_vv` and bump the tracking
    /// cursor. Returns `Some` binary delta if there were new ops.
    pub(super) fn flush_delta(&mut self) -> Option<ambre_core::Payload<ambre_core::DeltaBytes>> {
        let current = self.doc.oplog_vv();
        if current == self.last_exported_vv {
            return None;
        }
        // The registry entry alone is no edit: it waits for the first one and
        // travels with it (`AUTHOR-009`).
        if let Some(end) = self.entry_end {
            if current
                .get(&self.doc.peer_id())
                .copied()
                .map(ambre_core::OpCounter::new)
                == Some(end)
            {
                return None;
            }
            self.entry_end = None;
        }
        // A local edit on the default sheet the workbook only reads stores it
        // (`TRAME-077`), in the same delta.
        if self.hold_default_sheet() {
            self.doc.commit();
        }
        let current = self.doc.oplog_vv();
        // Export the incremental ops. On failure we must NOT advance the export
        // cursor. Swallowing the error (the old `.ok()`) dropped the local delta
        // for good. Since remote apply is now live, a lost local delta means
        // permanent divergence, not just a skipped frame. Leaving the cursor put
        // means the next flush re-attempts the same range.
        let delta = match self.doc.export(ExportMode::updates(&self.last_exported_vv)) {
            Ok(delta) => delta,
            Err(e) => {
                tracing::error!("[Logic] flush_delta export failed, delta retained: {e:?}");
                return None;
            }
        };
        self.last_exported_vv = current;
        tracing::info!("[Logic] flush_delta -> {} bytes of CRDT ops", delta.len());
        Some(ambre_core::Payload::<ambre_core::DeltaBytes>::new(delta))
    }

    /// The sheet the view of this workbook shows.
    #[must_use]
    pub fn shown_sheet(&self) -> &Id<Sheet> {
        &self.active_sheet
    }

    /// Take the number of the last window the view of `shown` asked for. This
    /// state replaces that one under the same view (`AUTHOR-055`).
    pub fn follow_view(&mut self, shown: &Self) {
        self.served_version = shown.served_version;
    }

    /// Write under the session identity Sync issued for this workbook
    /// (`AUTHOR-002`), and write its registry entry first (`AUTHOR-009`).
    ///
    /// The export cursor moves past everything the workbook held before. Those
    /// operations are not this session's to send (`AUTHOR-008`). The entry is
    /// written now, before any edit opens an undo group it would split. `false`
    /// when the CRDT engine refused the identity, and then nothing changed.
    pub fn adopt_session(
        &mut self,
        peer: ambre_core::PeerId,
        entry: ambre_core::PeerEntry,
    ) -> bool {
        self.doc.commit();
        if let Err(e) = self.doc.set_peer_id(peer.get()) {
            tracing::error!("[Logic] the session identity was refused: {e:?}");
            return false;
        }
        // A step names the work of the identity before: the undo manager
        // forgot its stacks on a new identity too.
        self.clear_history();
        self.last_exported_vv = self.doc.oplog_vv();
        self.entry_end = write_entry(&self.doc, peer, &entry);
        true
    }

    /// Apply a remote CRDT delta and return display events.
    ///
    /// `payload` is the raw (decrypted) Loro binary update forwarded by the Sync
    /// thread (a peer's edit, or our own history replayed on open). It takes
    /// the path of [`apply_remote_batch`](Self::apply_remote_batch), as a batch
    /// of one.
    pub fn apply_remote(
        &mut self,
        payload: &ambre_core::Payload<ambre_core::DeltaBytes>,
    ) -> Vec<TrameEvent> {
        self.merge_and_carry(&[LoroPayloadRef::Delta(payload)], MergeOrigin::Delta)
    }

    /// A snapshot the relay serves, merged once the schema gate passed it
    /// (`SCHEMA-006`). A newer document is refused, an older one is migrated,
    /// and a refusal leaves this one as it was (`SCHEMA-012`).
    ///
    /// # Errors
    /// Every refusal of the schema gate.
    pub fn apply_served_snapshot(
        &mut self,
        payload: &ambre_core::Payload<ambre_core::SnapshotBytes>,
    ) -> Result<Vec<TrameEvent>, SchemaError> {
        let payload = document::schema::gate(payload)?;
        Ok(self.apply_remote_snapshot(&payload))
    }

    /// Merge a snapshot of this build the way [`apply_remote`](Self::apply_remote)
    /// merges a delta. It runs no schema gate: a snapshot of the relay goes
    /// through [`apply_served_snapshot`](Self::apply_served_snapshot).
    pub fn apply_remote_snapshot(
        &mut self,
        payload: &ambre_core::Payload<ambre_core::SnapshotBytes>,
    ) -> Vec<TrameEvent> {
        self.import_and_reseed(LoroPayloadRef::Snapshot(payload), MergeOrigin::Snapshot)
    }

    /// The events that draw this workbook whole, and write nothing. They are
    /// the re-fetch of the whole window, the tab strip, the toggles of the
    /// active cell and the undo state. So are the threads, the locale, the
    /// data rules over the selection and the filter views. A view that lost an
    /// event takes them in place of what it missed (`ambre-spec-message-bus.md`, `BUS-042`).
    #[must_use]
    pub fn whole_state(&self) -> Vec<TrameEvent> {
        let mut events: Vec<TrameEvent> = self.lines_now().into_iter().collect();
        events.extend(self.repaint_event(super::repaint::Repaint::Whole));
        events.push(self.sheet_list_event());
        events.push(self.style_state_event());
        events.push(self.sheet_comments());
        events.push(self.locale_state_event());
        events.extend(self.told_floating());
        events.extend(self.told_pivots());
        self.report_selection(&mut events);
        events.push(self.undo_state_event());
        events
    }

    /// Apply a remote ephemeral (presence) payload and return presence events.
    ///
    /// Stubbed until collaborator presence is wired.
    pub fn apply_ephemeral(
        &mut self,
        _payload: &ambre_core::Payload<ambre_core::EphemeralBytes>,
    ) -> Vec<TrameEvent> {
        vec![]
    }

    /// Export the full CRDT state for snapshot compaction. A failed export is
    /// logged, not silently swallowed. The caller persists the returned bytes to
    /// IndexedDB. An empty snapshot from a dropped error would silently wipe the
    /// stored document on the next compaction.
    /// The CRDT document, read-only. A snapshot check compares its history
    /// with a peer's snapshot and never writes (`AUTHOR-018`).
    #[must_use]
    pub fn crdt(&self) -> &loro::LoroDoc {
        &self.doc
    }

    /// The signers of the deltas the document accepted (`AUTHOR-040`).
    #[must_use]
    pub fn signers(&self) -> &ambre_crdt::authored::Signers {
        &self.signers
    }

    /// Record the signer of an accepted delta, before its import runs
    /// (`AUTHOR-040`).
    pub fn admit_signer(
        &mut self,
        peer: ambre_core::PeerId,
        user: Option<ambre_core::id::Id<ambre_core::id::User>>,
        nonce: ambre_core::FixedBytes<ambre_core::SessionNonce>,
    ) {
        self.signers.admit(peer, user, nonce);
    }

    pub fn export_snapshot(&self) -> ambre_core::Payload<ambre_core::SnapshotBytes> {
        ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
            self.doc.export(ExportMode::Snapshot).unwrap_or_else(|e| {
                tracing::error!("[Logic] export_snapshot failed, returning empty snapshot: {e:?}");
                Vec::new()
            }),
        )
    }

    /// Import a full CRDT snapshot (local restore from IndexedDB at startup).
    ///
    /// Imports the persisted Loro state into the live document, and advances the
    /// export cursor so the next edit still produces a correct incremental
    /// delta. It also reseeds the formula engine from the restored cells, so
    /// formula cells evaluate instead of showing their literal source. Returns
    /// no display events: the next viewport request re-renders the restored
    /// grid.
    ///
    /// # Errors
    /// Every failure of the schema gate: a workbook written by a newer client
    /// (`SCHEMA-008`), or a migration the registry cannot run. Bytes the CRDT
    /// engine refuses fail it too. On any of them the workbook is untouched
    /// (`SCHEMA-012`). The gate reads the payload in a scratch document
    /// precisely so a refusal costs the caller nothing.
    ///
    /// The remote-delta path ([`apply_remote`](Self::apply_remote)) carries no
    /// version and applies blind: a delta is not a full-state read, and there is
    /// nothing in it to compare.
    pub fn import_snapshot(
        &mut self,
        payload: &ambre_core::Payload<ambre_core::SnapshotBytes>,
    ) -> Result<Vec<TrameEvent>, SchemaError> {
        // Before a single container is used (`SCHEMA-006`). What comes back is
        // the payload itself at the current version, or a migrated snapshot.
        // A gate that keeps the bytes hands back the payload itself.
        let snapshot = document::schema::gate(payload)?;
        Ok(self.import_and_reseed(LoroPayloadRef::Snapshot(&snapshot), MergeOrigin::Import))
    }

    /// Resolve a sheet name to its stable sheet id (for example `"Sheet1"` -> `"s0"`).
    /// Groundwork for cross-sheet formula references (`Sheet2!A1`). Linear scan
    /// over the `sheets` map -- there are only a handful of sheets.
    pub fn sheet_name_to_id(&self, name: &SheetName) -> Option<Id<Sheet>> {
        let key = name.key();
        self.sheet_names()
            .into_iter()
            .find_map(|(id, n)| (n.key() == key).then_some(id))
    }

    /// Shared import path for both a local snapshot restore and a remote delta.
    /// It merges the Loro bytes and advances the export cursor past the imported
    /// ops, so they are not re-broadcast. It then reseeds the formula engine
    /// from the resulting cell values and emits a `DataReset` so the UI
    /// re-fetches its viewport. The original request may predate this import and
    /// show an empty grid.
    pub(super) fn import_and_reseed(
        &mut self,
        payload: LoroPayloadRef<'_>,
        origin: MergeOrigin,
    ) -> Vec<TrameEvent> {
        let order = self.sheet_order_ids();
        self.before_merge();
        if !self.merge_payload(payload, origin) {
            return Vec::new();
        }
        let mut events = self.reseed_after_merge(origin, &order);
        // A load names the locale to the view (`LOCALE-021`).
        events.push(self.locale_state_event());
        self.report_selection(&mut events);
        self.follow_pivots(&mut events, super::pivot::After::Other);
        self.tell_floating(&mut events);
        self.tell_names(&mut events);
        self.tell_lines_moved(&mut events);
        events
    }

    /// Apply a batch of decrypted remote deltas as a SINGLE merge, so the UI
    /// sees one `DataReset` instead of one per delta. A server history replay
    /// on (re)open arrives as N sequenced updates. Delivering them one by one
    /// re-fetches and repaints the grid N times. A cell that only appears in the
    /// last delta visibly flickers in from blank. Merging the whole batch first,
    /// then refreshing once, renders the final state in a single repaint. A
    /// no-op (no display events) if nothing imported.
    ///
    /// The engine is carried by what the batch wrote (`TRAME-282`), or
    /// reseeded when the carried path cannot follow it
    /// (`carries`).
    pub fn apply_remote_batch(
        &mut self,
        payloads: &[ambre_core::Payload<ambre_core::DeltaBytes>],
    ) -> Vec<TrameEvent> {
        let payloads: Vec<LoroPayloadRef<'_>> =
            payloads.iter().map(LoroPayloadRef::Delta).collect();
        self.merge_and_carry(&payloads, MergeOrigin::Batch)
    }

    /// Merge `payloads`, then carry the engine by what they wrote, or reseed
    /// it. The note of an earlier import is dropped first, so only this batch
    /// is read.
    fn merge_and_carry(
        &mut self,
        payloads: &[LoroPayloadRef<'_>],
        origin: MergeOrigin,
    ) -> Vec<TrameEvent> {
        let order = self.sheet_order_ids();
        let locale = self.document_locale();
        let hidden = self.hidden_rows.clone();
        drop(self.take_imported());
        // The batch names the cells it changed, and nothing before it.
        self.engine.changed.clear();
        let mut merged_any = false;
        for payload in payloads {
            merged_any |= self.merge_payload(*payload, origin);
        }
        if !merged_any {
            return Vec::new();
        }
        let imported = self.take_imported();
        let threads = self.moves_threads(&imported);
        let written = imported.cells_of(&self.active_sheet);
        // A line a peer inserts, deletes or moves takes the ranges of the
        // rules along, and the columns the filter views name.
        let lines = imported.lines_of(&self.active_sheet);
        let rules_moved = lines == remote::Lines::Moved || imported.rules_of(&self.active_sheet);
        let views_moved = imported.views_of(&self.active_sheet);
        let carries = self.carries(&imported);
        if lines == remote::Lines::Moved || !carries {
            self.before_merge();
        }
        let mut events = if carries {
            tracing::info!("[Logic] {origin} merged, carried");
            self.carry_after_merge(&imported)
        } else {
            self.reseed_after_merge(origin, &order)
        };
        // A peer's locale reformats every cell this reader sees, written or
        // not (`LOCALE-008`).
        if self.document_locale() != locale {
            events.push(self.locale_state_event());
            events.push(TrameEvent::DataReset);
        }
        // A peer's thread, or a peer's move of a commented line, reaches the
        // view with the batch (`TRAME-UI-223`).
        if threads {
            events.push(self.sheet_comments_event());
        }
        // A peer's write stays applied whatever local rule it breaks, and
        // the reader is told (`TRAME-FEAT-022`, `TRAME-FEAT-050`).
        events.extend(self.remote_validation_warning(&written));
        events.extend(self.remote_protection_warning(&written));
        // A peer's rule change reaches the panel (`TRAME-FEAT-093`).
        if rules_moved {
            events.push(self.data_rules_event());
        }
        // A peer's write re-tests the view this reader is in (`TRAME-FEAT-088`).
        // A row it hides or shows moves every row below it.
        if !written.is_empty() {
            self.overlay_filter_view();
        }
        // A member's save, rename or delete of a view reaches the panel. A
        // view this reader had open and lost shows the shared filter
        // (`TRAME-FEAT-099`).
        if views_moved {
            events.extend(self.filter_views_moved());
        } else if lines == remote::Lines::Moved {
            events.push(self.filter_view_list(&self.active_sheet));
        }
        if self.hidden_rows != hidden && !events.iter().any(|e| matches!(e, TrameEvent::DataReset))
        {
            events.push(TrameEvent::DataReset);
        }
        self.report_selection(&mut events);
        self.follow_pivots(&mut events, super::pivot::After::Other);
        self.tell_floating(&mut events);
        self.tell_names(&mut events);
        self.tell_lines_moved(&mut events);
        events
    }

    /// Merge one decrypted Loro payload into the live document, returning whether
    /// it actually imported (non-empty and accepted). Does NOT reseed: callers
    /// batch the reseed over one or many merges via [`reseed_after_merge`].
    fn merge_payload(&mut self, payload: LoroPayloadRef<'_>, origin: MergeOrigin) -> bool {
        let payload = payload.as_bytes();
        if payload.is_empty() {
            return false;
        }
        if let Err(e) = self.doc.import(payload) {
            tracing::warn!("[Logic] {origin} import failed: {e:?}");
            return false;
        }
        true
    }

    /// Rebuild every derived cache from the merged document and emit the
    /// `DataReset` (+ sheet list, style state, conflicts) the UI needs to repaint.
    /// Shared tail of the single-delta [`import_and_reseed`] and the batched
    /// [`apply_remote_batch`] / quarantine-release paths. `order` is the tab
    /// order before the merge, which a deleted active sheet falls back from.
    pub(super) fn reseed_after_merge(
        &mut self,
        origin: MergeOrigin,
        order: &[Id<Sheet>],
    ) -> Vec<TrameEvent> {
        // The whole state is read again, so what the import wrote is not.
        drop(self.take_imported());
        // A peer may have deleted or hidden the sheet this reader is on
        // (`TRAME-075`, `TRAME-346`).
        // Leave it before any cache is rebuilt from it.
        self.leave_an_unshown_sheet(order);
        // Rebuild the position <-> id cache first: the merged doc may carry rows
        // or columns this cache does not yet know about. Both the engine reseed
        // and the formatting reseed below resolve cell keys through it.
        self.rebuild_index();
        self.after_merge();
        let cells_map = self.sheet_map(SheetRoot::Cells, &self.active_sheet);
        let cell_count = match cells_map.get_value() {
            LoroValue::Map(cells) => cells.len(),
            _ => 0,
        };
        tracing::info!("[Logic] {origin} merged, {cell_count} cell(s) now present");
        self.adopt_imported_cursor();
        // Rebuild the merge cache (and re-evaluate masking) before the engine
        // reseed so masked cells are excluded; conflict events ride along below.
        let conflicts = self.rebuild_merges();
        // Reseed the formula engine from the resulting cell values, mapping each
        // stable key pair back to its grid position via the rebuilt index. A
        // merge may have moved cells under their stable keys, so reset first.
        self.reseed_engine();
        // Rebuild bold/italic + rich styles from the merged `cellstyle_{sheet}` map.
        self.reseed_styles();
        // Rebuild the column-width / row-height caches from the merged metric maps.
        self.reseed_metrics();
        // Adopt the (possibly remote) hidden-row set directly. A peer's filter
        // arrives as `filter_hidden_{sheet}` ops and is applied without recompute
        // (`trame-shared-filter` -- only the filter author recomputes).
        self.rebuild_filter();
        self.engine.changed.clear();
        self.merge_events(conflicts, super::repaint::Repaint::Whole)
    }

    /// Advance the export cursor past the imported ops, keeping this peer's
    /// own entry.
    pub(super) fn adopt_imported_cursor(&mut self) {
        // Advance the cursor to include the imported ops: we did not author
        // them, or already persisted them. The next `flush_delta` must not
        // export them back. BUT preserve our own peer's cursor.
        //
        // A freshly constructed doc (every reopen mints a new random PeerID)
        // commits local genesis ops in `new()` that have never been broadcast.
        // The first import on a reopen runs before any flush. Swallowing those
        // here would make a later edit's delta causally depend on ops no other
        // peer has. That is a dangling dependency that silently drops the edit
        // on the next reopen. Keeping our prior cursor re-exports our own
        // un-broadcast ops with the next flush; for already-flushed peers it is
        // a no-op (the cursor already matches).
        let our_peer = self.doc.peer_id();
        let prior_ours = self.last_exported_vv.get(&our_peer).copied();
        self.last_exported_vv = self.doc.oplog_vv();
        match prior_ours {
            Some(counter) => {
                self.last_exported_vv.insert(our_peer, counter);
            }
            None => {
                self.last_exported_vv.remove(&our_peer);
            }
        }
    }

    /// The events every merge answers with, whatever path it took. They are
    /// the re-fetch, the tab strip, the toggles of the active cell, the merge
    /// conflicts, the open session's cell and the undecodable notice.
    pub(super) fn merge_events(
        &mut self,
        conflicts: Vec<TrameEvent>,
        repaint: super::repaint::Repaint,
    ) -> Vec<TrameEvent> {
        // One repaint per batch: the whole window after a reseed, the cells
        // the batch changed otherwise (`TRAME-167`). Refresh the toolbar /
        // context-menu toggles for the active cell: after a reload its
        // formatting is only known once the `format` map is restored.
        let repaint = self.repaint_with_heights(repaint);
        let mut events: Vec<TrameEvent> = self.repaint_event(repaint).into_iter().collect();
        events.push(self.sheet_list_event());
        events.push(self.style_state_event());
        events.extend(conflicts);
        // The open session's cell, deleted by the merge (`TRAME-UI-176`).
        events.extend(self.drop_gone_edit());
        // A register the reseed could not decode is reported here rather than at
        // each import site. This is the one body every full-state read and every
        // remote delta passes through (`SCHEMA-003`).
        events.extend(self.undecodable_notice());
        events
    }

    /// The schema version this workbook carries (`SCHEMA-004`), for a report rather
    /// than for a decision. The fixture manifest records the version its artefact
    /// was written at.
    ///
    /// A register this build cannot read comes back as
    /// [`SCHEMA_VERSION_ABSENT`](ambre_core::schema::SCHEMA_VERSION_ABSENT) here.
    /// Every path that *decides* anything goes through `document::schema::gate`, which
    /// refuses it instead (`SCHEMA-013`). This one is called on a document the
    /// caller just generated, where the case cannot arise.
    #[must_use]
    pub fn schema_version(&self) -> ambre_core::Version<ambre_core::schema::Schema> {
        document::schema::read_version(&self.doc)
            .unwrap_or(ambre_core::schema::SCHEMA_VERSION_ABSENT)
    }

    /// Record that a register could not be decoded (`SCHEMA-003`).
    ///
    /// An **empty** register is not a failure: a cell with no formatting carries
    /// no bytes. Only a non-empty blob the decoder refuses is a record this
    /// build cannot read.
    pub(super) fn note_undecodable(&self, register: &loro::LoroBinaryValue) {
        if !register.is_empty() {
            self.undecodable.set(true);
        }
    }

    /// Record that a cell key or a line element could not be read, as a
    /// crafted peer's non-canonical key cannot (`SCHEMA-003`).
    pub(super) fn note_unreadable_key(&self) {
        self.undecodable.set(true);
    }

    /// Record an index build that skipped a line element (`SCHEMA-003`).
    pub(super) fn note_index_read(&self, index: &SheetIndex) {
        if index.read() == crate::logic::document::LineRead::Skipped {
            self.note_unreadable_key();
        }
    }

    /// Drain the flag into the one event that carries it to the user, or nothing
    /// when every register read cleanly (`SCHEMA-003`).
    ///
    /// Drained rather than read so the notice is raised once per import instead
    /// of once per reseed.
    fn undecodable_notice(&mut self) -> Option<TrameEvent> {
        self.undecodable
            .replace(false)
            .then_some(TrameEvent::UndecodableRecords)
    }
}
