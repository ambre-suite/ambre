// ambre-server/src/routes/channels/segments.rs
// The routes of a closed segment: the finalize lease and its report, the fold
// lease and its report, and the amendments a fold carries.

use super::*;

/// The grace period of a closed segment before its finalization, since its
/// close and since its latest delta (`ambre-spec-budgets.md section 8`).
pub const FINALIZE_GRACE: std::time::Duration = std::time::Duration::from_secs(24 * 3600);

/// How long after its close a segment waits for its finalization at most,
/// whatever deltas reach it (`SRV-412`, `ambre-spec-budgets.md section 8`).
pub const FINALIZE_GRACE_CEILING: std::time::Duration =
    std::time::Duration::from_secs(7 * 24 * 3600);

/// How long a finalize lease lasts (`ambre-spec-budgets.md section 8`).
pub const FINALIZE_LEASE: std::time::Duration = std::time::Duration::from_secs(30);

/// The wait a lease request is answered while a delta of the segment still
/// waits to be flushed.
const FINALIZE_PENDING_RETRY: std::time::Duration = std::time::Duration::from_secs(2);

/// The answer to a lease request: the lease, or none and when to ask again.
#[derive(Debug, serde::Serialize)]
pub struct FinalizeLeaseJson {
    pub lease: Option<GrantedLeaseJson>,
    /// Milliseconds before asking again, `0` with a lease.
    pub retry_in: TimeSpan<Ms>,
    /// Whether the segment is final already, so nobody asks again
    /// (`SRV-499`).
    pub finality: ambre_core::Finality,
}

/// A granted finalize lease (`SRV-113`).
#[derive(Debug, serde::Serialize)]
pub struct GrantedLeaseJson {
    #[serde(with = "ambre_core::serde_id::text")]
    pub lease_id: Id<Lease>,
    /// The last delta number the final snapshot covers.
    pub horizon: ambre_core::Seq<ambre_core::Relay>,
    /// Milliseconds before the lease expires.
    pub expires_in: TimeSpan<Ms>,
}

/// The body of a finalize commit: the lease, and the snapshot that covers
/// the horizon.
#[derive(serde::Deserialize)]
pub struct FinalizeSegmentRequest {
    #[serde(with = "ambre_core::serde_id::text")]
    pub lease_id: Id<Lease>,
    #[serde(with = "ambre_core::serde_id::text")]
    pub snapshot_id: Id<Snapshot>,
}

/// The channel and the segment of a segment path, once the caller is a
/// writer of the channel. A viewer posts nothing, so it finalizes nothing and
/// amends nothing.
async fn finalize_target(
    state: &AppState,
    auth: &auth::AuthSession,
    channel_id: Id<id::Channel>,
    segment: Id<Segment>,
) -> Result<(Id<id::Channel>, Id<Segment>), AppError> {
    let meta = db::get_channel(&state.db, &channel_id)
        .await?
        .and_then(|channel| channel.meta_id)
        .ok_or(AppError::Forbidden)?;
    let role = db::member_role(&state.db, &meta.document_id(), &auth.user_id).await?;
    if !role.is_some_and(Role::can_write_document) {
        return Err(AppError::Forbidden);
    }
    Ok((channel_id, segment))
}

/// `POST /api/channels/{id}/segments/{segment}/lease`: take the finalize lease
/// of a closing segment (`SRV-113`).
///
/// The first lease locks the segment against deltas for good, in the store
/// first, then in the register (`SRV-114`). It waits out the grace period
/// (`SRV-199`), and any delta still unflushed.
pub async fn take_finalize_lease(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: OpaquePathId<(Id<id::Channel>, Id<Segment>)>,
) -> Result<axum::Json<FinalizeLeaseJson>, AppError> {
    let (channel_id, segment) = ids.into_inner();
    let (channel_id, segment) = finalize_target(&state, &auth, channel_id, segment).await?;
    let terms = db::LeaseTerms {
        grace: FINALIZE_GRACE,
        ceiling: FINALIZE_GRACE_CEILING,
        lease: FINALIZE_LEASE,
        pending_retry: FINALIZE_PENDING_RETRY,
    };
    let document = segment.document_id();
    lock_retired_segments(&state, &document).await;
    let lock = async || crate::redis_ops::lock_segment(&state.redis, &document).await;
    let answer = db::take_finalize_lease(&state.db, &channel_id, segment, terms, lock).await?;
    Ok(axum::Json(match answer {
        db::FinalizeLease::Granted {
            lease_id,
            horizon,
            expires_in,
        } => {
            tracing::debug!(channel_id = %channel_id, segment = %segment, horizon = horizon.get(), "finalize lease granted");
            FinalizeLeaseJson {
                lease: Some(GrantedLeaseJson {
                    lease_id,
                    horizon,
                    expires_in: TimeSpan::<Ms>::from_duration(expires_in),
                }),
                retry_in: TimeSpan::<Ms>::new(0),
                finality: ambre_core::Finality::Closing,
            }
        }
        db::FinalizeLease::Wait { retry_in } => FinalizeLeaseJson {
            lease: None,
            retry_in: TimeSpan::<Ms>::from_duration(retry_in),
            finality: ambre_core::Finality::Closing,
        },
        db::FinalizeLease::Final => FinalizeLeaseJson {
            lease: None,
            retry_in: TimeSpan::<Ms>::new(0),
            finality: ambre_core::Finality::Final,
        },
    }))
}

