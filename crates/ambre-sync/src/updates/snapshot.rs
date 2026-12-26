//! A snapshot the relay announces is fetched and handed to the Logic thread
//! to check. Its verdict is posted back as a vouch. A snapshot this client
//! builds is sealed and uploaded.

use super::*;

impl SyncState {
    /// Fetch a snapshot a peer announced, so its contents reach the Logic thread
    /// before it counts as a known parent (`SYNC-030`). The answer comes back as
    /// [`SyncEvent::SnapshotFetched`]. Off the wasm path there is no object
    /// storage: the snapshot stays unknown, and its updates stay quarantined.
    pub(crate) fn fetch_announced_snapshot(
        &mut self,
        document_id: Id<Document>,
        snapshot_id: Id<Snapshot>,
        covered_seq: Seq<Relay>,
    ) {
        let Some(doc_state) = self.documents.get_mut(&document_id) else {
            crate::log::warning!("Sync: SnapshotAvailable for unopened doc {document_id:?}");
            return;
        };
        if doc_state.known_snapshots.contains(&snapshot_id) {
            // Our own upload, or one already applied.
            return;
        }
        let Some(tx) = self.event_tx.clone() else {
            crate::log::info!("Sync: snapshot {snapshot_id:?} announced, no storage");
            return;
        };
        // One fetch per document: an announce that comes while one runs waits
        // for it, and only the latest one waits (`SYNC-362`, audit `W630`).
        let Some((snapshot_id, covered_seq)) =
            doc_state.snapshot_fetch.announce(snapshot_id, covered_seq)
        else {
            return;
        };
        let api_base = self.api_base.clone();
        let url_scheme = self.url_scheme;
        let auth = self.auth_context();
        crate::spawn(async move {
            let dl_url = crate::http::Url::<crate::http::ApiRoot>::of(url_scheme, &api_base)
                .route(format!("/documents/{document_id}/snapshot/download-url"));
            let body = http::SnapshotDownloadUrlRequest { snapshot_id };
            let blob = match http::post_json_auth::<_, http::SnapshotDownloadUrlResponse>(
                &dl_url, &body, auth,
            )
            .await
            {
                Ok(resp) => http::fetch_bytes(&resp.download_url).await.ok(),
                Err(_) => None,
            };
            let _ = tx.send(SyncEvent::SnapshotFetched {
                document_id,
                snapshot_id,
                covered_seq,
                blob,
            });
        });
    }

    /// Hand a fetched snapshot to the Logic thread to check, then register it
    /// as known and release what waited on it (`SYNC-030`). The snapshot is
    /// pending: the client holds the deltas it covers, so it checks them
    /// rather than import it (`AUTHOR-016`). Each delta parented on it is
    /// signed, so none waits on the verdict. A snapshot that did not arrive,
    /// or does not open, is reported and stays unknown.
    pub(crate) fn adopt_fetched_snapshot(
        &mut self,
        document_id: Id<Document>,
        snapshot_id: Id<Snapshot>,
        covered_seq: Seq<Relay>,
        blob: Option<Payload<pipeline::FetchedBlob>>,
    ) {
        let Some(doc_state) = self.documents.get_mut(&document_id) else {
            return;
        };
        // The fetch ended: the announce that waited, if any, runs next.
        let waiting = doc_state.snapshot_fetch.ended();
        if let Some((next_id, next_seq)) = waiting {
            self.fetch_announced_snapshot(document_id, next_id, next_seq);
        }
        let Some(doc_state) = self.documents.get_mut(&document_id) else {
            return;
        };
        let opened = match blob {
            Some(blob) => doc_state
                .open_signed_snapshot(
                    &blob,
                    pipeline::ServedSnapshot {
                        snapshot_id,
                        covered_seq,
                    },
                )
                // The digest of the blob this client checks, which its
                // confirmation names (audit `W101`).
                .map(|opened| (opened, pipeline::blob_digest(&blob)))
                .map_err(Some),
            None => Err(None),
        };
        match opened {
            Ok((opened, digest)) => {
                let OpenedCheck {
                    payload,
                    author,
                    own_clock,
                } = opened;
                doc_state.checks.insert(
                    snapshot_id,
                    PendingCheck {
                        author,
                        covered_seq,
                        blob: digest,
                        payload: None,
                        own_clock,
                    },
                );
                self.send_to_logic(LogicEvent::PendingSnapshot {
                    document_id,
                    snapshot_id,
                    covered_seq,
                    payload,
                    purpose: SnapshotPurpose::Confirm,
                });
                self.snapshot_known(document_id, snapshot_id);
            }
            // The walk of the log owed decides the writers first: the
            // snapshot is fetched again once it answers (`SYNC-234`).
            Err(Some(pipeline::PipelineError::LogUnsettled)) => {
                match doc_state.gate.defer_snapshot(snapshot_id, covered_seq) {
                    crate::channels::Deferral::Held | crate::channels::Deferral::Dropped => {}
                    crate::channels::Deferral::Overflow => {
                        crate::log::warning!(
                            "Sync: snapshot {snapshot_id:?} dropped while the log walks"
                        );
                        self.send_to_logic(LogicEvent::SyncWarning {
                            document_id,
                            code: SyncWarningCode::QuarantineOverflow,
                        });
                    }
                }
            }
            Err(error) => {
                match error {
                    Some(e) => {
                        crate::log::warning!(
                            "Sync: a snapshot of {document_id:?} does not open: {e}"
                        )
                    }
                    None => {
                        crate::log::warning!("Sync: a snapshot of {document_id:?} did not download")
                    }
                }
                self.send_to_logic(LogicEvent::SyncWarning {
                    document_id,
                    code: SyncWarningCode::DecryptFailed,
                });
            }
        }
    }

