//! The retention record and the documents it expires (`SRV-387`, `SRV-388`).

use super::*;
use ambre_core::StoredAsI64 as _;
use ambre_core::{Instant, Sec, TimeSpan, UnixSec};

/// Records `span` as the retention of the instance, taken at `now`, unless
/// the record already holds that span: a restart moves no time.
///
/// # Errors
///
/// [`AppError::Database`] when the register cannot be written.
pub async fn record_retention(
    pool: &PgPool,
    span: TimeSpan<Sec>,
    now: Instant<UnixSec>,
) -> Result<(), AppError> {
    sqlx::query(
        "INSERT INTO instance_retention (retention_secs, set_at) VALUES ($1, $2) \
         ON CONFLICT (singleton) DO UPDATE \
           SET retention_secs = EXCLUDED.retention_secs, set_at = EXCLUDED.set_at \
           WHERE instance_retention.retention_secs <> EXCLUDED.retention_secs",
    )
    .bind(i64::try_from(span.get()).unwrap_or(i64::MAX))
    .bind(now.to_i64_saturating())
    .execute(pool)
    .await?;
    Ok(())
}

/// Clears the retention record: the instance keeps every document.
///
/// # Errors
///
/// [`AppError::Database`] when the register cannot be written.
pub async fn clear_retention(pool: &PgPool) -> Result<(), AppError> {
    sqlx::query("DELETE FROM instance_retention")
        .execute(pool)
        .await?;
    Ok(())
}

/// When the retention took its value, or `None` with no record.
///
/// # Errors
///
/// [`AppError::Database`] when the register cannot be read.
pub async fn retention_set_at(pool: &PgPool) -> Result<Option<Instant<UnixSec>>, AppError> {
    let set_at: Option<i64> = sqlx::query_scalar("SELECT set_at FROM instance_retention")
        .fetch_optional(pool)
        .await?;
    Ok(set_at.map(Instant::<UnixSec>::from_i64))
}

/// The Prose, Trame and Toile documents created before `cutoff` that no
/// delete marks yet, the oldest first, at most `limit` (`SRV-387`). A
/// settings document, a space, a `meta` and a channel never expire
/// (`SRV-382`). Their kind is none of the three. A document of a channel is
/// left out whatever its kind.
///
/// # Errors
///
/// [`AppError::Database`] when the register cannot be read.
pub async fn expired_documents(
    pool: &PgPool,
    cutoff: ambre_core::Instant<ambre_core::UnixSec>,
    limit: ambre_core::Bounded<crate::db::QueryLimit>,
) -> Result<Vec<Id<Document>>, AppError> {
    let rows: Vec<uuid::Uuid> = sqlx::query_scalar(
        "SELECT d.id FROM documents d \
         WHERE d.doc_type IN ('prose', 'trame', 'toile') \
           AND d.created_at < to_timestamp($1) \
           AND NOT EXISTS (SELECT 1 FROM document_deletions x WHERE x.document_id = d.id) \
           AND NOT EXISTS (SELECT 1 FROM channel_documents c WHERE c.document_id = d.id) \
           AND NOT EXISTS (SELECT 1 FROM users u WHERE u.settings_document = d.id) \
         ORDER BY d.created_at LIMIT $2",
    )
    .bind(cutoff.to_i64_saturating())
    .bind(i64::from(limit.get()))
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(uuid_row_to_id).collect())
}
