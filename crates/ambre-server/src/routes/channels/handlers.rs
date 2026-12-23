// ambre-server/src/routes/channels/handlers.rs
use super::*;

// The channel routes (`ambre-spec-server.md section 4`). They list the
// documents a channel groups and register a public channel in its space. A
// member of that space joins a public channel alone.

/// One document of a channel, as the listing answers it.
#[derive(serde::Serialize)]
pub struct ChannelDocumentJson {
    #[serde(with = "ambre_core::serde_id::text")]
    pub document_id: Id<Document>,
    #[serde(with = "ambre_core::serde_enums::channel_document_kind")]
    pub kind: ambre_core::ChannelDocumentKind,
}

/// `GET /api/channels/{id}/documents`: the documents the channel groups, with
/// their kind, to a member of the channel alone (`SRV-103`).
///
/// An unknown channel and a channel the caller is no member of answer the
/// same 403. So the route tells a stranger nothing of which channels exist.
pub async fn list_channel_documents(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: OpaquePathId<Id<id::Channel>>,
) -> Result<impl IntoResponse, AppError> {
    let channel_id = ids.into_inner();
    let documents = db::list_channel_documents(&state.db, &channel_id).await?;
    let meta = documents
        .iter()
        .find(|d| d.kind == ambre_core::ChannelDocumentKind::Meta)
        .ok_or(AppError::Forbidden)?;
    db::get_document_member(&state.db, &meta.document_id, &auth.user_id)
        .await?
        .ok_or(AppError::Forbidden)?;
    let json: Vec<_> = documents
        .into_iter()
        .map(|d| ChannelDocumentJson {
            document_id: d.document_id,
            kind: d.kind,
        })
        .collect();
    Ok(super::super::DocumentRows::json(json))
}

/// The public channels of a space, as the listing answers them.
#[derive(serde::Serialize)]
pub struct SpaceChannelsJson {
    #[serde(with = "ambre_core::serde_id::text::vec")]
    pub channels: Vec<Id<id::Channel>>,
    /// The signed removal of each public channel deleted from the
    /// catalogue (`SRV-431`).
    pub removals: Vec<CatalogueRemovalJson>,
}

/// One signed removal of a catalogue entry, as the listing answers it.
#[derive(Debug, serde::Serialize)]
pub struct CatalogueRemovalJson {
    #[serde(with = "ambre_core::serde_id::text")]
    pub channel: Id<id::Channel>,
    pub signer: ambre_core::FixedBytes<ambre_core::PublicKey>,
    pub signature: ambre_core::FixedBytes<ambre_core::Signature>,
}

/// Tells every connection of `user` that `meta` was shared with them. A
/// channel has no wire message of its own (`SRV-102`), so this is how a
/// member learns of one (`SRV-192`). Best-effort: the listing is the truth.
pub(crate) async fn share_notice(state: &AppState, user: &Id<User>, meta: Id<Document>) {
    let msg = crate::payload::StoredPayload::server_msg(
        &ambre_protocol::ws::WsServerMsg::DocumentShared {
            document_id: meta,
            doc_type: ambre_core::DocType::Murmure,
        },
    );
    let _ = crate::redis_ops::user_broadcast(&state.redis, user, &msg).await;
}

