//! A rotation a document owes is paid with a fresh key wrapped for each
//! member (`SYNC-128`). A role change signs its entry on the log. A public
//! channel takes a fresh key after a rotation of its space.

use super::*;

/// Inputs for [`settle_task`].
pub(crate) struct SettleParams {
    pub document_id: Id<Document>,
    pub url_scheme: crate::http::UrlScheme,
    pub api_base: crate::http::Url<crate::http::RelayHost>,
    /// The key the rotation replaces, sealed under the new one (`SYNC-116`).
    pub previous: DocumentKey,
    /// Signs the link the rotation leaves.
    pub signing_key: SigningKey,
    /// Where the log the open accepted stands (audits `P26`, `P27`).
    pub footing: Footing,
    /// The rule the log walks under (`SYNC-106`).
    pub rule: LogRule,
}

/// Inputs for [`role_change_task`].
pub(crate) struct RoleChangeParams {
    pub id: Seq<Request>,
    pub document_id: Id<Document>,
    /// The member whose role changes.
    pub user_id: Id<User>,
    pub role: Role,
    pub url_scheme: crate::http::UrlScheme,
    pub api_base: crate::http::Url<crate::http::RelayHost>,
    /// The owner who signs the change's entry.
    pub author: Author,
    /// Where the log the open accepted stands (audit `P26`).
    pub footing: Footing,
    /// The rule the log walks under (`SYNC-106`).
    pub rule: LogRule,
}

/// Role-change orchestration: read the log, sign the change's entry and
/// PATCH it with the role (`SYNC-132`). Success ->
/// `SyncEvent::MemberRoleUpdatedEvent`; failure -> `LogicEvent::ApiError`.
pub(crate) async fn role_change_task<H: ShareHttp>(
    http: &H,
    p: RoleChangeParams,
    event_tx: &ambre_bus::conduit::UnboundedSender<SyncEvent>,
    logic_tx: &LogicSink,
) {
    let members_url = crate::http::Url::<crate::http::ApiRoot>::of(p.url_scheme, &p.api_base)
        .route(format!("/documents/{}/members", p.document_id));
    let url = crate::http::Url::<crate::http::ApiRoot>::of(p.url_scheme, &p.api_base).route(
        format!("/documents/{}/members/{}", p.document_id, p.user_id),
    );
    let mut tries = ambre_core::Count::<RotationTries>::ZERO;
    let footing = loop {
        // Bounded by `ROTATION_TRIES`: the loop gives up at that count.
        tries = tries.incremented();
        let resp = match http
            .get_json::<http::DocumentMembersResponse>(&members_url)
            .await
        {
            Ok(resp) => resp,
            Err(e) => {
                crate::log::warning!("Sync: get members failed: {e}");
                return api_error(logic_tx, ApiRequest::UpdateDocumentMemberRole, e.failure());
            }
        };
        // The log stands on the footing of the open (audit `P26`).
        let log = match p.footing.walk(&resp.log, &p.rule) {
            Ok(log) => log,
            Err(e) => return failed(logic_tx, ApiRequest::UpdateDocumentMemberRole, e),
        };
        let Some(target) = resp.members.iter().find(|m| m.user_id == p.user_id) else {
            return api_error(
                logic_tx,
                ApiRequest::UpdateDocumentMemberRole,
                ApiFailure::Local(LocalFailure::MemberGone),
            );
        };
        let keys = target
            .signing_pub_key
            .key()
            .copied()
            .ok_or(SyncError::Malformed(Part::SigningKey))
            .and_then(|member_key| {
                target
                    .exchange_pub_key
                    .key()
                    .copied()
                    .ok_or(SyncError::Malformed(Part::ExchangeKey))
                    .map(|exchange| (member_key, exchange))
            })
            .and_then(|(member_key, exchange)| {
                http::served_member_keys(
                    &target.exchange_pub_key,
                    &target.xwing_pub_key,
                    &target.mldsa_pub_key,
                )
                .ok_or(SyncError::NoPostQuantumKeys)
                .map(|digest| (member_key, exchange, digest))
            });
        let entry = keys.and_then(|(member_key, member_exchange_key, member_keys)| {
            let draft = Draft {
                document: p.document_id,
                member: p.user_id,
                member_key,
                member_exchange_key,
                member_keys,
                wrap: None,
                act: MembershipAct::ChangeRole,
                role: p.role,
                key: None,
            };
            entry_after(&log, draft, &p.author)
        });
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) => return failed(logic_tx, ApiRequest::UpdateDocumentMemberRole, e),
        };
        let footing = log.after(entry.as_ref());
        let body = http::RoleChangeRequest {
            role: p.role,
            entry,
        };
        match http.patch(&url, &body).await {
            Ok(()) => break footing,
            Err(e) if e.is(RefusalCode::LogMoved) && tries < ROTATION_TRIES => {}
            Err(e) => return failed(logic_tx, ApiRequest::UpdateDocumentMemberRole, e),
        }
    };
    let _ = event_tx.send(SyncEvent::MemberRoleUpdatedEvent {
        id: p.id,
        document_id: p.document_id,
        user_id: p.user_id,
        role: p.role,
    });
    advanced(event_tx, p.document_id, footing);
}

