// ambre-server/src/routes/push.rs
// The push subscription of a device and the relay's copy of the levels
// (`ambre-spec-murmure-notifications.md`, `ZK-016`).

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use std::sync::Arc;

use ambre_core::NotifyLevel;
use ambre_core::id::{Channel, Id, PushSubscription};

use crate::auth;
use crate::db;
use crate::error::{AppError, Resource};
use crate::extract::{Json, PathId};
use crate::state::AppState;

/// The refusal of a relay that sends no push (`PUSH-006`).
const PUSH_OFF: AppError = AppError::NotFound {
    resource: Resource::Push,
};

/// The key a device subscribes under.
#[derive(serde::Serialize)]
pub struct PushKeyResponse {
    /// The VAPID public key, an uncompressed P-256 point in unpadded
    /// base64url: the `applicationServerKey` of `pushManager.subscribe`.
    pub public_key: String,
}

/// `GET /push/key`: the key a device subscribes under, or not-found when the
/// relay sends no push (`PUSH-006`).
pub async fn get_push_key(
    State(state): State<Arc<AppState>>,
    _auth: auth::AuthSession,
) -> Result<impl IntoResponse, AppError> {
    let public_key = state.push.public_key().ok_or(PUSH_OFF)?.to_owned();
    Ok(axum::Json(PushKeyResponse { public_key }))
}

/// The subscription a browser hands the client. The relay keeps the
/// endpoint alone: a push carries no payload, so it needs no key of it.
#[derive(serde::Deserialize)]
pub struct SubscribeRequest {
    pub endpoint: String,
}

/// The subscription the relay stored, which the socket names
/// (`PUSH-008`) and a sign-out removes (`PUSH-007`).
#[derive(serde::Serialize)]
pub struct SubscribeResponse {
    #[serde(with = "ambre_core::serde_id::text")]
    pub id: Id<PushSubscription>,
}

/// `POST /push/subscriptions`: stores the subscription of the caller's
/// device (`PUSH-003`). An endpoint off the listed services is refused
/// (`PUSH-005`).
pub async fn subscribe(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    body: Json<SubscribeRequest>,
) -> Result<impl IntoResponse, AppError> {
    let req = body.into_inner();
    let endpoint = state
        .push
        .admit(&req.endpoint)
        .ok_or(PUSH_OFF)?
        .map_err(|e| AppError::BadRequest(e.to_string()))?;
    let id = db::subscribe_device(
        &state.db,
        &auth.user_id,
        auth.session.as_ref(),
        endpoint.as_str(),
    )
    .await?;
    Ok(axum::Json(SubscribeResponse { id }))
}

/// `DELETE /push/subscriptions/{id}`: removes a subscription of the caller,
/// as a sign-out does (`PUSH-007`). Another account's row is not found.
pub async fn unsubscribe(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: PathId<Id<PushSubscription>>,
) -> Result<impl IntoResponse, AppError> {
    let subscription = ids.into_inner();
    if db::unsubscribe_device(&state.db, &auth.user_id, &subscription).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(PUSH_OFF)
    }
}

/// The level a member sets on a channel.
#[derive(serde::Deserialize)]
pub struct PushLevelRequest {
    pub level: NotifyLevel,
}

/// `PUT /channels/{id}/push-level`: writes the relay's copy of the level
/// the caller set on a channel they are a member of (`PUSH-010`).
pub async fn set_push_level(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: PathId<Id<Channel>>,
    body: Json<PushLevelRequest>,
) -> Result<impl IntoResponse, AppError> {
    let channel = ids.into_inner();
    if !db::is_channel_member(&state.db, &channel, &auth.user_id).await? {
        return Err(AppError::NotFound {
            resource: Resource::Channel,
        });
    }
    db::set_push_level(&state.db, &auth.user_id, &channel, body.into_inner().level).await?;
    Ok(StatusCode::NO_CONTENT)
}
