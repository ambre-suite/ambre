// ambre-server/src/db/members.rs
// Document-member rows and membership queries. The rotation of the key lives
// in `key_rotation.rs`.

use super::*;
use ambre_core::{Instant, UnixSec};

/// Row from `document_members`.
#[derive(Debug)]
pub struct MemberRow {
    pub role: ambre_core::Role,
    pub doc_key_enc: ambre_core::Encoded<ambre_core::WrappedDocKey>,
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "only a test reads who invited the member")
    )]
    pub invited_by: Option<Id<User>>,
}

/// What a removal posted alone did, decided inside its transaction.
#[derive(Debug, PartialEq, Eq)]
pub enum Removed {
    /// The document owes a rotation (`SRV-122`).
    Owed,
    /// The key stays: every member of the space reads a public channel's key
    /// in the catalogue anyway (`SRV-122`).
    Kept,
    /// The last member left a channel that is not public, which went with
    /// every document it grouped (`SRV-142`). Each is marked for its delete,
    /// which the caller runs (`SRV-165`).
    ChannelDeleted(Vec<Id<Document>>),
    /// The document is a space. It owes a rotation, and the member left
    /// every channel of it too (`SRV-136`).
    SpaceLeft(SpaceLeave),
}

/// What leaving a space did to the channels of that space (`SRV-136`).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct SpaceLeave {
    /// The `meta` of each channel the member left and that stays.
    pub left: Vec<Id<Document>>,
    /// Those of them that owe a rotation: every channel that is not public.
    pub owed: Vec<Id<Document>>,
    /// Each channel the member was the last of, by its `meta`, with every
    /// document it grouped, marked for its delete (`SRV-142`).
    pub deleted: Vec<(Id<Document>, Vec<Id<Document>>)>,
}

/// `document_members` joined with `users` for display purposes. Carries the
/// member's public keys and their wrapped copy of the document key. A client
/// can then locate its own entry and unwrap the key, or rewrap on rotation.
#[derive(Debug)]
pub struct MemberWithUserRow {
    pub user_id: Id<User>,
    /// Whether the member read the channel or still waits to be asked
    /// (`SRV-445`).
    pub consent: super::Consent,
    pub email: ambre_core::Email,
    /// Whether the member's email was provider-verified vs self-asserted at
    /// the retired account setup (#3). Lets the member list flag an unverified peer for the
    /// TOFU out-of-band key check.
    pub email_verified: super::EmailProof,
    pub display_name: ambre_core::Validated<ambre_core::DisplayName>,
    pub role: ambre_core::Role,
    pub signing_pubkey: FixedBytes<ambre_core::PublicKey>,
    pub exchange_pubkey: FixedBytes<ambre_core::ExchangePublicKey>,
    pub doc_key_enc: ambre_core::Encoded<ambre_core::WrappedDocKey>,
    /// Exchange public key of the member who wrapped `doc_key_enc` (the inviter,
    /// or the member themselves for a self-wrap at creation). The recipient needs
    /// this peer key to perform the ECDH unwrap -- their own key is the wrong DH
    /// partner. `None` only for legacy rows with no `invited_by`.
    pub wrapper_exchange_pubkey: Option<FixedBytes<ambre_core::ExchangePublicKey>>,
    /// The X-Wing key of the account, `None` before it registered one
    /// (`SRV-420`).
    pub xwing_pubkey: Option<FixedBytes<ambre_core::XWingPublicKey>>,
    /// The ML-DSA-65 key of the account, `None` before it registered one
    /// (`SRV-420`).
    pub mldsa_pubkey: Option<FixedBytes<ambre_core::MlDsaPublicKey>>,
    /// The signing key of the member who wrapped `doc_key_enc`, which a wrap
    /// of version 2 binds (`SRV-420`).
    pub wrapper_signing_pubkey: Option<FixedBytes<ambre_core::PublicKey>>,
    /// The id of the member's avatar picture, `None` for the initials or for
    /// a member who has not accepted (`PROFILE-009`).
    pub avatar: Option<Id<ambre_core::id::Avatar>>,
}

/// One signed membership entry a request carries, checked by the route that
/// received it (`SRV-104`). `bytes` are stored as they came.
#[derive(Debug)]
pub struct LogEntry {
    /// The place the entry was signed for.
    pub position: ambre_core::Seq<ambre_protocol::LogPlaces>,
    pub bytes: ambre_core::Encoded<ambre_core::EncodedLogEntry>,
}

