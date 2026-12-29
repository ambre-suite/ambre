//! A self-join wraps the key of the catalogue for this user alone. A
//! member whose keys differ from the ones this session showed is refused
//! (`CHROME-140`).

use super::*;

/// The name of a public channel on its way to the trash.
pub(crate) struct TrashSeal {
    /// The key of the space, which every owner of it holds.
    key: crate::vouched::Vouched,
    signing_key: ed25519_dalek::SigningKey,
    name: ambre_core::Validated<ambre_core::Name>,
}

impl TrashSeal {
    /// The name sealed beside `meta`, the document the trash lists.
    pub(crate) fn name_beside(
        &self,
        meta: Id<ambre_core::id::Meta>,
    ) -> Option<ambre_core::Encoded<ambre_core::SealedName>> {
        crate::placed_name::seal(
            meta.document_id(),
            &self.key,
            &self.signing_key,
            &self.name,
            None,
        )
        .ok()
    }
}

impl SyncState {
    /// Join a public channel alone. Unseal the catalogue's key with the space
    /// key, wrap it for this user alone, and ask the relay for the member row.
    /// The key never leaves this worker. The request carries a `SelfJoin`
    /// entry signed at the end of meta's log, which the relay's join head
    /// names with the role the join grants.
    pub(crate) fn handle_join_channel(
        &self,
        channel_id: Id<Channel>,
        space_id: Id<Space>,
        sealed: &SealedChannelKey,
    ) {
        let prepared = self
            .event_tx
            .clone()
            .ok_or(SyncError::NoRelay)
            .and_then(|tx| {
                let (space_keys, exchange_key) = self.space_keys(space_id)?;
                let author = self.author().ok_or(SyncError::SessionLocked)?;
                let unsealed = unseal_channel_key(channel_id, sealed, &space_keys)?;
                let own = self.own_keys_with(exchange_key);
                Ok((tx, unsealed, own, author))
            });
        let (tx, unsealed, own, author) = match prepared {
            Ok(prepared) => prepared,
            Err(message) => return self.channel_answered(channel_id, Err(message.into())),
        };
        let api_base = self.api_base.clone();
        let url_scheme = self.url_scheme;
        let auth = self.auth_context();
        crate::spawn(async move {
            let url = crate::http::Url::<crate::http::ApiRoot>::of(url_scheme, &api_base)
                .route(format!("/channels/{channel_id}/join"));
            let result = async {
                let head =
                    http::get_json_auth::<http::JoinHeadResponse>(&url, auth.clone()).await?;
                // The copy lands on the rows of the meta the join head names,
                // and binds it (audit `P59`). The key is this user's own, so a
                // meta the relay names wrongly opens nothing for anyone else.
                let doc_key_enc =
                    wrap_join_key(head.meta_id.document_id(), &unsealed, &own, author.public())?;
                // The entry commits to the copy (`SYNC-371`).
                let wrap = ambre_crypto::kem_wrap::wrap_digest(&doc_key_enc);
                let entry = self_join_entry(&author, &head, (unsealed.0.id(), Some(wrap)))?;
                let body = http::JoinChannelRequest { doc_key_enc, entry };
                http::post_json_auth_ok(&url, &body, auth).await?;
                Ok::<_, http::HttpError>(())
            }
            .await;
            let _ = tx.send(SyncEvent::ChannelJoined { channel_id, result });
        });
    }
}