/// One channel of the caller, as their listing answers it. `space_id` is
/// `null` for a direct message.
#[derive(serde::Serialize)]
pub struct MemberChannelJson {
    #[serde(with = "ambre_core::serde_id::text")]
    pub channel_id: Id<id::Channel>,
    #[serde(with = "ambre_core::serde_id::text::option")]
    pub space_id: Option<Id<Space>>,
    #[serde(rename = "public", with = "ambre_core::serde_enums::visibility_flag")]
    pub visibility: ambre_core::Visibility,
    /// The channel's `meta`, which the sealed name binds.
    #[serde(with = "ambre_core::serde_id::text")]
    pub meta_id: Id<Meta>,
    /// The name sealed beside the channel's `meta`, base64, as the document
    /// list carries one (`SRV-219`). The relay never reads it.
    pub name_enc: Option<ambre_core::Encoded<ambre_core::SealedName>>,
    /// The caller's copy of the channel key, base64, and the hex exchange key
    /// of whoever wrapped it, `null` for a self-wrapped row.
    pub doc_key_enc: ambre_core::Encoded<ambre_core::WrappedDocKey>,
    pub wrapper_exchange_pub_key: Option<ambre_core::FixedBytes<ambre_core::ExchangePublicKey>>,
    /// The signing key of whoever wrapped `doc_key_enc` (`SRV-420`), `null`
    /// as the exchange key beside it is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wrapper_signing_pub_key: Option<ambre_core::FixedBytes<ambre_core::PublicKey>>,
    /// For a direct message, the display names of its other members, which
    /// the client composes a name from (`SRV-220`). Empty otherwise.
    pub peers: Vec<ambre_core::Validated<ambre_core::DisplayName>>,
    /// The last number the relay gave in the channel's `meta`, zero for a
    /// `meta` that holds nothing (`SRV-223`).
    pub meta_last: ambre_core::Seq<ambre_core::Relay>,
    /// The live call of the channel, `null` for none (`CALL-162`). The relay reads it from the
    /// key of the channel, so a page learns of a call that started before it watched.
    #[serde(with = "ambre_core::serde_id::text::option")]
    pub call: Option<Id<id::Call>>,
    /// The members of the channel, from which a client reads the level of a
    /// channel its user never set (`SRV-452`, `PUSH-001`). The relay answers
    /// what it routes by already, and learns nothing.
    pub member_count: ambre_core::Count<ambre_core::Members>,
}

/// The channels of the caller.
#[derive(serde::Serialize)]
pub struct MemberChannelsJson {
    pub channels: Vec<MemberChannelJson>,
    /// Every space of the caller, a space with no channel of theirs included.
    #[serde(with = "ambre_core::serde_id::text::vec")]
    pub spaces: Vec<Id<Space>>,
}

/// `GET /api/channels`: every channel the caller is a member of, by its
/// `meta` row, with its space and whether it is public (`SRV-191`). Beside
/// them, every space whose document holds a row of the caller (`SRV-216`). Each channel names
/// its live call (`CALL-162`): the listing asks nothing more, so the relay learns nothing more
/// (`ZK-056`).
pub async fn list_member_channels(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
) -> Result<axum::Json<MemberChannelsJson>, AppError> {
    let spaces = db::list_member_spaces(&state.db, &auth.user_id).await?;
    let rows = db::list_member_channels(&state.db, &auth.user_id).await?;
    let metas: Vec<Id<Document>> = rows.iter().map(|row| row.meta_id.document_id()).collect();
    let counters = crate::redis_ops::document_seqs(&state.redis, &metas).await?;
    let ids: Vec<Id<id::Channel>> = rows.iter().map(|row| row.id).collect();
    let calls = crate::redis_ops::channel_calls(&state.redis, &ids).await?;
    let channels = rows
        .into_iter()
        .zip(counters)
        .zip(calls)
        .map(|((row, counter), call)| {
            // The live counter runs ahead of the register until a flush.
            let last = row.meta_durable_last.max(counter.unwrap_or_default());
            MemberChannelJson {
                channel_id: row.id,
                space_id: row.space_id,
                visibility: row.visibility,
                meta_id: row.meta_id,
                name_enc: row.name_enc,
                doc_key_enc: row.doc_key_enc,
                wrapper_exchange_pub_key: row.wrapper_exchange_pubkey,
                wrapper_signing_pub_key: row.wrapper_signing_pubkey,
                peers: row.peers,
                meta_last: last,
                call,
                member_count: row.members,
            }
        })
        .collect();
    Ok(axum::Json(MemberChannelsJson { channels, spaces }))
}

