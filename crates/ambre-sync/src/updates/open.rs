//! An open waits for the session keys, then fetches the members, the key
//! links and the snapshot of the document, and unwraps its key.

use super::*;

impl SyncState {
    /// Whether this device ever walked the log of `log_document`, in this
    /// session or an earlier one (`SYNC-381`).
    pub(super) fn log_walk(&self, log_document: Id<Document>) -> crate::LogWalk {
        <crate::LogWalk as ambre_core::flag::Flag>::from_bool(
            self.log_footings.contains_key(&log_document)
                || self.kept_logs.contains_key(&log_document),
        )
    }

    /// Replay every open that arrived before the session was ready. Called once
    /// the session keys land (`SessionReady` / `AccountCreated`), after the WS is
    /// (re)opened, so each queued document fetches its real key and hydrates.
    pub(crate) fn flush_pending_opens(&mut self) {
        for (document_id, doc_type) in std::mem::take(&mut self.pending_opens) {
            self.handle_open_document(document_id, doc_type);
        }
    }

    pub(crate) fn handle_open_document(&mut self, document_id: Id<Document>, doc_type: DocType) {
        // The type comes from the relay's word, and a Murmure label checks
        // the key against a channel's log. An open under another type claims the document for the
        // session and drops a key a Murmure open installed (`SYNC-260`).
        if doc_type == DocType::Murmure && self.typed_opens.contains(&document_id) {
            crate::log::warning!(
                "Sync: open of {document_id:?} as Murmure refused: held as another type"
            );
            return;
        }
        if doc_type != DocType::Murmure {
            self.typed_opens.insert(document_id);
            if self
                .documents
                .get(&document_id)
                .is_some_and(|doc| doc.doc_type == DocType::Murmure)
            {
                self.documents.remove(&document_id);
            }
        }
        self.open_session(document_id, doc_type);
    }

    /// The open of `document_id` once its type claimed it, or with no claim
    /// at all for a census (`SYNC-312`, `SYNC-314`).
    pub(crate) fn open_session(&mut self, document_id: Id<Document>, doc_type: DocType) {
        // Without session keys we cannot authenticate the members fetch or unwrap
        // the document key. Opening now would insert a local-only doc with a
        // throwaway key and never hydrate. Queue it until the session is ready.
        // (Only in the real wasm path; the mock/host path has `event_tx == None`
        // and seeds keys synchronously.)
        if self.event_tx.is_some() && self.signing_key.is_none() {
            crate::log::info!("Sync: queuing OpenDocument {document_id:?} until session ready");
            self.pending_opens.push((document_id, doc_type));
            return;
        }
        self.issue_session_identity(document_id);
        // An evicted document resumes after what its local copy holds
        // (`RESID-010`).
        let resume = self.take_light(document_id);

        let event_tx = self.event_tx.clone();

        if let Some(tx) = event_tx {
            self.opening.insert(document_id, None);
            let api_base = self.api_base.clone();
            let url_scheme = self.url_scheme;
            let doc_id = document_id;
            let own = self.exchange_key.clone().map(|ek| self.own_keys_with(ek));
            let auth = self.auth_context();
            // Needed inside the task to pick our own row out of the members
            // response. `None` only before the session is ready, which the guard
            // above already excluded on the wasm path.
            let my_user_id = self.user_id;
            let rule = self.log_rule(document_id);
            let log_document = self.log_document(document_id);
            // A snapshot this user confirmed alone is this user's own work, and
            // opens as it is (`AUTHOR-022` reads another user's).
            let own_key = self.author_pub_key();
            let roots = self.roots(document_id, doc_type);
            // A footing outlives the close of its document, so a reopen in
            // the same session stands on it (audit `W200`).
            let held = self.log_footings.get(&log_document).copied();
            let walked = self.log_walk(log_document);
            crate::spawn(Self::open_from_relay(
                RelayOpen {
                    api_base,
                    url_scheme,
                    doc_id,
                    doc_type,
                    own,
                    auth,
                    my_user_id,
                    rule,
                    log_document,
                    own_key,
                    resume,
                    roots,
                    held,
                    walked,
                    logic_tx: self.logic_tx.clone(),
                },
                tx,
            ));
        } else {
            self.documents.insert(
                document_id,
                SyncDocumentState::opened(
                    document_id,
                    crate::vouched::Vouched::generate(),
                    doc_type,
                    crate::Existence::LocalOnly,
                ),
            );
            if self.ws_connected() {
                self.ws_send(&WsClientMsg::Subscribe { document_id });
            }
            crate::log::info!("Sync: OpenDocument {document_id:?}");
        }
    }