impl SyncState {
    /// Ask the relay to put a channel in the trash, with every document it
    /// groups (`SRV-453`). The documents stay open here until the Logic thread
    /// hears the answer and closes them, so a refusal leaves the channel whole.
    ///
    /// The name of a public channel lives in the catalogue of its space, which
    /// the trash does not open. `catalogued` seals it beside the channel,
    /// under the key of the space (`SYNC-436`). A name that does not seal
    /// leaves the channel without one there, and never stops the delete.
    pub(crate) fn handle_delete_channel(
        &self,
        channel_id: Id<Channel>,
        catalogued: Option<ambre_bus::CataloguedName>,
    ) {
        let Some(tx) = self.event_tx.clone() else {
            return self.channel_answered(channel_id, Err(SyncError::NoRelay.into()));
        };
        let url = crate::http::Url::<crate::http::ApiRoot>::of(self.url_scheme, &self.api_base);
        let auth = self.auth_context();
        let seal = catalogued.and_then(|listed| self.trash_seal(listed));
        crate::spawn(async move {
            let route = url.route(format!("/channels/{channel_id}"));
            let named = match seal {
                Some(seal) => {
                    let head = url.route(format!("/channels/{channel_id}/join"));
                    http::get_json_auth::<http::JoinHeadResponse>(&head, auth.clone())
                        .await
                        .ok()
                        .and_then(|head| seal.name_beside(head.meta_id))
                }
                None => None,
            };
            let result = match named {
                Some(name_enc) => {
                    let body = http::DeleteChannelRequest { name_enc };
                    let method = http::Method::Delete;
                    http::send_json_auth_via(&http::Fetch, method, &route, &body, &auth).await
                }
                None => http::delete_auth(&route, auth).await,
            };
            let _ = tx.send(SyncEvent::ChannelDeleted { channel_id, result });
        });
    }

    /// What seals `listed` for the trash: the key of its space, open here, and
    /// this user's signature. `None` where one of them is missing.
    pub(crate) fn trash_seal(&self, listed: ambre_bus::CataloguedName) -> Option<TrashSeal> {
        let space = self.documents.get(&listed.space_id.document_id())?;
        Some(TrashSeal {
            key: space.sealing_key().ok()?.clone(),
            signing_key: self.signing_key.clone()?,
            name: listed.name,
        })
    }

    /// Ask the relay to remove this user from a channel. The documents stay
    /// open here until the Logic thread hears the answer and closes them. A
    /// refusal leaves the channel whole, as with a delete.
    ///
    /// The census opens each document of the channel not open here first,
    /// so the departure caps this user in each one (`SYNC-312`). `named`
    /// lists the documents the sealed `meta` names (`SYNC-320`), and
    /// `threads` the threads they name (`SYNC-321`).
    pub(crate) fn handle_leave_channel(
        &mut self,
        channel_id: Id<Channel>,
        named: crate::census::Named,
    ) {
        self.begin_removal(
            crate::census::Removal::LeaveChannel { channel_id },
            Some(named),
        );
    }

    /// The departure of [`handle_leave_channel`](Self::handle_leave_channel),
    /// from the documents open here.
    pub(crate) fn leave_channel_now(&self, channel_id: Id<Channel>) {
        let Some(tx) = self.event_tx.clone() else {
            return self.channel_answered(channel_id, Err(SyncError::NoRelay.into()));
        };
        let (Some(author), Some(exchange_key)) = (self.author(), self.exchange_key.clone()) else {
            return self.channel_answered(
                channel_id,
                Err(crate::http::HttpError::Local(
                    ambre_core::LocalFailure::NotSignedIn,
                )),
            );
        };
        // The departure caps this user in each document of the channel open
        // here, at the last clock they wrote in it (`SYNC-311`).
        let key = author.public();
        let written = self
            .documents
            .iter()
            .map(|(document_id, doc)| {
                (
                    *document_id,
                    self.log_document(*document_id),
                    doc.own_last_clock(&key),
                )
            })
            .collect();
        let params = crate::sharing::ChannelLeaveParams {
            channel_id,
            author,
            url_scheme: self.url_scheme,
            api_base: self.api_base.clone(),
            own: self.own_keys_with(exchange_key),
            written,
        };
        let http = crate::sharing::GlooHttp {
            auth: self.auth_context(),
        };
        crate::spawn(async move {
            let result = crate::sharing::leave_channel_task(&http, params).await;
            let _ = tx.send(SyncEvent::ChannelLeft { channel_id, result });
        });
    }

