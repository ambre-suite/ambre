//! The consent of a member added to a direct message, and the caps on what
//! one account creates, holds and is asked (audit `W641`).
//!
//! A member who shares no space with whoever adds them holds a pending row.
//! The access reads skip it, so the member sees nothing of the channel until
//! they accept. Every count below takes a lock on its account first, so two
//! adds that race never both pass the last free place.

use super::*;
use ambre_core::Count;
use ambre_core::{Instant, UnixSec};

/// Whether a member of a direct message reads it, or waits to be asked.
/// The member list names it by its lowercase word, so the creator can show
/// whom the channel still waits for (`SRV-445`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Consent {
    /// The member reads the channel: they accepted, or they share a space
    /// with whoever added them (`SRV-437`).
    Accepted,
    /// The member was asked, and sees nothing of the channel until they
    /// accept (`SRV-435`).
    Pending,
}

/// Where an invite adds its member, which decides the caps it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvitePlace {
    /// A document outside every channel: no cap.
    Document,
    /// The `meta` of a channel of a space (`SRV-442`).
    Channel,
    /// The `meta` of a direct message, which asks a stranger first
    /// (`SRV-437`).
    DirectMessage,
}

/// How many direct messages an account created.
pub enum DirectMessagesCreated {}

impl ambre_core::NarrowCount for DirectMessagesCreated {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("DirectMessagesCreatedCount");
}

/// How many channels hold a row of an account, pending or not.
pub enum ChannelRows {}

impl ambre_core::NarrowCount for ChannelRows {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("ChannelRowCount");
}

/// How many direct messages wait for an account to answer.
pub enum PendingRequests {}

impl ambre_core::NarrowCount for PendingRequests {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("PendingRequestCount");
}

/// The direct messages one account creates in a rolling day
/// (`ambre-spec-budgets.md` section 6, `SRV-441`).
pub const DIRECT_MESSAGES_PER_DAY: Count<DirectMessagesCreated> = Count::new(50);

/// The channels that hold a row of one account (`ambre-spec-budgets.md`
/// section 6, `SRV-442`).
pub const CHANNELS_PER_ACCOUNT: Count<ChannelRows> = Count::new(2000);

/// The requests that wait for one account (`ambre-spec-budgets.md` section
/// 6, `SRV-443`).
pub const PENDING_REQUESTS_PER_ACCOUNT: Count<PendingRequests> = Count::new(100);

/// Holds the counts of `user` until the transaction ends. A caller takes it
/// after every document lock it needs. It takes the accounts of one request
/// in identifier order, so no two transactions wait on each other.
async fn lock_account(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user: Id<User>,
) -> Result<(), AppError> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(format!("account:{}", id_to_uuid(user)))
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Refuses a new accepted channel row for `user` once the channels that hold
/// one reach [`CHANNELS_PER_ACCOUNT`] (`SRV-442`). A pending row counts
/// against the requests alone. Others write it unasked, so it never fills
/// the cap a member needs for the channels they chose (`SRV-446`). An accept
/// checks this cap again.
pub(super) async fn ensure_channel_room(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user: Id<User>,
) -> Result<(), AppError> {
    lock_account(tx, user).await?;
    let reached: bool = sqlx::query_scalar(
        "SELECT COUNT(*) >= $2 FROM document_members m \
         JOIN channel_documents d ON d.document_id = m.document_id AND d.kind = 'meta' \
         WHERE m.user_id = $1 AND NOT m.pending",
    )
    .bind(id_to_uuid(user))
    .bind(i64::from(CHANNELS_PER_ACCOUNT.get()))
    .fetch_one(&mut **tx)
    .await?;
    if reached {
        return Err(AppError::Conflict {
            detail: "the member holds the most channels an account may hold".into(),
        });
    }
    Ok(())
}

