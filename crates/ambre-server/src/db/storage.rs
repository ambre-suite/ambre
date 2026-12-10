//! The bytes the storage cap counts for an account (`SRV-383`).

use super::*;
use ambre_core::StoredAsI64 as _;

/// The sum the cap counts over `owned`, a set of document ids: the snapshots,
/// the deltas and the media of each. A Murmure document is a document like
/// any other, so the attachments of a channel count for its owner.
const STORED_BYTES: &str = "\
    COALESCE((SELECT SUM(size_bytes) FROM snapshots WHERE document_id IN (SELECT id FROM owned)), 0) \
  + COALESCE((SELECT SUM(size_bytes) FROM updates WHERE document_id IN (SELECT id FROM owned)), 0) \
  + COALESCE((SELECT SUM(size_bytes) FROM media WHERE document_id IN (SELECT id FROM owned)), 0)";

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
    let sql = format!(
        "WITH owned AS (SELECT id FROM documents WHERE owner_id = $1) \
         SELECT ({STORED_BYTES})::BIGINT"
    );
    let bytes: i64 = sqlx::query_scalar(&sql)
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
    let sql = format!(
        "WITH owned AS (SELECT d.id FROM documents d \
             JOIN documents o ON o.owner_id = d.owner_id WHERE o.id = $1) \
         SELECT ({STORED_BYTES})::BIGINT"
    );
    let bytes: i64 = sqlx::query_scalar(&sql)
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_helpers::{create_test_document, create_test_user};

    fn bytes(n: u64) -> ambre_core::Count<ambre_core::Octets> {
        ambre_core::Count::<ambre_core::Octets>::new(n)
    }

    /// `SRV-383`: the cap counts the snapshots, the deltas and the media of
    /// every document an account owns, a Murmure document included. A
    /// document another account owns adds nothing.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn the_cap_counts_every_blob_of_every_document_an_account_owns(pool: PgPool) {
        let alice = create_test_user(&pool, "alice@ambre.app").await;
        let bob = create_test_user(&pool, "bob@ambre.app").await;
        let prose = create_test_document(&pool, alice, "prose").await;
        let channel = create_test_document(&pool, alice, "murmure").await;
        let foreign = create_test_document(&pool, bob, "trame").await;
        let author = FixedBytes::<ambre_core::PublicKey>::from_array([6u8; 32]);

        create_snapshot(
            &pool,
            &prose,
            Id::<Snapshot>::mint(),
            &author,
            &ambre_core::ObjectKey::new("snapshots/a".to_owned()),
            ambre_core::Seq::<ambre_core::Relay>::new(0),
            Some(bytes(100)),
        )
        .await
        .unwrap();
        insert_update(
            &pool,
            &NewUpdate {
                document_id: &prose,
                author_pubkey: &author,
                snapshot_id: &Id::<Snapshot>::mint(),
                clock: ambre_protocol::messages::Seq::<ambre_protocol::messages::DeltaAuthor>::new(
                    1,
                ),
                seq: ambre_core::Seq::<ambre_core::Relay>::new(1),
            },
            &ambre_core::ObjectKey::new("updates/1".to_owned()),
            bytes(20),
        )
        .await
        .unwrap();
        let hash = |c: char| {
            ambre_core::Validated::<ambre_core::ContentHash>::parse(c.to_string().repeat(64))
                .expect("a hash")
        };
        insert_media(
            &pool,
            &channel,
            &alice,
            &hash('a'),
            bytes(300),
            &ambre_core::ObjectKey::new("media/a".to_owned()),
        )
        .await
        .unwrap();
        insert_media(
            &pool,
            &foreign,
            &bob,
            &hash('b'),
            bytes(5000),
            &ambre_core::ObjectKey::new("media/b".to_owned()),
        )
        .await
        .unwrap();

        assert_eq!(
            stored_bytes_of_owner(&pool, &prose).await.unwrap(),
            bytes(420)
        );
        assert_eq!(
            stored_bytes_of_owner(&pool, &channel).await.unwrap(),
            bytes(420)
        );
        assert_eq!(
            stored_bytes_of_owner(&pool, &foreign).await.unwrap(),
            bytes(5000)
        );
        assert_eq!(
            stored_bytes_of_owner(&pool, &Id::<Document>::mint())
                .await
                .unwrap(),
            bytes(0)
        );
    }
}
