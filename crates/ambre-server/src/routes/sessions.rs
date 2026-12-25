// ambre-server/src/routes/sessions.rs
// The sessions a user lists, names and ends (`ambre-spec-session.md`
// section 3).

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use std::sync::Arc;

use ambre_core::id::{Id, Session};
use ambre_core::{Encoded, Instant, Relayed, SealedDevice};

use crate::auth::AuthSession;
use crate::db::{self, Caller};
use crate::error::{AppError, Resource};
use crate::extract::{Json, PathId};
use crate::state::AppState;

/// The session of the caller. A token minted before the relay kept sessions
/// names none: the refusal has the client renew it, and the renewal does.
fn own(auth: &AuthSession) -> Result<Id<Session>, AppError> {
    auth.session.ok_or(AppError::Unauthorized)
}

/// One session of the list.
#[derive(serde::Serialize)]
pub struct SessionJson {
    #[serde(with = "ambre_core::serde_id::text")]
    pub id: Id<Session>,
    /// Absent until the device names itself.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<Encoded<SealedDevice>>,
    /// Absent for a session older than the list.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signed_in_at: Option<Instant<Relayed>>,
    pub last_used_at: Instant<Relayed>,
}

/// The answer of `GET /sessions`.
#[derive(serde::Serialize)]
pub struct SessionsResponse {
    /// The session that asks.
    #[serde(with = "ambre_core::serde_id::text")]
    pub current: Id<Session>,
    pub sessions: Vec<SessionJson>,
}

/// `GET /sessions`: the open sessions of the caller (`SRV-465`).
pub async fn list_sessions(
    State(state): State<Arc<AppState>>,
    auth: AuthSession,
) -> Result<impl IntoResponse, AppError> {
    let current = own(&auth)?;
    crate::sessions::require_live(&state, &auth.user_id, Some(&current)).await?;
    let sessions = db::list_sessions(&state.db, &auth.user_id, state.config.refresh_ttl)
        .await?
        .into_iter()
        .map(|row| SessionJson {
            id: row.id,
            name: row.name,
            signed_in_at: row.signed_in_at,
            last_used_at: row.last_used_at,
        })
        .collect();
    Ok(axum::Json(SessionsResponse { current, sessions }))
}

/// The body of `PUT /sessions/current/name`.
#[derive(serde::Deserialize)]
pub struct NameSessionRequest {
    pub name: Encoded<SealedDevice>,
}

/// `PUT /sessions/current/name`: the sealed name of the caller's own device
/// (`ZK-072`).
pub async fn name_session(
    State(state): State<Arc<AppState>>,
    auth: AuthSession,
    body: Json<NameSessionRequest>,
) -> Result<impl IntoResponse, AppError> {
    let current = own(&auth)?;
    if db::name_session(&state.db, &auth.user_id, &current, &body.into_inner().name).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(AppError::SessionEnded)
    }
}

/// `DELETE /sessions/{id}`: ends one session of the caller (`SRV-466`). A
/// session of another account is not found.
pub async fn end_session(
    State(state): State<Arc<AppState>>,
    auth: AuthSession,
    ids: PathId<Id<Session>>,
) -> Result<impl IntoResponse, AppError> {
    let target = ids.into_inner();
    match db::end_session(&state.db, &auth.user_id, &own(&auth)?, &target).await? {
        Caller::Ended => Err(AppError::SessionEnded),
        Caller::Live(false) => Err(AppError::NotFound {
            resource: Resource::Session,
        }),
        Caller::Live(true) => {
            crate::redis_ops::session_ended(&state.redis, &target).await;
            Ok(StatusCode::NO_CONTENT)
        }
    }
}

/// `DELETE /sessions`: ends every session of the caller but the one that asks.
pub async fn end_other_sessions(
    State(state): State<Arc<AppState>>,
    auth: AuthSession,
) -> Result<impl IntoResponse, AppError> {
    crate::sessions::end_others(&state, &auth.user_id, &own(&auth)?).await?;
    Ok(StatusCode::NO_CONTENT)
}