/// The entries a removal appends to the log: its own, then the cap
/// continuations that follow it at the next places (`SRV-339`). The route
/// checked each one. A removal of a document with no log carries none.
#[derive(Debug, Default)]
pub struct RemovalEntries {
    pub entry: Option<LogEntry>,
    /// The continuations, in log order. Empty without an entry.
    pub continued: Vec<LogEntry>,
    /// The entries of the channels of a space, for a removal from it
    /// (`SRV-491`). Empty for any other document.
    pub channels: Vec<ChannelRemoval>,
    /// Which channels of the space must have entries.
    pub signed: SignedChannels,
}

/// The entries a removal from a space appends to the log of one channel of
/// that space (`SRV-491`). The route checked each one.
#[derive(Debug)]
pub struct ChannelRemoval {
    /// The document whose log takes them.
    pub meta: Id<Meta>,
    pub entry: LogEntry,
    /// The continuations, in log order.
    pub continued: Vec<LogEntry>,
}

/// Which channels a removal from a space must sign for (`SRV-491`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SignedChannels {
    /// Those the request names. An owner who removes a member signs for the
    /// channels they own, and is told of no other one.
    #[default]
    Named,
    /// Every channel the member leaves that keeps a log: they sign their own
    /// departure of each.
    Every,
}

/// The document whose member rows decide access to `$1` (`SRV-103`).
///
/// A document of a channel resolves to the channel's `meta` document, so
/// membership of the channel reaches every document it groups. A member row on
/// the channel document itself grants nothing. Any other document resolves to
/// itself. A channel document whose channel has no `meta` resolves to `NULL`,
/// which matches no row.
///
/// A macro rather than a `const`, so `concat!` keeps each query `&'static`.
macro_rules! access_document {
    () => {
        "(SELECT CASE \
         WHEN EXISTS (SELECT 1 FROM channel_documents WHERE document_id = $1) \
         THEN (SELECT m.document_id FROM channel_documents c \
               JOIN channel_documents m ON m.channel_id = c.channel_id AND m.kind = 'meta' \
               WHERE c.document_id = $1) \
         ELSE $1 END)"
    };
}
pub(super) use access_document;

/// Adds (or updates) a user to a document's membership with a role and encrypted document key.
///
/// The upsert doubles as the role-change path (`ON CONFLICT DO UPDATE`), so it enforces the
/// same last-owner invariant as `update_document_member_role`. It refuses to demote the
/// document's only remaining owner. The check and the write run in one transaction with the
/// target row locked (`FOR UPDATE`) so concurrent demotions cannot both pass the count.
/// A creation's first two `entries`, the creation and its seal, land in the
/// same transaction (`SRV-104`, `SRV-434`).
pub async fn add_document_member(
    pool: &PgPool,
    document_id: &Id<Document>,
    member: &NewMember<'_>,
    entries: &[LogEntry],
) -> Result<(), AppError> {
    let mut tx = pool.begin().await?;
    if !entries.is_empty() {
        lock_document(&mut tx, *document_id).await?;
    }
    for entry in entries {
        append_entry(&mut tx, *document_id, entry).await?;
    }
    upsert_member(&mut tx, document_id, member).await?;
    tx.commit().await?;
    Ok(())
}

/// Whether a creator's retry of a creation may still register its owner row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Claim {
    /// No member row, no log entry and no channel names the document. The
    /// first call stored the row and lost its membership on the way.
    Unclaimed,
    /// The document holds a member row, a log entry, or a place in a channel.
    Held,
}

/// Whether a retry of the creation of the document may register its creator
/// (`SRV-268`, `SRV-283`, audits `N7` and `P32`). A member row and a log entry
/// land in one transaction, so a lost first call leaves neither. A channel is
/// registered after its creation, so a channel document is never a lost
/// creation. That holds once its last member left it too (`SRV-173`).
pub async fn document_claim(pool: &PgPool, document_id: &Id<Document>) -> Result<Claim, AppError> {
    let held: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM document_members WHERE document_id = $1) \
         OR EXISTS (SELECT 1 FROM document_membership_log WHERE document_id = $1) \
         OR EXISTS (SELECT 1 FROM channel_documents WHERE document_id = $1)",
    )
    .bind(id_to_uuid(*document_id))
    .fetch_one(pool)
    .await?;
    Ok(if held { Claim::Held } else { Claim::Unclaimed })
}

