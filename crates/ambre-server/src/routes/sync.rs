use axum::extract::{Query, State};
use axum::response::IntoResponse;
use std::sync::Arc;

use ambre_core::id::{Document, Id, Snapshot};
use ambre_core::{FixedBytes, PublicKey};

use crate::auth;
use crate::db;
use crate::error::{AppError, Resource};
use crate::extract::{Json, PathId};
use crate::s3;
use crate::state::AppState;

/// Summary of the latest snapshot (id + S3 key).
#[derive(serde::Serialize)]
pub struct SnapshotResponse {
    #[serde(with = "ambre_core::serde_id::text")]
    pub snapshot_id: Id<Snapshot>,
    pub s3_key: ambre_core::ObjectKey,
    /// Highest delta `seq` folded into this snapshot, so the client can gate its
    /// post-open `RequestMissing` and skip the already-replayed history.
    pub covered_seq: ambre_core::Seq<ambre_core::Relay>,
    /// Who vouched for it: `confirmed` or `self` (`SRV-128`).
    pub status: db::SnapshotStatus,
    /// The author's signing key, hex, which a self-confirmed snapshot is checked
    /// against (`AUTHOR-022`).
    pub author_pubkey: FixedBytes<PublicKey>,
    /// For a self-confirmed snapshot, the reference snapshot an open starts
    /// from, `None` when no member other than an author confirmed one yet.
    pub reference: Option<ReferenceSnapshot>,
    /// The confirmation another member signed, which an open checks before
    /// it trusts the snapshot whole (`SRV-284`).
    pub confirmation: Option<db::SignedConfirmation>,
}

/// The reference snapshot named beside a self-confirmed one (`SRV-131`),
/// with its author and the confirmation another member signed (`SRV-284`).
#[derive(serde::Serialize)]
pub struct ReferenceSnapshot {
    #[serde(with = "ambre_core::serde_id::text")]
    pub snapshot_id: Id<Snapshot>,
    pub covered_seq: ambre_core::Seq<ambre_core::Relay>,
    pub author_pubkey: FixedBytes<PublicKey>,
    pub confirmation: Option<db::SignedConfirmation>,
}

pub async fn get_snapshot_metadata(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: PathId<Id<Document>>,
) -> Result<impl IntoResponse, AppError> {
    let doc_id = ids.into_inner();
    let s = auth;
    db::get_document_member(&state.db, &doc_id, &s.user_id)
        .await?
        .ok_or(AppError::Forbidden)?;
    let snap = db::get_latest_snapshot(&state.db, &doc_id)
        .await?
        .ok_or(AppError::NotFound {
            resource: Resource::Snapshot,
        })?;
    let reference = match snap.status {
        db::SnapshotStatus::SelfConfirmed => db::get_reference_snapshot(&state.db, &doc_id)
            .await?
            .map(|r| ReferenceSnapshot {
                snapshot_id: r.id,
                covered_seq: r.covered_seq,
                author_pubkey: r.author_pubkey,
                confirmation: r.confirmation,
            }),
        _ => None,
    };
    let snap_id = snap.id;
    Ok(axum::Json(SnapshotResponse {
        snapshot_id: snap_id,
        s3_key: snap.s3_key,
        covered_seq: snap.covered_seq,
        status: snap.status,
        author_pubkey: snap.author_pubkey,
        reference,
        confirmation: snap.confirmation,
    }))
}

/// The answer to a confirmation: the amendments document it erased, if the
/// snapshot folded one in (`SRV-211`).
#[derive(Debug, serde::Serialize)]
pub struct ConfirmedSnapshotJson {
    #[serde(with = "ambre_core::serde_id::text::option")]
    pub folded: Option<Id<Document>>,
}

/// A confirmation: the confirmer's signature over
/// [`ambre_protocol::snapshot_confirm::confirm_transcript`], hex, and the
/// digest of the sealed blob it names (`SRV-284`). The relay keeps no
/// digest. An opener computes it again from the blob it downloads. So a
/// digest that names another blob only fails that opener's check (audit
/// `W101`).
#[derive(serde::Deserialize)]
pub struct ConfirmSnapshotRequest {
    pub signature: FixedBytes<ambre_core::Signature>,
    pub blob: FixedBytes<ambre_core::SnapshotDigest>,
    /// The log head the confirmer signed, which the relay keeps and serves
    /// with the signature (`AUTHOR-038`).
    #[serde(default)]
    pub head: Option<ambre_protocol::LogHead>,
}