    /// Act on the Logic thread's verdict on a snapshot (`AUTHOR-016`,
    /// `AUTHOR-017`, `AUTHOR-022`). Operations only the snapshot holds pass
    /// when their registry entry resolves to its author, and to nobody else
    /// (`AUTHOR-021`). A pending snapshot that passes is confirmed, and one
    /// that contradicts a delta is reported. On open, one that passes is
    /// adopted, and any other leaves the document on its reference.
    ///
    /// Returns what the relay is to be told about a pending snapshot, which
    /// the caller posts with [`send_vouch`].
    pub(crate) fn handle_snapshot_verdict(
        &mut self,
        document_id: Id<Document>,
        snapshot_id: Id<Snapshot>,
        purpose: SnapshotPurpose,
        verdict: SnapshotVerdict,
    ) -> Option<Vouch> {
        let doc_state = self.documents.get_mut(&document_id)?;
        let Some(check) = doc_state.checks.remove(&snapshot_id) else {
            crate::log::warning!("Sync: a verdict on snapshot {snapshot_id:?} nobody asked for");
            return None;
        };
        let passes = match &verdict {
            SnapshotVerdict::Match { extras } => extras.iter().all(|(peer, bytes)| {
                bytes.read().is_some_and(|entry| {
                    ambre_crypto::peer::entry_resolves(&entry, document_id, *peer, &check.author)
                })
            }),
            SnapshotVerdict::Mismatch | SnapshotVerdict::Unchecked => false,
        };
        let mismatch = verdict == SnapshotVerdict::Mismatch;
        let role = doc_state.role;
        match purpose {
            SnapshotPurpose::Open if passes => {
                if let Some(payload) = check.payload {
                    // The deltas of its author that the relay trimmed reach
                    // the document in this snapshot alone (`SYNC-300`).
                    if let Some(clock) = check.own_clock {
                        doc_state.note_applied(&check.author, clock);
                    }
                    doc_state.current_snapshot_id = snapshot_id;
                    self.send_to_logic(LogicEvent::RemoteSnapshot {
                        document_id,
                        payload,
                        covered_seq: check.covered_seq,
                    });
                }
                // The open waited on this verdict (`check_held_snapshot`).
                self.send_to_logic(LogicEvent::DocumentReady { document_id, role });
                None
            }
            SnapshotPurpose::Open => {
                crate::log::warning!(
                    "Sync: snapshot {snapshot_id:?} of {document_id:?} refused \
                     (mismatch: {mismatch})"
                );
                self.send_to_logic(LogicEvent::DocumentReady { document_id, role });
                None
            }
            SnapshotPurpose::Confirm if passes => {
                // A state that holds a write the walk refuses is read again,
                // and vouches for nothing at the head it signs (`AUTHOR-038`).
                if doc_state.applied_past_cap(&doc_state.writers) {
                    return None;
                }
                let signing_key = self.signing_key.as_ref()?;
                // The confirmation names the blob this client checked, so
                // it holds for no other blob under the same identifier
                // (audit `W101`). A walk that readmits a writer signs its
                // head, under which each fold past a lifted cap stands
                // (`AUTHOR-038`, `SYNC-317`).
                Some(Vouch::Confirm(pipeline::sign_confirmation(
                    signing_key,
                    ambre_protocol::snapshot_confirm::Confirmed {
                        document_id,
                        snapshot_id,
                        covered_seq: check.covered_seq,
                        author: &check.author,
                        blob: &check.blob,
                        head: doc_state.writers.proof_head(),
                    },
                )))
            }
            SnapshotPurpose::Confirm if mismatch => {
                let signing_key = self.signing_key.as_ref()?;
                let transcript = ambre_protocol::snapshot_report::report_transcript(
                    document_id,
                    snapshot_id,
                    &check.author,
                );
                let signature =
                    ed25519_dalek::Signer::sign(signing_key, transcript.as_bytes()).to_bytes();
                crate::log::warning!(
                    "Sync: snapshot {snapshot_id:?} of {document_id:?} contradicts its deltas"
                );
                Some(Vouch::Report(FixedBytes::from_array(signature)))
            }
            SnapshotPurpose::Confirm => {
                crate::log::info!("Sync: snapshot {snapshot_id:?} left unchecked");
                None
            }
        }
    }

