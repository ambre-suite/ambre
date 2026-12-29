//! The state of a document in the trash, and the marks of its erasure
//! (`SRV-453`, `SRV-457` to `SRV-459`).
//!
//! A channel waits there by the date on its `meta`, and a space by the date on
//! its own document. The channels of a space in the trash wait with it and
//! take no date, so a restore brings back those that were live alone.

use super::*;
use ambre_core::StoredAsI64 as _;
use ambre_core::flag::Flag as _;
use ambre_core::{Encoded, Instant, SealedName, UnixSec};

/// Whether the document `d` waits in the trash: by its own date, or with the
/// space of its channel.
///
/// A macro rather than a `const`, so `concat!` keeps each query `&'static`.
macro_rules! waits {
    () => {
        "(d.trashed_at IS NOT NULL OR EXISTS (SELECT 1 FROM channel_documents wk \
           JOIN channels wc ON wc.id = wk.channel_id \
           JOIN documents ws ON ws.id = wc.space_id \
           WHERE wk.document_id = d.id AND ws.trashed_at IS NOT NULL))"
    };
}
pub(super) use waits;

/// The documents the user `$user` may delete, restore and erase, each as `id`
/// (`SRV-500`). `via` is the document whose row of the user says so.
///
/// An owner decides on a document, a space or a private channel. An owner of
/// the space decides on its public channels, and on a private one that holds
/// no owner. A channel is named by its `meta`.
macro_rules! decided {
    ($user:literal) => {
        concat!(
            "(SELECT m.document_id AS id, m.document_id AS via FROM document_members m \
               WHERE m.role = 'owner' AND m.user_id = ",
            $user,
            " AND NOT EXISTS (SELECT 1 FROM channel_documents k \
                 JOIN channels c ON c.id = k.channel_id \
                 WHERE k.document_id = m.document_id AND c.is_public AND c.space_id IS NOT NULL) \
             UNION ALL \
             SELECT k.document_id, m.document_id FROM document_members m \
               JOIN channels c ON c.space_id = m.document_id \
               JOIN channel_documents k ON k.channel_id = c.id AND k.kind = 'meta' \
               WHERE m.role = 'owner' AND m.user_id = ",
            $user,
            " AND (c.is_public OR NOT EXISTS (SELECT 1 FROM document_members o \
                 JOIN users u ON u.id = o.user_id \
                 WHERE o.document_id = k.document_id AND o.role = 'owner' \
                   AND u.deleted_at IS NULL)))"
        )
    };
}
pub(super) use decided;

/// Whether `user` may delete `document`, a channel by its `meta` (`SRV-500`).
///
/// # Errors
///
/// [`AppError::Database`] when the register cannot be read.
pub async fn decides(
    pool: &PgPool,
    document: &Id<Document>,
    user: &Id<User>,
) -> Result<bool, AppError> {
    Ok(sqlx::query_scalar(concat!(
        "SELECT EXISTS (SELECT 1 FROM ",
        decided!("$2"),
        " x WHERE x.id = $1)"
    ))
    .bind(id_to_uuid(*document))
    .bind(id_to_uuid(*user))
    .fetch_one(pool)
    .await?)
}

/// What a delete or a restore of one document reaches.
#[derive(Debug, PartialEq, Eq)]
pub struct Reach {
    /// Every document whose writes stop or start again.
    pub documents: Vec<Id<Document>>,
    /// The documents whose members are told: a space, and each `meta`.
    pub told: Vec<Id<Document>>,
}

/// What a delete or a restore of `document` reaches: itself, with every
/// document of its channel or of its channels. A channel of a space that waits
/// by its own date is left out, since nothing changes for it.
///
/// # Errors
///
/// [`AppError::Database`] when the register cannot be read.
pub async fn trash_reach(pool: &PgPool, document: &Id<Document>) -> Result<Reach, AppError> {
    let rows: Vec<(uuid::Uuid, bool)> = sqlx::query_as(
        "SELECT o.document_id, o.kind = 'meta' FROM channels c \
         JOIN channel_documents k ON k.channel_id = c.id AND k.kind = 'meta' \
         JOIN documents d ON d.id = k.document_id \
         JOIN channel_documents o ON o.channel_id = c.id \
         WHERE k.document_id = $1 OR (c.space_id = $1 AND d.trashed_at IS NULL) \
         ORDER BY o.document_id",
    )
    .bind(id_to_uuid(*document))
    .fetch_all(pool)
    .await?;
    let mut reach = Reach {
        documents: vec![*document],
        told: vec![*document],
    };
    for (id, is_meta) in rows {
        let id: Id<Document> = uuid_row_to_id(id);
        if id == *document {
            continue;
        }
        reach.documents.push(id);
        if is_meta {
            reach.told.push(id);
        }
    }
    Ok(reach)
}

