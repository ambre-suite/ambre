// ambre-server/src/db/sessions.rs
// The sessions of an account: one row per sign-in on one device
// (`ambre-spec-session.md` section 3).

use super::*;
use ambre_core::id::Session;
use ambre_core::{Encoded, Instant, Relayed, SealedDevice, Sec, TimeSpan};

/// The most sessions one list answers, the latest used first. "End all the
/// others" ends each one, listed or not.
const SESSIONS_LISTED: i64 = 100;

/// One session of the caller, as the list names it (`SRV-465`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRow {
    pub id: Id<Session>,
    /// The sealed browser and system, `None` until the device names itself.
    pub name: Option<Encoded<SealedDevice>>,
    /// The hour of the sign-in, `None` for a session older than the list.
    pub signed_in_at: Option<Instant<Relayed>>,
    /// The hour of the last renewal.
    pub last_used_at: Instant<Relayed>,
}

/// What a request about the sessions of its caller found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Caller<T> {
    /// The session of the caller is live, and this is the answer.
    Live(T),
    /// Another device ended the session of the caller first.
    Ended,
}

/// When a new session counts as signed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignedIn {
    /// At this instant.
    Now,
    /// Before the relay kept sessions, at a time it never stored.
    Unknown,
}

/// Opens a session of `user` (`SRV-465`).
pub async fn open_session(
    pool: &PgPool,
    user: &Id<User>,
    signed_in: SignedIn,
) -> Result<Id<Session>, AppError> {
    // Drawn at random: the id must not carry the instant the row cuts.
    let id = uuid::Uuid::new_v4();
    sqlx::query(
        "INSERT INTO sessions (id, user_id, signed_in_at, last_used_at) \
         VALUES ($1, $2, CASE WHEN $3 THEN date_trunc('hour', now()) END, date_trunc('hour', now()))",
    )
    .bind(id)
    .bind(id_to_uuid(*user))
    .bind(signed_in == SignedIn::Now)
    .execute(pool)
    .await
    .map_err(|e| match e.into() {
        // The session is of the account itself, which the caller proved.
        AppError::NotFound { .. } => AppError::AccountDeleted,
        e => e,
    })?;
    Ok(uuid_row_to_id(id))
}

/// Notes a use of `session`, and answers whether it is still live. The row is
/// written once an hour at most.
pub async fn use_session(
    pool: &PgPool,
    user: &Id<User>,
    session: &Id<Session>,
) -> Result<bool, AppError> {
    let live: bool = sqlx::query_scalar(
        "WITH used AS (UPDATE sessions SET last_used_at = date_trunc('hour', now()) \
           WHERE id = $1 AND user_id = $2 AND last_used_at < date_trunc('hour', now())) \
         SELECT EXISTS (SELECT 1 FROM sessions WHERE id = $1 AND user_id = $2)",
    )
    .bind(id_to_uuid(*session))
    .bind(id_to_uuid(*user))
    .fetch_one(pool)
    .await?;
    Ok(live)
}

/// Whether `session` is a live session of `user`.
pub async fn session_is_live(
    pool: &PgPool,
    user: &Id<User>,
    session: &Id<Session>,
) -> Result<bool, AppError> {
    let live =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM sessions WHERE id = $1 AND user_id = $2)")
            .bind(id_to_uuid(*session))
            .bind(id_to_uuid(*user))
            .fetch_one(pool)
            .await?;
    Ok(live)
}

/// The sessions of `user` used within `lifetime`, the latest first. An older
/// one holds no refresh token that lives, so it is no open session.
pub async fn list_sessions(
    pool: &PgPool,
    user: &Id<User>,
    caller: &Id<Session>,
    lifetime: TimeSpan<Sec>,
) -> Result<Vec<SessionRow>, AppError> {
    let rows = sqlx::query(
        "SELECT id, name_sealed, signed_in_at, last_used_at FROM sessions \
         WHERE user_id = $1 AND last_used_at >= now() - make_interval(secs => $2) - interval '1 hour' \
         ORDER BY id = $4 DESC, last_used_at DESC, signed_in_at DESC NULLS LAST, id LIMIT $3",
    )
    .bind(id_to_uuid(*user))
    .bind(lifetime.get() as f64)
    .bind(SESSIONS_LISTED)
    .bind(id_to_uuid(*caller))
    .fetch_all(pool)
    .await?;
    rows.iter()
        .map(|row| {
            Ok(SessionRow {
                id: uuid_row_to_id(row.try_get::<uuid::Uuid, _>("id")?),
                name: row
                    .try_get::<Option<Vec<u8>>, _>("name_sealed")?
                    .map(Encoded::new),
                signed_in_at: row
                    .try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("signed_in_at")?
                    .map(super::documents::relayed_at)
                    .transpose()?,
                last_used_at: super::documents::relayed_at(row.try_get("last_used_at")?)?,
            })
        })
        .collect()
}

