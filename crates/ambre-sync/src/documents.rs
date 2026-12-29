use super::*;
use crate::error::SyncError;
use crate::http::Reported;

/// Which documents a listing asks the relay for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shelf {
    /// The live documents of the user.
    Live,
    /// The trash of the user (`SRV-456`).
    Trash,
}

impl Shelf {
    /// The route that lists it.
    fn route(self) -> http::Url<http::RoutePath> {
        match self {
            Self::Live => "/documents",
            Self::Trash => "/trash",
        }
        .into()
    }
}

impl SyncState {
    // -- Document CRUD (HTTP REST) ---------------------------------------------

    /// Lists the documents of `shelf`. The trash lists as the home does, so a
    /// name there opens under the same checks (`SYNC-386`). The page orders the
    /// listings of the trash itself, since its rows follow a press at once.
    pub(crate) fn handle_list_documents(&mut self, id: Seq<Request>, shelf: Shelf) {
        let event_tx = self.event_tx.clone();

        if let Some(tx) = event_tx {
            let api_base = self.api_base.clone();
            let url_scheme = self.url_scheme;
            let auth = self.auth_context();
            let own = self.exchange_key.clone().map(|ek| self.own_keys_with(ek));
            let asked = match shelf {
                Shelf::Live => self.documents_asked.issue(),
                Shelf::Trash => ambre_core::Seq::ZERO,
            };
            // A listed name opens under the key the walked or kept log
            // accepted alone (`SYNC-291`), and from an author it admits
            // (`SYNC-135`).
            // A name sealed before the last rotation opens through the chain
            // the log kept, with no request (`SYNC-302`).
            let kept = self.kept_names();
            let authors = self.name_authors();
            crate::spawn(async move {
                let url = crate::http::Url::<crate::http::ApiRoot>::of(url_scheme, &api_base)
                    .route(shelf.route());
                match http::get_json_auth::<http::DocumentListResponse>(&url, auth.clone()).await {
                    Ok(resp) => {
                        let listing = resp.read();
                        let mut docs = Vec::with_capacity(listing.read.len());
                        for e in listing.read {
                            let document_id = e.id;
                            // E2EE: the name arrives as `name_enc`. Decrypt it
                            // here (Sync) so the Logic/UI threads only ever see
                            // plaintext (`ambre-spec-launcher.md`, CHROME-044). A
                            // failed unwrap/decrypt renders as `None` ("Untitled").
                            let name = match (e.name_enc.as_ref(), own.as_ref()) {
                                (Some(name_enc), Some(own)) => {
                                    // The row of a public channel in the trash
                                    // carries the key of its space (`SRV-501`).
                                    let opened_by = e
                                        .channel
                                        .as_ref()
                                        .and_then(http::TrashedChannel::space_of_public)
                                        .map_or(document_id, |space| space.document_id());
                                    let listed = ListedName {
                                        document_id,
                                        opened_by,
                                        doc_key_enc: &e.doc_key_enc,
                                        wrapper_signing_pub_key: e.wrapper_signing_pub_key.as_ref(),
                                        name_enc,
                                        kept: kept.keys.get(&opened_by).copied(),
                                        chain: kept.chains.get(&opened_by),
                                        authors: &authors,
                                    };
                                    listed.open(own)
                                }
                                _ => None,
                            };
                            docs.push(DocumentSummary {
                                document_id,
                                doc_type: e.doc_type,
                                name,
                                role: e.role,
                                owner: e.owner_id,
                                updated_at: Some(e.updated_at),
                                member_count: e
                                    .member_count
                                    .max(ambre_core::Count::<ambre_core::Members>::ONE),
                                expires_at: e.expires_at,
                                trashed: e.trashed_at.map(|at| ambre_bus::TrashStay {
                                    at,
                                    stored: e.stored_bytes,
                                }),
                            });
                        }
                        // The console names each entry the listing dropped; the
                        // view shows the others (`SYNC-342`).
                        if !listing.unreadable.is_empty() {
                            crate::log::warning!(
                                "Sync: ListDocuments dropped {:?}",
                                listing.unreadable
                            );
                        }
                        let docs = match shelf {
                            Shelf::Trash => {
                                let evt = RestEvent::TrashList { documents: docs };
                                let _ = tx.send(SyncEvent::Done { id, evt });
                                return;
                            }
                            Shelf::Live => docs,
                        };
                        // The limits ride with the list, so each listing
                        // refreshes the space and the retention the home
                        // shows. A relay that answers none, or fails,
                        // shows no limit (`SRV-378`).
                        let limits_url =
                            crate::http::Url::<crate::http::ApiRoot>::of(url_scheme, &api_base)
                                .route("/limits");
                        let limits = http::get_json_auth::<http::LimitsResponse>(&limits_url, auth)
                            .await
                            .map(http::LimitsResponse::limits)
                            .unwrap_or_default();
                        let _ = tx.send(SyncEvent::DocumentList {
                            id,
                            asked,
                            documents: docs,
                            limits,
                        });
                    }
                    // The view tells a failed listing from any other failure,
                    // and shows it in place of the list (`SYNC-343`).
                    Err(e) => {
                        let _ = tx.send(SyncEvent::http_error_of(id, ApiRequest::ListDocuments, e));
                    }
                }
            });
        } else {
            let documents: Vec<DocumentSummary> = self
                .doc_metadata
                .iter()
                .map(|(&document_id, (doc_type, name))| DocumentSummary {
                    document_id,
                    doc_type: *doc_type,
                    name: Some(name.clone()),
                    role: Role::Owner,
                    owner: None,
                    updated_at: None,
                    member_count: ambre_core::Count::<ambre_core::Members>::ONE,
                    expires_at: None,
                    trashed: None,
                })
                .collect();
            let count = documents.len();
            self.reply(
                id,
                RestEvent::DocumentList {
                    documents,
                    limits: ambre_bus::InstanceLimits::default(),
                },
            );
            crate::log::info!("Sync: ListDocuments ({count} docs)");
        }
    }

