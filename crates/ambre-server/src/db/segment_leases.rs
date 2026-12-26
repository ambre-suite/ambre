//! A closed segment is finalized, then folded, each under a lease one client
//! holds at a time (`ambre-spec-server.md section 3`). The relay counts the
//! terms of each lease and records what its holder reports.

use super::*;

/// How long a finalize lease waits, and how long it lasts
/// (`ambre-spec-budgets.md section 8`).
#[derive(Debug, Clone, Copy)]
pub struct LeaseTerms {
    /// Since the close and since the latest delta, before any lease.
    pub grace: std::time::Duration,
    /// Since the close, past which no delta holds the grace open
    /// (`SRV-412`, audit `W642`).
    pub ceiling: std::time::Duration,
    /// How long a granted lease lasts.
    pub lease: std::time::Duration,
    /// The wait answered while a delta still waits to be flushed.
    pub pending_retry: std::time::Duration,
}

/// The answer to a finalize lease request.
#[derive(Debug, PartialEq, Eq)]
pub enum FinalizeLease {
    /// The caller holds the lease. It writes the snapshot of every delta up
    /// to `horizon`, and commits it before `expires_in` runs out.
    Granted {
        lease_id: Id<Lease>,
        horizon: ambre_core::Seq<ambre_core::Relay>,
        expires_in: std::time::Duration,
    },
    /// No lease now: ask again after `retry_in`.
    Wait { retry_in: std::time::Duration },
    /// The segment is final already (`SRV-499`).
    Final,
}

/// Take the finalize lease of the closing segment `segment` of a channel
/// (`SRV-113`), in one transaction that locks its row.
///
/// A segment not yet locked waits out the grace period since its close and
/// since its latest delta (`SRV-199`). It waits no longer than the ceiling
/// since its close, so one writer cannot hold it open (`SRV-412`). Then `lock` locks it in the store and
/// answers the last delta number it holds, or `None` while a delta still
/// waits to be flushed. The register then records the lock and its horizon
/// for good (`SRV-114`). The horizon is the larger of that number and the
/// highest one the durable store holds (`SRV-290`).
///
/// A live lease answers its time left. An expired one gives way to a new
/// lease (`SRV-119`). A final segment answers that it is (`SRV-499`). One that
/// is active, or not of the channel, is refused with a 409.
pub async fn take_finalize_lease(
    pool: &PgPool,
    channel_id: &Id<Channel>,
    segment: Id<Segment>,
    terms: LeaseTerms,
    lock: impl AsyncFnOnce() -> Result<Option<ambre_core::Seq<ambre_core::Relay>>, AppError>,
) -> Result<FinalizeLease, AppError> {
    let document = id_to_uuid(segment.document_id());
    let mut tx = pool.begin().await?;
    let row: Option<LeaseRow> = sqlx::query_as(
        "SELECT d.state, d.horizon, d.final_snapshot, \
           CEIL(EXTRACT(EPOCH FROM LEAST(GREATEST(COALESCE(d.closed_at, now()), \
             COALESCE((SELECT max(u.created_at) FROM updates u \
                       WHERE u.document_id = d.document_id), '-infinity')) \
             + make_interval(secs => $3), \
             COALESCE(d.closed_at, now()) + make_interval(secs => $4)) \
             - now()) * 1000)::BIGINT AS grace_left_ms, \
           CEIL(EXTRACT(EPOCH FROM d.lease_until - now()) * 1000)::BIGINT AS lease_left_ms \
         FROM channel_documents d WHERE d.document_id = $1 AND d.channel_id = $2 \
         FOR UPDATE OF d",
    )
    .bind(document)
    .bind(id_to_uuid(*channel_id))
    .bind(terms.grace.as_secs_f64())
    .bind(terms.ceiling.as_secs_f64())
    .fetch_optional(&mut *tx)
    .await?;
    let Some(LeaseRow {
        state: Some(state),
        horizon,
        final_snapshot,
        grace_left,
        lease_left,
    }) = row
    else {
        return Err(not_closing());
    };
    if !finalizable(state, final_snapshot) {
        return match state {
            ambre_core::SegmentState::Final => Ok(FinalizeLease::Final),
            _ => Err(not_closing()),
        };
    }
    let wait = |retry_in| FinalizeLease::Wait { retry_in };
    let horizon = match (horizon, grace_left) {
        (Some(horizon), _) => horizon,
        (None, Some(left)) => return Ok(wait(left)),
        (None, None) => {
            let Some(seq) = lock().await? else {
                return Ok(FinalizeLease::Wait {
                    retry_in: terms.pending_retry,
                });
            };
            // A reset of the ephemeral store leaves its counter at 0 until a
            // subscribe reseeds it, while the register still holds every
            // delta. The horizon is recorded for good, so it takes the
            // larger of the two, as the fold lease does (`SRV-290`).
            let seq = seq.max(super::durable_seq(&mut *tx, &segment.document_id()).await?);
            let stored = i64::try_from(seq.get())
                .map_err(|_| AppError::Internal("delta number out of range".into()))?;
            sqlx::query("UPDATE channel_documents SET horizon = $2 WHERE document_id = $1")
                .bind(document)
                .bind(stored)
                .execute(&mut *tx)
                .await?;
            seq
        }
    };
    if let Some(left) = lease_left {
        tx.commit().await?;
        return Ok(wait(left));
    }
    let lease_id = Id::<Lease>::mint();
    sqlx::query(
        "UPDATE channel_documents SET lease_id = $2, \
         lease_until = now() + make_interval(secs => $3) WHERE document_id = $1",
    )
    .bind(document)
    .bind(id_to_uuid(lease_id))
    .bind(terms.lease.as_secs_f64())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(FinalizeLease::Granted {
        lease_id,
        horizon,
        expires_in: terms.lease,
    })
}

