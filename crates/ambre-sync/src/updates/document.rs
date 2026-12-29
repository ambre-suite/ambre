use super::*;

/// The delay before Sync sends again the first delta the relay failed to
/// sequence. Each later failure doubles it (`ambre-spec-budgets.md` section 8).
pub(super) const RESEND_RETRY_BASE: TimeSpan<Ms> = TimeSpan::<Ms>::new(1_000);

/// The failures whose delay doubles. One more tells the page that the edits
/// wait (`ambre-spec-budgets.md` section 8, `SYNC-159`).
pub(super) const RESEND_RETRY_LIMIT: ambre_core::Count<ambre_core::Failures> =
    ambre_core::Count::<ambre_core::Failures>::new(5);

/// The delay of each failure past those: a relay down for an hour is asked
/// 120 times by a document that waits (`ambre-spec-budgets.md` section 8).
pub(super) const RESEND_RETRY_PERIOD: TimeSpan<Ms> = TimeSpan::<Ms>::new(30_000);

/// The largest edit that is sealed. The relay takes a delta of 4 MiB, and an
/// update of Murmure grows to the next multiple of 1 MiB
/// (`ambre-spec-budgets.md` section 8, `SYNC-426`).
pub(super) const LARGEST_BODY: ambre_core::Count<ambre_core::Octets> =
    ambre_core::Count::<ambre_core::Octets>::new(5 * 512 * 1024);

/// The delay before sending again after the `failure`-th failure since the
/// last echo, counted from one. It doubles within the budget, then stays.
pub(super) fn resend_retry_delay(failure: ambre_core::Count<ambre_core::Failures>) -> TimeSpan<Ms> {
    let first = ambre_core::Count::<ambre_core::Failures>::new(1);
    if failure > RESEND_RETRY_LIMIT {
        RESEND_RETRY_PERIOD
    } else {
        RESEND_RETRY_BASE.doubled(failure.max(first).minus(first))
    }
}

impl SyncState {
    // -- Document lifecycle ----------------------------------------------------

    /// Open a new space as a document, marked so its lazy creation tells
    /// the relay it is a space (`SYNC-170`).
    pub(crate) fn handle_create_space(&mut self, space_id: Id<Space>) {
        let document_id = space_id.document_id();
        self.new_spaces.insert(document_id);
        self.handle_open_document(document_id, DocType::Murmure);
    }

    pub(crate) fn handle_close_document(&mut self, document_id: Id<Document>) {
        self.new_spaces.remove(&document_id);
        self.channel_metas.remove(&document_id);
        if self.ws_connected() {
            self.ws_send(&WsClientMsg::Unsubscribe { document_id });
        }
        self.documents.remove(&document_id);
        self.session_nonces.remove(&document_id);
        self.light.remove(&document_id);
        crate::log::info!("Sync: CloseDocument {document_id:?}");
    }

    pub(crate) fn handle_reconnect(&mut self, document_id: Id<Document>) {
        if self.ws_connected() {
            let after_seq = self
                .documents
                .get(&document_id)
                .map(|d| d.numbers.through())
                .unwrap_or(Seq::<Relay>::new(0));
            self.ws_send(&WsClientMsg::Subscribe { document_id });
            self.ws_send(&WsClientMsg::RequestMissing {
                document_id,
                after_seq,
            });
        }
    }

    // -- Outbound sync ---------------------------------------------------------

    /// The author identity (Ed25519 verifying key) for outbound messages, or
    /// `None` before Unlock has seeded the session keys.
    pub(crate) fn author_pub_key(&self) -> Option<FixedBytes<PublicKey>> {
        self.signing_key
            .as_ref()
            .map(|sk| FixedBytes::from_array(sk.verifying_key().to_bytes()))
    }

    /// Installs `new_key` as the document's current key, then sends what the
    /// owed rotation held back. A key this client already holds as current is
    /// not pushed into the cache a second time. `links` join the chain, so a
    /// key the cache drops still opens through them (`SYNC-119`).
    ///
    /// A key this client held before the current one, in its cache or down
    /// its chain, is refused (`SYNC-213`). The relay that withholds the link
    /// past it cannot roll the document back to a key a revoke retired.
    ///
    /// The current key pays no owed rotation: a debt is paid with a fresh
    /// key, so the debt stands for the next edit (`SYNC-223`). `departed` is
    /// the latest departure the key was checked against.
    ///
    /// Edits can wait for the key a revoke installed. A key the chain does
    /// not lead back to that key is then refused, and the edits stay held
    /// (`SYNC-224`).
    ///
    /// The key of a `meta` is the key of its channel, so it installs in each
    /// open document of the channel too (`SYNC-397`).
    pub(crate) fn install_key(
        &mut self,
        document_id: Id<Document>,
        new_key: crate::vouched::Vouched,
        links: impl IntoIterator<Item = ambre_protocol::KeyLink>,
        departed: Option<Seq<ambre_protocol::LogPlaces>>,
    ) {
        let links: Vec<_> = links.into_iter().collect();
        for sibling in self.open_channel_documents(document_id) {
            self.install_key_in(sibling, new_key.clone(), links.clone(), departed);
        }
        self.install_key_in(document_id, new_key, links, departed);
    }

