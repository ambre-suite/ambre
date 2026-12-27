use axum::extract::State;
use axum::response::IntoResponse;
use std::sync::Arc;

use ambre_core::Role;
use ambre_core::id::{Document, Id, User};

#[cfg(test)]
pub use super::key_links::RotateKeyRequest;
pub use super::key_links::{RotateKeyEntry, list_key_links, rotate_document_key};
use crate::auth;
use crate::db;
use crate::error::{AppError, Resource};
use crate::extract::{Json, PathId};
use crate::state::AppState;
use ambre_core::Flag as _;
use ambre_core::{Instant, UnixSec};

pub(crate) use super::membership_entry::{
    ChannelRemovalRequest, Expected, checked_entry, checked_removal, checked_seal,
    with_channel_removals,
};

/// Request to add a user to a document. `doc_key_enc` is the DocumentKey
/// encrypted with the invitee's X25519 exchange key.
#[derive(serde::Deserialize)]
pub struct InviteRequest {
    /// The invitee by email, as a document's share dialog names them.
    #[serde(default)]
    pub invitee_email: Option<ambre_core::Email>,
    /// The invitee by identity, as a member of a space is known to the
    /// others. A request names one of the two (`SRV-224`).
    #[serde(default, with = "ambre_core::serde_id::text::option")]
    pub invitee_id: Option<Id<User>>,
    /// A role word, parsed by the handler: an unknown word answers 409, as it
    /// always has, rather than the extractor's 422.
    #[serde(with = "ambre_core::serde_enums::role")]
    pub role: ambre_core::Role,
    pub doc_key_enc: ambre_core::Encoded<ambre_core::WrappedDocKey>,
    /// The key `doc_key_enc` wraps, in hex. A rotation that replaced it
    /// refuses the invitation (`SRV-168`).
    #[serde(with = "ambre_core::serde_id::text")]
    pub key_id: ambre_core::FixedBytes<ambre_core::KeyId>,
    /// The signed entry the invite appends to the log (`SYNC-105`).
    #[serde(default)]
    pub entry: Option<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
}
#[derive(serde::Serialize)]
pub struct InviteResponse {
    #[serde(with = "ambre_core::serde_id::text")]
    pub user_id: Id<User>,
    pub display_name: ambre_core::Validated<ambre_core::DisplayName>,
    /// Whether the invitee's email was provider-verified (OIDC) rather than
    /// self-asserted at the retired account setup (#3). The document key is wrapped to the
    /// invitee's exchange key here. An unverified recipient is a squat candidate,
    /// so the client should surface the TOFU out-of-band key check before trusting
    /// the wrap. Additive field; older clients ignore it.
    pub email_verified: crate::db::EmailProof,
}

