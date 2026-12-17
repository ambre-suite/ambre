// ambre-server/src/routes/channels/threads.rs
// The routes of a thread: its registration, its receipt, and the erasure of
// its name.

use super::*;

/// The body of a thread registration: the root message, and the caller's new
/// document.
#[derive(serde::Deserialize)]
pub struct RegisterThreadRequest {
    #[serde(with = "ambre_core::serde_id::text")]
    pub root: Id<Message>,
    #[serde(with = "ambre_core::serde_id::text")]
    pub thread: Id<Document>,
}

/// The thread document of a root after a registration, and whether it is
/// the caller's. `false` means an earlier one registered another. The
/// receipt is the relay's signature over the link (`SRV-363`).
#[derive(serde::Serialize)]
pub struct ThreadJson {
    #[serde(with = "ambre_core::serde_id::text")]
    pub thread: Id<Document>,
    pub created: ambre_core::Creation,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub receipt: Option<ambre_core::FixedBytes<ambre_core::Signature>>,
}

/// `POST /api/channels/{id}/threads`: register the caller's document as the
/// thread of a root message (`SRV-213`).
///
/// The caller writes to the channel, and owns the document, as at a close.
/// A registration that lost its race answers the winner's document
/// (`SRV-214`), and the caller deletes its own. Either answer carries the
/// relay's receipt of the link it holds (`SRV-363`). The receipt signs the
/// channel and the thread, which the relay already stores, so it learns
/// nothing new.
pub async fn register_thread(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: OpaquePathId<Id<id::Channel>>,
    body: Json<RegisterThreadRequest>,
) -> Result<axum::Json<ThreadJson>, AppError> {
    let channel_id = ids.into_inner();
    let req = body.into_inner();
    let meta = db::get_channel(&state.db, &channel_id)
        .await?
        .and_then(|channel| channel.meta_id)
        .ok_or(AppError::Forbidden)?;
    let role = db::member_role(&state.db, &meta.document_id(), &auth.user_id).await?;
    if !role.is_some_and(Role::can_write_document) {
        return Err(AppError::Forbidden);
    }
    let document = free_murmure_document(&state, &req.thread, Some(channel_id)).await?;
    let own_role = db::member_role(&state.db, &req.thread, &auth.user_id).await?;
    if document.owner_id != auth.user_id || own_role != Some(Role::Owner) {
        return Err(AppError::Forbidden);
    }
    let held = db::register_thread(&state.db, &channel_id, req.root, req.thread).await?;
    let created = ambre_core::Creation::from_bool(held == req.thread);
    tracing::debug!(channel_id = %channel_id, thread = %held, created = created.as_bool(), "thread registered");
    Ok(axum::Json(ThreadJson {
        thread: held,
        created,
        receipt: state.jwt.sign_link(channel_id, held),
    }))
}

/// `POST /api/channels/{id}/threads/receipt`: the receipt of the link the
/// relay holds for a root, under its current link seed, to any member of the
/// channel (`SRV-374`).
///
/// A member writes it beside the `thread` field of the root once a rotation
/// left no receipt there that counts (the Murmure threads spec). The body and
/// the answer are those of a registration, and the answer reads `existing`.
/// The route writes nothing (`SRV-375`). It signs the channel and the thread,
/// which the relay already stores, so it learns only that this member asked.
/// A root with no link answers 404, and a stranger gets 403.
pub async fn thread_receipt(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: OpaquePathId<Id<id::Channel>>,
    body: Json<RegisterThreadRequest>,
) -> Result<axum::Json<ThreadJson>, AppError> {
    let channel_id = ids.into_inner();
    let req = body.into_inner();
    meta_role(&state, &channel_id, &auth.user_id).await?;
    let held = db::held_thread(&state.db, &channel_id, req.root)
        .await?
        .ok_or(AppError::NotFound {
            resource: crate::error::Resource::Document,
        })?;
    Ok(axum::Json(ThreadJson {
        thread: held,
        created: ambre_core::Creation::Existing,
        receipt: state.jwt.sign_link(channel_id, held),
    }))
}

/// One erasure of a request: the thread name no document of the channel
/// answers, and the owner's signature over
/// [`ambre_protocol::thread_erasure::erasure_transcript`].
#[derive(serde::Deserialize)]
pub struct EraseThreadRequest {
    #[serde(with = "ambre_core::serde_id::text")]
    pub thread: Id<Document>,
    pub signature: ambre_core::FixedBytes<ambre_core::Signature>,
}

/// The body of an erasure: every erasure of one removal, at most
/// [`ambre_protocol::thread_erasure::ERASURES_MAX_PER_REQUEST`] of them
/// (`SRV-424`).
#[derive(serde::Deserialize)]
pub struct EraseThreadsRequest {
    pub erasures: Vec<EraseThreadRequest>,
}