    /// Seals a document name with the full envelope, bound to its document
    /// (`SYNC-018`, `SYNC-068`). A `Validated<Name>` never runs past its
    /// budget, so the relay never holds one it would refuse (`SYNC-178`).
    pub(crate) fn seal_document_name(
        document_id: Id<Document>,
        doc_key: &DocumentKey,
        signing_key: &SigningKey,
        name: &ambre_core::Validated<ambre_core::Name>,
    ) -> Result<ambre_core::Encoded<ambre_core::SealedName>, pipeline::PipelineError> {
        crate::placed_name::seal(document_id, doc_key, signing_key, name, None)
    }

    /// The document a create answer names, refused unless the client minted
    /// it. The name is sealed under that id, and no other id opens it
    /// (`SYNC-136`). A malformed id never reaches here: the answer is refused
    /// when it is read.
    fn created_document(
        minted: Id<Document>,
        answered: Id<Document>,
    ) -> Result<Id<Document>, crate::error::SyncError> {
        if answered == minted {
            Ok(minted)
        } else {
            Err(crate::error::SyncError::WrongDocument { minted, answered })
        }
    }

    pub(crate) fn handle_create_document(
        &mut self,
        id: Seq<Request>,
        doc_type: DocType,
        name: ambre_core::Validated<ambre_core::Name>,
        draft: ambre_core::Draft,
    ) {
        let event_tx = self.event_tx.clone();

        if let Some(tx) = event_tx {
            let api_base = self.api_base.clone();
            let url_scheme = self.url_scheme;
            let auth = self.auth_context();
            let own = self.exchange_key.clone().map(|ek| self.own_keys_with(ek));
            let author = self.author();
            crate::spawn(async move {
                // E2EE: the server only ever stores ciphertext. Generate a fresh
                // DocumentKey, seal the name with it, and wrap the key for the
                // owner (ourselves) via X25519. We can then recover it on open.
                let (Some(own), Some(author)) = (own, author) else {
                    let _ = tx.send(SyncEvent::http_error(
                        id,
                        SyncError::SessionLocked.at("CreateDocument"),
                    ));
                    return;
                };
                let doc_key = DocumentKey::generate();
                // The client mints the id, so the name is bound to its document
                // before the relay has seen either (`SYNC-068`).
                let document_id = Id::<Document>::mint();

                // Sealing and wrapping fail only on a bug. The document is not
                // created then, and the caller reads why.
                let name_enc = if ambre_core::name_is_empty(&name) {
                    Ok(None)
                } else {
                    Self::seal_document_name(document_id, &doc_key, &author.signing_key, &name)
                        .map(Some)
                        .map_err(|e| SyncError::from(e).at("CreateDocument: name seal failed"))
                };
                // The copy carries the anchor of the log its creator starts
                // (`SYNC-104`, `SYNC-132`).
                let sealed = name_enc.and_then(|name_enc| {
                    sharing::creation(document_id, &doc_key, &own, &author)
                        .map(|created| (name_enc, created))
                        .map_err(|e| e.at("CreateDocument"))
                });
                let (
                    name_enc,
                    sharing::Creation {
                        doc_key_enc,
                        entry,
                        seal,
                    },
                ) = match sealed {
                    Ok(pair) => pair,
                    Err(failed) => {
                        let _ = tx.send(SyncEvent::http_error(id, failed));
                        return;
                    }
                };

                let url = crate::http::Url::<crate::http::ApiRoot>::of(url_scheme, &api_base)
                    .route("/documents");
                let body = http::CreateDocumentRequest {
                    doc_type,
                    name_enc,
                    doc_key_enc,
                    document_id: Some(document_id),
                    entry: Some(entry),
                    seal: Some(seal),
                    space: ambre_core::DocumentScope::Personal,
                    draft,
                };
                match http::post_json_auth::<_, http::CreateDocumentResponse>(&url, &body, auth)
                    .await
                {
                    Ok(resp) => match Self::created_document(document_id, resp.document_id) {
                        Ok(document_id) => {
                            let _ = tx.send(SyncEvent::Done {
                                id,
                                evt: RestEvent::DocumentCreated {
                                    document_id,
                                    doc_type,
                                },
                            });
                        }
                        Err(message) => {
                            let _ = tx.send(SyncEvent::http_error(id, message));
                        }
                    },
                    Err(e) => {
                        let _ = tx.send(SyncEvent::http_error(id, e));
                    }
                }
            });
        } else {
            crate::log::info!("Sync: CreateDocument {doc_type:?} {name:?}");
            let document_id = Id::<Document>::mint();
            self.doc_metadata.insert(document_id, (doc_type, name));
            self.reply(
                id,
                RestEvent::DocumentCreated {
                    document_id,
                    doc_type,
                },
            );
        }
    }