/// Appends `entry` at the next place of the document's log, inside the
/// caller's transaction and under its document lock (`SRV-104`). An entry
/// signed for another place is refused: another landed first, and the
/// client signs again after it. A stored entry is never rewritten
/// (`SYNC-107`).
pub(super) async fn append_entry(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    document_id: Id<Document>,
    entry: &LogEntry,
) -> Result<(), AppError> {
    let document_id = id_to_uuid(document_id);
    let next: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM document_membership_log WHERE document_id = $1")
            .bind(document_id)
            .fetch_one(&mut **tx)
            .await?;
    if i64::try_from(entry.position.get()).ok() != Some(next) {
        return Err(AppError::LogMoved);
    }
    sqlx::query(
        "INSERT INTO document_membership_log (document_id, position, entry) VALUES ($1, $2, $3)",
    )
    .bind(document_id)
    .bind(next)
    .bind(entry.bytes.as_bytes())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Records the entry a membership change carries (`SYNC-132`). A document
/// whose log holds entries takes no change without one. A document with an
/// empty log predates it, and its changes carry none.
pub(super) async fn record_change(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    document_id: Id<Document>,
    entry: Option<&LogEntry>,
) -> Result<(), AppError> {
    let did = id_to_uuid(document_id);
    if let Some(entry) = entry {
        return append_entry(tx, document_id, entry).await;
    }
    let logged: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM document_membership_log WHERE document_id = $1)",
    )
    .bind(did)
    .fetch_one(&mut **tx)
    .await?;
    if logged {
        return Err(AppError::BadRequest(
            "the document keeps a membership log: the change needs its entry".into(),
        ));
    }
    Ok(())
}

/// Records the entries of a removal: its own, as [`record_change`] does, then
/// each continuation at the next place, under the same lock (`SRV-339`). A
/// continuation at another place than the next refuses the whole removal.
pub(super) async fn record_removal(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    document_id: Id<Document>,
    entries: &RemovalEntries,
) -> Result<(), AppError> {
    if entries.entry.is_none() && !entries.continued.is_empty() {
        return Err(AppError::BadRequest(
            "continued: a continuation follows the entry of its removal".into(),
        ));
    }
    record_change(tx, document_id, entries.entry.as_ref()).await?;
    for entry in &entries.continued {
        append_entry(tx, document_id, entry).await?;
    }
    Ok(())
}

/// Every entry of a document's log, in order (`SRV-104`).
///
/// For a document of a channel, the entries are those of the channel's
/// `meta`, whose rows and links the document serves too (`SRV-272`). The
/// client walks them under the `meta` its open names (`SYNC-229`).
pub async fn membership_log(
    pool: &PgPool,
    document_id: &Id<Document>,
) -> Result<Vec<ambre_core::Encoded<ambre_core::EncodedLogEntry>>, AppError> {
    let rows: Vec<Vec<u8>> = sqlx::query_scalar(concat!(
        "SELECT entry FROM document_membership_log WHERE document_id = ",
        access_document!(),
        " ORDER BY position"
    ))
    .bind(id_to_uuid(*document_id))
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(ambre_core::Encoded::new).collect())
}

