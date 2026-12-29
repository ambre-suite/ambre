//! The key of a public channel is sealed under the space key, for the
//! catalogue. Each document of a creation is created by its own id, so a
//! retry finds it.

use super::*;
use ambre_core::id::Category;

impl SyncState {
    /// Create a channel of a space on the relay (the Murmure spaces and
    /// channels specs). One fresh key opens both documents, wrapped for this
    /// user alone. A public channel's key also goes back to the Logic thread
    /// sealed under the space key, for the catalogue. A private one is listed
    /// nowhere, so its key goes nowhere else. No step leaves a channel the
    /// relay holds half made: each document is created by its own id, so a
    /// retry finds it.
    pub(crate) fn handle_create_channel(
        &self,
        channel_id: Id<Channel>,
        space_id: Id<Space>,
        (meta, segment): (Id<Meta>, Id<Segment>),
        visibility: ambre_core::Visibility,
        name: Option<ambre_core::Validated<ambre_core::Name>>,
    ) {
        let prepared = self
            .event_tx
            .clone()
            .ok_or(SyncError::NoRelay)
            .and_then(|tx| {
                // A private channel is listed nowhere, so it needs no space key.
                let space_key = if visibility == ambre_core::Visibility::Public {
                    Some(self.space_keys(space_id)?.0.current)
                } else {
                    None
                };
                let own =
                    self.own_keys_with(self.exchange_key.clone().ok_or(SyncError::SessionLocked)?);
                let author = self.author().ok_or(SyncError::SessionLocked)?;
                // Both documents open a log under the one channel key, and the
                // channel's members live in meta's. Each creator copy seals its
                // own document's anchor, and the catalogue seals meta's, so a
                // self-joiner replays from it (`SYNC-104`).
                let channel_key = DocumentKey::generate();
                // The name rides beside meta alone, so it shows before the
                // channel opens (`SYNC-171`).
                let name_enc = name
                    .as_ref()
                    .map(|name| self.seal_channel_name(meta, &channel_key, name, None))
                    .transpose()?;
                let documents = [
                    (meta.document_id(), name_enc),
                    (segment.document_id(), None),
                ]
                .into_iter()
                .map(|(document_id, name_enc)| {
                    let created =
                        crate::sharing::creation(document_id, &channel_key, &own, &author)?;
                    Ok((document_id, created, name_enc))
                })
                .collect::<Result<Vec<_>, SyncError>>()?;
                let sealed = match space_key {
                    Some(space_key) => {
                        let meta_anchor = documents
                            .first()
                            .and_then(|(_, created, _)| digest_of(&created.entry))
                            .ok_or(SyncError::NoDigest)?;
                        Some(seal_channel_key(
                            channel_id,
                            &channel_key,
                            &space_key,
                            meta_anchor,
                        )?)
                    }
                    None => None,
                };
                Ok((tx, sealed, documents))
            });
        let (tx, sealed, documents) = match prepared {
            Ok(prepared) => prepared,
            Err(message) => return self.channel_answered(channel_id, Err(message.into())),
        };
        let api_base = self.api_base.clone();
        let url_scheme = self.url_scheme;
        let auth = self.auth_context();
        crate::spawn(async move {
            let base = crate::http::Url::<crate::http::ApiRoot>::of(url_scheme, &api_base);
            let result = async {
                for (document_id, created, name_enc) in documents {
                    let body = http::CreateDocumentRequest {
                        doc_type: DocType::Murmure,
                        name_enc,
                        doc_key_enc: created.doc_key_enc,
                        document_id: Some(document_id),
                        entry: Some(created.entry),
                        seal: Some(created.seal),
                        space: ambre_core::DocumentScope::Personal,
                        draft: ambre_core::Draft::Whole,
                    };
                    http::post_json_auth::<_, http::CreateDocumentResponse>(
                        &base.route("/documents"),
                        &body,
                        auth.clone(),
                    )
                    .await?;
                }
                let body = http::CreateChannelRequest {
                    visibility,
                    channel_id,
                    space_id,
                    meta_id: meta,
                    segment_id: segment,
                };
                http::post_json_auth_ok(&base.route("/channels"), &body, auth).await
            }
            .await
            .map(|()| sealed);
            let _ = tx.send(SyncEvent::ChannelCreated { channel_id, result });
        });
    }

