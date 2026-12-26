//! Who a channel holds, and where each of its documents sits. A join adds a
//! member, a direct message opens under a lock, and a delete or a departure
//! takes the channel's documents with it.

use super::*;
use ambre_core::ChannelDocumentKind;
use ambre_core::{Instant, UnixSec};

/// The kind of a channel document, or `None` for a document outside every
/// channel.
pub async fn channel_document_kind(
    pool: &PgPool,
    document_id: &Id<Document>,
) -> Result<Option<ChannelDocumentKind>, AppError> {
    let kind: Option<String> =
        sqlx::query_scalar("SELECT kind FROM channel_documents WHERE document_id = $1")
            .bind(id_to_uuid(*document_id))
            .fetch_optional(pool)
            .await?;
    kind.as_deref().map(decode_kind).transpose()
}

/// The channel a document belongs to and its kind there, in one read, or
/// `None` for a document outside every channel.
pub async fn channel_place(
    pool: &PgPool,
    document_id: &Id<Document>,
) -> Result<Option<(Id<Channel>, ChannelDocumentKind)>, AppError> {
    let row: Option<(uuid::Uuid, String)> =
        sqlx::query_as("SELECT channel_id, kind FROM channel_documents WHERE document_id = $1")
            .bind(id_to_uuid(*document_id))
            .fetch_optional(pool)
            .await?;
    row.map(|(channel, kind)| Ok((uuid_row_to_id(channel), decode_kind(&kind)?)))
        .transpose()
}

/// The signed removal of a public channel from the catalogue of its space
/// (`SRV-431`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogueRemovalRow {
    pub space: Id<Space>,
    pub channel: Id<Channel>,
    pub signer: FixedBytes<ambre_core::PublicKey>,
    pub signature: FixedBytes<ambre_core::Signature>,
}

/// Every signed removal of a catalogue entry of `space` (`SRV-431`), in
/// channel order.
///
/// # Errors
/// A database error, or a stored key or signature of the wrong length.
pub async fn list_catalogue_removals(
    pool: &PgPool,
    space: &Id<Space>,
) -> Result<Vec<CatalogueRemovalRow>, AppError> {
    let rows = sqlx::query(
        "SELECT channel_id, signer_pubkey, signature FROM catalogue_removals \
         WHERE space_id = $1 ORDER BY channel_id",
    )
    .bind(id_to_uuid(*space))
    .fetch_all(pool)
    .await?;
    rows.into_iter()
        .map(|r| {
            let channel: uuid::Uuid = r.try_get("channel_id")?;
            let signature: Vec<u8> = r.try_get("signature")?;
            Ok(CatalogueRemovalRow {
                space: *space,
                channel: uuid_row_to_id(channel),
                signer: decode_key(r.try_get("signer_pubkey")?)?,
                signature: FixedBytes::from_slice(&signature)
                    .map_err(|e| sqlx::Error::Decode(Box::new(e)))?,
            })
        })
        .collect()
}

/// Delete a channel, and mark the delete of every document it groups
/// (`SRV-142`). The caller empties them as a deleted document is emptied,
/// and the pass finishes any it misses (`SRV-165`). Answers the documents
/// marked, empty for an unknown channel.
pub async fn delete_channel(
    pool: &PgPool,
    channel_id: &Id<Channel>,
    sweep_due: Instant<UnixSec>,
    removal: Option<&CatalogueRemovalRow>,
) -> Result<DeletedChannel, AppError> {
    let channel = id_to_uuid(*channel_id);
    let mut tx = pool.begin().await?;
    // The removal of its catalogue entry lands with the delete, or neither
    // does, and it outlives the channel (`SRV-431`).
    if let Some(removal) = removal {
        sqlx::query(
            "INSERT INTO catalogue_removals (space_id, channel_id, signer_pubkey, signature) \
             VALUES ($1, $2, $3, $4) \
             ON CONFLICT (space_id, channel_id) DO UPDATE \
             SET signer_pubkey = EXCLUDED.signer_pubkey, signature = EXCLUDED.signature",
        )
        .bind(id_to_uuid(removal.space))
        .bind(channel)
        .bind(removal.signer.as_slice())
        .bind(removal.signature.as_slice())
        .execute(&mut *tx)
        .await?;
    }
    // `meta` first, as a removal locks it, so a delete racing the last
    // leave waits for it rather than deadlocking.
    let meta: Option<uuid::Uuid> = sqlx::query_scalar(
        "SELECT id FROM documents WHERE id = (SELECT document_id FROM channel_documents \
         WHERE channel_id = $1 AND kind = 'meta') FOR NO KEY UPDATE",
    )
    .bind(channel)
    .fetch_optional(&mut *tx)
    .await?;
    // Read under the lock on `meta`, which an added member waits for, so
    // none joins between this list and the delete.
    let members: Vec<uuid::Uuid> = sqlx::query_scalar(
        "SELECT user_id FROM document_members WHERE NOT pending AND document_id = \
         (SELECT document_id FROM channel_documents WHERE channel_id = $1 AND kind = 'meta')",
    )
    .bind(channel)
    .fetch_all(&mut *tx)
    .await?;
    let documents = delete_channel_in(&mut tx, *channel_id, sweep_due).await?;
    tx.commit().await?;
    Ok(DeletedChannel {
        meta: meta.map(uuid_row_to_id),
        documents,
        members: members.into_iter().map(uuid_row_to_id).collect(),
    })
}