/// `GET /api/spaces/{id}/channels`: the channels the relay holds as public
/// in the space, to a member of the space document alone (`SRV-189`). The
/// answer carries the signed removal of each one the catalogue lost
/// (`SRV-432`).
///
/// An unknown space and a space the caller is no member of answer the same
/// 403. A private channel is never listed: the catalogue lists none.
pub async fn list_space_channels(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: OpaquePathId<Id<Space>>,
) -> Result<axum::Json<SpaceChannelsJson>, AppError> {
    let space_id = ids.into_inner();
    db::get_document_member(&state.db, &space_id.document_id(), &auth.user_id)
        .await?
        .ok_or(AppError::Forbidden)?;
    let channels = db::list_space_public_channels(&state.db, &space_id).await?;
    let removals = db::list_catalogue_removals(&state.db, &space_id)
        .await?
        .into_iter()
        .map(|row| CatalogueRemovalJson {
            channel: row.channel,
            signer: row.signer,
            signature: row.signature,
        })
        .collect();
    Ok(axum::Json(SpaceChannelsJson { channels, removals }))
}

/// The body of a channel registration. Every id is one the client generated,
/// and both documents already exist on the relay.
#[derive(serde::Deserialize)]
pub struct CreateChannelRequest {
    /// A public channel, which its catalogue lists, or a private one.
    #[serde(rename = "public", with = "ambre_core::serde_enums::visibility_flag")]
    pub visibility: ambre_core::Visibility,
    #[serde(with = "ambre_core::serde_id::text")]
    pub channel_id: Id<id::Channel>,
    #[serde(with = "ambre_core::serde_id::text")]
    pub space_id: Id<Space>,
    #[serde(with = "ambre_core::serde_id::text")]
    pub meta_id: Id<Meta>,
    #[serde(with = "ambre_core::serde_id::text")]
    pub segment_id: Id<Segment>,
}

/// One member of a new direct message, other than its creator, with the
/// channel key wrapped for them alone.
#[derive(serde::Deserialize)]
pub struct DirectMemberJson {
    #[serde(with = "ambre_core::serde_id::text")]
    pub user_id: Id<User>,
    pub doc_key_enc: ambre_core::Encoded<ambre_core::WrappedDocKey>,
}

/// The body of a direct message request. Every id is one the client
/// generated, and none exists on the relay yet.
#[derive(serde::Deserialize)]
pub struct CreateDirectMessageRequest {
    #[serde(with = "ambre_core::serde_id::text")]
    pub channel_id: Id<id::Channel>,
    #[serde(with = "ambre_core::serde_id::text")]
    pub meta_id: Id<Meta>,
    #[serde(with = "ambre_core::serde_id::text")]
    pub segment_id: Id<Segment>,
    /// Every member but the caller.
    pub members: Vec<DirectMemberJson>,
    /// The channel key wrapped for the caller.
    pub doc_key_enc: ambre_core::Encoded<ambre_core::WrappedDocKey>,
    /// The identifier of the channel key, in hex, which the creation and every
    /// invite of the log name.
    #[serde(with = "ambre_core::serde_id::text")]
    pub key_id: ambre_core::FixedBytes<ambre_core::KeyId>,
    /// The log of `meta`, signed by the caller. In order, it holds its
    /// `Create`, one editor `Invite` per member in the order of `members`,
    /// then the caller's own `ChangeRole` to editor.
    pub entries: Vec<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
}

/// The direct message a request reached: the one it created, or the one
/// that already held its members.
#[derive(serde::Serialize)]
pub struct DirectMessageJson {
    #[serde(with = "ambre_core::serde_id::text")]
    pub channel_id: Id<id::Channel>,
    pub created: ambre_core::Creation,
}

/// The body of a self-join: the channel key wrapped for the caller. It also
/// carries the self-join as an entry of the log of `meta`, signed by the caller.
/// A `meta` whose log holds entries takes no self-join without one.
#[derive(serde::Deserialize)]
pub struct JoinChannelRequest {
    pub doc_key_enc: ambre_core::Encoded<ambre_core::WrappedDocKey>,
    #[serde(default)]
    pub entry: Option<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
}

