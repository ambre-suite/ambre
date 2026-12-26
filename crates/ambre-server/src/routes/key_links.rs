//! A member walks back the chain of key links from the key it holds. An
//! owner, or an editor while the document owes one, writes a rotation with no
//! removal.

use axum::extract::State;
use axum::response::IntoResponse;
use std::sync::Arc;

use ambre_core::Role;
use ambre_core::id::{Document, Id, User};

use super::share::{
    decode_keys, decode_link, notify_rotation, restore_debt_mirror, space_admin_of_public_meta,
};
use crate::auth;
use crate::db;
use crate::error::AppError;
use crate::extract::{Json, PathId};
use crate::state::AppState;

/// Every link of a document, oldest first, for a member to walk back from
/// the key it holds (`SYNC-117`, `SYNC-119`).
pub async fn list_key_links(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: PathId<Id<Document>>,
) -> Result<impl IntoResponse, AppError> {
    let doc_id = ids.into_inner();
    // The admin who re-keys a public channel reads the chain it extends
    // (`SRV-146`).
    if db::get_document_member(&state.db, &doc_id, &auth.user_id)
        .await?
        .is_none()
        && !space_admin_of_public_meta(&state, &doc_id, &auth.user_id).await?
    {
        return Err(AppError::Forbidden);
    }
    let links = db::document_key_links(&state.db, &doc_id).await?;
    Ok(axum::Json(KeyLinksResponse { links }))
}

/// Every link of a document, each in URL-safe base64, oldest first.
#[derive(serde::Serialize)]
pub struct KeyLinksResponse {
    pub links: Vec<ambre_core::Encoded<ambre_core::EncodedKeyLink>>,
}

/// Request to rotate the Document Key after revoking a member.
/// Contains new `doc_key_enc` values for each remaining member.
#[derive(serde::Deserialize)]
pub struct RotateKeyRequest {
    pub keys: Vec<RotateKeyEntry>,
    /// Every member the rotation read, wrapped for or not (`SRV-167`).
    #[serde(with = "ambre_core::serde_id::text::vec")]
    pub members: Vec<Id<User>>,
    /// The link back to the key the rotation replaces (`SYNC-118`).
    pub link: ambre_core::Encoded<ambre_core::EncodedKeyLink>,
}
/// One entry in the rotation payload: a user and their re-encrypted DocumentKey.
#[derive(serde::Deserialize)]
pub struct RotateKeyEntry {
    #[serde(with = "ambre_core::serde_id::text")]
    pub user_id: Id<User>,
    pub doc_key_enc: ambre_core::Encoded<ambre_core::WrappedDocKey>,
}

pub async fn rotate_document_key(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: PathId<Id<Document>>,
    body: Json<RotateKeyRequest>,
) -> Result<impl IntoResponse, AppError> {
    let doc_id = ids.into_inner();
    let req = body.into_inner();
    let s = auth;
    let m = db::get_document_member(&state.db, &doc_id, &s.user_id).await?;
    // Owner-only outside a debt. Rotating the document key rewraps EVERY
    // member's `doc_key_enc`, and makes the caller the wrapper of record. An
    // editor allowed here could omit members from the payload, leaving their
    // key stale after rotation -> lockout. While a rotation is owed, every
    // frame is refused until one lands. So any member with write access may
    // settle it (`SRV-144`), and that risk is the price of not stalling. An
    // admin of a space re-keys a public channel of it, member or not
    // (`SRV-146`).
    let may_rotate = match m.map(|m| m.role) {
        Some(Role::Owner) => true,
        Some(Role::Editor) if db::rotation_owed(&state.db, &doc_id).await? => true,
        _ => space_admin_of_public_meta(&state, &doc_id, &s.user_id).await?,
    };
    if !may_rotate {
        return Err(AppError::Forbidden);
    }

    // A document of a channel is sealed under the key of its `meta`, and holds
    // no member of its own. A rotation there would pay nothing (`SRV-489`).
    let kind = db::channel_document_kind(&state.db, &doc_id).await?;
    if kind.is_some_and(|kind| kind != ambre_core::ChannelDocumentKind::Meta) {
        return Err(AppError::BadRequest(
            "the key of a channel rotates on its meta".into(),
        ));
    }

    let keys = decode_keys(&req.keys);
    let members = req.members;
    let link = decode_link(&req.link, doc_id)?;
    let rotation = db::Rotation {
        rotated_by: &s.user_id,
        keys: &keys,
        members: &members,
        link: &link,
    };
    db::rotate_document_keys(&state.db, &doc_id, &rotation).await?;
    tracing::debug!(document_id = %doc_id, by = %s.user_id, members = keys.len(), "document key rotated");
    // The rotation landed, so the debt is cleared (`SRV-124`).
    restore_debt_mirror(&state, &doc_id).await;
    super::channels::lock_retired_segments(&state, &doc_id).await;
    // Tell every REMAINING member to re-fetch its freshly wrapped key. This is
    // a re-key signal, not a revocation.
    notify_rotation(&state, &doc_id).await;
    Ok(super::keys::RotatedResponse::rotated())
}