/// Deletes every channel of `space` inside `tx`, each as [`delete_channel`]
/// deletes one, in identifier order (`SRV-143`).
pub(super) async fn delete_space_channels_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    space: Id<Space>,
    sweep_due: Instant<UnixSec>,
) -> Result<Vec<DeletedChannel>, AppError> {
    let space = id_to_uuid(space);
    let channels: Vec<(uuid::Uuid, Option<uuid::Uuid>)> = sqlx::query_as(
        "SELECT c.id, d.document_id FROM channels c \
         LEFT JOIN channel_documents d ON d.channel_id = c.id AND d.kind = 'meta' \
         WHERE c.space_id = $1 ORDER BY c.id",
    )
    .bind(space)
    .fetch_all(&mut **tx)
    .await?;
    let mut deleted = Vec::with_capacity(channels.len());
    for (channel, meta) in channels {
        let channel: Id<Channel> = uuid_row_to_id(channel);
        let meta: Option<Id<Document>> = meta.map(uuid_row_to_id);
        let members: Vec<uuid::Uuid> = match meta {
            Some(meta) => {
                super::members::lock_document(tx, meta).await?;
                sqlx::query_scalar("SELECT user_id FROM document_members WHERE document_id = $1")
                    .bind(id_to_uuid(meta))
                    .fetch_all(&mut **tx)
                    .await?
            }
            None => Vec::new(),
        };
        let documents = delete_channel_in(tx, channel, sweep_due).await?;
        deleted.push(DeletedChannel {
            meta,
            documents,
            members: members.into_iter().map(uuid_row_to_id).collect(),
        });
    }
    Ok(deleted)
}

/// What [`delete_channel`] removed.
pub struct DeletedChannel {
    /// Its `meta`, absent only for a channel whose `meta` was never
    /// registered.
    pub meta: Option<Id<Document>>,
    /// Every document the channel grouped, marked for deletion.
    pub documents: Vec<Id<Document>>,
    /// The members of its `meta`, as the delete found them.
    pub members: Vec<Id<User>>,
}

/// [`delete_channel`] inside `tx`.
///
/// The channel row is locked first. A document joining the channel takes a
/// key share on that row, so none lands between the listing and the delete.
/// The channel row goes now, and its `channel_documents` rows with it, so no
/// member reaches a document through the channel past the commit.
pub(super) async fn delete_channel_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    channel: Id<Channel>,
    sweep_due: Instant<UnixSec>,
) -> Result<Vec<Id<Document>>, AppError> {
    let channel = id_to_uuid(channel);
    let held: Option<uuid::Uuid> =
        sqlx::query_scalar("SELECT id FROM channels WHERE id = $1 FOR UPDATE")
            .bind(channel)
            .fetch_optional(&mut **tx)
            .await?;
    if held.is_none() {
        return Ok(Vec::new());
    }
    let documents: Vec<Id<Document>> = sqlx::query_scalar::<_, PgId>(
        "SELECT document_id FROM channel_documents WHERE channel_id = $1",
    )
    .bind(channel)
    .fetch_all(&mut **tx)
    .await?
    .into_iter()
    .map(Into::into)
    .collect();
    super::documents::begin_deletions_in(tx, &documents, sweep_due).await?;
    sqlx::query("DELETE FROM channels WHERE id = $1")
        .bind(channel)
        .execute(&mut **tx)
        .await?;
    Ok(documents)
}