/// Records that the caller checked a snapshot and vouches for it (`SRV-126`).
/// Any member may confirm, since any member holds the deltas. The author's
/// own confirmation makes it `self`, anyone else's `confirmed`.
///
/// The caller signs the document, the snapshot, its horizon, its author and
/// the digest of the blob it checked. A signature that does not verify under
/// the caller's key is refused, and the snapshot keeps its standing
/// (`SRV-284`).
///
/// A `confirmed` snapshot that folds amendments in becomes the final one of
/// its segment (`SRV-208`), and the snapshots it replaces go (`SRV-209`). The
/// amendments are sealed and deleted, unless a delta came past the fold
/// (`SRV-211`).
pub async fn confirm_snapshot(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: PathId<(Id<Document>, Id<Snapshot>)>,
    body: Json<ConfirmSnapshotRequest>,
) -> Result<axum::Json<ConfirmedSnapshotJson>, AppError> {
    let (doc_id, snap_id) = ids.into_inner();
    let req = body.into_inner();
    use ed25519_dalek::{Signature, VerifyingKey};
    db::get_document_member(&state.db, &doc_id, &auth.user_id)
        .await?
        .ok_or(AppError::Forbidden)?;
    let snap = db::get_snapshot(&state.db, &doc_id, &snap_id)
        .await?
        .ok_or(AppError::NotFound {
            resource: Resource::Snapshot,
        })?;
    let transcript = ambre_protocol::snapshot_confirm::confirm_transcript(
        ambre_protocol::snapshot_confirm::Confirmed {
            document_id: doc_id,
            snapshot_id: snap_id,
            covered_seq: snap.covered_seq,
            author: &snap.author_pubkey,
            blob: &req.blob,
            head: req.head,
        },
    );
    let signature = Signature::from_bytes(req.signature.as_array());
    VerifyingKey::from_bytes(auth.signing_pubkey.as_array())
        .and_then(|key| key.verify_strict(transcript.as_bytes(), &signature))
        .map_err(|_| AppError::InvalidSignature)?;
    let confirmation = db::SignedConfirmation {
        confirmer: auth.signing_pubkey,
        signature: req.signature,
        head: req.head,
        blob: Some(req.blob),
    };
    let status = db::confirm_snapshot(&state.db, &doc_id, &snap_id, &confirmation)
        .await?
        .ok_or(AppError::NotFound {
            resource: Resource::Snapshot,
        })?;
    if status != db::SnapshotStatus::Confirmed {
        return Ok(axum::Json(ConfirmedSnapshotJson { folded: None }));
    }
    let Some(fold) = db::settle_fold(&state.db, &doc_id, &snap_id).await? else {
        return Ok(axum::Json(ConfirmedSnapshotJson { folded: None }));
    };
    for key in &fold.dropped_keys {
        let deleted = state
            .s3
            .delete_object()
            .bucket(state.s3_bucket.as_str())
            .key(key);
        if let Err(e) = deleted.send().await {
            tracing::warn!(error = %e, "replaced snapshot: S3 delete failed");
        }
    }
    if !crate::redis_ops::seal_folded(&state.redis, &fold.amendments, fold.folded_seq).await? {
        return Ok(axum::Json(ConfirmedSnapshotJson { folded: None }));
    }
    crate::deletion::delete_document(&state, &fold.amendments).await?;
    tracing::debug!(document_id = %doc_id, amendments = %fold.amendments, "folded amendments erased");
    Ok(axum::Json(ConfirmedSnapshotJson {
        folded: Some(fold.amendments),
    }))
}

/// A signed mismatch report (`AUTHOR-023`).
#[derive(serde::Deserialize)]
pub struct ReportSnapshotRequest {
    /// The reporter's Ed25519 signature over
    /// [`ambre_protocol::snapshot_report::report_transcript`], hex.
    pub signature: FixedBytes<ambre_core::Signature>,
}