/// Adds a member with a copy of the key named `key_id`, refused when a
/// rotation has replaced that key (`SRV-168`). The check runs under the
/// document lock every rotation takes, so the two are ordered. An invitation
/// that lands first is among the members a rotation must name (`SRV-167`).
///
/// A new row on a channel holds the cap of the channels of an account
/// (`SRV-442`). On a direct message, a member who shares no space with the
/// inviter gets a pending row, under the cap of their requests (`SRV-437`,
/// `SRV-443`). A member asked already is refused with a 409: the answer is
/// theirs. Answers the consent of the row.
pub async fn invite_document_member(
    pool: &PgPool,
    document_id: &Id<Document>,
    member: &NewMember<'_>,
    key_id: &FixedBytes<ambre_core::KeyId>,
    entry: Option<&LogEntry>,
    place: super::InvitePlace,
) -> Result<super::Consent, AppError> {
    let did = id_to_uuid(*document_id);
    let mut tx = pool.begin().await?;
    lock_document(&mut tx, *document_id).await?;
    // No link yet means no rotation yet: the key the document was created
    // with is the only one, and the copy wraps it.
    let last: Option<Vec<u8>> = sqlx::query_scalar(
        "SELECT key_id FROM document_key_links WHERE document_id = $1 ORDER BY seq DESC LIMIT 1",
    )
    .bind(did)
    .fetch_optional(&mut *tx)
    .await?;
    if last
        .map(decode_key_id)
        .transpose()?
        .is_some_and(|last| last != *key_id)
    {
        return Err(AppError::KeyChanged);
    }
    let held = super::consent::row_consent(&mut tx, *document_id, *member.user_id).await?;
    if held == Some(super::Consent::Pending) {
        return Err(AppError::Conflict {
            detail: "the member has not answered the direct message yet".into(),
        });
    }
    let mut consent = super::Consent::Accepted;
    if held.is_none() && place != super::InvitePlace::Document {
        if place == super::InvitePlace::DirectMessage {
            consent =
                super::consent::consent_of(&mut tx, *member.invited_by, *member.user_id).await?;
        }
        // A row the member was not asked for counts against their requests
        // alone, never against their channels (`SRV-446`).
        match consent {
            super::Consent::Accepted => {
                super::consent::ensure_channel_room(&mut tx, *member.user_id).await?;
            }
            super::Consent::Pending => {
                super::consent::ensure_request_room(&mut tx, *member.user_id).await?;
            }
        }
    }
    record_change(&mut tx, *document_id, entry).await?;
    upsert_member(&mut tx, document_id, member).await?;
    if consent == super::Consent::Pending {
        super::consent::mark_pending(&mut tx, *document_id, *member.user_id).await?;
    }
    tx.commit().await?;
    Ok(consent)
}

/// The columns of one `document_members` row that a join writes. They name
/// who joins, the role, the key copy wrapped for them, and who let them in.
pub struct NewMember<'a> {
    pub user_id: &'a Id<User>,
    pub role: ambre_core::Role,
    pub doc_key_enc: &'a ambre_core::Encoded<ambre_core::WrappedDocKey>,
    pub invited_by: &'a Id<User>,
}

/// The upsert behind both adds, inside the caller's transaction.
pub(super) async fn upsert_member(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    document_id: &Id<Document>,
    member: &NewMember<'_>,
) -> Result<(), AppError> {
    let NewMember {
        user_id,
        role,
        doc_key_enc,
        invited_by,
    } = *member;
    let did = id_to_uuid(*document_id);
    let uid = id_to_uuid(*user_id);
    let inviter = id_to_uuid(*invited_by);

    let current_role: Option<String> = sqlx::query_scalar(
        "SELECT role FROM document_members WHERE document_id = $1 AND user_id = $2 FOR UPDATE",
    )
    .bind(did)
    .bind(uid)
    .fetch_optional(&mut **tx)
    .await?;
    let current_role = decode_role_opt(current_role)?;

    if current_role == Some(ambre_core::Role::Owner) && role != ambre_core::Role::Owner {
        ensure_not_last_owner(tx, *document_id, *user_id).await?;
    }

    sqlx::query(
        "INSERT INTO document_members (document_id, user_id, role, doc_key_enc, invited_by) VALUES ($1, $2, $3, $4, $5) ON CONFLICT (document_id, user_id) DO UPDATE SET role = $3, doc_key_enc = $4, invited_by = $5, admitted_by = $5"
    )
    .bind(did)
    .bind(uid)
    .bind(role.as_str())
    .bind(doc_key_enc.as_bytes())
    .bind(inviter)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Whether any member row of `document_id` is an owner. A `meta` with none
/// gives the erasure of a thread name to each writer (`SRV-359`). A direct
/// message holds none, nor does a public channel its last owner left.
pub async fn holds_owner(pool: &PgPool, document_id: &Id<Document>) -> Result<bool, AppError> {
    let held: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM document_members m JOIN users u ON u.id = m.user_id \
         WHERE m.document_id = $1 AND m.role = 'owner' AND u.deleted_at IS NULL)",
    )
    .bind(id_to_uuid(*document_id))
    .fetch_one(pool)
    .await?;
    Ok(held)
}