/// The `meta` of each private channel of `space` that holds a row of `user`.
/// A leave of the space would leave each of them owing a rotation.
pub async fn private_channels_of_member(
    pool: &PgPool,
    space: &Id<Document>,
    user: &Id<User>,
) -> Result<Vec<Id<Document>>, AppError> {
    let metas: Vec<uuid::Uuid> = sqlx::query_scalar(
        "SELECT d.document_id FROM channels c \
         JOIN channel_documents d ON d.channel_id = c.id AND d.kind = 'meta' \
         JOIN document_members m ON m.document_id = d.document_id AND m.user_id = $2 \
         WHERE c.space_id = $1 AND NOT c.is_public ORDER BY d.document_id",
    )
    .bind(id_to_uuid(*space))
    .bind(id_to_uuid(*user))
    .fetch_all(pool)
    .await?;
    Ok(metas.into_iter().map(uuid_row_to_id).collect())
}

/// Takes `user` out of every channel of `space` they are a member of, inside
/// `tx` and under the lock on the space document (`SRV-136`). `None` when
/// `space` is the space of no channel.
///
/// A channel that is not public owes a rotation, and goes with its documents
/// when its last member leaves (`SRV-142`). A public one owes nothing: the
/// rotation of the space covers it. The last-owner lockout holds for none of
/// them. The leave is the member's, and an owner of the space stands in for
/// the owner of each channel. Each `meta` is locked in identifier order,
/// after the space, as a self-join takes them.
///
/// The log of each channel that stays takes the entries `entries` holds for
/// it, in the same transaction (`SRV-491`). Three things refuse the whole
/// removal with [`AppError::LogMoved`], and the caller reads again. A log
/// moved, a channel named does not hold the member, or one they must sign
/// for is left out.
pub(super) async fn leave_space_channels_in(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    space: Id<Space>,
    user: Id<User>,
    entries: &super::RemovalEntries,
    sweep_due: Instant<UnixSec>,
) -> Result<Option<super::SpaceLeave>, AppError> {
    let space = id_to_uuid(space);
    let user_typed = user;
    let user = id_to_uuid(user);
    let any: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM channels WHERE space_id = $1)")
            .bind(space)
            .fetch_one(&mut **tx)
            .await?;
    if !any {
        return if entries.channels.is_empty() {
            Ok(None)
        } else {
            Err(AppError::LogMoved)
        };
    }
    let channels: Vec<(uuid::Uuid, uuid::Uuid, bool)> = sqlx::query_as(
        "SELECT c.id, d.document_id, c.is_public FROM channels c \
         JOIN channel_documents d ON d.channel_id = c.id AND d.kind = 'meta' \
         JOIN document_members m ON m.document_id = d.document_id AND m.user_id = $2 \
         WHERE c.space_id = $1 ORDER BY d.document_id",
    )
    .bind(space)
    .bind(user)
    .fetch_all(&mut **tx)
    .await?;
    let named = |removal: &super::ChannelRemoval| {
        let meta = id_to_uuid(removal.meta.document_id());
        channels.iter().any(|(_, held, _)| *held == meta)
    };
    if !entries.channels.iter().all(named) {
        return Err(AppError::LogMoved);
    }
    let mut leave = super::SpaceLeave::default();
    for (channel, meta, public) in channels {
        let channel: Id<Channel> = uuid_row_to_id(channel);
        let meta_id: Id<Document> = uuid_row_to_id(meta);
        super::members::lock_document(tx, meta_id).await?;
        let members: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM document_members WHERE document_id = $1")
                .bind(meta)
                .fetch_one(&mut **tx)
                .await?;
        super::members::drop_member_row(tx, meta_id, user_typed).await?;
        if members == 1 && !public {
            let documents = delete_channel_in(tx, channel, sweep_due).await?;
            leave.deleted.push((meta_id, documents));
            continue;
        }
        sign_channel_removal(tx, meta_id, entries).await?;
        if !public {
            super::members::owe_rotation(tx, meta_id).await?;
            leave.owed.push(meta_id);
        }
        leave.left.push(meta_id);
    }
    Ok(Some(leave))
}