    /// Posts `vouch` on a snapshot. Off the wasm path there is no relay to
    /// tell.
    pub(crate) fn post_snapshot_vouch(
        &mut self,
        document_id: Id<Document>,
        snapshot_id: Id<Snapshot>,
        vouch: Vouch,
    ) {
        let Some(tx) = self.event_tx.clone() else {
            crate::log::info!("Sync: snapshot {snapshot_id:?} vouch, no relay");
            return;
        };
        let base = crate::http::Url::<crate::http::ApiRoot>::of(self.url_scheme, &self.api_base);
        let auth = self.auth_context();
        crate::spawn(async move {
            let sent =
                send_vouch(&http::Fetch, &auth, &base, document_id, snapshot_id, &vouch).await;
            match sent {
                Ok(Some(amendments)) => {
                    let _ = tx.send(SyncEvent::AmendmentsFolded {
                        document_id,
                        amendments,
                    });
                }
                Ok(None) => {}
                Err(e) => crate::log::warning!("Sync: snapshot {snapshot_id:?} vouch failed: {e}"),
            }
        });
    }

    /// Check the snapshot the open held back, now that every delta the relay
    /// kept was replayed (`AUTHOR-022`). One that does not open is dropped,
    /// and the document stays on its reference.
    ///
    /// `true` when a check is now in flight. The verdict then tells Logic the
    /// document is ready, since a delta past the snapshot waits on it until it
    /// is adopted (`AUTHOR-025`).
    pub(crate) fn check_held_snapshot(&mut self, document_id: Id<Document>) -> bool {
        let Some(doc_state) = self.documents.get_mut(&document_id) else {
            return false;
        };
        let Some(held) = doc_state.held_snapshot.take() else {
            return false;
        };
        let served = pipeline::ServedSnapshot {
            snapshot_id: held.snapshot_id,
            covered_seq: held.covered_seq,
        };
        match doc_state.open_signed_snapshot(&held.blob, served) {
            Ok(OpenedCheck {
                payload,
                author,
                own_clock,
            }) => {
                doc_state.checks.insert(
                    held.snapshot_id,
                    PendingCheck {
                        author,
                        covered_seq: held.covered_seq,
                        blob: pipeline::blob_digest(&held.blob),
                        payload: Some(payload.clone()),
                        own_clock,
                    },
                );
                self.send_to_logic(LogicEvent::PendingSnapshot {
                    document_id,
                    snapshot_id: held.snapshot_id,
                    covered_seq: held.covered_seq,
                    payload,
                    purpose: SnapshotPurpose::Open,
                });
                true
            }
            Err(e) => {
                crate::log::warning!(
                    "Sync: latest snapshot of {document_id:?} does not open ({e})"
                );
                false
            }
        }
    }
}

