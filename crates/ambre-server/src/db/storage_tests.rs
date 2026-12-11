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
            clock: ambre_protocol::messages::Seq::<ambre_protocol::messages::DeltaAuthor>::new(1),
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
