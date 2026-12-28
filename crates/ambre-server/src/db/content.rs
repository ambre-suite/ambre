// ambre-server/src/db/content.rs
// Snapshot and media rows and their queries (incl. compaction). The update
// rows live in `deltas.rs`.

use super::*;
use ambre_core::Count;
use ambre_core::StoredAsI64 as _;

/// Row from `snapshots`.
#[derive(Debug)]
pub struct SnapshotRow {
    pub id: Id<Snapshot>,
    pub author_pubkey: FixedBytes<ambre_core::PublicKey>,
    pub s3_key: ambre_core::ObjectKey,
    /// Highest delta `seq` folded into this snapshot. Clients gate their
    /// post-open `RequestMissing` on this value to skip the replayed history.
    pub covered_seq: ambre_core::Seq<ambre_core::Relay>,
    /// Who vouched for it (`SRV-126`).
    pub status: SnapshotStatus,
    /// The confirmation another member signed, `None` until one does
    /// (`SRV-284`).
    pub confirmation: Option<SignedConfirmation>,
}

pub use ambre_protocol::snapshot_confirm::SignedConfirmation;

pub use ambre_core::SnapshotStatus;

/// The stored spelling, which the migration checks (`SRV-180`).
fn parse_status(text: &str) -> Result<SnapshotStatus, AppError> {
    text.parse()
        .map_err(|error| AppError::Internal(format!("snapshot {error}")))
}

/// The columns [`snapshot_row`] reads, in one place for every query.
const SNAPSHOT_COLUMNS: &str = "id, author_pubkey, s3_key, covered_seq, status, confirmer_pubkey, \
     confirm_signature, confirm_head_position, confirm_head_digest, confirm_blob";

/// One `snapshots` row, read from [`SNAPSHOT_COLUMNS`].
fn snapshot_row(r: &sqlx::postgres::PgRow) -> Result<SnapshotRow, AppError> {
    let status: String = r.try_get("status")?;
    Ok(SnapshotRow {
        id: r.try_get::<PgId, _>("id")?.into(),
        author_pubkey: decode_key(r.try_get("author_pubkey")?)?,
        s3_key: ambre_core::ObjectKey::new(r.try_get("s3_key")?),
        covered_seq: decode_seq(r.try_get("covered_seq")?)?,
        status: parse_status(&status)?,
        confirmation: {
            // The migration sets both columns or neither, so one without the
            // other reads as a corrupt row.
            let confirmer: Option<Vec<u8>> = r.try_get("confirmer_pubkey")?;
            let signature: Option<Vec<u8>> = r.try_get("confirm_signature")?;
            match (confirmer, signature) {
                (None, None) => None,
                (Some(confirmer), Some(signature)) => Some(SignedConfirmation {
                    confirmer: decode_key(confirmer)?,
                    signature: FixedBytes::from_slice(&signature)
                        .map_err(|e| sqlx::Error::Decode(Box::new(e)))?,
                    head: {
                        // The log head the confirmer signed (`AUTHOR-038`). A
                        // negative place, or a digest of another length, is a
                        // decode error.
                        let position: Option<i64> = r.try_get("confirm_head_position")?;
                        let digest: Option<Vec<u8>> = r.try_get("confirm_head_digest")?;
                        position
                            .map(|position| {
                                let previous = digest
                                    .map(|digest| FixedBytes::from_slice(&digest))
                                    .transpose()
                                    .map_err(|e| sqlx::Error::Decode(Box::new(e)))?;
                                u64::try_from(position)
                                    .map(|position| ambre_protocol::LogHead {
                                        position: ambre_core::Seq::new(position),
                                        previous,
                                    })
                                    .map_err(|e| sqlx::Error::Decode(Box::new(e)))
                            })
                            .transpose()?
                    },
                    blob: decode_digest(r.try_get("confirm_blob")?)?,
                }),
                _ => {
                    return Err(AppError::Internal(
                        "a snapshot confirmation half stored".to_owned(),
                    ));
                }
            }
        },
    })
}

