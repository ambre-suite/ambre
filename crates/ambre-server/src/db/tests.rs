use super::*;
use ambre_core::Draft;

/// `SRV-238`: a count past 32 bits is refused when read, never truncated.
#[test]
fn a_member_count_past_u32_is_refused_not_truncated() {
    let fits = decode_member_count(i64::from(u32::MAX)).expect("the widest count fits");
    assert_eq!(fits.get(), u32::MAX);
    for count in [i64::from(u32::MAX) + 1, -1] {
        assert!(
            matches!(decode_member_count(count), Err(sqlx::Error::Decode(_))),
            "{count} must not decode"
        );
    }
}

/// A stored key id reads back at its own length, and at no other.
#[test]
fn a_stored_key_id_reads_at_its_own_length_only() {
    let id = decode_key_id(vec![9; 16]).expect("sixteen bytes");
    assert_eq!(id.as_array(), &[9; 16]);
    for len in [0, 15, 17] {
        assert!(
            matches!(decode_key_id(vec![9; len]), Err(sqlx::Error::Decode(_))),
            "{len} bytes must not decode"
        );
    }
}

/// `covered_seq` survives the insert and both read paths. This is the value a
/// client gates its post-open `RequestMissing` on, so a silent reset to 0
/// would resurrect the full-history replay.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn create_snapshot_roundtrips_covered_seq(pool: PgPool) {
    // A snapshot row needs an owning document, which needs an owner user (FKs).
    let user = create_user(
        &pool,
        &ambre_core::Email::from("snap@test.dev"),
        &ambre_core::Validated::<ambre_core::DisplayName>::parse("Snap").unwrap(),
        &ambre_core::Encoded::new([1u8; 32].to_vec()),
        &FixedBytes::<ambre_core::MasterKeySalt>::from_array([2u8; 32]),
        &FixedBytes::<ambre_core::PublicKey>::from_array([3u8; 32]),
        &FixedBytes::<ambre_core::ExchangePublicKey>::from_array([4u8; 32]),
    )
    .await
    .expect("create user");
    let owner = user.id;
    let (doc, insertion) = create_document(
        &pool,
        &owner,
        ambre_core::DocType::Trame,
        None,
        None,
        Draft::Whole,
    )
    .await
    .expect("create document");
    assert_eq!(insertion, Insertion::Inserted);
    let document_id = doc.id;

    let author = [5u8; 32];
    let sid = create_snapshot(
        &pool,
        &document_id,
        ambre_core::id::Id::<ambre_core::id::Snapshot>::mint(),
        &FixedBytes::<ambre_core::PublicKey>::from_array(author),
        &ambre_core::ObjectKey::from("s3/key/snap"),
        ambre_core::Seq::<ambre_core::Relay>::new(1500),
        None,
    )
    .await
    .expect("create snapshot");
    confirm_snapshot(
        &pool,
        &document_id,
        &sid,
        &crate::db::vouched_by(&FixedBytes::<ambre_core::PublicKey>::from_array([9u8; 32])),
    )
    .await
    .expect("confirm snapshot");

    // get_latest_snapshot (the open path's GET /snapshot) carries it.
    let latest = get_latest_snapshot(&pool, &document_id)
        .await
        .expect("query latest")
        .expect("snapshot exists");
    assert_eq!(latest.id, sid);
    assert_eq!(latest.s3_key, ambre_core::ObjectKey::from("s3/key/snap"));
    assert_eq!(
        latest.covered_seq,
        ambre_core::Seq::<ambre_core::Relay>::new(1500)
    );

    // get_snapshot (the download-url path) carries it too.
    let by_id = get_snapshot(&pool, &document_id, &sid)
        .await
        .expect("query by id")
        .expect("snapshot exists");
    assert_eq!(
        by_id.covered_seq,
        ambre_core::Seq::<ambre_core::Relay>::new(1500)
    );

    // IDOR regression guard: resolving the same snapshot id under a foreign
    // document must return None (never leak another document's blob).
    let other_doc = Id::<Document>::mint();
    let cross = get_snapshot(&pool, &other_doc, &sid)
        .await
        .expect("query by id under wrong doc");
    assert!(cross.is_none(), "snapshot must be scoped to its document");
}