    /// The open of `document_id` ended with no document, for `cause`.
    pub(crate) fn open_failed(&mut self, document_id: Id<Document>, cause: OpenFailure) {
        self.opening.remove(&document_id);
        self.resumed_clocks.remove(&document_id);
        crate::log::error!("Sync: open document {document_id:?} failed: {cause:?}");
        self.send_to_logic(LogicEvent::DocumentOpenFailed { document_id, cause });
        self.pins_open_failed(document_id);
    }

    /// Reopens a document on the session this client still holds for it. The
    /// key of that session is the one its creation sends, and its edits wait
    /// there (`SYNC-380`).
    pub(crate) fn reopen_local(&mut self, document_id: Id<Document>) {
        let release = self.opening.remove(&document_id).flatten();
        self.resumed_clocks.remove(&document_id);
        let Some(doc_state) = self.documents.get_mut(&document_id) else {
            return;
        };
        doc_state.released = None;
        let role = doc_state.role;
        self.send_to_logic(LogicEvent::ConnectionStatus {
            document_id,
            connected: ambre_core::LinkState::connected_if(self.ws_connected()),
        });
        self.send_to_logic(LogicEvent::DocumentReady { document_id, role });
        self.flush_pre_session_updates(document_id);
        if let Some(applied) = release {
            self.handle_release_document(document_id, applied);
        }
    }

