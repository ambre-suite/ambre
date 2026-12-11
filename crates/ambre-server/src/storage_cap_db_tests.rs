use super::*;
use crate::state::Config;
use crate::test_helpers::{create_test_document, create_test_user, test_app_state};
use std::sync::Arc;

fn bytes(n: u64) -> Count<Octets> {
    Count::<Octets>::new(n)
}

/// The state of the tests, under `cap`.
async fn state_capped(pool: sqlx::PgPool, cap: StorageCap) -> Arc<AppState> {
    let mut state = test_app_state(pool).await;
    let config = Config {
        storage_cap: cap,
        ..(*state.config).clone()
    };
    Arc::get_mut(&mut state).expect("one owner").config = Arc::new(config);
    state
}

/// Fills the owner of `document` with `n` bytes of one delta.
async fn fill(state: &AppState, document: &Id<Document>, n: u64) {
    db::insert_update(
        &state.db,
        &db::NewUpdate {
            document_id: document,
            author_pubkey: &ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array([6u8; 32]),
            snapshot_id: &Id::<ambre_core::id::Snapshot>::mint(),
            clock: ambre_protocol::messages::Seq::<ambre_protocol::messages::DeltaAuthor>::new(1),
            seq: ambre_core::Seq::<ambre_core::Relay>::new(1),
        },
        &ambre_core::ObjectKey::new("updates/fill".to_owned()),
        bytes(n),
    )
    .await
    .unwrap();
}

/// `SRV-385`: with no cap, a write of any size passes, and the register
/// is never read: a closed pool would fail the read.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn an_unset_cap_reads_nothing_and_refuses_nothing(pool: sqlx::PgPool) {
    let state = state_capped(pool.clone(), StorageCap::Unset).await;
    pool.close().await;
    let document = Id::<Document>::mint();
    assert!(
        admit_write(&state, &document, bytes(u64::MAX))
            .await
            .is_ok()
    );
    let mut counts = StoredCounts::default();
    assert!(
        counts
            .admit(&state, document, bytes(u64::MAX))
            .await
            .is_ok()
    );
}

/// `SRV-384`: a write to a document is refused when it takes the owner
/// past the cap. A socket adds the deltas it admits to the count it holds,
/// so a burst inside one read is refused once it passes the cap.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_write_past_the_cap_of_the_owner_is_refused(pool: sqlx::PgPool) {
    let state = state_capped(pool.clone(), StorageCap::Bytes(bytes(1000))).await;
    let owner = create_test_user(&pool, "owner@ambre.app").await;
    let document = create_test_document(&pool, owner, "prose").await;
    fill(&state, &document, 900).await;

    assert!(admit_write(&state, &document, bytes(100)).await.is_ok());
    assert!(matches!(
        admit_write(&state, &document, bytes(101)).await,
        Err(AppError::StorageFull)
    ));

    let mut counts = StoredCounts::default();
    assert!(counts.admit(&state, document, bytes(60)).await.is_ok());
    assert!(matches!(
        counts.admit(&state, document, bytes(60)).await,
        Err(AppError::StorageFull)
    ));
    assert!(counts.admit(&state, document, bytes(40)).await.is_ok());
}

/// `SRV-386`: a cap lowered below the bytes an account holds deletes
/// nothing. Each write that adds to the account is refused, and the
/// count it holds is the same after the refusal.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_cap_lowered_below_an_account_refuses_and_deletes_nothing(pool: sqlx::PgPool) {
    let state = state_capped(pool.clone(), StorageCap::Bytes(bytes(1000))).await;
    let owner = create_test_user(&pool, "owner@ambre.app").await;
    let document = create_test_document(&pool, owner, "prose").await;
    fill(&state, &document, 2000).await;

    assert!(matches!(
        admit_write(&state, &document, bytes(1)).await,
        Err(AppError::StorageFull)
    ));
    let mut counts = StoredCounts::default();
    assert!(matches!(
        counts.admit(&state, document, bytes(1)).await,
        Err(AppError::StorageFull)
    ));
    assert_eq!(
        db::stored_bytes_of_owner(&state.db, &document)
            .await
            .unwrap(),
        bytes(2000)
    );
}

/// `SRV-390`, `SRV-391`: two blobs carry no size: a snapshot recorded
/// with no cap, and a delta object from before the sizes. Both count
/// zero, so a write up to the cap passes. The measure of a start under the cap then reads each object,
/// and the count holds every byte.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_start_under_a_cap_measures_each_blob_no_write_sized(pool: sqlx::PgPool) {
    let stub = crate::test_helpers::S3Stub::spawn([]).await;
    let base = state_capped(pool.clone(), StorageCap::Bytes(bytes(1000))).await;
    let state =
        crate::test_helpers::with_s3(&base, crate::test_helpers::offline_s3(Some(&stub.endpoint)));
    let owner = create_test_user(&pool, "owner@ambre.app").await;
    let document = create_test_document(&pool, owner, "prose").await;
    let snapshot = ambre_core::ObjectKey::new("snapshots/old".to_owned());
    db::create_snapshot(
        &pool,
        &document,
        Id::<ambre_core::id::Snapshot>::mint(),
        &ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array([6u8; 32]),
        &snapshot,
        ambre_core::Seq::<ambre_core::Relay>::new(0),
        None,
    )
    .await
    .unwrap();
    stub.put_sized(snapshot.as_str().to_owned(), 300);
    fill(&state, &document, 50).await;
    sqlx::query("UPDATE updates SET size_bytes = NULL")
        .execute(&pool)
        .await
        .unwrap();
    stub.put_sized("updates/fill".to_owned(), 50);

    assert_eq!(
        db::stored_bytes_of_owner(&pool, &document).await.unwrap(),
        bytes(0)
    );
    assert!(admit_write(&state, &document, bytes(1000)).await.is_ok());

    measure_unsized(Arc::clone(&state)).await;

    assert_eq!(
        db::stored_bytes_of_owner(&pool, &document).await.unwrap(),
        bytes(350)
    );
    assert!(matches!(
        admit_write(&state, &document, bytes(651)).await,
        Err(AppError::StorageFull)
    ));
}