/// Puts `document` in the trash. A second delete keeps the first date, so it
/// grants no new delay.
///
/// # Errors
///
/// [`AppError::Database`] when the register cannot be written.
pub async fn trash_document(
    pool: &PgPool,
    document: &Id<Document>,
    name: Option<&Encoded<SealedName>>,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE documents SET trashed_at = now(), name_enc = COALESCE($2, name_enc) \
         WHERE id = $1 AND trashed_at IS NULL",
    )
    .bind(id_to_uuid(*document))
    .bind(name.map(|name| name.as_bytes()))
    .execute(pool)
    .await?;
    Ok(())
}

/// What became of a restore.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restore {
    /// The document is live, now or since an earlier restore whose answer
    /// was lost.
    Live,
    /// The user owns no such document, or its erasure began.
    Absent,
}

/// Takes `document` out of the trash for `owner`, who decides on it
/// (`SRV-500`). Every other column and row
/// is as the delete left it. A document whose erasure began never comes back.
/// The update takes the lock of the row that [`begin_erasure`] holds, so one
/// of the two runs first (`SRV-458`).
///
/// # Errors
///
/// [`AppError::Database`] when the register cannot be written.
pub async fn restore_document(
    pool: &PgPool,
    document: &Id<Document>,
    owner: &Id<User>,
) -> Result<Restore, AppError> {
    let mut tx = pool.begin().await?;
    // The lock comes first, on its own: the mark is then read after the
    // erasure that held the lock committed it.
    sqlx::query("SELECT 1 FROM documents WHERE id = $1 FOR UPDATE")
        .bind(id_to_uuid(*document))
        .execute(&mut *tx)
        .await?;
    let done = sqlx::query(concat!(
        "UPDATE documents d SET trashed_at = NULL WHERE d.id = $1 \
           AND EXISTS (SELECT 1 FROM ",
        decided!("$2"),
        " y WHERE y.id = d.id) \
           AND NOT EXISTS (SELECT 1 FROM document_deletions x WHERE x.document_id = d.id)",
    ))
    .bind(id_to_uuid(*document))
    .bind(id_to_uuid(*owner))
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(if done.rows_affected() == 0 {
        Restore::Absent
    } else {
        Restore::Live
    })
}

/// Which documents an erasure takes: of the trash, or among the drafts.
#[derive(Debug, Clone, Copy)]
pub enum Erasure {
    /// One document `owner` chose.
    One(Id<User>, Id<Document>),
    /// Every document in the trash of `owner`.
    All(Id<User>),
    /// Those deleted before the date, at most as many as the limit.
    Overdue(Instant<UnixSec>, ambre_core::Bounded<crate::db::QueryLimit>),
    /// One copy `owner` gave up in the making (`SRV-463`).
    Draft(Id<User>, Id<Document>),
    /// The copies begun before the date and never finished.
    Stale(Instant<UnixSec>, ambre_core::Bounded<crate::db::QueryLimit>),
}

/// What an erasure took: one document, or one channel with every document it
/// grouped.
#[derive(Debug)]
pub struct Erased {
    /// The document whose members are told: a channel by its `meta`.
    pub told: Id<Document>,
    /// Every document marked, which the caller empties.
    pub documents: Vec<Id<Document>>,
}

