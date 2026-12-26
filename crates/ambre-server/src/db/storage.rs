//! The bytes the storage cap counts for an account (`SRV-383`).

use super::*;
use ambre_core::StoredAsI64 as _;

/// The sum the cap counts over the ids `$documents` selects: the snapshots,
/// the deltas and the media of each. A Murmure document is a document like
/// any other, so the attachments of a channel count for its owner. A
/// document in the trash still holds its blobs, so it counts (`SRV-460`).
///
/// A macro rather than a `const`, so `concat!` keeps each query `&'static`.
macro_rules! stored_bytes {
    ($documents:literal) => {
        concat!(
            "COALESCE((SELECT SUM(size_bytes) FROM snapshots WHERE document_id IN (",
            $documents,
            ")), 0) + COALESCE((SELECT SUM(size_bytes) FROM updates WHERE document_id IN (",
            $documents,
            ")), 0) + COALESCE((SELECT SUM(size_bytes) FROM media WHERE document_id IN (",
            $documents,
            ")), 0)"
        )
    };
}
pub(super) use stored_bytes;

/// The bytes the cap counts for `user`: every blob of every document that
/// `user` owns (`SRV-377`, `SRV-383`).
///
/// # Errors
///
/// [`AppError::Database`] when the register cannot be read.
pub async fn stored_bytes_of_user(
    pool: &PgPool,
    user: &Id<User>,
) -> Result<ambre_core::Count<ambre_core::Octets>, AppError> {
    let bytes: i64 = sqlx::query_scalar(concat!(
        "WITH owned AS (SELECT id FROM documents WHERE owner_id = $1) SELECT (",
        stored_bytes!("SELECT id FROM owned"),
        ")::BIGINT"
    ))
    .bind(id_to_uuid(*user))
    .fetch_one(pool)
    .await?;
    Ok(ambre_core::Count::<ambre_core::Octets>::from_i64(bytes))
}

/// The bytes the cap counts for the owner of `document`, the account a write
/// to `document` adds to (`SRV-384`). A document the register does not hold
/// owns nothing, and reads zero.
///
/// # Errors
///
/// [`AppError::Database`] when the register cannot be read.
pub async fn stored_bytes_of_owner(
    pool: &PgPool,
    document: &Id<Document>,
) -> Result<ambre_core::Count<ambre_core::Octets>, AppError> {
    let bytes: i64 = sqlx::query_scalar(concat!(
        "WITH owned AS (SELECT d.id FROM documents d \
             JOIN documents o ON o.owner_id = d.owner_id WHERE o.id = $1) SELECT (",
        stored_bytes!("SELECT id FROM owned"),
        ")::BIGINT"
    ))
    .bind(id_to_uuid(*document))
    .fetch_one(pool)
    .await?;
    Ok(ambre_core::Count::<ambre_core::Octets>::from_i64(bytes))
}

/// One blob whose size no write recorded, and the object that holds it.
pub enum Unsized {
    /// A snapshot recorded while no cap was set.
    Snapshot(Id<Snapshot>, ambre_core::ObjectKey),
    /// A batch of deltas moved before the sizes existed: the whole object
    /// counts once, on the first delta of the batch.
    Batch(ambre_core::ObjectKey),
    /// A delta in an object of its own, written before the sizes existed.
    Delta(
        Id<Document>,
        ambre_core::Seq<ambre_core::Relay>,
        ambre_core::ObjectKey,
    ),
}

/// Sizes every inline delta no write sized, then lists at most `limit`
/// blobs whose size only the head of their object gives (`SRV-390`).
///
/// # Errors
///
/// [`AppError::Database`] when the register cannot be read or written.
pub async fn unsized_blobs(
    pool: &PgPool,
    limit: ambre_core::Bounded<QueryLimit>,
) -> Result<Vec<Unsized>, AppError> {
    sqlx::query(
        "UPDATE updates SET size_bytes = COALESCE(octet_length(wire), 0) \
         WHERE size_bytes IS NULL AND (wire IS NOT NULL \
           OR (s3_key IS NULL AND batch_key IS NULL))",
    )
    .execute(pool)
    .await?;
    let limit = i64::from(limit.get());
    let snapshots: Vec<(uuid::Uuid, String)> =
        sqlx::query_as("SELECT id, s3_key FROM snapshots WHERE size_bytes IS NULL LIMIT $1")
            .bind(limit)
            .fetch_all(pool)
            .await?;
    let batches: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT batch_key FROM updates \
         WHERE size_bytes IS NULL AND batch_key IS NOT NULL LIMIT $1",
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;
    let deltas: Vec<(uuid::Uuid, i64, String)> = sqlx::query_as(
        "SELECT document_id, seq, s3_key FROM updates \
         WHERE size_bytes IS NULL AND batch_key IS NULL AND s3_key IS NOT NULL LIMIT $1",
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;
    Ok(snapshots
        .into_iter()
        .map(|(id, key)| Unsized::Snapshot(uuid_row_to_id(id), ambre_core::ObjectKey::new(key)))
        .chain(
            batches
                .into_iter()
                .map(|key| Unsized::Batch(ambre_core::ObjectKey::new(key))),
        )
        .map(Ok)
        .chain(deltas.into_iter().map(|(doc, seq, key)| {
            Ok(Unsized::Delta(
                uuid_row_to_id(doc),
                decode_seq(seq)?,
                ambre_core::ObjectKey::new(key),
            ))
        }))
        .collect::<Result<_, sqlx::Error>>()?)
}

/// Records `size` for the blob `blob` (`SRV-390`). A batch records it on its
/// first delta and zero on the others, so the object counts once.
///
/// # Errors
///
/// [`AppError::Database`] when the register cannot be written.
pub async fn record_size(
    pool: &PgPool,
    blob: &Unsized,
    size: ambre_core::Count<ambre_core::Octets>,
) -> Result<(), AppError> {
    let size = size.to_i64_saturating();
    match blob {
        Unsized::Snapshot(id, _) => {
            sqlx::query("UPDATE snapshots SET size_bytes = $2 WHERE id = $1")
                .bind(id_to_uuid(*id))
                .bind(size)
                .execute(pool)
                .await?;
        }
        Unsized::Batch(key) => {
            sqlx::query(
                "UPDATE updates u SET size_bytes = CASE WHEN u.seq = f.first THEN $2 ELSE 0 END \
                 FROM (SELECT MIN(seq) AS first FROM updates WHERE batch_key = $1) f \
                 WHERE u.batch_key = $1 AND u.size_bytes IS NULL",
            )
            .bind(key.as_str())
            .bind(size)
            .execute(pool)
            .await?;
        }
        Unsized::Delta(doc, seq, _) => {
            sqlx::query("UPDATE updates SET size_bytes = $3 WHERE document_id = $1 AND seq = $2")
                .bind(id_to_uuid(*doc))
                .bind(seq.to_i64_saturating())
                .bind(size)
                .execute(pool)
                .await?;
        }
    }
    Ok(())
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "storage_tests.rs"]
mod tests;
