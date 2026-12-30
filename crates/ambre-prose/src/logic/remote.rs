//! The remote and persistence paths: an update or a snapshot of another
//! peer in, a snapshot out, and the schema version the document carries
//! (`features/ambre-spec-prose-engine.md`).

use super::catchup;
use super::state::ProseState;
use crate::message::ProseEvent;
use crate::{logic::document, logic::document::schema};
use ambre_core::schema::SchemaError;
use loro::{ExportMode, LoroDoc};

impl ProseState {
    // -- remote and persistence --------------------------------------------

    /// Apply a remote delta, routed here by document id.
    ///
    /// The confirmed-change event carries the payload that arrived, never a
    /// re-export of the current state (`PROSE-048`). A re-export after a local
    /// edit is a different set of operations from the one that came in. Nothing
    /// is re-broadcast (`SYNC-101`): the method answers display events alone.
    pub fn apply_remote(
        &mut self,
        payload: &ambre_core::Payload<ambre_core::DeltaBytes>,
    ) -> Vec<ProseEvent> {
        self.import_remote(ambre_core::LoroPayloadRef::Delta(payload), None)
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
    ) -> Result<Vec<ProseEvent>, SchemaError> {
        let payload = schema::gate(payload)?;
        // Every build of one version writes the same paragraph on opening, and
        // a document of an older one brings its own beside it.
        let grown = self.grown_beside(&payload);
        Ok(self.import_remote(ambre_core::LoroPayloadRef::Snapshot(&payload), grown))
    }

    /// The paragraph this build grew on opening, when it is still empty, still
    /// the only root, and `payload` does not carry it.
    fn grown_beside(
        &self,
        payload: &ambre_core::Payload<ambre_core::SnapshotBytes>,
    ) -> Option<loro::TreeID> {
        let carried = LoroDoc::decode_import_blob_meta(payload.as_bytes(), false)
            .map(|meta| meta.partial_end_vv)
            .unwrap_or_default();
        let tree = document::blocks(&self.doc);
        let roots = document::roots(&tree);
        let [root] = roots[..] else {
            return None;
        };
        (document::grown_empty_roots(&self.doc, &tree) == roots && !carried.includes_id(root.id()))
            .then_some(root)
    }

    /// Merge a snapshot of this build the way [`apply_remote`](Self::apply_remote)
    /// merges a delta. It runs no schema gate: a snapshot of the relay goes
    /// through [`apply_served_snapshot`](Self::apply_served_snapshot).
    pub fn apply_remote_snapshot(
        &mut self,
        payload: &ambre_core::Payload<ambre_core::SnapshotBytes>,
    ) -> Vec<ProseEvent> {
        self.import_remote(ambre_core::LoroPayloadRef::Snapshot(payload), None)
    }

    /// The path [`apply_remote`](Self::apply_remote) and
    /// [`apply_remote_snapshot`](Self::apply_remote_snapshot) share: the CRDT
    /// engine imports a delta and a snapshot alike. `grown` is a paragraph the
    /// payload replaces.
    fn import_remote(
        &mut self,
        payload: ambre_core::LoroPayloadRef<'_>,
        grown: Option<loro::TreeID>,
    ) -> Vec<ProseEvent> {
        let known = self.doc.oplog_vv();
        let before = self.doc.state_frontiers();
        if let Err(e) = self.doc.import(payload.as_bytes()) {
            tracing::warn!("Prose: a remote change could not be applied: {e:?}");
            return vec![Self::err_remote()];
        }
        // The relay echoes this peer's own changes back. An import that brought
        // no operation changed nothing, so it answers nothing: no repaint, no
        // layout, no save.
        if self.doc.oplog_vv() == known {
            return Vec::new();
        }
        self.absorb_imported();
        // Past the export cursor, so the write travels: a later edit of this
        // session depends on it.
        if let Some(root) = grown {
            if let Err(e) = document::blocks(&self.doc).delete(root) {
                tracing::warn!("Prose: the scaffolding paragraph could not be dropped: {e:?}");
            }
            self.doc.commit_with(
                loro::CommitOptions::new().origin(ambre_core::crdt::CommitOrigin::Load.as_str()),
            );
        }
        let mut events = vec![ProseEvent::DocUpdated {
            payload: payload.to_payload(),
        }];
        events.extend(self.validate_tables());
        if self.may_need_repair() {
            events.extend(self.regrow_root());
        }
        // The repair is a write of this peer's own, so it needs a commit. The
        // next local command flushes it to the other peers.
        self.doc.commit();
        events.extend(self.text_changed(catchup::ChangeSource::Import, Some(&before)));
        self.follow_peers(&mut events);
        events.extend(self.reread_shown_style());
        events
    }