/// F1: once a snapshot has folded in a prefix of the delta history, the
/// compaction pass must trim the superseded `updates` rows. The dropped
/// `updates.snapshot_id` FK no longer cascades them away, so without an
/// explicit purge the delta index grows without bound.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn purge_superseded_updates_trims_covered_deltas(pool: PgPool) {
    let user = create_user(
        &pool,
        &ambre_core::Email::from("purge@test.dev"),
        &ambre_core::Validated::<ambre_core::DisplayName>::parse("Purge").unwrap(),
        &ambre_core::Encoded::new([1u8; 32].to_vec()),
        &FixedBytes::<ambre_core::MasterKeySalt>::from_array([2u8; 32]),
        &FixedBytes::<ambre_core::PublicKey>::from_array([3u8; 32]),
        &FixedBytes::<ambre_core::ExchangePublicKey>::from_array([4u8; 32]),
    )
    .await
    .expect("create user");
    let owner = user.id;
    let (doc, _) = create_document(
        &pool,
        &owner,
        ambre_core::DocType::Prose,
        None,
        None,
        Draft::Whole,
    )
    .await
    .expect("create document");
    let document_id = doc.id;
    let author = [5u8; 32];
    let snap = Id::<Snapshot>::mint();

    // Ten deltas, seq (and clock) 1..=10.
    for seq in 1..=10i64 {
        insert_update(
            &pool,
            &NewUpdate {
                document_id: &document_id,
                author_pubkey: &FixedBytes::<ambre_core::PublicKey>::from_array(author),
                snapshot_id: &snap,
                clock: ambre_protocol::messages::Seq::<ambre_protocol::messages::DeltaAuthor>::new(
                    seq.unsigned_abs(),
                ),
                seq: ambre_core::Seq::<ambre_core::Relay>::new(seq.unsigned_abs()),
            },
            &ambre_core::ObjectKey::new(format!("k{seq}")),
            ambre_core::Count::<ambre_core::Octets>::new(0),
        )
        .await
        .expect("insert update");
    }
    // A snapshot folding in everything through seq 6, which another
    // member confirmed.
    let sid = create_snapshot(
        &pool,
        &document_id,
        ambre_core::id::Id::<ambre_core::id::Snapshot>::mint(),
        &FixedBytes::<ambre_core::PublicKey>::from_array(author),
        &ambre_core::ObjectKey::from("s3/snap"),
        ambre_core::Seq::<ambre_core::Relay>::new(6),
        None,
    )
    .await
    .expect("create snapshot");
    confirm_snapshot(
        &pool,
        &document_id,
        &sid,
        &crate::db::vouched_by(&FixedBytes::<ambre_core::PublicKey>::from_array([9u8; 32])),
    )
    .await
    .expect("confirm snapshot");

    let deleted = purge_superseded_updates(&pool).await.expect("purge");
    assert_eq!(
        deleted.rows.get(),
        6,
        "seq 1..=6 are covered by the snapshot and purged"
    );

    let remaining = get_updates_after(
        &pool,
        &document_id,
        ambre_core::Seq::<ambre_core::Relay>::new(0),
        ambre_core::Bounded::<crate::db::QueryLimit>::of::<100>(),
    )
    .await
    .expect("list remaining");
    let seqs: Vec<i64> = remaining
        .iter()
        .map(|u| u.seq.to_i64_saturating())
        .collect();
    assert_eq!(seqs, vec![7, 8, 9, 10], "only the uncovered tail survives");
}

