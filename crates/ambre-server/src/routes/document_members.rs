//! The members of a document: their list, with what a client checks them
//! against, and the change of a role.

use axum::extract::State;
use axum::response::IntoResponse;
use std::sync::Arc;

use ambre_core::id::{Document, Id, User};
use ambre_core::{ExchangePublicKey, FixedBytes, MlDsaPublicKey, PublicKey, Role, XWingPublicKey};

use crate::auth::{self};
use crate::db;
use crate::error::{AppError, Resource};
use crate::extract::{Json, PathId};
use crate::state::AppState;
use ambre_core::Flag as _;

/// Document member details for the member list endpoint.
/// Member entry for the member-list endpoint. Public keys are hex-encoded
/// (matching the user-search / pubkeys endpoints); `doc_key_enc` is base64
/// url-safe (matching the document list / create endpoints). A client locates
/// its own entry by `exchange_pub_key` and unwraps `doc_key_enc` via ECDH.
#[derive(serde::Serialize)]
pub struct MemberInfoJson {
    #[serde(with = "ambre_core::serde_id::text")]
    pub user_id: Id<User>,
    /// `accepted`, or `pending` for a member of a direct message who has
    /// not answered, so the creator shows whom it waits for (`SRV-445`).
    /// Additive: an older client ignores it.
    pub consent: crate::db::Consent,
    pub email: ambre_core::Email,
    /// Whether the member's email was provider-verified (#3). Additive field;
    /// older clients ignore it.
    pub email_verified: crate::db::EmailProof,
    pub display_name: ambre_core::Validated<ambre_core::DisplayName>,
    /// Serialized as its lowercase word.
    pub role: Role,
    pub signing_pub_key: FixedBytes<PublicKey>,
    pub exchange_pub_key: FixedBytes<ExchangePublicKey>,
    pub doc_key_enc: ambre_core::Encoded<ambre_core::WrappedDocKey>,
    /// Exchange public key of whoever wrapped `doc_key_enc` (the inviter, or the
    /// member themselves at creation). The recipient unwraps via ECDH against
    /// THIS key, not its own. Falls back to the member's own key for legacy rows.
    pub wrapper_exchange_pub_key: FixedBytes<ExchangePublicKey>,
    /// The post-quantum keys of the member, absent before it registered
    /// them (`SRV-420`). Then the signing key of whoever wrapped
    /// `doc_key_enc`, which a wrap of version 2 binds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub xwing_pub_key: Option<FixedBytes<XWingPublicKey>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mldsa_pub_key: Option<FixedBytes<MlDsaPublicKey>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wrapper_signing_pub_key: Option<FixedBytes<PublicKey>>,
    /// The id of the member's avatar picture, absent for the initials
    /// (`ambre-spec-profile.md section 3`). Additive.
    #[serde(
        skip_serializing_if = "Option::is_none",
        with = "ambre_core::serde_id::text::option"
    )]
    pub avatar: Option<Id<ambre_core::id::Avatar>>,
}

/// What a reader of the members asks beside them.
#[derive(serde::Deserialize)]
pub struct MembersQuery {
    /// The member whose standing snapshots the answer lists, for the client
    /// about to remove them (`SRV-490`).
    #[serde(default, with = "ambre_core::serde_id::text::option")]
    pub standing: Option<Id<User>>,
}

pub async fn list_document_members(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: PathId<Id<Document>>,
    axum::extract::Query(asked): axum::extract::Query<MembersQuery>,
) -> Result<impl IntoResponse, AppError> {
    let doc_id = ids.into_inner();
    let s = auth;
    // A non-member and an absent document draw the same 404 (`SRV-005`). The
    // client reads that 404 as a document not created yet, and opens it locally.
    // The admin who re-keys a public channel reads whom it wraps for
    // (`SRV-146`).
    if db::get_document_member(&state.db, &doc_id, &s.user_id)
        .await?
        .is_none()
        && !super::space_admin_of_public_meta(&state, &doc_id, &s.user_id).await?
    {
        return Err(AppError::NotFound {
            resource: Resource::Document,
        });
    }
    let members = db::list_document_members(&state.db, &doc_id).await?;
    // A list the relay fails to read costs the names of a removal, never the
    // removal itself.
    let standing = match members.iter().find(|m| Some(m.user_id) == asked.standing) {
        Some(member) => db::standing_snapshots(&state.db, &doc_id, &member.signing_pubkey)
            .await
            .unwrap_or_else(|e| {
                tracing::warn!(error = %e, "standing snapshots: not listed");
                Vec::new()
            }),
        None => Vec::new(),
    };
    let leaving = members.iter().find(|m| Some(m.user_id) == asked.standing);
    let channels = match leaving {
        Some(member) => {
            space_channels(
                &state,
                &doc_id,
                (member.user_id, &member.signing_pubkey),
                &s.user_id,
            )
            .await?
        }
        None => None,
    };
    let json: Vec<_> = members
        .into_iter()
        .map(|m| {
            let user_id = m.user_id;
            MemberInfoJson {
                user_id,
                consent: m.consent,
                email: m.email,
                email_verified: m.email_verified,
                display_name: m.display_name,
                role: m.role,
                signing_pub_key: m.signing_pubkey,
                exchange_pub_key: m.exchange_pubkey,
                doc_key_enc: m.doc_key_enc.clone(),
                wrapper_exchange_pub_key: m.wrapper_exchange_pubkey.unwrap_or(m.exchange_pubkey),
                xwing_pub_key: m.xwing_pubkey,
                mldsa_pub_key: m.mldsa_pubkey,
                wrapper_signing_pub_key: m.wrapper_signing_pubkey.or(Some(m.signing_pubkey)),
                avatar: m.avatar,
            }
        })
        .collect();
    // A member with write access that reads a debt rotates before it sends a
    // frame (`ambre-spec-key-rotation.md`, `SYNC-128`).
    let rotation_owed =
        ambre_core::RotationDebt::from_bool(db::rotation_owed(&state.db, &doc_id).await?);
    // The signed entries beside the rows, for a client to check them against
    // (`SRV-104`, `SYNC-108`).
    let log = db::membership_log(&state.db, &doc_id).await?;
    Ok(axum::Json(MembersResponse {
        members: json,
        rotation_owed,
        log,
        standing,
        channels,
    }))
}

