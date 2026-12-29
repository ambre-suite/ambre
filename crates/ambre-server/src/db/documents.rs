// ambre-server/src/db/documents.rs
// Document rows and document CRUD queries.

use super::storage::stored_bytes;
use super::*;
use ambre_core::Flag as _;
use ambre_core::StoredAsI64;
use ambre_core::{Instant, Relayed, UnixSec};

/// Row returned by `SELECT * FROM documents`.
#[derive(Debug)]
pub struct DocumentRow {
    pub id: Id<Document>,
    pub owner_id: Id<User>,
    pub doc_type: ambre_core::DocType,
    pub name_enc: Option<ambre_core::Encoded<ambre_core::SealedName>>,
}

/// Document joined with the caller's membership row.
#[derive(Debug)]
pub struct DocumentSummaryRow {
    pub id: Id<Document>,
    pub owner_id: Id<User>,
    pub doc_type: ambre_core::DocType,
    pub name_enc: Option<ambre_core::Encoded<ambre_core::SealedName>>,
    /// The relay's clock when it last wrote the row (`SRV-243`).
    pub updated_at: Instant<Relayed>,
    /// The relay's clock when it created the row, which dates its expiry
    /// under a retention (`SRV-379`).
    pub created_at: Instant<Relayed>,
    pub role: ambre_core::Role,
    pub doc_key_enc: ambre_core::Encoded<ambre_core::WrappedDocKey>,
    /// Exchange public key of the member who wrapped the caller's `doc_key_enc`
    /// (the inviter, or the owner at creation). `None` for a self-wrapped owner
    /// row on older data; the client then falls back to its own key.
    pub wrapper_exchange_pubkey: Option<FixedBytes<ambre_core::ExchangePublicKey>>,
    /// The signing key of whoever wrapped the caller's copy, which a wrap of
    /// version 2 binds (`SRV-420`). `None` as `wrapper_exchange_pubkey` is.
    pub wrapper_signing_pubkey: Option<FixedBytes<ambre_core::PublicKey>>,
    /// Total number of members on the document (routing metadata, plaintext).
    /// `> 1` means the document is shared.
    pub member_count: ambre_core::Count<ambre_core::Members>,
    /// When an owner put the document in the trash (`SRV-456`). `None` for a
    /// live document.
    pub trashed_at: Option<Instant<Relayed>>,
    /// The bytes the document holds in the trash, as the storage cap counts
    /// them, a channel and a space with all they group. `None` for a live
    /// document.
    pub stored: Option<ambre_core::Count<ambre_core::Octets>>,
    /// The channel a `meta` in the trash stands for. `None` for any other
    /// document, and for a live one.
    pub channel: Option<ChannelPlaceRow>,
}

/// Which channel a listed `meta` stands for, and where it was.
#[derive(Debug, Clone, Copy)]
pub struct ChannelPlaceRow {
    pub channel: Id<Channel>,
    pub space: Option<Id<Space>>,
    pub visibility: ambre_core::Visibility,
}

/// Which documents of a user a listing reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shelf {
    /// Every live document the user is a member of.
    Live,
    /// Every document in the trash that the user decides on (`SRV-456`,
    /// `SRV-500`). One whose erasure began is left out.
    Trash,
}

/// Fetches a document by id.
pub async fn get_document(
    pool: &PgPool,
    document_id: &Id<Document>,
) -> Result<Option<DocumentRow>, AppError> {
    let did = id_to_uuid(*document_id);
    let row = sqlx::query("SELECT id, owner_id, doc_type, name_enc FROM documents WHERE id = $1")
        .bind(did)
        .fetch_optional(pool)
        .await?;

    match row {
        Some(r) => Ok(Some(DocumentRow {
            id: r.try_get::<PgId, _>("id")?.into(),
            owner_id: r.try_get::<PgId, _>("owner_id")?.into(),
            doc_type: decode_doc_type(r.try_get("doc_type")?)?,
            name_enc: r
                .try_get::<Option<Vec<u8>>, _>("name_enc")?
                .map(ambre_core::Encoded::new),
        })),
        None => Ok(None),
    }
}

