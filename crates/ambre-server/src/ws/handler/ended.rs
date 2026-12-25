//! What tells an open socket that the user ended its session (`SRV-467`).

use super::*;
use ambre_core::id::Session;

/// The watch one socket keeps on its own session.
///
/// Its route on the topic of the session is in place before the register is
/// read. So an end that lands before the read is seen by the read, and a later
/// one by the route. The sweep of the socket reads the register again, for a
/// broadcast that was lost.
pub(super) struct SessionWatch {
    user: Id<User>,
    /// `None` under a token minted before the relay kept sessions, which ends
    /// the socket at its expiry.
    session: Option<Id<Session>>,
    connection: ConnectionId,
    signal: mpsc::Receiver<StoredPayload>,
    /// Kept so the signal never reads as closed.
    _route: mpsc::Sender<StoredPayload>,
}

impl SessionWatch {
    /// Watches `session` for the socket `connection`.
    ///
    /// # Errors
    ///
    /// [`AppError::SessionEnded`] when the user ended it already, or the error
    /// of a store.
    pub(super) async fn open(
        state: &AppState,
        user: Id<User>,
        session: Option<Id<Session>>,
        connection: &ConnectionId,
    ) -> Result<Self, AppError> {
        let (route, signal) = mpsc::channel(1);
        let watch = Self {
            user,
            session,
            connection: connection.clone(),
            signal,
            _route: route.clone(),
        };
        if let Some(session) = &session {
            state
                .pubsub
                .subscribe(Topic::session(session), connection.clone(), route)
                .await
                .map_err(|_| AppError::Internal("a session has no route".into()))?;
        }
        if let Err(e) = crate::sessions::require_live(state, &user, session.as_ref()).await {
            watch.close(state).await;
            return Err(e);
        }
        Ok(watch)
    }

    /// The session watched.
    pub(super) fn session(&self) -> Option<Id<Session>> {
        self.session
    }

    /// Waits for the end of the session.
    pub(super) async fn ended(&mut self) {
        if self.signal.recv().await.is_none() {
            std::future::pending::<()>().await;
        }
    }

    /// Whether the register says the session ended. A register that cannot be
    /// read ends nothing: the next sweep asks again.
    pub(super) async fn ended_unheard(&self, state: &AppState) -> bool {
        match crate::sessions::require_live(state, &self.user, self.session.as_ref()).await {
            Ok(()) => false,
            Err(AppError::SessionEnded) => true,
            Err(e) => {
                tracing::warn!("a session was not read again: {e}");
                false
            }
        }
    }

    /// Drops the route of the watch.
    pub(super) async fn close(self, state: &AppState) {
        if let Some(session) = &self.session {
            state
                .pubsub
                .unsubscribe(Topic::session(session), self.connection.clone())
                .await;
        }
    }
}

/// The tests of this module, against the database tier.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_helpers::{create_test_user, test_app_state};

    /// `SRV-467`: an end whose broadcast was lost is read by the next sweep,
    /// and a watch hears no end of another session.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn a_sweep_reads_an_end_no_broadcast_told(pool: sqlx::PgPool) {
        let state = test_app_state(pool.clone()).await;
        let user = create_test_user(&pool, "alice@ambre.app").await;
        let mine = db::open_session(&pool, &user, db::SignedIn::Now)
            .await
            .unwrap();
        let other = db::open_session(&pool, &user, db::SignedIn::Now)
            .await
            .unwrap();
        let mut watch = SessionWatch::open(&state, user, Some(mine), &ConnectionId::new())
            .await
            .unwrap();
        redis_ops::session_ended(&state.redis, &other)
            .await
            .unwrap();
        let heard = tokio::time::timeout(Duration::from_millis(500), watch.ended()).await;
        assert!(heard.is_err(), "the end of another session");
        assert!(!watch.ended_unheard(&state).await);
        db::close_session(&pool, &user, &mine).await.unwrap();
        assert!(watch.ended_unheard(&state).await);
    }
}
