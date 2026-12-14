use super::*;
use ambre_core::{Sec, TimeSpan};

async fn connect_redis() -> rustis::client::Client {
    // These tests run only under `--features db`, where the backing Redis is
    // expected up (`just services-up`). A missing connection is a broken test
    // environment, not a reason to silently pass, so fail loudly.
    crate::test_helpers::connect_test_redis()
        .await
        .expect("db-tier tests require a reachable Redis (REDIS_URL / just services-up)")
}

/// `SRV-123`, `SRV-125`: while the debt is mirrored, a delta and a presence
/// sample are refused. The delta takes no sequence number and consumes no
/// clock. Once the debt clears, the same clock is accepted at seq 1.
#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn a_frame_owed_a_rotation_takes_no_seq_and_no_clock() {
    let redis = connect_redis().await;
    let doc_id = Id::<Document>::mint();
    let pk_hex = &FixedBytes::<PublicKey>::from_array([0xa1; 32]);

    mirror_rotation_owed(&redis, &doc_id, RotationDebt::Owed)
        .await
        .unwrap();
    let refused =
        verify_clock_and_assign_seq(&redis, &doc_id, pk_hex, Seq::<DeltaAuthor>::new(1)).await;
    assert!(
        matches!(refused, Err(AppError::RotationOwed)),
        "{refused:?}"
    );
    let presence = doc_presence_update(
        &redis,
        &doc_id,
        pk_hex,
        &super::tests::sample(),
        TimeSpan::<Sec>::new(15),
    )
    .await;
    assert!(
        matches!(presence, Err(AppError::RotationOwed)),
        "{presence:?}"
    );
    let seq: usize = redis.exists(format!("doc:{{{doc_id}}}:seq")).await.unwrap();
    assert_eq!(seq, 0, "a refused frame takes no sequence number");

    mirror_rotation_owed(&redis, &doc_id, RotationDebt::Settled)
        .await
        .unwrap();
    let seq = verify_clock_and_assign_seq(&redis, &doc_id, pk_hex, Seq::<DeltaAuthor>::new(1))
        .await
        .expect("the same clock is accepted once the debt clears");
    assert_eq!(seq, ambre_core::Seq::<ambre_core::Relay>::new(1));

    let _ = redis
        .del(DocumentStateKeys::of(&doc_id).texts())
        .await
        .unwrap();
}

/// `SRV-114`, `SRV-115`: a lock waits for the pending deltas, then answers
/// the last delta number. A later delta is refused with the lock's code,
/// and takes no sequence number and consumes no clock.
#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn a_locked_segment_refuses_every_later_delta() {
    let redis = connect_redis().await;
    let doc_id = Id::<Document>::mint();
    let pk_hex = &FixedBytes::<PublicKey>::from_array([0xb1; 32]);
    let pending = format!("doc:{{{doc_id}}}:pending");

    for clock in 1..=2 {
        verify_clock_and_assign_seq(&redis, &doc_id, pk_hex, Seq::<DeltaAuthor>::new(clock))
            .await
            .expect("an open segment takes deltas");
    }
    let _: usize = redis.rpush(&pending, "entry").await.unwrap();
    assert_eq!(lock_segment(&redis, &doc_id).await.unwrap(), None);
    let locked: usize = redis
        .exists(DocKey::<Locked>::of(&doc_id).as_str())
        .await
        .unwrap();
    assert_eq!(locked, 0, "a pending delta holds the lock back");

    let _: usize = redis.del(&pending).await.unwrap();
    assert_eq!(
        lock_segment(&redis, &doc_id).await.unwrap(),
        Some(ambre_core::Seq::<ambre_core::Relay>::new(2))
    );
    let refused =
        verify_clock_and_assign_seq(&redis, &doc_id, pk_hex, Seq::<DeltaAuthor>::new(3)).await;
    assert!(
        matches!(refused, Err(AppError::SegmentLocked)),
        "{refused:?}"
    );
    let seq: Option<u64> = redis.get(format!("doc:{{{doc_id}}}:seq")).await.unwrap();
    assert_eq!(seq, Some(2), "a refused delta takes no sequence number");
    let clock: Option<u64> = redis
        .hget(DocKey::<Clocks>::of(&doc_id).as_str(), pk_hex.to_hex())
        .await
        .unwrap();
    assert_eq!(clock, Some(2), "a refused delta consumes no clock");

    let _ = redis
        .del(DocumentStateKeys::of(&doc_id).texts())
        .await
        .unwrap();
}