/// Refuses a new pending row for `user` once their requests reach
/// [`PENDING_REQUESTS_PER_ACCOUNT`] (`SRV-443`).
pub(super) async fn ensure_request_room(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user: Id<User>,
) -> Result<(), AppError> {
    lock_account(tx, user).await?;
    let reached: bool = sqlx::query_scalar(
        "SELECT COUNT(*) >= $2 FROM document_members WHERE user_id = $1 AND pending",
    )
    .bind(id_to_uuid(user))
    .bind(i64::from(PENDING_REQUESTS_PER_ACCOUNT.get()))
    .fetch_one(&mut **tx)
    .await?;
    if reached {
        return Err(AppError::Conflict {
            detail: "the member holds the most requests an account may hold".into(),
        });
    }
    Ok(())
}

/// Records a direct message `creator` creates, refused once they created
/// [`DIRECT_MESSAGES_PER_DAY`] in the last day (`SRV-441`). The record
/// outlives the channel, so a delete frees no place. A record older than a
/// day is dropped here, as no count reads it again.
pub(super) async fn record_direct_creation(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    creator: Id<User>,
) -> Result<(), AppError> {
    lock_account(tx, creator).await?;
    let user = id_to_uuid(creator);
    // Past the cap, the wait runs until the oldest creation of the day
    // leaves the window: the record at the cap, counted from the newest.
    let (reached, wait): (bool, Option<i64>) = sqlx::query_as(
        "SELECT COUNT(*) >= $2, \
                CEIL(EXTRACT(EPOCH FROM (MIN(created_at) + interval '1 day' - now())))::BIGINT \
         FROM (SELECT created_at FROM direct_message_creations \
               WHERE user_id = $1 AND created_at > now() - interval '1 day' \
               ORDER BY created_at DESC LIMIT $2) AS recent",
    )
    .bind(user)
    .bind(i64::from(DIRECT_MESSAGES_PER_DAY.get()))
    .fetch_one(&mut **tx)
    .await?;
    if reached {
        let seconds = wait.and_then(|w| u64::try_from(w).ok()).unwrap_or(1);
        return Err(AppError::TooManyRequests {
            detail: "the caller created the most direct messages of a day".into(),
            retry_after: ambre_core::TimeSpan::<ambre_core::Sec>::new(seconds),
        });
    }
    sqlx::query(
        "DELETE FROM direct_message_creations \
         WHERE user_id = $1 AND created_at <= now() - interval '1 day'",
    )
    .bind(user)
    .execute(&mut **tx)
    .await?;
    sqlx::query("INSERT INTO direct_message_creations (user_id) VALUES ($1)")
        .bind(user)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// The consent a direct message gives `member` when `adder` adds them:
/// accepted when a space holds a row of each, pending otherwise (`SRV-437`).
pub(super) async fn consent_of(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    adder: Id<User>,
    member: Id<User>,
) -> Result<Consent, AppError> {
    let shared: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM spaces s \
         JOIN document_members a ON a.document_id = s.id AND a.user_id = $1 AND NOT a.pending \
         JOIN document_members b ON b.document_id = s.id AND b.user_id = $2 AND NOT b.pending)",
    )
    .bind(id_to_uuid(adder))
    .bind(id_to_uuid(member))
    .fetch_one(&mut **tx)
    .await?;
    Ok(if shared {
        Consent::Accepted
    } else {
        Consent::Pending
    })
}

/// The consent of the row `user` holds on `document`, or `None` for no row.
pub(super) async fn row_consent(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    document: Id<Document>,
    user: Id<User>,
) -> Result<Option<Consent>, AppError> {
    let pending: Option<bool> = sqlx::query_scalar(
        "SELECT pending FROM document_members WHERE document_id = $1 AND user_id = $2",
    )
    .bind(id_to_uuid(document))
    .bind(id_to_uuid(user))
    .fetch_optional(&mut **tx)
    .await?;
    Ok(pending.map(|pending| {
        if pending {
            Consent::Pending
        } else {
            Consent::Accepted
        }
    }))
}

