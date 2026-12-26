//! The life of a session: its opening, its renewal, its end and its expiry
//! (`ambre-spec-session.md` section 3).
//!
//! The row of a session is the one proof that it lives. A renewal and the open
//! of a socket read it, and an end deletes it. The check of an access token
//! reads nothing (`SRV-090`), so a request under a token already minted passes
//! until that token expires.

use ambre_core::id::{Id, Session, User};

use crate::auth::{AccountSession, TokenPair};
use crate::db::{self, SignedIn};
use crate::error::AppError;
use crate::redis_ops::{self, RefreshData};
use crate::state::AppState;

/// Refuses a session the user ended. A token minted before the relay kept
/// sessions names none, and lives for its fifteen minutes at most.
///
/// # Errors
///
/// [`AppError::SessionEnded`], or the error of the register.
pub async fn require_live(
    state: &AppState,
    user: &Id<User>,
    session: Option<&Id<Session>>,
) -> Result<(), AppError> {
    match session {
        Some(session) if !db::session_is_live(&state.db, user, session).await? => {
            Err(AppError::SessionEnded)
        }
        _ => Ok(()),
    }
}

/// Renews the session of the refresh record `data`, once `claim` spent its
/// token. The session is read first, so an ended one answers its own refusal
/// (`SRV-466`).
///
/// # Errors
///
/// [`AppError::SessionEnded`] for an ended session, [`AppError::Unauthorized`]
/// for a token another caller spent, or the error of a store.
pub async fn renew(
    state: &AppState,
    token: &ambre_core::Credential<ambre_core::RefreshToken>,
) -> Result<(RefreshData, Id<Session>), AppError> {
    let data = redis_ops::refresh_get(&state.redis, token)
        .await?
        .ok_or(AppError::Unauthorized)?;
    if let Some(session) = data.session
        && !db::use_session(&state.db, &data.user_id, &session).await?
    {
        redis_ops::refresh_delete(&state.redis, token).await?;
        // Each device of a deleted account learns it, and erases what it
        // keeps (`SRV-479`).
        return Err(if db::account_deleted(&state.db, &data.user_id).await? {
            AppError::AccountDeleted
        } else {
            AppError::SessionEnded
        });
    }
    // One caller wins the token, whatever the others read (`SRV-009`).
    if !redis_ops::refresh_claim(&state.redis, token).await? {
        return Err(AppError::Unauthorized);
    }
    let session = match data.session {
        Some(session) => session,
        None => adopt(state, &data.user_id).await?,
    };
    Ok((data, session))
}

/// Gives a session to a refresh record written before the relay kept them
/// (`SRV-471`). The row is written before the mark is read, and an end of all
/// the others writes the mark before it deletes the rows. So one of the two
/// always sees the other.
async fn adopt(state: &AppState, user: &Id<User>) -> Result<Id<Session>, AppError> {
    let session = db::open_session(&state.db, user, SignedIn::Unknown).await?;
    if redis_ops::unnamed_sessions_ended(&state.redis, user).await? {
        db::close_session(&state.db, user, &session).await?;
        return Err(AppError::SessionEnded);
    }
    Ok(session)
}

/// Opens a session of `user` and mints its first token pair.
///
/// # Errors
///
/// The error of a store.
pub async fn open(
    state: &AppState,
    user: Id<User>,
    signing_pubkey: Option<ambre_core::FixedBytes<ambre_core::PublicKey>>,
) -> Result<TokenPair, AppError> {
    let session = db::open_session(&state.db, &user, SignedIn::Now).await?;
    crate::auth::mint_pair(state, user, signing_pubkey, session).await
}

/// Mints a pair under the session of `caller`, for a key store that changed
/// what its claims carry. A token that names no session opens one.
///
/// # Errors
///
/// [`AppError::SessionEnded`] for an ended session, or the error of a store.
pub async fn reissue(
    state: &AppState,
    caller: &AccountSession,
    signing_pubkey: ambre_core::FixedBytes<ambre_core::PublicKey>,
) -> Result<TokenPair, AppError> {
    require_live(state, &caller.user_id, caller.session.as_ref()).await?;
    let session = match caller.session {
        Some(session) => session,
        None => db::open_session(&state.db, &caller.user_id, SignedIn::Unknown).await?,
    };
    crate::auth::mint_pair(state, caller.user_id, Some(signing_pubkey), session).await
}

/// Tells the sockets of `session` that it ended. Best-effort: a socket that
/// missed it reads the end at its next sweep (`SRV-467`).
pub async fn tell_ended(state: &AppState, session: &Id<Session>) {
    if let Err(e) = redis_ops::session_ended(&state.redis, session).await {
        tracing::warn!("a session end was not published: {e}");
    }
}

/// Ends the session of `caller` itself: its sign-out (`SRV-468`).
///
/// # Errors
///
/// The error of the register.
pub async fn sign_out(state: &AppState, caller: &AccountSession) -> Result<(), AppError> {
    if let Some(session) = &caller.session {
        db::close_session(&state.db, &caller.user_id, session).await?;
        tell_ended(state, session).await;
    }
    Ok(())
}

/// Ends every session of `user` but `caller`, the ones no list shows
/// included (`SRV-471`).
///
/// # Errors
///
/// [`AppError::SessionEnded`] when another device ended `caller` first, or the
/// error of a store.
pub async fn end_others(
    state: &AppState,
    user: &Id<User>,
    caller: &Id<Session>,
) -> Result<(), AppError> {
    require_live(state, user, Some(caller)).await?;
    redis_ops::end_unnamed_sessions(&state.redis, user, state.config.refresh_ttl).await?;
    match db::end_other_sessions(&state.db, user, caller).await? {
        db::Caller::Ended => Err(AppError::SessionEnded),
        db::Caller::Live(ended) => {
            for session in &ended {
                tell_ended(state, session).await;
            }
            Ok(())
        }
    }
}

/// Deletes the sessions whose last refresh token expired.
pub async fn purge_expired(state: &AppState) {
    if let Err(e) = db::purge_sessions(&state.db, state.config.refresh_ttl).await {
        tracing::error!("expired sessions were not deleted: {e}");
    }
}

/// The tests of this module, against the database tier.
#[cfg(test)]
#[path = "sessions_tests.rs"]
pub(crate) mod tests;
