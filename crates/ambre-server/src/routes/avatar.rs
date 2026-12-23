// ambre-server/src/routes/avatar.rs
// The avatar picture of an account: its upload link, its confirmation, its
// removal and its read (`ambre-spec-profile.md section 3`).

use axum::extract::State;
use axum::response::IntoResponse;
use std::sync::Arc;

use ambre_core::id::{Avatar, Id, User};

use crate::auth;
use crate::db;
use crate::error::{AppError, Resource};
use crate::extract::{Json, PathId};
use crate::s3;
use crate::state::AppState;

/// The size of the picture the caller will put.
#[derive(serde::Deserialize)]
pub struct AvatarLinkRequest {
    #[serde(rename = "size_bytes")]
    pub size: ambre_core::Count<ambre_core::Octets>,
}

/// An upload link and the id it names.
#[derive(serde::Serialize)]
pub struct AvatarLinkResponse {
    pub upload_url: ambre_core::Credential<ambre_core::PresignedUrl>,
    #[serde(with = "ambre_core::serde_id::text")]
    pub avatar: Id<Avatar>,
}

/// The refusal of a size an avatar picture cannot take (`PROFILE-005`).
fn refuse_size(size: ambre_core::Count<ambre_core::Octets>) -> AppError {
    AppError::PayloadTooLarge(format!(
        "avatar size {} bytes outside 1..{}",
        size.get(),
        ambre_protocol::AVATAR_CAP.get()
    ))
}

/// `POST /profile/avatar/upload-url`: mints the id of a new picture and signs
/// a link that puts it under the branch of the caller (`SRV-451`). A size
/// past the cap draws no link (`PROFILE-005`). The link binds the size, so the
/// store refuses a longer body (`SRV-053`).
pub async fn avatar_upload_url(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    body: Json<AvatarLinkRequest>,
) -> Result<impl IntoResponse, AppError> {
    let req = body.into_inner();
    ambre_protocol::check_avatar_size(req.size).map_err(|_| refuse_size(req.size))?;
    let avatar = Id::<Avatar>::mint();
    let key = s3::format_s3_avatar_key(&state.config.s3_env_prefix, &auth.user_id, &avatar);
    let url = s3::generate_presigned_upload_url(
        &state.s3,
        &state.s3_bucket,
        &key,
        state.config.presigned_url_ttl,
        req.size,
        // A later put through the link changes the owner's own picture.
        // A new link lets the owner do the same, so no digest is signed.
        None,
        state.config.s3_public_endpoint.as_ref(),
    )
    .await?;
    Ok(axum::Json(AvatarLinkResponse {
        upload_url: url,
        avatar,
    }))
}

/// The picture the caller put through its link.
#[derive(serde::Deserialize)]
pub struct ConfirmAvatarRequest {
    #[serde(with = "ambre_core::serde_id::text")]
    pub avatar: Id<Avatar>,
}

/// The id of the avatar the account now shows, absent for the initials.
#[derive(serde::Serialize)]
pub struct AvatarResponse {
    #[serde(
        skip_serializing_if = "Option::is_none",
        with = "ambre_core::serde_id::text::option"
    )]
    pub avatar: Option<Id<Avatar>>,
}

/// `POST /profile/avatar`: makes the picture the caller put the avatar of the
/// account (`PROFILE-003`). The relay reads the size the store holds. An
/// object past the cap is deleted, and the previous picture stays
/// (`PROFILE-005`). Once the account points at the new id, every other object
/// of the branch goes (`PROFILE-011`). Nothing else of the account changes
/// (`PROFILE-004`).
pub async fn confirm_avatar(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    body: Json<ConfirmAvatarRequest>,
) -> Result<impl IntoResponse, AppError> {
    let req = body.into_inner();
    let key = s3::format_s3_avatar_key(&state.config.s3_env_prefix, &auth.user_id, &req.avatar);
    let Some(size) = s3::object_size(&state.s3, &state.s3_bucket, &key).await? else {
        return Err(AppError::NotFound {
            resource: Resource::Media,
        });
    };
    if ambre_protocol::check_avatar_size(size).is_err() {
        delete_object(&state, &key).await?;
        return Err(refuse_size(size));
    }
    db::set_avatar(&state.db, &auth.user_id, Some(&req.avatar)).await?;
    let branch = s3::format_s3_avatar_prefix(&state.config.s3_env_prefix, &auth.user_id);
    s3::delete_prefix_except(&state.s3, &state.s3_bucket, &branch, Some(&key)).await?;
    Ok(axum::Json(AvatarResponse {
        avatar: Some(req.avatar),
    }))
}

/// `DELETE /profile/avatar`: the account shows its initials again
/// (`PROFILE-006`), and every object of its branch goes (`PROFILE-007`). The
/// pointer clears first, so a failed delete leaves an object no read serves.
pub async fn remove_avatar(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
) -> Result<impl IntoResponse, AppError> {
    db::set_avatar(&state.db, &auth.user_id, None).await?;
    let branch = s3::format_s3_avatar_prefix(&state.config.s3_env_prefix, &auth.user_id);
    s3::delete_prefix(&state.s3, &state.s3_bucket, &branch).await?;
    Ok(axum::Json(AvatarResponse { avatar: None }))
}

/// The picture of a user and a link to read it.
#[derive(serde::Serialize)]
pub struct AvatarReadResponse {
    #[serde(with = "ambre_core::serde_id::text")]
    pub avatar: Id<Avatar>,
    pub download_url: ambre_core::Credential<ambre_core::PresignedUrl>,
}

/// `GET /users/{id}/avatar`: the picture of a user the caller shares a
/// document with. Any other caller, and any user with no picture, draws the
/// not-found of an unknown user (`PROFILE-009`).
pub async fn read_avatar(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: PathId<Id<User>>,
) -> Result<impl IntoResponse, AppError> {
    let owner = ids.into_inner();
    let avatar = db::readable_avatar(&state.db, &auth.user_id, &owner)
        .await?
        .ok_or(AppError::NotFound {
            resource: Resource::User,
        })?;
    let key = s3::format_s3_avatar_key(&state.config.s3_env_prefix, &owner, &avatar);
    let download_url = s3::generate_presigned_download_url(
        &state.s3,
        &state.s3_bucket,
        &key,
        state.config.presigned_url_ttl,
        state.config.s3_public_endpoint.as_ref(),
    )
    .await?;
    Ok(axum::Json(AvatarReadResponse {
        avatar,
        download_url,
    }))
}

/// Deletes the object at `key`. The error names no key (`ZK-030`).
async fn delete_object(state: &AppState, key: &ambre_core::ObjectKey) -> Result<(), AppError> {
    state
        .s3
        .delete_object()
        .bucket(state.s3_bucket.as_str())
        .key(key.as_str())
        .send()
        .await
        .map_err(|e| AppError::S3(crate::error::FaultText::of("delete an avatar object", e)))?;
    Ok(())
}