/// Stores the sealed name of `session`. Answers whether the session is live.
pub async fn name_session(
    pool: &PgPool,
    user: &Id<User>,
    session: &Id<Session>,
    name: &Encoded<SealedDevice>,
) -> Result<bool, AppError> {
    let named = sqlx::query("UPDATE sessions SET name_sealed = $3 WHERE id = $1 AND user_id = $2")
        .bind(id_to_uuid(*session))
        .bind(id_to_uuid(*user))
        .bind(name.as_bytes())
        .execute(pool)
        .await?;
    Ok(named.rows_affected() > 0)
}

/// Locks every session of `user`, in one order, and answers whether `caller`
/// is among them. Two devices that end each other at once run one after the
/// other: the second finds its own session gone and ends nothing (`SRV-470`).
async fn lock_sessions(
    tx: &mut sqlx::PgConnection,
    user: &Id<User>,
    caller: &Id<Session>,
) -> Result<bool, AppError> {
    let held: Vec<uuid::Uuid> =
        sqlx::query_scalar("SELECT id FROM sessions WHERE user_id = $1 ORDER BY id FOR UPDATE")
            .bind(id_to_uuid(*user))
            .fetch_all(tx)
            .await?;
    Ok(held.contains(&id_to_uuid(*caller)))
}

/// Ends `target`, a session of `user`, for the live session `caller`. Answers
/// whether there was one to end. Its push subscription goes with the row.
pub async fn end_session(
    pool: &PgPool,
    user: &Id<User>,
    caller: &Id<Session>,
    target: &Id<Session>,
) -> Result<Caller<bool>, AppError> {
    let mut tx = pool.begin().await?;
    if !lock_sessions(&mut tx, user, caller).await? {
        return Ok(Caller::Ended);
    }
    let gone = sqlx::query("DELETE FROM sessions WHERE id = $1 AND user_id = $2")
        .bind(id_to_uuid(*target))
        .bind(id_to_uuid(*user))
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Caller::Live(gone.rows_affected() > 0))
}

/// Ends every session of `user` but the live session `caller`, and answers
/// those it ended. A push subscription that names no session goes too: it
/// belongs to a device no list can show (`SRV-471`).
pub async fn end_other_sessions(
    pool: &PgPool,
    user: &Id<User>,
    caller: &Id<Session>,
) -> Result<Caller<Vec<Id<Session>>>, AppError> {
    let mut tx = pool.begin().await?;
    if !lock_sessions(&mut tx, user, caller).await? {
        return Ok(Caller::Ended);
    }
    let gone: Vec<uuid::Uuid> =
        sqlx::query_scalar("DELETE FROM sessions WHERE user_id = $1 AND id <> $2 RETURNING id")
            .bind(id_to_uuid(*user))
            .bind(id_to_uuid(*caller))
            .fetch_all(&mut *tx)
            .await?;
    sqlx::query("DELETE FROM push_subscriptions WHERE user_id = $1 AND session_id IS NULL")
        .bind(id_to_uuid(*user))
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Caller::Live(gone.into_iter().map(uuid_row_to_id).collect()))
}

/// Deletes `session` of `user` with no other condition: its own sign-out.
pub async fn close_session(
    pool: &PgPool,
    user: &Id<User>,
    session: &Id<Session>,
) -> Result<(), AppError> {
    sqlx::query("DELETE FROM sessions WHERE id = $1 AND user_id = $2")
        .bind(id_to_uuid(*session))
        .bind(id_to_uuid(*user))
        .execute(pool)
        .await?;
    Ok(())
}

/// Deletes the sessions no refresh token of `lifetime` can still renew. A row
/// is cut to the hour, so it waits one hour more.
pub async fn purge_sessions(pool: &PgPool, lifetime: TimeSpan<Sec>) -> Result<(), AppError> {
    sqlx::query(
        "DELETE FROM sessions \
         WHERE last_used_at < now() - make_interval(secs => $1) - interval '1 hour'",
    )
    .bind(lifetime.get() as f64)
    .execute(pool)
    .await?;
    Ok(())
}