    /// Ask the relay for the direct message of this user and `members`
    /// (the Murmure channels spec). The relay creates it, or answers the one
    /// that already holds exactly them. One fresh key opens it, wrapped for
    /// every member under the exchange key the view pinned. The relay's
    /// copy of each key is fetched again first, and a key that changed
    /// fails the request. A relay that swaps a key gets no wrap under it.
    /// The same answer gives each member's signing key, which their invite
    /// in the log names.
    pub(crate) fn handle_create_direct_message(
        &self,
        channel_id: Id<Channel>,
        ids: (Id<Meta>, Id<Segment>),
        members: Vec<DirectMember>,
    ) {
        // The cap counts the creator, whom `members` leaves out. It holds
        // before any request leaves (`SYNC-180`).
        let within_budget = members.len() < ambre_protocol::membership::DIRECT_MESSAGE_MAX_MEMBERS;
        let prepared = within_budget
            .then_some(())
            .ok_or(SyncError::TooManyMembers)
            .and_then(|()| self.event_tx.clone().ok_or(SyncError::NoRelay))
            .and_then(|tx| {
                let exchange_key = self.exchange_key.clone().ok_or(SyncError::SessionLocked)?;
                let author = self.author().ok_or(SyncError::SessionLocked)?;
                Ok((tx, self.own_keys_with(exchange_key), author))
            });
        let (tx, own, author) = match prepared {
            Ok(prepared) => prepared,
            Err(message) => return self.channel_answered(channel_id, Err(message.into())),
        };
        // The keys this session showed for each member, whose fingerprint
        // the user compared before the request (audit `P44`).
        let shown: Vec<_> = members
            .iter()
            .map(|member| self.shown_identities.get(&member.user_id).copied())
            .collect();
        let api_base = self.api_base.clone();
        let url_scheme = self.url_scheme;
        let auth = self.auth_context();
        crate::spawn(async move {
            let base = crate::http::Url::<crate::http::ApiRoot>::of(url_scheme, &api_base);
            let result = async {
                let mut signing_keys = Vec::with_capacity(members.len());
                for (member, shown) in members.iter().zip(&shown) {
                    let url = base.route(format!("/users/{}/pubkeys", member.user_id));
                    let served =
                        http::get_json_auth::<http::PubkeysResponse>(&url, auth.clone()).await?;
                    check_pinned(member, &served, shown.as_ref())?;
                    let (xwing, digest) = match (&served.xwing_pubkey, &served.mldsa_pubkey) {
                        (Some(xwing), Some(mldsa)) => (
                            *xwing,
                            ambre_protocol::member_keys_digest(
                                &member.exchange_pub_key,
                                xwing,
                                mldsa,
                            ),
                        ),
                        _ => return Err(SyncError::NoPostQuantumKeys.into()),
                    };
                    signing_keys.push(InvitedKeys {
                        signing: served.signing_pubkey,
                        keys: digest,
                        xwing,
                    });
                }
                let invited: Vec<_> = members.iter().zip(signing_keys).collect();
                let body = direct_message_request(&author, &own, channel_id, ids, &invited)?;
                let answer = http::post_json_auth::<_, http::DirectMessageResponse>(
                    &base.route("/channels/direct"),
                    &body,
                    auth,
                )
                .await?;
                Ok(answer.channel_id)
            }
            .await;
            let _ = tx.send(SyncEvent::DirectMessageOpened {
                requested: channel_id,
                result,
            });
        });
    }
}