/// What a lease request reads of a segment, the waits by the register's
/// clock.
#[derive(sqlx::FromRow)]
struct LeaseRow {
    #[sqlx(try_from = "PgOptState")]
    state: Option<ambre_core::SegmentState>,
    #[sqlx(try_from = "PgOptSeq")]
    horizon: Option<ambre_core::Seq<ambre_core::Relay>>,
    #[sqlx(try_from = "PgOptId")]
    final_snapshot: Option<Id<Snapshot>>,
    #[sqlx(try_from = "PgTimeLeft", rename = "grace_left_ms")]
    grace_left: Option<std::time::Duration>,
    #[sqlx(try_from = "PgTimeLeft", rename = "lease_left_ms")]
    lease_left: Option<std::time::Duration>,
}

ambre_core::define_flag! {
    /// Whether a segment's lease still runs, as the database clock reads it.
    enum LeaseClock {
        /// No lease, or one whose time ran out.
        Expired,
        /// A lease whose time has not run out.
        Live,
    }
}
ambre_core::define_flag!(@sqlx LeaseClock);

/// What a finalize commit reads of a segment.
#[derive(sqlx::FromRow)]
struct CommitRow {
    #[sqlx(try_from = "PgOptState")]
    state: Option<ambre_core::SegmentState>,
    /// The live or expired lease, if any.
    #[sqlx(try_from = "PgOptId")]
    held: Option<Id<Lease>>,
    live: LeaseClock,
    #[sqlx(try_from = "PgOptSeq")]
    horizon: Option<ambre_core::Seq<ambre_core::Relay>>,
    #[sqlx(try_from = "PgOptId")]
    final_snapshot: Option<Id<Snapshot>>,
}

/// The delta number a snapshot of `document` folds in, `None` for a snapshot
/// of another document or none at all.
async fn covered_seq_of(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    snapshot: Id<Snapshot>,
    document: Id<Document>,
) -> Result<Option<ambre_core::Seq<ambre_core::Relay>>, AppError> {
    let covered: Option<i64> =
        sqlx::query_scalar("SELECT covered_seq FROM snapshots WHERE id = $1 AND document_id = $2")
            .bind(id_to_uuid(snapshot))
            .bind(id_to_uuid(document))
            .fetch_optional(&mut **tx)
            .await?;
    Ok(covered.map(decode_seq).transpose()?)
}