/// The end of the log of `meta`, which a joining member extends: the
/// position its entry takes and the entry it names as previous.
#[derive(serde::Serialize)]
pub struct JoinHeadJson {
    /// The document whose log the self-join extends.
    #[serde(with = "ambre_core::serde_id::text")]
    pub meta_id: Id<Meta>,
    /// The role the self-join grants, which its entry must name.
    pub role: Role,
    /// The number of entries, the position the self-join takes.
    pub length: ambre_core::Seq<ambre_protocol::LogPlaces>,
    /// The last entry, base64 url-safe, absent on an empty log.
    pub last: Option<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
}

/// The body of a segment close: the active segment the caller saw, and the
/// successor it created, which no channel groups yet.
#[derive(serde::Deserialize)]
pub struct CloseSegmentRequest {
    #[serde(with = "ambre_core::serde_id::text")]
    pub closing: Id<Segment>,
    #[serde(with = "ambre_core::serde_id::text")]
    pub successor: Id<Segment>,
}

/// The active segment after a close, and whether it is the caller's
/// successor. `false` means an earlier close registered another one.
#[derive(serde::Serialize)]
pub struct ClosedSegmentJson {
    #[serde(with = "ambre_core::serde_id::text")]
    pub active: Id<Segment>,
    pub created: ambre_core::Creation,
}

/// A Murmure document outside every channel but `channel`, or a 403.
pub(super) async fn free_murmure_document(
    state: &AppState,
    document_id: &Id<Document>,
    channel: Option<Id<id::Channel>>,
) -> Result<db::DocumentRow, AppError> {
    let document = db::get_document(&state.db, document_id)
        .await?
        .filter(|d| d.doc_type == ambre_core::DocType::Murmure)
        .ok_or(AppError::Forbidden)?;
    let held = db::channel_of_document(&state.db, document_id).await?;
    if held.is_some() && held != channel {
        return Err(AppError::Forbidden);
    }
    Ok(document)
}