    /// Apply a batch of remote deltas -- a relay's history replay on open -- as
    /// one import sweep.
    ///
    /// It mirrors [`apply_remote`](Self::apply_remote) and answers one confirmed
    /// change per delta that landed, so the view repaints once. A delta the
    /// engine refuses is skipped and the batch reports the failure rather than
    /// answering success.
    pub fn apply_remote_batch(
        &mut self,
        payloads: &[ambre_core::Payload<ambre_core::DeltaBytes>],
    ) -> Vec<ProseEvent> {
        if payloads.is_empty() {
            return Vec::new();
        }
        let before = self.doc.state_frontiers();
        let mut events = Vec::new();
        let mut any_failed = false;
        for payload in payloads {
            match self.doc.import(payload.as_bytes()) {
                Ok(_) => events.push(ProseEvent::DocUpdated {
                    payload: ambre_core::LoroPayload::Delta(payload.clone()),
                }),
                Err(e) => {
                    tracing::warn!("Prose: a remote change in a batch failed: {e:?}");
                    any_failed = true;
                }
            }
        }
        if events.is_empty() {
            return vec![Self::err_remote()];
        }
        self.absorb_imported();
        events.extend(self.validate_tables());
        if self.may_need_repair() {
            events.extend(self.regrow_root());
        }
        self.doc.commit();
        events.extend(self.text_changed(catchup::ChangeSource::Import, Some(&before)));
        self.follow_peers(&mut events);
        events.extend(self.reread_shown_style());
        if any_failed {
            events.push(Self::err_remote());
        }
        events
    }

    /// The whole document as the CRDT's own bytes, and nothing else: no layout,
    /// no cache, no session state (`PROSE-053`).
    ///
    /// It reads through `&self` and advances no cursor (`PROSE-054`).
    #[must_use]
    pub fn export_snapshot(&self) -> ambre_core::Payload<ambre_core::SnapshotBytes> {
        ambre_core::Payload::<ambre_core::SnapshotBytes>::new(
            self.doc.export(ExportMode::Snapshot).unwrap_or_default(),
        )
    }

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

    /// The lists that read their authors through the signers, drawn again
    /// once the Sync worker vouched for more of them (`AUTHOR-043`).
    #[must_use]
    pub fn authored_lists(&self) -> Vec<ProseEvent> {
        vec![
            ProseEvent::CommentsUpdated {
                threads: self.comments(),
            },
            self.suggestions_event(),
        ]
    }