/// `SRV-288`, `SRV-300`: the trim removed every delta of a document, and
/// the ephemeral store was reset. The rebuild seeds the counter and each
/// author's clock past what the trim removed. The next delta takes the
/// number after the horizon, and a returning author keeps its clock. A
/// document that holds a snapshot horizon alone still seeds its counter.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_trimmed_document_reseeds_past_its_horizon(pool: PgPool) {
    use rustis::commands::GenericCommands;
    let key = |byte: u8| FixedBytes::<ambre_core::PublicKey>::from_array([byte; 32]);
    let clock = ambre_protocol::messages::Seq::<ambre_protocol::messages::DeltaAuthor>::new;
    let relay = ambre_core::Seq::<ambre_core::Relay>::new;
    let user = create_user(
        &pool,
        &ambre_core::Email::from("reseed@test.dev"),
        &ambre_core::Validated::<ambre_core::DisplayName>::parse("Reseed").unwrap(),
        &ambre_core::Encoded::new([1u8; 32].to_vec()),
        &FixedBytes::<ambre_core::MasterKeySalt>::from_array([2u8; 32]),
        &key(3),
        &FixedBytes::<ambre_core::ExchangePublicKey>::from_array([4u8; 32]),
    )
    .await
    .expect("create user");
    let (doc, _) = create_document(
        &pool,
        &user.id,
        ambre_core::DocType::Prose,
        None,
        None,
        Draft::Whole,
    )
    .await
    .expect("create document");
    let document_id = doc.id;
    for seq in 1..=3u64 {
        insert_update(
            &pool,
            &NewUpdate {
                document_id: &document_id,
                author_pubkey: &key(5),
                snapshot_id: &Id::<Snapshot>::mint(),
                clock: clock(seq),
                seq: relay(seq),
            },
            &ambre_core::ObjectKey::new(format!("k{seq}")),
            ambre_core::Count::<ambre_core::Octets>::new(0),
        )
        .await
        .expect("insert update");
    }
    let sid = create_snapshot(
        &pool,
        &document_id,
        Id::<Snapshot>::mint(),
        &key(5),
        &ambre_core::ObjectKey::from("s3/snap"),
        relay(3),
        None,
    )
    .await
    .expect("create snapshot");
    confirm_snapshot(&pool, &document_id, &sid, &crate::db::vouched_by(&key(9)))
        .await
        .expect("confirm snapshot");
    let trimmed = purge_superseded_updates(&pool).await.expect("purge");
    assert_eq!(trimmed.rows.get(), 3, "every delta is under the horizon");

    let state = get_clock_state(&pool, &document_id).await.expect("state");
    assert_eq!(state.max_seq, relay(3));
    assert_eq!(state.author_clocks, vec![(key(5), clock(3))]);

    let redis = crate::test_helpers::connect_test_redis().await.unwrap();
    crate::redis_ops::seed_clock_state(&redis, &document_id, state.max_seq, &state.author_clocks)
        .await
        .expect("seed");
    let first =
        crate::redis_ops::verify_clock_and_assign_seq(&redis, &document_id, &key(6), clock(1))
            .await
            .expect("a new author starts at clock 1");
    assert_eq!(first, relay(4), "no number at or below the horizon again");
    let back =
        crate::redis_ops::verify_clock_and_assign_seq(&redis, &document_id, &key(5), clock(4))
            .await
            .expect("the trimmed author keeps its clock");
    assert_eq!(back, relay(5));

    // A document that holds a horizon and no delta row at all.
    let (bare, _) = create_document(
        &pool,
        &user.id,
        ambre_core::DocType::Prose,
        None,
        None,
        Draft::Whole,
    )
    .await
    .expect("create document");
    create_snapshot(
        &pool,
        &bare.id,
        Id::<Snapshot>::mint(),
        &key(5),
        &ambre_core::ObjectKey::from("s3/bare"),
        relay(7),
        None,
    )
    .await
    .expect("create snapshot");
    let state = get_clock_state(&pool, &bare.id).await.expect("state");
    assert_eq!(state.max_seq, relay(7));
    crate::redis_ops::seed_clock_state(&redis, &bare.id, state.max_seq, &state.author_clocks)
        .await
        .expect("seed");
    assert_eq!(
        crate::redis_ops::current_seq(&redis, &bare.id)
            .await
            .expect("seq"),
        relay(7)
    );

    for document in [document_id, bare.id] {
        let keys = crate::redis_keys::DocumentStateKeys::of(&document);
        let _: usize = redis.del(keys.texts()).await.expect("del");
    }
}