impl SyncState {
    /// Seal and upload a snapshot that folds in every delta up to
    /// `covered_seq`, then confirm it as its author (`AUTHOR-021`).
    ///
    /// The author may vouch for it. Every operation of another user in it came
    /// from a delta that user signed, or from a snapshot this client checked.
    pub(crate) fn handle_send_snapshot(
        &mut self,
        document_id: Id<Document>,
        payload: ambre_core::Payload<ambre_core::SnapshotBytes>,
        covered_seq: Seq<Relay>,
    ) {
        let upload = match self.snapshot_upload(document_id, &payload, covered_seq) {
            Ok(upload) => upload,
            Err(e) => {
                crate::log::warning!("Sync: SendSnapshot for {document_id:?} dropped: {e}");
                return;
            }
        };
        // Off the wasm path (host tests / mock relay) there is no event queue
        // and no real S3: sealing is the observable behavior, stop here.
        let Some(tx) = self.event_tx.clone() else {
            crate::log::info!(
                "Sync: SendSnapshot {document_id:?} sealed ({} bytes), no channel",
                upload.draft.size().get()
            );
            return;
        };
        let base = crate::http::Url::<crate::http::ApiRoot>::of(self.url_scheme, &self.api_base);
        let auth = self.auth_context();
        crate::spawn(async move {
            match upload_snapshot(&http::Fetch, &auth, &base, upload).await {
                Ok(snapshot_id) => {
                    let _ = tx.send(SyncEvent::SnapshotUploaded {
                        document_id,
                        snapshot_id,
                    });
                }
                // The cap keeps it to send again (`SYNC-341`).
                Err(e) if crate::http::is_capped(&e.failure()) => {
                    let _ = tx.send(SyncEvent::UploadCapped {
                        document_id,
                        upload: crate::CappedUpload::Snapshot {
                            payload,
                            covered_seq,
                        },
                    });
                }
                Err(e) => crate::log::error!("Sync: SendSnapshot failed for {document_id:?}: {e}"),
            }
        });
    }