/// The copy of an unsealed catalogue key and its anchor this user wraps for
/// itself, bound to `meta`.
pub(super) fn wrap_join_key(
    meta: Id<Document>,
    (key, anchor): &(DocumentKey, Option<FixedBytes<ambre_protocol::EntryDigest>>),
    own: &crate::sharing::OwnKeys,
    wrapper: FixedBytes<ambre_core::PublicKey>,
) -> Result<ambre_core::Encoded<ambre_core::WrappedDocKey>, SyncError> {
    let recipient = own.recipient().ok_or(SyncError::NoPostQuantumKeys)?;
    let mut wrapper = ambre_crypto::kem_wrap::KemWrapper::new(wrapper);
    crate::sharing::wrap_for(&mut wrapper, &recipient, meta, key, *anchor)
}

/// The `SelfJoin` entry that extends the log the join head names, at the
/// role it grants (`SYNC-106`). `None` for an empty log: it predates the
/// log, and no entry of it could link to a first one. The entry names `key`
/// and commits to the digest of the copy that carries it (`SYNC-371`).
pub(crate) fn self_join_entry(
    author: &crate::sharing::Author,
    head: &http::JoinHeadResponse,
    (key, wrap): (
        FixedBytes<KeyId>,
        Option<FixedBytes<ambre_core::WrapDigest>>,
    ),
) -> Result<Option<ambre_core::Encoded<ambre_core::EncodedLogEntry>>, SyncError> {
    if head.length == ambre_core::Seq::ZERO {
        return Ok(None);
    }
    let meta = head.meta_id.document_id();
    let next = head.next()?;
    let draft = membership_log::Draft {
        document: meta,
        member: author.user_id,
        member_key: author.public(),
        member_keys: author.member_keys,
        wrap,
        act: ambre_protocol::MembershipAct::SelfJoin,
        role: head.role,
        key: Some(key),
    };
    let entry = membership_log::sign(draft, next, author.user_id, &author.signing_key)?;
    Ok(Some(membership_log::encode(&entry)?))
}

/// The request that creates a direct message of the signer and `members`
/// under a fresh key.
///
/// The keys the entries of a direct message name for one member: the
/// signing key their invite binds, and the digest of their keys
/// (`SYNC-369`).
#[derive(Clone, Copy)]
pub(crate) struct InvitedKeys {
    pub signing: FixedBytes<ambre_core::PublicKey>,
    pub keys: FixedBytes<ambre_core::MemberKeysDigest>,
    /// The X-Wing key the member's copy goes to, whose digest `keys` holds
    /// (`SYNC-345`).
    pub xwing: FixedBytes<ambre_core::XWingPublicKey>,
}