    /// The resolution of each PeerID of the document to its user
    /// (`AUTHOR-039`).
    pub(crate) fn binder(&self) -> ambre_crdt::authored::Binder<'_> {
        ambre_crdt::authored::Binder::new(
            &self.doc,
            self.my_user_id,
            &self.signers,
            &self.container_writers,
        )
    }

    /// Take in a whole document (`PROSE-055`).
    ///
    /// The schema gate runs first, on a scratch document, so a refused read
    /// leaves this one exactly as it was (`SCHEMA-012`, `PROSE-097`). Importing
    /// produces no delta (`PROSE-056`): the method answers display events, and
    /// the export cursor absorbs what arrived.
    ///
    /// # Errors
    /// Every failure of the schema gate: a document a newer client wrote, a
    /// migration the registry cannot run, or bytes the CRDT engine refuses.
    pub fn import_snapshot(
        &mut self,
        payload: &ambre_core::Payload<ambre_core::SnapshotBytes>,
    ) -> Result<Vec<ProseEvent>, SchemaError> {
        self.import_gated(schema::gate(payload)?)
    }

    /// Take in a snapshot the schema gate passed.
    pub(super) fn import_gated(
        &mut self,
        payload: std::borrow::Cow<'_, ambre_core::Payload<ambre_core::SnapshotBytes>>,
    ) -> Result<Vec<ProseEvent>, SchemaError> {
        // A snapshot replaces the document whole (`PROSE-055`), so this peer's
        // own scaffolding must not survive it. The paragraph it grew on opening
        // is dropped when it is still empty and still the only root: what
        // arrives brings its own. Every other block stays, because a snapshot
        // merges rather than overwrites and losing a local edit is the worse
        // answer. A paragraph the payload carries is not this peer's: it is
        // the shared scaffolding, the author's own (`PROSE-129`).
        if let Some(root) = self.grown_beside(&payload)
            && let Err(e) = document::blocks(&self.doc).delete(root)
        {
            tracing::warn!("Prose: the scaffolding paragraph could not be dropped: {e:?}");
        }
        self.doc.commit_with(
            loro::CommitOptions::new().origin(ambre_core::crdt::CommitOrigin::Load.as_str()),
        );
        if let Err(e) = self.doc.import(payload.as_bytes()) {
            tracing::warn!("Prose: the snapshot import failed: {e:?}");
            return Err(SchemaError::PayloadRejected);
        }
        // The operations that arrived are not ours to broadcast: the next local
        // edit would otherwise send the whole imported history back out
        // (`PROSE-056`).
        self.absorb_imported();
        // A whole document arrived: the layout is dropped and the next call
        // to [`paginate`](Self::paginate) recomputes it whole (`PROSE-082`).
        self.paginator = None;
        self.flow = None;
        // An imported document carries containers this build has not configured
        // yet: the mark registry and the tree's ordering are settings, not
        // content.
        Self::prepare(&self.doc);
        let mut events = vec![ProseEvent::DocUpdated {
            payload: ambre_core::LoroPayload::Snapshot(payload.into_owned()),
        }];
        events.extend(self.validate_tables());
        events.extend(self.regrow_root());
        self.doc.commit();
        // A whole document is no run of edits: the layout it brings is the
        // answer, and the moves it recorded go nowhere.
        drop(self.touched.take_moves());
        self.follow_peers(&mut events);
        Ok(events)
    }

    /// The schema version this document carries (`SCHEMA-004`), for a report
    /// rather than for a decision. Every path that decides goes through the
    /// gate, which refuses an unreadable register instead.
    #[must_use]
    pub fn schema_version(&self) -> ambre_core::Version<ambre_core::schema::Schema> {
        schema::read_version(&self.doc).unwrap_or(ambre_core::schema::SCHEMA_VERSION_ABSENT)
    }

    // -- pictures ----------------------------------------------------------

    /// Mint an image block that stores `stored` as its address, for a test
    /// that binds the answer rather than the gesture. Any text, as a peer may
    /// write one.
    #[cfg(test)]
    pub(super) fn image_for_test(&mut self, stored: &str) -> Option<crate::message::BlockId> {
        let id = document::create_block(&self.doc, None, crate::message::BlockType::Image)?;
        let tree = document::blocks(&self.doc);
        let node = document::node_of(&tree, &id)?;
        let attrs = document::attrs_at(&node)?;
        attrs.insert(document::AttrKey::ContentHash, stored).ok()?;
        self.doc.commit();
        Some(crate::logic::outcome::block_id(id))
    }
}