    /// Seal `payload` as a snapshot of `document_id` that folds in every delta
    /// up to `covered_seq`, ready to upload.
    ///
    /// # Errors
    /// Before the session keys, for a document this worker does not hold, or
    /// when the seal fails.
    pub(crate) fn snapshot_upload(
        &self,
        document_id: Id<Document>,
        payload: &ambre_core::Payload<ambre_core::SnapshotBytes>,
        covered_seq: Seq<Relay>,
    ) -> Result<SnapshotUpload, crate::error::SyncError> {
        use crate::error::SyncError;
        let signing_key = self.signing_key.as_ref().ok_or(SyncError::SessionLocked)?;
        let pub_key = self.author_pub_key().ok_or(SyncError::SessionLocked)?;
        let author_pubkey = pub_key;
        let doc_state = self.documents.get(&document_id).ok_or(SyncError::NotOpen)?;
        // No snapshot is sealed under a key a walk owed may disown
        // (`SYNC-232`). The Logic thread folds again later.
        let doc_key = doc_state.sealing_key()?;
        // A snapshot folds the edits a rotation owed or a head under check
        // holds back. A member who left holds the current key, so a snapshot
        // sealed under it would hand them those edits (`SYNC-354`, audit
        // `W627`). The Logic thread folds again later.
        if doc_state.rekey.owes() || doc_state.head_watch.holds_edits() {
            return Err(SyncError::LogUnsettled);
        }
        let public_data = SnapshotPublicData {
            document_id,
            pub_key,
            key_id: doc_key.id(),
            // The draft measures under this placeholder. The upload seals
            // the identifier the relay mints for its link (`SYNC-258`).
            snapshot_id: doc_state.current_snapshot_id,
            // The relay records this horizon in the row, and an open refuses
            // a row that names another (`SYNC-259`).
            covered_seq,
            // The BLAKE2b parent chain is a post-MVP hardening (see
            // ambre-spec-sealed-envelope.md). An empty proof seals a standalone snapshot,
            // which the compaction model accepts for the genesis-parented MVP.
            parent_snapshot_proof: None,
            // What the state folds, so an open can hold each writer to its cap
            // and a later removal names the true one (`SYNC-398`).
            parent_snapshot_update_clocks: doc_state.folded_clocks(&author_pubkey),
        };
        // The full sealed `Snapshot`, serialized as the S3 blob (the inverse of
        // `decode_snapshot_blob` + `open_snapshot`).
        let draft = pipeline::SnapshotDraft::new(
            payload.clone(),
            public_data,
            doc_key.clone().into_key(),
            signing_key.clone(),
        )?;
        // An open refuses each snapshot a readmitted writer signed
        // (`SYNC-301`). A state that holds a write the walk refuses vouches
        // for nothing either, as in a check (`AUTHOR-038`).
        let own_word = if doc_state.writers.admits_snapshot(&author_pubkey)
            && !doc_state.applied_past_cap(&doc_state.writers)
        {
            OwnWord::Given
        } else {
            OwnWord::Withheld
        };
        // The Logic thread names the last delta it holds with no gap below it,
        // not the high-water `last_seq`. A snapshot claims every delta up to
        // its horizon, and a checker holds it to that claim (`AUTHOR-016`).
        Ok(SnapshotUpload {
            document_id,
            author_pubkey,
            draft,
            own_word,
        })
    }
}

/// What a client tells the relay about another author's pending snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Vouch {
    /// The snapshot matches the deltas it covers (`SRV-126`): the signature
    /// of the confirmation and the digest of the blob it names (`AUTHOR-031`).
    Confirm(pipeline::BlobConfirmation),
    /// It contradicts them: the signature of the report (`SRV-133`).
    Report(FixedBytes<Signature>),
}

/// Posts `vouch` on `snapshot_id` to the relay at `base`, under the
/// session's token. A confirmation that settled a fold names the amendments
/// the relay erased (`SRV-211`).
/// Whether the start `start`, served as `served`, folds a delta past a cap
/// `writers` sets (`SYNC-304`), under the head its confirmation signed
/// (`SYNC-317`). A blob that does not decode is no start past a cap: the
/// Sync worker refuses it on its own.
pub(super) fn start_past_cap(
    start: &StartBlob,
    document_id: Id<Document>,
    served: pipeline::ServedSnapshot,
    writers: &membership_log::Writers,
) -> bool {
    pipeline::decode_snapshot_blob(&start.blob, document_id, served).is_ok_and(|snapshot| {
        writers.folds_past_cap_under(
            &snapshot.public_data.parent_snapshot_update_clocks,
            start.proof,
        )
    })
}

pub(crate) async fn send_vouch(
    transport: &impl http::Transport,
    auth: &http::AuthContext,
    base: &crate::http::Url<crate::http::ApiRoot>,
    document_id: Id<Document>,
    snapshot_id: Id<Snapshot>,
    vouch: &Vouch,
) -> Result<Option<Id<Document>>, http::HttpError> {
    let url = base.route(format!("/documents/{document_id}/snapshots/{snapshot_id}"));
    let post = http::Method::Post;
    match vouch {
        Vouch::Confirm(confirmation) => {
            let body = http::ConfirmSnapshotRequest {
                signature: confirmation.signature,
                blob: confirmation.blob,
                head: confirmation.head,
            };
            let confirmed: http::ConfirmSnapshotResponse =
                http::post_json_auth_via(transport, &url.join("/confirm"), &body, auth).await?;
            Ok(confirmed.folded)
        }
        Vouch::Report(signature) => {
            let body = http::ReportSnapshotRequest {
                signature: *signature,
            };
            http::send_json_auth_via(transport, post, &url.join("/report"), &body, auth).await?;
            Ok(None)
        }
    }
}