/// Appends the entries `entries` holds for the channel of `meta`, under the
/// lock on `meta` (`SRV-491`).
async fn sign_channel_removal(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    meta: Id<Document>,
    entries: &super::RemovalEntries,
) -> Result<(), AppError> {
    let mut removals = entries.channels.iter();
    if let Some(removal) = removals.find(|removal| removal.meta.document_id() == meta) {
        super::members::append_entry(tx, meta, &removal.entry).await?;
        for entry in &removal.continued {
            super::members::append_entry(tx, meta, entry).await?;
        }
        return Ok(());
    }
    if entries.signed == super::SignedChannels::Named {
        return Ok(());
    }
    // A log that holds nothing predates it, and takes no entry.
    match super::members::record_change(tx, meta, None).await {
        Err(AppError::BadRequest(_)) => Err(AppError::LogMoved),
        recorded => recorded,
    }
}

/// The end of the log of each channel of `space` that `member` is in, with
/// their role there. For another member than `signer`, it lists only the
/// channels `signer` owns (`SRV-492`). A channel with an empty log is left
/// out.
pub async fn channel_departures(
    pool: &PgPool,
    space: &Id<Document>,
    member: &Id<User>,
    signer: &Id<User>,
) -> Result<Vec<ChannelDeparture>, AppError> {
    let rows = sqlx::query(
        "SELECT d.document_id, m.role, \
           (SELECT COUNT(*) FROM document_membership_log l WHERE l.document_id = d.document_id) \
             AS length, last.entry \
         FROM channels c \
         JOIN channel_documents d ON d.channel_id = c.id AND d.kind = 'meta' \
         JOIN document_members m ON m.document_id = d.document_id AND m.user_id = $2 \
         JOIN LATERAL (SELECT entry FROM document_membership_log l \
           WHERE l.document_id = d.document_id ORDER BY position DESC LIMIT 1) last ON true \
         WHERE c.space_id = $1 AND ($2 = $3 OR EXISTS (SELECT 1 FROM document_members o \
           WHERE o.document_id = d.document_id AND o.user_id = $3 AND o.role = 'owner')) \
         ORDER BY d.document_id",
    )
    .bind(id_to_uuid(*space))
    .bind(id_to_uuid(*member))
    .bind(id_to_uuid(*signer))
    .fetch_all(pool)
    .await?;
    rows.iter()
        .map(|row| {
            let length: i64 = row.try_get("length")?;
            let length = usize::try_from(length).map_err(|e| sqlx::Error::Decode(Box::new(e)))?;
            let last: Vec<u8> = row.try_get("entry")?;
            let role: String = row.try_get("role")?;
            Ok(ChannelDeparture {
                meta: Id::<Meta>::from_document(uuid_row_to_id(row.try_get("document_id")?)),
                role: decode_role(&role)?,
                length: ambre_protocol::place_after(length),
                last: ambre_core::Encoded::new(last),
            })
        })
        .collect()
}

/// The end of the log of one channel a member may be removed from with its
/// space (`SRV-492`).
#[derive(Debug)]
pub struct ChannelDeparture {
    pub meta: Id<Meta>,
    /// The role of the member in the channel.
    pub role: ambre_core::Role,
    pub length: ambre_core::Seq<ambre_protocol::LogPlaces>,
    pub last: ambre_core::Encoded<ambre_core::EncodedLogEntry>,
}

/// The channel whose `meta` is `document_id`, with its public flag. `None`
/// for any other document.
pub(super) async fn channel_of_meta(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    document_id: Id<Document>,
) -> Result<Option<ChannelMeta>, AppError> {
    let document_id = id_to_uuid(document_id);
    let row: Option<(uuid::Uuid, bool)> = sqlx::query_as(
        "SELECT c.id, c.is_public FROM channel_documents d \
         JOIN channels c ON c.id = d.channel_id \
         WHERE d.document_id = $1 AND d.kind = 'meta'",
    )
    .bind(document_id)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(row.map(|(channel, public)| ChannelMeta {
        id: uuid_row_to_id(channel),
        visibility: if public {
            ambre_core::Visibility::Public
        } else {
            ambre_core::Visibility::Private
        },
    }))
}

/// The channel whose `meta` a document is, with whether its space lists it.
#[derive(Debug, Clone, Copy)]
pub(super) struct ChannelMeta {
    pub(super) id: Id<Channel>,
    pub(super) visibility: ambre_core::Visibility,
}

