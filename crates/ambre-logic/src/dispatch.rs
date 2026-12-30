// ambre-logic/src/dispatch.rs
// ============================================================================
// The two inbound dispatchers:
//   - `handle_logic_command`: UI Thread -> Logic (content, control, service).
//   - `handle_logic_event`:  Sync -> Logic (real-time push, service responses).
// Both are pure Rust (no wasm glue). The whole routing layer is therefore
// exercised on the host by the `tests` module at the bottom, with test link
// queues.
// ============================================================================

// layout-exception: the one file of the Logic runtime that may route to Murmure
// (`ARCH-121`, the Logic routes of the primitive gate). The two dispatchers and
// the routing helpers above them each reach Murmure's runtime, so none can move.

use super::*;
use ambre_murmure::logic::runtime::{Effect, Runtime, StoreWrite};

/// Murmure's runtime, as the Logic runtime holds it. A channel spans several
/// documents, so Murmure keeps its own state in its crate, and this dispatch
/// alone routes to it (`ARCH-121`).
#[derive(Default)]
pub(crate) struct Murmure {
    runtime: Runtime<AppEvent>,
}

impl LogicState {
    /// Run one handler of the Murmure runtime, then fan out what it owes the
    /// other threads, in the order it owes it (`BUS-010`).
    pub(crate) fn route<T>(&mut self, handler: impl FnOnce(&mut Runtime<AppEvent>) -> T) -> T {
        let answer = handler(&mut self.murmure.runtime);
        self.fan_out();
        answer
    }

    /// The relay said what became of `document_id`, which may be a channel or a
    /// space. A restored document held here is neither.
    pub(crate) fn channel_trash(
        &mut self,
        document_id: Id<Document>,
        state: ambre_bus::TrashState,
    ) {
        if state != ambre_bus::TrashState::Restored {
            self.route(|m| m.document_trashed(document_id));
        } else if !self.docs.contains_key(&document_id) {
            self.route(|m| m.document_restored());
        }
    }

    /// Hand each effect the Murmure runtime owes to its thread. Kept out of
    /// line: every call site of [`Self::route`] shares one copy, so the
    /// routing adds no code per handler to the Main instance.
    #[inline(never)]
    fn fan_out(&mut self) {
        for effect in self.murmure.runtime.take_outcome() {
            match effect {
                Effect::Ui(event) => self.send_to_ui(event),
                // A picture loses the place, the device and the dates its file
                // holds before it is sealed (the Murmure attachments spec). A
                // file that does not read as a picture leaves whole.
                Effect::Sync(SyncCommand::Rest {
                    id,
                    cmd: RestCommand::UploadMedia { document_id, data },
                }) => {
                    use ambre_prose::logic::document::{picture, webp};
                    let bare = picture::stripped(&data).ok();
                    let data = bare.or_else(|| webp::stripped(&data)).unwrap_or(data);
                    self.send_to_sync(SyncCommand::Rest {
                        id,
                        cmd: RestCommand::UploadMedia { document_id, data },
                    });
                }
                Effect::Sync(command) => self.send_to_sync(command),
                Effect::Store(document_id, write) => {
                    let write = match write {
                        StoreWrite::Snapshot(copy) => PersistWrite::Snapshot(copy),
                        StoreWrite::Hidden => PersistWrite::Hidden,
                        StoreWrite::ReadBack => PersistWrite::ReadBack {
                            doc_type: DocType::Murmure,
                        },
                        StoreWrite::Erase => PersistWrite::Erase,
                    };
                    self.send_to_persist(document_id, write);
                }
                Effect::Preview {
                    channel_id,
                    document_id,
                    media_ref,
                } => self.show_picture(channel_id, document_id, media_ref),
            }
        }
    }

    /// The Murmure runtime, for a test that reads its state.
    #[cfg(test)]
    pub(crate) fn rt(&self) -> &Runtime<AppEvent> {
        &self.murmure.runtime
    }

    /// The Murmure runtime, for a test that plants a state.
    #[cfg(test)]
    pub(crate) fn rt_mut(&mut self) -> &mut Runtime<AppEvent> {
        &mut self.murmure.runtime
    }

    /// Show the view of `channel_id` the preview of `media_ref`, or none.
    pub(crate) fn send_picture(
        &self,
        channel_id: Id<Channel>,
        media_ref: ambre_core::Validated<ambre_bus::ContentHash>,
        preview: Option<pictures::Preview>,
    ) {
        let picture = preview.map(|preview| ambre_murmure::message::Picture {
            size: preview.size,
            frames: preview
                .frames
                .into_iter()
                .map(|frame| ambre_murmure::message::PictureFrame {
                    pixels: frame.pixels,
                    delay: frame.delay,
                })
                .collect(),
        });
        self.send_to_ui(UiEvent::Channel {
            channel_id,
            event: ambre_murmure::message::MurmureEvent::Picture { media_ref, picture },
        });
    }

    /// Note the session identity Sync issued for a document no entry of
    /// `docs` holds: a channel or a space document (`AUTHOR-002`).
    pub(crate) fn murmure_session(
        &mut self,
        document_id: Id<Document>,
        peer: ambre_core::PeerId,
        entry: ambre_core::PeerEntry,
    ) {
        self.route(|m| m.adopt_murmure_session(document_id, peer, entry));
    }

    /// Whether no other session of the space that holds `document_id` holds
    /// `peer` (`AUTHOR-033`). A document no open space holds reads as
    /// unclaimed: no registry of this thread names its PeerIDs.
    pub(crate) fn murmure_peer_unclaimed(
        &mut self,
        document_id: Id<Document>,
        peer: ambre_core::PeerId,
        nonce: &ambre_core::FixedBytes<ambre_core::SessionNonce>,
    ) -> bool {
        self.route(|m| m.space_peer_unclaimed(document_id, peer, nonce))
    }