/// A digest column, `None` on a row older than the column.
fn decode_digest(
    stored: Option<Vec<u8>>,
) -> Result<Option<FixedBytes<ambre_core::SnapshotDigest>>, AppError> {
    Ok(stored
        .map(|digest| FixedBytes::from_slice(&digest))
        .transpose()
        .map_err(|e| sqlx::Error::Decode(Box::new(e)))?)
}

/// The snapshots an open is served that the member with the signing key
/// `member` sealed or confirmed (`SRV-490`). They are those of `document_id`,
/// and of each document of the channel when it is the `meta` of one. Each row
/// holds a signature over its digest.
///
/// The author's own signature proves a snapshot the member sealed. When the
/// relay has none, the confirmation of another member names that author too.
pub async fn standing_snapshots(
    pool: &PgPool,
    document_id: &Id<Document>,
    member: &FixedBytes<ambre_core::PublicKey>,
) -> Result<Vec<ambre_protocol::snapshot_confirm::ListedSnapshot>, AppError> {
    let rows = sqlx::query(&format!(
        "WITH scope AS ( \
           SELECT $1::uuid AS document_id \
           UNION SELECT o.document_id FROM channel_documents m \
             JOIN channel_documents o ON o.channel_id = m.channel_id \
             WHERE m.document_id = $1 AND m.kind = 'meta'), \
         served AS ( \
           (SELECT DISTINCT ON (document_id) * FROM snapshots \
             WHERE document_id IN (SELECT document_id FROM scope) AND status <> 'pending' \
             ORDER BY document_id, created_at DESC) \
           UNION (SELECT DISTINCT ON (document_id) * FROM snapshots \
             WHERE document_id IN (SELECT document_id FROM scope) AND status = 'confirmed' \
             ORDER BY document_id, created_at DESC)) \
         SELECT document_id, author_blob, author_signature, {SNAPSHOT_COLUMNS} FROM served \
         WHERE author_pubkey = $2 OR confirmer_pubkey = $2 ORDER BY document_id, created_at"
    ))
    .bind(id_to_uuid(*document_id))
    .bind(member.as_slice())
    .fetch_all(pool)
    .await?;
    let mut standing = Vec::with_capacity(rows.len());
    for r in &rows {
        let snapshot = snapshot_row(r)?;
        let signature: Option<Vec<u8>> = r.try_get("author_signature")?;
        let sealed = match (decode_digest(r.try_get("author_blob")?)?, signature) {
            (Some(blob), Some(signature)) if snapshot.author_pubkey == *member => {
                Some(SignedConfirmation {
                    confirmer: *member,
                    signature: FixedBytes::from_slice(&signature)
                        .map_err(|e| sqlx::Error::Decode(Box::new(e)))?,
                    head: None,
                    blob: Some(blob),
                })
            }
            _ => None,
        };
        let confirmation = sealed.or(snapshot.confirmation.filter(|c| c.blob.is_some()));
        if let Some(confirmation) = confirmation {
            standing.push(ambre_protocol::snapshot_confirm::ListedSnapshot {
                document_id: uuid_row_to_id(r.try_get("document_id")?),
                snapshot_id: snapshot.id,
                covered_seq: snapshot.covered_seq,
                author: snapshot.author_pubkey,
                confirmation,
            });
        }
    }
    Ok(standing)
}

/// How many snapshots of one document a compaction keeps.
pub enum Snapshots {}

impl ambre_core::NarrowCount for Snapshots {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("SnapshotCount");
}

pub use ambre_core::Deltas;

/// Inserts snapshot metadata under `snapshot_id`, the id the relay minted for
/// its upload link (`SRV-247`), and returns it. `size` is the length of the
/// blob the storage cap counts (`SRV-383`). It is `None` when no cap read
/// it, and the measure of a later start under a cap fills it (`SRV-390`).
///
/// # Errors
///
/// [`AppError::Conflict`] when a row already holds that id: a second
/// confirmation of one upload.
pub async fn create_snapshot(
    pool: &PgPool,
    document_id: &Id<Document>,
    snapshot_id: Id<Snapshot>,
    author_pubkey: &FixedBytes<ambre_core::PublicKey>,
    s3_key: &ambre_core::ObjectKey,
    covered_seq: ambre_core::Seq<ambre_core::Relay>,
    size: Option<ambre_core::Count<ambre_core::Octets>>,
) -> Result<Id<Snapshot>, AppError> {
    let did = id_to_uuid(*document_id);
    let inserted = sqlx::query(
        "INSERT INTO snapshots (id, document_id, author_pubkey, s3_key, covered_seq, size_bytes) VALUES ($1, $2, $3, $4, $5, $6) ON CONFLICT (id) DO NOTHING"
    )
    .bind(id_to_uuid(snapshot_id))
    .bind(did)
    .bind(author_pubkey.as_slice())
    .bind(s3_key.as_str())
    .bind(covered_seq.to_i64_saturating())
    .bind(size.map(|n| n.to_i64_saturating()))
    .execute(pool)
    .await?;
    if inserted.rows_affected() == 0 {
        return Err(AppError::Conflict {
            detail: "snapshot already stored".into(),
        });
    }
    Ok(snapshot_id)
}

