// ambre-server/src/db/channels.rs
// The channel register: which documents a channel groups, and their kind
// (`ambre-spec-server.md section 3`). Access to each of them is the member
// rows of the channel's `meta` document, resolved in `members.rs`.

use super::*;
use ambre_core::ChannelDocumentKind;

/// Insert one channel document, by its id, channel and kind. A segment enters
/// `active`, and no other kind carries a state. A macro rather than a `const`,
/// so `concat!` keeps each query `&'static`.
macro_rules! insert_channel_document {
    () => {
        "INSERT INTO channel_documents (document_id, channel_id, kind, state) \
         VALUES ($1, $2, $3, CASE WHEN $3 = 'segment' THEN 'active' END)"
    };
}
pub(super) use insert_channel_document;

/// One document a channel groups.
#[derive(Debug)]
pub struct ChannelDocumentRow {
    pub document_id: Id<Document>,
    pub kind: ambre_core::ChannelDocumentKind,
}

/// The documents whose members are those of `document_id`. A channel's
/// `meta` decides access to every document of its channel (`SRV-103`), so a
/// change of its rows changes the members of each. Any other document
/// answers itself alone.
pub async fn documents_sharing_members(
    pool: &PgPool,
    document_id: &Id<Document>,
) -> Result<Vec<Id<Document>>, AppError> {
    let rows: Vec<uuid::Uuid> = sqlx::query_scalar(
        "SELECT d.document_id FROM channel_documents m \
         JOIN channel_documents d ON d.channel_id = m.channel_id \
         WHERE m.document_id = $1 AND m.kind = 'meta'",
    )
    .bind(id_to_uuid(*document_id))
    .fetch_all(pool)
    .await?;
    if rows.is_empty() {
        return Ok(vec![*document_id]);
    }
    Ok(rows.into_iter().map(uuid_row_to_id).collect())
}

/// The documents a channel groups, `meta` first, then by identifier.
///
/// An unknown channel groups nothing, so it answers an empty list.
pub async fn list_channel_documents(
    pool: &PgPool,
    channel_id: &Id<Channel>,
) -> Result<Vec<ChannelDocumentRow>, AppError> {
    let rows = sqlx::query(
        "SELECT document_id, kind FROM channel_documents WHERE channel_id = $1 \
         ORDER BY kind <> 'meta', document_id",
    )
    .bind(id_to_uuid(*channel_id))
    .fetch_all(pool)
    .await?;
    rows.into_iter()
        .map(|r| {
            let document_id: uuid::Uuid = r.try_get("document_id")?;
            let kind: String = r.try_get("kind")?;
            Ok(ChannelDocumentRow {
                document_id: uuid_row_to_id(document_id),
                kind: decode_kind(&kind)?,
            })
        })
        .collect()
}

/// A stored kind. A word no build wrote is a decode error: the column's
/// check constraint admits none.
pub(super) fn decode_kind(word: &str) -> Result<ambre_core::ChannelDocumentKind, AppError> {
    ambre_core::ChannelDocumentKind::parse(word).ok_or_else(|| {
        AppError::Database(sqlx::Error::Decode(
            format!("unknown channel document kind {word:?}").into(),
        ))
    })
}

/// What the relay holds of a channel: its space and its public flag
/// (`ZK-015`), and the `meta` document its access resolves to.
#[derive(Debug)]
pub struct ChannelRow {
    /// Absent for a direct message.
    pub space_id: Option<Id<Space>>,
    pub visibility: ambre_core::Visibility,
    /// Absent only for a channel whose `meta` was never registered.
    pub meta_id: Option<Id<Meta>>,
    /// Whether it waits in the trash, alone or with its space.
    pub shelf: super::Shelf,
}

/// The channel, or `None` when the relay holds no such channel.
pub async fn get_channel(
    pool: &PgPool,
    channel_id: &Id<Channel>,
) -> Result<Option<ChannelRow>, AppError> {
    let row = sqlx::query(concat!(
        "SELECT c.space_id, c.is_public, d.id AS meta_id, ",
        waits!(),
        " AS trashed FROM channels c \
         LEFT JOIN channel_documents k ON k.channel_id = c.id AND k.kind = 'meta' \
         LEFT JOIN documents d ON d.id = k.document_id \
         WHERE c.id = $1",
    ))
    .bind(id_to_uuid(*channel_id))
    .fetch_optional(pool)
    .await?;
    row.map(|r| {
        let space_id: Option<uuid::Uuid> = r.try_get("space_id")?;
        let meta_id: Option<uuid::Uuid> = r.try_get("meta_id")?;
        Ok(ChannelRow {
            space_id: space_id.map(uuid_row_to_id),
            visibility: ambre_core::Visibility::public_if(r.try_get("is_public")?),
            meta_id: meta_id.map(uuid_row_to_id),
            shelf: if r.try_get("trashed")? {
                super::Shelf::Trash
            } else {
                super::Shelf::Live
            },
        })
    })
    .transpose()
}

/// A channel `user` is a member of, as their listing answers it.
#[derive(Debug, PartialEq, Eq)]
pub struct MemberChannelRow {
    pub id: Id<Channel>,
    /// `None` for a direct message.
    pub space_id: Option<Id<Space>>,
    pub visibility: ambre_core::Visibility,
    pub meta_id: Id<Meta>,
    /// The name sealed beside `meta`, if any (`SRV-219`).
    pub name_enc: Option<ambre_core::Encoded<ambre_core::SealedName>>,
    /// The caller's copy of the channel key, and the exchange key of whoever
    /// wrapped it, `None` for a self-wrapped row.
    pub doc_key_enc: ambre_core::Encoded<ambre_core::WrappedDocKey>,
    pub wrapper_exchange_pubkey: Option<FixedBytes<ambre_core::ExchangePublicKey>>,
    /// The signing key of whoever wrapped the caller's copy, which a wrap of
    /// version 2 binds (`SRV-420`). `None` as `wrapper_exchange_pubkey` is.
    pub wrapper_signing_pubkey: Option<FixedBytes<ambre_core::PublicKey>>,
    /// For a direct message, the display names of its other members, by
    /// name then id. Empty for a channel of a space (`SRV-220`).
    pub peers: Vec<ambre_core::Validated<ambre_core::DisplayName>>,
    /// The highest sequence number the register holds for `meta`. The
    /// ephemeral store may hold a higher one not yet flushed.
    pub meta_durable_last: ambre_core::Seq<ambre_core::Relay>,
    /// The members past their invitation, as a push counts them (`SRV-452`).
    pub members: ambre_core::Count<ambre_core::Members>,
}