/// `POST /api/channels/{id}/segments/{segment}/finalize`: commit the final
/// snapshot of a segment under the caller's live lease (`SRV-116`,
/// `SRV-117`). The segment becomes `final`.
pub async fn finalize_segment(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: OpaquePathId<(Id<id::Channel>, Id<Segment>)>,
    body: Json<FinalizeSegmentRequest>,
) -> Result<StatusCode, AppError> {
    let (channel_id, segment) = ids.into_inner();
    let req = body.into_inner();
    let (channel_id, segment) = finalize_target(&state, &auth, channel_id, segment).await?;
    db::commit_finalization(
        &state.db,
        &channel_id,
        segment,
        req.lease_id,
        req.snapshot_id,
    )
    .await?;
    tracing::debug!(channel_id = %channel_id, segment = %segment, snapshot_id = %req.snapshot_id, "segment finalized");
    Ok(StatusCode::NO_CONTENT)
}

/// The delay before amendments fold into their segment, since the last fold
/// or since the amendments document was created
/// (`ambre-spec-budgets.md section 8`).
pub const FOLD_DELAY: std::time::Duration = std::time::Duration::from_secs(7 * 24 * 3600);

/// The answer to a fold lease request: the lease, or none and when to ask
/// again.
#[derive(Debug, serde::Serialize)]
pub struct FoldLeaseJson {
    pub lease: Option<GrantedFoldJson>,
    /// Milliseconds before asking again, `0` with a lease.
    pub retry_in: TimeSpan<Ms>,
}

/// A granted fold lease (`SRV-204`).
#[derive(Debug, serde::Serialize)]
pub struct GrantedFoldJson {
    #[serde(with = "ambre_core::serde_id::text")]
    pub lease_id: Id<Lease>,
    /// The last delta number of the segment, which the fold snapshot covers.
    pub horizon: ambre_core::Seq<ambre_core::Relay>,
    /// The amendments document to fold.
    #[serde(with = "ambre_core::serde_id::text")]
    pub amendments: Id<Document>,
    /// The last delta number of the amendments the fold holds.
    pub amendments_seq: ambre_core::Seq<ambre_core::Relay>,
    /// Milliseconds before the lease expires.
    pub expires_in: TimeSpan<Ms>,
}

/// The body of a fold commit: the lease, the fold snapshot, and how far into
/// the amendments it reaches.
#[derive(serde::Deserialize)]
pub struct FoldSegmentRequest {
    #[serde(with = "ambre_core::serde_id::text")]
    pub lease_id: Id<Lease>,
    #[serde(with = "ambre_core::serde_id::text")]
    pub snapshot_id: Id<Snapshot>,
    pub amendments_seq: ambre_core::Seq<ambre_core::Relay>,
}