/// Drops a pending snapshot a member found at odds with its deltas (`SRV-133`).
/// Every delta stays (`SRV-135`), and the reporter is asked for the next
/// snapshot (`SRV-134`). A snapshot somebody confirmed stays: one report
/// does not outweigh a check that passed.
pub async fn report_snapshot(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: PathId<(Id<Document>, Id<Snapshot>)>,
    body: Json<ReportSnapshotRequest>,
) -> Result<impl IntoResponse, AppError> {
    let (doc_id, snap_id) = ids.into_inner();
    let req = body.into_inner();
    use ed25519_dalek::{Signature, VerifyingKey};
    db::get_document_member(&state.db, &doc_id, &auth.user_id)
        .await?
        .ok_or(AppError::Forbidden)?;
    let snap = db::get_snapshot(&state.db, &doc_id, &snap_id)
        .await?
        .ok_or(AppError::NotFound {
            resource: Resource::Snapshot,
        })?;
    let author = snap.author_pubkey;
    let signature = Signature::from_bytes(req.signature.as_array());
    let transcript = ambre_protocol::snapshot_report::report_transcript(doc_id, snap_id, &author);
    VerifyingKey::from_bytes(auth.signing_pubkey.as_array())
        .and_then(|key| key.verify_strict(transcript.as_bytes(), &signature))
        .map_err(|_| AppError::InvalidSignature)?;
    if snap.status != db::SnapshotStatus::Pending {
        return Ok(axum::http::StatusCode::NO_CONTENT);
    }
    if let Some(dropped) = db::drop_pending_snapshot(&state.db, &doc_id, &snap_id).await? {
        tracing::debug!(document_id = %doc_id, snapshot_id = %snap_id, "snapshot reported, dropped");
        let key = dropped.s3_key;
        if let Err(e) = state
            .s3
            .delete_object()
            .bucket(state.s3_bucket.as_str())
            .key(&key)
            .send()
            .await
        {
            tracing::warn!(error = %e, "reported snapshot: S3 delete failed");
        }
        // Every member sees who sealed it and who reported it (the Murmure
        // segments spec).
        let shown = crate::payload::StoredPayload::server_msg(
            &ambre_protocol::ws::WsServerMsg::SnapshotDropped {
                document_id: doc_id,
                snapshot_id: snap_id,
                author,
                reporter: auth.signing_pubkey,
                after: dropped.after,
            },
        );
        let _ = crate::redis_ops::doc_broadcast(&state.redis, &doc_id, &shown).await;
        let ask = crate::payload::StoredPayload::server_msg(
            &ambre_protocol::ws::WsServerMsg::SnapshotRequired {
                document_id: doc_id,
            },
        );
        let _ = crate::redis_ops::user_broadcast(&state.redis, &auth.user_id, &ask).await;
    }
    Ok(axum::http::StatusCode::NO_CONTENT)
}

/// Request to confirm a snapshot upload. The server inserts metadata and
/// broadcasts `SnapshotAvailable` to all subscribers. It names no snapshot
/// id: the relay mints one (`SRV-247`).
#[derive(serde::Deserialize)]
pub struct CreateSnapshotRequest {
    pub author_pubkey: FixedBytes<PublicKey>,
    /// No client builds a parent proof yet, so one that arrives is refused
    /// rather than stored unread (`SRV-228`). `null` reads as none.
    pub parent_snapshot_proof: Option<serde::de::IgnoredAny>,
    pub s3_key: ambre_core::ObjectKey,
    /// Highest delta `seq` the snapshot author had applied at upload time.
    /// Defaults to 0 for older clients (full replay preserved).
    #[serde(default)]
    pub covered_seq: ambre_core::Seq<ambre_core::Relay>,
}
#[derive(serde::Serialize)]
pub struct CreateSnapshotResponse {
    #[serde(with = "ambre_core::serde_id::text")]
    pub snapshot_id: Id<Snapshot>,
}