    /// The open of `open.doc_id` from the relay, off the select loop. It
    /// fetches the members, the key links and the snapshot, then answers
    /// through `tx` with [`SyncEvent::OpenDocumentReady`] or
    /// [`SyncEvent::OpenDocumentFailed`].
    // The task runs in the `spawn_local` of the browser path, which no host
    // test reaches, so cargo-mutants skips it.
    #[cfg_attr(test, mutants::skip)]
    async fn open_from_relay(open: RelayOpen, tx: ambre_bus::conduit::UnboundedSender<SyncEvent>) {
        let RelayOpen {
            api_base,
            url_scheme,
            doc_id,
            doc_type,
            own,
            auth,
            my_user_id,
            rule,
            log_document,
            own_key,
            resume,
            roots,
            held,
            walked,
            logic_tx,
        } = open;
        let proof_reach = if log_document == doc_id && rule.space.is_none() {
            ambre_bus::ProofReach::Alone
        } else {
            ambre_bus::ProofReach::Followed
        };
        let members_url = crate::http::Url::<crate::http::ApiRoot>::of(url_scheme, &api_base)
            .route(format!("/documents/{doc_id}/members"));
        // 404 -> the doc does not exist server-side yet (local-only):
        // generate a fresh key and defer creation to the first update.
        let mut writers = membership_log::Writers::Unchecked;
        let mut confirmers = membership_log::Confirmers::Unchecked;
        let mut departed = None;
        let mut link_signers = membership_log::LinkSigners::Unchecked;
        let mut named_key = None;
        let mut vouch = None;
        let mut word = None;
        let mut members = Vec::new();
        let answer = MembersAnswer::classify(
            http::get_json_opt_auth::<http::MembersResponse>(&members_url, auth.clone()).await,
        );
        let (doc_key, existence, signing_keys, role, rotation_owed) = match answer {
            MembersAnswer::Exists(resp) => match &own {
                Some(own) => match Self::opened_from_members(
                    &resp,
                    (log_document, doc_id),
                    own,
                    my_user_id,
                    &rule,
                    &roots,
                    held,
                ) {
                    // The settings of a user live in a document only that
                    // user ever held. Otherwise a writer the relay chose reads
                    // and sets them (`SETTINGS-067`, audit `W711`).
                    Ok(o)
                        if doc_type == DocType::Settings
                            && o.alone == crate::updates::members_answer::BoundAlone::Shared =>
                    {
                        crate::log::warning!(
                            "Sync: open of {doc_id:?}: a settings document another member held"
                        );
                        let _ = tx.send(SyncEvent::OpenDocumentFailed {
                            document_id: doc_id,
                            cause: OpenFailure::KeyUnsigned,
                        });
                        return;
                    }
                    Ok(o) => {
                        writers = o.writers;
                        confirmers = o.confirmers;
                        departed = o.departed;
                        link_signers = o.link_signers;
                        members = o.members;
                        named_key = o.named_key;
                        vouch = Some(o.vouch);
                        word = Some((o.word, o.heads));
                        (
                            Some(o.doc_key),
                            crate::Existence::OnRelay,
                            o.signing_keys,
                            o.role,
                            o.rotation_owed,
                        )
                    }
                    Err((cause, _)) => {
                        crate::log::warning!("Sync: cannot unwrap the key of {doc_id:?}");
                        let _ = tx.send(SyncEvent::OpenDocumentFailed {
                            document_id: doc_id,
                            cause,
                        });
                        return;
                    }
                },
                None => {
                    crate::log::warning!("Sync: open of {doc_id:?}: session not ready");
                    let _ = tx.send(SyncEvent::OpenDocumentFailed {
                        document_id: doc_id,
                        cause: OpenFailure::Transient,
                    });
                    return;
                }
            },
            MembersAnswer::Absent => match absence(doc_type, &roots, walked) {
                Absence::Fails(cause) => {
                    crate::log::warning!("Sync: open of {doc_id:?}: a known document reads absent");
                    let _ = tx.send(SyncEvent::OpenDocumentFailed {
                        document_id: doc_id,
                        cause,
                    });
                    return;
                }
                // The document is local-only. No members response means no
                // directory: a local-only doc has no peers to resolve presence
                // for anyway, and its creator owns it.
                Absence::OpensLocal => (
                    None,
                    crate::Existence::LocalOnly,
                    Vec::new(),
                    Role::Owner,
                    ambre_core::RotationDebt::Settled,
                ),
            },
            // A failed request says nothing about the document. Opening it
            // local-only would mint a throwaway key and edit a copy nobody
            // receives, so the open fails and the user may retry (`SYNC-040`).
            MembersAnswer::Failed(error) => {
                log_members_failure(doc_id, &error);
                let _ = tx.send(SyncEvent::OpenDocumentFailed {
                    document_id: doc_id,
                    cause: members_failure_cause(&error),
                });
                return;
            }
        };
        // The chain opens what was sealed before the last rotation,
        // the snapshot among it (`SYNC-117`, `SYNC-119`).
        // A link counts only when a writer the log names signed it
        // (`SYNC-121`).
        // The key must be one a writer named (`SYNC-200`). A failed fetch of
        // the links thus fails the open as one a later open may clear.
        let links = if existence == crate::Existence::OnRelay {
            match http::try_fetch_key_links(url_scheme, &api_base, doc_id, auth.clone()).await {
                Ok(links) => crate::chain::signed_by_writers(links, &link_signers),
                Err(error) => {
                    crate::log::warning!("Sync: key links of {doc_id:?} unavailable: {error}");
                    let _ = tx.send(SyncEvent::OpenDocumentFailed {
                        document_id: doc_id,
                        cause: OpenFailure::Transient,
                    });
                    return;
                }
            }
        } else {
            Vec::new()
        };
        if let Some(Err((cause, message))) = doc_key
            .as_ref()
            .map(|key| Self::named_key_holds(log_document, key, named_key, &links))
        {
            crate::log::warning!("Sync: open of {doc_id:?}: {message}");
            let _ = tx.send(SyncEvent::OpenDocumentFailed {
                document_id: doc_id,
                cause,
            });
            return;
        }
        let mut footing = None;
        // The key becomes the key of the open only through the checks, or
        // as a fresh draw for a document only this client holds (`SYNC-357`).
        let served = doc_key.zip(vouch).map(|(key, v)| {
            v.accept(log_document, key, &links)
                .map(|(key, accepted)| (v.proved(), key, accepted))
        });
        let doc_key = match served {
            Some(Err(refusal)) => {
                crate::log::warning!("Sync: open of {doc_id:?}: key refused: {refusal:?}");
                let _ = tx.send(if refusal == crate::key_vouch::KeyRefusal::Unpinned {
                    SyncEvent::OpenUnpinned {
                        document_id: doc_id,
                        doc_type,
                    }
                } else {
                    SyncEvent::OpenDocumentFailed {
                        document_id: doc_id,
                        cause: refusal.open_failure(),
                    }
                });
                return;
            }
            // The members of an accepted log land before the open does, so
            // no open the Logic thread asks after it misses them.
            Some(Ok((proved, key, accepted))) => {
                // Each write on the log stands on what the open accepted
                // (audit `P26`).
                footing = accepted;
                if let Some(vouched) = roots_vouched(doc_type, members) {
                    let _ = tx.send(vouched);
                }
                // The log proved the pin, or the root of a Murmure open, which
                // then outlives the session (`SYNC-238`, `SYNC-242`).
                if let Some(inviter) = proved {
                    let _ = logic_tx.send(LogicEvent::InviterProven {
                        document_id: doc_id,
                        rooted: proof_reach,
                        inviter,
                    });
                }
                key
            }
            // No members answer: the document lives here alone, under a key
            // this client draws.
            None => crate::vouched::Vouched::generate(),
        };
        // Download the latest snapshot (when one exists) so the open
        // seeds from compacted state instead of replaying every delta
        // since genesis. Two server round-trips: `GET /snapshot` for the
        // latest id + key + covered seq (404 when never snapshotted), then
        // `POST /snapshot/download-url` for a presigned S3 GET. Returns the
        // sealed blob, the real snapshot id (to register as a known parent)
        // and the covered seq (to gate the post-open `RequestMissing`).
        //
        // A snapshot is opened from whole only under a confirmation another
        // member signed, or when this user built it (`AUTHOR-030`). Any other
        // is held back until the replay is done, then checked. The open starts
        // from a trusted reference, or from the first delta (`AUTHOR-022`).
        let mut held_snapshot = None;
        let mut fallback = None;
        let mut answer = crate::document::SnapshotAnswer::Unproven;
        let (snapshot_payload, downloaded_snapshot_id, covered_seq) = if existence
            == crate::Existence::OnRelay
        {
            let meta_url = crate::http::Url::<crate::http::ApiRoot>::of(url_scheme, &api_base)
                .route(format!("/documents/{doc_id}/snapshot"));
            match http::get_json_opt_auth::<http::SnapshotMetadataResponse>(&meta_url, auth.clone())
                .await
            {
                Ok(Some(meta)) => {
                    let plan =
                        crate::snapshot_trust::open_start(&meta, own_key.as_ref(), &confirmers);
                    if let Some(held) = plan.held {
                        let blob = http::download_snapshot(
                            url_scheme,
                            &api_base,
                            doc_id,
                            held.snapshot_id,
                            auth.clone(),
                        )
                        .await;
                        held_snapshot = blob.map(|blob| HeldSnapshot {
                            snapshot_id: held.snapshot_id,
                            covered_seq: held.covered_seq,
                            blob,
                        });
                    }
                    let start_covered = plan
                        .start
                        .map_or(Seq::<Relay>::ZERO, |s| s.named.covered_seq);
                    // The local copy already folds in the relay's
                    // snapshot: no download, and the replay starts
                    // after the copy's horizon (`RESID-010`).
                    let resumed = resume.filter(|horizon| light::resumes(*horizon, start_covered));
                    let payload = match (plan.start, resumed) {
                        (Some(start), None) => match http::download_snapshot(
                            url_scheme,
                            &api_base,
                            doc_id,
                            start.named.snapshot_id,
                            auth.clone(),
                        )
                        .await
                        {
                            // The confirmation names the blob downloaded
                            // (`AUTHOR-031`, audit `W101`).
                            Some(blob) if start.holds(doc_id, &blob) => Some(StartBlob {
                                blob,
                                author: start.named.author,
                                proof: start.proof(),
                            }),
                            // A confirmation over another blob trusts
                            // nothing. The open replays from the first
                            // delta, and a latest snapshot is checked once
                            // the replay is done (`AUTHOR-022`).
                            Some(blob) => {
                                crate::log::warning!(
                                    "Sync: open of {doc_id:?}: the confirmation names another blob"
                                );
                                if plan.held.is_none() {
                                    held_snapshot = Some(HeldSnapshot {
                                        snapshot_id: start.named.snapshot_id,
                                        covered_seq: start.named.covered_seq,
                                        blob,
                                    });
                                }
                                None
                            }
                            None => None,
                        },
                        _ => None,
                    };
                    // A start past a cap opens nothing (`SYNC-304`). The
                    // reference beside it is fetched, so the open replays
                    // from its horizon, not from the first delta
                    // (`SYNC-307`).
                    if let (Some(start), Some(start_named), Some(reference)) =
                        (&payload, plan.start, plan.fallback)
                    {
                        let served = pipeline::ServedSnapshot {
                            snapshot_id: start_named.named.snapshot_id,
                            covered_seq: start_named.named.covered_seq,
                        };
                        if start_past_cap(start, doc_id, served, &writers) {
                            fallback = http::download_snapshot(
                                url_scheme,
                                &api_base,
                                doc_id,
                                reference.named.snapshot_id,
                                auth.clone(),
                            )
                            .await
                            .filter(|blob| reference.holds(doc_id, blob))
                            .map(|blob| FallbackStart {
                                start: StartBlob {
                                    blob,
                                    author: reference.named.author,
                                    proof: reference.proof(),
                                },
                                served: pipeline::ServedSnapshot {
                                    snapshot_id: reference.named.snapshot_id,
                                    covered_seq: reference.named.covered_seq,
                                },
                            });
                        }
                    }
                    let snap_id = plan.start.map(|s| s.named.snapshot_id);
                    // Only gate on the covered seq if the blob actually
                    // downloaded; otherwise a failed fetch would skip
                    // history that was never applied (data loss).
                    match (payload, resumed) {
                        (Some(payload), _) => (Some(payload), snap_id, start_covered),
                        (None, Some(horizon)) => (None, snap_id, horizon),
                        (None, None) => (None, None, Seq::<Relay>::ZERO),
                    }
                }
                // No snapshot yet, or a transient error: fall back to the
                // full delta replay (RequestMissing from seq 0) on open.
                // With no snapshot on the relay, a local copy still
                // spares the replay of what it holds (`RESID-010`).
                Ok(None) => {
                    answer = crate::document::SnapshotAnswer::Absent;
                    (None, None, resume.unwrap_or(Seq::<Relay>::ZERO))
                }
                Err(_) => (None, None, Seq::<Relay>::ZERO),
            }
        } else {
            (None, None, Seq::<Relay>::ZERO)
        };
        // Register the downloaded snapshot's real id as the known parent so
        // post-snapshot deltas are not quarantined. Without a download, fall
        // back to the deterministic genesis id (deltas authored before any
        // snapshot upload are all parented on it). Genesis stays seeded in
        // `SyncDocumentState::new` regardless, covering mixed histories.
        let snapshot_id = downloaded_snapshot_id.unwrap_or_else(|| Id::<Snapshot>::genesis(doc_id));
        let _ = tx.send(SyncEvent::OpenDocumentReady {
            document_id: doc_id,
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
        });
        // After the open, which made the session the footing lands on.
        if let Some(footing) = footing {
            let _ = tx.send(SyncEvent::FootingAdvanced {
                document_id: doc_id,
                footing,
            });
        }
        // After the open, which made the session the word lands on.
        if let Some((word, heads)) = word {
            let _ = tx.send(SyncEvent::LogWalked {
                document_id: doc_id,
                word,
                heads,
            });
        }
    }