/// The instant the relay stamped on a row, in Unix milliseconds. The one
/// place a Postgres time becomes a relay instant, so `chrono` stays in `db/`.
///
/// # Errors
/// [`AppError::Internal`] for a time before the Unix epoch. Postgres writes
/// the column with `now()` alone, so such a time is a corrupt row. The
/// caller answers 500 and the log names the time (`SRV-244`).
pub(super) fn relayed_at(
    time: chrono::DateTime<chrono::Utc>,
) -> Result<Instant<Relayed>, AppError> {
    u64::try_from(time.timestamp_millis())
        .map(Instant::new)
        .map_err(|_| AppError::Internal(format!("a relay time before the Unix epoch: {time}")))
}

/// The columns of a listed document that both shelves answer.
macro_rules! summary {
    () => {
        "SELECT d.id, d.owner_id, d.doc_type, d.name_enc, d.updated_at, d.created_at, d.trashed_at, \
         dm.role, dm.doc_key_enc, \
         inv.exchange_pubkey AS wrapper_exchange_pubkey, inv.signing_pubkey AS wrapper_signing_pubkey, \
         (SELECT COUNT(*) FROM document_members dm2 WHERE dm2.document_id = d.id) AS member_count, "
    };
}

/// Lists the documents of `shelf` with role and doc_key_enc, the latest
/// written or the latest deleted first. The live ones are those the user is a
/// member of. The trash holds those they decide on, with each channel under
/// its `meta` (`SRV-501`).
pub async fn list_documents_for_user(
    pool: &PgPool,
    user_id: &Id<User>,
    shelf: Shelf,
) -> Result<Vec<DocumentSummaryRow>, AppError> {
    let uid = id_to_uuid(*user_id);
    // `inv` resolves the exchange pubkey of whoever wrapped our `doc_key_enc`,
    // so the client can ECDH-unwrap each doc key and decrypt the name for the
    // launcher. The correlated subquery counts members for the shared badge.
    const LIVE: &str = concat!(
        summary!(),
        "NULL::BIGINT AS stored, NULL::UUID AS channel_id, NULL::UUID AS space_id, false AS is_public \
         FROM documents d \
         INNER JOIN document_members dm ON dm.document_id = d.id \
         LEFT JOIN users inv ON inv.id = dm.invited_by \
         WHERE dm.user_id = $1 AND NOT dm.pending AND d.doc_type <> 'settings' \
           AND d.draft_since IS NULL AND NOT ",
        waits!(),
        " ORDER BY d.updated_at DESC",
    );
    // A row for each document the user decides on, with the key of the row
    // that says so. A public channel takes the key of its space (`SRV-501`).
    // A channel that waits with its space comes back with it, so it has no row.
    const TRASH: &str = concat!(
        summary!(),
        "(",
        stored_bytes!(
            "SELECT d.id UNION SELECT g.document_id FROM channel_documents g \
             JOIN channels gc ON gc.id = g.channel_id \
             WHERE gc.id = c.id OR gc.space_id = d.id"
        ),
        ")::BIGINT AS stored, c.id AS channel_id, c.space_id, COALESCE(c.is_public, false) AS is_public \
         FROM ",
        decided!("$1"),
        " y JOIN documents d ON d.id = y.id \
         JOIN document_members dm ON dm.document_id = y.via AND dm.user_id = $1 \
         LEFT JOIN users inv ON inv.id = dm.invited_by \
         LEFT JOIN channel_documents k ON k.document_id = d.id AND k.kind = 'meta' \
         LEFT JOIN channels c ON c.id = k.channel_id \
         LEFT JOIN documents s ON s.id = c.space_id \
         WHERE d.trashed_at IS NOT NULL AND s.trashed_at IS NULL AND d.draft_since IS NULL \
           AND NOT EXISTS (SELECT 1 FROM document_deletions x WHERE x.document_id = d.id) \
         ORDER BY d.trashed_at DESC",
    );
    let rows = sqlx::query(match shelf {
        Shelf::Live => LIVE,
        Shelf::Trash => TRASH,
    })
    .bind(uid)
    .fetch_all(pool)
    .await?;

    rows.into_iter()
        .map(|r| {
            Ok(DocumentSummaryRow {
                id: r.try_get::<PgId, _>("id")?.into(),
                owner_id: r.try_get::<PgId, _>("owner_id")?.into(),
                doc_type: decode_doc_type(r.try_get("doc_type")?)?,
                name_enc: r
                    .try_get::<Option<Vec<u8>>, _>("name_enc")?
                    .map(ambre_core::Encoded::new),
                updated_at: relayed_at(r.try_get("updated_at")?)?,
                created_at: relayed_at(r.try_get("created_at")?)?,
                role: decode_role(r.try_get("role")?)?,
                doc_key_enc: ambre_core::Encoded::new(r.try_get("doc_key_enc")?),
                wrapper_exchange_pubkey: decode_opt_exchange_key(
                    r.try_get("wrapper_exchange_pubkey")?,
                )?,
                wrapper_signing_pubkey: super::decode_opt_role(
                    r.try_get("wrapper_signing_pubkey")?,
                )?,
                member_count: decode_member_count(r.try_get("member_count")?)?,
                trashed_at: r
                    .try_get::<Option<_>, _>("trashed_at")?
                    .map(relayed_at)
                    .transpose()?,
                stored: r
                    .try_get::<Option<i64>, _>("stored")?
                    .map(ambre_core::Count::<ambre_core::Octets>::from_i64),
                channel: match r.try_get::<Option<uuid::Uuid>, _>("channel_id")? {
                    Some(channel) => Some(ChannelPlaceRow {
                        channel: uuid_row_to_id(channel),
                        space: r
                            .try_get::<Option<uuid::Uuid>, _>("space_id")?
                            .map(uuid_row_to_id),
                        visibility: ambre_core::Visibility::public_if(r.try_get("is_public")?),
                    }),
                    None => None,
                },
            })
        })
        .collect()
}