/// Marks the row `user` holds on `document` pending, inside `tx`.
pub(super) async fn mark_pending(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    document: Id<Document>,
    user: Id<User>,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE document_members SET pending = true WHERE document_id = $1 AND user_id = $2",
    )
    .bind(id_to_uuid(document))
    .bind(id_to_uuid(user))
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// One direct message that waits for its member to answer, as their
/// listing of requests reads it (`SRV-440`).
#[derive(Debug, PartialEq, Eq)]
pub struct DirectRequestRow {
    pub channel: Id<Channel>,
    pub meta: Id<Meta>,
    /// Who added the member: the inviter of record, which no rotation
    /// rewrites (`SRV-411`).
    pub from: Id<User>,
    pub from_name: ambre_core::Validated<ambre_core::DisplayName>,
    /// The display names of the other members, the caller left out, by
    /// name then id.
    pub peers: Vec<ambre_core::Validated<ambre_core::DisplayName>>,
}

/// Every direct message that waits for `user` to answer, oldest first. The
/// cap of [`PENDING_REQUESTS_PER_ACCOUNT`] bounds the answer.
pub async fn list_direct_requests(
    pool: &PgPool,
    user: &Id<User>,
) -> Result<Vec<DirectRequestRow>, AppError> {
    let rows = sqlx::query(
        "SELECT d.channel_id, d.document_id, m.admitted_by, u.display_name, \
         ARRAY(SELECT p.display_name FROM document_members o JOIN users p ON p.id = o.user_id \
           WHERE o.document_id = d.document_id AND o.user_id <> $1 \
           ORDER BY p.display_name, p.id) AS peers \
         FROM document_members m \
         JOIN channel_documents d ON d.document_id = m.document_id AND d.kind = 'meta' \
         JOIN users u ON u.id = m.admitted_by \
         WHERE m.user_id = $1 AND m.pending ORDER BY m.created_at, d.channel_id",
    )
    .bind(id_to_uuid(*user))
    .fetch_all(pool)
    .await?;
    rows.into_iter()
        .map(|r| {
            Ok(DirectRequestRow {
                channel: uuid_row_to_id(r.try_get("channel_id")?),
                meta: Id::<Meta>::from_document(uuid_row_to_id(r.try_get("document_id")?)),
                from: uuid_row_to_id(r.try_get("admitted_by")?),
                from_name: decode_display_name(r.try_get("display_name")?)?,
                peers: decode_display_names(r.try_get("peers")?)?,
            })
        })
        .collect()
}

/// The `meta` of `channel`, locked, when it holds a pending row of `user`.
/// The `meta` of `channel` while it holds a pending row of `user`. A decline
/// reads it before its transaction, and checks it again under the lock. The
/// route checks the decliner's entry against it.
pub async fn pending_direct_meta(
    pool: &PgPool,
    channel: &Id<Channel>,
    user: &Id<User>,
) -> Result<Option<Id<Document>>, AppError> {
    let meta: Option<uuid::Uuid> = sqlx::query_scalar(
        "SELECT d.document_id FROM channel_documents d \
         JOIN document_members m ON m.document_id = d.document_id \
         WHERE d.channel_id = $1 AND d.kind = 'meta' AND m.user_id = $2 AND m.pending",
    )
    .bind(id_to_uuid(*channel))
    .bind(id_to_uuid(*user))
    .fetch_optional(pool)
    .await?;
    Ok(meta.map(uuid_row_to_id))
}

/// The `meta` of `channel` and the role of the pending row `user` holds on
/// it, which a decline's entry names. `None` without such a row.
pub async fn pending_direct_head(
    pool: &PgPool,
    channel: &Id<Channel>,
    user: &Id<User>,
) -> Result<Option<(Id<Document>, ambre_core::Role)>, AppError> {
    let row: Option<(uuid::Uuid, String)> = sqlx::query_as(
        "SELECT d.document_id, m.role FROM channel_documents d \
         JOIN document_members m ON m.document_id = d.document_id \
         WHERE d.channel_id = $1 AND d.kind = 'meta' AND m.user_id = $2 AND m.pending",
    )
    .bind(id_to_uuid(*channel))
    .bind(id_to_uuid(*user))
    .fetch_optional(pool)
    .await?;
    row.map(|(meta, role)| Ok((uuid_row_to_id(meta), super::decode::decode_role(&role)?)))
        .transpose()
}