pub async fn invite_to_document(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: PathId<Id<Document>>,
    body: Json<InviteRequest>,
) -> Result<impl IntoResponse, AppError> {
    let doc_id = ids.into_inner();
    let req = body.into_inner();
    let s = auth;
    let m = db::get_document_member(&state.db, &doc_id, &s.user_id)
        .await?
        .ok_or(AppError::Forbidden)?;
    // The caller must be able to invite (owner/editor) and may only grant a role
    // at or below their own rank (N2). Without this clamp an `editor` could mint an
    // `owner`, who could then revoke/rotate -- a privilege escalation. Only an owner
    // may grant `owner`.
    let caller_rank = m.role.document_rank().ok_or(AppError::Forbidden)?;
    if !m.role.can_write_document() {
        return Err(AppError::Forbidden);
    }
    // The settings document has its user as its only member (`SETTINGS-001`).
    if db::get_document(&state.db, &doc_id)
        .await?
        .is_some_and(|doc| doc.doc_type == ambre_core::DocType::Settings)
    {
        return Err(AppError::Conflict {
            detail: "the settings document takes no member".into(),
        });
    }
    // The rows of a channel's `meta` grant every document of it, so an
    // invite into a channel goes there and nowhere else (`SRV-190`).
    let mut channel_space = None;
    let mut place = db::InvitePlace::Document;
    if let Some(channel_id) = db::channel_of_document(&state.db, &doc_id).await? {
        let channel = db::get_channel(&state.db, &channel_id).await?;
        let meta = channel.as_ref().and_then(|channel| channel.meta_id);
        if meta.map(|meta| meta.document_id()) != Some(doc_id) {
            return Err(AppError::Conflict {
                detail: "a channel takes its invites on its meta document".into(),
            });
        }
        channel_space = channel.and_then(|channel| channel.space_id);
        place = if channel_space.is_some() {
            db::InvitePlace::Channel
        } else {
            db::InvitePlace::DirectMessage
        };
    }
    let invalid_role = || AppError::Conflict {
        detail: "invalid role".into(),
    };
    let role = req.role;
    let granted_rank = role.document_rank().ok_or_else(invalid_role)?;
    if granted_rank > caller_rank {
        return Err(AppError::Forbidden);
    }

    // An account without keys cannot hold a wrap. The key lookup and the search
    // never offer it, and the invite refuses it the same way (`SRV-163`).
    let found = match (&req.invitee_email, req.invitee_id) {
        (Some(email), None) => db::get_user_by_email(&state.db, email).await?,
        (None, Some(user_id)) => db::get_user(&state.db, &user_id).await?,
        _ => {
            return Err(AppError::Conflict {
                detail: "an invite names its invitee by email or by id, once".into(),
            });
        }
    };
    let invitee = found
        .filter(|u| u.exchange_pubkey.is_some())
        .ok_or(AppError::NotFound {
            resource: Resource::User,
        })?;
    let invitee_id = invitee.id;
    // A channel of a space admits the members of that space alone; a direct
    // message lies in no space (`SRV-225`).
    if let Some(space) = channel_space
        && db::member_role(&state.db, &space.document_id(), &invitee_id)
            .await?
            .is_none()
    {
        return Err(AppError::Conflict {
            detail: "the invitee is not a member of the space of the channel".into(),
        });
    }
    // `add_document_member` upserts (ON CONFLICT DO UPDATE), so invite is also
    // the role-change path for an EXISTING member. Clamp the target too: a caller
    // may only touch a member currently at or below their own rank. Without this
    // an `editor` could re-invite an existing `owner` as `editor`. An editor
    // holds the document key, so it could supply a valid wrap. That demotes an
    // owner and overwrites their key entry, despite never being an owner.
    //
    // Only an owner overwrites an existing row: the upsert replaces the wrapped key
    // and its wrapper too. An editor who re-invited a peer of its rank would demote
    // it, and swap its key for one the editor chose (`SRV-266`, audit `N8`).
    if let Some(existing) = db::get_document_member(&state.db, &doc_id, &invitee_id).await? {
        let target_rank = existing.role.document_rank().ok_or(AppError::Forbidden)?;
        if target_rank > caller_rank || m.role != Role::Owner {
            return Err(AppError::Forbidden);
        }
    }
    let doc_key_enc = req.doc_key_enc;
    let key_id = req.key_id;
    let expected = Expected {
        act: ambre_protocol::MembershipAct::Invite,
        member: invitee_id,
        role: Some(role),
        // The entry names the key the copy wraps (`SYNC-123`).
        key: Some(Some(key_id)),
    };
    let entry = checked_entry(&state, &s, doc_id, req.entry.as_ref(), expected).await?;
    let consent = db::invite_document_member(
        &state.db,
        &doc_id,
        &db::NewMember {
            user_id: &invitee_id,
            role,
            doc_key_enc: &doc_key_enc,
            invited_by: &s.user_id,
        },
        &key_id,
        entry.as_ref(),
        place,
    )
    .await?;
    // Log the resolved invitee_id (UUID), never the email passed in the request.
    tracing::debug!(document_id = %doc_id, invitee = %invitee_id, role = %role, by = %s.user_id, "member invited");

    // Live push: tell the invitee's connections a document was shared so their
    // list refreshes without a manual reload. Best-effort -- the membership row
    // is the source of truth; a missed push self-heals on the next list fetch.
    // A member asked to join a direct message hears no share of its `meta`:
    // their listing of requests holds it (`SRV-436`).
    if consent == db::Consent::Accepted
        && let Some(doc_type) = db::get_document(&state.db, &doc_id)
            .await?
            .map(|d| d.doc_type)
    {
        let msg = crate::payload::StoredPayload::server_msg(
            &ambre_protocol::ws::WsServerMsg::DocumentShared {
                document_id: doc_id,
                doc_type,
            },
        );
        let _ = crate::redis_ops::user_broadcast(&state.redis, &invitee_id, &msg).await;
    }
    // The members who hold the document open read the rows again (`SRV-177`).
    members_changed(&state, &doc_id).await;
    Ok(axum::Json(InviteResponse {
        user_id: invitee_id,
        display_name: invitee.display_name,
        email_verified: invitee.email_verified,
    }))
}