/// Every channel whose `meta` holds a row of `user`, by identifier
/// (`SRV-191`). One in the trash, or in a space there, is left out. Each comes with the name sealed beside its `meta` (`SRV-219`). A direct
/// message also lists its other members (`SRV-220`).
pub async fn list_member_channels(
    pool: &PgPool,
    user: &Id<User>,
) -> Result<Vec<MemberChannelRow>, AppError> {
    let rows = sqlx::query(concat!(
        "SELECT c.id, c.space_id, c.is_public, k.document_id, d.name_enc, m.doc_key_enc, \
         inv.exchange_pubkey AS wrapper_exchange_pubkey, inv.signing_pubkey AS wrapper_signing_pubkey, \
         CASE WHEN c.space_id IS NULL THEN ARRAY(SELECT u.display_name \
           FROM document_members pm JOIN users u ON u.id = pm.user_id \
           WHERE pm.document_id = k.document_id AND pm.user_id <> $1 \
           ORDER BY u.display_name, u.id) ELSE ARRAY[]::text[] END AS peers, \
         GREATEST( \
             COALESCE((SELECT MAX(u.seq) FROM updates u \
                       WHERE u.document_id = k.document_id), 0), \
             COALESCE((SELECT MAX(s.covered_seq) FROM snapshots s \
                       WHERE s.document_id = k.document_id), 0) \
         ) AS meta_durable_last, \
         (SELECT count(*) FROM document_members cm \
          WHERE cm.document_id = k.document_id AND NOT cm.pending) AS members \
         FROM channels c \
         JOIN channel_documents k ON k.channel_id = c.id AND k.kind = 'meta' \
         JOIN documents d ON d.id = k.document_id \
         JOIN document_members m ON m.document_id = k.document_id \
         LEFT JOIN users inv ON inv.id = m.invited_by \
         WHERE m.user_id = $1 AND NOT m.pending AND NOT ",
        waits!(),
        " ORDER BY c.id",
    ))
    .bind(id_to_uuid(*user))
    .fetch_all(pool)
    .await?;
    rows.into_iter()
        .map(|r| {
            let space_id: Option<uuid::Uuid> = r.try_get("space_id")?;
            Ok(MemberChannelRow {
                id: uuid_row_to_id(r.try_get("id")?),
                space_id: space_id.map(uuid_row_to_id),
                visibility: ambre_core::Visibility::public_if(r.try_get("is_public")?),
                meta_id: Id::<Meta>::from_document(uuid_row_to_id(r.try_get("document_id")?)),
                name_enc: r
                    .try_get::<Option<Vec<u8>>, _>("name_enc")?
                    .map(ambre_core::Encoded::new),
                doc_key_enc: ambre_core::Encoded::new(r.try_get("doc_key_enc")?),
                wrapper_exchange_pubkey: decode_opt_exchange_key(
                    r.try_get("wrapper_exchange_pubkey")?,
                )?,
                wrapper_signing_pubkey: super::decode_opt_role(
                    r.try_get("wrapper_signing_pubkey")?,
                )?,
                peers: decode_display_names(r.try_get("peers")?)?,
                meta_durable_last: decode_seq(r.try_get("meta_durable_last")?)?,
                members: ambre_core::Count::<ambre_core::Members>::try_from(
                    r.try_get::<i64, _>("members")?,
                )
                .map_err(|e| sqlx::Error::Decode(Box::new(e)))?,
            })
        })
        .collect()
}

/// The channel a document belongs to, or `None` for a document outside
/// every channel.
pub async fn channel_of_document(
    pool: &PgPool,
    document_id: &Id<Document>,
) -> Result<Option<Id<Channel>>, AppError> {
    let channel: Option<uuid::Uuid> =
        sqlx::query_scalar("SELECT channel_id FROM channel_documents WHERE document_id = $1")
            .bind(id_to_uuid(*document_id))
            .fetch_optional(pool)
            .await?;
    Ok(channel.map(uuid_row_to_id))
}

/// The role `user_id` holds on a document, or `None` for a stranger to it.
/// A pending row of a direct message reads as none (`SRV-435`).
///
/// # Errors
/// [`AppError::InTrash`] for a member of a document in the trash (`SRV-454`).
/// A stored role no build wrote is a decode error: the column's check
/// constraint admits none.
pub async fn member_role(
    pool: &PgPool,
    document_id: &Id<Document>,
    user_id: &Id<User>,
) -> Result<Option<ambre_core::Role>, AppError> {
    let row: Option<(String, bool)> = sqlx::query_as(concat!(
        "SELECT m.role, ",
        waits!(),
        " FROM document_members m JOIN documents d ON d.id = m.document_id \
         WHERE m.document_id = $1 AND m.user_id = $2 AND NOT m.pending"
    ))
    .bind(id_to_uuid(*document_id))
    .bind(id_to_uuid(*user_id))
    .fetch_optional(pool)
    .await?;
    match row {
        Some((_, true)) => Err(AppError::InTrash),
        Some((role, false)) => Ok(Some(decode_role(&role)?)),
        None => Ok(None),
    }
}

/// As [`member_role`], in the trash too. It serves a member who leaves, whom
/// the trash holds back from nothing (`SRV-483`).
///
/// # Errors
/// A stored role no build wrote is a decode error.
pub async fn standing_role(
    pool: &PgPool,
    document_id: &Id<Document>,
    user_id: &Id<User>,
) -> Result<Option<ambre_core::Role>, AppError> {
    let role: Option<String> = sqlx::query_scalar(
        "SELECT role FROM document_members WHERE document_id = $1 AND user_id = $2 \
         AND NOT pending",
    )
    .bind(id_to_uuid(*document_id))
    .bind(id_to_uuid(*user_id))
    .fetch_optional(pool)
    .await?;
    Ok(decode_role_opt(role)?)
}

/// A channel to register: its space, its flag, and its first two documents.
#[derive(Debug, Clone, Copy)]
pub struct NewChannel {
    pub channel_id: Id<Channel>,
    pub space_id: Id<Space>,
    pub visibility: ambre_core::Visibility,
    pub meta_id: Id<Meta>,
    pub segment_id: Id<Segment>,
}

/// Register a channel with its `meta` and its first segment, in one
/// transaction.
///
/// A retry of the same registration answers `Ok`, so a client that lost the
/// answer may send it again. A channel id or a document already registered
/// otherwise fails with a 409, and nothing is written.
pub async fn register_channel(pool: &PgPool, new: &NewChannel) -> Result<(), AppError> {
    let channel = id_to_uuid(new.channel_id);
    let space = id_to_uuid(new.space_id);
    let mut tx = pool.begin().await?;
    // A channel joins a space the relay holds as one (`SRV-448`).
    let is_space: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM spaces WHERE id = $1)")
        .bind(space)
        .fetch_one(&mut *tx)
        .await?;
    if !is_space {
        return Err(AppError::Forbidden);
    }
    sqlx::query(
        "INSERT INTO channels (id, space_id, is_public) VALUES ($1, $2, $3) \
         ON CONFLICT (id) DO NOTHING",
    )
    .bind(channel)
    .bind(space)
    .bind(new.visibility == ambre_core::Visibility::Public)
    .execute(&mut *tx)
    .await?;
    let (space_id, is_public): (Option<uuid::Uuid>, bool) =
        sqlx::query_as("SELECT space_id, is_public FROM channels WHERE id = $1")
            .bind(channel)
            .fetch_one(&mut *tx)
            .await?;
    let conflict = || AppError::Conflict {
        detail: "the channel or one of its documents is already registered".into(),
    };
    if space_id != Some(space) || ambre_core::Visibility::public_if(is_public) != new.visibility {
        return Err(conflict());
    }
    // Each member of `meta` gains a channel, under the cap of an account
    // (`SRV-442`). A second registration gains none.
    let meta = id_to_uuid(new.meta_id.document_id());
    let registered: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM channel_documents WHERE document_id = $1)",
    )
    .bind(meta)
    .fetch_one(&mut *tx)
    .await?;
    if !registered {
        // A new channel holds only members of its space, so no outsider
        // reads it (`SRV-448`).
        let outsider: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM document_members m WHERE m.document_id = $1 \
             AND NOT EXISTS (SELECT 1 FROM document_members s WHERE s.document_id = $2 \
             AND s.user_id = m.user_id AND NOT s.pending))",
        )
        .bind(meta)
        .bind(space)
        .fetch_one(&mut *tx)
        .await?;
        if outsider {
            return Err(AppError::Conflict {
                detail: "a member of the meta is no member of the space".into(),
            });
        }
        let members: Vec<uuid::Uuid> = sqlx::query_scalar(
            // A pending row counts against the requests alone (`SRV-446`).
            "SELECT user_id FROM document_members WHERE document_id = $1 AND NOT pending \
             ORDER BY user_id",
        )
        .bind(meta)
        .fetch_all(&mut *tx)
        .await?;
        for member in members {
            super::consent::ensure_channel_room(&mut tx, uuid_row_to_id(member)).await?;
        }
    }
    for (document, kind) in [
        (new.meta_id.document_id(), ChannelDocumentKind::Meta),
        (new.segment_id.document_id(), ChannelDocumentKind::Segment),
    ] {
        let document = id_to_uuid(document);
        sqlx::query(concat!(
            insert_channel_document!(),
            " ON CONFLICT DO NOTHING"
        ))
        .bind(document)
        .bind(channel)
        .bind(kind.as_str())
        .execute(&mut *tx)
        .await?;
        let held: Option<(uuid::Uuid, String)> =
            sqlx::query_as("SELECT channel_id, kind FROM channel_documents WHERE document_id = $1")
                .bind(document)
                .fetch_optional(&mut *tx)
                .await?;
        if held.as_ref().map(|(c, k)| (*c, k.as_str())) != Some((channel, kind.as_str())) {
            return Err(conflict());
        }
    }
    tx.commit().await?;
    Ok(())
}