/// Whether a segment takes a lease and a commit: it is closing, or a report
/// dropped its final snapshot (the Murmure segments spec).
fn finalizable(state: ambre_core::SegmentState, final_snapshot: Option<Id<Snapshot>>) -> bool {
    state == ambre_core::SegmentState::Closing
        || (state == ambre_core::SegmentState::Final && final_snapshot.is_none())
}

/// The refusal of a lease or a commit on a segment that is not closing.
fn not_closing() -> AppError {
    AppError::Conflict {
        detail: "the segment is not closing".into(),
    }
}

/// Accept the finalization of `segment` under `lease_id`, by its snapshot
/// `snapshot_id` (`SRV-117`). The segment becomes `final`, and its lease ends.
///
/// A commit without the live lease is refused with a 409 (`SRV-116`). So is a
/// snapshot of another document, or one that does not cover the horizon
/// exactly. A retry of an accepted commit answers `Ok`. Only the row of
/// `segment` is written (`SRV-120`).
pub async fn commit_finalization(
    pool: &PgPool,
    channel_id: &Id<Channel>,
    segment: Id<Segment>,
    lease_id: Id<Lease>,
    snapshot_id: Id<Snapshot>,
) -> Result<(), AppError> {
    let document = id_to_uuid(segment.document_id());
    let conflict = |detail: &str| AppError::Conflict {
        detail: detail.into(),
    };
    let mut tx = pool.begin().await?;
    let row: Option<CommitRow> = sqlx::query_as(
        "SELECT state, lease_id AS held, COALESCE(lease_until > now(), false) AS live, horizon, \
             final_snapshot FROM channel_documents \
             WHERE document_id = $1 AND channel_id = $2 FOR UPDATE",
    )
    .bind(document)
    .bind(id_to_uuid(*channel_id))
    .fetch_optional(&mut *tx)
    .await?;
    let Some(CommitRow {
        state: Some(state),
        held,
        live,
        horizon,
        final_snapshot,
    }) = row
    else {
        return Err(not_closing());
    };
    if state == ambre_core::SegmentState::Final && final_snapshot == Some(snapshot_id) {
        return Ok(());
    }
    if !finalizable(state, final_snapshot) {
        return Err(not_closing());
    }
    if held != Some(lease_id) || live == LeaseClock::Expired {
        return Err(conflict("the caller holds no live lease"));
    }
    let covered = covered_seq_of(&mut tx, snapshot_id, segment.document_id()).await?;
    let snapshot_id = id_to_uuid(snapshot_id);
    if covered.is_none() || covered != horizon {
        return Err(conflict("the snapshot does not cover the horizon"));
    }
    sqlx::query(
        "UPDATE channel_documents SET state = 'final', finalized_at = now(), \
         final_snapshot = $2, lease_id = NULL, lease_until = NULL \
         WHERE document_id = $1",
    )
    .bind(document)
    .bind(snapshot_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

/// How long a fold lease waits, and how long it lasts
/// (`ambre-spec-budgets.md section 8`).
#[derive(Debug, Clone, Copy)]
pub struct FoldTerms {
    /// Since the last fold, or since the amendments document was created.
    pub delay: std::time::Duration,
    /// How long a granted lease lasts.
    pub lease: std::time::Duration,
}

/// The answer to a fold lease request.
#[derive(Debug, PartialEq, Eq)]
pub enum FoldLease {
    /// The caller holds the lease. It folds `amendments` up to its delta
    /// `amendments_seq` into the snapshot of the segment at `horizon`.
    Granted {
        lease_id: Id<Lease>,
        horizon: ambre_core::Seq<ambre_core::Relay>,
        amendments: Id<Document>,
        amendments_seq: ambre_core::Seq<ambre_core::Relay>,
        expires_in: std::time::Duration,
    },
    /// No lease now: ask again after `retry_in`.
    Wait { retry_in: std::time::Duration },
}

/// What a fold lease request reads of a segment and of its amendments, the
/// waits by the register's clock.
#[derive(sqlx::FromRow)]
struct FoldRow {
    #[sqlx(try_from = "PgOptState")]
    state: Option<ambre_core::SegmentState>,
    #[sqlx(try_from = "PgOptSeq")]
    horizon: Option<ambre_core::Seq<ambre_core::Relay>>,
    #[sqlx(try_from = "PgOptId")]
    final_snapshot: Option<Id<Snapshot>>,
    #[sqlx(try_from = "PgTimeLeft", rename = "lease_left_ms")]
    lease_left: Option<std::time::Duration>,
    #[sqlx(try_from = "PgOptId")]
    amendments: Option<Id<Document>>,
    #[sqlx(try_from = "PgOptSeq")]
    folded_seq: Option<ambre_core::Seq<ambre_core::Relay>>,
    #[sqlx(try_from = "PgTimeLeft", rename = "delay_left_ms")]
    delay_left: Option<std::time::Duration>,
    #[sqlx(try_from = "PgOptSeq")]
    stored_seq: Option<ambre_core::Seq<ambre_core::Relay>>,
}

/// Take the fold lease of the final segment `segment` of a channel
/// (`SRV-204`), in one transaction that locks its row.
///
/// A fold is owed while the amendments document holds a delta past the last
/// fold (`SRV-205`). `relayed` answers the last delta number the store gave
/// it. The lease then waits out the delay since the last fold, or since the
/// document was created (`SRV-206`). A live lease answers its time left. A
/// segment of another channel, not finalized, without amendments or with
/// nothing to fold, is refused with a 409.
pub async fn take_fold_lease(
    pool: &PgPool,
    channel_id: &Id<Channel>,
    segment: Id<Segment>,
    terms: FoldTerms,
    relayed: impl AsyncFnOnce(Id<Document>) -> Result<ambre_core::Seq<ambre_core::Relay>, AppError>,
) -> Result<FoldLease, AppError> {
    let document = id_to_uuid(segment.document_id());
    let conflict = |detail: &str| AppError::Conflict {
        detail: detail.into(),
    };
    let mut tx = pool.begin().await?;
    let row: Option<FoldRow> = sqlx::query_as(
        "SELECT d.state, d.horizon, d.final_snapshot, \
           CEIL(EXTRACT(EPOCH FROM d.lease_until - now()) * 1000)::BIGINT AS lease_left_ms, \
           a.document_id AS amendments, \
           CASE WHEN a.folded_by IS NOT NULL THEN a.folded_seq END AS folded_seq, \
           CEIL(EXTRACT(EPOCH FROM COALESCE(CASE WHEN a.folded_by IS NOT NULL \
             THEN a.folded_at END, o.created_at) + make_interval(secs => $3) - now()) \
             * 1000)::BIGINT AS delay_left_ms, \
           (SELECT max(u.seq) FROM updates u WHERE u.document_id = a.document_id) AS stored_seq \
         FROM channel_documents d \
         LEFT JOIN channel_documents a ON a.amends = d.document_id \
         LEFT JOIN documents o ON o.id = a.document_id \
         WHERE d.document_id = $1 AND d.channel_id = $2 AND d.kind = 'segment' \
         FOR UPDATE OF d",
    )
    .bind(document)
    .bind(id_to_uuid(*channel_id))
    .bind(terms.delay.as_secs_f64())
    .fetch_optional(&mut *tx)
    .await?;
    let Some(FoldRow {
        state: _,
        horizon: Some(horizon),
        final_snapshot: Some(_),
        lease_left,
        amendments,
        folded_seq,
        delay_left,
        stored_seq,
    }) = row.filter(|row| row.state == Some(ambre_core::SegmentState::Final))
    else {
        return Err(conflict("the segment is not finalized"));
    };
    let Some(amendments) = amendments else {
        return Err(conflict("the segment has no amendments"));
    };
    let seq = relayed(amendments)
        .await?
        .max(stored_seq.unwrap_or_default());
    if seq <= folded_seq.unwrap_or_default() {
        return Err(conflict("nothing to fold"));
    }
    if let Some(retry_in) = delay_left.or(lease_left) {
        return Ok(FoldLease::Wait { retry_in });
    }
    let lease_id = Id::<Lease>::mint();
    sqlx::query(
        "UPDATE channel_documents SET lease_id = $2, \
         lease_until = now() + make_interval(secs => $3) WHERE document_id = $1",
    )
    .bind(document)
    .bind(id_to_uuid(lease_id))
    .bind(terms.lease.as_secs_f64())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(FoldLease::Granted {
        lease_id,
        horizon,
        amendments,
        amendments_seq: seq,
        expires_in: terms.lease,
    })
}

/// What a fold commit reads of a segment and of its amendments.
#[derive(sqlx::FromRow)]
struct FoldCommitRow {
    #[sqlx(try_from = "PgOptState")]
    state: Option<ambre_core::SegmentState>,
    #[sqlx(try_from = "PgOptId")]
    held: Option<Id<Lease>>,
    live: LeaseClock,
    #[sqlx(try_from = "PgOptSeq")]
    horizon: Option<ambre_core::Seq<ambre_core::Relay>>,
    #[sqlx(try_from = "PgOptId")]
    final_snapshot: Option<Id<Snapshot>>,
    #[sqlx(try_from = "PgOptId")]
    amendments: Option<Id<Document>>,
    #[sqlx(try_from = "PgOptId")]
    folded_by: Option<Id<Snapshot>>,
    #[sqlx(try_from = "PgOptSeq")]
    folded_seq: Option<ambre_core::Seq<ambre_core::Relay>>,
    #[sqlx(try_from = "PgOptSeq")]
    stored_seq: Option<ambre_core::Seq<ambre_core::Relay>>,
}

/// Record the fold of the amendments of `segment` up to their delta
/// `amendments_seq` by the snapshot `snapshot_id`, under `lease_id`
/// (`SRV-207`). The lease ends, and the final snapshot stays until a member
/// confirms the fold (`SRV-208`).
///
/// A commit without the live lease is refused with a 409. So is a snapshot of
/// another document, one that does not cover the horizon, or a fold that
/// reaches no further than the last one. So is a fold past the last delta
/// the amendments hold, which `relayed` and the register answer
/// (`SRV-425`). A retry of an accepted commit answers `Ok`.
pub async fn commit_fold(
    pool: &PgPool,
    channel_id: &Id<Channel>,
    segment: Id<Segment>,
    (lease_id, snapshot_id): (Id<Lease>, Id<Snapshot>),
    amendments_seq: ambre_core::Seq<ambre_core::Relay>,
    relayed: impl AsyncFnOnce(Id<Document>) -> Result<ambre_core::Seq<ambre_core::Relay>, AppError>,
) -> Result<(), AppError> {
    let document = id_to_uuid(segment.document_id());
    let conflict = |detail: &str| AppError::Conflict {
        detail: detail.into(),
    };
    let seq = i64::try_from(amendments_seq.get())
        .map_err(|_| conflict("the delta number is out of range"))?;
    let mut tx = pool.begin().await?;
    let row: Option<FoldCommitRow> = sqlx::query_as(
        "SELECT d.state, d.lease_id AS held, COALESCE(d.lease_until > now(), false) AS live, \
           d.horizon, d.final_snapshot, a.document_id AS amendments, a.folded_by, a.folded_seq, \
           (SELECT max(u.seq) FROM updates u WHERE u.document_id = a.document_id) AS stored_seq \
         FROM channel_documents d \
         LEFT JOIN channel_documents a ON a.amends = d.document_id \
         WHERE d.document_id = $1 AND d.channel_id = $2 AND d.kind = 'segment' \
         FOR UPDATE OF d",
    )
    .bind(document)
    .bind(id_to_uuid(*channel_id))
    .fetch_optional(&mut *tx)
    .await?;
    let Some(row) = row.filter(|row| row.state == Some(ambre_core::SegmentState::Final)) else {
        return Err(conflict("the segment is not finalized"));
    };
    let Some(amendments) = row.amendments else {
        return Err(conflict("the segment has no amendments"));
    };
    if row.folded_by == Some(snapshot_id) && row.folded_seq == Some(amendments_seq) {
        return Ok(());
    }
    if row.final_snapshot.is_none() {
        return Err(conflict("the segment is not finalized"));
    }
    if row.held != Some(lease_id) || row.live == LeaseClock::Expired {
        return Err(conflict("the caller holds no live lease"));
    }
    if row.folded_by.is_some()
        && row
            .folded_seq
            .is_some_and(|folded| amendments_seq <= folded)
    {
        return Err(conflict("the fold reaches no further than the last one"));
    }
    // The caller names the reach of its fold. A reach past the deltas the
    // amendments hold leaves later leases nothing to fold. Later erasures
    // would then never fold (`SRV-425`, audit `W638`).
    let held = relayed(amendments)
        .await?
        .max(row.stored_seq.unwrap_or_default());
    if amendments_seq > held {
        return Err(conflict(
            "the fold reaches past the deltas the amendments hold",
        ));
    }
    let covered = covered_seq_of(&mut tx, snapshot_id, segment.document_id()).await?;
    let snapshot_id = id_to_uuid(snapshot_id);
    if covered.is_none() || covered != row.horizon {
        return Err(conflict("the snapshot does not cover the horizon"));
    }
    sqlx::query(
        "UPDATE channel_documents SET folded_by = $2, folded_seq = $3, folded_at = now() \
         WHERE document_id = $1",
    )
    .bind(id_to_uuid(amendments))
    .bind(snapshot_id)
    .bind(seq)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE channel_documents SET lease_id = NULL, lease_until = NULL WHERE document_id = $1",
    )
    .bind(document)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

/// A fold a confirmation settled: the amendments document it folds, its last
/// delta number the fold holds, and the objects of the snapshots it replaced.
#[derive(Debug, PartialEq, Eq)]
pub struct SettledFold {
    pub amendments: Id<Document>,
    pub folded_seq: ambre_core::Seq<ambre_core::Relay>,
    pub dropped_keys: Vec<ambre_core::ObjectKey>,
}

/// Settle the fold `snapshot_id` makes of the amendments of the segment
/// `document_id`, once a member other than its author confirmed it
/// (`SRV-208`). The snapshot becomes the final one, and every other snapshot
/// of the segment goes, since each still holds what the amendments erase
/// (`SRV-209`). Answers the fold, `None` when the snapshot folds nothing.
pub async fn settle_fold(
    pool: &PgPool,
    document_id: &Id<Document>,
    snapshot_id: &Id<Snapshot>,
) -> Result<Option<SettledFold>, AppError> {
    let (document, snapshot) = (id_to_uuid(*document_id), id_to_uuid(*snapshot_id));
    let mut tx = pool.begin().await?;
    let fold: Option<(uuid::Uuid, Option<i64>)> = sqlx::query_as(
        "SELECT document_id, folded_seq FROM channel_documents \
         WHERE amends = $1 AND folded_by = $2 FOR UPDATE",
    )
    .bind(document)
    .bind(snapshot)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((amendments, folded_seq)) = fold else {
        return Ok(None);
    };
    sqlx::query(
        "UPDATE channel_documents SET final_snapshot = $2, finalized_at = now() \
         WHERE document_id = $1",
    )
    .bind(document)
    .bind(snapshot)
    .execute(&mut *tx)
    .await?;
    let dropped_keys: Vec<String> = sqlx::query_scalar(
        "DELETE FROM snapshots WHERE document_id = $1 AND id <> $2 RETURNING s3_key",
    )
    .bind(document)
    .bind(snapshot)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Some(SettledFold {
        amendments: uuid_row_to_id(amendments),
        folded_seq: ambre_core::Seq::<ambre_core::Relay>::new(
            folded_seq.unwrap_or(0).unsigned_abs(),
        ),
        dropped_keys: dropped_keys
            .into_iter()
            .map(ambre_core::ObjectKey::new)
            .collect(),
    }))
}