/// `SRV-147`: a rotation's lock takes no wait for a pending delta. It
/// answers the last delta number, and a later delta is refused.
#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn a_rotation_locks_a_segment_with_a_delta_still_pending() {
    let redis = connect_redis().await;
    let doc_id = Id::<Document>::mint();
    let pk_hex = &FixedBytes::<PublicKey>::from_array([0xd1; 32]);
    assert_eq!(
        lock_segment_now(&redis, &doc_id).await.unwrap(),
        ambre_core::Seq::<ambre_core::Relay>::new(0)
    );
    let _ = redis
        .del(DocumentStateKeys::of(&doc_id).texts())
        .await
        .unwrap();

    for clock in 1..=2 {
        verify_clock_and_assign_seq(&redis, &doc_id, pk_hex, Seq::<DeltaAuthor>::new(clock))
            .await
            .expect("an open segment takes deltas");
    }
    let _: usize = redis
        .rpush(format!("doc:{{{doc_id}}}:pending"), "entry")
        .await
        .unwrap();
    assert_eq!(
        lock_segment_now(&redis, &doc_id).await.unwrap(),
        ambre_core::Seq::<ambre_core::Relay>::new(2)
    );
    let refused =
        verify_clock_and_assign_seq(&redis, &doc_id, pk_hex, Seq::<DeltaAuthor>::new(3)).await;
    assert!(
        matches!(refused, Err(AppError::SegmentLocked)),
        "{refused:?}"
    );

    let _ = redis
        .del(DocumentStateKeys::of(&doc_id).texts())
        .await
        .unwrap();
}

/// `SRV-211`: the seal of folded amendments waits for the pending deltas,
/// and holds back when a delta came past the fold. Once sealed, a later
/// delta is refused.
#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn a_fold_seals_only_the_amendments_it_holds() {
    let redis = connect_redis().await;
    let doc_id = Id::<Document>::mint();
    let pk_hex = &FixedBytes::<PublicKey>::from_array([0xc1; 32]);
    let pending = format!("doc:{{{doc_id}}}:pending");

    for clock in 1..=2 {
        verify_clock_and_assign_seq(&redis, &doc_id, pk_hex, Seq::<DeltaAuthor>::new(clock))
            .await
            .expect("amendments take deltas");
    }
    assert!(
        !seal_folded(
            &redis,
            &doc_id,
            ambre_core::Seq::<ambre_core::Relay>::new(1)
        )
        .await
        .unwrap(),
        "a delta came past the fold"
    );
    let _: usize = redis.rpush(&pending, "entry").await.unwrap();
    assert!(
        !seal_folded(
            &redis,
            &doc_id,
            ambre_core::Seq::<ambre_core::Relay>::new(2)
        )
        .await
        .unwrap(),
        "a delta waits to be flushed"
    );
    let locked: usize = redis
        .exists(DocKey::<Locked>::of(&doc_id).as_str())
        .await
        .unwrap();
    assert_eq!(locked, 0, "a refused seal locks nothing");

    let _: usize = redis.del(&pending).await.unwrap();
    assert!(
        seal_folded(
            &redis,
            &doc_id,
            ambre_core::Seq::<ambre_core::Relay>::new(2)
        )
        .await
        .unwrap()
    );
    let refused =
        verify_clock_and_assign_seq(&redis, &doc_id, pk_hex, Seq::<DeltaAuthor>::new(3)).await;
    assert!(
        matches!(refused, Err(AppError::SegmentLocked)),
        "{refused:?}"
    );

    let _ = redis
        .del(DocumentStateKeys::of(&doc_id).texts())
        .await
        .unwrap();
}

#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn first_update_succeeds() {
    let redis = connect_redis().await;
    let doc_id = Id::<Document>::mint();
    let pk_hex = &FixedBytes::<PublicKey>::from_array([0xab; 32]);

    let seq = verify_clock_and_assign_seq(&redis, &doc_id, pk_hex, Seq::<DeltaAuthor>::new(1))
        .await
        .expect("first update should succeed");
    assert_eq!(seq, ambre_core::Seq::<ambre_core::Relay>::new(1));

    let _ = redis
        .del([
            DocKey::<Clocks>::of(&doc_id).as_str(),
            DocKey::<SeqCounter>::of(&doc_id).as_str(),
        ])
        .await
        .unwrap();
}