    /// Opens the DocumentKey from the server's member list, as the test
    /// account of the exchange key `exchange_key`.
    ///
    /// 1. Finds our own [`MemberEntry`] by its exchange key.
    /// 2. Opens its copy of version 2 with the account's X-Wing key, under
    ///    the signing key of the wrapper the row names (`SYNC-345`).
    ///
    /// It runs no check of an open, so no product path calls it: a path that
    /// unwraps a key calls [`members_key_via`] (audit `P45`).
    #[cfg(test)]
    pub(crate) fn unwrap_document_key(
        exchange_key: &x25519_dalek::StaticSecret,
        document: Id<Document>,
        members: &[http::MemberEntry],
    ) -> Result<DocumentKey, crate::error::SyncError> {
        let own = crate::sharing::OwnKeys::test(exchange_key);
        Self::unwrap_anchored(&own, document, members).map(|(key, _)| key)
    }

    /// Unwraps our own copy of the key, and the anchor of the membership log
    /// sealed beside it (`SYNC-104`). The copy must be a wrap for `document`.
    /// That is the document whose rows the answer serves, the `meta` of a
    /// document of a channel (`SRV-272`, audit `P59`).
    pub(crate) fn unwrap_anchored(
        own: &crate::sharing::OwnKeys,
        document: Id<Document>,
        members: &[http::MemberEntry],
    ) -> Result<
        (DocumentKey, Option<FixedBytes<ambre_protocol::EntryDigest>>),
        crate::error::SyncError,
    > {
        crate::sharing::unwrap_own(
            own,
            document,
            // A row whose exchange key does not parse is no row of ours.
            members.iter().filter_map(|m| {
                Some((
                    m.exchange_pub_key.key()?,
                    &m.doc_key_enc,
                    m.wrapper_exchange_pub_key.key(),
                    m.wrapper_signing_pub_key.key(),
                ))
            }),
        )
    }