/// Whether a create call inserted its row, or found the id already taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Insertion {
    /// An idempotent retry, or another caller's id: the row was already there.
    Existing,
    /// This call inserted the row.
    Inserted,
}

/// Creates a document, optionally with a client-supplied id, and returns the full
/// row. Lazy creation: the WASM client generates the `Id<Document>` up front, and
/// only materializes the row on the first modification. Returns the row and
/// whether this call inserted it ([`Insertion::Existing`] when an idempotent
/// retry hit an existing id).
///
/// When `document_id` is provided the insert is idempotent (`ON CONFLICT DO
/// NOTHING`). A second call with the same id returns the existing row without
/// touching its `owner_id`. A different caller can never seize ownership of an id
/// that already exists.
pub async fn create_document(
    pool: &PgPool,
    owner_id: &Id<User>,
    doc_type: ambre_core::DocType,
    name_enc: Option<&ambre_core::Encoded<ambre_core::SealedName>>,
    document_id: Option<&Id<Document>>,
    draft: ambre_core::Draft,
) -> Result<(DocumentRow, Insertion), AppError> {
    let owner_uid = id_to_uuid(*owner_id);
    let doc_type = doc_type.as_str();

    let row_to_doc = |row: sqlx::postgres::PgRow| -> Result<DocumentRow, AppError> {
        Ok(DocumentRow {
            id: row.try_get::<PgId, _>("id")?.into(),
            owner_id: row.try_get::<PgId, _>("owner_id")?.into(),
            doc_type: decode_doc_type(row.try_get("doc_type")?)?,
            name_enc: row
                .try_get::<Option<Vec<u8>>, _>("name_enc")?
                .map(ambre_core::Encoded::new),
        })
    };

    match document_id {
        Some(did) => {
            let did = id_to_uuid(*did);
            // Idempotent insert: DO NOTHING returns no row on conflict.
            let inserted = sqlx::query(
                "INSERT INTO documents (id, owner_id, doc_type, name_enc, draft_since) VALUES ($1, $2, $3, $4, CASE WHEN $5 THEN now() END) ON CONFLICT (id) DO NOTHING RETURNING id, owner_id, doc_type, name_enc"
            )
            .bind(did)
            .bind(owner_uid)
            .bind(doc_type)
            .bind(name_enc.map(|v| v.as_bytes()))
            .bind(draft.as_bool())
            .fetch_optional(pool)
            .await?;

            match inserted {
                Some(row) => Ok((row_to_doc(row)?, Insertion::Inserted)),
                None => {
                    // Already existed: return it untouched (owner preserved).
                    let row = sqlx::query(
                        "SELECT id, owner_id, doc_type, name_enc FROM documents WHERE id = $1",
                    )
                    .bind(did)
                    .fetch_one(pool)
                    .await?;
                    Ok((row_to_doc(row)?, Insertion::Existing))
                }
            }
        }
        None => {
            let row = sqlx::query(
                "INSERT INTO documents (owner_id, doc_type, name_enc) VALUES ($1, $2, $3) RETURNING id, owner_id, doc_type, name_enc"
            )
            .bind(owner_uid)
            .bind(doc_type)
            .bind(name_enc.map(|v| v.as_bytes()))
            .fetch_one(pool)
            .await?;
            Ok((row_to_doc(row)?, Insertion::Inserted))
        }
    }
}

