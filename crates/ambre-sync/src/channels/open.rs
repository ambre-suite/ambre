use super::*;

/// What an activity fetch does before it asks the relay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ActivityFetch {
    /// Ask for the activity alone.
    Plain,
    /// Move every read cursor to its last number first.
    MarkAllReadFirst,
}

impl SyncState {
    // -- Channels --------------------------------------------------------------

    /// List the documents of a channel, so the Logic thread can open them.
    ///
    /// A channel travels as its documents (`SRV-102`): this is its only
    /// request of its own. The relay answers the same refusal to an unknown
    /// channel and to a caller who is no member of it (`SRV-047`).
    /// `listed_in` names the space whose catalogue lists the channel; the
    /// listing answer then records which log admits a self-join (`SYNC-106`).
    pub(crate) fn handle_open_channel(
        &self,
        channel_id: Id<Channel>,
        listed_in: Option<Id<Space>>,
    ) {
        let Some(tx) = self.event_tx.clone() else {
            // No event bus, no HTTP: say so instead of leaving the view waiting.
            self.send_to_logic(LogicEvent::ChannelOpenFailed {
                channel_id,
                failure: ApiFailure::Local(ambre_core::LocalFailure::NoRelay),
            });
            return;
        };
        let api_base = self.api_base.clone();
        let url_scheme = self.url_scheme;
        let auth = self.auth_context();
        crate::spawn(async move {
            let url = crate::http::Url::<crate::http::ApiRoot>::of(url_scheme, &api_base)
                .route(format!("/channels/{channel_id}/documents"));
            let result = http::get_json_auth::<http::ChannelDocumentsResponse>(&url, auth)
                .await
                .map(|resp| channel_documents(&resp.documents));
            let _ = tx.send(SyncEvent::ChannelListed {
                channel_id,
                listed_in,
                result,
            });
        });
    }

    /// The answer of [`handle_open_channel`](Self::handle_open_channel), on
    /// the Sync loop.
    pub(crate) fn channel_listed(
        &mut self,
        channel_id: Id<Channel>,
        listed_in: Option<Id<Space>>,
        result: Result<Vec<ChannelDocument>, http::HttpError>,
    ) {
        match result {
            Ok(documents) => {
                // A mark the Logic thread sent while the listing was in
                // flight outlives the open that asked it (`SYNC-230`).
                let listed_in = self.listed_channels.get(&channel_id).copied().or(listed_in);
                // The channel's members live in meta's log. Mark it as one
                // that admits a self-join exactly when a catalogue lists the
                // channel, and forget the mark when it no longer does.
                let metas: Vec<Id<Document>> = documents
                    .iter()
                    .filter(|d| d.kind == ChannelDocumentKind::Meta)
                    .map(|d| d.document_id)
                    .collect();
                for meta in metas {
                    self.listing_metas.insert(channel_id, meta);
                    match listed_in {
                        Some(space_id) => self.self_join_logs.insert(meta, space_id),
                        None => self.self_join_logs.remove(&meta),
                    };
                }
                self.send_to_logic(LogicEvent::ChannelDocuments {
                    channel_id,
                    documents,
                });
            }
            Err(error) if error.is(ambre_core::RefusalCode::Forbidden) => {
                // No member of the channel any more: a leave or a delete
                // whose answer was lost, or one from another client.
                crate::log::info!("Sync: channel {channel_id} refused its listing");
                self.send_to_logic(LogicEvent::ChannelRefused { channel_id });
            }
            Err(error) => {
                crate::log::warning!("Sync: listing channel {channel_id} failed: {error}");
                self.send_to_logic(LogicEvent::ChannelOpenFailed {
                    channel_id,
                    failure: error.failure(),
                });
            }
        }
    }

    /// The catalogue of `space_id` lists `channel_id`, which opened with no
    /// space or under another. The log of its `meta` admits a self-join from
    /// now on, and each open document of the channel walks it again
    /// (`SYNC-230`). A listing still in flight marks the log at its answer.
    pub(crate) fn mark_channel_listed(&mut self, channel_id: Id<Channel>, space_id: Id<Space>) {
        if self.listed_channels.insert(channel_id, space_id) == Some(space_id) {
            return;
        }
        let Some(meta) = self.listing_metas.get(&channel_id).copied() else {
            return;
        };
        self.self_join_logs.insert(meta, space_id);
        self.walk_log_again(meta);
    }

    /// The walk of the log of `document_id` set a new word. When that
    /// document is a space, each channel log it lists heeds the word, so
    /// each walks again (`SYNC-230`).
    pub(crate) fn space_word_changed(&mut self, document_id: Id<Document>) {
        let metas: Vec<Id<Document>> = self
            .self_join_logs
            .iter()
            .filter(|(_, space_id)| space_id.document_id() == document_id)
            .map(|(meta, _)| *meta)
            .collect();
        for meta in metas {
            self.walk_log_again(meta);
        }
    }