    /// Apply signed deltas to the channel that holds `document_id`. Returns
    /// `false` when no open or opening channel holds it.
    pub(crate) fn murmure_signed(
        &mut self,
        document_id: Id<Document>,
        deltas: &[SignedDelta],
    ) -> bool {
        self.route(|m| m.apply_channel_signed(document_id, deltas))
    }

    /// Hand signed deltas, with their signers, to the space that holds
    /// `document_id`. An opening space keeps them (`AUTHOR-037`), and an open
    /// one checks each operation before import. Returns `false` when no
    /// space holds it.
    pub(crate) fn murmure_space_signed(
        &mut self,
        document_id: Id<Document>,
        deltas: &[SignedDelta],
    ) -> bool {
        self.route(|m| m.space_signed(document_id, deltas))
    }

    /// Apply a trusted payload the relay placed at `seq` to the channel or
    /// the space that holds `document_id`. Returns `false` when neither does.
    pub(crate) fn murmure_remote(
        &mut self,
        document_id: Id<Document>,
        seq: Seq<Relay>,
        payload: ambre_core::LoroPayloadRef<'_>,
    ) -> bool {
        let order = match payload {
            ambre_core::LoroPayloadRef::Delta(_) => ambre_murmure::Order::Update(seq),
            ambre_core::LoroPayloadRef::Snapshot(_) => ambre_murmure::Order::Snapshot(seq),
        };
        self.route(|m| {
            m.apply_channel_remote(document_id, &[(Some(order), payload)])
                || m.apply_space_remote(document_id, &[payload])
        })
    }