    /// Tells the Logic thread the PeerID this session writes `document_id`
    /// under, with its signed registry entry (`AUTHOR-001`, `AUTHOR-019`).
    ///
    /// The nonce is drawn on the first open and kept until the close, so each
    /// open draws a new one (`AUTHOR-002`). A second open of a document still
    /// open keeps it: the operations already written must keep deriving. Without
    /// a signing key or a user, nothing is sent, and the Logic thread applies
    /// no edit.
    pub(crate) fn issue_session_identity(&mut self, document_id: Id<Document>) {
        let (Some(signing_key), Some(user)) = (self.signing_key.as_ref(), self.user_id) else {
            return;
        };
        let nonce = *self
            .session_nonces
            .entry(document_id)
            .or_insert_with(ambre_crypto::peer::draw_nonce);
        let (peer, entry) =
            ambre_crypto::peer::session_identity(signing_key, user, document_id, nonce);
        self.send_to_logic(LogicEvent::SessionIdentity {
            document_id,
            peer,
            entry,
            nonce,
        });
    }
}

impl crate::SyncDocumentState {
    /// Takes over what `earlier`, the session a reopen replaces, still owes
    /// the relay (`SYNC-380`). The edits, files and invites wait for the
    /// creation. The frames sent wait for their echo.
    pub(crate) fn take_unsent(&mut self, earlier: Self) {
        self.creating = earlier.creating;
        self.pending_updates = earlier.pending_updates;
        self.pending_uploads = earlier.pending_uploads;
        self.pending_invites = earlier.pending_invites;
        self.rekey = earlier.rekey;
        self.local_clock = earlier.local_clock;
    }
}