/// Fails with a 409 if no owner but `leaving` is left. A row an operator left
/// on a deleted account is no owner (`SRV-485`). Callers hold the
/// target owner's row locked, so the count is stable for the transaction.
///
/// A document also carries an `owner_id` column that survives membership
/// changes. But every management operation (invite, revoke, role change)
/// requires a live `owner` membership row. Without one, nobody could manage
/// sharing anymore.
async fn ensure_not_last_owner(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    document_id: Id<Document>,
    leaving: Id<User>,
) -> Result<(), AppError> {
    let document_id = id_to_uuid(document_id);
    let owners: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM document_members m JOIN users u ON u.id = m.user_id \
         WHERE m.document_id = $1 AND m.role = 'owner' AND u.deleted_at IS NULL AND u.id <> $2",
    )
    .bind(document_id)
    .bind(id_to_uuid(leaving))
    .fetch_one(&mut **tx)
    .await?;
    if owners == 0 {
        return Err(AppError::Conflict {
            detail: "cannot remove the last owner of the document".into(),
        });
    }
    Ok(())
}

/// Fetches the membership row that decides access to a document.
///
/// For a document of a channel, the row is the caller's on the channel's
/// `meta` document (`access_document!`). A pending row of a direct message
/// grants nothing, so it reads as none (`SRV-435`).
///
/// Every route and the socket read their access here, so the trash refuses
/// a member here once (`SRV-454`). A stranger holds no row, and reads none.
///
/// # Errors
///
/// [`AppError::InTrash`] for a member of a document in the trash, or of a
/// channel whose space is there.
pub async fn get_document_member(
    pool: &PgPool,
    document_id: &Id<Document>,
    user_id: &Id<User>,
) -> Result<Option<MemberRow>, AppError> {
    let did = id_to_uuid(*document_id);
    let uid = id_to_uuid(*user_id);
    let row = sqlx::query(concat!(
        "SELECT m.role, m.doc_key_enc, m.invited_by, ",
        waits!(),
        " AS trashed \
         FROM document_members m JOIN documents d ON d.id = m.document_id \
         WHERE m.document_id = ",
        access_document!(),
        " AND m.user_id = $2 AND NOT m.pending"
    ))
    .bind(did)
    .bind(uid)
    .fetch_optional(pool)
    .await?;

    match row {
        Some(r) if r.try_get("trashed")? => Err(AppError::InTrash),
        Some(r) => Ok(Some(MemberRow {
            role: decode_role(r.try_get("role")?)?,
            doc_key_enc: ambre_core::Encoded::new(r.try_get("doc_key_enc")?),
            invited_by: r.try_get::<PgOptId, _>("invited_by")?.into(),
        })),
        None => Ok(None),
    }
}

/// Lists the members who hold access to a document, with user details.
///
/// For a document of a channel, they are the members of the channel's `meta`
/// document, each with the channel key sealed for them (`access_document!`).
///
/// A member whose account holds no keys is left out. No wrap can address it,
/// so a key rotation that rewraps the listed members drops it (`SRV-163`).
/// Only a row written before the invite refused such an account can match.
pub async fn list_document_members(
    pool: &PgPool,
    document_id: &Id<Document>,
) -> Result<Vec<MemberWithUserRow>, AppError> {
    let did = id_to_uuid(*document_id);
    let rows = sqlx::query(concat!(
        "SELECT dm.user_id, dm.pending, u.email, u.email_verified, u.display_name, dm.role, u.signing_pubkey, u.exchange_pubkey, dm.doc_key_enc, inv.exchange_pubkey AS wrapper_exchange_pubkey, u.xwing_pubkey, u.mldsa_pubkey, inv.signing_pubkey AS wrapper_signing_pubkey, u.avatar FROM document_members dm INNER JOIN users u ON u.id = dm.user_id LEFT JOIN users inv ON inv.id = dm.invited_by \
         WHERE u.signing_pubkey IS NOT NULL AND dm.document_id = ",
        access_document!()
    ))
    .bind(did)
    .fetch_all(pool)
    .await?;

    rows.into_iter()
        .map(|r| {
            Ok(MemberWithUserRow {
                user_id: r.try_get::<PgId, _>("user_id")?.into(),
                consent: if r.try_get("pending")? {
                    super::Consent::Pending
                } else {
                    super::Consent::Accepted
                },
                email: ambre_core::Email::new(r.try_get("email")?),
                email_verified: ambre_core::Flag::from_bool(r.try_get("email_verified")?),
                display_name: decode_display_name(r.try_get("display_name")?)?,
                role: decode_role(r.try_get("role")?)?,
                signing_pubkey: decode_key(r.try_get("signing_pubkey")?)?,
                exchange_pubkey: decode_exchange_key(r.try_get("exchange_pubkey")?)?,
                doc_key_enc: ambre_core::Encoded::new(r.try_get("doc_key_enc")?),
                wrapper_exchange_pubkey: decode_opt_exchange_key(
                    r.try_get("wrapper_exchange_pubkey")?,
                )?,
                xwing_pubkey: decode_opt_role(r.try_get("xwing_pubkey")?)?,
                mldsa_pubkey: decode_opt_role(r.try_get("mldsa_pubkey")?)?,
                wrapper_signing_pubkey: decode_opt_role(r.try_get("wrapper_signing_pubkey")?)?,
                // A pending member shows no picture (`PROFILE-009`).
                avatar: if r.try_get("pending")? {
                    None
                } else {
                    r.try_get::<Option<uuid::Uuid>, _>("avatar")?
                        .map(uuid_row_to_id)
                },
            })
        })
        .collect()
}

