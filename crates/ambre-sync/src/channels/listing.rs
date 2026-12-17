//! The key of each listed `meta` unwraps with the user's exchange key. A
//! channel key the catalogue holds is sealed under the space key that its
//! first bytes name (`SYNC-045`).

use super::*;

impl SyncState {
    /// List the channels the relay holds as public in a space (`SRV-189`),
    /// so a space admin can drop an entry whose channel is gone.
    pub(crate) fn handle_list_space_channels(&self, space_id: Id<Space>) {
        let Some(tx) = self.event_tx.clone() else {
            crate::log::warning!("Sync: no relay on this transport, no channels of a space");
            return;
        };
        let api_base = self.api_base.clone();
        let url_scheme = self.url_scheme;
        let auth = self.auth_context();
        // The removals verify against the log of the space, walked from the
        // footing of its open. With none, no removal holds (`SYNC-373`).
        let space_doc = space_id.document_id();
        let footing = self.footing(space_doc);
        let rule = self.log_rule(space_doc);
        crate::spawn(async move {
            let http = crate::sharing::GlooHttp { auth };
            let result = crate::catalogue::list_space_channels(
                &http,
                &crate::http::Url::<crate::http::ApiRoot>::of(url_scheme, &api_base),
                space_id,
                footing,
                &rule,
            )
            .await;
            let _ = tx.send(SyncEvent::SpaceChannelsListed { space_id, result });
        });
    }

    /// The answer of
    /// [`handle_list_space_channels`](Self::handle_list_space_channels), on
    /// the Sync loop. A failure answers nothing: the catalogue stays as it is.
    pub(crate) fn space_channels_listed(
        &self,
        space_id: Id<Space>,
        result: Result<crate::catalogue::Listed, http::HttpError>,
    ) {
        match result {
            Ok(listed) => self.send_to_logic(LogicEvent::SpaceChannels {
                space_id,
                channels: listed.channels,
                removed: listed.removed,
            }),
            Err(message) => {
                crate::log::warning!(
                    "Sync: listing the channels of space {space_id} failed: {message}"
                );
            }
        }
    }

    /// List every channel this user is a member of (`SRV-191`), at start and
    /// on each share of a Murmure document. That share is how the relay tells
    /// a member a channel added them (`SRV-192`).
    pub(crate) fn handle_list_member_channels(&mut self) {
        let asked = self.member_channels_asked.issue();
        let Some(tx) = self.event_tx.clone() else {
            crate::log::warning!("Sync: no relay on this transport, no channels of the user");
            return;
        };
        let api_base = self.api_base.clone();
        let url_scheme = self.url_scheme;
        let auth = self.auth_context();
        let own = self.exchange_key.clone().map(|ek| self.own_keys_with(ek));
        // A listed name opens under the key the walked or kept log of its
        // meta accepted alone (`SYNC-291`), from an author it admits
        // (`SYNC-135`).
        // A name sealed before the last rotation opens through the chain the
        // log of its meta kept, with no request (`SYNC-302`).
        let kept = self.kept_names();
        let authors = self.name_authors();
        crate::spawn(async move {
            let url = crate::http::Url::<crate::http::ApiRoot>::of(url_scheme, &api_base)
                .route("/channels");
            let result =
                match http::get_json_auth::<http::MemberChannelsResponse>(&url, auth.clone()).await
                {
                    Ok(answer) => {
                        let names = match own.as_ref() {
                            Some(own) => open_channel_names(&answer, &authors, own, &kept),
                            None => Vec::new(),
                        };
                        let keys = own
                            .as_ref()
                            .map(|own| listed_keys(&answer, own))
                            .unwrap_or_default();
                        let (channels, spaces, peers) = answer.listing();
                        Ok(MemberListing {
                            channels,
                            spaces,
                            names,
                            peers,
                            keys,
                        })
                    }
                    Err(message) => Err(message),
                };
            let _ = tx.send(SyncEvent::MemberChannelsListed { asked, result });
        });
    }

