// ambre-server/src/db/account.rs
// The deletion of an account (`ambre-spec-session.md` section 3).

use super::*;
use ambre_core::id::Session;
use ambre_core::{DeletionStanding, Flag as _, Instant, MasterKeySalt, StoredAsI64 as _, UnixSec};

ambre_core::define_flag! {
    /// Whether a private conversation outlives the leave of its reader.
    pub enum Company {
        /// Others are in it, or it is a public channel, a space or a document.
        Kept,
        /// The account is the last one in a private channel or a direct
        /// message.
        Alone,
    }
}

/// One document, space or channel the account holds a row on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    pub document: Id<Document>,
    pub doc_type: ambre_core::DocType,
    /// The channel the document is the `meta` of.
    pub channel: Option<Id<Channel>>,
    pub standing: DeletionStanding,
    pub company: Company,
}

/// Every row `user` holds that a deletion decides on (`SRV-474`), in
/// identifier order.
///
/// A channel of a space the user holds follows that space, by its delete or by
/// the leave. A row on any other document of a channel grants nothing
/// (`SRV-103`), so it decides nothing. A row an operator left on a deleted
/// account counts as no member (`SRV-485`).
pub async fn holdings(
    conn: &mut sqlx::PgConnection,
    user: &Id<User>,
) -> Result<Vec<Held>, AppError> {
    let rows = sqlx::query(
        "SELECT m.document_id, d.doc_type, m.role, m.pending, c.id AS channel, c.is_public, \
           d.trashed_at IS NOT NULL AS trashed, \
           EXISTS (SELECT 1 FROM document_members o JOIN users u ON u.id = o.user_id \
             WHERE o.document_id = d.id AND o.user_id <> $1 AND u.deleted_at IS NULL) AS others, \
           EXISTS (SELECT 1 FROM document_members o JOIN users u ON u.id = o.user_id \
             WHERE o.document_id = d.id AND o.user_id <> $1 AND u.deleted_at IS NULL \
               AND o.role = 'owner') AS other_owner \
         FROM document_members m JOIN documents d ON d.id = m.document_id \
         LEFT JOIN channel_documents k ON k.document_id = d.id \
         LEFT JOIN channels c ON c.id = k.channel_id \
         WHERE m.user_id = $1 AND (k.kind IS NULL OR k.kind = 'meta') \
           AND NOT EXISTS (SELECT 1 FROM document_deletions x WHERE x.document_id = d.id) \
           AND NOT EXISTS (SELECT 1 FROM document_members s \
             WHERE s.document_id = c.space_id AND s.user_id = $1) \
         ORDER BY m.document_id",
    )
    .bind(id_to_uuid(*user))
    .fetch_all(conn)
    .await?;
    rows.iter()
        .map(|row| {
            let channel: Option<uuid::Uuid> = row.try_get("channel")?;
            let public: Option<bool> = row.try_get("is_public")?;
            let others: bool = row.try_get("others")?;
            let other_owner: bool = row.try_get("other_owner")?;
            let sole_owner =
                decode_role(row.try_get("role")?)? == ambre_core::Role::Owner && !other_owner;
            let trashed: bool = row.try_get("trashed")?;
            let pending: bool = row.try_get("pending")?;
            let standing = match channel {
                Some(_) if pending => DeletionStanding::Decline,
                None if !others || (trashed && sole_owner) => DeletionStanding::Goes,
                Some(_) if trashed && sole_owner && public == Some(false) => DeletionStanding::Goes,
                None if sole_owner => DeletionStanding::Settle,
                // A private channel goes with the last member who leaves it,
                // and a public one needs no owner (`SRV-142`, `SRV-174`).
                Some(_) if sole_owner && others && public == Some(false) => {
                    DeletionStanding::Settle
                }
                _ => DeletionStanding::Leave,
            };
            Ok(Held {
                document: uuid_row_to_id(row.try_get("document_id")?),
                doc_type: decode_doc_type(row.try_get("doc_type")?)?,
                channel: channel.map(uuid_row_to_id),
                standing,
                company: Company::from_bool(channel.is_some() && !others && public == Some(false)),
            })
        })
        .collect()
}

/// The organizations `user` is the one owner of, by name. The account stays
/// until each has another owner, or is deleted.
pub async fn sole_owned_orgs(
    conn: &mut sqlx::PgConnection,
    user: &Id<User>,
) -> Result<Vec<(Id<Org>, String)>, AppError> {
    let rows: Vec<(uuid::Uuid, String)> = sqlx::query_as(
        "SELECT o.id, o.name FROM organizations o \
         JOIN organization_members m ON m.org_id = o.id \
         WHERE m.user_id = $1 AND m.role = 'owner' AND NOT EXISTS ( \
           SELECT 1 FROM organization_members x \
           WHERE x.org_id = o.id AND x.role = 'owner' AND x.user_id <> $1) \
         ORDER BY o.name, o.id",
    )
    .bind(id_to_uuid(*user))
    .fetch_all(conn)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(id, name)| (uuid_row_to_id(id), name))
        .collect())
}