/// Returns the snapshot an open is served: the most recent one somebody
/// confirmed, its author included (`SRV-128`). A pending one is never served.
pub async fn get_latest_snapshot(
    pool: &PgPool,
    document_id: &Id<Document>,
) -> Result<Option<SnapshotRow>, AppError> {
    let did = id_to_uuid(*document_id);
    let row = sqlx::query(&format!(
        "SELECT {SNAPSHOT_COLUMNS} FROM snapshots WHERE document_id = $1 \
         AND status <> 'pending' ORDER BY created_at DESC LIMIT 1"
    ))
    .bind(did)
    .fetch_optional(pool)
    .await?;
    row.as_ref().map(snapshot_row).transpose()
}

/// Returns the reference snapshot: the most recent one a member other than
/// its author confirmed (`SRV-131`).
pub async fn get_reference_snapshot(
    pool: &PgPool,
    document_id: &Id<Document>,
) -> Result<Option<SnapshotRow>, AppError> {
    let did = id_to_uuid(*document_id);
    let row = sqlx::query(&format!(
        "SELECT {SNAPSHOT_COLUMNS} FROM snapshots WHERE document_id = $1 \
         AND status = 'confirmed' ORDER BY created_at DESC LIMIT 1"
    ))
    .bind(did)
    .fetch_optional(pool)
    .await?;
    row.as_ref().map(snapshot_row).transpose()
}

