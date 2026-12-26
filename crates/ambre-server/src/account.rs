//! The deletion of an account (`SRV-474` to `SRV-484`).
//!
//! One transaction decides it, and there is no way back from its commit. What
//! the object store holds goes after, by passes that begin again until they
//! end. [`crate::deletion`] empties the documents, and [`finish_erasures`]
//! the pictures.

use ambre_core::id::{Document, Id, User};
use ambre_protocol::account_deletion::{AccountDeletion, deletion_transcript};
use ambre_protocol::ws::WsServerMsg;

use crate::auth::AuthSession;
use crate::error::AppError;
use crate::state::AppState;
use crate::{db, s3};

/// The most erasures one pass ends. The next pass takes the rest.
const PASS_LIMIT: ambre_core::Bounded<db::QueryLimit> =
    ambre_core::Bounded::<db::QueryLimit>::of::<100>();

/// Deletes the account of `caller`, once their signing key signed it
/// (`SRV-476`).
///
/// # Errors
///
/// [`AppError::InvalidSignature`] for a proof the key did not sign, or a
/// refusal of [`db::delete_account`]. Nothing is written then.
pub async fn delete(
    state: &AppState,
    caller: &AuthSession,
    deletion: &AccountDeletion,
) -> Result<(), AppError> {
    let user = &caller.user_id;
    let signature = ed25519_dalek::Signature::from_bytes(deletion.signature.as_array());
    ed25519_dalek::VerifyingKey::from_bytes(caller.signing_pubkey.as_array())
        .and_then(|key| {
            let signed = deletion_transcript(user, &deletion.sealed_under);
            key.verify_strict(signed.as_bytes(), &signature)
        })
        .map_err(|_| AppError::InvalidSignature)?;
    erase(state, user, db::Asked::Owner(&deletion.sealed_under)).await?;
    Ok(())
}

/// Deletes the account of `user`, tells its devices and the members of what
/// went with it, and answers the documents that went.
///
/// # Errors
///
/// A refusal of [`db::delete_account`]. Nothing is written then.
pub async fn erase(
    state: &AppState,
    user: &Id<User>,
    asked: db::Asked<'_>,
) -> Result<Vec<Id<Document>>, AppError> {
    // An access token outlives the deletion, and may still ask for a link to
    // put a picture. The last sweep waits for both to expire.
    let sweep_due = crate::deletion::sweep_due(state).plus(state.config.access_ttl);
    let deleted = db::delete_account(&state.db, user, asked, sweep_due).await?;
    tracing::info!(
        documents = deleted.documents.len(),
        sessions = deleted.sessions.len(),
        "an account was deleted"
    );
    for session in &deleted.sessions {
        crate::sessions::tell_ended(state, session).await;
    }
    for document in &deleted.documents {
        let notice = WsServerMsg::DocumentRevoked {
            document_id: *document,
        };
        crate::trash::tell_members(state, document, &notice).await;
    }
    if let Err(e) = erase_pictures(state, user).await {
        tracing::warn!(error = %e, "the pictures of a deleted account wait for the pass");
    }
    Ok(deleted.documents)
}

/// Erases the pictures of each deleted account whose last link expired
/// (`SRV-481`).
pub async fn finish_erasures(state: &AppState) {
    let due = match db::due_account_erasures(&state.db, s3::unix_now(), PASS_LIMIT).await {
        Ok(due) => due,
        Err(e) => {
            tracing::error!("the erasures of accounts were not read: {e}");
            return;
        }
    };
    for user in &due {
        let done = async {
            erase_pictures(state, user).await?;
            db::end_account_erasure(&state.db, user).await
        };
        if let Err(e) = done.await {
            tracing::error!(error = %e, "the erasure of an account failed again");
        }
    }
}

async fn erase_pictures(state: &AppState, user: &Id<User>) -> Result<(), AppError> {
    let branch = s3::format_s3_avatar_prefix(&state.config.s3_env_prefix, user);
    s3::delete_prefix(&state.s3, &state.s3_bucket, &branch).await?;
    Ok(())
}

/// The tests of this module, against the database tier.
#[cfg(test)]
#[path = "account_tests.rs"]
mod tests;