/// Add `user_id` to the members of a channel's `meta`, unless a row is there.
///
/// Answers whether it wrote a row. An existing row is left as it is, so a
/// self-join never lowers an owner nor swaps the key of a member. The entry
/// the joining member signed lands with a new row alone, in one transaction
/// and under the document lock every membership change takes (`SRV-107`).
///
/// The membership of `space` is read again under a share lock on the space
/// document, taken before `meta`'s. A leave of the space holds that lock
/// while it empties every channel of it, so no join lands behind it
/// (`SRV-136`). A caller no longer a member is refused with a 403. A caller
/// who holds the most channels an account may hold is refused with a 409
/// (`SRV-442`).
pub async fn add_channel_member_if_absent(
    pool: &PgPool,
    space: &Id<Space>,
    meta_id: &Id<Meta>,
    user_id: &Id<User>,
    role: ambre_core::Role,
    doc_key_enc: &ambre_core::Encoded<ambre_core::WrappedDocKey>,
    entry: Option<&LogEntry>,
) -> Result<bool, AppError> {
    let uid = id_to_uuid(*user_id);
    let did = id_to_uuid(*meta_id);
    let space = id_to_uuid(space.document_id());
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT 1 FROM documents WHERE id = $1 FOR SHARE")
        .bind(space)
        .fetch_optional(&mut *tx)
        .await?;
    let member: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM document_members WHERE document_id = $1 AND user_id = $2)",
    )
    .bind(space)
    .bind(uid)
    .fetch_one(&mut *tx)
    .await?;
    if !member {
        return Err(AppError::Forbidden);
    }
    super::members::lock_document(&mut tx, meta_id.document_id()).await?;
    // A new row holds the cap of the channels of an account (`SRV-442`).
    if super::consent::row_consent(&mut tx, meta_id.document_id(), *user_id)
        .await?
        .is_none()
    {
        super::consent::ensure_channel_room(&mut tx, *user_id).await?;
    }
    let done = sqlx::query(
        "INSERT INTO document_members (document_id, user_id, role, doc_key_enc, invited_by) \
         VALUES ($1, $2, $3, $4, $2) ON CONFLICT (document_id, user_id) DO NOTHING",
    )
    .bind(did)
    .bind(uid)
    .bind(role.as_str())
    .bind(doc_key_enc.as_bytes())
    .execute(&mut *tx)
    .await?;
    let joined = done.rows_affected() == 1;
    if joined {
        super::members::record_change(&mut tx, meta_id.document_id(), entry).await?;
    }
    tx.commit().await?;
    Ok(joined)
}

/// A direct message to create: its documents, its members, and the log of
/// its `meta` (`SRV-175`).
pub struct NewDirectMessage<'a> {
    pub channel_id: Id<Channel>,
    pub meta_id: Id<Meta>,
    pub segment_id: Id<Segment>,
    /// Who creates it: a member too, and the author of every entry.
    pub creator: Id<User>,
    /// Every member, the creator included, with the key wrapped for them.
    pub members: &'a [(Id<User>, ambre_core::Encoded<ambre_core::WrappedDocKey>)],
    /// The log of `meta`, in position order.
    pub entries: &'a [LogEntry],
}

/// What a direct message request found or made.
#[derive(Debug, PartialEq, Eq)]
pub enum DirectMessage {
    /// The relay made the direct message the request named. `pending` names
    /// each member it asked, who shares no space with the creator
    /// (`SRV-435`, `SRV-437`).
    Created { pending: Vec<Id<User>> },
    /// A direct message of exactly these members was there already, so
    /// nothing was written (`SRV-176`).
    Existing(Id<Channel>),
}

