//! A membership is trusted for a short period, then read again. The routes of
//! a document the socket lost leave the hub.

use super::*;

/// What a re-read of a membership found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Membership {
    /// The user is a member.
    Held,
    /// The user is no member any more, and the subscription is gone.
    Lost,
    /// The store did not answer.
    Unread,
}

/// Re-verifies membership using the short [`MEMBERSHIP_RECHECK_TTL`] cache (H8)
/// and reports whether the caller still has access to `doc_id`.
///
/// Answers [`Membership::Held`] immediately while the cached check is fresh. Once it is stale
/// it hits `document_members`. On a revoked membership it drops the subscription,
/// clears the cached timestamp, and unsubscribes the Redis session. Every hot
/// path (update, presence, replay) then stops serving a member revoked
/// mid-session. The caller decides whether to notify the client.
///
/// A store that fails says nothing of the membership. The frame is not served,
/// and the subscription stands for the next one (`SRV-505`).
pub(super) async fn membership_still_valid(
    state: &Arc<AppState>,
    conn: &mut WsConnectionState,
    doc_id: Id<Document>,
) -> Membership {
    let fresh = conn
        .doc_access_verified_at
        .get(&doc_id)
        .is_some_and(|t| t.elapsed() < MEMBERSHIP_RECHECK_TTL);
    if fresh {
        return Membership::Held;
    }
    match verify_document_access(&state.db, doc_id, conn.user_id).await {
        Ok(role) => {
            conn.doc_access_verified_at.insert(doc_id, Instant::now());
            // Refresh the cached write capability too: a mid-session role change
            // (for example editor demoted to viewer) takes effect within the TTL.
            conn.doc_write.insert(doc_id, DocWrite::of(role));
            Membership::Held
        }
        Err(e) if e.is_infrastructure() => {
            tracing::error!("membership read failed: {e}");
            Membership::Unread
        }
        Err(_) => {
            // The session no longer watches, so it leaves the count; a member
            // added back later then starts from the right number (`PRESENCE-015`).
            if conn.doc_subscriptions.remove(&doc_id) {
                let _ =
                    redis_ops::doc_session_close(&state.redis, &doc_id, &conn.signing_pubkey).await;
            }
            conn.doc_access_verified_at.remove(&doc_id);
            conn.doc_write.remove(&doc_id);
            // The channel stays known until the unsubscribe, which leaves its
            // topic as it leaves the document's.
            Membership::Lost
        }
    }
}

/// Re-reads the membership of every document this connection watches. It drops the
/// routes of each one the store no longer grants, so the hub stops sending its
/// broadcasts here. The socket loop runs it once per [`MEMBERSHIP_RECHECK_TTL`]. So a member removed
/// while connected stops receiving within that ceiling, whether or not it sends a frame
/// (`SRV-043`, audit `N9`). A store error drops nothing: a fault is not a removal.
pub(crate) async fn sweep_revoked(
    state: &Arc<AppState>,
    conn: &mut WsConnectionState,
    connection_id: &ConnectionId,
) {
    let watched: Vec<Id<Document>> = conn.doc_subscriptions.iter().copied().collect();
    for doc_id in watched {
        match verify_document_access(&state.db, doc_id, conn.user_id).await {
            Ok(role) => {
                conn.doc_access_verified_at.insert(doc_id, Instant::now());
                conn.doc_write.insert(doc_id, DocWrite::of(role));
            }
            // A document in the trash is read by nobody: its members subscribe
            // again after a restore (`SRV-454`).
            Err(AppError::Forbidden | AppError::InTrash) => {
                let _ =
                    redis_ops::doc_session_close(&state.redis, &doc_id, &conn.signing_pubkey).await;
                conn.doc_subscriptions.remove(&doc_id);
                drop_lost_routes(state, conn, doc_id, connection_id).await;
            }
            // A log line at the warning level names no document (`ZK-030`).
            Err(e) => tracing::warn!("membership sweep: a store read failed: {e}"),
        }
    }
}

/// Drops the hub routes of `doc_id` once this connection no longer watches it.
///
/// A frame whose membership check fails drops the subscription of its
/// document, and the socket loop then calls this. Without it the hub kept
/// the route, and the sweep, which reads the subscriptions alone, never saw
/// the document again. The removed member then heard every broadcast while
/// its socket stayed open (`SRV-301`, audit `P39`). A document still watched
/// keeps its routes.
pub(crate) async fn drop_lost_routes(
    state: &Arc<AppState>,
    conn: &mut WsConnectionState,
    doc_id: Id<Document>,
    connection_id: &ConnectionId,
) {
    if conn.doc_subscriptions.contains(&doc_id) {
        return;
    }
    let channel = conn.channel_of(&doc_id);
    handle_unsubscribe(conn, doc_id);
    state
        .pubsub
        .unsubscribe(Topic::document(&doc_id), connection_id.clone())
        .await;
    if let Some(channel) = channel
        && !conn.watches_channel(&channel)
    {
        state
            .pubsub
            .unsubscribe(Topic::channel(&channel), connection_id.clone())
            .await;
    }
}

/// Verifies the caller has a membership row for the document and returns their
/// role, so callers can gate write operations on it.
pub(crate) async fn verify_document_access(
    pool: &sqlx::PgPool,
    document_id: Id<Document>,
    user_id: Id<User>,
) -> Result<ambre_core::Role, AppError> {
    let m = db::get_document_member(pool, &document_id, &user_id)
        .await?
        .ok_or(AppError::Forbidden)?;
    Ok(m.role)
}