/// `POST /api/channels/{id}/segments/{segment}/fold-lease`: take the lease
/// that folds the amendments of a final segment into it (`SRV-204`).
///
/// It is granted once a fold is owed (`SRV-205`) and the delay has run out
/// (`SRV-206`). The amendments stay open to deltas meanwhile.
pub async fn take_fold_lease(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: OpaquePathId<(Id<id::Channel>, Id<Segment>)>,
) -> Result<axum::Json<FoldLeaseJson>, AppError> {
    let (channel_id, segment) = ids.into_inner();
    let (channel_id, segment) = finalize_target(&state, &auth, channel_id, segment).await?;
    let terms = db::FoldTerms {
        delay: FOLD_DELAY,
        lease: FINALIZE_LEASE,
    };
    let relayed =
        async |document: Id<Document>| crate::redis_ops::current_seq(&state.redis, &document).await;
    let answer = db::take_fold_lease(&state.db, &channel_id, segment, terms, relayed).await?;
    Ok(axum::Json(match answer {
        db::FoldLease::Granted {
            lease_id,
            horizon,
            amendments,
            amendments_seq,
            expires_in,
        } => {
            tracing::debug!(channel_id = %channel_id, segment = %segment, amendments = %amendments, amendments_seq = amendments_seq.get(), "fold lease granted");
            FoldLeaseJson {
                lease: Some(GrantedFoldJson {
                    lease_id,
                    horizon,
                    amendments,
                    amendments_seq,
                    expires_in: TimeSpan::<Ms>::from_duration(expires_in),
                }),
                retry_in: TimeSpan::<Ms>::new(0),
            }
        }
        db::FoldLease::Wait { retry_in } => FoldLeaseJson {
            lease: None,
            retry_in: TimeSpan::<Ms>::from_duration(retry_in),
        },
    }))
}

/// `POST /api/channels/{id}/segments/{segment}/fold`: record the snapshot that
/// folds the amendments of a final segment, under the caller's live lease
/// (`SRV-207`). The fold reaches no further than the deltas the amendments
/// hold (`SRV-425`). It becomes the final snapshot once another member confirms
/// it (`SRV-208`).
pub async fn fold_segment(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: OpaquePathId<(Id<id::Channel>, Id<Segment>)>,
    body: Json<FoldSegmentRequest>,
) -> Result<StatusCode, AppError> {
    let (channel_id, segment) = ids.into_inner();
    let req = body.into_inner();
    let (channel_id, segment) = finalize_target(&state, &auth, channel_id, segment).await?;
    let relayed =
        async |document: Id<Document>| crate::redis_ops::current_seq(&state.redis, &document).await;
    db::commit_fold(
        &state.db,
        &channel_id,
        segment,
        (req.lease_id, req.snapshot_id),
        req.amendments_seq,
        relayed,
    )
    .await?;
    tracing::debug!(channel_id = %channel_id, segment = %segment, snapshot_id = %req.snapshot_id, amendments_seq = req.amendments_seq.get(), "amendments folded");
    Ok(StatusCode::NO_CONTENT)
}

/// The body of an amendments registration: the caller's new document.
#[derive(serde::Deserialize)]
pub struct RegisterAmendmentsRequest {
    #[serde(with = "ambre_core::serde_id::text")]
    pub amendments: Id<Document>,
}

/// The amendments document of a segment after a registration, and whether
/// it is the caller's. `false` means an earlier one registered another.
#[derive(serde::Serialize)]
pub struct AmendmentsJson {
    #[serde(with = "ambre_core::serde_id::text")]
    pub amendments: Id<Document>,
    pub created: ambre_core::Creation,
}

/// `POST /api/channels/{id}/segments/{segment}/amendments`: register the
/// caller's document as the amendments of a locked segment (`SRV-201`).
///
/// The caller writes to the channel, and owns the document, as at a close.
/// A registration that lost its race answers the winner's document
/// (`SRV-202`), and the caller deletes its own.
pub async fn register_amendments(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: OpaquePathId<(Id<id::Channel>, Id<Segment>)>,
    body: Json<RegisterAmendmentsRequest>,
) -> Result<axum::Json<AmendmentsJson>, AppError> {
    let (channel_id, segment) = ids.into_inner();
    let req = body.into_inner();
    let (channel_id, segment) = finalize_target(&state, &auth, channel_id, segment).await?;
    let document = free_murmure_document(&state, &req.amendments, Some(channel_id)).await?;
    let own_role = db::member_role(&state.db, &req.amendments, &auth.user_id).await?;
    if document.owner_id != auth.user_id || own_role != Some(Role::Owner) {
        return Err(AppError::Forbidden);
    }
    let held = db::register_amendments(&state.db, &channel_id, segment, req.amendments).await?;
    let created = ambre_core::Creation::from_bool(held == req.amendments);
    tracing::debug!(channel_id = %channel_id, segment = %segment, amendments = %held, created = created.as_bool(), "amendments registered");
    Ok(axum::Json(AmendmentsJson {
        amendments: held,
        created,
    }))
}