/// Find the direct message of exactly `new.members` whose creator is one of
/// them, or create it in one transaction (`SRV-175`, `SRV-176`, `SRV-430`).
///
/// An advisory lock on the sorted member set holds the lookup and the
/// creation together. So two concurrent requests for one set meet there, and
/// the second finds the first. The new channel belongs to no space and is not
/// public. Every member gets an editor row on `meta`, so nobody owns it. The
/// segment gets no row: its access resolves to `meta` (`access_document!`).
///
/// A member who shares no space with the creator gets a pending row
/// (`SRV-437`). The creation holds three caps, each a 409 that writes
/// nothing. They bound the creations of a day (`SRV-441`), the channels of
/// each member (`SRV-442`) and the requests of each pending one (`SRV-443`).
pub async fn find_or_create_direct_message(
    pool: &PgPool,
    new: &NewDirectMessage<'_>,
) -> Result<DirectMessage, AppError> {
    let mut members: Vec<uuid::Uuid> = new.members.iter().map(|(u, _)| id_to_uuid(*u)).collect();
    members.sort_unstable();
    let lock_key = members
        .iter()
        .map(uuid::Uuid::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(format!("direct:{lock_key}"))
        .execute(&mut *tx)
        .await?;
    // A direct message answers only while its creator is one of the set.
    // The creator chose its channel identifier. One who left a direct
    // message of three leaves no channel that answers for the two others
    // (`SRV-430`, audit `W641`).
    let existing: Option<uuid::Uuid> = sqlx::query_scalar(
        "SELECT c.id FROM channels c \
         JOIN channel_documents d ON d.channel_id = c.id AND d.kind = 'meta' \
         JOIN documents o ON o.id = d.document_id \
         WHERE c.space_id IS NULL AND o.owner_id = ANY($1) \
         AND (SELECT array_agg(m.user_id ORDER BY m.user_id) \
         FROM document_members m WHERE m.document_id = d.document_id) = $1 \
         ORDER BY c.id LIMIT 1",
    )
    .bind(&members)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(existing) = existing {
        return Ok(DirectMessage::Existing(uuid_row_to_id(existing)));
    }
    super::consent::record_direct_creation(&mut tx, new.creator).await?;
    // The accounts in identifier order, as `lock_account` asks.
    let mut ordered: Vec<Id<User>> = new.members.iter().map(|(u, _)| *u).collect();
    ordered.sort_unstable_by_key(|u| id_to_uuid(*u));
    let mut pending = Vec::new();
    for &member in &ordered {
        let consent = if member == new.creator {
            super::Consent::Accepted
        } else {
            super::consent::consent_of(&mut tx, new.creator, member).await?
        };
        // A row the member was not asked for counts against their requests
        // alone, never against their channels (`SRV-446`).
        match consent {
            super::Consent::Accepted => {
                super::consent::ensure_channel_room(&mut tx, member).await?;
            }
            super::Consent::Pending => {
                super::consent::ensure_request_room(&mut tx, member).await?;
                pending.push(member);
            }
        }
    }
    let conflict = || AppError::Conflict {
        detail: "the channel or one of its documents already exists".into(),
    };
    let creator = id_to_uuid(new.creator);
    let channel = id_to_uuid(new.channel_id);
    for document in [new.meta_id.document_id(), new.segment_id.document_id()] {
        let done = sqlx::query(
            "INSERT INTO documents (id, owner_id, doc_type) VALUES ($1, $2, 'murmure') \
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(id_to_uuid(document))
        .bind(creator)
        .execute(&mut *tx)
        .await?;
        if done.rows_affected() != 1 {
            return Err(conflict());
        }
    }
    let done = sqlx::query(
        "INSERT INTO channels (id, space_id, is_public) VALUES ($1, NULL, false) \
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(channel)
    .execute(&mut *tx)
    .await?;
    if done.rows_affected() != 1 {
        return Err(conflict());
    }
    for (document, kind) in [
        (new.meta_id.document_id(), ChannelDocumentKind::Meta),
        (new.segment_id.document_id(), ChannelDocumentKind::Segment),
    ] {
        sqlx::query(insert_channel_document!())
            .bind(id_to_uuid(document))
            .bind(channel)
            .bind(kind.as_str())
            .execute(&mut *tx)
            .await?;
    }
    let meta = id_to_uuid(new.meta_id);
    for (member, doc_key_enc) in new.members {
        sqlx::query(
            "INSERT INTO document_members \
             (document_id, user_id, role, doc_key_enc, invited_by, pending) \
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(meta)
        .bind(id_to_uuid(*member))
        .bind(ambre_core::Role::Editor.as_str())
        .bind(doc_key_enc.as_bytes())
        .bind(creator)
        .bind(pending.contains(member))
        .execute(&mut *tx)
        .await?;
    }
    for entry in new.entries {
        super::members::append_entry(&mut tx, new.meta_id.document_id(), entry).await?;
    }
    tx.commit().await?;
    Ok(DirectMessage::Created { pending })
}
