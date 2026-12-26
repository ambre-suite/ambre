// ambre-server/src/db/push.rs
// The push subscriptions of each device and the relay's copy of the levels
// (`ambre-spec-murmure-notifications.md`, `ZK-016`).

use super::*;

use ambre_core::id::{PushSubscription, Session};
use ambre_core::{Count, Members, NotifyLevel};

/// The subscriptions one account keeps: one per browser of the user
/// (`ambre-spec-budgets.md` section 6). A new one past it replaces the
/// oldest, so a lost device ages out.
pub const SUBSCRIPTIONS_PER_ACCOUNT: i64 = 16;

/// Stores the subscription of a device under `user`, and answers its id
/// (`PUSH-003`). An endpoint another account held moves to `user`: the
/// browser signed in again. The row goes with its `session`, and an ended one
/// stores nothing (`PUSH-029`). The oldest rows past
/// [`SUBSCRIPTIONS_PER_ACCOUNT`] go, in the same transaction.
pub async fn subscribe_device(
    pool: &PgPool,
    user: &Id<User>,
    session: Option<&Id<Session>>,
    endpoint: &str,
) -> Result<Id<PushSubscription>, AppError> {
    let mut tx = pool.begin().await?;
    // The lock holds an end of the session until the row that goes with it is
    // written.
    if let Some(session) = session {
        let live: Option<i32> = sqlx::query_scalar(
            "SELECT 1 FROM sessions WHERE id = $1 AND user_id = $2 FOR KEY SHARE",
        )
        .bind(id_to_uuid(*session))
        .bind(id_to_uuid(*user))
        .fetch_optional(&mut *tx)
        .await?;
        live.ok_or(AppError::SessionEnded)?;
    }
    let id: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO push_subscriptions (id, user_id, endpoint, session_id) \
         VALUES ($1, $2, $3, $4) \
         ON CONFLICT (endpoint) DO UPDATE SET user_id = EXCLUDED.user_id, \
           session_id = EXCLUDED.session_id, created_at = now() \
         RETURNING id",
    )
    .bind(uuid::Uuid::now_v7())
    .bind(id_to_uuid(*user))
    .bind(endpoint)
    .bind(session.map(|id| id_to_uuid(*id)))
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query(
        "DELETE FROM push_subscriptions WHERE id IN ( \
             SELECT id FROM push_subscriptions WHERE user_id = $1 \
             ORDER BY created_at DESC, id DESC OFFSET $2)",
    )
    .bind(id_to_uuid(*user))
    .bind(SUBSCRIPTIONS_PER_ACCOUNT)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(uuid_row_to_id(id))
}

/// Removes a subscription of `user`: a sign-out (`PUSH-007`). Answers
/// whether a row went; a row of another account stays.
pub async fn unsubscribe_device(
    pool: &PgPool,
    user: &Id<User>,
    subscription: &Id<PushSubscription>,
) -> Result<bool, AppError> {
    let gone = sqlx::query("DELETE FROM push_subscriptions WHERE id = $1 AND user_id = $2")
        .bind(id_to_uuid(*subscription))
        .bind(id_to_uuid(*user))
        .execute(pool)
        .await?;
    Ok(gone.rows_affected() > 0)
}

/// Drops a subscription the push service refused (`PUSH-017`).
pub async fn drop_subscription(
    pool: &PgPool,
    subscription: &Id<PushSubscription>,
) -> Result<(), AppError> {
    sqlx::query("DELETE FROM push_subscriptions WHERE id = $1")
        .bind(id_to_uuid(*subscription))
        .execute(pool)
        .await?;
    Ok(())
}

/// Whether `subscription` belongs to `user`: a socket names only its own.
pub async fn owns_subscription(
    pool: &PgPool,
    user: &Id<User>,
    subscription: &Id<PushSubscription>,
) -> Result<bool, AppError> {
    let found: Option<i32> =
        sqlx::query_scalar("SELECT 1 FROM push_subscriptions WHERE id = $1 AND user_id = $2")
            .bind(id_to_uuid(*subscription))
            .bind(id_to_uuid(*user))
            .fetch_optional(pool)
            .await?;
    Ok(found.is_some())
}

/// Writes the relay's copy of the level `user` set on `channel`
/// (`PUSH-010`). The row of another channel is untouched (`PUSH-011`).
pub async fn set_push_level(
    pool: &PgPool,
    user: &Id<User>,
    channel: &Id<Channel>,
    level: NotifyLevel,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO push_levels (user_id, channel_id, level) VALUES ($1, $2, $3) \
         ON CONFLICT (user_id, channel_id) DO UPDATE SET level = EXCLUDED.level",
    )
    .bind(id_to_uuid(*user))
    .bind(id_to_uuid(*channel))
    .bind(level.as_str())
    .execute(pool)
    .await?;
    Ok(())
}

/// One device a message of a channel may wake: a subscription of a member
/// other than its sender, with the level that member set there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushTarget {
    pub subscription: Id<PushSubscription>,
    pub endpoint: String,
    pub member: Id<User>,
    /// The level the member set, `None` when they set none.
    pub level: Option<NotifyLevel>,
}

/// The devices of the members of `channel` other than `sender`, with the
/// members of the channel, which decide the default level (`PUSH-001`,
/// `PUSH-014`). Membership is the member rows of the channel's `meta`,
/// a pending member left out.
pub async fn push_targets(
    pool: &PgPool,
    channel: &Id<Channel>,
    sender: &Id<User>,
) -> Result<(Count<Members>, Vec<PushTarget>), AppError> {
    let members: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM channel_documents d \
         JOIN document_members m ON m.document_id = d.document_id AND NOT m.pending \
         WHERE d.channel_id = $1 AND d.kind = 'meta'",
    )
    .bind(id_to_uuid(*channel))
    .fetch_one(pool)
    .await?;
    let members = Count::<Members>::try_from(members)
        .map_err(|e| AppError::Internal(format!("member count: {e}")))?;
    let rows = sqlx::query(
        "SELECT s.id, s.endpoint, s.user_id, l.level \
         FROM channel_documents d \
         JOIN document_members m ON m.document_id = d.document_id AND NOT m.pending \
         JOIN push_subscriptions s ON s.user_id = m.user_id \
         LEFT JOIN push_levels l ON l.user_id = m.user_id AND l.channel_id = d.channel_id \
         WHERE d.channel_id = $1 AND d.kind = 'meta' AND m.user_id <> $2",
    )
    .bind(id_to_uuid(*channel))
    .bind(id_to_uuid(*sender))
    .fetch_all(pool)
    .await?;
    let targets = rows
        .iter()
        .map(|row| {
            let level: Option<String> = row.try_get("level")?;
            Ok(PushTarget {
                subscription: uuid_row_to_id(row.try_get::<uuid::Uuid, _>("id")?),
                endpoint: row.try_get("endpoint")?,
                member: uuid_row_to_id(row.try_get::<uuid::Uuid, _>("user_id")?),
                level: level.as_deref().and_then(NotifyLevel::parse),
            })
        })
        .collect::<Result<Vec<_>, sqlx::Error>>()?;
    Ok((members, targets))
}

/// The unit tests of this module, against the database tier.
#[cfg(test)]
#[path = "push_tests.rs"]
mod tests;