/// The body a removal may carry: the signed entry that records it. The
/// continuations carry the document caps the entry has no room for.
#[derive(serde::Deserialize)]
pub struct RemovalRequest {
    #[serde(default)]
    pub entry: Option<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
    /// The cap continuations, in log order, appended after `entry` in the
    /// same transaction (`SRV-339`). Empty for an older client.
    #[serde(default)]
    pub continued: Vec<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
    /// The entries of the channels of a space, for a removal from it
    /// (`SRV-491`).
    #[serde(default)]
    pub channels: Vec<ChannelRemovalRequest>,
}

/// Refuse a member, role or removal route on a document of a channel other
/// than its `meta` (`SRV-417`). The rows of the `meta` decide access to every
/// document of the channel. Such a route would write on a document no row
/// grants, and mark it owing a rotation no client posts (audit `W637`).
pub(super) async fn refuse_off_meta(
    state: &AppState,
    doc_id: Id<Document>,
) -> Result<(), AppError> {
    let Some(channel_id) = db::channel_of_document(&state.db, &doc_id).await? else {
        return Ok(());
    };
    let meta = db::get_channel(&state.db, &channel_id)
        .await?
        .and_then(|channel| channel.meta_id);
    if meta.map(|meta| meta.document_id()) == Some(doc_id) {
        Ok(())
    } else {
        Err(AppError::Conflict {
            detail: "a channel takes its members on its meta document".into(),
        })
    }
}

pub async fn revoke_from_document(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: PathId<(Id<Document>, Id<User>)>,
    body: Option<Json<RemovalRequest>>,
) -> Result<impl IntoResponse, AppError> {
    let (doc_id, target) = ids.into_inner();
    let s = auth;
    let role = match db::get_document_member(&state.db, &doc_id, &s.user_id).await {
        // The trash refuses every other act of a member, but holds nobody
        // (`SRV-483`).
        Err(AppError::InTrash) if target == s.user_id => {
            db::standing_role(&state.db, &doc_id, &s.user_id).await?
        }
        row => row?.map(|m| m.role),
    }
    .ok_or(AppError::Forbidden)?;
    refuse_off_meta(&state, doc_id).await?;
    // A member may always remove themselves (`SRV-145`). Removing anyone else
    // is the owner's alone (`SRV-015`).
    if target != s.user_id && role != Role::Owner {
        return Err(AppError::Forbidden);
    }
    let expected = Expected {
        act: ambre_protocol::MembershipAct::Revoke,
        member: target,
        role: None,
        key: Some(None),
    };
    let text = body.as_ref().and_then(|body| body.get().entry.as_ref());
    let continued = body
        .as_ref()
        .map_or(&[][..], |body| body.get().continued.as_slice());
    let entries = checked_removal(&state, &s, doc_id, text, continued, expected).await?;
    let channels = body
        .as_ref()
        .map_or(&[][..], |body| body.get().channels.as_slice());
    let entries = with_channel_removals(&state, &s, target, entries, channels).await?;
    // The removal posts no rotation, so the document owes one (`SRV-122`). The
    // mirror is raised first: no delta slips in between the commit and it.
    // A leave of a space raises it on each private channel it leaves too.
    let mut owing = vec![doc_id];
    owing.extend(db::private_channels_of_member(&state.db, &doc_id, &target).await?);
    let sweep_due = crate::deletion::sweep_due(&state);
    let removed = match raise_debt_mirrors(&state, &owing).await {
        Ok(()) => {
            db::remove_document_member(&state.db, &doc_id, &target, &entries, sweep_due).await
        }
        Err(e) => Err(e),
    };
    let removed = match removed {
        Ok(removed) => removed,
        Err(e) => {
            restore_debt_mirrors(&state, &owing).await;
            return Err(e);
        }
    };
    tracing::debug!(document_id = %doc_id, target_user = %target, by = %s.user_id, removed = ?removed, "member removed");
    // The members who stay read the rows again (`SRV-177`), unless no one stays.
    if !matches!(removed, db::Removed::ChannelDeleted(_)) {
        members_changed(&state, &doc_id).await;
    }
    match removed {
        db::Removed::Owed => {}
        db::Removed::SpaceLeft(leave) => {
            // A channel the mirror was raised on and the leave did not leave
            // owing, as one deleted with it, goes back to the register.
            let unowed: Vec<_> = owing
                .iter()
                .skip(1)
                .filter(|meta| !leave.owed.contains(meta))
                .copied()
                .collect();
            restore_debt_mirrors(&state, &unowed).await;
            announce_space_leave(&state, &leave, &target, sweep_due).await;
        }
        // A public channel owes nothing (`SRV-122`): the mirror goes back to
        // what the register says.
        db::Removed::Kept => {
            restore_debt_mirror(&state, &doc_id).await;
            notify_removed(&state, &doc_id, &target).await;
            return Ok(super::Done::json(ambre_core::WriteStatus::Revoked));
        }
        // No member is left (`SRV-142`), but the other clients of the one who
        // left still hold the channel (`SRV-187`).
        db::Removed::ChannelDeleted(documents) => {
            tracing::debug!(document_id = %doc_id, "last member left, channel deleted");
            crate::deletion::empty_marked(&state, &documents, sweep_due).await;
            notify_removed(&state, &doc_id, &target).await;
            return Ok(super::Done::json(ambre_core::WriteStatus::Revoked));
        }
    }

    notify_removed(&state, &doc_id, &target).await;
    // Every member who stays learns of the debt as it learns of a new key. It
    // re-reads the member list, which now says a rotation is owed.
    notify_rotation(&state, &doc_id).await;
    Ok(super::Done::json(ambre_core::WriteStatus::Revoked))
}