    /// Apply a replay of deltas to the space that holds `document_id`.
    /// Returns `false` when no open space holds it.
    pub(crate) fn murmure_replay(
        &mut self,
        document_id: Id<Document>,
        payloads: &[ambre_core::LoroPayloadRef<'_>],
    ) -> bool {
        self.route(|m| m.apply_space_remote(document_id, payloads))
    }

    /// Check a snapshot of a document this thread does not hold itself. A
    /// document Murmure holds neither is unchecked (`AUTHOR-050`).
    pub(crate) fn murmure_check_snapshot(
        &mut self,
        document_id: Id<Document>,
        covered: Seq<Relay>,
        payload: &ambre_core::Payload<ambre_core::SnapshotBytes>,
        purpose: SnapshotPurpose,
    ) -> ambre_bus::SnapshotVerdict {
        self.route(|m| m.check_murmure_snapshot(document_id, covered, payload, purpose))
    }

    /// Note a snapshot the relay served for a channel or a space document.
    pub(crate) fn murmure_snapshot_served(
        &mut self,
        document_id: Id<Document>,
        covered: Seq<Relay>,
        payload: &ambre_core::Payload<ambre_core::SnapshotBytes>,
    ) {
        self.route(|m| m.note_murmure_snapshot(document_id, covered, payload));
    }

    /// Note the relay's number of a delta for a channel or a space document.
    pub(crate) fn murmure_seq(
        &mut self,
        document_id: Id<Document>,
        seq: Seq<Relay>,
        payload: Option<&ambre_core::Payload<ambre_core::DeltaBytes>>,
    ) {
        self.route(|m| m.record_channel_seq(document_id, seq, payload));
    }

    /// Note a delta for a channel or a space document as missing here, since
    /// the directory does not name its signer (`AUTHOR-047`).
    pub(crate) fn murmure_withheld(&mut self, document_id: Id<Document>, delta: &SignedDelta) {
        self.route(|m| m.withhold_delta(document_id, delta));
    }

    // -- Inbound: UI Thread -> Logic --------------------------------------------

    pub(crate) fn handle_logic_command(&mut self, command: LogicCommand) {
        match command {
            // -- P2 -- Content plane --------------------------------------------
            LogicCommand::App {
                document_id,
                command,
            } => {
                self.handle_app_command(document_id, command);
            }
            LogicCommand::LocalStoreFull { document_id, room } => {
                self.store_full(document_id, room);
            }

            // -- Local restore (Main thread, startup) --------------------------
            // Import a locally persisted snapshot into the document's state and
            // forward the resulting viewport events to the UI. Local-only: never
            // forwarded to Sync.
            LogicCommand::RestoreLocalSnapshot {
                document_id,
                doc_type,
                snapshot,
                deltas,
                sessions,
                read,
            } => {
                // The local copy of the settings document (`SETTINGS-035`).
                if doc_type == DocType::Settings && self.is_settings(document_id) {
                    self.settings_restored(snapshot.as_ref(), &deltas, sessions);
                    return;
                }
                // The local copy a reopening channel asked for.
                if doc_type == DocType::Murmure && self.route(|m| m.reads_channel_copy(document_id))
                {
                    self.route(|m| m.channel_copy_landed(document_id, snapshot, &deltas));
                    return;
                }
                let Some(HeldRestore { snapshot, deltas }) = self.take_late_copy(
                    document_id,
                    doc_type,
                    read,
                    HeldRestore { snapshot, deltas },
                ) else {
                    return;
                };
                // The page says it cannot open the document (`RESID-054`).
                let Some(HeldRestore { snapshot, deltas }) =
                    self.reopen_closed(document_id, HeldRestore { snapshot, deltas })
                else {
                    return;
                };
                // The local copy a reopen asked for (`RESID-010`).
                if let Some(horizon) = self
                    .docs
                    .get_mut(&document_id)
                    .and_then(|doc| doc.restoring.take())
                {
                    self.reopen_from_store(
                        document_id,
                        doc_type,
                        horizon,
                        HeldRestore { snapshot, deltas },
                        sessions,
                    );
                    return;
                }
                // Order-independent: the boot-time local restore and the route
                // poll's `OpenDocument` race on startup. If the restore arrives
                // first, materialise the live document here so the snapshot is
                // never dropped. A later `OpenDocument` finds the slot occupied
                // and reuses it.
                if !self.docs.contains_key(&document_id)
                    && let Some(state) = self.fresh_state(document_id, doc_type)
                {
                    self.docs.insert(document_id, LiveDoc::new(state));
                }
                let Some(doc) = self.docs.get_mut(&document_id) else {
                    tracing::warn!(
                        "Logic: no live document {document_id} to restore snapshot into"
                    );
                    return;
                };
                // A restore can write under the document's PeerID, and nothing
                // written before the session identity can travel (`AUTHOR-008`).
                // It is shown now and kept, and the identity rebuilds the
                // document from it (`AUTHOR-027`).
                if doc.identity.is_none() {
                    doc.held_restores.push(HeldRestore {
                        snapshot: snapshot.clone(),
                        deltas: deltas.clone(),
                    });
                    let _ = self.restore_local(document_id, snapshot, deltas, Restore::Shown);
                } else {
                    let _ = self.restore_local(document_id, snapshot, deltas, Restore::Kept);
                }
                // The sessions that wrote the restored operations, so what they
                // left unsent travels (`AUTHOR-028`).
                self.note_earlier_sessions(document_id, sessions);
                self.check_restored_peers(document_id);
            }

            // -- P3 -- Service plane: forward verbatim, with state hooks --------
            //
            // The whole relayed request/response family collapses to one arm.
            // A few ops also mutate Logic state before forwarding; those are the
            // only special cases (everything else is a pure relay).
            LogicCommand::Rest { id, cmd } => {
                match &cmd {
                    // Drop all document state before logging out so no in-flight
                    // handler can emit further commands against it.
                    RestCommand::Logout => {
                        // The deltas a window holds leave before the
                        // session ends (`SYNC-195`).
                        self.flush_windows();
                        self.settings_signed_out();
                        self.docs.clear();
                        self.evicted.clear();
                        self.reopening.clear();
                        self.store_full.clear();
                        self.route(|m| m.logout());
                        self.locale_seeds.clear();
                        self.creating.clear();
                        self.duplicates.clear();
                        self.unseen.clear();
                        self.discards.clear();
                        // A preview fetch the relay has not answered belongs
                        // to this user (the Murmure engine spec).
                        self.picturing.clear();
                        self.copying.clear();
                        self.owed.clear();
                        self.rest_routes.clear();
                        self.forget_pending_seals(None);
                    }
                    RestCommand::DeleteDocument { document_id } => {
                        self.docs.remove(document_id);
                        self.evicted.remove(document_id);
                        self.owed.remove(document_id);
                        self.rest_routes.retain(|_, d| d != document_id);
                        self.forget_pending_seals(Some(*document_id));
                    }
                    // A revoke on the `meta` of a channel names the documents
                    // its sealed state holds (`SYNC-320`).
                    RestCommand::RevokeFromDocument {
                        document_id,
                        user_id,
                    } if self.route(|m| m.revoke_in_channel(id, *document_id, *user_id)) => {
                        return;
                    }
                    RestCommand::InviteToDocument { .. }
                        if self.route(|m| m.announce_before_invite(id, &cmd)) =>
                    {
                        return;
                    }
                    _ => {}
                }
                self.send_to_sync(SyncCommand::Rest { id, cmd });
            }

            // -- P3 -- Control plane: explicit (no correlatable response) -------
            // The pin is the Sync worker's to check (`SYNC-205`).
            LogicCommand::PinInviter {
                document_id,
                inviter,
            } => self.send_to_sync(SyncCommand::PinInviter {
                document_id,
                inviter,
            }),
            LogicCommand::AccountInviters { pins } => {
                self.send_to_sync(SyncCommand::AccountInviters { pins });
            }
            LogicCommand::DeviceInviters { pins } => self.device_inviters(pins),
            LogicCommand::PinMurmureInviter { inviter } => {
                self.send_to_sync(SyncCommand::PinMurmureInviter { inviter })
            }
            // The kept log is the Sync worker's to hold (`SYNC-290`).
            LogicCommand::KeepLog { document_id, kept } => {
                self.send_to_sync(SyncCommand::KeepLog { document_id, kept });
            }
            LogicCommand::OpenDocument {
                document_id,
                doc_type,
            } => {
                // A view shows it: its local copy stays (`RESID-003`).
                // One a copy opened alone sent its events to no view, so they
                // go again.
                if self.unseen.remove(&document_id) {
                    self.handle_logic_command(LogicCommand::ResendState { document_id });
                }
                self.send_to_persist(document_id, PersistWrite::Shown);
                self.opened_afresh(document_id);
                // A document that left memory reads its local copy back first
                // (`RESID-010`).
                if self.reopen_evicted(document_id, doc_type) {
                    return;
                }
                // Pre-seed the in-memory state so UI edits are routed immediately,
                // before any snapshot/delta arrives (same rationale as the smoke
                // doc). A later RemoteSnapshot reuses the existing state.
                if !self.docs.contains_key(&document_id)
                    && let Some(state) = self.fresh_state(document_id, doc_type)
                {
                    self.docs.insert(document_id, LiveDoc::new(state));
                }
                // A document this reader just created takes their locale, once
                // (`LOCALE-019`). It is an edit, held until the identity.
                self.seed_locale(document_id);
                self.send_to_sync(SyncCommand::OpenDocument {
                    document_id,
                    doc_type,
                    meta: None,
                });
                // An empty Prose document is one blank page, and the view
                // shows it before anything arrives (the Prose pagination spec).
                self.owe_layout(document_id);
            }
            // The launcher's create path: the one place a document takes
            // the defaults of a new document (the Prose page rendering spec).
            LogicCommand::CreateDocument { doc_type } => self.create_document(doc_type),
            LogicCommand::Duplicate {
                id,
                document_id,
                doc_type,
                name,
            } => self.duplicate(id, document_id, doc_type, name),
            LogicCommand::LandFile {
                document_id,
                doc_type,
                payload,
            } => self.land_file(document_id, doc_type, payload),
            LogicCommand::Stored {
                document_id,
                outcome,
            } => self.created(document_id, outcome),
            LogicCommand::CloseDocument { document_id } => {
                // The last edits of the pass are saved before the state goes,
                // so closing a document never loses them (`ARCH-017`). It then
                // leaves memory, and Sync keeps it light (`RESID-001`). A copy
                // that has yet to read it lets it go later.
                if !self.duplicate_reads(document_id) {
                    self.evict(document_id);
                }
            }
            // A view that lost an event reads again (`BUS-041`, `BUS-042`).
            // Its document is resent from what this thread holds, so nothing
            // reaches the relay or the store.
            LogicCommand::ResendState { document_id } => {
                let events = self
                    .docs
                    .get(&document_id)
                    .map(|doc| doc.state.whole_state())
                    .unwrap_or_default();
                for event in events {
                    self.tell_view(document_id, UiEvent::Viewport { document_id, event });
                }
            }
            LogicCommand::Versions {
                document_id,
                command,
            } => self.version_command(document_id, command),
            LogicCommand::OpenChannel { channel_id } => self.route(|m| m.open_channel(channel_id)),
            LogicCommand::CloseChannel { channel_id } => {
                self.route(|m| m.close_channel(channel_id))
            }
            LogicCommand::OpenDirectMessage { draft, now } => {
                self.route(|m| m.open_direct_message(draft, now))
            }
            LogicCommand::InviteToChannel {
                id,
                channel_id,
                invitee,
                now,
            } => self.route(|m| m.invite_to_channel(id, channel_id, invitee, now)),
            LogicCommand::FetchActivity => self.send_to_sync(SyncCommand::FetchActivity),
            LogicCommand::ListMemberChannels => {
                self.route(|m| m.watch_every_channel());
                self.send_to_sync(SyncCommand::ListMemberChannels);
            }
            // The listing names each direct message, and the activity answer
            // the segments a call message can land in.
            LogicCommand::WatchCalls => {
                self.route(|m| m.watch_calls_alone());
                self.send_to_sync(SyncCommand::ListMemberChannels);
                self.send_to_sync(SyncCommand::FetchActivity);
            }
            LogicCommand::MarkAllRead => self.send_to_sync(SyncCommand::MarkAllRead),
            LogicCommand::SearchMessages { query } => self.route(|m| m.search_messages(query)),
            LogicCommand::CreateSpace {
                space_id,
                name,
                mark,
                now,
            } => self.route(|m| m.create_space(space_id, &name, &mark, now)),
            LogicCommand::OpenSpace { space_id } => self.route(|m| m.open_space(space_id)),
            LogicCommand::CloseSpace { space_id } => self.route(|m| m.close_space(space_id)),
            LogicCommand::Space { space_id, command } => {
                self.route(|m| m.handle_space_command(space_id, command));
            }
            // -- Content plane: a Murmure command, addressed to its channel ---
            LogicCommand::Channel {
                channel_id,
                command,
            } => self.route(|m| m.handle_channel_command(channel_id, command)),
            LogicCommand::SetReaderLocale { reader } => self.set_reader_locale(reader),
            LogicCommand::ChangeSetting { change } => self.change_setting(change),
            LogicCommand::DecodeFace {
                user_id,
                avatar,
                picture,
            } => self.decode_face(user_id, avatar, picture),
            LogicCommand::KeptSettings { document_id } => self.settings_kept(document_id),
            LogicCommand::LoadFonts { faces } => {
                // The Logic thread cannot fetch, so this is the only way a face
                // reaches it (`CANVAS-067`). Local-only: nothing is sent to
                // Sync. The registry keeps the one copy of each face, and every
                // consumer below takes a handle on it (`CANVAS-097`). A face
                // already held is dropped here, so no consumer takes it twice.
                tracing::info!("Logic: {} faces delivered", faces.len());
                let faces: Vec<ambre_draw::FontFace> = faces
                    .into_iter()
                    .filter_map(|face| self.faces.admit(face))
                    .collect();
                // Every open document that measures text. A Prose paginator
                // shapes on a sealed context and holds nothing until now, as
                // the Prose pagination spec states.
                for doc in self.docs.values_mut() {
                    doc.state.load_faces(&faces);
                }
                // A new face re-shapes the runs it covers (the Prose pagination
                // spec).
                let open: Vec<Id<Document>> = self.docs.keys().copied().collect();
                for document_id in open {
                    self.owe_layout(document_id);
                }
                // The PDF-export context (`toile-pdf-export`), built on the
                // first delivery and extended by each later one, so a script
                // face that arrived after boot exports too. Sealed, so the page
                // is shaped on these faces and on none the machine carries
                // (`PDF-007`).
                let export_cx = self
                    .export_cx
                    .get_or_insert_with(ambre_draw::sealed_font_context);
                for face in &faces {
                    ambre_draw::register_face(export_cx, face);
                }
            }
        }
    }

    // -- Inbound: Sync -> Logic -------------------------------------------------

    pub(crate) fn handle_logic_event(&mut self, event: LogicEvent) {
        match event {
            // -- Service plane: forward verbatim -------------------------------
            //
            // The whole relayed response family collapses to one arm: a pure
            // forward to the UI. Documents are materialised on `OpenDocument`
            // (which carries the `doc_type`), so no event here mutates state.
            LogicEvent::Rest { id, mut evt } => {
                // An answer no request asked for awaits nothing of this
                // thread: only its session hook below applies.
                if let Some(id) = id {
                    // The answer to a sealed `.ambre` export this thread asked for
                    // (`DOCFILE-014`). It becomes a display event of the owning
                    // application here, and never reaches the engine, which knows
                    // nothing of the seal.
                    if self.resolve_pending_seal(id, &evt) {
                        return;
                    }
                    // The erase of a deleted message's file, which no view awaits.
                    if self.route(|m| m.erased(id, &evt)) {
                        return;
                    }
                    // The image of a preview, which the view awaits decoded.
                    // The event moves in, so its bytes reach the job uncopied.
                    evt = match self.pictured(id, evt) {
                        Some(evt) => evt,
                        None => return,
                    };
                    if self.discards.remove(&id) {
                        return;
                    }
                    evt = match self.duplicate_answered(id, evt) {
                        Some(evt) => evt,
                        None => return,
                    };
                    evt = match self.copy_fetched(id, evt) {
                        Some(evt) => evt,
                        None => return,
                    };
                    // A response to a request this Logic thread issued on behalf of a
                    // document (`toile-media`) is fed back into the owning engine. It
                    // is not forwarded to the UI. UI-issued requests are absent from
                    // `rest_routes` and fall through to the verbatim forward.
                    if let Some(document_id) = self.rest_routes.remove(&id) {
                        self.route_service_event(document_id, id, evt);
                        return;
                    }
                }
                // The settings document opens here, and no view awaits its
                // name (`SETTINGS-007`).
                if let RestEvent::SettingsDocumentFound { document_id } = &evt {
                    self.settings_named(*document_id);
                    return;
                }
                if let RestEvent::DocumentList { documents, .. } = &evt {
                    self.inviters_listed(documents);
                }
                // A document this reader created waits for its locale seed.
                if let RestEvent::DocumentCreated { document_id, .. } = &evt
                    && !self.reader_locale.own.is_none()
                {
                    self.locale_seeds
                        .insert(*document_id, self.reader_locale.own.clone());
                }
                // `SessionReady` also seeds the canonical `Id<User>`. Capture it
                // for later opens and push it into every already-open document,
                // before forwarding the event verbatim to the UI.
                if let RestEvent::SessionReady {
                    user_id,
                    display_name,
                    ..
                } = &evt
                {
                    self.my_user_id = Some(*user_id);
                    self.my_display_name = Some(display_name.clone());
                    for doc in self.docs.values_mut() {
                        doc.state.set_user_id(*user_id);
                        doc.state.set_display_name(display_name);
                    }
                    self.route(|m| m.session_ready(*user_id));
                }
                self.send_to_ui(UiEvent::Rest { id, evt });
            }

            // -- Real-time sync (server push) ----------------------------------
            // The document is already live (pre-seeded on `OpenDocument`); a
            // snapshot for an unopened doc is dropped by `apply_remote`.
            // The relay's numbers also give each message of a channel segment
            // its place in the relay's order (the Murmure unread spec).
            LogicEvent::RemoteSnapshot {
                document_id,
                payload,
                covered_seq,
            } => {
                if self.is_settings(document_id) {
                    self.settings_snapshot(&payload);
                    return;
                }
                self.adopt_snapshot(document_id, &payload, covered_seq);
            }

            // Checked against the deltas held, never imported (`AUTHOR-018`).
            LogicEvent::PendingSnapshot {
                document_id,
                snapshot_id,
                covered_seq,
                payload,
                purpose,
            } => {
                self.check_pending_snapshot(
                    document_id,
                    snapshot_id,
                    covered_seq,
                    &payload,
                    purpose,
                );
            }

            // A report dropped a snapshot (the Murmure segments spec).
            LogicEvent::SnapshotDropped { document_id, after } => {
                self.route(|m| m.snapshot_dropped(document_id, after));
            }
            LogicEvent::ThreadActivity { document_id } => {
                self.route(|m| m.thread_activity(document_id))
            }

            // Sync derived the PeerID from the signer; Logic compares it with
            // every operation the delta carries (`AUTHOR-012`).
            LogicEvent::RemoteUpdate { document_id, delta } => {
                if self.is_settings(document_id) {
                    self.settings_deltas(vec![delta]);
                    return;
                }
                self.apply_signed(document_id, &delta);
            }

            LogicEvent::RemoteUpdateBatch {
                document_id,
                deltas,
            } => {
                if self.is_settings(document_id) {
                    self.settings_deltas(deltas);
                    return;
                }
                self.apply_signed_batch(document_id, deltas);
            }

            LogicEvent::SessionIdentity {
                document_id,
                peer,
                entry,
                nonce,
            } => {
                if self.is_settings(document_id) {
                    self.settings_identified(peer, &entry, nonce);
                    return;
                }
                self.adopt_session(document_id, peer, entry, nonce);
                // A document the launcher asked for now holds its first
                // state, which goes to the store (`BUS-047`).
                self.store_created(document_id);
            }

            LogicEvent::RemoteEphemeral {
                document_id,
                from_user_id,
                payload,
            } => {
                if !self.route(|m| m.space_presence_heard(document_id, from_user_id, &payload))
                    && !self.route(|m| m.channel_sample_heard(document_id, from_user_id, &payload))
                {
                    self.apply_ephemeral(document_id, from_user_id, &payload);
                }
            }

            LogicEvent::PeerLeft {
                document_id,
                user_id,
            } => {
                if !self.route(|m| m.space_peer_left(document_id, user_id))
                    && !self.route(|m| m.channel_peer_left(document_id, user_id))
                {
                    self.peer_left(document_id, user_id);
                }
            }

            LogicEvent::MembersChanged {
                document_id,
                members,
            } => {
                if let Some(doc) = self.docs.get_mut(&document_id) {
                    let events = doc.state.set_members(&members);
                    self.tell_app(document_id, events);
                    return;
                }
                // A channel and a space show their members live.
                if let Some(members) =
                    self.route(|m| m.channel_members_changed(document_id, members))
                {
                    self.route(|m| m.space_members_changed(document_id, members));
                }
            }

            LogicEvent::SnapshotNeeded { document_id } => {
                let covered = self
                    .export_covered_snapshot(document_id)
                    .or_else(|| self.route(|m| m.channel_snapshot(document_id)))
                    .or_else(|| self.route(|m| m.space_snapshot(document_id)));
                if let Some((payload, covered_seq)) = covered {
                    self.send_to_sync(SyncCommand::SendSnapshot {
                        document_id,
                        payload,
                        covered_seq,
                    });
                }
                // After the export: the snapshot holds the signed deltas alone,
                // and the removal travels as the next one
                // (`ambre-spec-prose-schema.md` section 2).
                self.sweep_hidden(document_id);
            }

            LogicEvent::ConnectionStatus {
                document_id,
                connected,
            } => {
                if self.is_settings(document_id) {
                    self.settings_link(connected);
                }
                if connected.is_connected() {
                    self.route(|m| m.retry_erases());
                }
                self.send_to_ui(UiEvent::ConnectionStatus {
                    document_id,
                    connected,
                });
            }

            // The home opens no document, so it reads the session's own link
            // (`SYNC-337`, `CHROME-528`).
            LogicEvent::RelayLink { connected } => {
                self.send_to_ui(UiEvent::RelayLink { connected });
            }

            // Counted by Sync from the summaries alone, for a document this
            // thread no longer holds (`RESID-005`).
            LogicEvent::Activity {
                document_id,
                counters,
            } => {
                // A channel's document counts for its channel, not alone.
                if !self.route(|m| m.count_thread(document_id, counters))
                    && !self.route(|m| m.count_closed(document_id, counters))
                {
                    self.send_to_ui(UiEvent::Activity {
                        document_id,
                        counters,
                    });
                }
                self.route(|m| m.closed_meta_moved(document_id));
            }
            // The cue of a call in a document this thread does not hold (the Murmure calls
            // spec, the ring). A document of no closed channel cues nothing.
            LogicEvent::CallCue { document_id, cue } => {
                self.route(|m| m.cue_closed(document_id, cue));
            }
            LogicEvent::Released { document_id } => {
                self.store_sent(document_id);
                self.duplicate_sent(document_id);
            }

            // The local store keeps the pin the open proved (`SYNC-238`).
            // The settings document carries it to the other devices of the
            // account (`SYNC-432`).
            LogicEvent::InviterProven {
                document_id,
                rooted,
                inviter,
            } => {
                self.send_to_persist(document_id, PersistWrite::KeepInviter(inviter));
                if rooted == ambre_bus::ProofReach::Alone {
                    self.inviter_proven(document_id, inviter);
                }
            }

            // The local store keeps where the log stands (`SYNC-290`).
            LogicEvent::LogKept { document_id, kept } => {
                self.send_to_persist(document_id, PersistWrite::KeepLog(kept));
            }

            // Initial hydration complete: any snapshot was applied by the
            // preceding RemoteSnapshot arm (queue order is preserved), so the
            // UI can dismiss its loading overlay.
            // A walk of the log during the session gave this client another
            // role: the gate reads it from the next command (`SYNC-377`).
            LogicEvent::DocumentRole { document_id, role } => {
                self.role_changed(document_id, role);
            }

            LogicEvent::DocumentBlank { document_id } => {
                self.route(|m| m.channel_document_blank(document_id));
            }

            LogicEvent::DocumentReady { document_id, role } => {
                // No view shows the settings document (`SETTINGS-035`).
                if self.is_settings(document_id) {
                    self.settings_ready();
                    return;
                }
                // Sync has now resolved our real role from the members response;
                // it supersedes the optimistic `Owner` the slot was opened with
                // (architecture). A ready for a document already closed is
                // simply nothing to record.
                if let Some(doc) = self.docs.get_mut(&document_id) {
                    doc.role = role;
                    doc.ready = Readiness::Ready;
                    let events = doc.state.set_own_role(role);
                    self.tell_app(document_id, events);
                } else {
                    // A document this client created goes up whole first.
                    self.route(|m| m.flush_unsent(document_id));
                    if self.route(|m| m.channel_document_ready(document_id, role))
                        || self.route(|m| m.space_document_ready(document_id, role))
                    {
                        // A channel or a space document is no document of
                        // the view: its channel or space answers for it.
                        return;
                    }
                    self.send_to_ui(UiEvent::DocumentReady { document_id, role });
                }
                // The other sessions learn this one is open, though its caret
                // never moves (`ambre-spec-prose-schema.md` section 2).
                self.announce(document_id);
                // The relay sent its whole replay. What reads all of it runs
                // once its last slice is imported (`SYNC-131`).
                self.ready(document_id);
            }

            LogicEvent::SyncWarning { document_id, code } => {
                if self.duplicate_warned(document_id, code) {
                    return;
                }
                self.send_to_ui(UiEvent::SyncWarning { document_id, code });
            }
            LogicEvent::Sending {
                document_id,
                sending,
            } => {
                if !self.duplicate_sending(document_id, sending) {
                    self.sending_changed(document_id, sending);
                }
            }

            // -- Sharing (server push) -----------------------------------------
            LogicEvent::MemberRevoked {
                document_id,
                revoked_user_id,
            } => {
                if Some(revoked_user_id) == self.my_user_id {
                    self.route(|m| m.channel_revoked(document_id));
                    self.route(|m| m.space_revoked(document_id));
                    self.document_lost(document_id);
                }
                self.send_to_ui(UiEvent::MemberRevoked {
                    document_id,
                    revoked_user_id,
                });
            }

            // Server push: a document was shared with us. Pure forward; the UI
            // refreshes its list and notifies. No Logic-side state to mutate (the
            // document materializes lazily when the user opens it).
            LogicEvent::DocumentShared {
                document_id,
                doc_type,
            } => {
                self.send_to_ui(UiEvent::DocumentShared {
                    document_id,
                    doc_type,
                });
            }

            // -- Channels (Murmure) --------------------------------------------
            LogicEvent::ChannelDocuments {
                channel_id,
                documents,
            } => self.route(|m| m.channel_listed(channel_id, &documents)),
            LogicEvent::ChannelOpenFailed {
                channel_id,
                failure,
            } => {
                self.route(|m| m.opening_failed(channel_id, &failure));
            }
            LogicEvent::ChannelRefused { channel_id } => {
                self.route(|m| m.channel_refused(channel_id))
            }
            LogicEvent::ChannelActivity { documents } => {
                self.route(|m| m.channel_activity(&documents))
            }
            LogicEvent::EverythingRead => self.send_to_ui(UiEvent::EverythingRead),
            LogicEvent::ChannelCreated { channel_id, key } => {
                self.route(|m| m.channel_created(channel_id, key));
            }
            LogicEvent::ChannelKeyResealed {
                space_id,
                channel_id,
                key,
            } => {
                self.route(|m| m.key_resealed(space_id, channel_id, &key));
            }
            LogicEvent::SegmentClosed {
                channel_id,
                closing,
                active,
                successor,
            } => self.route(|m| m.segment_closed(channel_id, closing, active, successor)),
            LogicEvent::SegmentCloseFailed {
                channel_id,
                closing,
                failure,
            } => self.route(|m| m.segment_close_failed(channel_id, closing, failure)),
            LogicEvent::AmendmentsLinked {
                channel_id,
                segment,
                amendments,
            } => self.route(|m| m.amendments_linked(channel_id, segment, amendments)),
            LogicEvent::AmendmentsLinkFailed {
                channel_id,
                segment,
                amendments,
                failure,
            } => self.route(|m| m.amendments_link_failed(channel_id, segment, amendments, failure)),
            LogicEvent::ThreadLinked {
                channel_id,
                segment,
                root,
                thread,
                receipt,
            } => self.route(|m| m.thread_linked(channel_id, segment, root, thread, receipt)),
            LogicEvent::PeersVouched {
                document_id,
                entries,
            } => self.peers_vouched(document_id, &entries),
            LogicEvent::ThreadVouched {
                channel_id,
                root,
                thread,
            } => self.route(|m| m.thread_vouched(channel_id, root, thread)),
            LogicEvent::ThreadLinkFailed {
                channel_id,
                segment: _,
                root,
                thread,
                failure,
            } => self.route(|m| m.thread_link_failed(channel_id, root, thread, failure)),
            LogicEvent::FinalizeLeaseAnswered {
                channel_id,
                segment,
                answer,
            } => self.route(|m| m.finalize_lease_answered(channel_id, segment, answer)),
            LogicEvent::SegmentFinalized {
                channel_id,
                segment,
            } => self.route(|m| m.segment_finalized(channel_id, segment)),
            LogicEvent::SegmentFinalizeFailed {
                channel_id,
                segment,
                end,
                failure,
            } => self.route(|m| m.segment_finalize_failed(channel_id, segment, end, failure)),
            LogicEvent::FoldLeaseAnswered {
                channel_id,
                segment,
                answer,
            } => self.route(|m| m.fold_lease_answered(channel_id, segment, answer)),
            LogicEvent::SegmentFolded {
                channel_id,
                segment,
            } => self.route(|m| m.segment_folded(channel_id, segment)),
            LogicEvent::SegmentFoldFailed {
                channel_id,
                segment,
                failure,
            } => self.route(|m| m.segment_fold_failed(channel_id, segment, failure)),
            LogicEvent::AmendmentsFolded {
                document_id,
                amendments,
            } => self.route(|m| m.amendments_folded(document_id, amendments)),
            LogicEvent::DocumentTrash { document_id, state } => {
                self.document_trash(document_id, state);
            }
            LogicEvent::DocumentGone { document_id } => {
                self.route(|m| m.document_gone(document_id))
            }
            LogicEvent::KeyRotated { document_id } => self.route(|m| m.key_rotated(document_id)),
            // A revoke capped a writer below a delta the document applied
            // (`SYNC-300`). A document of a channel reads its whole channel
            // again in the Murmure runtime, and any other reads alone.
            LogicEvent::DocumentReread { document_id } => {
                if !self.route(|m| m.channel_reread(document_id)) {
                    self.reread(document_id);
                }
            }
            LogicEvent::ConverterFetched { family, module } => {
                self.converter_fetched(family, module);
            }
            LogicEvent::ConverterRefused { family, cause } => {
                self.converter_refused(family, cause);
            }
            LogicEvent::DeltasLocked {
                document_id,
                deltas,
            } => self.route(|m| m.deltas_locked(document_id, &deltas)),
            // A channel that takes nothing back leaves the hold to the Sync
            // worker, which the user learns of as any other (`SYNC-338`).
            LogicEvent::DeltasCapped {
                document_id,
                deltas,
            } => {
                if !self.route(|m| m.deltas_capped(document_id, &deltas)) {
                    self.send_to_ui(UiEvent::SyncWarning {
                        document_id,
                        code: ambre_bus::sync_warning::SyncWarningCode::StorageFull,
                    });
                }
            }
            LogicEvent::ChannelJoined { channel_id } => {
                self.route(|m| m.channel_joined(channel_id))
            }
            LogicEvent::ChannelDeleted { channel_id } => {
                self.route(|m| m.channel_deleted(channel_id))
            }
            LogicEvent::ChannelLeft { channel_id } => self.route(|m| m.channel_left(channel_id)),
            LogicEvent::ThreadsUnproven {
                channel_id,
                removal,
                threads,
            } => self.route(|m| m.threads_unproven(channel_id, removal, threads)),
            LogicEvent::DirectMessageOpened {
                requested,
                channel_id,
            } => self.route(|m| m.direct_message_opened(requested, channel_id)),
            LogicEvent::ChannelRequestFailed {
                channel_id,
                failure,
            } => self.route(|m| m.channel_request_failed(channel_id, failure)),
            LogicEvent::SpaceChannels {
                space_id, channels, ..
            } => {
                self.route(|m| m.space_channels(space_id, &channels));
            }
            // The sidebar learns of the channels, and none of them opens
            // (the Murmure channels spec). Each is watched unopened.
            LogicEvent::MemberChannels {
                channels,
                spaces,
                names,
                peers,
                metas,
            } => {
                // The names stay hints: an open channel seals what its
                // `meta` reads when they differ. The spaces tell a channel
                // waiting for a listing whether one is left to read. The
                // place of a channel names the one space that may list it.
                self.route(|m| m.channels_listed(&channels, &metas, &names, &spaces));
                self.send_to_ui(UiEvent::MemberChannels {
                    channels,
                    spaces,
                    names,
                    peers,
                });
            }

            // -- Errors --------------------------------------------------------
            LogicEvent::DocumentOpenFailed { document_id, cause } => {
                if self.duplicate_lost(document_id, ambre_bus::DuplicateFailure::Unreadable) {
                    return;
                }
                // An open meets the trash as a push does, so the page says
                // the same thing (`SYNC-387`, `SYNC-381`).
                if let ambre_bus::OpenFailure::Refused { code: Some(code) } = &cause
                    && let Some(state) = residency::trash_state(*code)
                {
                    self.document_trash(document_id, state);
                    return;
                }
                if !self.route(|m| m.channel_document_failed(document_id, cause))
                    && !self.route(|m| m.space_document_failed(document_id, &cause))
                {
                    self.send_to_ui(UiEvent::DocumentOpenFailed { document_id, cause });
                }
            }
            LogicEvent::AuthError { cause } => {
                self.send_to_ui(UiEvent::AuthError { cause });
            }
            LogicEvent::KeyNotShared {
                document_id,
                members,
            } => {
                self.send_to_ui(UiEvent::KeyNotShared {
                    document_id,
                    members,
                });
            }
            LogicEvent::SetupRequired => self.send_to_ui(UiEvent::SetupRequired),
            LogicEvent::UpdateRequired => self.send_to_ui(UiEvent::UpdateRequired),
            // The UI thread reads a call signal on arrival, and none reaches this thread.
            LogicEvent::Call(_) => {}
            LogicEvent::CallStarted { call, channel, at } => {
                self.route(|m| m.call_started(call, channel, at))
            }
            LogicEvent::CallEnded { call, channel, at } => {
                self.route(|m| m.call_ended(call, channel, at))
            }
            LogicEvent::CallRoster {
                call,
                channel,
                members,
            } => self.route(|m| m.call_roster(call, channel, members)),
            LogicEvent::CallMetaAsked { call, channel } => {
                self.route(|m| m.call_meta_asked(call, channel))
            }
            LogicEvent::ApiError {
                id,
                request,
                failure,
            } => {
                // A failure correlated to a document's own request
                // (`toile-media`) aborts its pending import rather than
                // surfacing a raw API error to the UI. Uncorrelated errors (id
                // absent, or not routed) forward verbatim, exactly as before.
                if id.is_some_and(|id| {
                    self.discards.remove(&id)
                        || self.duplicate_refused(id, failure)
                        || self.copy_failed(id)
                }) {
                    return;
                }
                if let Some(id) = id
                    && let Some(document_id) = self.rest_routes.remove(&id)
                {
                    self.route_service_error(document_id, id, failure);
                    return;
                }
                if id
                    .is_some_and(|id| self.route(|m| m.erase_failed(id)) || self.picture_failed(id))
                {
                    return;
                }
                self.send_to_ui(UiEvent::ApiError {
                    id,
                    request,
                    failure,
                });
            }
        }
    }
}

// -----------------------------------------------------------------------------
// Tests -- the dispatcher is 100% pure Rust (no wasm glue), so the whole routing
// layer is exercisable on the host with test link queues. These pin the
// command/event mapping that is otherwise hand-written boilerplate (see the
// service plane of ambre-spec-message-bus.md).
// -----------------------------------------------------------------------------

/// The unit tests of this module.
#[cfg(test)]
#[path = "dispatch_tests.rs"]
mod tests;