async fn pending_meta(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    channel: Id<Channel>,
    user: Id<User>,
) -> Result<Option<Id<Document>>, AppError> {
    let meta: Option<uuid::Uuid> = sqlx::query_scalar(
        "SELECT d.document_id FROM channel_documents d \
         JOIN document_members m ON m.document_id = d.document_id \
         WHERE d.channel_id = $1 AND d.kind = 'meta' AND m.user_id = $2 AND m.pending",
    )
    .bind(id_to_uuid(channel))
    .bind(id_to_uuid(user))
    .fetch_optional(&mut **tx)
    .await?;
    let Some(meta) = meta.map(uuid_row_to_id) else {
        return Ok(None);
    };
    super::members::lock_document(tx, meta).await?;
    Ok(Some(meta))
}

/// Makes the pending row of `user` on `channel` a member row (`SRV-438`).
/// Answers its `meta`, or `None` when no pending row of theirs is there.
pub async fn accept_direct_request(
    pool: &PgPool,
    channel: &Id<Channel>,
    user: &Id<User>,
) -> Result<Option<Id<Meta>>, AppError> {
    let mut tx = pool.begin().await?;
    let Some(meta) = pending_meta(&mut tx, *channel, *user).await? else {
        return Ok(None);
    };
    // The accept turns the row into a channel of the member's, which the
    // channel cap counts (`SRV-446`).
    ensure_channel_room(&mut tx, *user).await?;
    sqlx::query(
        "UPDATE document_members SET pending = false \
         WHERE document_id = $1 AND user_id = $2 AND pending",
    )
    .bind(id_to_uuid(meta))
    .bind(id_to_uuid(*user))
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Some(Id::<Meta>::from_document(meta)))
}

/// What a decline removed.
pub struct Declined {
    pub meta: Id<Meta>,
    /// The documents of the channel, marked for deletion when the decline
    /// took its last row (`SRV-142`), empty otherwise.
    pub deleted: Vec<Id<Document>>,
}

/// Deletes the pending row of `user` on `channel` (`SRV-439`). Answers
/// `None` when no pending row of theirs is there.
///
/// The member never read the key, as the relay served them none, so the
/// channel owes no rotation. A channel left with no row goes with its
/// documents, as a private channel goes with its last member.
pub async fn decline_direct_request(
    pool: &PgPool,
    channel: &Id<Channel>,
    user: &Id<User>,
    entries: &super::RemovalEntries,
    sweep_due: Instant<UnixSec>,
) -> Result<Option<Declined>, AppError> {
    // A row deleted with no entry leaves the log naming a member the table
    // holds no more. A later rotation would wrap for them (`SRV-439`).
    if entries.entry.is_none() {
        return Err(AppError::BadRequest(
            "a decline carries the decliner's signed removal".into(),
        ));
    }
    let mut tx = pool.begin().await?;
    let Some(meta) = pending_meta(&mut tx, *channel, *user).await? else {
        return Ok(None);
    };
    super::members::record_removal(&mut tx, meta, entries).await?;
    sqlx::query("DELETE FROM document_members WHERE document_id = $1 AND user_id = $2")
        .bind(id_to_uuid(meta))
        .bind(id_to_uuid(*user))
        .execute(&mut *tx)
        .await?;
    let empty: bool = sqlx::query_scalar(
        "SELECT NOT EXISTS (SELECT 1 FROM document_members WHERE document_id = $1)",
    )
    .bind(id_to_uuid(meta))
    .fetch_one(&mut *tx)
    .await?;
    let deleted = if empty {
        super::channel_membership::delete_channel_in(&mut tx, *channel, sweep_due).await?
    } else {
        Vec::new()
    };
    tx.commit().await?;
    Ok(Some(Declined {
        meta: Id::<Meta>::from_document(meta),
        deleted,
    }))
}