/// Request to remove a member and rotate the key in one step
/// (`ambre-spec-key-rotation.md`, `SYNC-126`).
#[derive(serde::Deserialize)]
pub struct RevokeRequest {
    #[serde(with = "ambre_core::serde_id::text")]
    pub user_id: Id<User>,
    pub keys: Vec<RotateKeyEntry>,
    /// Every member the revoke read and keeps, wrapped for or not (`SRV-167`).
    #[serde(with = "ambre_core::serde_id::text::vec")]
    pub members: Vec<Id<User>>,
    /// The link back to the key the revoke replaces (`SYNC-118`).
    pub link: ambre_core::Encoded<ambre_core::EncodedKeyLink>,
    /// The signed entry that records the removal (`SYNC-132`).
    #[serde(default)]
    pub entry: Option<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
    /// The cap continuations of `entry`, as [`RemovalRequest`] carries them.
    #[serde(default)]
    pub continued: Vec<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
    /// The entries of the channels of a space, for a removal from it
    /// (`SRV-491`).
    #[serde(default)]
    pub channels: Vec<ChannelRemovalRequest>,
}

/// Removes a member and installs the new key for everyone who stays, in one
/// transaction. Either both land, or nothing changes (`SYNC-041`, `SYNC-126`).
pub async fn revoke_and_rotate(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: PathId<Id<Document>>,
    body: Json<RevokeRequest>,
) -> Result<impl IntoResponse, AppError> {
    let doc_id = ids.into_inner();
    let req = body.into_inner();
    let s = auth;
    let target = req.user_id;
    let m = db::get_document_member(&state.db, &doc_id, &s.user_id)
        .await?
        .ok_or(AppError::Forbidden)?;
    if m.role != Role::Owner {
        return Err(AppError::Forbidden);
    }
    refuse_off_meta(&state, doc_id).await?;
    let keys = decode_keys(&req.keys);
    let members = req.members;
    let link = decode_link(&req.link, doc_id)?;
    let expected = Expected {
        act: ambre_protocol::MembershipAct::Revoke,
        member: target,
        role: None,
        // The entry names the key the rotation installs.
        key: Some(Some(link.key)),
    };
    let entries = checked_removal(
        &state,
        &s,
        doc_id,
        req.entry.as_ref(),
        &req.continued,
        expected,
    )
    .await?;
    let entries = with_channel_removals(&state, &s, target, entries, &req.channels).await?;
    // A removal from a space leaves each of its private channels owing a
    // rotation (`SRV-136`), so their mirrors are raised first.
    let owing = db::private_channels_of_member(&state.db, &doc_id, &target).await?;
    let sweep_due = crate::deletion::sweep_due(&state);
    let revoked = match raise_debt_mirrors(&state, &owing).await {
        Ok(()) => {
            db::revoke_and_rotate(
                &state.db,
                &doc_id,
                &target,
                &db::Rotation {
                    rotated_by: &s.user_id,
                    keys: &keys,
                    members: &members,
                    link: &link,
                },
                &entries,
                sweep_due,
            )
            .await
        }
        Err(e) => Err(e),
    };
    let left = match revoked {
        Ok(left) => left,
        Err(e) => {
            restore_debt_mirrors(&state, &owing).await;
            return Err(e);
        }
    };
    tracing::debug!(document_id = %doc_id, target_user = %target, by = %s.user_id, members = keys.len(), "member revoked, key rotated");
    // The rotation landed with the removal, so no debt stands (`SRV-124`).
    restore_debt_mirror(&state, &doc_id).await;
    super::channels::lock_retired_segments(&state, &doc_id).await;
    if let Some(leave) = left {
        let unowed: Vec<_> = owing
            .iter()
            .filter(|meta| !leave.owed.contains(meta))
            .copied()
            .collect();
        restore_debt_mirrors(&state, &unowed).await;
        announce_space_leave(&state, &leave, &target, sweep_due).await;
    }

    notify_removed(&state, &doc_id, &target).await;
    notify_rotation(&state, &doc_id).await;
    Ok(super::Done::json(ambre_core::WriteStatus::Revoked))
}