/// Records that `confirmer` vouched for a snapshot, and returns its standing
/// after it, `None` when the document holds no such snapshot (`SRV-126`).
///
/// A member other than the author makes it `confirmed`. The author makes a
/// pending one `self`, unless a snapshot another author confirmed alone
/// already stands past the reference. The trim past the reference then drops
/// one author's deltas only, the ones that author's snapshot holds.
///
/// A pending snapshot stays pending while an older one an open is served folds
/// more deltas (`SRV-493`). An open is served the newest, and the relay may
/// have dropped the deltas between the two.
///
/// A snapshot of a locked segment is the final one, and only another member
/// confirms it (`SRV-118`). Its author's confirmation leaves it pending.
///
/// Another member's confirmation keeps the signature it carries, which the
/// caller has verified (`SRV-284`). The author's is kept apart, whatever the
/// standing, for the removal of that author alone (`SRV-490`). An open is
/// never served it: no open trusts a snapshot whole on its author's word.
pub async fn confirm_snapshot(
    pool: &PgPool,
    document_id: &Id<Document>,
    snapshot_id: &Id<Snapshot>,
    confirmation: &SignedConfirmation,
) -> Result<Option<SnapshotStatus>, AppError> {
    let did = id_to_uuid(*document_id);
    let sid = id_to_uuid(*snapshot_id);
    let blob = confirmation.blob.map(|blob| blob.as_slice().to_vec());
    sqlx::query(
        "UPDATE snapshots SET author_blob = $4, author_signature = $5 \
         WHERE id = $1 AND document_id = $2 AND author_pubkey = $3 \
           AND author_signature IS NULL AND $4 IS NOT NULL",
    )
    .bind(sid)
    .bind(did)
    .bind(confirmation.confirmer.as_slice())
    // The list serves no head beside this signature, so one that covers a
    // head is not kept.
    .bind(blob.as_ref().filter(|_| confirmation.head.is_none()))
    .bind(confirmation.signature.as_slice())
    .execute(pool)
    .await?;
    sqlx::query(
        "UPDATE snapshots s
         SET status = CASE WHEN s.author_pubkey = $3 THEN 'self' ELSE 'confirmed' END,
             confirmer_pubkey = CASE WHEN s.author_pubkey = $3 THEN NULL ELSE $3 END,
             confirm_signature = CASE WHEN s.author_pubkey = $3 THEN NULL ELSE $4 END,
             confirm_head_position = CASE WHEN s.author_pubkey = $3 THEN NULL ELSE $5 END,
             confirm_head_digest = CASE WHEN s.author_pubkey = $3 THEN NULL ELSE $6 END,
             confirm_blob = CASE WHEN s.author_pubkey = $3 THEN NULL ELSE $7 END
         WHERE s.id = $1 AND s.document_id = $2 AND NOT (
             s.status = 'pending' AND EXISTS (
                 SELECT 1 FROM snapshots o
                 WHERE o.document_id = s.document_id AND o.status <> 'pending'
                   AND o.created_at < s.created_at AND o.covered_seq > s.covered_seq
             )) AND (
             (s.author_pubkey <> $3 AND s.status <> 'confirmed')
             OR (s.author_pubkey = $3 AND s.status = 'pending' AND NOT EXISTS (
                 SELECT 1 FROM channel_documents c
                 WHERE c.document_id = s.document_id AND c.horizon IS NOT NULL
             ) AND NOT EXISTS (
                 SELECT 1 FROM snapshots o
                 WHERE o.document_id = s.document_id AND o.status = 'self'
                   AND o.author_pubkey <> s.author_pubkey
                   AND o.created_at > COALESCE(
                       (SELECT MAX(r.created_at) FROM snapshots r
                        WHERE r.document_id = s.document_id AND r.status = 'confirmed'),
                       '-infinity'::timestamptz))))",
    )
    .bind(sid)
    .bind(did)
    .bind(confirmation.confirmer.as_slice())
    .bind(confirmation.signature.as_slice())
    .bind(
        confirmation
            .head
            .map(|head| i64::try_from(head.position.get()).unwrap_or(i64::MAX)),
    )
    .bind(
        confirmation
            .head
            .and_then(|head| head.previous)
            .map(|digest| digest.as_slice().to_vec()),
    )
    .bind(blob)
    .execute(pool)
    .await?;
    let status: Option<String> =
        sqlx::query_scalar("SELECT status FROM snapshots WHERE id = $1 AND document_id = $2")
            .bind(sid)
            .bind(did)
            .fetch_optional(pool)
            .await?;
    status.as_deref().map(parse_status).transpose()
}

/// A snapshot a report dropped.
#[derive(Debug, PartialEq, Eq)]
pub struct DroppedSnapshot {
    /// Its object key, for the caller to delete.
    pub s3_key: ambre_core::ObjectKey,
    /// [`ambre_core::AfterDrop::Refinalize`] when it was the final snapshot
    /// of a segment, which is then to be finalized again.
    pub after: ambre_core::AfterDrop,
}

/// Drops a snapshot nobody confirmed yet (`SRV-133`). A confirmed one stays,
/// and so does every delta (`SRV-135`).
///
/// A final snapshot takes its finalization with it, in the same transaction.
/// The segment stays `final` and locked, and a new lease finalizes it again
/// at the same horizon (the Murmure segments spec).
pub async fn drop_pending_snapshot(
    pool: &PgPool,
    document_id: &Id<Document>,
    snapshot_id: &Id<Snapshot>,
) -> Result<Option<DroppedSnapshot>, AppError> {
    let (sid, did) = (id_to_uuid(*snapshot_id), id_to_uuid(*document_id));
    let mut tx = pool.begin().await?;
    let key: Option<String> = sqlx::query_scalar(
        "DELETE FROM snapshots WHERE id = $1 AND document_id = $2 AND status = 'pending' \
         RETURNING s3_key",
    )
    .bind(sid)
    .bind(did)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(s3_key) = key else {
        return Ok(None);
    };
    let cleared = sqlx::query(
        "UPDATE channel_documents SET final_snapshot = NULL, finalized_at = NULL \
         WHERE document_id = $1 AND final_snapshot = $2",
    )
    .bind(did)
    .bind(sid)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    tx.commit().await?;
    Ok(Some(DroppedSnapshot {
        s3_key: ambre_core::ObjectKey::new(s3_key),
        after: if cleared == 1 {
            ambre_core::AfterDrop::Refinalize
        } else {
            ambre_core::AfterDrop::Keep
        },
    }))
}

