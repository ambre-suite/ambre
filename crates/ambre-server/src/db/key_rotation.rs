// ambre-server/src/db/key_rotation.rs
// The rotation of a document key: the removal that owes it, the chain of
// links, and the rewrap of every member who stays.

use super::*;
use ambre_core::{Instant, UnixSec};

/// Removes a member and re-wraps the new key for every member who stays, in
/// one transaction (`ambre-spec-key-rotation.md`, `SYNC-126`). Either both
/// land or neither does: a removal never stands without its rotation.
///
/// A removal from a space takes the member out of every channel of it, in
/// the same transaction (`SRV-136`). Those channels are answered.
pub async fn revoke_and_rotate(
    pool: &PgPool,
    document_id: &Id<Document>,
    user_id: &Id<User>,
    rotation: &Rotation<'_>,
    entries: &RemovalEntries,
    sweep_due: Instant<UnixSec>,
) -> Result<Option<SpaceLeave>, AppError> {
    let mut tx = pool.begin().await?;
    // The document row first, as every rotation takes it: two rotations of one
    // document queue on it instead of deadlocking on the member rows.
    lock_document(&mut tx, *document_id).await?;
    record_removal(&mut tx, *document_id, entries).await?;
    delete_member(&mut tx, *document_id, *user_id, None).await?;
    rewrap_members(&mut tx, *document_id, rotation).await?;
    let left = super::channel_membership::leave_space_channels_in(
        &mut tx,
        Id::<Space>::from_document(*document_id),
        *user_id,
        entries,
        sweep_due,
    )
    .await?;
    tx.commit().await?;
    Ok(left)
}

/// Appends a rotation's link, inside the caller's transaction and under the
/// document lock (`SYNC-118`). A link must start from the last key chained
/// (`SRV-193`). Otherwise another rotation landed first, and its key is the
/// one to replace.
async fn append_link(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    document_id: Id<Document>,
    link: &ambre_protocol::KeyLink,
) -> Result<(), AppError> {
    let document_id = id_to_uuid(document_id);
    let last: Option<Vec<u8>> = sqlx::query_scalar(
        "SELECT key_id FROM document_key_links WHERE document_id = $1 ORDER BY seq DESC LIMIT 1",
    )
    .bind(document_id)
    .fetch_optional(&mut **tx)
    .await?;
    if last
        .map(decode_key_id)
        .transpose()?
        .is_some_and(|last| last != link.previous)
    {
        return Err(AppError::Conflict {
            detail: "the key this rotation replaces is no longer the current one".into(),
        });
    }
    let bytes = link
        .encode()
        .map_err(|e| AppError::BadRequest(e.to_string()))?;
    let stored = sqlx::query(
        "INSERT INTO document_key_links (document_id, key_id, previous_key_id, link) \
         VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
    )
    .bind(document_id)
    .bind(link.key.as_array().as_slice())
    .bind(link.previous.as_array().as_slice())
    .bind(bytes.as_bytes())
    .execute(&mut **tx)
    .await?;
    if stored.rows_affected() == 0 {
        return Err(AppError::Conflict {
            detail: "a link from this key is already stored".into(),
        });
    }
    Ok(())
}

/// Every link of a document, in the order the rotations landed (`SYNC-117`).
/// A channel document reads the links of its access document, the channel's
/// `meta`, where every document of the channel finds them.
pub async fn document_key_links(
    pool: &PgPool,
    document_id: &Id<Document>,
) -> Result<Vec<ambre_core::Encoded<ambre_core::EncodedKeyLink>>, AppError> {
    let rows = sqlx::query_scalar::<_, Vec<u8>>(concat!(
        "SELECT link FROM document_key_links WHERE document_id = ",
        access_document!(),
        " ORDER BY seq"
    ))
    .bind(id_to_uuid(*document_id))
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(ambre_core::Encoded::new).collect())
}

/// Whether the document owes a rotation (`SRV-122`).
///
/// A document of a channel is sealed under the key of its `meta`, so it owes
/// the rotation its `meta` owes. A removal marks the `meta` alone, and the
/// relay then refuses each frame of the segment under the key the removed
/// member holds (`SRV-302`).
pub async fn rotation_owed(pool: &PgPool, document_id: &Id<Document>) -> Result<bool, AppError> {
    let owed: Option<bool> = sqlx::query_scalar(concat!(
        "SELECT d.rotation_owed OR a.rotation_owed FROM documents d, documents a \
         WHERE d.id = $1 AND a.id = ",
        access_document!()
    ))
    .bind(id_to_uuid(*document_id))
    .fetch_optional(pool)
    .await?;
    Ok(owed.unwrap_or(false))
}