    /// Deletes a document. The relay puts it in the trash of its owner, or
    /// erases it when it is a space (`SRV-453`).
    pub(crate) fn handle_delete_document(&mut self, id: Seq<Request>, document_id: Id<Document>) {
        self.doc_metadata.remove(&document_id);
        self.send_bare(
            id,
            http::Method::Delete,
            format!("/documents/{document_id}").into(),
            RestEvent::DocumentDeleted { document_id },
        );
    }

    /// Reads or changes the trash of the user (`SYNC-386`).
    pub(crate) fn handle_trash(&mut self, id: Seq<Request>, act: ambre_bus::TrashAct) {
        use ambre_bus::TrashAct;
        let (method, route): (_, http::Url<http::RoutePath>) = match act {
            TrashAct::List => return self.handle_list_documents(id, Shelf::Trash),
            TrashAct::Restore(doc) => (http::Method::Post, format!("/trash/{doc}/restore").into()),
            TrashAct::Erase(doc) => (http::Method::Delete, format!("/trash/{doc}").into()),
            TrashAct::Empty => (http::Method::Delete, "/trash".into()),
        };
        self.send_bare(id, method, route, RestEvent::TrashChanged);
    }

    /// Sends `method` to `route`, a write with nothing to say beside its
    /// address, and answers `done` once the relay took it. With no relay, as
    /// on the host, the answer is immediate.
    pub(crate) fn send_bare(
        &self,
        id: Seq<Request>,
        method: http::Method,
        route: http::Url<http::RoutePath>,
        done: RestEvent,
    ) {
        let Some(tx) = self.event_tx.clone() else {
            return self.reply(id, done);
        };
        let url = crate::http::Url::<crate::http::ApiRoot>::of(self.url_scheme, &self.api_base)
            .route(route);
        let auth = self.auth_context();
        crate::spawn(async move {
            let sent = http::send_json_auth_via(&http::Fetch, method, &url, &(), &auth).await;
            let _ = tx.send(match sent {
                Ok(()) => SyncEvent::Done { id, evt: done },
                Err(e) => SyncEvent::http_error(id, e),
            });
        });
    }