/// Close the active segment `closing` of a channel into `successor`, in one
/// transaction (`SRV-194`), and answer the channel's active segment after it.
///
/// The channel row is locked first, so two closes take turns. The second
/// finds `closing` already closing, and answers the successor the first
/// registered (`SRV-195`). A close while another segment of the channel is
/// still closing is refused with a 409 (`SRV-196`). So is a `closing` that is
/// not the active segment, or a successor already registered.
pub async fn close_segment(
    pool: &PgPool,
    channel_id: &Id<Channel>,
    closing: Id<Segment>,
    successor: Id<Segment>,
) -> Result<Id<Segment>, AppError> {
    let channel = id_to_uuid(*channel_id);
    let conflict = |detail: &str| AppError::Conflict {
        detail: detail.into(),
    };
    let mut tx = pool.begin().await?;
    sqlx::query_scalar::<_, uuid::Uuid>("SELECT id FROM channels WHERE id = $1 FOR UPDATE")
        .bind(channel)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(AppError::NotFound {
            resource: crate::error::Resource::Channel,
        })?;
    let live: Vec<(uuid::Uuid, String)> = sqlx::query_as(
        "SELECT document_id, state FROM channel_documents \
         WHERE channel_id = $1 AND state IN ('active', 'closing')",
    )
    .bind(channel)
    .fetch_all(&mut *tx)
    .await?;
    let of = |state: &str| live.iter().find(|(_, s)| s == state).map(|(d, _)| *d);
    let (active, closing_now) = (of("active"), of("closing"));
    let closing = id_to_uuid(closing.document_id());
    if closing_now == Some(closing) {
        let active = active.ok_or_else(|| conflict("the channel has no active segment"))?;
        return Ok(Id::<Segment>::from_document(uuid_row_to_id(active)));
    }
    if active != Some(closing) {
        // The closer finalized it, then vanished before `meta` named the
        // successor. Any later segment would make the active one a wrong
        // answer, so only the segment closed last learns it (`SRV-498`).
        let last: Option<uuid::Uuid> = sqlx::query_scalar(
            "SELECT document_id FROM channel_documents \
             WHERE channel_id = $1 AND closed_at IS NOT NULL \
             ORDER BY closed_at DESC, document_id DESC LIMIT 1",
        )
        .bind(channel)
        .fetch_optional(&mut *tx)
        .await?;
        return active
            .filter(|_| last == Some(closing))
            .map(|active| Id::<Segment>::from_document(uuid_row_to_id(active)))
            .ok_or_else(|| conflict("the segment is not the active one"));
    }
    if closing_now.is_some() {
        return Err(conflict("another segment of the channel is still closing"));
    }
    sqlx::query(
        "UPDATE channel_documents SET state = 'closing', closed_at = now() \
         WHERE document_id = $1",
    )
    .bind(closing)
    .execute(&mut *tx)
    .await?;
    let inserted = sqlx::query(concat!(
        insert_channel_document!(),
        " ON CONFLICT DO NOTHING"
    ))
    .bind(id_to_uuid(successor.document_id()))
    .bind(channel)
    .bind(ChannelDocumentKind::Segment.as_str())
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() != 1 {
        return Err(conflict("the successor is already registered"));
    }
    tx.commit().await?;
    Ok(successor)
}

/// Whether a finalize lease locked `document_id` against deltas (`SRV-114`).
/// The lock is its horizon, so a segment with one is locked. A document
/// outside every channel is not locked.
pub async fn segment_locked(pool: &PgPool, document_id: &Id<Document>) -> Result<bool, AppError> {
    let locked: Option<bool> = sqlx::query_scalar(
        "SELECT horizon IS NOT NULL FROM channel_documents WHERE document_id = $1",
    )
    .bind(id_to_uuid(*document_id))
    .fetch_optional(pool)
    .await?;
    Ok(locked.unwrap_or(false))
}

/// The closing segments of the channel of `document_id` that a rotation
/// retired the key of, and that no lock holds yet (`SRV-147`).
pub async fn retired_unlocked_segments(
    pool: &PgPool,
    document_id: &Id<Document>,
) -> Result<Vec<Id<Document>>, AppError> {
    let rows: Vec<uuid::Uuid> = sqlx::query_scalar(
        "SELECT s.document_id FROM channel_documents s \
         JOIN channel_documents d ON d.channel_id = s.channel_id \
         WHERE d.document_id = $1 AND s.kind = 'segment' AND s.state = 'closing' \
           AND s.key_retired AND s.horizon IS NULL",
    )
    .bind(id_to_uuid(*document_id))
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(uuid_row_to_id).collect())
}

/// Record the lock of `segment` at its delta `horizon`, unless a lock holds
/// it already: a lock is set once. Answers the horizon it records, which is
/// never under the highest delta number of the durable store.
pub async fn record_lock(
    pool: &PgPool,
    segment: &Id<Document>,
    horizon: ambre_core::Seq<ambre_core::Relay>,
) -> Result<ambre_core::Seq<ambre_core::Relay>, AppError> {
    // A reset of the ephemeral store leaves its counter at 0, while the
    // register holds every delta. So the horizon takes the larger of the two
    // (`SRV-290`).
    let mut tx = pool.begin().await?;
    let horizon = horizon.max(super::durable_seq(&mut *tx, segment).await?);
    sqlx::query(
        "UPDATE channel_documents SET horizon = $2 WHERE document_id = $1 AND horizon IS NULL",
    )
    .bind(id_to_uuid(*segment))
    .bind(horizon.to_i64_saturating())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(horizon)
}

/// Register `amendments` as the one amendments document of the locked
/// segment `segment` (`SRV-201`), and answer the one the segment holds after.
///
/// The channel row is locked first, so two registrations take turns. The
/// second finds the first one's document, and is answered it (`SRV-202`).
/// A segment of another channel, or not yet locked, is refused with a 409.
/// So is an `amendments` already registered.
pub async fn register_amendments(
    pool: &PgPool,
    channel_id: &Id<Channel>,
    segment: Id<Segment>,
    amendments: Id<Document>,
) -> Result<Id<Document>, AppError> {
    let channel = id_to_uuid(*channel_id);
    let conflict = |detail: &str| AppError::Conflict {
        detail: detail.into(),
    };
    let mut tx = pool.begin().await?;
    sqlx::query_scalar::<_, uuid::Uuid>("SELECT id FROM channels WHERE id = $1 FOR UPDATE")
        .bind(channel)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(AppError::NotFound {
            resource: crate::error::Resource::Channel,
        })?;
    let segment = id_to_uuid(segment.document_id());
    let locked: Option<bool> = sqlx::query_scalar(
        "SELECT horizon IS NOT NULL FROM channel_documents \
         WHERE document_id = $1 AND channel_id = $2 AND kind = 'segment'",
    )
    .bind(segment)
    .bind(channel)
    .fetch_optional(&mut *tx)
    .await?;
    if locked != Some(true) {
        return Err(conflict(
            "the segment is not a locked segment of the channel",
        ));
    }
    let held: Option<uuid::Uuid> =
        sqlx::query_scalar("SELECT document_id FROM channel_documents WHERE amends = $1")
            .bind(segment)
            .fetch_optional(&mut *tx)
            .await?;
    if let Some(held) = held {
        return Ok(uuid_row_to_id(held));
    }
    let inserted = sqlx::query(
        "INSERT INTO channel_documents (document_id, channel_id, kind, amends) \
         VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
    )
    .bind(id_to_uuid(amendments))
    .bind(channel)
    .bind(ChannelDocumentKind::Amendments.as_str())
    .bind(segment)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() != 1 {
        return Err(conflict("the amendments document is already registered"));
    }
    tx.commit().await?;
    Ok(amendments)
}