/// Whether `user` is an admin, an owner or an editor, of the space of the
/// public channel whose `meta` is `document_id` (`SRV-146`). The link that
/// admin signs is checked by its role in the space (the Murmure spaces
/// spec).
pub(crate) async fn space_admin_of_public_meta(
    state: &AppState,
    document_id: &Id<Document>,
    user: &Id<User>,
) -> Result<bool, AppError> {
    let Some(channel_id) = db::channel_of_document(&state.db, document_id).await? else {
        return Ok(false);
    };
    let Some(channel) = db::get_channel(&state.db, &channel_id).await? else {
        return Ok(false);
    };
    let is_meta = channel.meta_id.map(|m| m.document_id()) == Some(*document_id);
    let (true, true, Some(space)) = (
        channel.visibility == ambre_core::Visibility::Public,
        is_meta,
        channel.space_id,
    ) else {
        return Ok(false);
    };
    let role = db::member_role(&state.db, &space.document_id(), user).await?;
    Ok(matches!(role, Some(Role::Owner | Role::Editor)))
}

/// Raises the debt mirror of each of `documents`, in order. The first that
/// fails stops the rest.
///
/// The debt of a channel's `meta` is the debt of every document of the
/// channel: each is sealed under the key of `meta` (`SRV-302`).
async fn raise_debt_mirrors(state: &AppState, documents: &[Id<Document>]) -> Result<(), AppError> {
    for doc_id in documents {
        for document in db::documents_sharing_members(&state.db, doc_id).await? {
            crate::redis_ops::mirror_rotation_owed(
                &state.redis,
                &document,
                crate::redis_ops::RotationDebt::Owed,
            )
            .await?;
        }
    }
    Ok(())
}

/// [`restore_debt_mirror`] for each of `documents`.
async fn restore_debt_mirrors(state: &AppState, documents: &[Id<Document>]) {
    for doc_id in documents {
        restore_debt_mirror(state, doc_id).await;
    }
}

/// Tells every connection subscribed to a document whose members are those
/// of `document_id` that they changed (`SRV-177`). A change on a channel's
/// `meta` reaches each document of the channel, whose access `meta` decides
/// (`SRV-103`). A client holding a segment open then resolves a newcomer's
/// deltas. A failed lookup tells `document_id` alone.
pub(crate) async fn members_changed(state: &AppState, document_id: &Id<Document>) {
    let documents = db::documents_sharing_members(&state.db, document_id)
        .await
        .unwrap_or_else(|e| {
            tracing::warn!("the documents sharing members: {e}");
            vec![*document_id]
        });
    for document in &documents {
        crate::redis_ops::members_changed(&state.redis, document).await;
    }
}

/// Tells each channel a leave of its space touched (`SRV-136`). The members
/// who stay re-read the rows, and those of a private channel learn its debt.
/// The member who left drops each channel, a deleted one included
/// (`SRV-187`), whose documents are emptied (`SRV-165`).
async fn announce_space_leave(
    state: &AppState,
    leave: &db::SpaceLeave,
    target: &Id<User>,
    sweep_due: Instant<UnixSec>,
) {
    for meta in &leave.left {
        members_changed(state, meta).await;
        notify_removed(state, meta, target).await;
    }
    for meta in &leave.owed {
        notify_rotation(state, meta).await;
    }
    for (meta, documents) in &leave.deleted {
        crate::deletion::empty_marked(state, documents, sweep_due).await;
        notify_removed(state, meta, target).await;
    }
}

