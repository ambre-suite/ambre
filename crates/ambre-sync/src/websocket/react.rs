//! Each [`SyncEvent`] a socket callback or a spawned task raises reaches
//! one arm of [`SyncState::react`].

// layout-exception: `react` is one function, a match over every internal
// event of the loop. A move cannot split a function, so this file holds it
// whole.

use super::*;

impl SyncState {
    pub(crate) fn handle_sync_event(&mut self, event: SyncEvent) {
        self.react(event);
        self.settle_census();
    }

    /// Acts on one event of the Sync loop.
    fn react(&mut self, event: SyncEvent) {
        match event {
            SyncEvent::WsMessage(msg) => self.handle_ws_message(msg),
            SyncEvent::WsOpened => {
                // The relay answered the upgrade. A refused authentication
                // closes the socket next, and the close reports the link down.
                self.report_relay_link(ambre_core::LinkState::Connected);
                self.authenticate_socket();
                // The relay reads the device after the token, and skips it
                // while this socket stays open (`PUSH-008`).
                self.name_push_device();
                self.resubscribe_all();
                self.flush_held_outbox();
                // No push tells of a request that arrived while the socket
                // was down, so each open reads them again (`SRV-440`).
                self.handle_list_direct_requests(None);
            }
            SyncEvent::WireOutdated => {
                if self.update_owed == ClientUpdate::Owed {
                    return;
                }
                // Every later frame would fail the same way, and no retry
                // cures it. Close for good, and say once that an update is
                // owed (`SYNC-137`).
                self.update_owed = ClientUpdate::Owed;
                self.close_quietly("wire outdated");
                self.send_to_logic(LogicEvent::UpdateRequired);
            }
            SyncEvent::WsDisconnected { code, reason } => {
                self.handle_ws_disconnected(code, reason);
                self.socket_closed(code);
            }
            SyncEvent::Reauthenticated { outcome } => {
                if outcome == Reauth::Renewed {
                    // New access token in the shared store: reopen promptly.
                    let next = self.lifecycle.renewed();
                    self.follow(next);
                } else if let Some(username) = self.dev_user() {
                    // Refresh token also dead (for example server restarted with a fresh
                    // ephemeral key and empty Redis): re-login with the same
                    // deterministic dev identity. SessionReady reopens the socket.
                    crate::log::warning!(
                        "Sync: refresh failed, re-running dev login for silent recovery"
                    );
                    self.handle_dev_login(None, username);
                } else {
                    // Real session with no usable refresh: surface so the UI can
                    // prompt re-auth. Fall back to backoff to avoid a tight loop.
                    crate::log::error!("Sync: reauth failed and no dev fallback; backing off");
                    self.schedule_reconnect();
                }
            }
            SyncEvent::WsError => {
                crate::log::error!("Sync: WebSocket error");
                // A raw socket `onerror` is not always followed by a clean
                // `onclose`, so treat it as a disconnect. Tear down the dead
                // socket and reconnect on the same backoff path as
                // `WsDisconnected` (M10). Without the teardown, an `onerror`
                // with no close would leave `self.ws` set and stall the
                // `ReconnectNow` guard (`self.ws.is_none()`). A following
                // `onclose`, if any, is idempotent here.
                self.handle_ws_disconnected(None, "ws error".to_owned());
                self.socket_closed(None);
            }
            SyncEvent::RenewalDue { ticket } => self.renewal_due(ticket),
            SyncEvent::TokensRenewed => self.tokens_renewed(),
            SyncEvent::SessionEnded => self.session_ended(),
            SyncEvent::AccountDeleted => self.account_deleted(),
            SyncEvent::SettingsDocumentFound { document_id } => {
                self.send_to_logic(LogicEvent::Rest {
                    id: None,
                    evt: RestEvent::SettingsDocumentFound { document_id },
                });
            }
            SyncEvent::CallLog { meta, log } => self.call_log(meta, log),
            SyncEvent::CallRelayOpened => self.call_relay_opened(),
            SyncEvent::CallRelay(msg) => self.call_relay(msg),
            SyncEvent::CallRelayClosed => self.call_relay_closed(),
            SyncEvent::CallSfuOpened => self.call_sfu_opened(),
            SyncEvent::CallSfu(msg) => self.call_sfu(msg),
            SyncEvent::CallTick => self.call_tick(),
            SyncEvent::CallLeaveDue => self.call_leave_due(),
            SyncEvent::CallRosterRead {
                call,
                channel,
                meta,
                roster,
                log,
            } => self.call_roster_read(call, channel, meta, roster, log),
            SyncEvent::ReconnectNow => {
                self._reconnect_timer = None;
                let next = self.lifecycle.poll((self.clock)());
                self.follow(next);
            }
            SyncEvent::ReplayRetry {
                document_id,
                ticket,
            } => self.retry_replay(document_id, ticket),
            SyncEvent::ResendRetry {
                document_id,
                ticket,
            } => self.resend_failed(document_id, ticket),
            SyncEvent::QueueDue { document_id } => self.queue_due(document_id),
            SyncEvent::ReplayAskDue { document_id } => self.replay_ask_due(document_id),
            SyncEvent::CursorsDue => self.send_owed_cursors(),
            SyncEvent::SessionReady {
                id,
                user_id,
                display_name,
                email,
                address,
                master_seed,
                signing_key,
                exchange_key,
                tokens,
                kept,
            } => {
                self.user_id = Some(user_id);
                self.hold_keys(master_seed, signing_key, exchange_key);
                self.hold_tokens(tokens);
                self.setup_owed = KeySetupDebt::Settled;
                self.adopt_kept(
                    kept,
                    crate::kept::KeptProfile {
                        display_name: display_name.clone(),
                        email: email.clone(),
                    },
                );
                self.open_websocket();
                self.flush_pending_opens();
                self.find_settings_document();
                self.announce_session(
                    id,
                    RestEvent::SessionReady {
                        user_id,
                        display_name,
                        email,
                    },
                    address,
                );
            }
            SyncEvent::ProviderSignedIn {
                id,
                user_id,
                display_name,
                email,
                keys_stored,
                tokens,
            } => {
                // The tokens stop here (`CHROME-096`). No key is held yet, so no
                // socket opens: the unlock or the setup opens it.
                self.user_id = Some(user_id);
                self.hold_tokens(tokens);
                self.setup_owed = if keys_stored == ambre_bus::KeySetup::Absent {
                    KeySetupDebt::Owed
                } else {
                    KeySetupDebt::Settled
                };
                self.reply(
                    id,
                    RestEvent::ProviderSignedIn {
                        user_id,
                        display_name,
                        email,
                        keys_stored,
                    },
                );
            }
            SyncEvent::KeysSetUp {
                id,
                recovery_words,
                master_seed,
                signing_key,
                exchange_key,
                tokens,
                user_id,
                display_name,
                email,
                address,
            } => {
                self.user_id = Some(user_id);
                self.adopt_new_keys(master_seed, signing_key, exchange_key, tokens);
                self.adopt_kept(
                    crate::kept::Keeping::Under(crate::kept::DeviceKey::Fresh),
                    crate::kept::KeptProfile {
                        display_name: display_name.clone(),
                        email: email.clone(),
                    },
                );
                // The words first, then the session: the page shows the words
                // before the list (`CHROME-099`).
                self.reply(id, RestEvent::AccountCreated { recovery_words });
                self.announce_session(
                    None,
                    RestEvent::SessionReady {
                        user_id,
                        display_name,
                        email,
                    },
                    address,
                );
            }
            SyncEvent::AccountRecovered {
                id,
                master_seed,
                signing_key,
                exchange_key,
                tokens,
                user_id,
                display_name,
                email,
                address,
            } => {
                self.reply(id, RestEvent::AccountRecovered);
                // A session that holds keys already re-sealed its own seed. The
                // words matched its signing key, so it holds the recovered
                // keys, and its socket stays (`SYNC-294`, `CHROME-135`).
                if self.master_seed.is_some() {
                    return;
                }
                self.user_id = Some(user_id);
                self.adopt_new_keys(master_seed, signing_key, exchange_key, tokens);
                self.adopt_kept(
                    crate::kept::Keeping::Under(crate::kept::DeviceKey::Fresh),
                    crate::kept::KeptProfile {
                        display_name: display_name.clone(),
                        email: email.clone(),
                    },
                );
                // The form closes on the answer, then the list replaces the
                // gate: no second unlock under the new passphrase (`SYNC-293`).
                self.announce_session(
                    None,
                    RestEvent::SessionReady {
                        user_id,
                        display_name,
                        email,
                    },
                    address,
                );
            }
            SyncEvent::DocumentList {
                id,
                asked,
                documents,
                limits,
            } => {
                // A read that shows room under the cap sends again what the
                // cap held (`SYNC-339`).
                if limits.cap.is_some_and(|space| !space.is_full()) {
                    self.release_capped();
                }
                // A later listing is on its way, and may follow a delete this
                // one was read before (`SYNC-405`).
                if asked == self.documents_asked.latest() {
                    self.reply(id, RestEvent::DocumentList { documents, limits });
                }
            }
            SyncEvent::Done { id, evt } => self.reply(id, evt),
            // A Murmure open that raced an open under another type installs
            // nothing: its key met the checks of a channel, not of this
            // document (`SYNC-260`).
            SyncEvent::OpenDocumentReady {
                document_id,
                doc_type,
                ..
            } if doc_type == DocType::Murmure && self.typed_opens.contains(&document_id) => {
                crate::log::warning!(
                    "Sync: Murmure open of {document_id:?} dropped: held as another type"
                );
            }
            // The relay read the document as absent while this client still
            // holds its session: its creation is on the way (`SYNC-380`).
            SyncEvent::OpenDocumentReady {
                document_id,
                existence: crate::Existence::LocalOnly,
                ..
            } if self.documents.contains_key(&document_id) => self.reopen_local(document_id),
            SyncEvent::OpenDocumentReady {
                document_id,
                doc_key,
                snapshot_payload,
                snapshot_id,
                covered_seq,
                answer,
                held_snapshot,
                fallback,
                doc_type,
                existence,
                signing_keys,
                role,
                rotation_owed,
                links,
                writers,
                departed,
            } => {
                let log_document = self.log_document(document_id);
                let own_key = self.author_pub_key();
                // A listed name is checked against this walk (`SYNC-135`).
                self.walked_writers.insert(log_document, writers.clone());
                let release = self.opening.remove(&document_id).flatten();
                let mut opened =
                    SyncDocumentState::opened(document_id, doc_key, doc_type, existence);
                if let Some(earlier) = self.documents.remove(&document_id) {
                    opened.take_unsent(earlier);
                }
                let doc_state = self
                    .documents
                    .entry(document_id)
                    .insert_entry(opened)
                    .into_mut();
                doc_state.chain = crate::chain::Chain::new(log_document, links);
                self.kept_chains
                    .insert(log_document, doc_state.chain.clone());
                doc_state.set_signing_keys(signing_keys);
                doc_state.set_writers(writers);
                // A reopen resumes from the local copy of an evicted session.
                // A revoke that capped a writer below a delta that copy
                // applied leaves a write the log refuses: the document is
                // read again (`SYNC-300`, `RESID-010`).
                let resumed_past_cap =
                    self.resumed_clocks
                        .remove(&document_id)
                        .is_some_and(|clocks| {
                            doc_state.resume_applied(clocks);
                            doc_state.applied_past_cap(&doc_state.writers)
                        });
                doc_state.role = role;
                doc_state.answer = answer;
                // The open checked the key against this departure: a debt it
                // owes is the relay's word below (`SYNC-222`, `SYNC-223`).
                doc_state.departed = departed;
                // A writer pays an owed rotation before its first frame; a
                // reader sends none, so it owes nothing (`SYNC-128`).
                if rotation_owed == ambre_core::RotationDebt::Owed && role.can_write_document() {
                    doc_state.rekey.found_debt();
                }
                // The blob object storage holds is the sealed snapshot. It is
                // opened here, and only a snapshot that opens becomes the known
                // parent and gates the replay (`SYNC-030`). One that does not
                // falls back to the full replay from genesis, so no history
                // is skipped on the strength of a snapshot nobody applied.
                let served = pipeline::ServedSnapshot {
                    snapshot_id,
                    covered_seq,
                };
                let mut held_snapshot = held_snapshot;
                let opened = snapshot_payload
                    .as_ref()
                    .map(|start| doc_state.open_start_blob(start, served));
                match opened {
                    Some(Ok(payload)) => {
                        doc_state.current_snapshot_id = snapshot_id;
                        doc_state.known_snapshots.insert(snapshot_id);
                        // Advance the replay cursor past the history folded into
                        // the snapshot. The RequestMissing below then fetches only
                        // newer deltas instead of replaying everything since
                        // genesis.
                        doc_state.start_at(covered_seq);
                        self.send_to_logic(LogicEvent::RemoteSnapshot {
                            document_id,
                            payload,
                            covered_seq,
                        });
                    }
                    // A snapshot past a cap is refused. The open starts from
                    // the trusted reference when it folds no delta past a
                    // cap, and replays from its horizon (`SYNC-307`). With
                    // none, it replays every delta from the first. The
                    // deltas past either start are signed one by one, so
                    // they open on their own (`SYNC-300`, `SYNC-304`).
                    Some(Err(pipeline::PipelineError::PastCap)) => {
                        crate::log::warning!(
                            "Sync: the latest snapshot folds a delta past a revoke cap"
                        );
                        doc_state.current_snapshot_id = snapshot_id;
                        doc_state.known_snapshots.insert(snapshot_id);
                        let earlier = fallback.and_then(|fallback| {
                            doc_state
                                .open_start_blob(&fallback.start, fallback.served)
                                .ok()
                                .map(|payload| (payload, fallback.served))
                        });
                        if let Some((payload, served)) = earlier {
                            doc_state.known_snapshots.insert(served.snapshot_id);
                            doc_state.start_at(served.covered_seq);
                            self.send_to_logic(LogicEvent::RemoteSnapshot {
                                document_id,
                                payload,
                                covered_seq: served.covered_seq,
                            });
                        }
                        // The relay may have trimmed this user's own deltas
                        // under their own snapshot (`SRV-130`). It is checked
                        // after the replay rather than lost (`SYNC-400`).
                        if let Some(start) = snapshot_payload
                            && Some(start.author) == own_key
                        {
                            held_snapshot.get_or_insert(HeldSnapshot {
                                snapshot_id,
                                covered_seq,
                                blob: start.blob,
                            });
                        }
                        self.send_to_logic(LogicEvent::SyncWarning {
                            document_id,
                            code: SyncWarningCode::WriterRefused,
                        });
                    }
                    Some(Err(e)) => {
                        crate::log::warning!("Sync: the latest snapshot does not open: {e}");
                        self.send_to_logic(LogicEvent::SyncWarning {
                            document_id,
                            code: SyncWarningCode::DecryptFailed,
                        });
                    }
                    // No snapshot, or a reopen that resumes from the local
                    // copy: the replay starts after its horizon, 0 when none
                    // (`RESID-010`).
                    None => {
                        doc_state.current_snapshot_id = snapshot_id;
                        doc_state.known_snapshots.insert(snapshot_id);
                        doc_state.start_at(covered_seq);
                    }
                }
                // A snapshot another user confirmed alone waits for the replay,
                // then is checked (`AUTHOR-022`). The deltas parented on it are
                // signed one by one, so they need not wait for it.
                if let Some(held) = held_snapshot
                    && let Some(doc_state) = self.documents.get_mut(&document_id)
                {
                    doc_state.known_snapshots.insert(held.snapshot_id);
                    doc_state.held_snapshot = Some(held);
                }
                // Only subscribe over WS if the document actually exists
                // server-side; a local-only doc subscribes after lazy creation.
                let awaiting_replay = existence == crate::Existence::OnRelay && self.ws_connected();
                if awaiting_replay {
                    self.ws_send(&WsClientMsg::Subscribe { document_id });
                    // Subscribing alone does not replay history (the server only
                    // forwards live updates to subscribers). On a fresh open the
                    // loaded snapshot (if any) covers state up to its own point.
                    // Any deltas committed after it must be pulled explicitly. That
                    // includes the whole history when no snapshot was ever
                    // uploaded. `last_seq` was just set to the snapshot's covered
                    // seq (0 when none), so this requests only the deltas the
                    // snapshot does not already contain.
                    let after_seq = self
                        .documents
                        .get(&document_id)
                        .map(|d| d.last_seq)
                        .unwrap_or(Seq::<Relay>::new(0));
                    self.ws_send(&WsClientMsg::RequestMissing {
                        document_id,
                        after_seq,
                    });
                }
                self.send_to_logic(LogicEvent::ConnectionStatus {
                    document_id,
                    connected: ambre_core::LinkState::connected_if(self.ws_connected()),
                });
                // Hydration-complete signal (dismisses the UI loading overlay).
                // When a replay was requested above, defer it to the matching
                // `MissingUpdates`. The document is only fully hydrated once the
                // deltas the snapshot does not cover (the whole history for a
                // delta-only doc) have arrived. Without a replay (local-only or
                // offline open) there is nothing to wait for, so signal now.
                if awaiting_replay {
                    if let Some(doc_state) = self.documents.get_mut(&document_id) {
                        doc_state.awaiting_initial_hydration = InitialReplay::Awaiting;
                    }
                } else {
                    self.send_to_logic(LogicEvent::DocumentReady { document_id, role });
                }
                // A local-only doc issues no RequestMissing (nothing to replay),
                // so flush any buffered pre-session updates here -- they will take
                // the lazy-create path. A server-side doc instead flushes from the
                // `MissingUpdates` handler, after its clock has caught up.
                if existence == crate::Existence::LocalOnly {
                    self.flush_pre_session_updates(document_id);
                }
                if resumed_past_cap {
                    crate::log::warning!(
                        "[Sync] doc={document_id}: the local copy holds a delta past a revoke cap; reading the document again"
                    );
                    self.send_to_logic(LogicEvent::DocumentReread { document_id });
                }
                if let Some(applied) = release {
                    self.handle_release_document(document_id, applied);
                }
            }
            // The edits held for this open stay queued: the next open of the
            // document sends them (`SYNC-379`).
            SyncEvent::OpenDocumentFailed { document_id, cause } => {
                self.open_failed(document_id, cause);
            }
            SyncEvent::OpenUnpinned {
                document_id,
                doc_type,
            } => self.open_unpinned(document_id, doc_type),
            SyncEvent::NoSettings => self.pins_lost(),
            SyncEvent::RootsVouched { roots } => self.murmure_roots.extend(roots),
            SyncEvent::ChannelListed {
                channel_id,
                listed_in,
                result,
            } => {
                self.channel_listed(channel_id, listed_in, result);
            }
            SyncEvent::LogWalked {
                document_id,
                word,
                heads,
            } => {
                if let Some(doc_state) = self.documents.get_mut(&document_id) {
                    let changed = doc_state.word != word;
                    doc_state.word = word;
                    doc_state.head_watch.read(heads);
                    if changed {
                        self.space_word_changed(document_id);
                    }
                }
            }
            SyncEvent::FootingAdvanced {
                document_id,
                footing,
            } => {
                if let Some(doc_state) = self.documents.get_mut(&document_id) {
                    match &mut doc_state.footing {
                        Some(held) => held.advance(footing),
                        None => doc_state.footing = Some(footing),
                    }
                    self.log_walked_to(footing);
                    self.keep_log(document_id);
                }
            }
            SyncEvent::ChannelRotated {
                space_id,
                channel_id,
                result,
            } => self.channel_rotated(space_id, channel_id, result),
            SyncEvent::ActivityFetched { fetch, result } => {
                self.activity_fetched(fetch, result);
            }
            SyncEvent::ConverterFetched { family, result } => {
                self.converter_fetched(family, result)
            }
            SyncEvent::SpaceChannelsListed { space_id, result } => {
                self.space_channels_listed(space_id, result);
            }
            SyncEvent::MemberChannelsListed { asked, result } => {
                self.member_channels_listed(asked, result);
            }
            SyncEvent::ChannelCreated { channel_id, result } => {
                // The creator lists a public channel in its catalogue. So its
                // log admits a self-join from the start, as on any later open
                // (`SYNC-106`, `SYNC-190`).
                if let Some((meta, space_id)) = self.creating_public.remove(&channel_id)
                    && let Ok(key) = &result
                {
                    self.self_join_logs.insert(meta, space_id);
                    // No listing opens this channel here, so its key is
                    // pinned now (`SYNC-299`). Else a leave would hold every
                    // edit of the creator (`SYNC-223`).
                    self.listing_metas.insert(channel_id, meta);
                    self.listed_channels.insert(channel_id, space_id);
                    if let Some(key) = key {
                        self.pin_catalogue(channel_id, Some((space_id, key)));
                    }
                }
                self.channel_answered(
                    channel_id,
                    result.map(|key| LogicEvent::ChannelCreated { channel_id, key }),
                );
            }
            SyncEvent::ChannelJoined { channel_id, result } => {
                self.channel_answered(
                    channel_id,
                    result.map(|()| LogicEvent::ChannelJoined { channel_id }),
                );
            }
            SyncEvent::ChannelDeleted { channel_id, result } => {
                self.channel_answered(
                    channel_id,
                    result.map(|()| LogicEvent::ChannelDeleted { channel_id }),
                );
            }
            SyncEvent::CensusPlanned { removal, result } => self.census_planned(removal, result),
            SyncEvent::CensusUnproven {
                removal,
                channel_id,
                threads,
            } => self.census_unproven(removal, channel_id, threads),
            SyncEvent::ChannelLeft { channel_id, result } => {
                self.channel_answered(
                    channel_id,
                    result.map(|()| LogicEvent::ChannelLeft { channel_id }),
                );
            }
            SyncEvent::SegmentClosed {
                channel_id,
                closing,
                result,
            } => {
                self.send_to_logic(match result {
                    Ok(crate::http::ClosedSegmentResponse { active, created }) => {
                        LogicEvent::SegmentClosed {
                            channel_id,
                            closing,
                            active,
                            successor: if created == ambre_core::Creation::Created {
                                ambre_bus::Successor::Created
                            } else {
                                ambre_bus::Successor::Fetched
                            },
                        }
                    }
                    Err(error) => LogicEvent::SegmentCloseFailed {
                        channel_id,
                        closing,
                        failure: crate::http::Reported::at(&error, "a channel request").failure,
                    },
                });
            }
            SyncEvent::AmendmentsLinked {
                channel_id,
                segment,
                amendments,
                result,
            } => {
                self.send_to_logic(match result {
                    Ok(held) => LogicEvent::AmendmentsLinked {
                        channel_id,
                        segment,
                        amendments: held,
                    },
                    Err(error) => LogicEvent::AmendmentsLinkFailed {
                        channel_id,
                        segment,
                        amendments,
                        failure: crate::http::Reported::at(&error, "a channel request").failure,
                    },
                });
            }
            SyncEvent::ThreadLinked {
                channel_id,
                segment,
                root,
                thread,
                result,
            } => {
                self.send_to_logic(match result {
                    Ok((held, receipt)) => LogicEvent::ThreadLinked {
                        channel_id,
                        segment,
                        root,
                        thread: held,
                        receipt,
                    },
                    Err(error) => LogicEvent::ThreadLinkFailed {
                        channel_id,
                        segment,
                        root,
                        thread,
                        failure: crate::http::Reported::at(&error, "a channel request").failure,
                    },
                });
            }
            SyncEvent::FinalizeLeaseAnswered {
                channel_id,
                segment,
                result,
            } => match result {
                Ok(answer) => self.send_to_logic(LogicEvent::FinalizeLeaseAnswered {
                    channel_id,
                    segment,
                    answer,
                }),
                // A segment no longer closing, or whose snapshot another
                // member sealed again, needs no lease from this client.
                Err(error) => {
                    let end = if error.is_conflict() {
                        ambre_core::FinalizeEnd::Withdrawn
                    } else {
                        ambre_core::FinalizeEnd::Failed
                    };
                    self.finalize_failed(channel_id, segment, end, &error);
                }
            },
            SyncEvent::SegmentFinalized {
                channel_id,
                segment,
                result,
            } => match result {
                Ok(()) => self.send_to_logic(LogicEvent::SegmentFinalized {
                    channel_id,
                    segment,
                }),
                Err(error) => {
                    self.finalize_failed(
                        channel_id,
                        segment,
                        ambre_core::FinalizeEnd::Failed,
                        &error,
                    );
                }
            },
            SyncEvent::FoldLeaseAnswered {
                channel_id,
                segment,
                result,
            } => match result {
                Ok(answer) => self.send_to_logic(LogicEvent::FoldLeaseAnswered {
                    channel_id,
                    segment,
                    answer,
                }),
                Err(error) => self.fold_failed(channel_id, segment, &error),
            },
            SyncEvent::SegmentFolded {
                channel_id,
                segment,
                result,
            } => match result {
                Ok(()) => self.send_to_logic(LogicEvent::SegmentFolded {
                    channel_id,
                    segment,
                }),
                Err(error) => self.fold_failed(channel_id, segment, &error),
            },
            SyncEvent::AmendmentsFolded {
                document_id,
                amendments,
            } => self.send_to_logic(LogicEvent::AmendmentsFolded {
                document_id,
                amendments,
            }),
            SyncEvent::DirectRequestsListed { id, asked, result } => {
                self.direct_requests_listed((id, asked), result);
            }
            SyncEvent::PushAnswered { id, answer } => self.push_answered(id, answer),
            SyncEvent::DirectRequestAnswered {
                id,
                channel_id,
                answer,
                outcome,
            } => self.reply(
                id,
                RestEvent::DirectRequestAnswered {
                    channel_id,
                    answer,
                    outcome,
                },
            ),
            SyncEvent::DirectMessageOpened { requested, result } => {
                self.channel_answered(
                    requested,
                    result.map(|channel_id| LogicEvent::DirectMessageOpened {
                        requested,
                        channel_id,
                    }),
                );
            }
            SyncEvent::DocumentMaterialized { document_id } => {
                self.new_spaces.remove(&document_id);
                let pending = match self.documents.get_mut(&document_id) {
                    Some(doc_state) => {
                        doc_state.existence = crate::Existence::OnRelay;
                        doc_state.creating = LazyCreate::Idle;
                        std::mem::take(&mut doc_state.pending_updates)
                    }
                    None => Vec::new(),
                };
                self.creation_answered(document_id);
                if self.ws_connected() {
                    self.ws_send(&WsClientMsg::Subscribe { document_id });
                }
                crate::log::info!(
                    "Sync: document {document_id:?} materialized, flushing {} update(s)",
                    pending.len()
                );
                for body in pending {
                    self.send_body(document_id, body);
                }
                self.flush_pending_uploads(document_id, None);
                self.flush_pending_invites(document_id, None);
                self.release_creations(document_id);
            }
            SyncEvent::DocumentCreateFailed {
                document_id,
                failure,
            } => {
                if let Some(doc_state) = self.documents.get_mut(&document_id) {
                    doc_state.creating = LazyCreate::Idle;
                }
                crate::log::error!("Sync: lazy create failed for {document_id:?}: {failure}");
                self.flush_pending_uploads(document_id, Some(&failure));
                self.flush_pending_invites(document_id, Some(&failure));
                self.refuse_creations(document_id);
                self.retry_creation(document_id, failure.failure);
            }
            SyncEvent::CreateRetry { document_id } => self.create_again(document_id),
            SyncEvent::HttpError {
                id,
                request,
                failure,
            } => {
                self.send_to_logic(LogicEvent::ApiError {
                    id: Some(id),
                    request,
                    failure,
                });
            }
            SyncEvent::InviteeKeyReady {
                id,
                document_id,
                user_id,
                display_name,
                email,
                email_proof,
                exchange_pub_key,
                signing_pub_key,
                fingerprint,
            } => {
                self.shown_identities.insert(
                    user_id,
                    ambre_crypto::IdentityKeys {
                        exchange: exchange_pub_key,
                        signing: signing_pub_key,
                    },
                );
                self.reply(
                    id,
                    RestEvent::InviteeKey {
                        document_id,
                        user_id,
                        display_name,
                        email,
                        email_proof,
                        keys: ambre_bus::RecipientKeys {
                            exchange: exchange_pub_key,
                            signing: signing_pub_key,
                        },
                        fingerprint,
                    },
                );
            }
            SyncEvent::MemberKeyReady {
                id,
                user_id,
                exchange_pub_key,
                signing_pub_key,
                fingerprint,
            } => {
                self.shown_identities.insert(
                    user_id,
                    ambre_crypto::IdentityKeys {
                        exchange: exchange_pub_key,
                        signing: signing_pub_key,
                    },
                );
                self.reply(
                    id,
                    RestEvent::MemberKey {
                        user_id,
                        keys: ambre_bus::RecipientKeys {
                            exchange: exchange_pub_key,
                            signing: signing_pub_key,
                        },
                        fingerprint,
                    },
                );
            }
            SyncEvent::InviteSent {
                id,
                document_id,
                user_id,
                display_name,
                inviter,
                invitee,
            } => {
                // This client signed the invitee into a Murmure log, as an
                // open would have verified them there (`SYNC-237`).
                if self
                    .documents
                    .get(&document_id)
                    .is_some_and(|doc| doc.doc_type == DocType::Murmure)
                {
                    self.murmure_roots.insert(invitee);
                }
                self.reply(
                    id,
                    RestEvent::InviteSent {
                        document_id,
                        user_id,
                        display_name,
                        inviter,
                    },
                );
            }
            SyncEvent::RevocationComplete {
                id,
                document_id,
                new_doc_key,
                link,
            } => {
                // A revoke by an owner is no departure (`SYNC-223`).
                let key = new_doc_key.id();
                self.install_key(document_id, new_doc_key, [link], None);
                self.send_to_logic(LogicEvent::KeyRotated { document_id });
                self.snapshot_after_rotation(document_id, key);
                self.reply(id, RestEvent::RevocationComplete { document_id });
                // The relay may push no frame of the removal: the call of the channel reads
                // the log this client just signed into (`CALL-136`).
                self.read_call_log(document_id);
            }
            SyncEvent::DocumentLeft { id, document_id } => {
                // Gone from the relay's list: nothing of this document is ours
                // to keep open (`SYNC-127`).
                self.documents.remove(&document_id);
                self.reply(id, RestEvent::DocumentLeft { document_id });
            }
            SyncEvent::DebtFound { document_id } => {
                if let Some(doc_state) = self.documents.get_mut(&document_id)
                    && doc_state.role.can_write_document()
                {
                    doc_state.rekey.found_debt();
                }
                self.drive_space_rotation(document_id);
            }
            SyncEvent::DebtSettled {
                document_id,
                new_doc_key,
                link,
                departed,
            } => {
                let key = new_doc_key.id();
                self.install_key(document_id, new_doc_key, [link], departed);
                self.send_to_logic(LogicEvent::KeyRotated { document_id });
                self.snapshot_after_rotation(document_id, key);
            }
            SyncEvent::DebtGone { document_id } => self.fetch_rotated_key(document_id),
            SyncEvent::DebtUnsettled {
                document_id,
                message,
            } => {
                crate::log::warning!(
                    "Sync: the owed rotation of {document_id:?} failed: {message}"
                );
                self.settle_failed(document_id);
            }
            SyncEvent::DocumentMembersReady {
                id,
                asked,
                document_id,
                word,
                rotation_owed,
                members,
                signing_keys,
                heads,
                writers,
                departed,
                revoked,
                root,
            } => {
                // The `meta` of a channel never opened walked its log: its
                // light subscriptions count the summaries of its writers
                // alone from now on (`RESID-032`).
                if !self.documents.contains_key(&document_id) {
                    self.light_walked(document_id, &writers);
                }
                // Keep presence resolvable as membership evolves. A document that
                // is not open locally has no session to refresh -- the next open
                // rebuilds the directory from scratch. An answer older than the
                // directory held changes nothing (`SYNC-037`).
                let mut word_changed = false;
                let mut reread = false;
                let mut role_changed = None;
                // The role this walk names for this client, when it names one
                // (`SYNC-377`, audit `W432`).
                let walked_role = walked_role(&members, self.user_id);
                let log_document = self.log_document(document_id);
                let fresh = match self.documents.get_mut(&document_id) {
                    Some(doc_state) if asked > doc_state.directory_held => {
                        doc_state.directory_held = asked;
                        doc_state.set_signing_keys(signing_keys);
                        // A walk that drops a writer the open walked is not
                        // the log the open checked: its word changes nothing
                        // (`SYNC-214`).
                        if doc_state.writers.grows_into(&writers) {
                            // A revoke that caps a writer below a delta this
                            // document applied leaves a write the log refuses
                            // in its state. The document is read again
                            // (`SYNC-300`).
                            if doc_state.applied_past_cap(&writers) {
                                reread = true;
                            }
                            // A listed name is checked against this walk
                            // (`SYNC-135`).
                            self.walked_writers.insert(log_document, writers.clone());
                            doc_state.set_writers(writers);
                            word_changed = doc_state.word != word;
                            doc_state.word = word;
                            if let Some(role) = walked_role.filter(|role| *role != doc_state.role) {
                                doc_state.role = role;
                                role_changed = Some(role);
                            }
                        } else {
                            crate::log::warning!(
                                "[Sync] doc={document_id}: a member listing walked a log that drops a writer; kept the log of the open"
                            );
                        }
                        // A leave owes a rotation the writer pays (`SYNC-128`).
                        // A departure past the one the current key was
                        // checked against owes it too, whatever the relay
                        // says: the leaver holds that key (`SYNC-223`). A
                        // walk that drops a writer still counts here, since a
                        // debt recorded costs one rotation and no secret.
                        let left = departed > doc_state.departed;
                        if left {
                            doc_state.departed = departed;
                        }
                        if (rotation_owed == ambre_core::RotationDebt::Owed || left)
                            && doc_state.role.can_write_document()
                        {
                            doc_state.rekey.found_debt();
                        }
                        // A revoke whose key the current key does not lead to
                        // left this client sealing under a key the revoked
                        // member holds. Edits wait for that key, which is
                        // fetched now in case the relay withheld its notice
                        // (`SYNC-224`).
                        let behind = revoked
                            .filter(|_| doc_state.role.can_write_document())
                            .filter(|revoke| doc_state.key_named(revoke.key).is_none());
                        if let Some(revoke) = behind {
                            doc_state.rekey.await_key(revoke.key);
                        }
                        Some(behind.is_some())
                    }
                    _ => None,
                };
                // A walk that finds the log rooted outside its space ends the
                // open, whatever an earlier walk accepted (`SYNC-231`).
                let rooted_outside =
                    fresh.is_some() && root == crate::membership_log::Root::Stranger;
                if rooted_outside {
                    self.fail_rooted_outside(document_id);
                } else if let Some(behind) = fresh {
                    if behind {
                        self.fetch_rotated_key(document_id);
                    }
                    self.check_served_heads(document_id, asked, heads);
                    // A delta held for its signer is settled by the writers
                    // this answer walked (`SYNC-211`).
                    self.settle_unvouched(document_id, asked);
                    // The answer of a walk owed lets the document land and
                    // seal again (`SYNC-232`).
                    self.release_walk(document_id, asked);
                    self.drive_space_rotation(document_id);
                }
                if word_changed {
                    self.space_word_changed(document_id);
                }
                if let Some(role) = role_changed {
                    self.send_to_logic(LogicEvent::DocumentRole { document_id, role });
                }
                if reread {
                    crate::log::warning!(
                        "[Sync] doc={document_id}: a revoke capped a writer below a delta applied; reading the document again"
                    );
                    self.send_to_logic(LogicEvent::DocumentReread { document_id });
                }
                match id {
                    Some(id) => self.reply(
                        id,
                        RestEvent::DocumentMembers {
                            document_id,
                            members,
                        },
                    ),
                    // A refresh no view asked for: the view takes its rows
                    // from this answer rather than asking again (`SYNC-151`).
                    None if fresh.is_some() => self.send_to_logic(LogicEvent::MembersChanged {
                        document_id,
                        members,
                    }),
                    None => {}
                }
            }
            SyncEvent::DocumentMembersFailed { document_id, asked } => {
                self.listing_failed(document_id, asked);
            }
            SyncEvent::MemberRoleUpdatedEvent {
                id,
                document_id,
                user_id,
                role,
            } => {
                self.reply(
                    id,
                    RestEvent::MemberRoleUpdated {
                        document_id,
                        user_id,
                        role,
                    },
                );
            }
            SyncEvent::KeyRotated {
                document_id,
                new_doc_key,
                links,
                departed,
            } => {
                // Swap the local key cache. This is the remaining-member path: a
                // rotation is not a revocation. Nothing is reported as a member
                // loss here; a revoked user is told via `DocumentRevoked`.
                self.install_key(document_id, new_doc_key, links, departed);
            }
            SyncEvent::UncheckedKeyRotated {
                document_id,
                new_doc_key,
            } => {
                // A document opened while the fetch ran takes no unchecked
                // key. It asks again, and that fetch checks (`SYNC-355`,
                // audit `W600`).
                if self.documents.contains_key(&document_id) {
                    crate::log::warning!(
                        "[Sync] doc={document_id}: a rotated key fetched before the open was not checked; fetching it again"
                    );
                    self.fetch_rotated_key(document_id);
                } else {
                    self.rekey_light(document_id, new_doc_key);
                }
            }
            SyncEvent::MediaUploaded {
                id,
                document_id,
                content_hash,
            } => {
                self.reply(
                    id,
                    RestEvent::MediaUploaded {
                        document_id,
                        content_hash,
                    },
                );
            }
            SyncEvent::MediaErased {
                id,
                document_id,
                content_hash,
            } => {
                self.reply(
                    id,
                    RestEvent::MediaErased {
                        document_id,
                        content_hash,
                    },
                );
            }
            SyncEvent::MediaDownloaded {
                id,
                document_id,
                content_hash,
                data,
            } => {
                self.reply(
                    id,
                    RestEvent::MediaDownloaded {
                        document_id,
                        content_hash,
                        data,
                    },
                );
            }
            SyncEvent::SnapshotFetched {
                document_id,
                snapshot_id,
                covered_seq,
                blob,
            } => self.adopt_fetched_snapshot(document_id, snapshot_id, covered_seq, blob),
            SyncEvent::UploadCapped {
                document_id,
                upload,
            } => self.hold_capped_upload(document_id, upload),
            SyncEvent::SnapshotUploaded {
                document_id,
                snapshot_id,
            } => {
                // Adopt the freshly uploaded snapshot as the current parent and
                // release anything quarantined under it (mirrors the remote
                // `SnapshotAvailable` path).
                self.snapshot_known(document_id, snapshot_id);
            }
        }
    }
}

/// The role a walked listing names for `me`. A row the log verifies gives
/// its logged role, and a row it removed the read-only one. A row the log
/// does not reach gives nothing, so the role held stays (`SYNC-377`).
fn walked_role(members: &[ambre_bus::MemberInfo], me: Option<Id<User>>) -> Option<Role> {
    let me = me?;
    let row = members.iter().find(|member| member.user_id == me)?;
    match row.standing {
        ambre_bus::MemberStanding::Verified => Some(row.role)
            .filter(|role| role.is_valid_for_document())
            .or(Some(Role::Viewer)),
        ambre_bus::MemberStanding::Revoked => Some(Role::Viewer),
        ambre_bus::MemberStanding::Unverified => None,
    }
}