    pub(crate) fn handle_rename_document(
        &mut self,
        id: Seq<Request>,
        document_id: Id<Document>,
        name: ambre_core::Validated<ambre_core::Name>,
    ) {
        let event_tx = self.event_tx.clone();

        if let Some(tx) = event_tx {
            let api_base = self.api_base.clone();
            let url_scheme = self.url_scheme;
            let auth = self.auth_context();
            let doc_id = document_id;
            // An open document seals the name under the key the walk of its
            // log settled (`SYNC-234`).
            let cached_doc_key = match self.documents.get(&document_id).map(|ds| ds.sealing_key()) {
                Some(Ok(doc_key)) => Some(doc_key.clone()),
                Some(Err(refused)) => {
                    let _ = tx.send(SyncEvent::http_error(id, refused.at("RenameDocument")));
                    return;
                }
                None => None,
            };
            let own = self.exchange_key.clone().map(|ek| self.own_keys_with(ek));
            let signing_key = self.signing_key.clone();
            // A document not open unwraps its key under the checks of an
            // open, never against the wrapper the relay names (audit `P45`).
            let doc_type = self
                .doc_metadata
                .get(&document_id)
                .map_or(DocType::Prose, |(doc_type, _)| *doc_type);
            let my_user_id = self.user_id;
            let rule = self.log_rule(document_id);
            let log_document = self.log_document(document_id);
            let roots = self.roots(document_id, doc_type);
            let held = self.log_footings.get(&log_document).copied();
            crate::spawn(async move {
                let Some(signing_key) = signing_key else {
                    let _ = tx.send(SyncEvent::http_error(
                        id,
                        SyncError::SessionLocked.at("RenameDocument"),
                    ));
                    return;
                };
                // E2EE: the new name is sealed with the document key before it
                // leaves the client. The server only ever stores ciphertext.
                //
                // The doc is usually open (inline rename from its header), but the
                // launcher renames a closed doc. Fall back to fetching the member
                // list and ECDH-unwrapping our wrapped key, exactly as on open.
                let doc_key = match cached_doc_key {
                    Some(k) => k,
                    None => {
                        let Some(own) = own else {
                            let _ = tx.send(SyncEvent::http_error(
                                id,
                                SyncError::SessionLocked.at("RenameDocument"),
                            ));
                            return;
                        };
                        let check = crate::updates::KeyCheck {
                            document_id: doc_id,
                            log_document,
                            own,
                            my_user_id,
                            rule,
                            roots,
                            held,
                            url_scheme,
                            api_base: api_base.clone(),
                            auth: auth.clone(),
                        };
                        match crate::updates::members_key_via(&http::Fetch, check).await {
                            Ok(k) => k,
                            Err(failed) => {
                                let _ = tx.send(SyncEvent::HttpError {
                                    id,
                                    request: ApiRequest::Rest,
                                    failure: failed.failure,
                                });
                                return;
                            }
                        }
                    }
                };
                let name_enc = match Self::seal_document_name(doc_id, &doc_key, &signing_key, &name)
                {
                    Ok(name_enc) => name_enc,
                    Err(e) => {
                        let failed = SyncError::from(e).at("RenameDocument: name seal failed");
                        let _ = tx.send(SyncEvent::http_error(id, failed));
                        return;
                    }
                };

                // PATCH /api/documents/{id} (matches the server route).
                let url = crate::http::Url::<crate::http::ApiRoot>::of(url_scheme, &api_base)
                    .route(format!("/documents/{doc_id}"));
                let body = http::RenameDocumentRequest { name_enc };
                match http::patch_json_auth(&url, &body, auth).await {
                    Ok(()) => {
                        let _ = tx.send(SyncEvent::Done {
                            id,
                            evt: RestEvent::DocumentRenamed {
                                document_id: doc_id,
                            },
                        });
                    }
                    Err(e) => {
                        let _ = tx.send(SyncEvent::http_error(id, e));
                    }
                }
            });
        } else {
            crate::log::info!("Sync: RenameDocument {document_id:?} {name:?}");
            if let Some((_doc_type, old_name)) = self.doc_metadata.get_mut(&document_id) {
                *old_name = name;
            }
            self.reply(id, RestEvent::DocumentRenamed { document_id });
        }
    }
}

/// What a listed name opens under, by the document of its log. It holds the
/// key the walked or kept log accepted last (`SYNC-291`). It also holds the
/// links its latest open or rotation held in the session (`SYNC-302`).
#[derive(Clone, Default)]
pub(crate) struct KeptNames {
    pub(crate) keys: HashMap<Id<Document>, ambre_core::FixedBytes<ambre_core::KeyId>>,
    pub(crate) chains: HashMap<Id<Document>, crate::chain::Chain>,
}

/// One sealed name of a listing, with the wrapped key that opens it: a
/// document of the launcher, or the meta of a channel.
pub(crate) struct ListedName<'a> {
    pub(crate) document_id: Id<Document>,
    /// The document whose key and log open the name: the document itself, or
    /// the space of a public channel in the trash (`SYNC-436`).
    pub(crate) opened_by: Id<Document>,
    pub(crate) doc_key_enc: &'a ambre_core::Encoded<ambre_core::WrappedDocKey>,
    /// The signing key of the wrapper, which the copy binds. `None` for a
    /// self-wrapped owner row.
    pub(crate) wrapper_signing_pub_key: Option<&'a ambre_core::FixedBytes<ambre_core::PublicKey>>,
    pub(crate) name_enc: &'a ambre_core::Encoded<ambre_core::SealedName>,
    /// The key id the walked or kept log of the document accepted last,
    /// `None` for a document this client never walked (`SYNC-291`).
    pub(crate) kept: Option<ambre_core::FixedBytes<ambre_core::KeyId>>,
    /// The links the log of the document kept in this session, `None` when
    /// none: a name sealed under an older key walks them (`SYNC-302`).
    pub(crate) chain: Option<&'a crate::chain::Chain>,
    /// What the author of the name is checked against (`SYNC-135`).
    pub(crate) authors: &'a NameAuthors,
}