    /// The answer of
    /// [`handle_list_member_channels`](Self::handle_list_member_channels), on
    /// the Sync loop. A failure answers nothing: the next share asks again.
    /// An answer a later listing overtook answers nothing either.
    /// The key of each listed `meta` is kept, and the Logic thread learns
    /// which `meta` it may watch.
    pub(crate) fn member_channels_listed(
        &mut self,
        asked: ambre_core::Seq<crate::generation::Listing>,
        result: Result<MemberListing, http::HttpError>,
    ) {
        if asked != self.member_channels_asked.latest() {
            return;
        }
        match result {
            Ok(MemberListing {
                channels,
                spaces,
                names,
                peers,
                keys,
            }) => {
                let metas = keys.iter().map(|(listed, _)| *listed).collect::<Vec<_>>();
                self.listed_keys = keys
                    .into_iter()
                    .map(|(listed, key)| (listed.channel_id, (listed.meta, key)))
                    .collect();
                self.send_to_logic(LogicEvent::MemberChannels {
                    channels,
                    spaces,
                    names,
                    peers,
                    metas,
                });
            }
            Err(message) => {
                crate::log::warning!("Sync: listing the channels of the user failed: {message}");
            }
        }
    }
}

/// What a listing of the user's channels answers: the channels, the spaces,
/// and the name each named channel shows before it opens. Each direct
/// message also carries its other members.
pub(crate) struct MemberListing {
    pub(crate) channels: Vec<MemberChannel>,
    pub(crate) spaces: Vec<Id<Space>>,
    pub(crate) names: Vec<ChannelName>,
    pub(crate) peers: Vec<ambre_bus::DirectPeers>,
    /// The key of each channel's `meta` that opened, with its channel.
    pub(crate) keys: Vec<(ambre_bus::ChannelMeta, DocumentKey)>,
}

/// The key of each `meta` of `answer`, unwrapped with the user's exchange
/// key. A key that does not open is left out: its channel is not watched.
pub(super) fn listed_keys(
    answer: &http::MemberChannelsResponse,
    own: &crate::sharing::OwnKeys,
) -> Vec<(ambre_bus::ChannelMeta, DocumentKey)> {
    answer
        .channels
        .iter()
        .filter_map(|entry| {
            let key = crate::documents::unwrap_listed_key(
                &entry.doc_key_enc,
                (
                    entry.wrapper_exchange_pub_key.as_ref(),
                    entry.wrapper_signing_pub_key.as_ref(),
                ),
                own,
                entry.meta_id.document_id(),
            )?;
            let listed = ambre_bus::ChannelMeta {
                channel_id: entry.channel_id,
                meta: entry.meta_id,
                last: entry.meta_last,
                call: entry.call,
            };
            Some((listed, key))
        })
        .collect()
}

/// The names sealed beside each meta of `answer`, opened with the user's
/// wrapped key of that meta (`SYNC-171`). A name opens only from an author
/// `authors` admits (`SYNC-135`). It opens under the key `kept` holds for it
/// (`SYNC-291`), or an older key the kept chain of the meta reaches from it
/// (`SYNC-302`). A name that does not open is none, and so is an empty one:
/// a rename clears a name that way.
pub(super) fn open_channel_names(
    answer: &http::MemberChannelsResponse,
    authors: &crate::documents::NameAuthors,
    own: &crate::sharing::OwnKeys,
    kept: &crate::documents::KeptNames,
) -> Vec<ChannelName> {
    let mut names = Vec::new();
    for entry in &answer.channels {
        let Some(name_enc) = entry.name_enc.as_ref() else {
            continue;
        };
        let listed = crate::documents::ListedName {
            document_id: entry.meta_id.document_id(),
            doc_key_enc: &entry.doc_key_enc,
            wrapper_exchange_pub_key: entry.wrapper_exchange_pub_key.as_ref(),
            wrapper_signing_pub_key: entry.wrapper_signing_pub_key.as_ref(),
            name_enc,
            kept: kept.keys.get(&entry.meta_id.document_id()).copied(),
            chain: kept.chains.get(&entry.meta_id.document_id()),
            authors,
        };
        match listed.open(own) {
            Some(name) if !ambre_core::name_is_empty(&name) => names.push(ChannelName {
                channel_id: entry.channel_id,
                name,
            }),
            _ => {}
        }
    }
    names
}

/// The aad of a sealed channel key: it binds the key to its channel, so a
/// catalogue entry moved under another channel fails to open.
fn channel_key_aad(channel_id: Id<Channel>) -> ambre_core::Aad {
    let mut aad = b"ambre-channel-key:".to_vec();
    aad.extend_from_slice(channel_id.as_bytes());
    ambre_core::Aad::new(aad)
}