    /// Installs `new_key` in `document_id` alone, as [`Self::install_key`]
    /// states.
    fn install_key_in(
        &mut self,
        document_id: Id<Document>,
        new_key: crate::vouched::Vouched,
        links: Vec<ambre_protocol::KeyLink>,
        departed: Option<Seq<ambre_protocol::LogPlaces>>,
    ) {
        let Some(doc_state) = self.documents.get_mut(&document_id) else {
            self.rekey_light(document_id, new_key.into_key());
            return;
        };
        if new_key.id() != doc_state.doc_key.id() && doc_state.key_named(new_key.id()).is_some() {
            crate::log::warning!(
                "[Sync] doc={document_id}: a rotation names a key the current one replaced; kept the current key"
            );
            return;
        }
        // While edits wait for the key a revoke installed, only a key that
        // leads back to it ends the wait. Any other one, the current key
        // served again included, the revoked member may hold (`SYNC-224`).
        if let Some(awaited) = doc_state.rekey.awaited() {
            let mut chain = doc_state.chain.clone();
            for link in &links {
                chain.push(link.clone());
            }
            if chain.recover(&new_key, awaited).is_none() {
                crate::log::warning!(
                    "[Sync] doc={document_id}: a rotation names a key that does not follow the latest revoke; edits stay held"
                );
                doc_state.rekey.payment_failed();
                return;
            }
        }
        if new_key.id() == doc_state.doc_key.id() && doc_state.rekey.owes() {
            crate::log::warning!(
                "[Sync] doc={document_id}: a rotation names the current key while one is owed; the debt stands"
            );
            doc_state.rekey.payment_failed();
            return;
        }
        doc_state.departed = doc_state.departed.max(departed);
        for link in links {
            doc_state.chain.push(link);
        }
        if doc_state.doc_key.id() != new_key.id() {
            doc_state.rotate_key(new_key);
        }
        let current = doc_state.doc_key.id();
        let (refused, waiting) = doc_state.rekey.key_installed(current);
        self.resend_refused(document_id, refused, waiting);
        self.keep_log(document_id);
        // A new space key leaves each catalogue entry under the old one stale.
        self.drive_space_rotation(document_id);
    }

    /// Asks the Logic thread for a snapshot once a rotation this client made
    /// installed `key` (`SYNC-048`). Logic answers with `SendSnapshot`, which
    /// seals under the current key. So the state after the rotation opens
    /// under the new key alone, with no chain of older deltas before it. A
    /// rotation [`Self::install_key`] refused asks for nothing.
    pub(crate) fn snapshot_after_rotation(
        &self,
        document_id: Id<Document>,
        key: FixedBytes<ambre_core::KeyId>,
    ) {
        if self
            .documents
            .get(&document_id)
            .is_some_and(|doc_state| doc_state.doc_key.id() == key)
        {
            self.send_to_logic(LogicEvent::SnapshotNeeded { document_id });
        }
    }

    /// Pays the rotation a document owes, in a spawned task (`SYNC-128`).
    ///
    /// A document of a channel is sealed under the key of its `meta`, which
    /// holds the debt. The payment of the `meta` then pays for it, whoever
    /// asked first (`SYNC-396`).
    pub(crate) fn start_settle(&mut self, document_id: Id<Document>) {
        let meta = self.log_document(document_id);
        if meta != document_id {
            match self.documents.get_mut(&meta) {
                Some(doc_state) => {
                    doc_state.rekey.found_debt();
                    if doc_state.rekey.pay_now() {
                        self.start_settle(meta);
                    }
                }
                None => self.settle_failed(document_id),
            }
            return;
        }
        // The payment links the key the walk of the log settled to the new
        // one. While the log walks, the debt stands (`SYNC-234`).
        let previous = self
            .documents
            .get(&document_id)
            .and_then(|doc_state| doc_state.sealing_key().ok())
            .map(|key| key.clone().into_key());
        // The payment walks from the log the open accepted (audits `P26`,
        // `P27`).
        let (Some(tx), Some(_), Some(signing_key), Some(previous), Some(footing)) = (
            self.event_tx.clone(),
            self.exchange_key.clone(),
            self.signing_key.clone(),
            previous,
            self.footing(document_id),
        ) else {
            self.settle_failed(document_id);
            return;
        };
        let params = crate::sharing::SettleParams {
            document_id,
            url_scheme: self.url_scheme,
            api_base: self.api_base.clone(),
            previous,
            signing_key,
            footing,
            rule: self.log_rule(document_id),
            catalogue: self.catalogue_pin(document_id),
        };
        let http = crate::sharing::GlooHttp {
            auth: self.auth_context(),
        };
        crate::spawn(async move {
            crate::sharing::settle_task(&http, params, &tx).await;
        });
    }