/// F1: the purge horizon is the MIN `covered_seq` across the RETAINED
/// snapshots. An update still needed by the oldest retained snapshot for
/// incremental catch-up is never deleted.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn purge_horizon_is_min_covered_seq(pool: PgPool) {
    let user = create_user(
        &pool,
        &ambre_core::Email::from("horizon@test.dev"),
        &ambre_core::Validated::<ambre_core::DisplayName>::parse("Horizon").unwrap(),
        &ambre_core::Encoded::new([1u8; 32].to_vec()),
        &FixedBytes::<ambre_core::MasterKeySalt>::from_array([2u8; 32]),
        &FixedBytes::<ambre_core::PublicKey>::from_array([3u8; 32]),
        &FixedBytes::<ambre_core::ExchangePublicKey>::from_array([4u8; 32]),
    )
    .await
    .expect("create user");
    let owner = user.id;
    let (doc, _) = create_document(
        &pool,
        &owner,
        ambre_core::DocType::Prose,
        None,
        None,
        Draft::Whole,
    )
    .await
    .expect("create document");
    let document_id = doc.id;
    let author = [5u8; 32];
    let snap = Id::<Snapshot>::mint();

    for seq in 1..=10i64 {
        insert_update(
            &pool,
            &NewUpdate {
                document_id: &document_id,
                author_pubkey: &FixedBytes::<ambre_core::PublicKey>::from_array(author),
                snapshot_id: &snap,
                clock: ambre_protocol::messages::Seq::<ambre_protocol::messages::DeltaAuthor>::new(
                    seq.unsigned_abs(),
                ),
                seq: ambre_core::Seq::<ambre_core::Relay>::new(seq.unsigned_abs()),
            },
            &ambre_core::ObjectKey::new(format!("k{seq}")),
            ambre_core::Count::<ambre_core::Octets>::new(0),
        )
        .await
        .expect("insert update");
    }
    // Two retained snapshots: covered_seq 3 (oldest) and 8 (newest).
    for covered in [3i64, 8] {
        let sid = create_snapshot(
            &pool,
            &document_id,
            ambre_core::id::Id::<ambre_core::id::Snapshot>::mint(),
            &FixedBytes::<ambre_core::PublicKey>::from_array(author),
            &ambre_core::ObjectKey::new(format!("s3/snap-{covered}")),
            ambre_core::Seq::<ambre_core::Relay>::try_from(covered).expect("a relay number"),
            None,
        )
        .await
        .expect("create snapshot");
        confirm_snapshot(
            &pool,
            &document_id,
            &sid,
            &crate::db::vouched_by(&FixedBytes::<ambre_core::PublicKey>::from_array([9u8; 32])),
        )
        .await
        .expect("confirm snapshot");
    }

    let deleted = purge_superseded_updates(&pool).await.expect("purge");
    assert_eq!(
        deleted.rows.get(),
        3,
        "MIN(3, 8) = 3, so only seq 1..=3 are purged"
    );

    let remaining = get_updates_after(
        &pool,
        &document_id,
        ambre_core::Seq::<ambre_core::Relay>::new(0),
        ambre_core::Bounded::<crate::db::QueryLimit>::of::<100>(),
    )
    .await
    .expect("list remaining");
    let seqs: Vec<i64> = remaining
        .iter()
        .map(|u| u.seq.to_i64_saturating())
        .collect();
    assert_eq!(seqs, vec![4, 5, 6, 7, 8, 9, 10]);
}

ambre_core::define_flag! {
    /// A stored flag, for the round trip of `define_flag!` through Postgres.
    pub enum Pin {
        /// The value that was `false`.
        Loose,
        /// The value that was `true`.
        Fixed,
    }
}
ambre_core::define_flag!(@sqlx Pin);

/// A flag is a `BOOLEAN` to sqlx, so a column keeps its type.
#[test]
fn a_flag_is_a_boolean_to_postgres() {
    assert_eq!(
        <Pin as sqlx::Type<sqlx::Postgres>>::type_info(),
        <bool as sqlx::Type<sqlx::Postgres>>::type_info()
    );
}

/// A flag binds as the `bool` of its variant and reads back from one.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_flag_round_trips_through_a_boolean(pool: PgPool) {
    for (flag, value) in [(Pin::Loose, false), (Pin::Fixed, true)] {
        let stored: bool = sqlx::query_scalar("SELECT $1::boolean")
            .bind(flag)
            .fetch_one(&pool)
            .await
            .expect("a flag binds");
        assert_eq!(stored, value);
        let read: Pin = sqlx::query_scalar("SELECT $1::boolean")
            .bind(value)
            .fetch_one(&pool)
            .await
            .expect("a boolean reads as a flag");
        assert_eq!(read, flag);
    }
}

/// A `Vec` of flags is a `BOOLEAN[]` to sqlx, the array type of `bool`.
#[test]
fn a_vec_of_flags_is_a_boolean_array_to_postgres() {
    assert_eq!(
        <Vec<Pin> as sqlx::Type<sqlx::Postgres>>::type_info(),
        <Vec<bool> as sqlx::Type<sqlx::Postgres>>::type_info()
    );
}

/// A `Vec` of flags binds as the `BOOLEAN[]` of its variants and reads
/// back from one.
#[sqlx::test]
#[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
async fn a_vec_of_flags_round_trips_through_a_boolean_array(pool: PgPool) {
    let flags = vec![Pin::Loose, Pin::Fixed];
    let stored: Vec<bool> = sqlx::query_scalar("SELECT $1::boolean[]")
        .bind(flags.clone())
        .fetch_one(&pool)
        .await
        .expect("a vec of flags binds");
    assert_eq!(stored, vec![false, true]);
    let read: Vec<Pin> = sqlx::query_scalar("SELECT $1::boolean[]")
        .bind(stored)
        .fetch_one(&pool)
        .await
        .expect("a boolean array reads as flags");
    assert_eq!(read, flags);
}