/// The link from `next` back to `previous`, and the text a request carries.
/// `head` is the head of the log the rotator just read (`SYNC-204`).
pub(super) fn link_to(
    document_id: Id<Document>,
    (previous, next): (&DocumentKey, &DocumentKey),
    head: LogHead,
    keys: &[http::RotateKeyEntry],
    signing_key: &SigningKey,
) -> Result<
    (
        ambre_protocol::KeyLink,
        ambre_core::Encoded<ambre_core::EncodedKeyLink>,
    ),
    SyncError,
> {
    // The link commits to each copy of `next` the rotation posts (`SYNC-371`).
    let wraps = keys
        .iter()
        .map(|entry| ambre_protocol::WrapCommit {
            member: entry.user_id,
            wrap: ambre_crypto::kem_wrap::wrap_digest(&entry.doc_key_enc),
        })
        .collect();
    let link = crate::pipeline::seal_link_committing(
        document_id,
        (previous, next),
        head,
        wraps,
        signing_key,
    )?;
    let text = http::encode_link(&link)?;
    Ok((link, text))
}

/// Pays a rotation the document owes (`SYNC-128`). It fetches the members and,
/// while the debt stands, posts a fresh key wrapped for each of them. A debt
/// someone else already paid ends in `SyncEvent::DebtGone`, and the caller
/// fetches the key they chose. A failure ends in `SyncEvent::DebtUnsettled`,
/// and the next frame tries again.
pub(crate) async fn settle_task<H: ShareHttp>(
    http: &H,
    p: SettleParams,
    event_tx: &ambre_bus::conduit::UnboundedSender<SyncEvent>,
) {
    let document_id = p.document_id;
    let unsettled = |message: String| {
        let _ = event_tx.send(SyncEvent::DebtUnsettled {
            document_id,
            message,
        });
    };
    let members_url = crate::http::Url::<crate::http::ApiRoot>::of(p.url_scheme, &p.api_base)
        .route(format!("/documents/{}/members", document_id));
    let rotate_url = crate::http::Url::<crate::http::ApiRoot>::of(p.url_scheme, &p.api_base)
        .route(format!("/documents/{}/rotate-key", document_id));
    let mut tries = ambre_core::Count::<RotationTries>::ZERO;
    loop {
        // Bounded by `ROTATION_TRIES`: the loop gives up at that count.
        tries = tries.incremented();
        // Each try draws its own key (`SYNC-352`).
        let new_doc_key = DocumentKey::generate();
        let resp = match http
            .get_json::<http::DocumentMembersResponse>(&members_url)
            .await
        {
            Ok(resp) => resp,
            Err(e) => return unsettled(format!("Get members failed: {e}")),
        };
        if resp.rotation_owed == ambre_core::RotationDebt::Settled {
            let _ = event_tx.send(SyncEvent::DebtGone { document_id });
            return;
        }
        // The log stands on the footing of the open, never on the anchor
        // of this answer. It passes through the head this client walked
        // (audits `P26`, `P27`).
        let log = match p.footing.walk(&resp.log, &p.rule) {
            Ok(log) => log,
            Err(e) => return unsettled(e.to_string()),
        };
        let (keys, unwrapped) = rotate_entries_for(
            &mut ambre_crypto::kem_wrap::KemWrapper::new(FixedBytes::from_array(
                p.signing_key.verifying_key().to_bytes(),
            )),
            log.footing().document(),
            &new_doc_key,
            &log,
            &resp.members,
        );
        // The link signs the head this try read (`SYNC-204`), and the copies
        // it posts (`SYNC-371`).
        let (link, text) = match link_to(
            document_id,
            (&p.previous, &new_doc_key),
            log.log().next(),
            &keys,
            &p.signing_key,
        ) {
            Ok(link) => link,
            Err(e) => return unsettled(e.to_string()),
        };
        if !unwrapped.is_empty() {
            crate::log::warning!(
                "Sync: the owed rotation skips {} member(s) with an unreadable key",
                unwrapped.len()
            );
        }
        let body = http::RotateKeyRequest {
            keys,
            members: resp.members.into_iter().map(|m| m.user_id).collect(),
            link: text,
        };
        match http
            .post_json::<_, http::RotateKeyResponse>(&rotate_url, &body)
            .await
        {
            // The one word of the set; another refuses the answer (`SRV-180`).
            Ok(http::RotateKeyResponse {
                status: ambre_core::RotationStatus::Rotated,
            }) => {
                let _ = event_tx.send(SyncEvent::DebtSettled {
                    document_id,
                    new_doc_key,
                    link,
                    departed: log.log().departed_at(),
                });
                advanced(event_tx, document_id, log.footing());
                return;
            }
            // A member joined since the read (`SYNC-143`): read them again.
            Err(e) if e.is(RefusalCode::MembersChanged) && tries < ROTATION_TRIES => {}
            Err(e) => return unsettled(format!("Rotate key failed: {e}")),
        }
    }
}