/// Who asks for the deletion of an account, and what stands for the proof.
#[derive(Clone, Copy, Debug)]
pub enum Asked<'a> {
    /// The owner of the account, whose key signed this seal of their seed.
    Owner(&'a FixedBytes<MasterKeySalt>),
    /// The operator of the instance, for a user whose passphrase is lost. The
    /// relay cannot sign a departure, so the rows on the documents of others
    /// stay (`SRV-485`).
    Operator(SharedDocuments),
}

/// What an operator's deletion does with a document the user alone owns and
/// others use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SharedDocuments {
    /// One such document refuses the deletion.
    Refuse,
    /// It is deleted for every member.
    Delete,
}

/// What the deletion of an account took.
#[derive(Debug)]
pub struct DeletedAccount {
    /// Each session it ended.
    pub sessions: Vec<Id<Session>>,
    /// Each document it marked, which the pass over the deletes empties.
    pub documents: Vec<Id<Document>>,
}

/// Deletes the account of `user`, in one transaction (`SRV-475`).
///
/// It takes each document the user held alone or had put in the trash. It
/// moves what they created to an owner who stays, ends each session, and
/// empties the row of the account but for its public keys. The objects go
/// later, by passes that begin again until they end.
///
/// The documents are locked before the account, in the order an invitation
/// takes the two. The holdings are read under both locks. So an invitation or
/// a transfer that races it lands first and is counted, or finds the account
/// deleted.
///
/// # Errors
///
/// * [`AppError::AccountDeleted`] for an account deleted already.
/// * [`AppError::Conflict`] while something is left to settle or to leave, or
///   when the seal the owner signed is no longer the seal of the account.
pub async fn delete_account(
    pool: &PgPool,
    user: &Id<User>,
    asked: Asked<'_>,
    sweep_due: Instant<UnixSec>,
) -> Result<DeletedAccount, AppError> {
    let uid = id_to_uuid(*user);
    let mut tx = pool.begin().await?;
    let locked: Vec<uuid::Uuid> = sqlx::query_scalar(
        "SELECT d.id FROM documents d WHERE d.owner_id = $1 \
           OR d.id IN (SELECT document_id FROM document_members WHERE user_id = $1) \
         ORDER BY d.id FOR UPDATE",
    )
    .bind(uid)
    .fetch_all(&mut *tx)
    .await?;
    sqlx::query(
        "SELECT o.id FROM organizations o WHERE o.id IN \
         (SELECT org_id FROM organization_members WHERE user_id = $1) ORDER BY o.id FOR UPDATE",
    )
    .bind(uid)
    .execute(&mut *tx)
    .await?;
    let salt: Option<Option<Vec<u8>>> = sqlx::query_scalar(
        "SELECT master_key_salt FROM users WHERE id = $1 AND deleted_at IS NULL FOR UPDATE",
    )
    .bind(uid)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(salt) = salt else {
        return Err(AppError::AccountDeleted);
    };
    if let Asked::Owner(sealed_under) = asked
        && salt.as_deref() != Some(sealed_under.as_slice())
    {
        return Err(AppError::Conflict {
            detail: "the passphrase of the account changed since the deletion was signed".into(),
        });
    }
    let held = holdings(&mut tx, user).await?;
    let (mut documents, mut channels, mut settled) = (Vec::new(), Vec::new(), true);
    for holding in &held {
        let erased = match (holding.standing, asked) {
            (DeletionStanding::Goes, _) => true,
            (DeletionStanding::Settle, Asked::Operator(SharedDocuments::Delete)) => true,
            // The last member of a private conversation takes it along.
            (DeletionStanding::Leave | DeletionStanding::Decline, Asked::Operator(_)) => {
                holding.company == Company::Alone
            }
            (_, _) => {
                settled = false;
                false
            }
        };
        settled &= locked.contains(&id_to_uuid(holding.document));
        match holding.channel {
            _ if !erased => {}
            Some(channel) => channels.push(channel),
            None => documents.push(holding.document),
        }
    }
    if !settled || !sole_owned_orgs(&mut tx, user).await?.is_empty() {
        return Err(AppError::Conflict {
            detail: "a document, a space or an organization of the account is not settled".into(),
        });
    }
    for document in &documents {
        super::channel_membership::delete_space_channels_in(
            &mut tx,
            Id::<Space>::from_document(*document),
            sweep_due,
        )
        .await?;
    }
    for channel in channels {
        super::channel_membership::delete_channel_in(&mut tx, channel, sweep_due).await?;
    }
    super::documents::begin_deletions_in(&mut tx, &documents, sweep_due).await?;
    move_ownership(&mut tx, user).await?;
    let sessions: Vec<uuid::Uuid> =
        sqlx::query_scalar("DELETE FROM sessions WHERE user_id = $1 RETURNING id")
            .bind(uid)
            .fetch_all(&mut *tx)
            .await?;
    for delete in [
        "DELETE FROM push_subscriptions WHERE user_id = $1",
        "DELETE FROM push_levels WHERE user_id = $1",
        "DELETE FROM direct_message_creations WHERE user_id = $1",
        "DELETE FROM read_cursors WHERE user_id = $1",
        "DELETE FROM organization_members WHERE user_id = $1",
        // The address is a stand-in no provider verifies, as a reclaim writes.
        "UPDATE users SET deleted_at = now(), email = 'deleted-' || id::text || '@invalid.local', \
         email_verified = false, display_name = 'Deleted account', \
         master_key_enc = NULL, master_key_salt = NULL, oidc_provider = NULL, \
         oidc_issuer = NULL, oidc_subject = NULL, settings_document = NULL, avatar = NULL \
         WHERE id = $1",
    ] {
        sqlx::query(delete).bind(uid).execute(&mut *tx).await?;
    }
    // The rows of the documents marked above stay for the notice of their
    // erasure, and go with them. What is left grants nothing. An owner of a
    // document that stays signs the removal of a row an operator left.
    if matches!(asked, Asked::Owner(_)) {
        sqlx::query(
            "DELETE FROM document_members m WHERE m.user_id = $1 AND NOT EXISTS \
             (SELECT 1 FROM document_deletions x WHERE x.document_id = m.document_id)",
        )
        .bind(uid)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query("INSERT INTO account_erasures (user_id, sweep_due) VALUES ($1, $2)")
        .bind(uid)
        .bind(sweep_due.to_i64_saturating())
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(DeletedAccount {
        sessions: sessions.into_iter().map(uuid_row_to_id).collect(),
        documents,
    })
}

/// Moves each document that stays from the account to an owner of it, or else
/// of its space (`SRV-482`). Its bytes then count against a cap someone can
/// free. A direct message has no owner and no space (`SRV-175`), so its
/// documents stay. Their creator is what tells that the channel answers for
/// its members (`SRV-430`).
async fn move_ownership(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user: &Id<User>,
) -> Result<(), AppError> {
    sqlx::query(
        "UPDATE documents d SET owner_id = n.owner FROM ( \
           SELECT o.id, (SELECT m.user_id FROM document_members m \
             JOIN users u ON u.id = m.user_id AND u.deleted_at IS NULL \
             WHERE m.role = 'owner' AND m.user_id <> $1 \
               AND m.document_id IN (o.id, meta.document_id, c.space_id) \
             ORDER BY m.document_id IS NOT DISTINCT FROM c.space_id, m.created_at, m.user_id \
             LIMIT 1) AS owner \
           FROM documents o \
           LEFT JOIN channel_documents k ON k.document_id = o.id \
           LEFT JOIN channels c ON c.id = k.channel_id \
           LEFT JOIN channel_documents meta ON meta.channel_id = c.id AND meta.kind = 'meta' \
           WHERE o.owner_id = $1 AND NOT EXISTS (SELECT 1 FROM document_deletions x WHERE x.document_id = o.id) \
         ) n WHERE n.id = d.id AND n.owner IS NOT NULL",
    )
    .bind(id_to_uuid(*user))
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Whether the account of `user` is deleted.
pub async fn account_deleted(pool: &PgPool, user: &Id<User>) -> Result<bool, AppError> {
    let deleted = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM users WHERE id = $1 AND deleted_at IS NOT NULL)",
    )
    .bind(id_to_uuid(*user))
    .fetch_one(pool)
    .await?;
    Ok(deleted)
}

/// The deleted accounts whose pictures are due a last sweep at `now`.
pub async fn due_account_erasures(
    pool: &PgPool,
    now: Instant<UnixSec>,
    limit: ambre_core::Bounded<QueryLimit>,
) -> Result<Vec<Id<User>>, AppError> {
    let due: Vec<uuid::Uuid> = sqlx::query_scalar(
        "SELECT user_id FROM account_erasures WHERE sweep_due <= $1 ORDER BY sweep_due LIMIT $2",
    )
    .bind(now.to_i64_saturating())
    .bind(i64::from(limit.get()))
    .fetch_all(pool)
    .await?;
    Ok(due.into_iter().map(uuid_row_to_id).collect())
}

/// Forgets the erasure of `user`, once its last sweep ran.
pub async fn end_account_erasure(pool: &PgPool, user: &Id<User>) -> Result<(), AppError> {
    sqlx::query("DELETE FROM account_erasures WHERE user_id = $1")
        .bind(id_to_uuid(*user))
        .execute(pool)
        .await?;
    Ok(())
}