/// Updates the encrypted name of a document. A copy in the making takes its
/// name last, so the name ends the draft (`SRV-462`).
pub async fn rename_document(
    pool: &PgPool,
    document_id: &Id<Document>,
    name_enc: &ambre_core::Encoded<ambre_core::SealedName>,
) -> Result<(), AppError> {
    let did = id_to_uuid(*document_id);
    sqlx::query(
        "UPDATE documents SET name_enc = $2, updated_at = now(), draft_since = NULL WHERE id = $1",
    )
    .bind(did)
    .bind(name_enc.as_bytes())
    .execute(pool)
    .await?;
    Ok(())
}

/// A delete marked in the register and not finished: its rows may still be
/// there, and its second sweep is due at `sweep_due`.
#[derive(Debug)]
pub struct PendingDeletion {
    pub document_id: Id<Document>,
    pub sweep_due: Instant<UnixSec>,
    /// Whether the document row is still there: the delete stopped before its
    /// last step.
    pub rows_left: DocumentRows,
}

ambre_core::define_flag! {
    /// Whether the rows of a document whose delete is marked are still there.
    pub enum DocumentRows {
        /// The document row is gone: only the second sweep is left.
        Gone,
        /// The document row is there: the delete stopped before its last step.
        Left,
    }
}

/// Marks a document as being deleted, before anything of it goes (`SRV-165`).
/// A second mark keeps the later of the two sweeps, so a delete begun again
/// never sweeps before a link it handed out has expired.
///
/// It takes one document alone. A space and a channel go through the trash
/// (`super::begin_erasure`).
pub async fn begin_deletion(
    pool: &PgPool,
    document_id: &Id<Document>,
    sweep_due: Instant<UnixSec>,
) -> Result<(), AppError> {
    let mut tx = pool.begin().await?;
    begin_deletions_in(&mut tx, &[*document_id], sweep_due).await?;
    tx.commit().await?;
    Ok(())
}