/// The highest delta a served snapshot of the document folds in, 0 with none.
/// What lies past it is the history an open replays (`SRV-038`).
pub async fn served_horizon(
    pool: &PgPool,
    document_id: &Id<Document>,
) -> Result<ambre_core::Seq<ambre_core::Relay>, AppError> {
    let horizon: Option<i64> = sqlx::query_scalar(
        "SELECT MAX(covered_seq) FROM snapshots WHERE document_id = $1 AND status <> 'pending'",
    )
    .bind(id_to_uuid(*document_id))
    .fetch_one(pool)
    .await?;
    Ok(horizon.map(decode_seq).transpose()?.unwrap_or_default())
}

/// Whether the snapshot an open is served outlives its author or its
/// confirmer, and `user` may seal the next one (`SRV-494`). They must write in
/// the document, and hold it up to `held`, at or past what it folds in. A locked segment takes no new
/// snapshot this way, for its author alone cannot make it served (`SRV-118`).
pub async fn outlives_its_member(
    pool: &PgPool,
    document_id: &Id<Document>,
    user: &Id<ambre_core::id::User>,
    held: ambre_core::Seq<ambre_core::Relay>,
) -> Result<bool, AppError> {
    let outlives: bool = sqlx::query_scalar(concat!(
        "WITH held AS ( \
           SELECT m.user_id, m.role, u.signing_pubkey AS key \
           FROM document_members m JOIN users u ON u.id = m.user_id \
           WHERE m.document_id = ",
        super::access_document!(),
        " AND NOT m.pending), \
         served AS ( \
           SELECT author_pubkey, confirmer_pubkey, covered_seq FROM snapshots \
           WHERE document_id = $1 AND status <> 'pending' ORDER BY created_at DESC LIMIT 1) \
         SELECT EXISTS (SELECT 1 FROM served s WHERE s.covered_seq <= $3 \
             AND (s.author_pubkey NOT IN (SELECT key FROM held WHERE key IS NOT NULL) \
               OR s.confirmer_pubkey NOT IN (SELECT key FROM held WHERE key IS NOT NULL))) \
           AND EXISTS (SELECT 1 FROM held WHERE user_id = $2 AND role IN ('owner', 'editor')) \
           AND NOT EXISTS (SELECT 1 FROM channel_documents \
             WHERE document_id = $1 AND horizon IS NOT NULL)"
    ))
    .bind(id_to_uuid(*document_id))
    .bind(id_to_uuid(*user))
    .bind(held.to_i64_saturating())
    .fetch_one(pool)
    .await?;
    Ok(outlives)
}

/// Fetches a specific snapshot by id, scoped to its owning document.
///
/// The `document_id` filter is a mandatory object-level authorization guard.
/// Records `digest` as the one digest the upload links of `snapshot_id` in
/// `document_id` are signed for, when no link was signed for it yet. Returns
/// whether `digest` is that digest (`SRV-414`, audit `W608`). The insert and
/// the read are one statement each, and the first insert wins a race.
///
/// # Errors
///
/// A database error.
pub async fn pin_upload_digest(
    pool: &PgPool,
    document_id: &Id<Document>,
    snapshot_id: &Id<Snapshot>,
    digest: &FixedBytes<ambre_core::ObjectChecksum>,
) -> Result<DigestPin, AppError> {
    let (doc, snap) = (id_to_uuid(*document_id), id_to_uuid(*snapshot_id));
    sqlx::query(
        "INSERT INTO snapshot_upload_digests (document_id, snapshot_id, sha256) VALUES ($1, $2, $3) \
         ON CONFLICT (document_id, snapshot_id) DO NOTHING",
    )
    .bind(doc)
    .bind(snap)
    .bind(digest.as_slice())
    .execute(pool)
    .await?;
    let pinned: Vec<u8> = sqlx::query_scalar(
        "SELECT sha256 FROM snapshot_upload_digests WHERE document_id = $1 AND snapshot_id = $2",
    )
    .bind(doc)
    .bind(snap)
    .fetch_one(pool)
    .await?;
    Ok(if pinned.as_slice() == digest.as_slice() {
        DigestPin::This
    } else {
        DigestPin::Other
    })
}

