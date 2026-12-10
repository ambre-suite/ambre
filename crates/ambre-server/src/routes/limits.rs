//! The limits of an instance, as the relay answers them to a member
//! (`SRV-377`, `SRV-378`).

use axum::extract::State;
use axum::response::IntoResponse;
use std::sync::Arc;

use crate::auth;
use crate::db;
use crate::error::AppError;
use crate::state::AppState;
use crate::storage_cap::StorageCap;

/// The cap of an instance, and the bytes it counts for the caller.
#[derive(serde::Serialize)]
pub struct CapAnswer {
    /// The bytes each account may store.
    #[serde(rename = "cap_bytes")]
    pub cap: ambre_core::Count<ambre_core::Octets>,
    /// The bytes the cap counts for the caller (`SRV-383`).
    #[serde(rename = "stored_bytes")]
    pub stored: ambre_core::Count<ambre_core::Octets>,
}

/// The limits the relay applies. A limit the instance does not set is left
/// out, so an instance with none answers an empty object (`SRV-378`). The
/// answer holds no other fact (`ZK-061`).
#[derive(serde::Serialize)]
pub struct LimitsResponse {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cap: Option<CapAnswer>,
    /// How long the instance keeps a Prose, Trame or Toile document after
    /// its creation, in seconds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retention_secs: Option<ambre_core::TimeSpan<ambre_core::Sec>>,
}

/// Answers the limits of the instance to a signed-in caller (`SRV-377`). The
/// register is read only when a cap is set.
pub async fn get_limits(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
) -> Result<impl IntoResponse, AppError> {
    let cap = match state.config.storage_cap {
        StorageCap::Unset => None,
        StorageCap::Bytes(cap) => Some(CapAnswer {
            cap,
            stored: db::stored_bytes_of_user(&state.db, &auth.user_id).await?,
        }),
    };
    Ok(axum::Json(LimitsResponse {
        cap,
        retention_secs: state.config.retention.span(),
    }))
}