/// Atomically replaces all `doc_key_enc` values for a document inside a transaction.
///
/// Called after key rotation: the caller computes new encrypted keys for
/// each remaining member and this function applies them all at once.
pub async fn rotate_document_keys(
    pool: &PgPool,
    document_id: &Id<Document>,
    rotation: &Rotation<'_>,
) -> Result<(), AppError> {
    let mut tx = pool.begin().await?;
    lock_document(&mut tx, *document_id).await?;
    rewrap_members(&mut tx, *document_id, rotation).await?;
    tx.commit().await?;
    Ok(())
}

/// One rotation of a document key. It names who rotates, the new key wrapped
/// for each member who stays, the members named, and the link that signs it.
pub struct Rotation<'a> {
    pub rotated_by: &'a Id<User>,
    pub keys: &'a [(Id<User>, ambre_core::Encoded<ambre_core::WrappedDocKey>)],
    pub members: &'a [Id<User>],
    pub link: &'a ambre_protocol::KeyLink,
}

/// Stores the rotation's link and writes each member's new wrapped copy. It
/// clears the document's debt (`SRV-124`, `SYNC-118`), inside the caller's
/// transaction and under its document lock.
///
/// `members` are the members the rotation read before it wrapped. A member
/// outside them joined since and holds no copy of the new key. It would keep
/// the one the relay now refuses, so the rotation is refused whole (`SRV-167`).
/// So is a rotation whose `keys` leave out a current member (`SRV-299`).
async fn rewrap_members(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    document_id: Id<Document>,
    rotation: &Rotation<'_>,
) -> Result<(), AppError> {
    let Rotation {
        rotated_by,
        keys,
        members,
        link,
    } = *rotation;
    let did = id_to_uuid(document_id);
    let rotator_uuid = id_to_uuid(*rotated_by);
    // The same rows the member list serves (`SRV-163`): an account without
    // keys is in neither, so it cannot hold a rotation back.
    let current: Vec<uuid::Uuid> = sqlx::query_scalar(
        "SELECT dm.user_id FROM document_members dm INNER JOIN users u ON u.id = dm.user_id \
         WHERE dm.document_id = $1 AND u.signing_pubkey IS NOT NULL",
    )
    .bind(did)
    .fetch_all(&mut **tx)
    .await?;
    let read: std::collections::HashSet<uuid::Uuid> =
        members.iter().map(|m| id_to_uuid(*m)).collect();
    if current.iter().any(|m| !read.contains(m)) {
        return Err(AppError::MembersChanged);
    }
    // Each member who stays takes a copy of the new key. A member left out
    // keeps a copy of the retired key alone, and loses the document from this
    // rotation on. The debt would still read settled (`SRV-299`).
    let copied: std::collections::HashSet<uuid::Uuid> =
        keys.iter().map(|(user, _)| id_to_uuid(*user)).collect();
    if current.iter().any(|m| !copied.contains(m)) {
        return Err(AppError::BadRequest(
            "a rotation carries a copy for every member".into(),
        ));
    }
    append_link(tx, document_id, link).await?;
    // The rotator re-wrapped every key with ITS exchange key, so it becomes the
    // new wrapper of record. Update `invited_by` alongside `doc_key_enc`, or
    // the ECDH unwrap would later use the stale inviter's key.
    for (user_id, key_enc) in keys {
        let uid = id_to_uuid(*user_id);
        sqlx::query("UPDATE document_members SET doc_key_enc = $3, invited_by = $4 WHERE document_id = $1 AND user_id = $2")
            .bind(did)
            .bind(uid)
            .bind(key_enc.as_bytes())
            .bind(rotator_uuid)
            .execute(&mut **tx)
            .await?;
    }
    sqlx::query("UPDATE documents SET rotation_owed = false WHERE id = $1")
        .bind(did)
        .execute(&mut **tx)
        .await?;
    // A channel's key is its `meta`'s. Every segment still open was sealed
    // under the key this rotation replaces, so each is locked once it is
    // closing (`SRV-147`).
    sqlx::query(
        "UPDATE channel_documents s SET key_retired = true FROM channel_documents m \
         WHERE m.document_id = $1 AND m.kind = 'meta' AND s.channel_id = m.channel_id \
           AND s.kind = 'segment' AND s.state IN ('active', 'closing')",
    )
    .bind(did)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