pub async fn create_snapshot(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: PathId<Id<Document>>,
    body: Json<CreateSnapshotRequest>,
) -> Result<impl IntoResponse, AppError> {
    let doc_id = ids.into_inner();
    let req = body.into_inner();
    let s = auth;
    let m = db::get_document_member(&state.db, &doc_id, &s.user_id)
        .await?
        .ok_or(AppError::Forbidden)?;
    if !m.role.can_write_document() {
        return Err(AppError::Forbidden);
    }

    // The `s3_key` is client-supplied; it MUST resolve inside this document's own
    // snapshot prefix. Otherwise a writer could register a row pointing at another
    // document's blob, later downloadable by this document's members (IDOR).
    // The key names the id the upload link minted, and the blob seals it.
    // The row takes it, so an open can check the blob it is served (`SRV-247`).
    let Some(minted) = s3::snapshot_id_of_key(&state.config.s3_env_prefix, &doc_id, &req.s3_key)
    else {
        return Err(AppError::BadRequest("invalid s3_key for document".into()));
    };

    // Bind the snapshot author to the session identity, like the WS `Update`
    // author-key check. Each user has one signing key (the token's `spk` claim).
    // A member may only create a snapshot under their own key, never attribute
    // one to another member.
    if req.author_pubkey != s.signing_pubkey {
        return Err(AppError::Forbidden);
    }
    if req.parent_snapshot_proof.is_some() {
        return Err(AppError::BadRequest(
            "parent_snapshot_proof: no client builds one".into(),
        ));
    }

    // A snapshot cannot fold in a delta the relay never numbered. A horizon past
    // the counter would stop the relay asking for snapshots of the document.
    // A cold counter reads 0, so it refuses every horizon past 0 until a
    // subscribe reseeds it from the durable store (`SRV-289`).
    let last = crate::redis_ops::current_seq(&state.redis, &doc_id).await?;
    let covered = req.covered_seq;
    if covered > last {
        return Err(AppError::BadRequest(
            "covered_seq past the last delta".into(),
        ));
    }

    // On a store that does not verify the digest of a link, the row names a
    // copy no link reaches (`SRV-315`). The row lands first: a second record of
    // the id then fails before it copies over the first one's object.
    let stored = match state.config.snapshot_custody {
        s3::SnapshotCustody::StoreVerifies => req.s3_key.clone(),
        s3::SnapshotCustody::RelayCopies => {
            s3::format_s3_kept_snapshot_key(&state.config.s3_env_prefix, &doc_id, &minted)
        }
    };
    // A cap counts the length the store holds, read before the row. A link
    // whose upload has not landed counts nothing, so its record waits for it
    // (`SRV-383`). With no cap, the relay reads no length (`SRV-385`).
    let size = match state.config.storage_cap {
        crate::storage_cap::StorageCap::Unset => None,
        crate::storage_cap::StorageCap::Bytes(_) => Some(
            s3::object_size(&state.s3, &state.s3_bucket, &req.s3_key)
                .await?
                .ok_or(AppError::NotFound {
                    resource: crate::error::Resource::Snapshot,
                })?,
        ),
    };
    let sid = db::create_snapshot(
        &state.db,
        &doc_id,
        minted,
        &s.signing_pubkey,
        &stored,
        covered,
        size,
    )
    .await?;
    if stored != req.s3_key {
        // The row is pending, so no open is served it before the copy lands.
        if let Err(e) = s3::keep_snapshot(&state.s3, &state.s3_bucket, &req.s3_key, &stored).await {
            db::delete_snapshot(&state.db, &sid).await?;
            return Err(e);
        }
    }
    let msg = crate::payload::StoredPayload::server_msg(
        &ambre_protocol::ws::WsServerMsg::SnapshotAvailable {
            document_id: doc_id,
            snapshot_id: sid,
            covered_seq: covered,
        },
    );
    let _ = crate::redis_ops::doc_broadcast(&state.redis, &doc_id, &msg).await;
    Ok(axum::Json(CreateSnapshotResponse { snapshot_id: sid }))
}

/// Request for the id of a snapshot to upload. `size` is the size of the
/// encrypted blob, refused here already when it passes `snapshot_max_size`.
#[derive(serde::Deserialize)]
pub struct SnapshotUploadIdRequest {
    #[serde(rename = "size_bytes")]
    pub size: ambre_core::Count<ambre_core::Octets>,
}

/// The id the relay minted for a snapshot. The client seals it in the blob,
/// then asks the upload link for the digest of that blob (`SRV-247`,
/// `SRV-313`).
#[derive(serde::Serialize)]
pub struct SnapshotUploadIdResponse {
    #[serde(with = "ambre_core::serde_id::text")]
    pub snapshot_id: Id<Snapshot>,
}

/// Request for a presigned snapshot upload URL. `size` is the size of the
/// encrypted snapshot blob. It is validated against `snapshot_max_size`, and
/// bound into the presigned PUT URL so the upload cannot exceed it. The link
/// also signs `checksum`, the SHA-256 digest of the blob, so the store takes
/// no other body through it (audit `P40`, `SRV-313`).
#[derive(serde::Deserialize)]
pub struct SnapshotUploadUrlRequest {
    #[serde(rename = "size_bytes")]
    pub size: ambre_core::Count<ambre_core::Octets>,
    #[serde(with = "ambre_core::serde_id::text")]
    pub snapshot_id: Id<Snapshot>,
    #[serde(rename = "sha256")]
    pub checksum: FixedBytes<ambre_core::ObjectChecksum>,
}