    /// The payment of the debt of `document_id` failed. The next edit tries
    /// again, there or in a document of the channel whose `meta` it is.
    pub(crate) fn settle_failed(&mut self, document_id: Id<Document>) {
        let mut owing = self.open_channel_documents(document_id);
        owing.push(document_id);
        for document in owing {
            if let Some(doc_state) = self.documents.get_mut(&document) {
                doc_state.rekey.payment_failed();
            }
        }
    }

    /// Lazily materialize a local-only document server-side (first-modification
    /// path): wrap its DocumentKey for the owner and POST `/api/documents` with
    /// the client-generated id. Idempotent server-side and guarded by the
    /// per-doc `creating` flag, so concurrent updates issue exactly one POST.
    /// On success a [`SyncEvent::DocumentMaterialized`] flushes the buffer.
    pub(crate) fn trigger_lazy_create(&mut self, document_id: Id<Document>) {
        let Some(doc_state) = self.documents.get_mut(&document_id) else {
            return;
        };
        if doc_state.creating != LazyCreate::Idle {
            return;
        }
        let doc_type = doc_state.doc_type;
        let doc_key = doc_state.doc_key.clone();
        let Some(tx) = self.event_tx.clone() else {
            return;
        };
        let (Some(own), Some(author)) = (
            self.exchange_key.clone().map(|ek| self.own_keys_with(ek)),
            self.author(),
        ) else {
            crate::log::warning!("[Sync] lazy create for {document_id:?} without session keys");
            return;
        };
        let Some(doc_state) = self.documents.get_mut(&document_id) else {
            return;
        };
        doc_state.creating = LazyCreate::InFlight;
        // A space is marked so on its creation, so each member lists it
        // (`SYNC-170`).
        let space = if self.new_spaces.contains(&document_id) {
            ambre_core::DocumentScope::Space
        } else {
            ambre_core::DocumentScope::Personal
        };
        let api_base = self.api_base.clone();
        let url_scheme = self.url_scheme;
        let auth = self.auth_context();
        crate::spawn(async move {
            // The copy carries the anchor of the log its creator starts
            // (`SYNC-104`, `SYNC-132`).
            let sharing::Creation {
                doc_key_enc,
                entry,
                seal,
            } = match sharing::creation(document_id, &doc_key, &own, &author) {
                Ok(created) => created,
                Err(error) => {
                    let _ = tx.send(SyncEvent::DocumentCreateFailed {
                        document_id,
                        failure: http::Reported::at(&error, "creation"),
                    });
                    return;
                }
            };

            // This client signed the creation, so its log stands on it
            // (audit `P26`).
            let footing = crate::key_vouch::Footing::created(document_id, &entry, &author.public());
            let url = crate::http::Url::<crate::http::ApiRoot>::of(url_scheme, &api_base)
                .route("/documents");
            let body = http::CreateDocumentRequest {
                doc_type,
                name_enc: None,
                doc_key_enc,
                document_id: Some(document_id),
                entry: Some(entry),
                seal: Some(seal),
                space,
                draft: ambre_core::Draft::Whole,
            };
            match http::post_json_auth::<_, http::CreateDocumentResponse>(&url, &body, auth).await {
                Ok(_) => {
                    if let Some(footing) = footing {
                        let _ = tx.send(SyncEvent::FootingAdvanced {
                            document_id,
                            footing,
                        });
                    }
                    let _ = tx.send(SyncEvent::DocumentMaterialized { document_id });
                }
                Err(e) => {
                    let _ = tx.send(SyncEvent::DocumentCreateFailed {
                        document_id,
                        failure: http::Failed {
                            failure: e.failure(),
                        },
                    });
                }
            }
        });
    }