/// Removes a user from a document's membership, with the read cursors the
/// membership held (`SRV-137`), and leaves the document owing a rotation
/// (`SRV-122`). Every key it held is one the member removed holds. The `meta`
/// of a public channel owes nothing: every member of the space reads its key
/// in the catalogue anyway.
///
/// Refuses to delete the document's only remaining owner (last-owner lockout):
/// with no owner left, nobody could manage sharing. The check and the delete
/// share one transaction with the target row locked so two concurrent removals
/// cannot both see two owners.
///
/// The `meta` of a channel that is not public is the one exception. Its last
/// member leaves, owner or not, and the channel goes with it (`SRV-142`). Each
/// of its documents is marked for its delete, at `sweep_due`, in the same
/// transaction. An owner who leaves other members behind is still refused.
pub async fn remove_document_member(
    pool: &PgPool,
    document_id: &Id<Document>,
    user_id: &Id<User>,
    entries: &RemovalEntries,
    sweep_due: Instant<UnixSec>,
) -> Result<Removed, AppError> {
    let mut tx = pool.begin().await?;
    lock_document(&mut tx, *document_id).await?;
    record_removal(&mut tx, *document_id, entries).await?;
    let channel = super::channel_membership::channel_of_meta(&mut tx, *document_id).await?;
    if let Some(emptied) = delete_member(&mut tx, *document_id, *user_id, channel).await? {
        let deleted =
            super::channel_membership::delete_channel_in(&mut tx, emptied, sweep_due).await?;
        tx.commit().await?;
        return Ok(Removed::ChannelDeleted(deleted));
    }
    if channel.is_some_and(|meta| meta.visibility == ambre_core::Visibility::Public) {
        tx.commit().await?;
        return Ok(Removed::Kept);
    }
    owe_rotation(&mut tx, *document_id).await?;
    let left = super::channel_membership::leave_space_channels_in(
        &mut tx,
        Id::<Space>::from_document(*document_id),
        *user_id,
        entries,
        sweep_due,
    )
    .await?;
    tx.commit().await?;
    Ok(left.map_or(Removed::Owed, Removed::SpaceLeft))
}