/// The digest an upload link of a snapshot id may be signed for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DigestPin {
    /// The digest asked is the one the id is pinned to.
    This,
    /// The id is pinned to another digest.
    Other,
}

/// Callers authorize membership on a document, and must only ever resolve
/// snapshots belonging to that same document (this prevents a cross-document
/// IDOR).
pub async fn get_snapshot(
    pool: &PgPool,
    document_id: &Id<Document>,
    snapshot_id: &Id<Snapshot>,
) -> Result<Option<SnapshotRow>, AppError> {
    let sid = id_to_uuid(*snapshot_id);
    let did = id_to_uuid(*document_id);
    let row = sqlx::query(&format!(
        "SELECT {SNAPSHOT_COLUMNS} FROM snapshots WHERE id = $1 AND document_id = $2"
    ))
    .bind(sid)
    .bind(did)
    .fetch_optional(pool)
    .await?;
    row.as_ref().map(snapshot_row).transpose()
}

/// Confirms a completed S3 upload by inserting a `media` row.
pub async fn insert_media(
    pool: &PgPool,
    document_id: &Id<Document>,
    uploaded_by: &Id<User>,
    content_hash: &ambre_core::Validated<ambre_core::ContentHash>,
    size: ambre_core::Count<ambre_core::Octets>,
    s3_key: &ambre_core::ObjectKey,
) -> Result<(), AppError> {
    let did = id_to_uuid(*document_id);
    let uid = id_to_uuid(*uploaded_by);
    // Idempotent like `insert_update`. The key is the document and the content
    // hash together. A retried `confirm` would otherwise raise a unique
    // violation and surface as a 500. So would two clients confirming the same
    // blob. The row is content-addressed, so a re-insert is a no-op, and the
    // same file in another document gets a row of its own (`SRV-058`). Each
    // uploader adds a claim of its own beside the row (`SRV-138`).
    let mut tx = pool.begin().await?;
    sqlx::query(
        "INSERT INTO media (id, document_id, uploaded_by, size_bytes, s3_key) VALUES ($1, $2, $3, $4, $5) ON CONFLICT (document_id, id) DO NOTHING"
    )
    .bind(content_hash.as_str())
    .bind(did)
    .bind(uid)
    .bind(i64::try_from(size.get()).unwrap_or(i64::MAX))
    .bind(s3_key.as_str())
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO media_uploaders (document_id, id, user_id) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
    )
    .bind(did)
    .bind(content_hash.as_str())
    .bind(uid)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

/// What an erase found, once the caller's claim is gone.
#[derive(Debug, PartialEq, Eq)]
pub enum MediaErase {
    /// The caller never uploaded this blob to this document (`SRV-140`).
    NotUploader,
    /// Another uploader still holds the blob, so the object stays.
    Kept,
    /// The last claim went: the object under this key must go with the row.
    Last { s3_key: ambre_core::ObjectKey },
}

/// Erases `user`'s claim on a blob of `document_id`, inside `tx`.
///
/// The media row is locked first, so a confirmation racing the erase waits
/// for it. The caller commits once the object is gone, so a failed object
/// delete leaves the row and the claim for a retry (`SRV-139`).
pub async fn erase_media_claim(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    document_id: &Id<Document>,
    user: &Id<User>,
    content_hash: &ambre_core::Validated<ambre_core::ContentHash>,
) -> Result<MediaErase, AppError> {
    let did = id_to_uuid(*document_id);
    let uid = id_to_uuid(*user);
    let s3_key: Option<String> = sqlx::query_scalar(
        "SELECT s3_key FROM media WHERE document_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(did)
    .bind(content_hash.as_str())
    .fetch_optional(&mut **tx)
    .await?;
    let Some(s3_key) = s3_key else {
        return Ok(MediaErase::NotUploader);
    };
    let claimed = sqlx::query(
        "DELETE FROM media_uploaders WHERE document_id = $1 AND id = $2 AND user_id = $3",
    )
    .bind(did)
    .bind(content_hash.as_str())
    .bind(uid)
    .execute(&mut **tx)
    .await?
    .rows_affected();
    if claimed == 0 {
        return Ok(MediaErase::NotUploader);
    }
    let others: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM media_uploaders WHERE document_id = $1 AND id = $2)",
    )
    .bind(did)
    .bind(content_hash.as_str())
    .fetch_one(&mut **tx)
    .await?;
    if others {
        return Ok(MediaErase::Kept);
    }
    sqlx::query("DELETE FROM media WHERE document_id = $1 AND id = $2")
        .bind(did)
        .bind(content_hash.as_str())
        .execute(&mut **tx)
        .await?;
    Ok(MediaErase::Last {
        s3_key: ambre_core::ObjectKey::new(s3_key),
    })
}