    /// The relay did not create `document_id`. Its edits wait for the creation,
    /// so one a fault stopped is asked again, at the pace of a delta the relay
    /// fails (`SYNC-432`). A refusal of the request itself would meet the same
    /// answer: the next edit alone asks again.
    pub(crate) fn retry_creation(
        &mut self,
        document_id: Id<Document>,
        failure: ambre_core::ApiFailure,
    ) {
        let refused = matches!(
            failure,
            ambre_core::ApiFailure::Relay { status, .. }
                if status.is_client_error() && status.get() != 429
        );
        let online = self.ws_connected();
        let Some(doc_state) = self.documents.get_mut(&document_id) else {
            return;
        };
        if refused || doc_state.pending_updates.is_empty() {
            return;
        }
        doc_state.creating = LazyCreate::Waits;
        doc_state.create_failures = doc_state.create_failures.incremented();
        let failures = doc_state.create_failures;
        // A page with no link reads Offline already.
        if online && failures > RESEND_RETRY_LIMIT {
            let change = doc_state.rekey.retries();
            self.tell_sending(document_id, change);
        }
        let retry = SyncEvent::CreateRetry { document_id };
        self.arm_event_timer(retry, resend_retry_delay(failures));
    }

    /// The timer of a failed creation fired. A close may have dropped the
    /// document, and a reopen made it anew.
    pub(crate) fn create_again(&mut self, document_id: Id<Document>) {
        if let Some(doc_state) = self.documents.get_mut(&document_id)
            && doc_state.creating == LazyCreate::Waits
        {
            doc_state.creating = LazyCreate::Idle;
            self.trigger_lazy_create(document_id);
        }
    }

    /// The relay created `document_id`: the page hears that its edits leave
    /// (`SYNC-432`).
    pub(crate) fn creation_answered(&mut self, document_id: Id<Document>) {
        if let Some(doc_state) = self.documents.get_mut(&document_id) {
            doc_state.create_failures = ambre_core::Count::<ambre_core::Failures>::ZERO;
            let change = doc_state.rekey.answered();
            self.tell_sending(document_id, change);
        }
    }

    pub(crate) fn handle_send_ephemeral(
        &mut self,
        document_id: Id<Document>,
        payload: ambre_core::Payload<ambre_core::EphemeralBytes>,
    ) {
        let Some(signing_key) = self.signing_key.clone() else {
            crate::log::warning!("Sync: SendEphemeral before session keys ready, dropping");
            return;
        };
        let Some(pub_key) = self.author_pub_key() else {
            return;
        };
        let Some(doc_state) = self.documents.get_mut(&document_id) else {
            crate::log::warning!("Sync: SendEphemeral for unknown doc {document_id:?}");
            return;
        };
        // A presence sample is not worth a hold: one sealed while the log
        // walks again is dropped (`SYNC-232`).
        let Ok(doc_key) = doc_state.sealing_key().map(|key| key.clone().into_key()) else {
            return;
        };
        // An edit waits while a rotation is owed or a head is under check.
        // A member who left, or one a hidden revoke removed, holds the
        // current key. A sample sealed under it would still reach them, so
        // it is dropped (`SYNC-274`, audit `W205`).
        if doc_state.rekey.owes() || doc_state.head_watch.holds_edits() {
            return;
        }
        // The sample names this open, and each open counts from 1, so a peer
        // that stayed open takes it after a reopen (`SYNC-287`). A document
        // opened with no identity sends no presence.
        let Some(session) = self.session_nonces.get(&document_id).copied() else {
            return;
        };
        // A wrapped counter would read as a replay to every peer, so an
        // exhausted counter drops the ephemeral instead.
        let Some(next) = doc_state.ephemeral_counter.get().checked_add(1) else {
            crate::log::warning!("Sync: ephemeral counter exhausted for {document_id:?}, dropping");
            return;
        };
        doc_state.ephemeral_counter =
            ambre_protocol::messages::Seq::<ambre_protocol::messages::Ephemerals>::new(next);
        let public_data = EphemeralPublicData {
            document_id,
            pub_key,
            key_id: doc_key.id(),
            counter: doc_state.ephemeral_counter,
            // Presence flows while nobody writes, so it carries the head an
            // update would, and the entry that proves it (`SYNC-262`).
            log_head: doc_state.head_watch.head(),
            log_entry: doc_state.head_watch.head_entry(),
        };
        let body = pipeline::presence_body(&session, &payload);
        match pipeline::ephemeral_frame(&body, public_data, &doc_key, &signing_key) {
            Ok(frame) => self.ws_send_sealed(&frame),
            Err(e) => {
                crate::log::error!("Sync: SendEphemeral seal failed for {document_id:?}: {e}")
            }
        }
    }
}