/// Presigned PUT URL for direct client-to-S3 upload of an encrypted snapshot,
/// and the id of the snapshot it writes. The client seals that id in the
/// blob, and the confirmation stores the row under it (`SRV-247`).
#[derive(serde::Serialize)]
pub struct SnapshotUploadUrlResponse {
    pub upload_url: ambre_core::Credential<ambre_core::PresignedUrl>,
    pub s3_key: ambre_core::ObjectKey,
    #[serde(with = "ambre_core::serde_id::text")]
    pub snapshot_id: Id<Snapshot>,
}

/// Refuses a caller that may not write `doc_id`, or a snapshot size outside
/// `1..=snapshot_max_size`.
async fn may_upload_snapshot(
    state: &AppState,
    doc_id: &Id<Document>,
    user: &Id<ambre_core::id::User>,
    size: ambre_core::Count<ambre_core::Octets>,
) -> Result<(), AppError> {
    let m = db::get_document_member(&state.db, doc_id, user)
        .await?
        .ok_or(AppError::Forbidden)?;
    if !m.role.can_write_document() {
        return Err(AppError::Forbidden);
    }
    if size == ambre_core::Count::<ambre_core::Octets>::new(0)
        || size > state.config.snapshot_max_size
    {
        return Err(AppError::PayloadTooLarge(format!(
            "snapshot size {} bytes outside 1..={}",
            size.get(),
            state.config.snapshot_max_size.get()
        )));
    }
    // A snapshot adds to the bytes of the owner of the document, whoever
    // writes it (`SRV-384`).
    crate::storage_cap::admit_write(state, doc_id, size).await
}

/// Mints the id of a snapshot to upload. The blob seals it before its digest
/// exists, so the upload link comes in a second request (`SRV-313`).
pub async fn snapshot_upload_id(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: PathId<Id<Document>>,
    body: Json<SnapshotUploadIdRequest>,
) -> Result<impl IntoResponse, AppError> {
    let doc_id = ids.into_inner();
    may_upload_snapshot(&state, &doc_id, &auth.user_id, body.into_inner().size).await?;
    Ok(axum::Json(SnapshotUploadIdResponse {
        snapshot_id: Id::<Snapshot>::mint(),
    }))
}

/// Signs the upload link of one snapshot blob: its size and its SHA-256
/// digest. An id that already names a snapshot of the document gets no link,
/// so no link writes over a stored snapshot (`SRV-313`).
pub async fn snapshot_upload_url(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: PathId<Id<Document>>,
    body: Json<SnapshotUploadUrlRequest>,
) -> Result<impl IntoResponse, AppError> {
    let doc_id = ids.into_inner();
    let req = body.into_inner();
    // Reject an oversized snapshot before handing out an upload URL. Bind the
    // declared size into the presigned PUT, so the actual upload cannot exceed
    // it.
    may_upload_snapshot(&state, &doc_id, &auth.user_id, req.size).await?;
    if db::get_snapshot(&state.db, &doc_id, &req.snapshot_id)
        .await?
        .is_some()
    {
        return Err(AppError::Conflict {
            detail: "the document already holds this snapshot".to_owned(),
        });
    }
    // One identifier, one digest: a second link for other bytes would put
    // them over the snapshot once it is recorded and confirmed (`SRV-414`,
    // audit `W608`).
    if db::pin_upload_digest(&state.db, &doc_id, &req.snapshot_id, &req.checksum).await?
        == db::DigestPin::Other
    {
        return Err(AppError::Conflict {
            detail: "this snapshot id is signed for other bytes".to_owned(),
        });
    }
    let key = s3::format_s3_snapshot_key(&state.config.s3_env_prefix, &doc_id, &req.snapshot_id);
    let url = s3::generate_presigned_upload_url(
        &state.s3,
        &state.s3_bucket,
        &key,
        state.config.presigned_url_ttl,
        req.size,
        Some(&req.checksum),
        state.config.s3_public_endpoint.as_ref(),
    )
    .await?;
    Ok(axum::Json(SnapshotUploadUrlResponse {
        upload_url: url,
        s3_key: key,
        snapshot_id: req.snapshot_id,
    }))
}

/// Request a presigned GET URL to download a specific snapshot blob.
#[derive(serde::Deserialize)]
pub struct SnapshotDownloadUrlRequest {
    #[serde(with = "ambre_core::serde_id::text")]
    pub snapshot_id: Id<Snapshot>,
}
#[derive(serde::Serialize)]
pub struct SnapshotDownloadUrlResponse {
    pub download_url: ambre_core::Credential<ambre_core::PresignedUrl>,
}