/// Marks a document as owing a rotation (`SRV-122`).
pub(super) async fn owe_rotation(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    document_id: Id<Document>,
) -> Result<(), AppError> {
    let document_id = id_to_uuid(document_id);
    sqlx::query("UPDATE documents SET rotation_owed = true WHERE id = $1")
        .bind(document_id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Locks the document row for the rest of the transaction. A rotation reads
/// the last link under this lock, so two rotations cannot both chain from it.
pub(super) async fn lock_document(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    document_id: Id<Document>,
) -> Result<(), AppError> {
    let document_id = id_to_uuid(document_id);
    let found: Option<uuid::Uuid> =
        sqlx::query_scalar("SELECT id FROM documents WHERE id = $1 FOR UPDATE")
            .bind(document_id)
            .fetch_optional(&mut **tx)
            .await?;
    found.map(|_| ()).ok_or(AppError::NotFound {
        resource: crate::error::Resource::Document,
    })
}

/// Deletes one member row with its read cursors, refusing the last owner. The
/// target row is locked so two concurrent removals cannot both see two owners.
///
/// `channel` is the channel whose `meta` the document is, with its
/// visibility. The last-owner check holds for neither the last member of a channel
/// nor a public channel. A channel that is not public is answered for its delete
/// (`SRV-142`); a public one stays with its documents (`SRV-173`).
pub(super) async fn delete_member(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    document_id: Id<Document>,
    user_id: Id<User>,
    channel: Option<super::channel_membership::ChannelMeta>,
) -> Result<Option<Id<Channel>>, AppError> {
    let did = id_to_uuid(document_id);
    let uid = id_to_uuid(user_id);
    let current_role: Option<String> = sqlx::query_scalar(
        "SELECT role FROM document_members WHERE document_id = $1 AND user_id = $2 FOR UPDATE",
    )
    .bind(did)
    .bind(uid)
    .fetch_optional(&mut **tx)
    .await?;
    let current_role = decode_role_opt(current_role)?;
    // The lock on the document serializes every removal from it, so the
    // count holds until the commit.
    let empties_channel = match channel {
        Some(_) if current_role.is_some() => {
            let members: i64 =
                sqlx::query_scalar("SELECT COUNT(*) FROM document_members WHERE document_id = $1")
                    .bind(did)
                    .fetch_one(&mut **tx)
                    .await?;
            members == 1
        }
        _ => false,
    };
    let empties_private = match channel {
        Some(super::channel_membership::ChannelMeta {
            id,
            visibility: ambre_core::Visibility::Private,
        }) if empties_channel => Some(id),
        _ => None,
    };
    // A public channel outlives its last member: the space reads its key in
    // the catalogue, so the next member joins it alone (`SRV-173`). It
    // outlives its last owner too: an owner of the space stands in for one
    // (`SRV-174`).
    let public = channel.is_some_and(|meta| meta.visibility == ambre_core::Visibility::Public);
    if current_role == Some(ambre_core::Role::Owner) && !empties_channel && !public {
        ensure_not_last_owner(tx, document_id, user_id).await?;
    }

    drop_member_row(tx, document_id, user_id).await?;
    Ok(empties_private)
}

/// Deletes one member row with its read cursors, and checks nothing.
pub(super) async fn drop_member_row(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    document_id: Id<Document>,
    user_id: Id<User>,
) -> Result<(), AppError> {
    let did = id_to_uuid(document_id);
    let uid = id_to_uuid(user_id);
    sqlx::query("DELETE FROM document_members WHERE document_id = $1 AND user_id = $2")
        .bind(did)
        .bind(uid)
        .execute(&mut **tx)
        .await?;
    super::read_cursors::delete_read_cursors_of(tx, document_id, user_id).await
}

/// Updates the role of a document member.
///
/// Enforces the last-owner invariant: demoting the document's only owner is
/// refused with a 409 (see `remove_document_member`).
pub async fn update_document_member_role(
    pool: &PgPool,
    document_id: &Id<Document>,
    user_id: &Id<User>,
    role: ambre_core::Role,
    entry: Option<&LogEntry>,
) -> Result<(), AppError> {
    let did = id_to_uuid(*document_id);
    let uid = id_to_uuid(*user_id);

    let mut tx = pool.begin().await?;
    lock_document(&mut tx, *document_id).await?;
    record_change(&mut tx, *document_id, entry).await?;

    let current_role: Option<String> = sqlx::query_scalar(
        "SELECT role FROM document_members WHERE document_id = $1 AND user_id = $2 FOR UPDATE",
    )
    .bind(did)
    .bind(uid)
    .fetch_optional(&mut *tx)
    .await?;
    let current_role = decode_role_opt(current_role)?;

    if current_role == Some(ambre_core::Role::Owner) && role != ambre_core::Role::Owner {
        ensure_not_last_owner(&mut tx, *document_id, *user_id).await?;
    }

    sqlx::query("UPDATE document_members SET role = $3 WHERE document_id = $1 AND user_id = $2")
        .bind(did)
        .bind(uid)
        .bind(role.as_str())
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;
    Ok(())
}