impl ListedName<'_> {
    /// The plaintext name, or `None`: the launcher then shows its neutral
    /// label.
    ///
    /// The relay names the wrapper of the copy. It can wrap a key of its own
    /// and seal a name of its choosing under it. The name opens only by an
    /// author the walked log admits (`SYNC-135`). It opens under the key the
    /// checks of an open accepted last for this log, kept across sessions
    /// (`SYNC-291`). It is sealed under that key, or under an older key the
    /// chain the log kept reaches from it (`SYNC-302`). A listing sends no
    /// request of its own, so a name past the kept chain, or a document never
    /// walked, shows none.
    pub(crate) fn open(
        &self,
        own: &crate::sharing::OwnKeys,
    ) -> Option<ambre_core::Validated<ambre_core::Name>> {
        self.open_placed(own).map(|(name, _)| name)
    }

    /// [`open`](Self::open), with the category sealed after the name of a
    /// private channel (`SYNC-422`).
    pub(crate) fn open_placed(
        &self,
        own: &crate::sharing::OwnKeys,
    ) -> Option<crate::placed_name::Placed> {
        let current = self.unwrap_key(own)?;
        if self.kept != Some(current.id()) {
            return None;
        }
        let none = crate::chain::Chain::new(self.opened_by, Vec::new());
        open_name_through(
            (self.document_id, self.opened_by),
            &current,
            self.name_enc,
            self.chain.unwrap_or(&none),
            self.authors,
        )
    }

    /// The current key, opened from the copy the listing serves.
    fn unwrap_key(&self, own: &crate::sharing::OwnKeys) -> Option<DocumentKey> {
        unwrap_listed_key(
            self.doc_key_enc,
            self.wrapper_signing_pub_key,
            own,
            self.opened_by,
        )
    }
}

/// The key a listing wrapped for this user. The copy binds the wrapper's
/// signing key, `None` for a self-wrapped owner row. The copy must be a wrap
/// of version 2 for `document`, the document the listing names it under
/// (`SYNC-347`, audit `P59`). `None` on any decode or crypto failure.
pub(crate) fn unwrap_listed_key(
    doc_key_enc: &ambre_core::Encoded<ambre_core::WrappedDocKey>,
    wrapper_signing: Option<&ambre_core::FixedBytes<ambre_core::PublicKey>>,
    own: &crate::sharing::OwnKeys,
    document: Id<Document>,
) -> Option<DocumentKey> {
    own.open(document, doc_key_enc, wrapper_signing)
        .ok()
        .map(|(key, _)| key)
}

/// The writers of the last log this client walked, by log document: what a
/// listed name is checked against (`SYNC-135`). A document this client never
/// walked shows no name, and costs no request.
#[derive(Clone, Debug, Default)]
pub(crate) struct NameAuthors(HashMap<Id<Document>, crate::membership_log::Writers>);

impl NameAuthors {
    /// Every name stands on its seal alone, as a document with no anchored
    /// log does.
    #[cfg(test)]
    pub(crate) fn unchecked(document_id: Id<Document>) -> Self {
        Self(HashMap::from([(
            document_id,
            crate::membership_log::Writers::Unchecked,
        )]))
    }

    /// Whether the log of `document_id` this client walked granted a writing
    /// role to the key that signed `sealed`. A log never walked admits none.
    fn admits(
        &self,
        document_id: Id<Document>,
        sealed: &ambre_core::Encoded<ambre_core::SealedName>,
    ) -> bool {
        self.0.get(&document_id).is_some_and(|writers| {
            pipeline::object_author(sealed).is_ok_and(|author| writers.admits(&author))
        })
    }
}

impl SyncState {
    /// What a listed name is checked against (`SYNC-135`). It reads the
    /// writers of the last log this client walked in the session, which an
    /// open or a members refresh records. A head persisted across sessions
    /// (audit `P43`) plugs in here.
    pub(crate) fn name_authors(&self) -> NameAuthors {
        NameAuthors(self.walked_writers.clone())
    }
}

/// Opens a sealed name with the key it names: `current`, or one the chain
/// `links` reach from it. `None` on any failure: a name sealed for another
/// document, a forged author, a key out of reach, a name past the cap. An
/// author the walked log never granted a writing role is refused before any
/// key is sought. So is any name of a log this client never walked
/// (`SYNC-135`).
#[cfg(test)]
pub(crate) fn open_name(
    document_id: Id<Document>,
    current: &DocumentKey,
    sealed: &ambre_core::Encoded<ambre_core::SealedName>,
    links: Vec<ambre_protocol::KeyLink>,
    authors: &NameAuthors,
) -> Option<ambre_core::Validated<ambre_core::Name>> {
    let chain = crate::chain::Chain::new(document_id, links);
    open_name_through((document_id, document_id), current, sealed, &chain, authors)
        .map(|(name, _)| name)
}