pub async fn snapshot_download_url(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: PathId<Id<Document>>,
    body: Json<SnapshotDownloadUrlRequest>,
) -> Result<impl IntoResponse, AppError> {
    let doc_id = ids.into_inner();
    let req = body.into_inner();
    let s = auth;
    db::get_document_member(&state.db, &doc_id, &s.user_id)
        .await?
        .ok_or(AppError::Forbidden)?;
    let snap_id = req.snapshot_id;
    // Resolve the snapshot scoped to the path document. A member of doc A must
    // never obtain a download URL for a snapshot of doc B (cross-document IDOR).
    let snap = db::get_snapshot(&state.db, &doc_id, &snap_id)
        .await?
        .ok_or(AppError::NotFound {
            resource: Resource::Snapshot,
        })?;
    let url = s3::generate_presigned_download_url(
        &state.s3,
        &state.s3_bucket,
        &snap.s3_key,
        state.config.presigned_url_ttl,
        state.config.s3_public_endpoint.as_ref(),
    )
    .await?;
    Ok(axum::Json(SnapshotDownloadUrlResponse {
        download_url: url,
    }))
}

/// Query parameters for delta retrieval (reconnect catch-up).
#[derive(serde::Deserialize)]
pub struct DeltasQuery {
    pub after_seq: Option<ambre_core::Seq<ambre_core::Relay>>,
    #[serde(default, deserialize_with = "db::clamped_limit")]
    pub limit: Option<ambre_core::Bounded<db::QueryLimit>>,
}
/// One delta entry in the response list.
#[derive(serde::Serialize)]
pub struct DeltaEntry {
    pub seq: ambre_core::Seq<ambre_core::Relay>,
    pub clock: ambre_protocol::messages::Seq<ambre_protocol::messages::DeltaAuthor>,
    pub author_pubkey: FixedBytes<PublicKey>,
    /// The object of its own, for a delta over the inline size. A delta in the
    /// hot tail or in a batch has none, and is read over the socket replay.
    pub s3_key: Option<ambre_core::ObjectKey>,
}
#[derive(serde::Serialize)]
pub struct DeltasResponse {
    pub deltas: Vec<DeltaEntry>,
}

pub async fn get_deltas(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: PathId<Id<Document>>,
    Query(params): Query<DeltasQuery>,
) -> Result<impl IntoResponse, AppError> {
    let doc_id = ids.into_inner();
    let s = auth;
    db::get_document_member(&state.db, &doc_id, &s.user_id)
        .await?
        .ok_or(AppError::Forbidden)?;
    let after = params
        .after_seq
        .unwrap_or(ambre_core::Seq::<ambre_core::Relay>::ZERO);
    // The page size arrives clamped (M16): an unbounded `limit` would force a
    // full-table scan of `updates` and a large response allocation.
    let limit = params.limit.unwrap_or_default();
    let updates = db::get_updates_after(&state.db, &doc_id, after, limit).await?;
    let deltas: Vec<_> = updates
        .into_iter()
        .map(|u| DeltaEntry {
            seq: u.seq,
            clock: u.clock,
            author_pubkey: u.author_pubkey,
            s3_key: u.s3_key,
        })
        .collect();
    Ok(axum::Json(DeltasResponse { deltas }))
}

#[cfg(test)]
mod tests {
    use super::DeltasQuery;
    use ambre_core::Bounded;

    /// The page size of the route's own query, decoded as axum decodes it.
    fn limit_of(uri: &'static str) -> Option<Option<u32>> {
        axum::extract::Query::<DeltasQuery>::try_from_uri(&axum::http::Uri::from_static(uri))
            .map(|query| query.0.limit.map(Bounded::get))
            .ok()
    }

    /// A delta page query is clamped, never refused, for an integer out of
    /// range (`SRV-075`).
    #[test]
    fn a_delta_page_query_clamps_its_limit() {
        assert_eq!(limit_of("/deltas?limit=5000"), Some(Some(1000)));
        assert_eq!(limit_of("/deltas?limit=-2"), Some(Some(1)));
        assert_eq!(limit_of("/deltas?limit=0"), Some(Some(1)));
        assert_eq!(limit_of("/deltas?limit=250"), Some(Some(250)));
        assert_eq!(limit_of("/deltas"), Some(None));
        assert_eq!(limit_of("/deltas?limit=many"), None);
    }
}