/// The digest of an entry in request form: the anchor of the log a first
/// entry opens, and the link the entry after it carries.
pub(super) fn digest_of(
    entry: &ambre_core::Encoded<ambre_core::EncodedLogEntry>,
) -> Option<FixedBytes<ambre_protocol::EntryDigest>> {
    membership_log::decode(std::slice::from_ref(entry))
        .first()
        .and_then(membership_log::digest)
}

/// The channel key sealed under the space key for the catalogue, with the
/// anchor of meta's log beside it (`SYNC-104`). The id of the space key leads
/// the sealed bytes. A reader then opens it with the one key it names
/// (`SYNC-045`), and a rotation of the space shows which entries it left
/// behind.
pub(crate) fn seal_channel_key(
    channel_id: Id<Channel>,
    channel_key: &DocumentKey,
    space_key: &DocumentKey,
    meta_anchor: FixedBytes<ambre_protocol::EntryDigest>,
) -> Result<SealedChannelKey, SyncError> {
    let (nonce, ciphertext) = ambre_crypto::aead::seal_anchored_key(
        channel_key,
        &channel_key_aad(channel_id),
        space_key,
        Some(&meta_anchor),
    )?;
    Ok(SealedChannelKey::from_parts(
        space_key.id(),
        &nonce,
        &ciphertext,
    ))
}

/// The id of the space key a catalogue entry was sealed under. `None` for
/// bytes too short to name one.
pub(crate) fn sealed_under(sealed: &SealedChannelKey) -> Option<FixedBytes<KeyId>> {
    sealed.key_id()
}

/// Unseal a channel key the catalogue holds, with the anchor sealed beside it.
/// The space key that opens it is the one its first bytes name, as `keys`
/// reach it.
pub(crate) fn unseal_channel_key(
    channel_id: Id<Channel>,
    sealed: &SealedChannelKey,
    keys: &crate::chain::Keyring,
) -> Result<(DocumentKey, Option<FixedBytes<ambre_protocol::EntryDigest>>), SyncError> {
    let (key_id, nonce, ciphertext) = sealed
        .split()
        .ok_or(SyncError::Malformed(Part::SealedChannelKey))?;
    let space_key = keys.find(key_id).ok_or(SyncError::KeyOutOfReach)?;
    let space_key = &space_key;
    let (key, anchor) = ambre_crypto::aead::open_anchored_key(
        &nonce,
        &ciphertext,
        &channel_key_aad(channel_id),
        space_key,
    )?;
    Ok((key, anchor))
}

/// The self-join key: the catalogue's key, unsealed and wrapped for this
/// user alone, as the Murmure spaces spec asks of a self-join, and its id.
/// The wrap carries the anchor the catalogue sealed, so the joiner replays
/// meta's log from the word of the member who created the channel. It binds
/// `meta`, whose rows it lands on (audit `P59`). The join task wraps once the
/// join head names the meta, so only the tests take the two steps at once.
#[cfg(test)]
pub(crate) fn join_key(
    channel_id: Id<Channel>,
    meta: Id<Document>,
    sealed: &SealedChannelKey,
    space_keys: &crate::chain::Keyring,
    own: &crate::sharing::OwnKeys,
) -> Result<
    (
        ambre_core::Encoded<ambre_core::WrappedDocKey>,
        FixedBytes<KeyId>,
    ),
    SyncError,
> {
    let unsealed = unseal_channel_key(channel_id, sealed, space_keys)?;
    // The joiner wraps its own copy.
    let signing = own.recipient().ok_or(SyncError::NoPostQuantumKeys)?.signing;
    let wrapped = wrap_join_key(meta, &unsealed, own, signing)?;
    Ok((wrapped, unsealed.0.id()))
}

/// The listing the relay answered, as the bus carries it. One row the client
/// cannot read refused the whole listing when it was read. A channel opened
/// on part of its documents would show a history with holes.
pub(crate) fn channel_documents(entries: &[http::ChannelDocumentEntry]) -> Vec<ChannelDocument> {
    entries
        .iter()
        .map(|e| ChannelDocument {
            document_id: e.document_id,
            kind: e.kind,
        })
        .collect()
}