/// Marks the delete of each document `erasure` takes, in one transaction, and
/// answers them. A space goes with each of its channels (`SRV-143`), and a
/// channel with each of its documents (`SRV-142`). A document out of the trash is never taken, so an erasure
/// that meets a restore takes nothing (`SRV-458`). From the mark on, the pass
/// finishes what a failure stops (`SRV-165`).
///
/// # Errors
///
/// [`AppError::Database`] when the register cannot be written. No document is
/// marked then.
pub async fn begin_erasure(
    pool: &PgPool,
    erasure: Erasure,
    sweep_due: Instant<UnixSec>,
) -> Result<Vec<Erased>, AppError> {
    let mut tx = pool.begin().await?;
    // A space is locked before its channels, as a leave of it locks them.
    const OWNED: &str = concat!(
        "SELECT d.id FROM documents d \
         WHERE d.id IN (SELECT y.id FROM ",
        decided!("$1"),
        " y) AND ($2::uuid IS NULL OR d.id = $2) \
           AND (d.draft_since IS NOT NULL) = $3 \
           AND (d.trashed_at IS NOT NULL OR d.draft_since IS NOT NULL) \
           AND NOT EXISTS (SELECT 1 FROM document_deletions x WHERE x.document_id = d.id) \
         ORDER BY EXISTS (SELECT 1 FROM spaces s WHERE s.id = d.id) DESC, d.id FOR UPDATE OF d"
    );
    let owned = |owner: Id<User>, one: Option<Id<Document>>, draft: ambre_core::Draft| {
        sqlx::query_scalar(OWNED)
            .bind(id_to_uuid(owner))
            .bind(one.map(id_to_uuid))
            .bind(draft.as_bool())
    };
    let taken: Vec<uuid::Uuid> = match erasure {
        Erasure::One(owner, document) => owned(owner, Some(document), ambre_core::Draft::Whole),
        Erasure::All(owner) => owned(owner, None, ambre_core::Draft::Whole),
        Erasure::Draft(owner, document) => {
            owned(owner, Some(document), ambre_core::Draft::InTheMaking)
        }
        // Two relays run the pass at once: each takes the rows the other
        // does not hold.
        Erasure::Overdue(before, limit) => sqlx::query_scalar(
            "SELECT d.id FROM documents d WHERE d.trashed_at < to_timestamp($1) \
               AND NOT EXISTS (SELECT 1 FROM document_deletions x WHERE x.document_id = d.id) \
             ORDER BY d.trashed_at LIMIT $2 FOR UPDATE SKIP LOCKED",
        )
        .bind(before.to_i64_saturating())
        .bind(i64::from(limit.get())),
        Erasure::Stale(before, limit) => sqlx::query_scalar(
            "SELECT d.id FROM documents d WHERE d.draft_since < to_timestamp($1) \
               AND NOT EXISTS (SELECT 1 FROM document_deletions x WHERE x.document_id = d.id) \
             ORDER BY d.draft_since LIMIT $2 FOR UPDATE SKIP LOCKED",
        )
        .bind(before.to_i64_saturating())
        .bind(i64::from(limit.get())),
    }
    .fetch_all(&mut *tx)
    .await?;
    let mut erased = Vec::with_capacity(taken.len());
    for document in taken.into_iter().map(uuid_row_to_id) {
        erase_in(&mut tx, document, sweep_due, &mut erased).await?;
    }
    tx.commit().await?;
    Ok(erased)
}

/// Marks the delete of `document` inside `tx`, with what it groups, and adds
/// what it took to `erased`.
async fn erase_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    document: Id<Document>,
    sweep_due: Instant<UnixSec>,
    erased: &mut Vec<Erased>,
) -> Result<(), AppError> {
    // The channel of a space erased just before went with it.
    if erased.iter().any(|gone| gone.told == document) {
        return Ok(());
    }
    if let Some(channel) = super::channel_membership::channel_of_meta(tx, document).await? {
        let documents =
            super::channel_membership::delete_channel_in(tx, channel.id, sweep_due).await?;
        erased.push(Erased {
            told: document,
            documents,
        });
        return Ok(());
    }
    let space = Id::<Space>::from_document(document);
    let channels =
        super::channel_membership::delete_space_channels_in(tx, space, sweep_due).await?;
    erased.extend(channels.into_iter().filter_map(|channel| {
        channel.meta.map(|told| Erased {
            told,
            documents: channel.documents,
        })
    }));
    super::documents::begin_deletions_in(tx, &[document], sweep_due).await?;
    erased.push(Erased {
        told: document,
        documents: vec![document],
    });
    Ok(())
}

/// Every user who holds a row of `document`, whom a delete, a restore and an
/// erasure tell (`SRV-455`).
///
/// # Errors
///
/// [`AppError::Database`] when the register cannot be read.
pub async fn members_of(pool: &PgPool, document: &Id<Document>) -> Result<Vec<Id<User>>, AppError> {
    let ids: Vec<uuid::Uuid> = sqlx::query_scalar(
        "SELECT user_id FROM document_members WHERE document_id = $1 ORDER BY user_id",
    )
    .bind(id_to_uuid(*document))
    .fetch_all(pool)
    .await?;
    Ok(ids.into_iter().map(uuid_row_to_id).collect())
}
