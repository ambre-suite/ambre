//! The state of a document in the trash, and the marks of its erasure
//! (`SRV-453`, `SRV-457` to `SRV-459`).

use super::*;
use ambre_core::StoredAsI64 as _;
use ambre_core::flag::Flag as _;
use ambre_core::{Instant, UnixSec};

/// Puts `document` in the trash. A second delete keeps the first date, so it
/// grants no new delay.
///
/// # Errors
///
/// [`AppError::Database`] when the register cannot be written.
pub async fn trash_document(pool: &PgPool, document: &Id<Document>) -> Result<(), AppError> {
    sqlx::query("UPDATE documents SET trashed_at = now() WHERE id = $1 AND trashed_at IS NULL")
        .bind(id_to_uuid(*document))
        .execute(pool)
        .await?;
    Ok(())
}

/// What became of a restore.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restore {
    /// The document is live, now or since an earlier restore whose answer
    /// was lost.
    Live,
    /// The user owns no such document, or its erasure began.
    Absent,
}

/// Takes `document` out of the trash for `owner`. Every other column and row
/// is as the delete left it. A document whose erasure began never comes back.
/// The update takes the lock of the row that [`begin_erasure`] holds, so one
/// of the two runs first (`SRV-458`).
///
/// # Errors
///
/// [`AppError::Database`] when the register cannot be written.
pub async fn restore_document(
    pool: &PgPool,
    document: &Id<Document>,
    owner: &Id<User>,
) -> Result<Restore, AppError> {
    let mut tx = pool.begin().await?;
    // The lock comes first, on its own: the mark is then read after the
    // erasure that held the lock committed it.
    sqlx::query("SELECT 1 FROM documents WHERE id = $1 FOR UPDATE")
        .bind(id_to_uuid(*document))
        .execute(&mut *tx)
        .await?;
    let done = sqlx::query(
        "UPDATE documents d SET trashed_at = NULL WHERE d.id = $1 \
           AND EXISTS (SELECT 1 FROM document_members m \
             WHERE m.document_id = d.id AND m.user_id = $2 AND m.role = 'owner') \
           AND NOT EXISTS (SELECT 1 FROM document_deletions x WHERE x.document_id = d.id)",
    )
    .bind(id_to_uuid(*document))
    .bind(id_to_uuid(*owner))
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(if done.rows_affected() == 0 {
        Restore::Absent
    } else {
        Restore::Live
    })
}

/// Which documents an erasure takes: of the trash, or among the drafts.
#[derive(Debug, Clone, Copy)]
pub enum Erasure {
    /// One document `owner` chose.
    One(Id<User>, Id<Document>),
    /// Every document in the trash of `owner`.
    All(Id<User>),
    /// Those deleted before the date, at most as many as the limit.
    Overdue(Instant<UnixSec>, ambre_core::Bounded<crate::db::QueryLimit>),
    /// One copy `owner` gave up in the making (`SRV-463`).
    Draft(Id<User>, Id<Document>),
    /// The copies begun before the date and never finished.
    Stale(Instant<UnixSec>, ambre_core::Bounded<crate::db::QueryLimit>),
}

/// Marks the delete of each document `erasure` takes, in one transaction, and
/// answers them. A document out of the trash is never taken, so an erasure
/// that meets a restore takes nothing (`SRV-458`). From the mark on, the pass
/// finishes what a failure stops (`SRV-165`).
///
/// # Errors
///
/// [`AppError::Database`] when the register cannot be written. No document is
/// marked then.
pub async fn begin_erasure(
    pool: &PgPool,
    erasure: Erasure,
    sweep_due: Instant<UnixSec>,
) -> Result<Vec<Id<Document>>, AppError> {
    let mut tx = pool.begin().await?;
    const OWNED: &str = "SELECT d.id FROM documents d \
         JOIN document_members m ON m.document_id = d.id \
         WHERE m.user_id = $1 AND m.role = 'owner' AND ($2::uuid IS NULL OR d.id = $2) \
           AND (d.draft_since IS NOT NULL) = $3 \
           AND (d.trashed_at IS NOT NULL OR d.draft_since IS NOT NULL) \
           AND NOT EXISTS (SELECT 1 FROM document_deletions x WHERE x.document_id = d.id) \
         ORDER BY d.id FOR UPDATE OF d";
    let owned = |owner: Id<User>, one: Option<Id<Document>>, draft: ambre_core::Draft| {
        sqlx::query_scalar(OWNED)
            .bind(id_to_uuid(owner))
            .bind(one.map(id_to_uuid))
            .bind(draft.as_bool())
    };
    let taken: Vec<uuid::Uuid> = match erasure {
        Erasure::One(owner, document) => owned(owner, Some(document), ambre_core::Draft::Whole),
        Erasure::All(owner) => owned(owner, None, ambre_core::Draft::Whole),
        Erasure::Draft(owner, document) => {
            owned(owner, Some(document), ambre_core::Draft::InTheMaking)
        }
        // Two relays run the pass at once: each takes the rows the other
        // does not hold.
        Erasure::Overdue(before, limit) => sqlx::query_scalar(
            "SELECT d.id FROM documents d WHERE d.trashed_at < to_timestamp($1) \
               AND NOT EXISTS (SELECT 1 FROM document_deletions x WHERE x.document_id = d.id) \
             ORDER BY d.trashed_at LIMIT $2 FOR UPDATE SKIP LOCKED",
        )
        .bind(before.to_i64_saturating())
        .bind(i64::from(limit.get())),
        Erasure::Stale(before, limit) => sqlx::query_scalar(
            "SELECT d.id FROM documents d WHERE d.draft_since < to_timestamp($1) \
               AND NOT EXISTS (SELECT 1 FROM document_deletions x WHERE x.document_id = d.id) \
             ORDER BY d.draft_since LIMIT $2 FOR UPDATE SKIP LOCKED",
        )
        .bind(before.to_i64_saturating())
        .bind(i64::from(limit.get())),
    }
    .fetch_all(&mut *tx)
    .await?;
    let taken: Vec<Id<Document>> = taken.into_iter().map(uuid_row_to_id).collect();
    super::documents::begin_deletions_in(&mut tx, &taken, sweep_due).await?;
    tx.commit().await?;
    Ok(taken)
}

/// Every user who holds a row of `document`, whom a delete, a restore and an
/// erasure tell (`SRV-455`).
///
/// # Errors
///
/// [`AppError::Database`] when the register cannot be read.
pub async fn members_of(pool: &PgPool, document: &Id<Document>) -> Result<Vec<Id<User>>, AppError> {
    let ids: Vec<uuid::Uuid> = sqlx::query_scalar(
        "SELECT user_id FROM document_members WHERE document_id = $1 ORDER BY user_id",
    )
    .bind(id_to_uuid(*document))
    .fetch_all(pool)
    .await?;
    Ok(ids.into_iter().map(uuid_row_to_id).collect())
}