/// One erasure, as the listing answers it.
#[derive(serde::Serialize)]
pub struct ThreadErasureJson {
    #[serde(with = "ambre_core::serde_id::text")]
    pub thread: Id<Document>,
    pub signer: ambre_core::FixedBytes<ambre_core::PublicKey>,
    pub signature: ambre_core::FixedBytes<ambre_core::Signature>,
}

/// The thread names a request erased, in the order it named them.
#[derive(serde::Serialize)]
pub struct ErasedJson {
    #[serde(with = "ambre_core::serde_id::text::vec")]
    pub threads: Vec<Id<Document>>,
}

/// The erasures of a channel, as the listing answers them.
#[derive(serde::Serialize)]
pub struct ThreadErasuresJson {
    pub erasures: Vec<ThreadErasureJson>,
}

/// The role of `user` on the `meta` of `channel_id`, and that `meta`. An
/// unknown channel and a stranger answer the same 403.
async fn meta_role(
    state: &AppState,
    channel_id: &Id<id::Channel>,
    user: &Id<User>,
) -> Result<(Role, Id<Document>), AppError> {
    let meta = db::get_channel(&state.db, channel_id)
        .await?
        .and_then(|channel| channel.meta_id)
        .ok_or(AppError::Forbidden)?
        .document_id();
    let role = db::member_role(&state.db, &meta, user)
        .await?
        .ok_or(AppError::Forbidden)?;
    Ok((role, meta))
}

/// `POST /api/channels/{id}/erasures`: record the erasures of thread names
/// that no document of the channel answers (`SRV-347`, `SRV-349`). One
/// request carries every erasure of a removal, up to a bound (`SRV-424`).
///
/// The caller owns the `meta`, or writes in a `meta` that holds no owner
/// (`SRV-359`). A direct message holds none, and neither does a public
/// channel its last owner left. The census reads the same absence from the
/// log, so the two agree on who erases. The caller signs under the key its
/// account holds. The relay refuses an erasure of a document the channel
/// groups. It learns the thread id, which a root of the channel names, and
/// nothing of the root.
pub async fn erase_thread(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: OpaquePathId<Id<id::Channel>>,
    body: Json<EraseThreadsRequest>,
) -> Result<axum::Json<ErasedJson>, AppError> {
    use ed25519_dalek::{Signature, VerifyingKey};
    let channel_id = ids.into_inner();
    let req = body.into_inner();
    let count = req.erasures.len();
    if count == 0 || count > ambre_protocol::thread_erasure::ERASURES_MAX_PER_REQUEST {
        return Err(AppError::BadRequest(
            "an erasure request names one to the bound of threads".into(),
        ));
    }
    let (role, meta) = meta_role(&state, &channel_id, &auth.user_id).await?;
    let writes = role
        .document_rank()
        .is_some_and(|rank| rank >= ambre_core::DocumentRank::Editor);
    let erases = role == Role::Owner || (writes && !db::holds_owner(&state.db, &meta).await?);
    if !erases {
        return Err(AppError::Forbidden);
    }
    let key = VerifyingKey::from_bytes(auth.signing_pubkey.as_array())
        .map_err(|_| AppError::InvalidSignature)?;
    let mut rows = Vec::with_capacity(count);
    for erasure in req.erasures {
        let transcript =
            ambre_protocol::thread_erasure::erasure_transcript(channel_id, erasure.thread);
        let signature = Signature::from_bytes(erasure.signature.as_array());
        key.verify_strict(transcript.as_bytes(), &signature)
            .map_err(|_| AppError::InvalidSignature)?;
        rows.push(db::ThreadErasureRow {
            thread: erasure.thread,
            signer: auth.signing_pubkey,
            signature: erasure.signature,
        });
    }
    db::record_thread_erasures(&state.db, &channel_id, &rows).await?;
    tracing::debug!(channel_id = %channel_id, count, "thread names erased");
    Ok(axum::Json(ErasedJson {
        threads: rows.into_iter().map(|row| row.thread).collect(),
    }))
}

/// `GET /api/channels/{id}/erasures`: every erasure of a thread name the
/// channel keeps, to a member of the channel alone (`SRV-347`).
pub async fn list_thread_erasures(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: OpaquePathId<Id<id::Channel>>,
) -> Result<axum::Json<ThreadErasuresJson>, AppError> {
    let channel_id = ids.into_inner();
    meta_role(&state, &channel_id, &auth.user_id).await?;
    let erasures = db::list_thread_erasures(&state.db, &channel_id)
        .await?
        .into_iter()
        .map(|row| ThreadErasureJson {
            thread: row.thread,
            signer: row.signer,
            signature: row.signature,
        })
        .collect();
    Ok(axum::Json(ThreadErasuresJson { erasures }))
}