    /// A walk found the log of `document_id` rooted outside the space that
    /// lists it (audit `N16`). An earlier walk, run before this client held
    /// the space's word, accepted its key and its deltas. The document now
    /// takes no delta, and the deltas it held sealed are dropped. The Logic
    /// thread learns the open failed, so it ends the channel (`SYNC-231`).
    pub(crate) fn fail_rooted_outside(&mut self, document_id: Id<Document>) {
        let Some(doc_state) = self.documents.get_mut(&document_id) else {
            return;
        };
        doc_state.writers = crate::membership_log::Writers::granted(Default::default());
        doc_state.unvouched.clear();
        doc_state.refused.clear();
        doc_state.gate.end();
        crate::log::warning!("Sync: the log of {document_id:?} starts outside its space");
        self.send_to_logic(LogicEvent::DocumentOpenFailed {
            document_id,
            cause: ambre_bus::OpenFailure::RootOutsideSpace,
        });
    }

    /// Lists the members of each open document whose log is that of `meta`,
    /// so the walk runs again under the rule `log_rule` now gives. Each delta
    /// a walk refused as no writer's waits for that answer, which decides it
    /// again (`SYNC-211`, `SYNC-230`).
    fn walk_log_again(&mut self, meta: Id<Document>) {
        let documents: Vec<Id<Document>> = self
            .documents
            .keys()
            .copied()
            .filter(|document_id| self.log_document(*document_id) == meta)
            .collect();
        for document_id in documents {
            let Some(doc_state) = self.documents.get_mut(&document_id) else {
                continue;
            };
            let floor = doc_state.directory_asked.latest();
            let mut refused = std::mem::take(&mut doc_state.refused);
            for held in &mut refused {
                held.seen = floor;
            }
            doc_state.unvouched.extend(refused);
            crate::trim_held(&mut doc_state.unvouched);
            self.handle_list_document_members(None, document_id);
            // Until the answer, the document lands no delta and seals no
            // frame: the walk may find the log rooted outside (`SYNC-232`).
            if let Some(doc_state) = self.documents.get_mut(&document_id) {
                let asked = doc_state.directory_asked.latest();
                doc_state.gate.walk(floor, asked);
            }
        }
    }

    /// The answer to the listing `asked` walked the log of `document_id`
    /// under the rule of its space, and found it rooted in that space. A walk
    /// it answers lets the deltas it held settle. It seals the frames it
    /// held, in the order they were written. It fetches the snapshots it
    /// deferred again (`SYNC-232`, `SYNC-234`).
    pub(crate) fn release_walk(
        &mut self,
        document_id: Id<Document>,
        asked: ambre_core::Seq<crate::generation::Listing>,
    ) {
        let Some(released) = self
            .documents
            .get_mut(&document_id)
            .and_then(|doc_state| doc_state.gate.release(asked))
        else {
            return;
        };
        self.settle_unvouched(document_id, asked);
        // The refused frames leave first, at their own clocks, then the edits
        // the walk held, at the next clocks (`SYNC-129`, `SYNC-234`).
        self.resend_refused(document_id, released.resend, released.outbound);
        for (snapshot_id, covered_seq) in released.snapshots {
            self.fetch_announced_snapshot(document_id, snapshot_id, covered_seq);
        }
    }

    /// The document whose log and links vouch for the key of `document_id`:
    /// the `meta` of the channel that groups it, or the document itself
    /// (`SYNC-229`). The relay serves a document of a channel the rows and
    /// the links of its `meta`, so no other log names its key.
    pub(crate) fn log_document(&self, document_id: Id<Document>) -> Id<Document> {
        self.channel_metas
            .get(&document_id)
            .map_or(document_id, |meta| meta.document_id())
    }

    /// The documents open here whose log is the log of `meta`, `meta` aside:
    /// the open documents of the channel whose `meta` it is. A revoke on that
    /// log caps its member in each of them (`SYNC-311`).
    pub(crate) fn open_channel_documents(&self, meta: Id<Document>) -> Vec<Id<Document>> {
        self.channel_metas
            .iter()
            .filter(|(document_id, of)| {
                of.document_id() == meta
                    && **document_id != meta
                    && self.documents.contains_key(document_id)
            })
            .map(|(document_id, _)| *document_id)
            .collect()
    }

    /// The rule a walk of `document_id`'s log applies, the log of its `meta`
    /// for a document of a channel. A self-join is valid in the log of a
    /// channel a catalogue lists, and nowhere else (`SYNC-106`). That log
    /// also heeds the word of its space, as the walk of the open space's log
    /// last said it.
    pub(crate) fn log_rule(&self, document_id: Id<Document>) -> membership_log::LogRule {
        match self.self_join_logs.get(&self.log_document(document_id)) {
            Some(space_id) => membership_log::LogRule {
                self_join: membership_log::public_channel_self_join,
                space: self
                    .documents
                    .get(&space_id.document_id())
                    .map(|space| space.word.clone()),
            },
            None => membership_log::LogRule::document(),
        }
    }