/// The thread document the relay holds for the root message `root` of
/// `channel_id`, or `None` while no registration linked one (`SRV-374`).
pub async fn held_thread(
    pool: &PgPool,
    channel_id: &Id<Channel>,
    root: Id<Message>,
) -> Result<Option<Id<Document>>, AppError> {
    let held: Option<uuid::Uuid> = sqlx::query_scalar(
        "SELECT document_id FROM channel_documents WHERE channel_id = $1 AND thread_root = $2",
    )
    .bind(id_to_uuid(*channel_id))
    .bind(id_to_uuid(root))
    .fetch_optional(pool)
    .await?;
    Ok(held.map(uuid_row_to_id))
}

/// Register `thread` as the one thread document of the root message `root`
/// (`SRV-213`), and answer the one the root holds after.
///
/// The channel row is locked first, so two registrations take turns. The
/// second finds the first one's document, and is answered it (`SRV-214`).
/// A `thread` already registered is refused with a 409, and so is a
/// `thread` the channel keeps an erasure of (`SRV-353`).
pub async fn register_thread(
    pool: &PgPool,
    channel_id: &Id<Channel>,
    root: Id<Message>,
    thread: Id<Document>,
) -> Result<Id<Document>, AppError> {
    let channel = id_to_uuid(*channel_id);
    let root = id_to_uuid(root);
    let mut tx = pool.begin().await?;
    sqlx::query_scalar::<_, uuid::Uuid>("SELECT id FROM channels WHERE id = $1 FOR UPDATE")
        .bind(channel)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(AppError::NotFound {
            resource: crate::error::Resource::Channel,
        })?;
    let held: Option<uuid::Uuid> = sqlx::query_scalar(
        "SELECT document_id FROM channel_documents WHERE channel_id = $1 AND thread_root = $2",
    )
    .bind(channel)
    .bind(root)
    .fetch_optional(&mut *tx)
    .await?;
    if let Some(held) = held {
        return Ok(uuid_row_to_id(held));
    }
    // Every census passes an erased id that the relay hides. A link after the
    // erasure would let the relay hide a thread with content. The channel row
    // lock orders the two steps (`SRV-353`).
    let erased: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM channel_erasures WHERE channel_id = $1 AND thread_id = $2)",
    )
    .bind(channel)
    .bind(id_to_uuid(thread))
    .fetch_one(&mut *tx)
    .await?;
    if erased {
        return Err(AppError::Conflict {
            detail: "the channel erased the thread name".into(),
        });
    }
    let inserted = sqlx::query(
        "INSERT INTO channel_documents (document_id, channel_id, kind, thread_root) \
         VALUES ($1, $2, $3, $4) ON CONFLICT DO NOTHING",
    )
    .bind(id_to_uuid(thread))
    .bind(channel)
    .bind(ChannelDocumentKind::Thread.as_str())
    .bind(root)
    .execute(&mut *tx)
    .await?;
    if inserted.rows_affected() != 1 {
        return Err(AppError::Conflict {
            detail: "the thread document is already registered".into(),
        });
    }
    tx.commit().await?;
    Ok(thread)
}

/// One erasure of a thread name, as the relay keeps it (`SRV-347`). Each
/// client checks the signature against the log of the channel itself
/// (`SYNC-322`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadErasureRow {
    pub thread: Id<Document>,
    pub signer: FixedBytes<ambre_core::PublicKey>,
    pub signature: FixedBytes<ambre_core::Signature>,
}

/// Records the owner's erasures of `erasures` in `channel_id` (`SRV-347`),
/// all or none, in one transaction (`SRV-424`). A later erasure of the same
/// thread replaces the stored one (`SRV-423`): the signer of the first may
/// have left the log since.
///
/// The channel row lock orders the erasures against a thread registration,
/// so no erasure lands for a document the channel groups.
///
/// # Errors
/// [`AppError::NotFound`] for an unknown channel. [`AppError::Conflict`]
/// when the channel groups one of the documents. A database error
/// otherwise.
pub async fn record_thread_erasures(
    pool: &PgPool,
    channel_id: &Id<Channel>,
    erasures: &[ThreadErasureRow],
) -> Result<(), AppError> {
    let channel = id_to_uuid(*channel_id);
    let mut tx = pool.begin().await?;
    sqlx::query_scalar::<_, uuid::Uuid>("SELECT id FROM channels WHERE id = $1 FOR UPDATE")
        .bind(channel)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(AppError::NotFound {
            resource: crate::error::Resource::Channel,
        })?;
    // The channel keeps a bounded set: a request past it records nothing
    // (`SRV-433`). A replacement of a held erasure adds no row.
    let held: Vec<uuid::Uuid> =
        sqlx::query_scalar("SELECT thread_id FROM channel_erasures WHERE channel_id = $1")
            .bind(channel)
            .fetch_all(&mut *tx)
            .await?;
    let held: std::collections::HashSet<uuid::Uuid> = held.into_iter().collect();
    let fresh: std::collections::HashSet<uuid::Uuid> = erasures
        .iter()
        .map(|erasure| id_to_uuid(erasure.thread))
        .filter(|thread| !held.contains(thread))
        .collect();
    if held.len().saturating_add(fresh.len())
        > ambre_protocol::thread_erasure::ERASURES_MAX_PER_CHANNEL
    {
        return Err(AppError::Conflict {
            detail: "the channel keeps no more erasures".into(),
        });
    }
    for erasure in erasures {
        let grouped: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM channel_documents \
             WHERE channel_id = $1 AND document_id = $2)",
        )
        .bind(channel)
        .bind(id_to_uuid(erasure.thread))
        .fetch_one(&mut *tx)
        .await?;
        if grouped {
            return Err(AppError::Conflict {
                detail: "the channel groups the document".into(),
            });
        }
        sqlx::query(
            "INSERT INTO channel_erasures (channel_id, thread_id, signer_pubkey, signature) \
             VALUES ($1, $2, $3, $4) \
             ON CONFLICT (channel_id, thread_id) DO UPDATE \
             SET signer_pubkey = EXCLUDED.signer_pubkey, signature = EXCLUDED.signature",
        )
        .bind(channel)
        .bind(id_to_uuid(erasure.thread))
        .bind(erasure.signer.as_slice())
        .bind(erasure.signature.as_slice())
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