/// Inputs for [`rotate_channel_task`].
pub(crate) struct RotateChannelParams {
    pub space_id: Id<Space>,
    pub channel_id: Id<Channel>,
    pub url_scheme: crate::http::UrlScheme,
    pub api_base: crate::http::Url<crate::http::RelayHost>,
    /// Signs the link the rotation leaves.
    pub signing_key: SigningKey,
    /// The channel key the catalogue holds, which the rotation replaces.
    pub previous: DocumentKey,
    /// The anchor of meta's log, sealed beside the catalogue's key.
    pub anchor: FixedBytes<EntryDigest>,
    /// The current space key, which seals the new catalogue entry.
    pub space_key: DocumentKey,
    /// The wrapper every channel of the space rotation shares (`SYNC-264`).
    pub wrapper: Rc<RefCell<ambre_crypto::kem_wrap::KemWrapper>>,
    /// The word of the space, as the latest walk of its log said it. The
    /// walk of meta admits each self-join under it (audit `N30`).
    pub word: membership_log::SpaceWord,
    /// Where the log of meta stands for this client, when it walked that log
    /// earlier in the session. The walk then passes through its head, so a
    /// log the relay cut before a removal gets no copy (audit `P27`).
    pub footing: Option<Footing>,
}

/// Rotates the key of a public channel after a rotation of its space (the
/// Murmure spaces spec). A space admin re-keys meta, member of it or not
/// (`SRV-146`), for the members the relay still lists. The new key goes back
/// sealed under the current space key, for the catalogue. The answer is a
/// `SyncEvent::ChannelRotated`.
pub(crate) async fn rotate_channel_task<H: ShareHttp>(
    http: &H,
    p: RotateChannelParams,
    event_tx: &ambre_bus::conduit::UnboundedSender<SyncEvent>,
) {
    let result = rotate_channel(http, &p).await;
    let _ = event_tx.send(SyncEvent::ChannelRotated {
        space_id: p.space_id,
        channel_id: p.channel_id,
        result,
    });
}

