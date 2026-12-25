// ambre-server/src/routes/account.rs
// The deletion of an account, and the departure it asks of each document that
// stays (`ambre-spec-session.md` section 3).

use axum::extract::State;
use axum::response::IntoResponse;
use std::sync::Arc;

use ambre_core::id::{Document, Id, Meta};
use ambre_protocol::account_deletion::{AccountDeletion, DeletionPlan, Holding};

use crate::auth::AuthSession;
use crate::db;
use crate::error::AppError;
use crate::extract::{Json, PathId};
use crate::state::AppState;

/// `GET /account/deletion`: what the deletion of the account takes, and what
/// it waits for (`SRV-474`). It changes nothing.
pub async fn deletion_plan(
    State(state): State<Arc<AppState>>,
    auth: AuthSession,
) -> Result<impl IntoResponse, AppError> {
    let mut conn = state.db.acquire().await?;
    let documents = db::holdings(&mut conn, &auth.user_id)
        .await?
        .into_iter()
        .map(|h| Holding {
            id: h.document,
            doc_type: h.doc_type,
            standing: h.standing,
            channel: h.channel,
        })
        .collect();
    let organizations = db::sole_owned_orgs(&mut conn, &auth.user_id)
        .await?
        .into_iter()
        .map(|(_, name)| name)
        .collect();
    let plan = DeletionPlan {
        documents,
        organizations,
    };
    postcard::to_allocvec(&plan)
        .map(axum::body::Bytes::from)
        .map_err(|e| AppError::Internal(e.to_string()))
}

/// `POST /account/deletion`: deletes the account of the caller (`SRV-475`).
pub async fn delete_account(
    State(state): State<Arc<AppState>>,
    auth: AuthSession,
    body: Json<AccountDeletion>,
) -> Result<impl IntoResponse, AppError> {
    crate::account::delete(&state, &auth, &body.into_inner()).await?;
    Ok(super::Done::json(ambre_core::WriteStatus::Deleted))
}

/// `GET /documents/{id}/departure`: the end of the log a member extends to
/// leave a document, and their role. The trash refuses the member list, and
/// this answers there too (`SRV-483`). It names no key.
pub async fn departure_head(
    State(state): State<Arc<AppState>>,
    auth: AuthSession,
    ids: PathId<Id<Document>>,
) -> Result<impl IntoResponse, AppError> {
    let document = ids.into_inner();
    let role = db::member_role(&state.db, &document, &auth.user_id)
        .await?
        .ok_or(AppError::Forbidden)?;
    let log = db::membership_log(&state.db, &document).await?;
    Ok(axum::Json(super::channels::JoinHeadJson {
        meta_id: Id::<Meta>::from_document(document),
        role,
        length: ambre_protocol::place_after(log.len()),
        last: log.last().cloned(),
    }))
}