/// Notifies the removed user directly on their personal topic so their client
/// closes the document. Targeted (not a doc broadcast): only the removed user
/// learns they were removed, and no remaining member can mistake this for their
/// own removal. Best-effort -- the membership row is the source of truth.
pub(crate) async fn notify_removed(state: &AppState, doc_id: &Id<Document>, target: &Id<User>) {
    let msg = crate::payload::StoredPayload::server_msg(
        &ambre_protocol::ws::WsServerMsg::DocumentRevoked {
            document_id: *doc_id,
        },
    );
    let _ = crate::redis_ops::user_broadcast(&state.redis, target, &msg).await;
}

/// Tells every member still on the document to re-read its member list: a new
/// wrapped copy, or a rotation owed. No user id: it is not a removal signal.
pub(super) async fn notify_rotation(state: &AppState, doc_id: &Id<Document>) {
    let msg = crate::payload::StoredPayload::server_msg(
        &ambre_protocol::ws::WsServerMsg::KeyRotationRequired {
            document_id: *doc_id,
        },
    );
    let _ = crate::redis_ops::doc_broadcast(&state.redis, doc_id, &msg).await;
}

/// Rewrites the debt mirror from the register, which is the authority. A
/// failure is logged: a subscribe rewrites the mirror again.
///
/// The mirror of every document of a channel follows its `meta`, so a
/// rotation of `meta` clears them all (`SRV-302`).
pub(super) async fn restore_debt_mirror(state: &AppState, doc_id: &Id<Document>) {
    let documents = db::documents_sharing_members(&state.db, doc_id)
        .await
        .unwrap_or_else(|_| vec![*doc_id]);
    for document in &documents {
        let restored = match db::rotation_owed(&state.db, document).await {
            Ok(owed) => {
                let debt = crate::redis_ops::RotationDebt::from_bool(owed);
                crate::redis_ops::mirror_rotation_owed(&state.redis, document, debt).await
            }
            Err(e) => Err(e),
        };
        if let Err(e) = restored {
            tracing::error!(error = %e, "rotation debt mirror not restored");
        }
    }
}

/// Decodes the wrapped copies of a rotation payload.
pub(super) fn decode_keys(
    entries: &[RotateKeyEntry],
) -> Vec<(Id<User>, ambre_core::Encoded<ambre_core::WrappedDocKey>)> {
    entries
        .iter()
        .map(|e| (e.user_id, e.doc_key_enc.clone()))
        .collect()
}

/// Decodes a rotation's link and refuses one the relay must not store: a
/// malformed one, one past the size bound, one of another document.
pub(super) fn decode_link(
    sent: &ambre_core::Encoded<ambre_core::EncodedKeyLink>,
    doc_id: Id<Document>,
) -> Result<ambre_protocol::KeyLink, AppError> {
    let link = ambre_protocol::KeyLink::decode(sent)
        .map_err(|e| AppError::BadRequest(format!("link: {e}")))?;
    link.validate()
        .map_err(|e| AppError::BadRequest(format!("link: {e}")))?;
    if link.document_id != doc_id {
        return Err(AppError::BadRequest("link: another document's".into()));
    }
    Ok(link)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doc_role_rank_ordering() {
        assert!(Role::Owner.document_rank() > Role::Editor.document_rank());
        assert!(Role::Editor.document_rank() > Role::Viewer.document_rank());
        assert_eq!(Role::Admin.document_rank(), None);
        assert_eq!(Role::Member.document_rank(), None);
    }

    /// N2: an editor may grant editor/viewer but never owner.
    #[test]
    fn editor_cannot_grant_owner() {
        let caller = Role::Editor.document_rank().unwrap();
        assert!(Role::Owner.document_rank().unwrap() > caller); // owner grant blocked
        assert!(Role::Editor.document_rank().unwrap() <= caller);
        assert!(Role::Viewer.document_rank().unwrap() <= caller);
    }

    #[test]
    fn owner_can_grant_any_valid_role() {
        let caller = Role::Owner.document_rank().unwrap();
        for role in [Role::Owner, Role::Editor, Role::Viewer] {
            assert!(role.document_rank().unwrap() <= caller);
        }
    }
}