/// The body of [`rotate_channel_task`]: the new catalogue entry.
async fn rotate_channel<H: ShareHttp>(
    http: &H,
    p: &RotateChannelParams,
) -> Result<(ambre_bus::SealedChannelKey, Footing), http::HttpError> {
    let base = crate::http::Url::<crate::http::ApiRoot>::of(p.url_scheme, &p.api_base);
    let head = http
        .get_json::<http::JoinHeadResponse>(&base.route(format!("/channels/{}/join", p.channel_id)))
        .await
        .inspect_err(|e| crate::log::warning!("Sync: get the join head failed: {e}"))?;
    let meta = head.meta_id.document_id();
    let members_url = base.route(format!("/documents/{meta}/members"));
    let rotate_url = base.route(format!("/documents/{meta}/rotate-key"));
    let mut tries = ambre_core::Count::<RotationTries>::ZERO;
    let (new_key, footing) = loop {
        // Bounded by `ROTATION_TRIES`: the loop gives up at that count.
        tries = tries.incremented();
        // Each try draws its own key (`SYNC-352`).
        let new_key = DocumentKey::generate();
        let resp = http
            .get_json::<http::DocumentMembersResponse>(&members_url)
            .await
            .inspect_err(|e| crate::log::warning!("Sync: get members failed: {e}"))?;
        // A space admin may hold no row of meta. The walk starts at the
        // anchor the catalogue sealed, under the rule of a public channel
        // and the word of its space. With no word, the walk stops at the
        // first self-join, and no member past it gets a copy (audit `N30`).
        // A meta this client walked in the session stands on the head it
        // walked or signed. A log cut before a removal is then refused
        // (audit `P27`). A first walk has no earlier head to hold, as a first open.
        let footing = match p.footing {
            Some(held) if held.document() == meta => held,
            Some(_) => return Err(SyncError::LogDiverged.into()),
            None => Footing::sealed_in_catalogue(meta, p.anchor),
        };
        let log = footing.walk(
            &resp.log,
            &LogRule {
                self_join: membership_log::public_channel_self_join,
                space: Some(p.word.clone()),
            },
        )?;
        // Every channel of one leave wraps through one wrapper, so each
        // member costs one exchange for the whole leave (`SYNC-264`). The
        // borrow ends before the next await, so a refusal never happens.
        let entries = |wrapper: &mut ambre_crypto::kem_wrap::KemWrapper| {
            rotate_entries_for(
                wrapper,
                log.footing().document(),
                &new_key,
                &log,
                &resp.members,
            )
        };
        let (keys, unwrapped) = match p.wrapper.try_borrow_mut() {
            Ok(mut held) => entries(&mut held),
            Err(_) => entries(&mut ambre_crypto::kem_wrap::KemWrapper::new(
                FixedBytes::from_array(p.signing_key.verifying_key().to_bytes()),
            )),
        };
        if !unwrapped.is_empty() {
            crate::log::warning!(
                "Sync: the channel rotation skips {} member(s) with an unreadable key",
                unwrapped.len()
            );
        }
        // The link signs the head of meta's log this try read (`SYNC-204`),
        // and the copies it posts (`SYNC-371`).
        let (_, text) = link_to(
            meta,
            (&p.previous, &new_key),
            log.log().next(),
            &keys,
            &p.signing_key,
        )?;
        let body = http::RotateKeyRequest {
            keys,
            members: resp.members.into_iter().map(|m| m.user_id).collect(),
            link: text,
        };
        match http
            .post_json::<_, http::RotateKeyResponse>(&rotate_url, &body)
            .await
        {
            // A re-key appends no entry, so the head it walked stays.
            Ok(http::RotateKeyResponse {
                status: ambre_core::RotationStatus::Rotated,
            }) => break (new_key, log.footing()),
            // A member joined since the read (`SYNC-143`): read them again.
            Err(e) if e.is(RefusalCode::MembersChanged) && tries < ROTATION_TRIES => {}
            Err(e) => {
                crate::log::warning!("Sync: rotate key failed: {e}");
                return Err(e);
            }
        }
    };
    crate::channels::seal_channel_key(p.channel_id, &new_key, &p.space_key, p.anchor)
        .map(|sealed| (sealed, footing))
        .map_err(http::HttpError::from)
}