/// Opens a sealed name as [`open_name`] does, through the links `chain`
/// already holds. The pair names the document of the name, then the one whose
/// log admits its author.
pub(crate) fn open_name_through(
    (document_id, log): (Id<Document>, Id<Document>),
    current: &DocumentKey,
    sealed: &ambre_core::Encoded<ambre_core::SealedName>,
    chain: &crate::chain::Chain,
    authors: &NameAuthors,
) -> Option<crate::placed_name::Placed> {
    if !authors.admits(log, sealed) {
        return None;
    }
    let wanted = pipeline::object_key(sealed).ok()?;
    let key = crate::chain::find_key(current, &[], chain, wanted)?;
    let plaintext = pipeline::open_object(sealed, &pipeline::name_aad(document_id), &key).ok()?;
    // The name is read in place and copied once it is taken, so a refused
    // name leaves no copy behind. The wrapper wipes the opened bytes.
    plaintext.with_plaintext(|bytes| crate::placed_name::read(std::str::from_utf8(bytes).ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambre_crypto::MasterSeed;

    /// The seal that create and rename send holds the name under the
    /// document key (`SYNC-067`). The relay's bytes carry no plaintext, name
    /// that key, and open under it alone.
    #[test]
    fn a_document_name_reaches_the_relay_sealed_under_the_document_key() {
        let document_id = Id::<Document>::mint();
        let all = NameAuthors::unchecked(document_id);
        let signing_key = MasterSeed::from_array([5; 32]).derive_signing_key();
        let doc_key = DocumentKey::generate();
        let name = "Quarterly budget";
        let sent = SyncState::seal_document_name(
            document_id,
            &doc_key,
            &signing_key,
            &ambre_core::Validated::<ambre_core::Name>::parse(name).unwrap(),
        )
        .unwrap();
        let bytes = sent.as_bytes().to_vec();
        assert!(!bytes.windows(name.len()).any(|w| w == name.as_bytes()));
        assert_eq!(pipeline::object_key(&sent).unwrap(), doc_key.id());
        assert_eq!(
            open_name(document_id, &doc_key, &sent, Vec::new(), &all)
                .as_ref()
                .map(ambre_core::Validated::as_str),
            Some(name)
        );
        let other = DocumentKey::generate();
        assert_eq!(
            open_name(document_id, &other, &sent, Vec::new(), &all),
            None
        );
    }

    /// `SYNC-178`: a name past its budget is refused before it is sealed: no
    /// `Validated<Name>` holds it. The longest name, in four-byte
    /// characters, seals within what the relay reads, and an empty one is the
    /// overhead alone.
    #[test]
    fn a_name_past_its_budget_is_not_sealed() {
        let document_id = Id::<Document>::mint();
        let doc_key = DocumentKey::generate();
        let signing_key = MasterSeed::from_array([5; 32]).derive_signing_key();
        let seal = |name: &str| {
            let name = ambre_core::Validated::<ambre_core::Name>::parse(name).unwrap();
            SyncState::seal_document_name(document_id, &doc_key, &signing_key, &name)
        };
        let longest = "\u{1F600}".repeat(ambre_core::Encoded::<ambre_core::SealedName>::MAX_CHARS);
        assert_eq!(
            seal(&longest).unwrap().as_bytes().len(),
            ambre_core::Encoded::<ambre_core::SealedName>::MAX_LEN
        );
        assert_eq!(
            seal("").unwrap().as_bytes().len(),
            ambre_core::Encoded::<ambre_core::SealedName>::OVERHEAD
        );
        let past = "a".repeat(ambre_core::Encoded::<ambre_core::SealedName>::MAX_CHARS + 1);
        assert_eq!(
            ambre_core::Validated::<ambre_core::Name>::parse(past),
            Err(ambre_core::NameTooLong)
        );
    }

    /// A sealed name that is no text, or that runs past the cap, opens to no
    /// name. A member who seals one by hand gets the same answer as a forgery.
    #[test]
    fn a_sealed_name_that_is_no_text_or_past_the_cap_opens_to_none() {
        let document_id = Id::<Document>::mint();
        let all = NameAuthors::unchecked(document_id);
        let doc_key = DocumentKey::generate();
        let signing_key = MasterSeed::from_array([5; 32]).derive_signing_key();
        let seal = |bytes: Vec<u8>| {
            let sealed = pipeline::seal_object(
                &ambre_core::Confidential::<ambre_core::Plaintext>::new(bytes),
                &pipeline::name_aad(document_id),
                &doc_key,
                &signing_key,
            )
            .unwrap();
            sealed.into_name()
        };
        let at_cap = "a".repeat(ambre_core::NAME_MAX_CHARS);
        let past = "a".repeat(ambre_core::NAME_MAX_CHARS + 1);
        let open = |bytes: &[u8]| {
            open_name(
                document_id,
                &doc_key,
                &seal(bytes.to_vec()),
                Vec::new(),
                &all,
            )
        };
        assert_eq!(
            open(at_cap.as_bytes())
                .as_ref()
                .map(ambre_core::Validated::as_str),
            Some(at_cap.as_str())
        );
        assert_eq!(open(past.as_bytes()), None);
        assert_eq!(open(&[0xff, 0xfe]), None);
    }

    /// A name sealed three rotations ago opens with the current key and the
    /// chain, and stays closed without the chain (`SYNC-042`).
    #[test]
    fn a_name_sealed_before_a_rotation_opens_through_the_chain() {
        let document_id = Id::<Document>::mint();
        let all = NameAuthors::unchecked(document_id);
        let signing_key = MasterSeed::from_array([5; 32]).derive_signing_key();
        let keys: Vec<_> = (0..4).map(|_| DocumentKey::generate()).collect();
        let links: Vec<_> = keys
            .windows(2)
            .map(|pair| {
                pipeline::seal_link(
                    document_id,
                    &pair[0],
                    &pair[1],
                    ambre_protocol::LogHead::EMPTY,
                    &signing_key,
                )
            })
            .collect::<Result<_, _>>()
            .unwrap();
        let name = SyncState::seal_document_name(
            document_id,
            &keys[0],
            &signing_key,
            &ambre_core::Validated::<ambre_core::Name>::parse("Budget").unwrap(),
        )
        .unwrap();
        let current = &keys[3];
        assert_eq!(
            open_name(document_id, current, &name, links.clone(), &all)
                .as_ref()
                .map(ambre_core::Validated::as_str),
            Some("Budget")
        );
        assert_eq!(
            open_name(document_id, current, &name, Vec::new(), &all),
            None
        );
        // Another document's chain opens nothing here.
        let elsewhere = Id::<Document>::mint();
        assert_eq!(
            open_name(
                elsewhere,
                current,
                &name,
                links,
                &NameAuthors::unchecked(elsewhere)
            ),
            None
        );
    }

    /// Holds `SYNC-135`: a listed name opens only when the log this client
    /// walked granted its author a writing role. A stranger who holds the
    /// key seals a name the cipher alone would accept. A document this client
    /// never walked shows no name at all, and a walk that lands later shows
    /// the writer's.
    #[test]
    fn a_listed_name_opens_only_under_a_writer_of_the_walked_log() {
        let mut state = SyncState::new(
            LogicSink::channel().0,
            crate::http::Url::<crate::RelayHost>::new(String::new()),
        );
        let (document_id, doc_key) = (Id::<Document>::mint(), DocumentKey::generate());
        let writer = MasterSeed::from_array([5; 32]).derive_signing_key();
        let stranger = MasterSeed::from_array([6; 32]).derive_signing_key();
        let name = ambre_core::Validated::<ambre_core::Name>::parse("Budget").unwrap();
        let by_writer =
            SyncState::seal_document_name(document_id, &doc_key, &writer, &name).unwrap();
        let by_stranger =
            SyncState::seal_document_name(document_id, &doc_key, &stranger, &name).unwrap();
        let open = |state: &SyncState, sealed| {
            open_name(
                document_id,
                &doc_key,
                sealed,
                Vec::new(),
                &state.name_authors(),
            )
            .map(|name| name.as_str().to_owned())
        };

        assert_eq!(open(&state, &by_writer), None, "a log never walked");
        let author = FixedBytes::<PublicKey>::from_array(writer.verifying_key().to_bytes());
        state.walked_writers.insert(
            document_id,
            crate::membership_log::Writers::granted(std::iter::once(author).collect()),
        );
        assert_eq!(open(&state, &by_writer).as_deref(), Some("Budget"));
        assert_eq!(open(&state, &by_stranger), None, "a stranger to the log");
    }

    /// Holds `SYNC-302`. The listing wraps the current key, which the kept
    /// log accepted, and the name was sealed one rotation before it. The
    /// chain the open of the log kept reaches the older key, so the name
    /// shows with no request. With no kept chain, or when the kept log
    /// accepted another key, the name shows none. An open keeps its chain.
    #[test]
    fn a_listed_name_sealed_before_the_last_rotation_opens_through_the_kept_chain() {
        let mut state = SyncState::new(
            LogicSink::channel().0,
            crate::http::Url::<crate::RelayHost>::new(String::new()),
        );
        let document_id = Id::<Document>::mint();
        let writer = MasterSeed::from_array([5; 32]).derive_signing_key();
        let (old, current) = (DocumentKey::generate(), DocumentKey::generate());
        let link = pipeline::seal_link(
            document_id,
            &old,
            &current,
            ambre_protocol::LogHead::EMPTY,
            &writer,
        )
        .unwrap();
        let name = SyncState::seal_document_name(
            document_id,
            &old,
            &writer,
            &ambre_core::Validated::<ambre_core::Name>::parse("Budget").unwrap(),
        )
        .unwrap();
        let own = x25519_dalek::StaticSecret::from([1; 32]);
        let own_pub = crate::sharing::own_exchange_key(&own);
        let doc_key_enc =
            crate::sharing::wrap_anchored_b64(&own, &own_pub, document_id, &current, None).unwrap();
        let authors = NameAuthors::unchecked(document_id);
        let chain = crate::chain::Chain::new(document_id, [link.clone()]);
        let listed = |kept: Option<&DocumentKey>, chain: Option<&crate::chain::Chain>| {
            ListedName {
                document_id,
                opened_by: document_id,
                doc_key_enc: &doc_key_enc,
                wrapper_signing_pub_key: None,
                name_enc: &name,
                kept: kept.map(DocumentKey::id),
                chain,
                authors: &authors,
            }
            .open(&crate::sharing::OwnKeys::test(&own))
            .map(|name| name.as_str().to_owned())
        };
        assert_eq!(
            listed(Some(&current), Some(&chain)).as_deref(),
            Some("Budget")
        );
        assert_eq!(listed(Some(&current), None), None, "no kept chain");
        assert_eq!(
            listed(Some(&old), Some(&chain)),
            None,
            "the kept log accepted another key"
        );
        assert_eq!(listed(None, Some(&chain)), None, "a log never kept");

        // The open of the document keeps the links it accepted.
        state.handle_sync_event(SyncEvent::OpenDocumentReady {
            document_id,
            doc_key: crate::vouched::Vouched::assumed(current.clone()),
            snapshot_payload: None,
            snapshot_id: Id::<Snapshot>::genesis(document_id),
            covered_seq: Seq::<Relay>::ZERO,
            answer: crate::document::SnapshotAnswer::Unproven,
            held_snapshot: None,
            fallback: None,
            doc_type: DocType::Prose,
            existence: crate::Existence::LocalOnly,
            signing_keys: Vec::new(),
            role: Role::Owner,
            rotation_owed: ambre_core::RotationDebt::Settled,
            links: vec![link],
            writers: crate::membership_log::Writers::Unchecked,
            departed: None,
        });
        assert_eq!(
            state
                .kept_chains()
                .get(&document_id)
                .map(crate::chain::Chain::len),
            Some(1)
        );
    }

    /// `SYNC-436`: the name a delete seals for the trash opens for an owner of
    /// the space, under the key and the log of the space. Read as a name of
    /// the channel itself, or beside another channel, it opens nothing.
    #[test]
    fn a_public_channel_shows_its_name_in_the_trash() {
        let (sink, _rx) = crate::LogicSink::channel();
        let mut state = SyncState::new(
            sink,
            crate::http::Url::<crate::RelayHost>::new(String::new()),
        );
        state.signing_key = Some(MasterSeed::from_array([5; 32]).derive_signing_key());
        let space_id = Id::<Space>::mint();
        let space = space_id.document_id();
        let key = DocumentKey::generate();
        state.documents.insert(
            space,
            crate::SyncDocumentState::new(
                space,
                key.clone(),
                DocType::Murmure,
                crate::Existence::OnRelay,
            ),
        );
        let catalogued = ambre_bus::CataloguedName {
            space_id,
            name: ambre_core::Validated::<ambre_core::Name>::parse("general").unwrap(),
        };
        let meta = Id::<ambre_core::id::Meta>::mint();
        let seal = state.trash_seal(catalogued.clone()).expect("a seal");
        let name = seal.name_beside(meta).expect("a name");

        let own = x25519_dalek::StaticSecret::from([1; 32]);
        let own_pub = crate::sharing::own_exchange_key(&own);
        let copy = crate::sharing::wrap_anchored_b64(&own, &own_pub, space, &key, None).unwrap();
        let authors = NameAuthors::unchecked(space);
        let shown = |document_id, opened_by| {
            ListedName {
                document_id,
                opened_by,
                doc_key_enc: &copy,
                wrapper_signing_pub_key: None,
                name_enc: &name,
                kept: Some(key.id()),
                chain: None,
                authors: &authors,
            }
            .open(&crate::sharing::OwnKeys::test(&own))
            .map(|name| name.as_str().to_owned())
        };
        let meta = meta.document_id();
        assert_eq!(shown(meta, space).as_deref(), Some("general"));
        assert_eq!(shown(meta, meta), None);
        assert_eq!(shown(Id::<Document>::mint(), space), None);

        state.documents.clear();
        assert!(
            state.trash_seal(catalogued).is_none(),
            "no key of the space"
        );
    }

    /// A create answer that names another document, or no document, fails:
    /// only the minted id opens the name sealed under it (`SYNC-136`).
    #[test]
    fn a_create_fails_on_a_foreign_answer() {
        let minted = Id::<Document>::mint();
        let answer = SyncState::created_document(minted, minted);
        assert_eq!(answer.ok(), Some(minted));
        assert!(matches!(
            SyncState::created_document(minted, Id::<Document>::mint()),
            Err(crate::error::SyncError::WrongDocument { .. })
        ));
        let read = |id: String| {
            let body = serde_json::json!({ "document_id": id, "doc_type": "prose" });
            serde_json::from_value::<crate::http::CreateDocumentResponse>(body)
        };
        assert_eq!(
            read(minted.to_string()).map(|r| r.document_id).ok(),
            Some(minted)
        );
        assert!(read("not an id".into()).is_err());
    }
}