#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn sequential_clock_succeeds() {
    let redis = connect_redis().await;
    let doc_id = Id::<Document>::mint();
    let pk = &FixedBytes::<PublicKey>::from_array([0xde; 32]);

    let s1 = verify_clock_and_assign_seq(&redis, &doc_id, pk, Seq::<DeltaAuthor>::new(1))
        .await
        .unwrap();
    let s2 = verify_clock_and_assign_seq(&redis, &doc_id, pk, Seq::<DeltaAuthor>::new(2))
        .await
        .unwrap();
    let s3 = verify_clock_and_assign_seq(&redis, &doc_id, pk, Seq::<DeltaAuthor>::new(3))
        .await
        .unwrap();
    assert_eq!(s1, ambre_core::Seq::<ambre_core::Relay>::new(1));
    assert_eq!(s2, ambre_core::Seq::<ambre_core::Relay>::new(2));
    assert_eq!(s3, ambre_core::Seq::<ambre_core::Relay>::new(3));

    let _ = redis
        .del([
            DocKey::<Clocks>::of(&doc_id).as_str(),
            DocKey::<SeqCounter>::of(&doc_id).as_str(),
        ])
        .await
        .unwrap();
}

#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn clock_mismatch_rejected() {
    let redis = connect_redis().await;
    let doc_id = Id::<Document>::mint();
    let pk = &FixedBytes::<PublicKey>::from_array([0x11; 32]);

    verify_clock_and_assign_seq(&redis, &doc_id, pk, Seq::<DeltaAuthor>::new(1))
        .await
        .unwrap();
    let err = verify_clock_and_assign_seq(&redis, &doc_id, pk, Seq::<DeltaAuthor>::new(3))
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            AppError::ClockMismatch {
                expected,
                got
            } if expected.get() == 2 && got.get() == 3
        ),
        "{err:?}"
    );

    let _ = redis
        .del([
            DocKey::<Clocks>::of(&doc_id).as_str(),
            DocKey::<SeqCounter>::of(&doc_id).as_str(),
        ])
        .await
        .unwrap();
}

#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn duplicate_clock_rejected() {
    let redis = connect_redis().await;
    let doc_id = Id::<Document>::mint();
    let pk = &FixedBytes::<PublicKey>::from_array([0x22; 32]);

    verify_clock_and_assign_seq(&redis, &doc_id, pk, Seq::<DeltaAuthor>::new(1))
        .await
        .unwrap();
    let err = verify_clock_and_assign_seq(&redis, &doc_id, pk, Seq::<DeltaAuthor>::new(1))
        .await
        .unwrap_err();
    assert!(
        matches!(
            err,
            AppError::ClockMismatch {
                expected,
                got
            } if expected.get() == 2 && got.get() == 1
        ),
        "{err:?}"
    );

    let _ = redis
        .del([
            DocKey::<Clocks>::of(&doc_id).as_str(),
            DocKey::<SeqCounter>::of(&doc_id).as_str(),
        ])
        .await
        .unwrap();
}

#[tokio::test]
#[cfg_attr(not(feature = "db"), ignore = "needs redis; run with --features db")]
async fn independent_clients_have_independent_clocks() {
    let redis = connect_redis().await;
    let doc_id = Id::<Document>::mint();
    let pk_a = &FixedBytes::<PublicKey>::from_array([0xaa; 32]);
    let pk_b = &FixedBytes::<PublicKey>::from_array([0xbb; 32]);

    let s_a = verify_clock_and_assign_seq(&redis, &doc_id, pk_a, Seq::<DeltaAuthor>::new(1))
        .await
        .unwrap();
    let s_b = verify_clock_and_assign_seq(&redis, &doc_id, pk_b, Seq::<DeltaAuthor>::new(1))
        .await
        .unwrap();
    let s_a2 = verify_clock_and_assign_seq(&redis, &doc_id, pk_a, Seq::<DeltaAuthor>::new(2))
        .await
        .unwrap();

    assert_eq!(s_a, ambre_core::Seq::<ambre_core::Relay>::new(1));
    assert_eq!(s_b, ambre_core::Seq::<ambre_core::Relay>::new(2));
    assert_eq!(s_a2, ambre_core::Seq::<ambre_core::Relay>::new(3));

    let _ = redis
        .del([
            DocKey::<Clocks>::of(&doc_id).as_str(),
            DocKey::<SeqCounter>::of(&doc_id).as_str(),
        ])
        .await
        .unwrap();
}

#[test]
fn lua_script_contains_key_validation() {
    assert!(CLOCK_AND_SEQ_LUA.contains("CLOCK_MISMATCH"));
    assert!(CLOCK_AND_SEQ_LUA.contains("HGET"));
    assert!(CLOCK_AND_SEQ_LUA.contains("INCR"));
    assert!(CLOCK_AND_SEQ_LUA.contains("+ 1"));
    assert!(CLOCK_AND_SEQ_LUA.contains("HSET"));
}
