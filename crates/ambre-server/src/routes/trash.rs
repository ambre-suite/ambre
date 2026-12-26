//! The routes of the trash of a user (`SRV-456` to `SRV-458`).

use axum::extract::State;
use axum::response::IntoResponse;
use std::sync::Arc;

use ambre_core::WriteStatus;
use ambre_core::id::{Document, Id};

use crate::auth;
use crate::db::{self, Erasure};
use crate::error::{AppError, Resource};
use crate::extract::PathId;
use crate::state::AppState;

/// Lists the documents in the trash that the caller owns.
pub async fn list_trash(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
) -> Result<impl IntoResponse, AppError> {
    super::documents::listing(&state, &auth.user_id, db::Shelf::Trash).await
}

/// Takes a document out of the trash, for an owner of it.
pub async fn restore_document(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: PathId<Id<Document>>,
) -> Result<impl IntoResponse, AppError> {
    crate::trash::restore(&state, &ids.into_inner(), &auth.user_id).await?;
    Ok(super::Done::json(WriteStatus::Restored))
}

/// Erases one document of the trash of the caller.
pub async fn erase_document(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: PathId<Id<Document>>,
) -> Result<impl IntoResponse, AppError> {
    let one = Erasure::One(auth.user_id, ids.into_inner());
    if crate::trash::erase(&state, one).await?.is_empty() {
        return Err(AppError::NotFound {
            resource: Resource::Document,
        });
    }
    Ok(super::Done::json(WriteStatus::Deleted))
}

/// Erases every document of the trash of the caller. An empty trash is no
/// refusal: the caller asked for an empty trash.
pub async fn empty_trash(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
) -> Result<impl IntoResponse, AppError> {
    crate::trash::erase(&state, Erasure::All(auth.user_id)).await?;
    Ok(super::Done::json(WriteStatus::Deleted))
}