/// Every erasure of a thread name the relay keeps for `channel_id`
/// (`SRV-347`), in thread order.
///
/// # Errors
/// A database error, or a stored key or signature of the wrong length.
pub async fn list_thread_erasures(
    pool: &PgPool,
    channel_id: &Id<Channel>,
) -> Result<Vec<ThreadErasureRow>, AppError> {
    let rows = sqlx::query(
        "SELECT thread_id, signer_pubkey, signature FROM channel_erasures \
         WHERE channel_id = $1 ORDER BY thread_id",
    )
    .bind(id_to_uuid(*channel_id))
    .fetch_all(pool)
    .await?;
    rows.into_iter()
        .map(|r| {
            let thread: uuid::Uuid = r.try_get("thread_id")?;
            let signature: Vec<u8> = r.try_get("signature")?;
            Ok(ThreadErasureRow {
                thread: uuid_row_to_id(thread),
                signer: decode_key(r.try_get("signer_pubkey")?)?,
                signature: FixedBytes::from_slice(&signature)
                    .map_err(|e| sqlx::Error::Decode(Box::new(e)))?,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn user(pool: &PgPool, email: &str) -> Id<User> {
        crate::test_helpers::create_test_user(pool, email).await
    }

    /// A Murmure document owned by `owner`, with `owner` as its one member.
    async fn document(pool: &PgPool, owner: Id<User>) -> Id<Document> {
        crate::test_helpers::create_test_document(pool, owner, "murmure").await
    }

    async fn channel(pool: &PgPool) -> Id<Channel> {
        let id = Id::<Channel>::mint();
        sqlx::query("INSERT INTO channels (id) VALUES ($1)")
            .bind(id_to_uuid(id))
            .execute(pool)
            .await
            .expect("insert channel");
        id
    }

    async fn group(
        pool: &PgPool,
        channel: Id<Channel>,
        document: Id<Document>,
        kind: ChannelDocumentKind,
    ) {
        sqlx::query(insert_channel_document!())
            .bind(id_to_uuid(document))
            .bind(id_to_uuid(channel))
            .bind(kind.as_str())
            .execute(pool)
            .await
            .expect("group document");
    }

    async fn grant(pool: &PgPool, document: Id<Document>, member: Id<User>, owner: Id<User>) {
        add_document_member(
            pool,
            &document,
            &crate::db::NewMember {
                user_id: &member,
                role: ambre_core::Role::Editor,
                doc_key_enc: &ambre_core::Encoded::new([6u8; 32].to_vec()),
                invited_by: &owner,
            },
            &[],
        )
        .await
        .expect("add member");
    }

    /// A channel of `owner`: its `meta` and one segment.
    async fn channel_of(
        pool: &PgPool,
        owner: Id<User>,
    ) -> (Id<Channel>, Id<Document>, Id<Document>) {
        let id = channel(pool).await;
        let meta = document(pool, owner).await;
        let segment = document(pool, owner).await;
        group(pool, id, meta, ChannelDocumentKind::Meta).await;
        group(pool, id, segment, ChannelDocumentKind::Segment).await;
        (id, meta, segment)
    }

    /// `SRV-103`: a member of the channel reaches each document it groups,
    /// with the role and the key of the `meta` document.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn channel_membership_reaches_every_document_it_groups(pool: PgPool) {
        let owner = user(&pool, "owner@test.dev").await;
        let bob = user(&pool, "bob@test.dev").await;
        let (_, meta, segment) = channel_of(&pool, owner).await;
        grant(&pool, meta, bob, owner).await;

        let row = get_document_member(&pool, &segment, &bob)
            .await
            .expect("query")
            .expect("a member of the channel reaches its segment");
        assert_eq!(row.role, ambre_core::Role::Editor);
        assert_eq!(
            row.doc_key_enc,
            ambre_core::Encoded::new([6u8; 32].to_vec()),
            "the key sealed on `meta`"
        );

        let listed: Vec<Id<User>> = list_document_members(&pool, &segment)
            .await
            .expect("query")
            .into_iter()
            .map(|m| m.user_id)
            .collect();
        assert_eq!(listed.len(), 2, "the segment lists the members of `meta`");
        assert!(listed.contains(&bob));
    }

    /// `SRV-103`: membership reaches no document of another channel, and a
    /// segment is closed to a caller who is no member of its channel.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn channel_membership_reaches_no_other_document(pool: PgPool) {
        let owner = user(&pool, "owner@test.dev").await;
        let bob = user(&pool, "bob@test.dev").await;
        let (_, meta, _) = channel_of(&pool, owner).await;
        let (_, _, other_segment) = channel_of(&pool, owner).await;
        grant(&pool, meta, bob, owner).await;

        assert!(
            get_document_member(&pool, &other_segment, &bob)
                .await
                .expect("query")
                .is_none(),
            "a member of one channel reaches no segment of another"
        );
        let outsider = user(&pool, "eve@test.dev").await;
        let (_, _, segment) = channel_of(&pool, owner).await;
        assert!(
            get_document_member(&pool, &segment, &outsider)
                .await
                .expect("query")
                .is_none()
        );
    }

    /// `SRV-103`: a member row on a segment itself grants nothing. Only the
    /// `meta` document decides.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn a_member_row_on_a_segment_grants_nothing(pool: PgPool) {
        let owner = user(&pool, "owner@test.dev").await;
        let eve = user(&pool, "eve@test.dev").await;
        let (_, _, segment) = channel_of(&pool, owner).await;
        grant(&pool, segment, eve, owner).await;

        assert!(
            get_document_member(&pool, &segment, &eve)
                .await
                .expect("query")
                .is_none(),
            "a stray row on a segment must not open it"
        );
        let listed = list_document_members(&pool, &segment).await.expect("query");
        assert!(listed.iter().all(|m| m.user_id != eve));
    }

    /// A channel with no `meta` opens none of its documents, even to the
    /// owner of the document itself.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn a_channel_with_no_meta_opens_nothing(pool: PgPool) {
        let owner = user(&pool, "owner@test.dev").await;
        let id = channel(&pool).await;
        let segment = document(&pool, owner).await;
        group(&pool, id, segment, ChannelDocumentKind::Segment).await;
        assert!(
            get_document_member(&pool, &segment, &owner)
                .await
                .expect("query")
                .is_none()
        );
    }

    /// A document outside every channel keeps its own member rows.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn a_document_outside_a_channel_keeps_its_own_members(pool: PgPool) {
        let owner = user(&pool, "owner@test.dev").await;
        let doc = document(&pool, owner).await;
        let row = get_document_member(&pool, &doc, &owner)
            .await
            .expect("query")
            .expect("the owner of an ordinary document");
        assert_eq!(row.role, ambre_core::Role::Owner);
    }

    async fn states(pool: &PgPool, channel: Id<Channel>) -> Vec<(Id<Document>, String)> {
        let rows: Vec<(uuid::Uuid, String)> = sqlx::query_as(
            "SELECT document_id, state FROM channel_documents \
             WHERE channel_id = $1 AND kind = 'segment' ORDER BY state",
        )
        .bind(id_to_uuid(channel))
        .fetch_all(pool)
        .await
        .expect("query");
        rows.into_iter()
            .map(|(d, s)| (uuid_row_to_id(d), s))
            .collect()
    }

    fn segment(document: Id<Document>) -> Id<Segment> {
        Id::<Segment>::from_document(document)
    }

    /// `SRV-194`, `SRV-197`: a close marks the active segment closing and
    /// registers its successor as active, in one transaction. Another
    /// channel keeps its segments.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn a_close_registers_the_successor_and_marks_the_segment_closing(pool: PgPool) {
        let owner = user(&pool, "owner@test.dev").await;
        let (id, _, first) = channel_of(&pool, owner).await;
        let (other, _, other_first) = channel_of(&pool, owner).await;
        let next = document(&pool, owner).await;
        let active = close_segment(&pool, &id, segment(first), segment(next))
            .await
            .expect("close");
        assert_eq!(active, segment(next));
        assert_eq!(
            states(&pool, id).await,
            [(next, "active".to_owned()), (first, "closing".to_owned())]
        );
        assert_eq!(
            channel_document_kind(&pool, &next).await.expect("query"),
            Some(ChannelDocumentKind::Segment)
        );
        assert_eq!(
            states(&pool, other).await,
            [(other_first, "active".to_owned())]
        );
    }

    /// `SRV-198`: a close asked again with the successor it registered is
    /// answered that successor, and registers nothing more.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn a_close_asked_again_answers_its_own_successor(pool: PgPool) {
        let owner = user(&pool, "owner@test.dev").await;
        let (id, _, first) = channel_of(&pool, owner).await;
        let next = document(&pool, owner).await;
        for _ in 0..2 {
            let active = close_segment(&pool, &id, segment(first), segment(next))
                .await
                .expect("close");
            assert_eq!(active, segment(next));
        }
        assert_eq!(
            states(&pool, id).await,
            [(next, "active".to_owned()), (first, "closing".to_owned())]
        );
    }

    /// `SRV-195`: two closes of one segment race, and both answer the one
    /// successor that was registered.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn two_racing_closes_register_one_successor(pool: PgPool) {
        let owner = user(&pool, "owner@test.dev").await;
        let (id, _, first) = channel_of(&pool, owner).await;
        let (a, b) = (document(&pool, owner).await, document(&pool, owner).await);
        let (left, right) = tokio::join!(
            close_segment(&pool, &id, segment(first), segment(a)),
            close_segment(&pool, &id, segment(first), segment(b)),
        );
        let (left, right) = (left.expect("close"), right.expect("close"));
        assert_eq!(left, right, "both closes answer the same successor");
        let winner = left.document_id();
        assert!(winner == a || winner == b);
        assert_eq!(
            states(&pool, id).await,
            [(winner, "active".to_owned()), (first, "closing".to_owned())],
            "the losing successor is never registered"
        );
    }

    /// Lock `segment` as a first finalize lease would, at `horizon`.
    async fn lock(pool: &PgPool, segment: Id<Document>, horizon: i64) {
        sqlx::query("UPDATE channel_documents SET horizon = $2 WHERE document_id = $1")
            .bind(id_to_uuid(segment))
            .bind(horizon)
            .execute(pool)
            .await
            .expect("lock segment");
    }

    /// The amendments documents of a channel, with the segment each amends.
    async fn amended(pool: &PgPool, channel: Id<Channel>) -> Vec<(Id<Document>, Id<Document>)> {
        let rows: Vec<(uuid::Uuid, uuid::Uuid)> = sqlx::query_as(
            "SELECT document_id, amends FROM channel_documents \
             WHERE channel_id = $1 AND kind = 'amendments'",
        )
        .bind(id_to_uuid(channel))
        .fetch_all(pool)
        .await
        .expect("amendments");
        rows.into_iter()
            .map(|(d, s)| (uuid_row_to_id(d), uuid_row_to_id(s)))
            .collect()
    }

    /// `SRV-201`: a locked segment takes one amendments document, which the
    /// channel then groups. Asked again, it answers that document.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn a_locked_segment_registers_one_amendments_document(pool: PgPool) {
        let owner = user(&pool, "owner@test.dev").await;
        let (id, _, first) = channel_of(&pool, owner).await;
        let next = document(&pool, owner).await;
        close_segment(&pool, &id, segment(first), segment(next))
            .await
            .expect("close");
        lock(&pool, first, 7).await;
        let amendments = document(&pool, owner).await;
        for _ in 0..2 {
            let held = register_amendments(&pool, &id, segment(first), amendments)
                .await
                .expect("register");
            assert_eq!(held, amendments);
        }
        assert_eq!(amended(&pool, id).await, [(amendments, first)]);
        assert_eq!(
            states(&pool, id).await,
            [(next, "active".to_owned()), (first, "closing".to_owned())],
            "the amended segment keeps its state"
        );
        let horizon: Option<i64> =
            sqlx::query_scalar("SELECT horizon FROM channel_documents WHERE document_id = $1")
                .bind(id_to_uuid(first))
                .fetch_one(&pool)
                .await
                .expect("horizon");
        assert_eq!(horizon, Some(7), "and its lock");
        let kinds: Vec<_> = list_channel_documents(&pool, &id)
            .await
            .expect("listing")
            .into_iter()
            .filter(|d| d.document_id == amendments)
            .map(|d| d.kind)
            .collect();
        assert_eq!(kinds, [ChannelDocumentKind::Amendments]);
    }

    /// `SRV-201`: a segment not yet locked, or of another channel, takes no
    /// amendments document, and nothing is registered.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn an_unlocked_or_foreign_segment_registers_no_amendments(pool: PgPool) {
        let owner = user(&pool, "owner@test.dev").await;
        let (id, _, first) = channel_of(&pool, owner).await;
        let (other, _, foreign) = channel_of(&pool, owner).await;
        lock(&pool, foreign, 3).await;
        let amendments = document(&pool, owner).await;
        let open = register_amendments(&pool, &id, segment(first), amendments).await;
        assert!(matches!(open, Err(AppError::Conflict { .. })), "{open:?}");
        let elsewhere = register_amendments(&pool, &id, segment(foreign), amendments).await;
        assert!(
            matches!(elsewhere, Err(AppError::Conflict { .. })),
            "{elsewhere:?}"
        );
        let unknown =
            register_amendments(&pool, &Id::<Channel>::mint(), segment(foreign), amendments).await;
        assert!(matches!(unknown, Err(AppError::NotFound { .. })));
        assert!(amended(&pool, id).await.is_empty());
        assert!(amended(&pool, other).await.is_empty());
    }

    /// `SRV-202`: two registrations for one segment race, and both answer the
    /// one document that was registered.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn two_racing_registrations_keep_one_amendments_document(pool: PgPool) {
        let owner = user(&pool, "owner@test.dev").await;
        let (id, _, first) = channel_of(&pool, owner).await;
        lock(&pool, first, 1).await;
        let (a, b) = (document(&pool, owner).await, document(&pool, owner).await);
        let (left, right) = tokio::join!(
            register_amendments(&pool, &id, segment(first), a),
            register_amendments(&pool, &id, segment(first), b),
        );
        let (left, right) = (left.expect("register"), right.expect("register"));
        assert_eq!(left, right, "both answer the same document");
        assert!(left == a || left == b);
        assert_eq!(amended(&pool, id).await, [(left, first)]);
    }

    /// Every row of the channel that is not a thread, each column read.
    async fn rows_beside_threads(pool: &PgPool, channel: Id<Channel>) -> Vec<String> {
        sqlx::query_scalar(
            "SELECT to_jsonb(d)::text FROM channel_documents d \
             WHERE channel_id = $1 AND kind <> 'thread' ORDER BY document_id",
        )
        .bind(id_to_uuid(channel))
        .fetch_all(pool)
        .await
        .expect("query")
    }

    /// `SRV-213`, `SRV-215`: a root takes one thread document, which the
    /// channel then groups. Asked again, it answers that document. Another
    /// root of the same channel takes its own. No other row moves.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn a_root_registers_one_thread_document(pool: PgPool) {
        let owner = user(&pool, "owner@test.dev").await;
        let (id, _, _) = channel_of(&pool, owner).await;
        let before = rows_beside_threads(&pool, id).await;
        let (root, other) = (Id::<Message>::mint(), Id::<Message>::mint());
        let thread = document(&pool, owner).await;
        for _ in 0..2 {
            let held = register_thread(&pool, &id, root, thread)
                .await
                .expect("register");
            assert_eq!(held, thread);
        }
        let second = document(&pool, owner).await;
        let held = register_thread(&pool, &id, other, second)
            .await
            .expect("register");
        assert_eq!(held, second);
        let threads: Vec<_> = list_channel_documents(&pool, &id)
            .await
            .expect("listing")
            .into_iter()
            .filter(|d| d.kind == ChannelDocumentKind::Thread)
            .map(|d| d.document_id)
            .collect();
        assert_eq!(threads.len(), 2);
        assert!(threads.contains(&thread) && threads.contains(&second));
        assert_eq!(rows_beside_threads(&pool, id).await, before);
        let unknown = register_thread(&pool, &Id::<Channel>::mint(), root, thread).await;
        assert!(matches!(unknown, Err(AppError::NotFound { .. })));
    }

    /// `SRV-214`: two registrations for one root race, and both answer the
    /// one document that was registered.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn two_racing_registrations_keep_one_thread_document(pool: PgPool) {
        let owner = user(&pool, "owner@test.dev").await;
        let (id, _, _) = channel_of(&pool, owner).await;
        let root = Id::<Message>::mint();
        let (a, b) = (document(&pool, owner).await, document(&pool, owner).await);
        let (left, right) = tokio::join!(
            register_thread(&pool, &id, root, a),
            register_thread(&pool, &id, root, b),
        );
        let (left, right) = (left.expect("register"), right.expect("register"));
        assert_eq!(left, right, "both answer the same document");
        assert!(left == a || left == b);
        let threads = list_channel_documents(&pool, &id)
            .await
            .expect("listing")
            .into_iter()
            .filter(|d| d.kind == ChannelDocumentKind::Thread)
            .count();
        assert_eq!(threads, 1);
    }

    /// An erasure of `thread`. The relay checks the signature at the route,
    /// so the store keeps any bytes.
    fn erasure_of(thread: Id<Document>) -> ThreadErasureRow {
        ThreadErasureRow {
            thread,
            signer: FixedBytes::from_array([1; 32]),
            signature: FixedBytes::from_array([2; 64]),
        }
    }

    /// Whether `channel` links `thread`, and whether it keeps an erasure of it.
    async fn linked_and_erased(
        pool: &PgPool,
        channel: &Id<Channel>,
        thread: Id<Document>,
    ) -> (bool, bool) {
        let linked = list_channel_documents(pool, channel)
            .await
            .expect("listing")
            .iter()
            .any(|d| d.document_id == thread);
        let erased = list_thread_erasures(pool, channel)
            .await
            .expect("erasures")
            .iter()
            .any(|e| e.thread == thread);
        (linked, erased)
    }

    /// Waits until `waiting` statements of this test's database wait on a
    /// lock, so the order of the queue is the order of the spawns.
    async fn until_waiting(pool: &PgPool, waiting: i64) {
        for _ in 0..500 {
            let count: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM pg_stat_activity \
                 WHERE datname = current_database() AND wait_event_type = 'Lock'",
            )
            .fetch_one(pool)
            .await
            .expect("activity");
            if count >= waiting {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("{waiting} statements never waited on the channel row lock");
    }

    /// The two steps that race on one thread id.
    #[derive(Clone, Copy, Debug)]
    enum Step {
        Erase,
        Register,
    }

    /// Runs `step` on `thread` of `channel` in a task of its own, so it
    /// waits on the channel row lock while the test holds it.
    fn spawn_step(
        pool: &PgPool,
        channel: Id<Channel>,
        thread: Id<Document>,
        step: Step,
    ) -> tokio::task::JoinHandle<Result<(), AppError>> {
        let pool = pool.clone();
        tokio::spawn(async move {
            match step {
                Step::Erase => record_thread_erasures(&pool, &channel, &[erasure_of(thread)]).await,
                Step::Register => register_thread(&pool, &channel, Id::<Message>::mint(), thread)
                    .await
                    .map(|_| ()),
            }
        })
    }

    /// `SRV-353`: an erasure and a registration of one thread id race in
    /// both orders. The test holds the channel row lock, queues the two
    /// steps behind it in a set order, then lets them run. The first step
    /// wins, the second is refused, and the channel never links an erased
    /// thread nor erases a linked one.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn an_erasure_and_a_thread_registration_take_turns(pool: PgPool) {
        let owner = user(&pool, "owner@test.dev").await;
        let (id, _, _) = channel_of(&pool, owner).await;
        for (first, second) in [(Step::Erase, Step::Register), (Step::Register, Step::Erase)] {
            let thread = document(&pool, owner).await;
            let mut holder = pool.begin().await.expect("begin");
            sqlx::query("SELECT id FROM channels WHERE id = $1 FOR UPDATE")
                .bind(id_to_uuid(id))
                .execute(&mut *holder)
                .await
                .expect("lock");
            let won = spawn_step(&pool, id, thread, first);
            until_waiting(&pool, 1).await;
            let lost = spawn_step(&pool, id, thread, second);
            until_waiting(&pool, 2).await;
            holder.commit().await.expect("release");

            let won = won.await.expect("join");
            assert!(won.is_ok(), "{first:?} goes first: {won:?}");
            let lost = lost.await.expect("join");
            assert!(
                matches!(lost, Err(AppError::Conflict { .. })),
                "{second:?} after {first:?}: {lost:?}"
            );
            let expected = match first {
                Step::Erase => (false, true),
                Step::Register => (true, false),
            };
            assert_eq!(
                linked_and_erased(&pool, &id, thread).await,
                expected,
                "(linked, erased) after {first:?} won"
            );
        }
    }

    /// `SRV-423`, `SRV-426`: a later erasure of a thread replaces the stored
    /// one, so the listing names the latest signer and one row alone. The
    /// erasure of another thread stays as it was.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn a_later_erasure_replaces_the_stored_one(pool: PgPool) {
        let owner = user(&pool, "owner@test.dev").await;
        let (id, _, _) = channel_of(&pool, owner).await;
        let (thread, other) = (Id::<Document>::mint(), Id::<Document>::mint());
        record_thread_erasures(&pool, &id, &[erasure_of(thread), erasure_of(other)])
            .await
            .expect("first erasures");
        let later = ThreadErasureRow {
            thread,
            signer: FixedBytes::from_array([3; 32]),
            signature: FixedBytes::from_array([4; 64]),
        };
        record_thread_erasures(&pool, &id, std::slice::from_ref(&later))
            .await
            .expect("later erasure");
        let listed: std::collections::HashMap<_, _> = list_thread_erasures(&pool, &id)
            .await
            .expect("list")
            .into_iter()
            .map(|row| (row.thread, row))
            .collect();
        assert_eq!(listed.len(), 2, "one row per thread");
        assert_eq!(listed.get(&thread), Some(&later), "the latest");
        assert_eq!(listed.get(&other), Some(&erasure_of(other)), "untouched");
    }

    /// `SRV-424`: one call records every erasure it carries, and one
    /// document the channel groups among them records none.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn a_batch_of_erasures_lands_whole_or_not_at_all(pool: PgPool) {
        let owner = user(&pool, "owner@test.dev").await;
        let (id, _, _) = channel_of(&pool, owner).await;
        let grouped = document(&pool, owner).await;
        register_thread(&pool, &id, Id::<Message>::mint(), grouped)
            .await
            .expect("thread");
        let (first, second) = (Id::<Document>::mint(), Id::<Document>::mint());
        let refused =
            record_thread_erasures(&pool, &id, &[erasure_of(first), erasure_of(grouped)]).await;
        assert!(
            matches!(refused, Err(AppError::Conflict { .. })),
            "{refused:?}"
        );
        assert!(
            list_thread_erasures(&pool, &id)
                .await
                .expect("list")
                .is_empty(),
            "a refused batch records none"
        );
        record_thread_erasures(&pool, &id, &[erasure_of(first), erasure_of(second)])
            .await
            .expect("batch");
        let listed: std::collections::HashSet<_> = list_thread_erasures(&pool, &id)
            .await
            .expect("list")
            .into_iter()
            .map(|row| row.thread)
            .collect();
        assert_eq!(listed, std::collections::HashSet::from([first, second]));
    }

    /// `SRV-433`: a channel keeps a bounded set of erasures. A batch past it
    /// records nothing, and a replacement of a held erasure still lands.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn a_channel_keeps_a_bounded_set_of_erasures(pool: PgPool) {
        use ambre_protocol::thread_erasure::{ERASURES_MAX_PER_CHANNEL, ERASURES_MAX_PER_REQUEST};
        let owner = user(&pool, "owner@test.dev").await;
        let (id, _, _) = channel_of(&pool, owner).await;
        let held: Vec<Id<Document>> = (0..ERASURES_MAX_PER_CHANNEL)
            .map(|_| Id::<Document>::mint())
            .collect();
        for batch in held.chunks(ERASURES_MAX_PER_REQUEST) {
            let rows: Vec<_> = batch.iter().copied().map(erasure_of).collect();
            record_thread_erasures(&pool, &id, &rows)
                .await
                .expect("batch");
        }
        let past = record_thread_erasures(&pool, &id, &[erasure_of(Id::<Document>::mint())]).await;
        assert!(matches!(past, Err(AppError::Conflict { .. })), "{past:?}");
        record_thread_erasures(&pool, &id, &[erasure_of(held[0])])
            .await
            .expect("a replacement adds no row");
        assert_eq!(
            list_thread_erasures(&pool, &id).await.expect("list").len(),
            ERASURES_MAX_PER_CHANNEL
        );
    }

    /// `SRV-196`: a close while another segment of the channel is closing is
    /// refused. So is a close of a segment that is not the active one.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn a_close_while_a_segment_is_closing_is_refused(pool: PgPool) {
        let owner = user(&pool, "owner@test.dev").await;
        let (id, _, first) = channel_of(&pool, owner).await;
        let (second, third) = (document(&pool, owner).await, document(&pool, owner).await);
        close_segment(&pool, &id, segment(first), segment(second))
            .await
            .expect("close");
        let refused = close_segment(&pool, &id, segment(second), segment(third)).await;
        assert!(
            matches!(refused, Err(AppError::Conflict { .. })),
            "{refused:?}"
        );
        let stale = close_segment(&pool, &id, segment(third), segment(first)).await;
        assert!(matches!(stale, Err(AppError::Conflict { .. })), "{stale:?}");
        assert_eq!(states(&pool, id).await.len(), 2, "nothing was registered");
        let unknown = close_segment(
            &pool,
            &Id::<Channel>::mint(),
            segment(first),
            segment(third),
        )
        .await;
        assert!(matches!(unknown, Err(AppError::NotFound { .. })));
    }

    /// `SRV-498`: the segment closed last is final, and a member who still
    /// writes in it asks for its close. They learn its successor, and nothing
    /// is registered. An older segment learns nothing.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn a_close_of_the_last_final_segment_answers_its_successor(pool: PgPool) {
        let owner = user(&pool, "owner@test.dev").await;
        let (id, _, first) = channel_of(&pool, owner).await;
        let (second, third, late) = (
            document(&pool, owner).await,
            document(&pool, owner).await,
            document(&pool, owner).await,
        );
        let finalize = async |of: Id<Document>| {
            sqlx::query("UPDATE channel_documents SET state = 'final' WHERE document_id = $1")
                .bind(id_to_uuid(of))
                .execute(&pool)
                .await
                .expect("final");
        };
        for (closing, next) in [(first, second), (second, third)] {
            close_segment(&pool, &id, segment(closing), segment(next))
                .await
                .expect("close");
            finalize(closing).await;
            let asked = close_segment(&pool, &id, segment(closing), segment(late)).await;
            assert_eq!(asked.expect("answered"), segment(next));
        }
        let stale = close_segment(&pool, &id, segment(first), segment(late)).await;
        assert!(matches!(stale, Err(AppError::Conflict { .. })), "{stale:?}");
        assert_eq!(states(&pool, id).await.len(), 3, "nothing was registered");
    }

    /// The database holds one active and one closing segment per channel,
    /// whatever writes it.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn a_channel_holds_one_active_segment(pool: PgPool) {
        let owner = user(&pool, "owner@test.dev").await;
        let (id, _, _) = channel_of(&pool, owner).await;
        let second = document(&pool, owner).await;
        let refused = sqlx::query(insert_channel_document!())
            .bind(id_to_uuid(second))
            .bind(id_to_uuid(id))
            .bind(ChannelDocumentKind::Segment.as_str())
            .execute(&pool)
            .await;
        assert!(refused.is_err(), "a second active segment is refused");
    }

    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn the_listing_puts_meta_first(pool: PgPool) {
        let owner = user(&pool, "owner@test.dev").await;
        let (id, meta, segment) = channel_of(&pool, owner).await;
        let listed = list_channel_documents(&pool, &id).await.expect("query");
        let got: Vec<_> = listed.iter().map(|r| (r.document_id, r.kind)).collect();
        assert_eq!(
            got,
            [
                (meta, ChannelDocumentKind::Meta),
                (segment, ChannelDocumentKind::Segment)
            ]
        );
        assert!(
            list_channel_documents(&pool, &Id::<Channel>::mint())
                .await
                .expect("query")
                .is_empty()
        );
    }

    /// `ZK-015`: the channel tables hold the channel's space and public flag,
    /// each document's channel and kind, and the state of each segment. A
    /// segment adds its close time, its finalize lease, and the horizon, time
    /// and snapshot of its finalization, and whether a rotation retired its
    /// key. An amendments document names the
    /// segment it amends, and the snapshot, reach and time of its fold. The
    /// cursor table holds a member, a
    /// document and a number, and the space table a document alone.
    /// Nothing else: no name, no member and no key. A
    /// column added here widens what the relay learns, so it fails this test
    /// before it ships.
    #[sqlx::test]
    #[cfg_attr(not(feature = "db"), ignore = "needs postgres; run with --features db")]
    async fn the_channel_tables_hold_only_what_the_relay_may_learn(pool: PgPool) {
        let columns: Vec<(String, String)> = sqlx::query_as(
            "SELECT table_name::text, column_name::text FROM information_schema.columns \
             WHERE table_schema = current_schema() \
             AND (table_name LIKE 'channel%' OR table_name IN ('read_cursors', 'spaces')) \
             ORDER BY table_name, column_name",
        )
        .fetch_all(&pool)
        .await
        .expect("query");
        let got: Vec<(&str, &str)> = columns
            .iter()
            .map(|(t, c)| (t.as_str(), c.as_str()))
            .collect();
        assert_eq!(
            got,
            [
                ("channel_documents", "amends"),
                ("channel_documents", "channel_id"),
                ("channel_documents", "closed_at"),
                ("channel_documents", "document_id"),
                ("channel_documents", "final_snapshot"),
                ("channel_documents", "finalized_at"),
                ("channel_documents", "folded_at"),
                ("channel_documents", "folded_by"),
                ("channel_documents", "folded_seq"),
                ("channel_documents", "horizon"),
                ("channel_documents", "key_retired"),
                ("channel_documents", "kind"),
                ("channel_documents", "lease_id"),
                ("channel_documents", "lease_until"),
                ("channel_documents", "state"),
                ("channel_documents", "thread_root"),
                ("channel_erasures", "channel_id"),
                ("channel_erasures", "signature"),
                ("channel_erasures", "signer_pubkey"),
                ("channel_erasures", "thread_id"),
                ("channels", "id"),
                ("channels", "is_public"),
                ("channels", "space_id"),
                ("read_cursors", "document_id"),
                ("read_cursors", "seq"),
                ("read_cursors", "user_id"),
                ("spaces", "id"),
            ]
        );
    }
}
