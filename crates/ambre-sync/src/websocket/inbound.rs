//! Inbound, from the relay to Sync: each server frame reaches the document
//! it names, or the session.

use super::*;

impl SyncState {
    /// This user no longer reaches `document_id`. Close it here, and tell the
    /// Logic thread they were removed from it, so the view reacts. It can be
    /// the `meta` of a channel never opened. Unless it is held as another
    /// kind, the user's channels are listed again (the Murmure layout spec).
    fn document_removed(&mut self, document_id: Id<Document>) {
        let other_kind = self
            .documents
            .remove(&document_id)
            .is_some_and(|d| d.doc_type != DocType::Murmure);
        self.light.remove(&document_id);
        if let Some(uid) = self.user_id {
            self.send_to_logic(LogicEvent::MemberRevoked {
                document_id,
                revoked_user_id: uid,
            });
        }
        if !other_kind {
            self.handle_list_member_channels();
        }
    }

    /// Demultiplex an inbound [`WsServerMsg`] received from the WebSocket.
    /// Decoding from wire bytes is done in the `onmessage` callback;
    /// this method receives the already-decoded message.
    pub(crate) fn handle_ws_message(&mut self, server_msg: WsServerMsg) {
        // Any wire message from the server proves the connection is authenticated and
        // live, so the reconnect backoff resets. A bare `onopen` is NOT enough:
        // an auth-rejected upgrade still returns 101 (then the server drops it),
        // firing `onopen` without ever sending a message. Resetting on `onopen`
        // there would spin a tight reconnect loop (storm). A rejected connection
        // never reaches this point, so its backoff keeps growing as intended.
        self.lifecycle.frame();
        match server_msg {
            WsServerMsg::Subscribed { document_id } => {
                // The relay's word that the members changed reaches this
                // client only from here on. A change committed before it,
                // after the open read its members or while the socket was
                // down, is read now (`SYNC-150`).
                if self
                    .documents
                    .get(&document_id)
                    .is_some_and(|doc| doc.existence == crate::Existence::OnRelay)
                {
                    self.handle_list_document_members(None, document_id);
                }
                self.send_to_logic(LogicEvent::ConnectionStatus {
                    document_id,
                    connected: ambre_core::LinkState::Connected,
                });
            }

            WsServerMsg::Update { seq, update } => {
                crate::log::debug!(
                    "[Sync<-Server] WS Update seq={} doc={} clock={}",
                    seq.get(),
                    update.public_data.document_id,
                    update.public_data.clock.get(),
                );
                self.receive_update(seq, update);
            }

            WsServerMsg::Ephemeral(eph) => {
                let doc_id = eph.public_data.document_id;
                let author_pk = eph.public_data.pub_key;
                // The head a sample carries is read before the open. The
                // sample a hidden rotation brings is under a key this client
                // lacks (`SYNC-263`). Our own head names nothing new.
                let authored_by_us = self
                    .signing_key
                    .as_ref()
                    .is_some_and(|sk| sk.verifying_key().to_bytes() == *author_pk.as_array());
                if !authored_by_us {
                    self.note_signed_head(crate::withheld::HeadFrame::Ephemeral(&eph));
                }
                let Some(doc_state) = self.documents.get_mut(&doc_id) else {
                    return;
                };

                // Presence is keyed by the sender's canonical `Id<User>`
                // (`ambre-spec-membership.md`), resolved from the authoring
                // Ed25519 key before delivery so a peer cannot spoof another
                // user's cursor. The client-side key directory (member signing
                // keys / trusted-keys) is not wired yet. An unattributable
                // sample is dropped rather than shown under a guessed identity.
                // Presence is best-effort; a dropped sample is corrected by the
                // next one.
                let Some(from_user_id) = doc_state.resolve_ephemeral_author(&author_pk) else {
                    crate::log::debug!(
                        "Sync: dropping ephemeral from unattributable author {author_pk:?}"
                    );
                    return;
                };
                let opened = doc_state
                    .open_ephemeral_named(&eph)
                    .and_then(|body| crate::pipeline::split_presence_body(&body));
                // Anti-replay: reject ephemerals with a non-monotonic counter for
                // the same open of the same author. The sealed body names the
                // open, so a reopened author counts from 1 again (`SYNC-287`).
                // The counter map is bounded (see `accept_ephemeral_counter` /
                // `MAX_EPHEMERAL_REMOTE_AUTHORS`). Only a sample whose signature
                // verified moves the counter, so a forged one cannot silence its
                // author (`SYNC-216`).
                if let Ok(body) = &opened
                    && !doc_state.accept_ephemeral_counter(
                        &author_pk,
                        &body.session,
                        eph.public_data.counter,
                    )
                {
                    crate::log::debug!(
                        "Sync: dropping replayed ephemeral from {:?} (counter {})",
                        author_pk,
                        eph.public_data.counter.get()
                    );
                    return;
                }
                let opened = opened.map(|body| body.sample);
                self.deliver_remote(doc_id, Some(opened), |payload| {
                    LogicEvent::RemoteEphemeral {
                        document_id: doc_id,
                        from_user_id,
                        payload,
                    }
                });
            }

            WsServerMsg::PeerLeft {
                document_id,
                pub_key,
            } => {
                // A departure is attributed by the same path as a cursor: the
                // relay names the key, and the member list resolves it
                // (`PRESENCE-014`, `PRESENCE-003`). A key we cannot attribute is
                // dropped -- the peer then ages out of the live set, which is
                // what happened before this message existed.
                let Some(doc_state) = self.documents.get(&document_id) else {
                    return;
                };
                let Some(user_id) = doc_state.resolve_ephemeral_author(&pub_key) else {
                    crate::log::debug!("Sync: dropping PeerLeft from an unattributable key");
                    return;
                };
                self.send_to_logic(LogicEvent::PeerLeft {
                    document_id,
                    user_id,
                });
            }

            WsServerMsg::SnapshotDropped {
                document_id,
                author,
                after,
                ..
            } => {
                if !self.documents.contains_key(&document_id) {
                    return;
                }
                // No message is lost and the user can do nothing, so no page
                // says it. The line names no member and no document.
                crate::log::warning!(
                    "Sync: a member refused a saved copy, and the relay dropped it"
                );
                // The author of the dropped snapshot would seal it again, so
                // it leaves the segment to another member.
                let own = self
                    .signing_key
                    .as_ref()
                    .is_some_and(|key| key.verifying_key().to_bytes() == *author.as_array());
                self.send_to_logic(LogicEvent::SnapshotDropped {
                    document_id,
                    after: if own {
                        ambre_core::AfterDrop::Keep
                    } else {
                        after
                    },
                });
            }

            WsServerMsg::MissingUpdates {
                document_id,
                updates,
            } => {
                // Decrypt the whole replay, then deliver it as one batch so the
                // UI repaints once, not once per delta. A cell that only appears
                // in the last delta would otherwise flicker in. A page names every
                // delta the relay holds up to its last one. So nothing it carries
                // waits, nor does what waited on a number it reaches (`SYNC-083`).
                // Decrypt failures surface as their own `SyncWarning`, preserving
                // the per-update path.
                if let Some(doc_state) = self.documents.get_mut(&document_id) {
                    doc_state.numbers.answered(updates.last().map(|u| u.seq));
                    if doc_state.is_blank() {
                        self.send_to_logic(LogicEvent::DocumentBlank { document_id });
                    }
                }
                let mut deltas: Vec<SignedDelta> = Vec::new();
                let mut opened = Vec::new();
                for seq_update in updates {
                    // The batch reaches Logic under the document the relay names, and the
                    // update opens under the document its sealed metadata names. A relay that
                    // files one document's update in another's replay would move its plaintext
                    // across a membership boundary, so the two must agree (`SYNC-203`).
                    if seq_update.update.public_data.document_id != document_id {
                        crate::log::warning!(
                            "Sync: a replay of {document_id:?} carries an update of another document, dropping"
                        );
                        continue;
                    }
                    opened.extend(self.ingest_update(seq_update.seq, seq_update.update));
                }
                opened.extend(self.release_reached(document_id));
                for opened in opened {
                    match opened {
                        Ok(delta) => deltas.push(delta),
                        // The `Err` arm only warns; the builder is never called.
                        Err(e) => {
                            self.deliver_remote(document_id, Some(Err(e)), |delta| {
                                LogicEvent::RemoteUpdateBatch {
                                    document_id,
                                    deltas: vec![delta],
                                }
                            });
                        }
                    }
                }
                if !deltas.is_empty() {
                    self.send_to_logic(LogicEvent::RemoteUpdateBatch {
                        document_id,
                        deltas,
                    });
                }
                self.link_back(document_id);
                // The replay has advanced `local_clock` past everything the
                // server already holds for us. Any update buffered before the
                // session was ready can now be sealed with a fresh, conflict-free
                // clock.
                self.flush_pre_session_updates(document_id);
                // Initial catch-up done: the document is now fully hydrated
                // (snapshot + every delta the server holds). Signal the UI to
                // dismiss its loading overlay -- exactly once, on the first
                // replay after open. A later reconnect replay leaves the flag
                // cleared, so no duplicate fires.
                if let Some(doc_state) = self.documents.get_mut(&document_id)
                    && doc_state.awaiting_initial_hydration == InitialReplay::Awaiting
                {
                    doc_state.awaiting_initial_hydration = InitialReplay::Settled;
                    let role = doc_state.role;
                    // Every delta the relay kept is replayed: the snapshot the
                    // open held back can be checked now (`AUTHOR-022`). Its
                    // verdict says the document is ready instead.
                    if !self.check_held_snapshot(document_id) {
                        self.send_to_logic(LogicEvent::DocumentReady { document_id, role });
                    }
                }
            }

            WsServerMsg::SnapshotRequired { document_id } => {
                self.send_to_logic(LogicEvent::SnapshotNeeded { document_id });
            }

            WsServerMsg::SnapshotAvailable {
                document_id,
                snapshot_id,
                covered_seq,
            } => {
                crate::log::info!("Sync: SnapshotAvailable {snapshot_id:?} for {document_id:?}");
                // Announced is not held: fetch it first (`SYNC-030`).
                self.fetch_announced_snapshot(document_id, snapshot_id, covered_seq);
            }

            WsServerMsg::KeyRotationRequired { document_id } => {
                // Remaining-member re-key path only. Being revoked is a separate,
                // targeted signal now (`DocumentRevoked`), so this message never
                // closes a document.
                self.fetch_rotated_key(document_id);
                // A rotation follows a removal: the call of the channel heeds it (`CALL-060`).
                self.read_call_log(document_id);
            }

            WsServerMsg::KeyRefused {
                document_id,
                key_id,
                clock,
            } => self.handle_key_refused(document_id, key_id, clock),

            WsServerMsg::ClockRefused {
                document_id,
                clock,
                expected,
                signature,
            } => {
                crate::log::info!(
                    "Sync: clock {} refused doc={document_id}, expected {}",
                    clock.get(),
                    expected.get()
                );
                self.handle_clock_refused(document_id, expected, signature);
            }

            WsServerMsg::DeltaRefused {
                document_id,
                signature,
                code,
            } => self.handle_delta_refused(document_id, signature, code),

            WsServerMsg::MembersChanged { document_id } => {
                // Only an open document holds a directory and a view; the next
                // open reads the rows from scratch. The directory is read
                // again here, whatever application holds the document, so a
                // newcomer's samples resolve (`SYNC-037`). Its answer reaches
                // the view too, which asks for nothing more (`SYNC-151`).
                if self.documents.contains_key(&document_id) {
                    self.handle_list_document_members(None, document_id);
                }
                // The call of the channel reads its log again (`CALL-060`).
                self.read_call_log(document_id);
            }

            WsServerMsg::ThreadActivity { document_id } => self.thread_activity(document_id),

            // A member this user invited lost the address it was invited
            // under (`SRV-295`). An open document reads its rows again, so the
            // view shows the member unproven and without the address.
            WsServerMsg::AddressReclaimed {
                document_id,
                member,
            } => {
                crate::log::info!("Sync: the address of {member} was reclaimed on {document_id}");
                if self.documents.contains_key(&document_id) {
                    self.handle_list_document_members(None, document_id);
                }
            }

            WsServerMsg::DocumentRevoked { document_id } => {
                // The server removed us from this document (targeted push on our
                // personal topic).
                crate::log::info!("Sync: DocumentRevoked {document_id:?}");
                self.document_removed(document_id);
            }

            WsServerMsg::DocumentShared {
                document_id,
                doc_type,
            } => {
                crate::log::info!("Sync: DocumentShared {document_id:?} ({doc_type:?})");
                self.send_to_logic(LogicEvent::DocumentShared {
                    document_id,
                    doc_type,
                });
                // A channel reaches a new member as the share of its meta
                // (`SRV-192`): the listing says which channel it is.
                if doc_type == DocType::Murmure {
                    self.handle_list_member_channels();
                }
            }

            // The relay says it on the topic of each member, and to a
            // subscription that comes after (`SYNC-387`).
            WsServerMsg::Error {
                document_id: Some(document_id),
                code: RefusalCode::InTrash,
            } => {
                crate::log::info!("Sync: {document_id} is in the trash");
                // A close, not a drop: the session ends, so a restore opens
                // under a new one and sends what this one left unsent.
                self.handle_close_document(document_id);
                self.send_to_logic(LogicEvent::DocumentTrash {
                    document_id,
                    state: ambre_bus::TrashState::InTrash,
                });
            }
            // A device of this user answered: the page stops its ring.
            WsServerMsg::CallAnswered { call } => {
                self.send_to_logic(LogicEvent::Rest {
                    id: None,
                    evt: ambre_bus::RestEvent::CallAnswered { call },
                });
            }
            WsServerMsg::DocumentRestored { document_id } => {
                self.send_to_logic(LogicEvent::DocumentTrash {
                    document_id,
                    state: ambre_bus::TrashState::Restored,
                });
            }

            // Only a subscription is refused so: a removal missed while the
            // socket was down (`SYNC-160`).
            WsServerMsg::Error {
                document_id: Some(document_id),
                code: RefusalCode::Forbidden,
            } if self.documents.contains_key(&document_id) => {
                crate::log::info!("Sync: subscription refused for {document_id}");
                self.document_removed(document_id);
            }
            // The relay erased a document still held here, as a fold erases
            // its amendments: it is dropped and Logic settles it (`SYNC-167`).
            WsServerMsg::Error {
                document_id: Some(document_id),
                code: RefusalCode::NotFound,
            } if self.documents.contains_key(&document_id) => {
                crate::log::info!("Sync: {document_id} is gone from the relay");
                self.documents.remove(&document_id);
                self.light.remove(&document_id);
                self.send_to_logic(LogicEvent::DocumentGone { document_id });
            }
            WsServerMsg::Error { document_id, code } => {
                crate::log::error!("Sync: socket refusal {code} for {document_id:?}");
                self.send_to_logic(LogicEvent::ApiError {
                    id: None,
                    request: ApiRequest::Websocket,
                    failure: ApiFailure::refused(code),
                });
            }

            WsServerMsg::ReplayStopped {
                document_id,
                after_seq,
            } => self.replay_stopped(document_id, after_seq),
        }
    }
}