/// `POST /api/channels`: register a channel of a space, with its `meta` and
/// its first segment.
///
/// The caller owns both documents, and is a member of the space. A public
/// channel also needs an owner or an editor of the space document: a viewer
/// changes no catalogue, so it registers no public channel. A private channel
/// is listed nowhere, so any member of the space registers one. The members of `meta` become the members of the channel
/// (`SRV-103`), and the space document gains no row.
pub async fn create_channel(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    body: Json<CreateChannelRequest>,
) -> Result<impl IntoResponse, AppError> {
    let req = body.into_inner();
    let new = db::NewChannel {
        channel_id: req.channel_id,
        space_id: req.space_id,
        visibility: req.visibility,
        meta_id: req.meta_id,
        segment_id: req.segment_id,
    };
    let (space, meta, segment) = (
        new.space_id.document_id(),
        new.meta_id.document_id(),
        new.segment_id.document_id(),
    );
    if space == meta || space == segment || meta == segment {
        return Err(AppError::Forbidden);
    }
    free_murmure_document(&state, &space, None).await?;
    let space_role = db::member_role(&state.db, &space, &auth.user_id)
        .await?
        .ok_or(AppError::Forbidden)?;
    if new.visibility == ambre_core::Visibility::Public && !space_role.can_write_document() {
        return Err(AppError::Forbidden);
    }
    for document_id in [meta, segment] {
        let document = free_murmure_document(&state, &document_id, Some(new.channel_id)).await?;
        let role = db::member_role(&state.db, &document_id, &auth.user_id).await?;
        if document.owner_id != auth.user_id || role != Some(Role::Owner) {
            return Err(AppError::Forbidden);
        }
    }
    db::register_channel(&state.db, &new).await?;
    tracing::debug!(channel_id = %new.channel_id, space_id = %new.space_id, public = new.visibility == ambre_core::Visibility::Public, "channel registered");
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/channels/{id}/segments`: close the active segment of a channel
/// into the caller's successor (`SRV-194`).
///
/// The caller writes to the channel: a viewer posts nothing, so it fills no
/// segment. The successor is a Murmure document the caller owns, as at a
/// registration. A close that lost its race answers the winner's successor
/// (`SRV-195`), and the caller deletes its own.
pub async fn close_segment(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: OpaquePathId<Id<id::Channel>>,
    body: Json<CloseSegmentRequest>,
) -> Result<axum::Json<ClosedSegmentJson>, AppError> {
    let channel_id = ids.into_inner();
    let req = body.into_inner();
    let meta = db::get_channel(&state.db, &channel_id)
        .await?
        .and_then(|channel| channel.meta_id)
        .ok_or(AppError::Forbidden)?;
    let role = db::member_role(&state.db, &meta.document_id(), &auth.user_id).await?;
    if !role.is_some_and(Role::can_write_document) || req.closing == req.successor {
        return Err(AppError::Forbidden);
    }
    let successor = req.successor.document_id();
    let document = free_murmure_document(&state, &successor, Some(channel_id)).await?;
    let own_role = db::member_role(&state.db, &successor, &auth.user_id).await?;
    if document.owner_id != auth.user_id || own_role != Some(Role::Owner) {
        return Err(AppError::Forbidden);
    }
    let active = db::close_segment(&state.db, &channel_id, req.closing, req.successor).await?;
    lock_retired_segments(&state, &req.closing.document_id()).await;
    let created = ambre_core::Creation::from_bool(active == req.successor);
    tracing::debug!(channel_id = %channel_id, closing = %req.closing, active = %active, created = created.as_bool(), "segment closed");
    Ok(axum::Json(ClosedSegmentJson { active, created }))
}

/// Lock every closing segment of the channel of `document_id` whose key a
/// rotation retired (`SRV-147`), in the store first, then in the register.
///
/// It runs once the rotation or the close committed, so a failure is only
/// logged. The next close or lease request of the channel locks it again.
pub(crate) async fn lock_retired_segments(state: &AppState, document_id: &Id<Document>) {
    let locked = async {
        for segment in db::retired_unlocked_segments(&state.db, document_id).await? {
            let counted = crate::redis_ops::lock_segment_now(&state.redis, &segment).await?;
            let horizon = db::record_lock(&state.db, &segment, counted).await?;
            tracing::debug!(segment = %segment, horizon = horizon.get(), "segment locked by a rotation");
        }
        Ok::<(), AppError>(())
    };
    if let Err(error) = locked.await {
        tracing::error!("a rotation lock failed: {error}");
    }
}

/// `POST /api/channels/direct`: open the direct message of the caller and
/// `members`, created when none holds exactly them (`SRV-175`, `SRV-176`).
///
/// The new channel belongs to no space, and every member is an editor of its
/// `meta`, the caller included, so nobody owns it. The log records why: the
/// caller creates `meta`, invites each member as an editor, then sets its own
/// role to editor. Every entry is checked before anything is written. A
/// direct message already holding exactly these members answers its id, and
/// the request writes nothing: no member is added to it.
///
/// A member who shares no space with the caller is asked first (`SRV-435`,
/// `SRV-437`). A caller asked into the direct message it finds accepts it.
pub async fn create_direct_message(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    body: Json<CreateDirectMessageRequest>,
) -> Result<axum::Json<DirectMessageJson>, AppError> {
    let req = body.into_inner();
    let invalid = |detail: &str| AppError::BadRequest(detail.into());
    // Each member costs one lookup and one signature check, so the budget
    // holds before the first of them (`SRV-240`). It counts the caller, whom
    // `members` leaves out.
    if req.members.len() >= ambre_protocol::membership::DIRECT_MESSAGE_MAX_MEMBERS {
        return Err(invalid("a direct message past its member budget"));
    }
    if req.meta_id.document_id() == req.segment_id.document_id() {
        return Err(invalid("meta and segment are one document"));
    }
    let mut seen = std::collections::HashSet::from([auth.user_id]);
    if req.members.is_empty() || !req.members.iter().all(|m| seen.insert(m.user_id)) {
        return Err(invalid(
            "a direct message needs distinct members besides the caller",
        ));
    }
    if Some(req.entries.len()) != req.members.len().checked_add(3) {
        return Err(invalid(
            "one entry per member, plus the creation, its seal and the role",
        ));
    }
    for member in &req.members {
        db::get_user(&state.db, &member.user_id)
            .await?
            .ok_or(AppError::NotFound {
                resource: Resource::User,
            })?;
    }
    let mut keys = vec![(auth.user_id, req.doc_key_enc.clone())];
    for member in &req.members {
        keys.push((member.user_id, member.doc_key_enc.clone()));
    }
    let key_id = req.key_id;
    let meta = req.meta_id.document_id();
    let others: Vec<_> = req.members.iter().map(|m| m.user_id).collect();
    let mut entries = Vec::with_capacity(req.entries.len());
    for (text, (member, act, role)) in req
        .entries
        .iter()
        .zip(ambre_protocol::ownerless_log(auth.user_id, &others))
    {
        // The creation, its seal and each invite name the key they hand
        // over, and the role change names none.
        let key = (act != MembershipAct::ChangeRole).then_some(key_id);
        let expected = Expected {
            act,
            member,
            role: Some(role),
            key: Some(key),
        };
        let entry = checked_entry(&state, &auth, meta, Some(text), expected)
            .await?
            .ok_or_else(|| invalid("an entry is missing"))?;
        entries.push(entry);
    }
    let found = db::find_or_create_direct_message(
        &state.db,
        &db::NewDirectMessage {
            channel_id: req.channel_id,
            meta_id: req.meta_id,
            segment_id: req.segment_id,
            creator: auth.user_id,
            members: &keys,
            entries: &entries,
        },
    )
    .await?;
    let (channel_id, created) = match found {
        db::DirectMessage::Created { pending } => {
            // Each member's clients learn of the new channel as the share of
            // its `meta`, the creator's other clients included (`SRV-192`).
            // A member asked hears nothing of it: their listing of requests
            // holds it (`SRV-436`).
            for (member, _) in keys.iter().filter(|(m, _)| !pending.contains(m)) {
                share_notice(&state, member, meta).await;
            }
            (req.channel_id, ambre_core::Creation::Created)
        }
        db::DirectMessage::Existing(channel_id) => {
            // A member asked who opens the same set answers the request with
            // a yes (`SRV-444`).
            if let Some(held) =
                db::accept_direct_request(&state.db, &channel_id, &auth.user_id).await?
            {
                share_notice(&state, &auth.user_id, held.document_id()).await;
            }
            (channel_id, ambre_core::Creation::Existing)
        }
    };
    tracing::debug!(channel_id = %channel_id, by = %auth.user_id, members = keys.len(), created = created.as_bool(), "direct message");
    Ok(axum::Json(DirectMessageJson {
        channel_id,
        created,
    }))
}

/// The body of a channel delete: the caller's signature over
/// [`ambre_protocol::catalogue_removal::removal_transcript`]. A public
/// channel of a space needs it, and any other goes without (`SRV-431`).
#[derive(serde::Deserialize, serde::Serialize)]
pub struct DeleteChannelRequest {
    pub removal: ambre_core::FixedBytes<ambre_core::Signature>,
}

/// `DELETE /api/channels/{id}`: delete a channel with every document it
/// groups, to an owner of its `meta` alone (`SRV-142`, `SRV-015`). An owner
/// of its space stands in for one on a private channel that holds no owner
/// (`SRV-174`, `SRV-429`).
///
/// A public channel of a space leaves its catalogue with it. An owner or an
/// admin of the space deletes it, and signs that removal under the key its
/// account holds. The relay checks the signature and keeps it beside the
/// space, so each client removes the entry under a proof it verifies
/// (`SRV-431`).
///
/// Every refusal is the same 403, so a stranger learns nothing of which
/// channels exist. Each document is marked in the same transaction, then
/// emptied as a deleted document is. One that fails is left to the pass
/// (`SRV-017`, `SRV-165`).
pub async fn delete_channel(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: OpaquePathId<Id<id::Channel>>,
    body: axum::body::Bytes,
) -> Result<impl IntoResponse, AppError> {
    let channel_id = ids.into_inner();
    // An empty body names no removal: a channel outside a catalogue needs
    // none.
    let body: Option<DeleteChannelRequest> = if body.is_empty() {
        None
    } else {
        Some(
            serde_json::from_slice(&body)
                .map_err(|_| AppError::BadRequest("a removal is a signature".into()))?,
        )
    };
    let channel = db::get_channel(&state.db, &channel_id)
        .await?
        .ok_or(AppError::Forbidden)?;
    let meta_id = channel.meta_id.ok_or(AppError::Forbidden)?;
    let removal = match channel.space_id {
        Some(space_id) if channel.visibility == ambre_core::Visibility::Public => {
            let role = db::member_role(&state.db, &space_id.document_id(), &auth.user_id).await?;
            if !matches!(role, Some(Role::Owner | Role::Admin)) {
                return Err(AppError::Forbidden);
            }
            let signature = body.ok_or(AppError::Forbidden)?.removal;
            let transcript =
                ambre_protocol::catalogue_removal::removal_transcript(space_id, channel_id);
            let key = ed25519_dalek::VerifyingKey::from_bytes(auth.signing_pubkey.as_array())
                .map_err(|_| AppError::InvalidSignature)?;
            key.verify_strict(
                transcript.as_bytes(),
                &ed25519_dalek::Signature::from_bytes(signature.as_array()),
            )
            .map_err(|_| AppError::InvalidSignature)?;
            Some(db::CatalogueRemovalRow {
                space: space_id,
                channel: channel_id,
                signer: auth.signing_pubkey,
                signature,
            })
        }
        // An owner of the space stands in for a private channel that holds
        // no owner. Its last owner left the space, so nobody else may
        // delete it (`SRV-174`, `SRV-429`, audit `W640`).
        Some(space_id) => {
            let meta_role =
                db::member_role(&state.db, &meta_id.document_id(), &auth.user_id).await?;
            let stands_in = !db::holds_owner(&state.db, &meta_id.document_id()).await?
                && db::member_role(&state.db, &space_id.document_id(), &auth.user_id).await?
                    == Some(Role::Owner);
            if !stands_in && meta_role != Some(Role::Owner) {
                return Err(AppError::Forbidden);
            }
            None
        }
        None => {
            let meta_role =
                db::member_role(&state.db, &meta_id.document_id(), &auth.user_id).await?;
            if meta_role != Some(Role::Owner) {
                return Err(AppError::Forbidden);
            }
            None
        }
    };
    let sweep_due = crate::deletion::sweep_due(&state);
    let deleted = db::delete_channel(&state.db, &channel_id, sweep_due, removal.as_ref()).await?;
    tracing::debug!(channel_id = %channel_id, by = %auth.user_id, documents = deleted.documents.len(), "channel deleted");
    crate::deletion::empty_marked(&state, &deleted.documents, sweep_due).await;
    // Every client of every member drops it, the owner's own included
    // (`SRV-188`).
    for member in &deleted.members {
        super::super::share::notify_removed(&state, &meta_id.document_id(), member).await;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /api/channels/{id}/join`: a member of a space joins a public channel
/// of that space alone, with the channel key wrapped for itself.
///
/// The relay holds the channel public and in a space (`SRV-106`), and the
/// caller a member of that space (`SRV-105`). Every refusal is the same 403,
/// so a stranger learns nothing of the channel. The new row on `meta` holds
/// the caller's role in the space, capped at editor (`SRV-108`). It lands
/// with the entry the caller signed (`SRV-107`). A caller already a member
/// keeps its row, records no entry, and gets the same answer.
pub async fn join_channel(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: OpaquePathId<Id<id::Channel>>,
    body: Json<JoinChannelRequest>,
) -> Result<impl IntoResponse, AppError> {
    let channel_id = ids.into_inner();
    let req = body.into_inner();
    let Joinable {
        space_id,
        meta_id,
        role,
    } = joinable(&state, &auth, &channel_id).await?;
    let doc_key_enc = req.doc_key_enc;
    let entry = checked_entry(
        &state,
        &auth,
        meta_id.document_id(),
        req.entry.as_ref(),
        Expected {
            act: MembershipAct::SelfJoin,
            member: auth.user_id,
            role: Some(role),
            key: None,
        },
    )
    .await?;
    let joined = db::add_channel_member_if_absent(
        &state.db,
        &space_id,
        &meta_id,
        &auth.user_id,
        role,
        &doc_key_enc,
        entry.as_ref(),
    )
    .await?;
    tracing::debug!(channel_id = %channel_id, user_id = %auth.user_id, joined, "channel self-join");
    if joined {
        super::super::share::members_changed(&state, &meta_id.document_id()).await;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// `GET /api/channels/{id}/join`: the end of the log of `meta`, to a caller
/// the self-join would admit, with the role the join grants. A joining
/// member reads no log before it joins, so this is what its entry extends.
/// The refusals are the self-join's.
pub async fn join_channel_head(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: OpaquePathId<Id<id::Channel>>,
) -> Result<axum::Json<JoinHeadJson>, AppError> {
    let channel_id = ids.into_inner();
    let Joinable { meta_id, role, .. } = joinable(&state, &auth, &channel_id).await?;
    let log = db::membership_log(&state.db, &meta_id.document_id()).await?;
    Ok(axum::Json(JoinHeadJson {
        meta_id,
        role,
        length: ambre_protocol::place_after(log.len()),
        last: log.last().cloned(),
    }))
}

/// A channel the caller may join alone: its space, its `meta`, and the role
/// the join takes.
pub(super) struct Joinable {
    space_id: Id<Space>,
    pub(super) meta_id: Id<Meta>,
    pub(super) role: Role,
}

/// The channel the caller may join alone.
///
/// The relay holds the channel public and in a space (`SRV-106`), and the
/// caller a member of that space (`SRV-105`). Every refusal is the same 403.
pub(super) async fn joinable(
    state: &AppState,
    auth: &auth::AuthSession,
    channel_id: &Id<id::Channel>,
) -> Result<Joinable, AppError> {
    let channel = db::get_channel(&state.db, channel_id)
        .await?
        .filter(|c| c.visibility == ambre_core::Visibility::Public)
        .ok_or(AppError::Forbidden)?;
    let (Some(space_id), Some(meta_id)) = (channel.space_id, channel.meta_id) else {
        return Err(AppError::Forbidden);
    };
    let space_role = db::member_role(&state.db, &space_id.document_id(), &auth.user_id)
        .await?
        .ok_or(AppError::Forbidden)?;
    let role = joined_role(space_role).ok_or(AppError::Forbidden)?;
    Ok(Joinable {
        space_id,
        meta_id,
        role,
    })
}

/// The role a self-join grants on `meta`: the caller's role in the space,
/// capped at editor (`SRV-108`). `None` for a role no document holds.
fn joined_role(space_role: Role) -> Option<Role> {
    match space_role {
        Role::Viewer => Some(Role::Viewer),
        Role::Owner | Role::Editor => Some(Role::Editor),
        Role::Admin | Role::Member => None,
    }
}