/// Meta's log makes every member an editor, and leaves no owner. The signer
/// creates it and seals its own copy (`SYNC-376`). It invites each member as
/// an editor, then lowers its own role to editor. Each member comes with the signing key their invite names. Every
/// wrap carries the log's root, so each member replays it. The segment opens
/// no log of its own: the relay resolves its access to meta's members.
pub(crate) fn direct_message_request(
    author: &crate::sharing::Author,
    own_keys: &crate::sharing::OwnKeys,
    channel_id: Id<Channel>,
    (meta, segment): (Id<Meta>, Id<Segment>),
    members: &[(&DirectMember, InvitedKeys)],
) -> Result<http::CreateDirectMessageRequest, SyncError> {
    let key = DocumentKey::generate();
    let document = meta.document_id();
    let own_key = author.public();
    let others: Vec<Id<User>> = members.iter().map(|(m, _)| m.user_id).collect();
    let own_recipient = own_keys.recipient().ok_or(SyncError::NoPostQuantumKeys)?;
    // One encapsulation per member for the whole request (`SYNC-346`).
    let mut wrapper = ambre_crypto::kem_wrap::KemWrapper::new(own_key);
    // Each entry signs the member's exchange key beside the signing key, so
    // a later rotation wraps for the key the log names (`SYNC-197`).
    // It signs the digest of the member's keys too (`SYNC-369`).
    let own = InvitedKeys {
        signing: own_key,
        keys: author.member_keys,
        xwing: own_recipient.xwing,
    };
    let member_keys: HashMap<Id<User>, InvitedKeys> = members
        .iter()
        .map(|(m, keys)| (m.user_id, *keys))
        .chain([(author.user_id, own)])
        .collect();
    let mut next = membership_log::LogHead::EMPTY;
    let mut root = None;
    let mut entries = Vec::with_capacity(others.len().saturating_add(2));
    let mut copies = HashMap::with_capacity(others.len());
    let mut own_copy = None;
    for (member, act, role) in ambre_protocol::ownerless_log(author.user_id, &others) {
        let named = member_keys
            .get(&member)
            .copied()
            .ok_or(SyncError::MemberUnsigned)?;
        // An invite carries the member's copy, which seals the root, and
        // commits to it (`SYNC-371`). The seal commits to the creator's own
        // copy (`SYNC-376`). The creation comes first, so the root is known
        // by then.
        let wrap = match (act, root) {
            (ambre_protocol::MembershipAct::Seal, Some(root)) => {
                let copy = crate::sharing::wrap_for(
                    &mut wrapper,
                    &own_recipient,
                    document,
                    &key,
                    Some(root),
                )?;
                let digest = ambre_crypto::kem_wrap::wrap_digest(&copy);
                own_copy = Some(copy);
                Some(digest)
            }
            (ambre_protocol::MembershipAct::Invite, Some(root)) => {
                let recipient = crate::sharing::Recipient {
                    signing: named.signing,
                    xwing: named.xwing,
                };
                let copy =
                    crate::sharing::wrap_for(&mut wrapper, &recipient, document, &key, Some(root))?;
                let digest = ambre_crypto::kem_wrap::wrap_digest(&copy);
                copies.insert(member, copy);
                Some(digest)
            }
            _ => None,
        };
        let draft = membership_log::Draft {
            document,
            member,
            member_key: named.signing,
            member_keys: named.keys,
            wrap,
            act,
            role,
            key: (act != ambre_protocol::MembershipAct::ChangeRole).then(|| key.id()),
        };
        let entry = membership_log::sign(draft, next, author.user_id, &author.signing_key)?;
        let digest = membership_log::digest(&entry).ok_or(SyncError::NoDigest)?;
        root.get_or_insert(digest);
        next = next.after(digest);
        entries.push(membership_log::encode(&entry)?);
    }
    let own_copy = own_copy.ok_or(SyncError::NoDigest)?;
    let members = members
        .iter()
        .map(|(m, _)| {
            copies
                .remove(&m.user_id)
                .map(|doc_key_enc| http::DirectMemberJson {
                    user_id: m.user_id,
                    doc_key_enc,
                })
                .ok_or(SyncError::MemberUnsigned)
        })
        .collect::<Result<_, _>>()?;
    Ok(http::CreateDirectMessageRequest {
        channel_id,
        meta_id: meta,
        segment_id: segment,
        members,
        doc_key_enc: own_copy,
        key_id: key.id(),
        entries,
    })
}

/// Refuse a member whose keys, as the relay serves them now, differ from
/// the keys this session showed. Those are the exchange key the view pinned
/// and the signing key the fingerprint covered beside it (`CHROME-140`).
///
/// A member this session showed no keys for is refused too. The signing key
/// the entry binds would then be one no person compared.
pub(crate) fn check_pinned(
    member: &DirectMember,
    served: &http::PubkeysResponse,
    shown: Option<&ambre_crypto::IdentityKeys>,
) -> Result<(), SyncError> {
    let served_keys = ambre_crypto::IdentityKeys {
        exchange: served.exchange_pubkey,
        signing: served.signing_pubkey,
    };
    let pinned = served.exchange_pubkey == member.exchange_pub_key;
    if pinned && shown == Some(&served_keys) {
        Ok(())
    } else {
        Err(SyncError::PinMismatch(member.user_id))
    }
}