/// Whether the media index records `content_hash` in `document_id`.
pub async fn document_holds_media(
    pool: &PgPool,
    document_id: &Id<Document>,
    content_hash: &ambre_core::Validated<ambre_core::ContentHash>,
) -> Result<bool, AppError> {
    let did = id_to_uuid(*document_id);
    let held: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM media WHERE document_id = $1 AND id = $2)",
    )
    .bind(did)
    .bind(content_hash.as_str())
    .fetch_one(pool)
    .await?;
    Ok(held)
}

/// Snapshot compacted to be deleted (id + S3 key for cleanup).
#[derive(Debug, sqlx::FromRow)]
pub struct CompactSnapshot {
    #[sqlx(try_from = "PgId")]
    pub id: Id<Snapshot>,
    #[sqlx(try_from = "String")]
    pub s3_key: ambre_core::ObjectKey,
}

/// Finds snapshots beyond the keep limit (oldest N) per document.
///
/// Returns a list of snapshot ids and their S3 keys that should be
/// deleted. Keeps at most `keep` snapshots per document (most recent
/// by created_at DESC). The reference snapshot and the latest self-confirmed
/// one stay whatever their rank, since an open checks the one against the
/// other (`SRV-131`).
pub async fn find_compactable_snapshots(
    pool: &PgPool,
    keep: Count<Snapshots>,
) -> Result<Vec<CompactSnapshot>, AppError> {
    let rows = sqlx::query_as::<_, CompactSnapshot>(
        "WITH ranked AS (
            SELECT id, s3_key,
                   ROW_NUMBER() OVER (PARTITION BY document_id ORDER BY created_at DESC) AS rn
            FROM snapshots
        ), held AS (
            (SELECT DISTINCT ON (document_id) id FROM snapshots
             WHERE status = 'confirmed' ORDER BY document_id, created_at DESC)
            UNION
            (SELECT DISTINCT ON (document_id) id FROM snapshots
             WHERE status = 'self' ORDER BY document_id, created_at DESC)
        )
        SELECT id, s3_key FROM ranked WHERE rn > $1 AND id NOT IN (SELECT id FROM held)",
    )
    .bind(i64::from(keep.get()))
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

/// Deletes a single snapshot row.
///
/// This does NOT touch `updates`. The `updates.snapshot_id` column carries no
/// foreign key, as the `updates` table of the initial schema states. The
/// column is an opaque client-side correlation tag with no cascade. Superseded deltas are trimmed
/// separately by [`purge_superseded_updates`]; the caller removes the S3 blob.
pub async fn delete_snapshot(pool: &PgPool, snapshot_id: &Id<Snapshot>) -> Result<(), AppError> {
    sqlx::query("DELETE FROM snapshots WHERE id = $1")
        .bind(id_to_uuid(*snapshot_id))
        .execute(pool)
        .await?;
    Ok(())
}

/// A confirmation by `confirmer` under a blank signature, for a test of the
/// database layer, which stores the signature its caller has verified.
#[cfg(test)]
pub(crate) fn vouched_by(confirmer: &FixedBytes<ambre_core::PublicKey>) -> SignedConfirmation {
    SignedConfirmation {
        confirmer: *confirmer,
        signature: FixedBytes::from_array([0; 64]),
        head: None,
        blob: None,
    }
}