    /// What this client holds out of band to root the log of an open of
    /// `document_id`, a document of `doc_type`, on. The roots of the session
    /// count for a Murmure open alone (`SYNC-235`): a Prose, Trame or Toile
    /// open stands on its own link (`SYNC-205`, `SYNC-210`).
    pub(crate) fn roots(
        &self,
        document_id: Id<Document>,
        doc_type: DocType,
    ) -> crate::key_vouch::Roots {
        crate::key_vouch::Roots {
            pin: self.pinned_inviters.get(&document_id).copied(),
            session: match doc_type {
                DocType::Murmure => self.murmure_roots.iter().copied().collect(),
                // The settings log is rooted on the user's own key, which `signer`
                // names (`SETTINGS-001`).
                DocType::Trame | DocType::Toile | DocType::Prose | DocType::Settings => Vec::new(),
            },
            signer: self.author_pub_key(),
            catalogue: self.catalogue_pin(document_id),
        }
    }

    /// The channel key the catalogue pins for the channel whose `meta` logs
    /// `document_id`, if a catalogue lists it (`SYNC-299`).
    pub(crate) fn catalogue_pin(
        &self,
        document_id: Id<Document>,
    ) -> Option<crate::key_vouch::CataloguePin> {
        let meta = self.log_document(document_id);
        self.listing_metas
            .iter()
            .find(|(_, listed)| **listed == meta)
            .and_then(|(channel_id, _)| self.catalogue_pins.get(channel_id))
            .copied()
    }

    /// Pins the channel key that `listed`, the catalogue entry of `channel_id`
    /// in its space, holds (`SYNC-299`). The entry unseals under a key of the
    /// space. One that does not unseal pins no key, so every open of the
    /// channel fails closed. A channel no catalogue lists drops its pin.
    pub(crate) fn pin_catalogue(
        &mut self,
        channel_id: Id<Channel>,
        listed: Option<(Id<Space>, &SealedChannelKey)>,
    ) {
        let Some((space_id, sealed)) = listed else {
            self.catalogue_pins.remove(&channel_id);
            return;
        };
        let pin = self
            .space_keys(space_id)
            .and_then(|(keys, _)| unseal_channel_key(channel_id, sealed, &keys))
            .map_or_else(
                |error| {
                    crate::log::warning!(
                        "Sync: the catalogue entry of channel {channel_id} does not unseal: {error}"
                    );
                    crate::key_vouch::CataloguePin::Unreadable
                },
                |(key, _)| crate::key_vouch::CataloguePin::Key(key.id()),
            );
        self.catalogue_pins.insert(channel_id, pin);
    }

    /// The answer to a channel creation or a self-join, on the Sync loop.
    pub(crate) fn channel_answered(
        &self,
        channel_id: Id<Channel>,
        result: Result<LogicEvent, http::HttpError>,
    ) {
        match result {
            Ok(event) => self.send_to_logic(event),
            Err(error) => {
                crate::log::warning!("Sync: channel {channel_id} request failed: {error}");
                self.send_to_logic(LogicEvent::ChannelRequestFailed {
                    channel_id,
                    failure: error.failure(),
                });
            }
        }
    }

    /// Whether the document of `space_id` is open here and on its way to the
    /// relay, which does not hold it yet.
    pub(crate) fn space_on_its_way(&self, space_id: Id<Space>) -> bool {
        self.documents
            .get(&space_id.document_id())
            .is_some_and(|space| space.existence == crate::Existence::LocalOnly)
    }

    /// Run the channel creations that waited on `document_id`, now on the
    /// relay (`SYNC-189`).
    pub(crate) fn release_creations(&mut self, document_id: Id<Document>) {
        for command in self.held_creations.remove(&document_id).unwrap_or_default() {
            self.handle_command(command);
        }
    }

    /// Fail the channel creations that waited on `document_id`, whose own
    /// creation failed: the view learns each one (`SYNC-189`).
    pub(crate) fn refuse_creations(&mut self, document_id: Id<Document>) {
        for command in self.held_creations.remove(&document_id).unwrap_or_default() {
            if let SyncCommand::CreateChannel { channel_id, .. } = command {
                self.send_to_logic(LogicEvent::ChannelRequestFailed {
                    channel_id,
                    failure: ApiFailure::Local(ambre_core::LocalFailure::NotOnRelay),
                });
            }
        }
    }

    /// The keys of an open space that the relay holds, and this user's
    /// exchange key: what a channel creation and a self-join both need. A
    /// catalogue entry sealed before a rotation of the space opens under the
    /// older key it names.
    pub(crate) fn space_keys(
        &self,
        space_id: Id<Space>,
    ) -> Result<(crate::chain::Keyring, StaticSecret), SyncError> {
        let space = self
            .documents
            .get(&space_id.document_id())
            .ok_or(SyncError::NotOpen)?;
        if space.existence == crate::Existence::LocalOnly {
            return Err(SyncError::NotOnRelay);
        }
        let exchange_key = self.exchange_key.clone().ok_or(SyncError::SessionLocked)?;
        Ok((space.keyring(), exchange_key))
    }
}