    /// Seal the name just written into `meta` beside it on the relay, under
    /// the key meta holds now (`SYNC-171`). No name seals an empty one. A
    /// failure is logged: the hint stays stale until the next name.
    pub(crate) fn handle_name_channel(
        &self,
        meta: Id<Meta>,
        name: Option<ambre_core::Validated<ambre_core::Name>>,
        category: Option<Id<Category>>,
    ) {
        let name_enc = match self.sealed_channel_name(meta, &name.unwrap_or_default(), category) {
            Ok(name_enc) => name_enc,
            Err(message) => {
                crate::log::warning!("Sync: the name of {meta} stays unsealed: {message}");
                return;
            }
        };
        let Some(_tx) = self.event_tx.as_ref() else {
            crate::log::warning!(
                "Sync: no relay on this transport, the name of {meta} stays local"
            );
            return;
        };
        let url = crate::http::Url::<crate::http::ApiRoot>::of(self.url_scheme, &self.api_base)
            .route(format!("/documents/{}", meta.document_id()));
        let auth = self.auth_context();
        crate::spawn(async move {
            let body = http::RenameDocumentRequest { name_enc };
            if let Err(message) = http::patch_json_auth(&url, &body, auth).await {
                crate::log::warning!("Sync: the name of {meta} did not reach the relay: {message}");
            }
        });
    }

    /// `name` sealed for the relay beside `meta`, under the key meta holds
    /// now, once the walk of its log settled that key (`SYNC-234`). A client
    /// that may not write meta seals nothing: the relay refuses its write,
    /// and a stale hint waits for a writer's open (`SYNC-318`).
    pub(super) fn sealed_channel_name(
        &self,
        meta: Id<Meta>,
        name: &ambre_core::Validated<ambre_core::Name>,
        category: Option<Id<Category>>,
    ) -> Result<ambre_core::Encoded<ambre_core::SealedName>, SyncError> {
        let held = self
            .documents
            .get(&meta.document_id())
            .ok_or(SyncError::NotOpen)?;
        if !held.role.can_write_document() {
            return Err(SyncError::NameRefused);
        }
        self.seal_channel_name(meta, held.sealing_key()?, name, category)
    }

    /// `name` sealed for the relay beside `meta`, under `key`, with the
    /// category the channel shows in (`SYNC-422`).
    pub(super) fn seal_channel_name(
        &self,
        meta: Id<Meta>,
        key: &DocumentKey,
        name: &ambre_core::Validated<ambre_core::Name>,
        category: Option<Id<Category>>,
    ) -> Result<ambre_core::Encoded<ambre_core::SealedName>, SyncError> {
        let signing_key = self.signing_key.as_ref().ok_or(SyncError::SessionLocked)?;
        Ok(crate::placed_name::seal(
            meta.document_id(),
            key,
            signing_key,
            name,
            category,
        )?)
    }
}

impl SyncState {
    /// Close the active segment `closing` of an open channel into
    /// `successor` (the Murmure segments spec). The successor opens under
    /// the current key of `meta`, whose members are the channel's.
    pub(crate) fn handle_close_segment(
        &self,
        channel_id: Id<Channel>,
        meta: Id<Meta>,
        closing: Id<Segment>,
        successor: Id<Segment>,
    ) {
        let (tx, meta_key, own, author) = match self.channel_creation(meta) {
            Ok(prepared) => prepared,
            Err(error) => {
                crate::log::warning!("Sync: a channel step of {channel_id} failed: {error}");
                return self.send_to_logic(LogicEvent::SegmentCloseFailed {
                    channel_id,
                    closing,
                    failure: error.failure(),
                });
            }
        };
        let params = crate::sharing::SegmentCloseParams {
            channel_id,
            closing,
            successor,
            meta_key,
            author,
            url_scheme: self.url_scheme,
            api_base: self.api_base.clone(),
            own,
        };
        let http = crate::sharing::GlooHttp {
            auth: self.auth_context(),
        };
        crate::spawn(async move {
            let result = crate::sharing::close_segment_task(&http, params).await;
            let _ = tx.send(SyncEvent::SegmentClosed {
                channel_id,
                closing,
                result,
            });
        });
    }

    /// What a new document of the channel of `meta` is created with: the
    /// current key of `meta`, whose members are the channel's, and this
    /// user.
    fn channel_creation(
        &self,
        meta: Id<Meta>,
    ) -> Result<
        (
            ambre_bus::conduit::UnboundedSender<SyncEvent>,
            DocumentKey,
            crate::sharing::OwnKeys,
            crate::sharing::Author,
        ),
        SyncError,
    > {
        let tx = self.event_tx.clone().ok_or(SyncError::NoRelay)?;
        // A document of the channel opens under the key the walk of the log
        // of `meta` settled (`SYNC-234`).
        let meta_key = self
            .documents
            .get(&meta.document_id())
            .ok_or(SyncError::NotOpen)?
            .sealing_key()?
            .clone()
            .into_key();
        let own = self.own_keys_with(self.exchange_key.clone().ok_or(SyncError::SessionLocked)?);
        let author = self.author().ok_or(SyncError::SessionLocked)?;
        Ok((tx, meta_key, own, author))
    }