/// The channels of the space `space` that `signer` may sign the removal of
/// `member` from (`SRV-492`). `None` when there is none, as for a document
/// that is no space.
async fn space_channels(
    state: &AppState,
    space: &Id<Document>,
    (member, key): (Id<User>, &ambre_core::FixedBytes<ambre_core::PublicKey>),
    signer: &Id<User>,
) -> Result<Option<SpaceChannelsJson>, AppError> {
    let ends = db::channel_departures(&state.db, space, &member, signer).await?;
    if ends.is_empty() {
        return Ok(None);
    }
    let total = ambre_core::Count::<ambre_core::SpaceRemovals>::of(ends.len());
    let bound = usize::try_from(ambre_protocol::SPACE_REMOVALS_MAX.get()).unwrap_or(usize::MAX);
    let mut listed = Vec::with_capacity(ends.len().min(bound));
    for end in ends.into_iter().take(bound) {
        // A list the relay fails to read costs the names, never the removal.
        let meta = end.meta.document_id();
        let standing = db::standing_snapshots(&state.db, &meta, key)
            .await
            .unwrap_or_else(|e| {
                tracing::warn!(error = %e, "standing snapshots: not listed");
                Vec::new()
            });
        listed.push(SpaceChannelJson {
            head: super::channels::JoinHeadJson {
                meta_id: end.meta,
                role: end.role,
                length: end.length,
                last: Some(end.last),
            },
            standing,
        });
    }
    Ok(Some(SpaceChannelsJson { listed, total }))
}

/// One channel a removal from its space may sign for (`SRV-492`).
#[derive(serde::Serialize)]
pub struct SpaceChannelJson {
    /// The end of its log, and the role of the member in it.
    pub head: super::channels::JoinHeadJson,
    /// The standing snapshots of the member in the channel (`SRV-490`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub standing: Vec<ambre_protocol::snapshot_confirm::ListedSnapshot>,
}

/// The channels a removal from a space may sign for (`SRV-492`).
#[derive(serde::Serialize)]
pub struct SpaceChannelsJson {
    /// At most [`ambre_protocol::SPACE_REMOVALS_MAX`] of them.
    pub listed: Vec<SpaceChannelJson>,
    /// How many there are.
    pub total: ambre_core::Count<ambre_core::SpaceRemovals>,
}

/// The members of a document, with what a client checks them against.
#[derive(serde::Serialize)]
pub struct MembersResponse {
    pub members: Vec<MemberInfoJson>,
    /// Whether a member with write access must rotate before it sends.
    pub rotation_owed: ambre_core::RotationDebt,
    /// The signed membership entries, each in URL-safe base64.
    pub log: Vec<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
    /// The standing snapshots of the member the caller asked for (`SRV-490`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub standing: Vec<ambre_protocol::snapshot_confirm::ListedSnapshot>,
    /// The channels of the space the caller may sign the removal of that
    /// member from (`SRV-492`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub channels: Option<SpaceChannelsJson>,
}

/// Request body for changing a member's role.
#[derive(serde::Deserialize)]
pub struct UpdateMemberRoleRequest {
    /// A role word, parsed by the handler: an unknown word answers 409.
    #[serde(with = "ambre_core::serde_enums::role")]
    pub role: ambre_core::Role,
    /// The signed entry that gives the role (`SYNC-132`).
    #[serde(default)]
    pub entry: Option<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
}

pub async fn update_document_member_role(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: PathId<(Id<Document>, Id<User>)>,
    body: Json<UpdateMemberRoleRequest>,
) -> Result<impl IntoResponse, AppError> {
    let (doc_id, target) = ids.into_inner();
    let req = body.into_inner();
    let s = auth;
    let m = db::get_document_member(&state.db, &doc_id, &s.user_id)
        .await?
        .ok_or(AppError::Forbidden)?;
    if m.role != Role::Owner {
        return Err(AppError::Forbidden);
    }
    if !req.role.is_valid_for_document() {
        return Err(AppError::Conflict {
            detail: "invalid role".into(),
        });
    }
    super::share::refuse_off_meta(&state, doc_id).await?;
    let role = req.role;
    let expected = super::share::Expected {
        act: ambre_protocol::MembershipAct::ChangeRole,
        member: target,
        role: Some(role),
        key: Some(None),
    };
    let entry =
        super::share::checked_entry(&state, &s, doc_id, req.entry.as_ref(), expected).await?;
    db::update_document_member_role(&state.db, &doc_id, &target, role, entry.as_ref()).await?;
    tracing::debug!(document_id = %doc_id, target_user = %target, role = %role, by = %s.user_id, "member role updated");
    super::share::members_changed(&state, &doc_id).await;
    Ok(super::Done::json(ambre_core::WriteStatus::RoleUpdated))
}