/// One sealed snapshot on its way to the relay.
pub(crate) struct SnapshotUpload {
    /// The document it compacts.
    pub document_id: Id<Document>,
    /// Its author's signing key.
    pub author_pubkey: FixedBytes<ambre_core::PublicKey>,
    /// The snapshot, measured, to seal under the identifier the relay mints.
    pub draft: pipeline::SnapshotDraft,
    /// Whether its author confirms it once stored.
    pub own_word: OwnWord,
}

/// Whether an author confirms the snapshot it uploads (`AUTHOR-051`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OwnWord {
    Given,
    /// No open reads the snapshot on this word, so it stays pending. The relay
    /// would drop the author's deltas under it, and nothing would hold them.
    Withheld,
}

/// Uploads a sealed snapshot, then confirms it as its author (`AUTHOR-021`).
/// The steps run in order: the upload link, the object, the metadata, the
/// confirmation. Returns the id the relay gave it, or the first step that
/// failed. A failed confirmation leaves the snapshot pending, so it is
/// logged and the id is still returned.
pub(crate) async fn upload_snapshot(
    transport: &impl http::Transport,
    auth: &http::AuthContext,
    base: &crate::http::Url<crate::http::ApiRoot>,
    upload: SnapshotUpload,
) -> Result<Id<Snapshot>, http::HttpError> {
    let SnapshotUpload {
        document_id,
        author_pubkey,
        draft,
        own_word,
    } = upload;
    let minted: http::SnapshotUploadIdResponse = http::post_json_auth_via(
        transport,
        &base.route(format!("/documents/{document_id}/snapshot/upload-id")),
        &http::SnapshotUploadIdRequest { size: draft.size() },
        auth,
    )
    .await?;
    // The blob seals the identifier the relay minted, so an open can refuse
    // another snapshot served in its place (`SYNC-258`).
    let blob = draft
        .seal(minted.snapshot_id)
        .map_err(|_| http::HttpError::Local(ambre_core::LocalFailure::Crypto))?;
    // The link signs the digest of these bytes, so no other body goes
    // through it, a later put of the same author included (audit `P40`).
    let link: http::SnapshotUploadUrlResponse = http::post_json_auth_via(
        transport,
        &base.route(format!("/documents/{document_id}/snapshot/upload-url")),
        &http::SnapshotUploadUrlRequest {
            size: draft.size(),
            snapshot_id: minted.snapshot_id,
            checksum: blob.checksum(),
        },
        auth,
    )
    .await?;
    // The presigned link is its own credential: no session token goes there.
    http::put_checked_via(transport, &link.upload_url, &blob).await?;
    let metadata = http::CreateSnapshotRequest {
        author_pubkey,
        s3_key: link.s3_key,
        // The metadata names the horizon the blob seals, from the one
        // source, so the row the relay serves matches it (`SYNC-259`).
        covered_seq: draft.covered_seq(),
    };
    let created: http::CreateSnapshotResponse = http::post_json_auth_via(
        transport,
        &base.route(format!("/documents/{document_id}/snapshot")),
        &metadata,
        auth,
    )
    .await?;
    // The blob seals the minted identifier. A record answered under another
    // one is refused: the author confirms and adopts no identifier its blob
    // does not seal (`SYNC-364`, audit `W633`).
    if created.snapshot_id != minted.snapshot_id {
        return Err(http::HttpError::Local(
            ambre_core::LocalFailure::WrongDocument,
        ));
    }
    let snapshot_id = created.snapshot_id;
    if own_word == OwnWord::Withheld {
        crate::log::info!("Sync: snapshot {snapshot_id:?} waits for another member");
        return Ok(snapshot_id);
    }
    // The author's own confirmation makes it `self` (`AUTHOR-021`).
    let confirmation = Vouch::Confirm(draft.confirm(snapshot_id, &blob));
    if let Err(e) = send_vouch(
        transport,
        auth,
        base,
        document_id,
        snapshot_id,
        &confirmation,
    )
    .await
    {
        crate::log::warning!("Sync: SendSnapshot self-confirm failed for {document_id:?}: {e}");
    }
    Ok(snapshot_id)
}