/// Marks the delete of each of `documents` inside `tx`, as [`begin_deletion`]
/// marks one. The rows stay: the pass empties a marked document whose rows
/// are left, and forgets them last (`SRV-165`).
pub(super) async fn begin_deletions_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    documents: &[Id<Document>],
    sweep_due: Instant<UnixSec>,
) -> Result<(), AppError> {
    let documents: Vec<uuid::Uuid> = documents.iter().copied().map(id_to_uuid).collect();
    sqlx::query(
        "INSERT INTO document_deletions (document_id, sweep_due) \
         SELECT unnest($1::uuid[]), $2 \
         ON CONFLICT (document_id) DO UPDATE \
         SET sweep_due = GREATEST(document_deletions.sweep_due, EXCLUDED.sweep_due)",
    )
    .bind(&documents)
    .bind(sweep_due.to_i64_saturating())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Every delete still marked, the earliest sweep first, at most `limit`.
pub async fn pending_deletions(
    pool: &PgPool,
    limit: ambre_core::Bounded<QueryLimit>,
) -> Result<Vec<PendingDeletion>, AppError> {
    let rows: Vec<(uuid::Uuid, i64, bool)> = sqlx::query_as(
        "SELECT d.document_id, d.sweep_due, \
                EXISTS (SELECT 1 FROM documents WHERE id = d.document_id) \
         FROM document_deletions d ORDER BY d.sweep_due LIMIT $1",
    )
    .bind(i64::from(limit.get()))
    .fetch_all(pool)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, sweep_due, rows_left)| PendingDeletion {
            document_id: uuid_row_to_id(id),
            // A negative mark, which no relay writes, is due at once.
            sweep_due: Instant::<UnixSec>::from_i64(sweep_due),
            rows_left: DocumentRows::from_bool(rows_left),
        })
        .collect())
}

/// Drops the mark of a delete whose second sweep ran at `swept_at`, unless a
/// later mark pushed the sweep past it meanwhile.
pub async fn end_deletion(
    pool: &PgPool,
    document_id: &Id<Document>,
    swept_at: Instant<UnixSec>,
) -> Result<(), AppError> {
    sqlx::query("DELETE FROM document_deletions WHERE document_id = $1 AND sweep_due <= $2")
        .bind(id_to_uuid(*document_id))
        .bind(swept_at.to_i64_saturating())
        .execute(pool)
        .await?;
    Ok(())
}

/// Deletes a document and every row of it. The foreign keys cascade to the
/// members and the snapshots. The delta rows carry no foreign key, so that an
/// insert locks no document row (`SRV-274`). A trigger on `documents` removes
/// them in the same statement (`SRV-275`).
pub async fn delete_document(pool: &PgPool, document_id: &Id<Document>) -> Result<(), AppError> {
    sqlx::query("DELETE FROM documents WHERE id = $1")
        .bind(id_to_uuid(*document_id))
        .execute(pool)
        .await?;
    Ok(())
}

/// Removes the delta rows a late write inserted after its document went: a
/// write past its checks when the tombstone was set (`SRV-273`). The second
/// sweep of a delete calls it once the late-write window has passed.
pub async fn delete_late_deltas(
    pool: &PgPool,
    document_id: &Id<Document>,
) -> Result<ambre_core::Count<ambre_core::Deltas>, AppError> {
    let done = sqlx::query("DELETE FROM updates WHERE document_id = $1")
        .bind(id_to_uuid(*document_id))
        .execute(pool)
        .await?;
    Ok(ambre_core::Count::new(done.rows_affected()))
}

#[cfg(test)]
mod relayed_at_tests {
    use super::relayed_at;
    use ambre_core::{Instant, Relayed};

    #[test]
    fn a_relay_time_converts_to_its_unix_milliseconds() {
        let time = chrono::DateTime::from_timestamp_millis(1_767_312_245_123).unwrap();
        assert_eq!(
            relayed_at(time).unwrap(),
            Instant::<Relayed>::new(1_767_312_245_123)
        );
        let epoch = chrono::DateTime::from_timestamp_millis(0).unwrap();
        assert_eq!(relayed_at(epoch).unwrap(), Instant::<Relayed>::EPOCH);
    }

    #[test]
    fn a_relay_time_before_the_epoch_is_refused() {
        let before = chrono::DateTime::from_timestamp_millis(-1).unwrap();
        assert!(matches!(
            relayed_at(before),
            Err(crate::error::AppError::Internal(_))
        ));
    }
}
