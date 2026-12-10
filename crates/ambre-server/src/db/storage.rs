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
            bytes(100),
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