    /// Create the amendments document of the locked `segment`, then link it
    /// (`SRV-201`). It opens under the current key of `meta`, as the
    /// segment's successor did.
    pub(crate) fn handle_create_amendments(
        &self,
        channel_id: Id<Channel>,
        meta: Id<Meta>,
        segment: Id<Segment>,
        amendments: Id<Document>,
    ) {
        let (tx, meta_key, own, author) = match self.channel_creation(meta) {
            Ok(prepared) => prepared,
            Err(error) => {
                crate::log::warning!("Sync: a channel step of {channel_id} failed: {error}");
                return self.send_to_logic(LogicEvent::AmendmentsLinkFailed {
                    channel_id,
                    segment,
                    amendments,
                    failure: error.failure(),
                });
            }
        };
        let params = crate::sharing::AmendmentsParams {
            channel_id,
            segment,
            amendments,
            meta_key,
            author,
            url_scheme: self.url_scheme,
            api_base: self.api_base.clone(),
            own,
        };
        let http = crate::sharing::GlooHttp {
            auth: self.auth_context(),
        };
        crate::spawn(async move {
            let result = crate::sharing::amendments_task(&http, params).await;
            let _ = tx.send(SyncEvent::AmendmentsLinked {
                channel_id,
                segment,
                amendments,
                result,
            });
        });
    }

    /// Create the thread document of `root`, then register it (`SRV-213`).
    /// It opens under the current key of `meta`, as amendments do.
    pub(crate) fn handle_create_thread(
        &self,
        channel_id: Id<Channel>,
        meta: Id<Meta>,
        segment: Id<Segment>,
        root: Id<Message>,
        thread: Id<Document>,
    ) {
        let (tx, meta_key, own, author) = match self.channel_creation(meta) {
            Ok(prepared) => prepared,
            Err(error) => {
                crate::log::warning!("Sync: a channel step of {channel_id} failed: {error}");
                return self.send_to_logic(LogicEvent::ThreadLinkFailed {
                    channel_id,
                    segment,
                    root,
                    thread,
                    failure: error.failure(),
                });
            }
        };
        let step = crate::sharing::ThreadStep::Create {
            meta_key,
            author,
            own,
        };
        self.spawn_thread_task(tx, segment, (channel_id, root, thread), step);
    }

    /// Run [`crate::sharing::thread_task`] for `thread`, the thread of
    /// `root` in `channel_id`, and answer the Logic thread through `tx`.
    fn spawn_thread_task(
        &self,
        tx: ambre_bus::conduit::UnboundedSender<SyncEvent>,
        segment: Id<Segment>,
        (channel_id, root, thread): (Id<Channel>, Id<Message>, Id<Document>),
        step: crate::sharing::ThreadStep,
    ) {
        let params = crate::sharing::ThreadParams {
            channel_id,
            root,
            thread,
            step,
            url_scheme: self.url_scheme,
            api_base: self.api_base.clone(),
        };
        let http = crate::sharing::GlooHttp {
            auth: self.auth_context(),
        };
        crate::spawn(async move {
            let result = crate::sharing::thread_task(&http, params).await;
            let _ = tx.send(SyncEvent::ThreadLinked {
                channel_id,
                segment,
                root,
                thread,
                result,
            });
        });
    }

    /// Ask the relay for a fresh receipt of the link of `thread`, when none
    /// of the `receipts` its root holds counts (`SYNC-334`). The answer
    /// reaches the Logic thread as a registration that found the link held.
    pub(crate) fn handle_freshen_receipt(
        &self,
        channel_id: Id<Channel>,
        segment: Id<Segment>,
        root: Id<Message>,
        thread: Id<Document>,
        receipts: Vec<ambre_bus::LinkReceipt>,
    ) {
        let Some(tx) = self.event_tx.clone() else {
            return;
        };
        if crate::sharing::fresh_needed(channel_id, thread, &receipts) {
            let step = crate::sharing::ThreadStep::Held;
            self.spawn_thread_task(tx, segment, (channel_id, root, thread), step);
        }
    }
}
