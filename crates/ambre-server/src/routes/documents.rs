use axum::extract::{Query, State};
use axum::response::IntoResponse;
use std::sync::Arc;

use ambre_core::id::{Document, Id, Space, User};
use ambre_core::{ExchangePublicKey, FixedBytes, MlDsaPublicKey, PublicKey, Role, XWingPublicKey};

use crate::auth::{self};
use crate::db;
use crate::error::{AppError, Resource};
use crate::extract::{Json, PathId};
use crate::redis_ops;
use crate::state::AppState;
use ambre_core::Flag as _;

// -- Me ------------------------------------------------------------

/// Authenticated user profile returned by GET /auth/me.
#[derive(serde::Serialize)]
pub struct MeResponse {
    #[serde(with = "ambre_core::serde_id::text")]
    pub user_id: Id<User>,
    pub email: ambre_core::Email,
    pub display_name: ambre_core::Validated<ambre_core::DisplayName>,
    /// Whether a provider sign-in reclaimed the address of the account
    /// (`SRV-321`). The launcher names the reclaim (`CHROME-146`).
    pub address_reclaimed: ambre_core::AddressStanding,
    /// The id of the avatar picture of the caller, absent for the initials
    /// (`ambre-spec-profile.md section 3`). Additive: an older client
    /// ignores it.
    #[serde(
        skip_serializing_if = "Option::is_none",
        with = "ambre_core::serde_id::text::option"
    )]
    pub avatar: Option<Id<ambre_core::id::Avatar>>,
}

pub async fn me(
    State(state): State<Arc<AppState>>,
    auth: auth::AccountSession,
) -> Result<impl IntoResponse, AppError> {
    let s = auth;
    let u = db::get_user(&state.db, &s.user_id)
        .await?
        .ok_or(AppError::NotFound {
            resource: Resource::User,
        })?;
    let uid = u.id;
    let avatar = db::avatar_of(&state.db, &uid).await?;
    Ok(axum::Json(MeResponse {
        user_id: uid,
        avatar,
        address_reclaimed: db::address_standing(&u.email),
        email: u.email,
        display_name: u.display_name,
    }))
}

// -- Logout --------------------------------------------------------

/// Request body for logout: the refresh token to revoke. The session ends with
/// it, and its sockets close (`SRV-468`). The access token stays valid for a
/// request until its short `exp`.
#[derive(serde::Deserialize)]
pub struct LogoutRequest {
    #[serde(default)]
    pub refresh_token: Option<ambre_protocol::ws::Credential<ambre_protocol::ws::RefreshToken>>,
}

pub async fn logout(
    State(state): State<Arc<AppState>>,
    auth: auth::AccountSession,
    body: Json<LogoutRequest>,
) -> Result<impl IntoResponse, AppError> {
    let req = body.into_inner();
    if let Some(token) = req.refresh_token.as_ref() {
        // Only revoke a token that actually belongs to the caller. Without this an
        // authenticated user could delete another user's refresh token (session
        // revocation of a third party) by presenting it here. The token is an
        // unguessable UUID so this is defense-in-depth, but logout must act on the
        // caller's own credential only.
        match redis_ops::refresh_get(&state.redis, token).await? {
            Some(data) if data.user_id == auth.user_id => {
                redis_ops::refresh_delete(&state.redis, token).await?;
            }
            _ => {}
        }
    }
    crate::sessions::sign_out(&state, &auth).await?;
    tracing::debug!(user_id = %auth.user_id, "logout");
    Ok(super::Done::json(ambre_core::WriteStatus::LoggedOut))
}

// -- List Documents ------------------------------------------------

/// One entry in the document list returned by GET /documents.
/// Contains the encrypted name, the caller's role, and their encrypted
/// copy of the document key.
#[derive(serde::Serialize)]
pub struct DocumentSummaryJson {
    #[serde(with = "ambre_core::serde_id::text")]
    pub id: Id<Document>,
    #[serde(with = "ambre_core::serde_id::text")]
    pub owner_id: Id<User>,
    #[serde(with = "ambre_core::serde_enums::doc_type")]
    pub doc_type: ambre_core::DocType,
    pub name_enc: Option<ambre_core::Encoded<ambre_core::SealedName>>,
    /// Serialized as its lowercase word.
    pub role: Role,
    pub doc_key_enc: ambre_core::Encoded<ambre_core::WrappedDocKey>,
    /// Exchange public key (hex) of whoever wrapped `doc_key_enc`. The client
    /// ECDH-unwraps the doc key with it to decrypt the name for the launcher.
    /// `null` when unknown (self-wrapped owner row): the client falls back to
    /// its own key.
    pub wrapper_exchange_pub_key: Option<FixedBytes<ExchangePublicKey>>,
    /// The signing key of whoever wrapped `doc_key_enc` (`SRV-420`), `null`
    /// as the exchange key beside it is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wrapper_signing_pub_key: Option<FixedBytes<PublicKey>>,
    /// Total member count (routing metadata). `> 1` => shared.
    pub member_count: ambre_core::Count<ambre_core::Members>,
    /// The relay's clock when it last wrote the row, as a bare number of Unix
    /// milliseconds (`SRV-243`).
    pub updated_at: ambre_core::Instant<ambre_core::Relayed>,
    /// When the relay deletes the document under the retention of the
    /// instance, on the clock of `updated_at`. Absent with no retention, and
    /// for a kind that never expires (`SRV-379`).
    ///
    /// In the trash, when the relay erases the document: the earlier of that
    /// expiry and the end of the delay (`SRV-459`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<ambre_core::Instant<ambre_core::Relayed>>,
    /// When an owner deleted the document, on the clock of `updated_at`.
    /// Absent outside the trash (`SRV-456`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trashed_at: Option<ambre_core::Instant<ambre_core::Relayed>>,
    /// The bytes the document counts against the cap from the trash. Absent
    /// outside the trash, and with no cap, where the relay leaves a snapshot
    /// unmeasured (`SRV-460`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stored_bytes: Option<ambre_core::Count<ambre_core::Octets>>,
}
/// Response wrapper for the document listing.
#[derive(serde::Serialize)]
pub struct DocumentListResponse {
    pub documents: Vec<DocumentSummaryJson>,
}

pub async fn list_documents(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
) -> Result<impl IntoResponse, AppError> {
    listing(&state, &auth.user_id, db::Shelf::Live).await
}

/// The rows of `shelf` for `user`, as `GET /documents` and `GET /trash`
/// answer them.
pub(super) async fn listing(
    state: &AppState,
    user: &Id<User>,
    shelf: db::Shelf,
) -> Result<axum::Json<DocumentListResponse>, AppError> {
    let docs = db::list_documents_for_user(&state.db, user, shelf).await?;
    let capped = state.config.storage_cap != crate::storage_cap::StorageCap::Unset;
    // The retention dates each expiry from the time it took its value, read
    // once per listing and only when a retention is set (`SRV-388`).
    let retention = state.config.retention;
    let set_at = match retention {
        crate::retention::Retention::Unset => None,
        crate::retention::Retention::Keep(_) => db::retention_set_at(&state.db).await?,
    };
    let json: Vec<_> = docs
        .into_iter()
        .map(|d| {
            let doc_id = d.id;
            let owner_id = d.owner_id;
            let expiry =
                set_at.and_then(|set_at| retention.expiry(d.doc_type, d.created_at, set_at));
            let erasure = d.trashed_at.map(crate::trash::erased_at);
            DocumentSummaryJson {
                id: doc_id,
                owner_id,
                doc_type: d.doc_type,
                name_enc: d.name_enc,
                role: d.role,
                doc_key_enc: d.doc_key_enc.clone(),
                wrapper_exchange_pub_key: d.wrapper_exchange_pubkey,
                wrapper_signing_pub_key: d.wrapper_signing_pubkey,
                member_count: d.member_count,
                updated_at: d.updated_at,
                expires_at: expiry.into_iter().chain(erasure).min(),
                trashed_at: d.trashed_at,
                stored_bytes: d.stored.filter(|_| capped),
            }
        })
        .collect();
    Ok(axum::Json(DocumentListResponse { documents: json }))
}

// -- Create Document -----------------------------------------------

/// Request body for document creation.
/// `doc_key_enc` is the DocumentKey encrypted for the owner's X25519
/// exchange key, stored server-side for sharing.
#[derive(serde::Deserialize)]
pub struct CreateDocumentRequest {
    #[serde(with = "ambre_core::serde_enums::doc_type")]
    pub doc_type: ambre_core::DocType,
    pub name_enc: Option<ambre_core::Encoded<ambre_core::SealedName>>,
    pub doc_key_enc: ambre_core::Encoded<ambre_core::WrappedDocKey>,
    /// Optional client-generated document id (lazy creation). When present the
    /// server materializes the row under this id idempotently.
    #[serde(default, with = "ambre_core::serde_id::text::option")]
    pub document_id: Option<Id<Document>>,
    /// The first entry of the membership log, signed by the creator
    /// (`SYNC-132`).
    #[serde(default)]
    pub entry: Option<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
    /// The seal, the second entry, by which the creator commits to its own
    /// copy (`SYNC-376`). A creation that carries an entry carries its seal
    /// (`SRV-434`).
    #[serde(default)]
    pub seal: Option<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
    /// The document is a Murmure space, which its members list
    /// (`SRV-216`).
    #[serde(default, with = "ambre_core::serde_enums::space_flag")]
    pub space: ambre_core::DocumentScope,
    /// The document is a copy its client still writes (`SRV-462`).
    #[serde(default)]
    pub draft: ambre_core::Draft,
}
#[derive(serde::Serialize)]
pub struct CreateDocumentResponse {
    #[serde(with = "ambre_core::serde_id::text")]
    pub document_id: Id<Document>,
    #[serde(with = "ambre_core::serde_enums::doc_type")]
    pub doc_type: ambre_core::DocType,
}

pub async fn create_document(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    body: Json<CreateDocumentRequest>,
) -> Result<impl IntoResponse, AppError> {
    let req = body.into_inner();
    let s = auth;

    let name_enc = req.name_enc;
    // The settings document is created by its own route alone, which keeps one
    // per account (`SETTINGS-002`).
    if req.doc_type == ambre_core::DocType::Settings {
        return Err(AppError::BadRequest(
            "a settings document is claimed on /settings".into(),
        ));
    }
    // Only a Murmure document is a space (`SRV-217`).
    if req.space == ambre_core::DocumentScope::Space && req.doc_type != ambre_core::DocType::Murmure
    {
        return Err(AppError::BadRequest("a space is a Murmure document".into()));
    }
    let client_id = req.document_id;
    let (doc, insertion) = db::create_document(
        &state.db,
        &s.user_id,
        req.doc_type,
        name_enc.as_ref(),
        client_id.as_ref(),
        req.draft,
    )
    .await?;
    let created = insertion == db::Insertion::Inserted;
    let doc_id = doc.id;
    // Only the call that actually created the row (or an idempotent retry by the
    // same owner) registers the owner membership. A foreign caller hitting an
    // existing id never gains ownership.
    let owner_uuid = doc.owner_id;
    // A foreign caller who supplied an id that already exists and belongs to
    // someone else must not learn it exists, nor its `doc_type`. Answer 404 as if
    // the id were free-but-unowned-by-them, instead of echoing back the row. The
    // legitimate owner's idempotent retry still succeeds below.
    if !created && owner_uuid != s.user_id {
        return Err(AppError::NotFound {
            resource: Resource::Document,
        });
    }
    // A retry registers the creator only while no member row, no log entry and
    // no channel names the document. The first call then stored the row and
    // lost its membership on the way. Past that, the creator holds no right of
    // its own. A co-owner may have removed the creator, or the creator left. It
    // may have made a direct message ownerless, or left a public channel last.
    // It never turns owner again through this route (`SRV-268`, `SRV-283`,
    // audits `N7` and `P32`).
    let claim = if created {
        db::Claim::Unclaimed
    } else {
        db::document_claim(&state.db, &doc_id).await?
    };
    // A creator who holds no row of a claimed document reads not-found, as
    // every non-member does (`SRV-005`). A creator who holds its row retries
    // with no effect.
    if claim == db::Claim::Held
        && db::get_document_member(&state.db, &doc_id, &s.user_id)
            .await?
            .is_none()
    {
        return Err(AppError::NotFound {
            resource: Resource::Document,
        });
    }
    if claim == db::Claim::Unclaimed {
        let doc_key_enc = req.doc_key_enc;
        // The log is never rewritten (`SYNC-107`): a document with no member row
        // holds no entry either, since the two land in one transaction.
        let text = req.entry.as_ref();
        let expected = super::share::Expected {
            act: ambre_protocol::MembershipAct::Create,
            member: s.user_id,
            role: Some(ambre_core::Role::Owner),
            key: None,
        };
        let entry = super::share::checked_entry(&state, &s, doc_id, text, expected).await?;
        let entries = match entry {
            Some(entry) => vec![
                entry,
                super::share::checked_seal(&state, &s, doc_id, req.seal.as_ref()).await?,
            ],
            None => Vec::new(),
        };
        db::add_document_member(
            &state.db,
            &doc_id,
            &db::NewMember {
                user_id: &s.user_id,
                role: Role::Owner,
                doc_key_enc: &doc_key_enc,
                invited_by: &s.user_id,
            },
            &entries,
        )
        .await?;
        // An owner's retry registers the space it may have missed.
        if req.space == ambre_core::DocumentScope::Space
            && doc.doc_type == ambre_core::DocType::Murmure
        {
            db::register_space(&state.db, &Id::<Space>::from_document(doc_id)).await?;
        }
    }
    tracing::debug!(document_id = %doc_id, owner_id = %s.user_id, doc_type = %req.doc_type, created, "document create");
    Ok(axum::Json(CreateDocumentResponse {
        document_id: doc_id,
        doc_type: req.doc_type,
    }))
}

// -- Get Document --------------------------------------------------

/// Full document details including the calling user's membership info. It
/// carries no time of the document: no client reads one (`SRV-245`).
#[derive(serde::Serialize)]
pub struct GetDocumentResponse {
    #[serde(with = "ambre_core::serde_id::text")]
    pub id: Id<Document>,
    #[serde(with = "ambre_core::serde_id::text")]
    pub owner_id: Id<User>,
    #[serde(with = "ambre_core::serde_enums::doc_type")]
    pub doc_type: ambre_core::DocType,
    pub name_enc: Option<ambre_core::Encoded<ambre_core::SealedName>>,
    /// Serialized as its lowercase word.
    pub role: Option<Role>,
    pub doc_key_enc: Option<ambre_core::Encoded<ambre_core::WrappedDocKey>>,
}

pub async fn get_document(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: PathId<Id<Document>>,
) -> Result<impl IntoResponse, AppError> {
    let doc_id = ids.into_inner();
    // The extractor refuses an anonymous caller before the register is read, so
    // no query runs on behalf of nobody (`SRV-018`).
    let doc = db::get_document(&state.db, &doc_id)
        .await?
        .ok_or(AppError::NotFound {
            resource: Resource::Document,
        })?;
    let mem = db::get_document_member(&state.db, &doc_id, &auth.user_id).await?;
    // Non-members get nothing: leaking `owner_id`/`doc_type` (and even the
    // document's existence) to an arbitrary caller who holds only the UUID is an
    // unnecessary metadata disclosure. The creator is no exception: a creator
    // removed from the document is a non-member (`SRV-005`, audit `N7`).
    if mem.is_none() {
        return Err(AppError::NotFound {
            resource: Resource::Document,
        });
    }
    Ok(axum::Json(GetDocumentResponse {
        id: doc.id,
        owner_id: doc.owner_id,
        doc_type: doc.doc_type,
        name_enc: doc.name_enc,
        role: mem.as_ref().map(|m| m.role),
        doc_key_enc: mem.map(|m| m.doc_key_enc.clone()),
    }))
}

// -- Rename / Delete -----------------------------------------------

/// Request body for renaming a document. The name is E2EE encrypted.
#[derive(serde::Deserialize)]
pub struct RenameDocumentRequest {
    pub name_enc: ambre_core::Encoded<ambre_core::SealedName>,
}

pub async fn rename_document(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: PathId<Id<Document>>,
    body: Json<RenameDocumentRequest>,
) -> Result<impl IntoResponse, AppError> {
    let doc_id = ids.into_inner();
    let req = body.into_inner();
    let s = auth;
    let m = db::get_document_member(&state.db, &doc_id, &s.user_id)
        .await?
        .ok_or(AppError::Forbidden)?;
    if !m.role.can_write_document() {
        return Err(AppError::Forbidden);
    }
    let name_enc = req.name_enc;
    db::rename_document(&state.db, &doc_id, &name_enc).await?;
    tracing::debug!(document_id = %doc_id, by = %s.user_id, "document renamed");
    Ok(super::Done::json(ambre_core::WriteStatus::Renamed))
}

pub async fn delete_document(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: PathId<Id<Document>>,
) -> Result<impl IntoResponse, AppError> {
    let doc_id = ids.into_inner();
    let s = auth;
    let m = match db::get_document_member(&state.db, &doc_id, &s.user_id).await {
        // The document is in the trash already: the answer of the delete that
        // put it there was lost, or another owner was first.
        Err(AppError::InTrash) => return Ok(super::Done::json(ambre_core::WriteStatus::Deleted)),
        held => held?.ok_or(AppError::Forbidden)?,
    };
    if m.role != Role::Owner {
        return Err(AppError::Forbidden);
    }
    // A channel is deleted whole, through its own route (`SRV-142`). One
    // document of it gone leaves a channel whose removals fail for good, and
    // its `meta` gone leaves one no route reaches (`SRV-418`, audit `W603`).
    if db::channel_of_document(&state.db, &doc_id).await?.is_some() {
        return Err(AppError::Conflict {
            detail: "a channel is deleted whole".into(),
        });
    }
    let kind = db::get_document(&state.db, &doc_id)
        .await?
        .map(|doc| doc.doc_type);
    // A Prose, a Trame or a Toile document waits in the trash (`SRV-453`). A
    // space goes at once with its channels: a delete that fails past its mark
    // still completes, since the flusher's pass finishes it (`SRV-165`).
    if kind.is_some_and(crate::retention::expires) {
        // Nobody ever saw a draft, so it goes for good (`SRV-463`).
        let draft = db::Erasure::Draft(s.user_id, doc_id);
        if !crate::trash::erase(&state, draft).await?.is_empty() {
            return Ok(super::Done::json(ambre_core::WriteStatus::Deleted));
        }
        crate::trash::put(&state, &doc_id).await?;
    } else {
        crate::deletion::delete_document(&state, &doc_id).await?;
    }
    tracing::debug!(document_id = %doc_id, by = %s.user_id, "document deleted");
    Ok(super::Done::json(ambre_core::WriteStatus::Deleted))
}

// -- Users ---------------------------------------------------------

/// User info returned by search.
#[derive(serde::Serialize)]
pub struct UserInfoJson {
    #[serde(with = "ambre_core::serde_id::text")]
    pub id: Id<User>,
    pub email: ambre_core::Email,
    /// Whether the email was provider-verified (OIDC) vs self-asserted at
    /// the retired account setup (#3). The share UI should flag an unverified recipient for
    /// the TOFU out-of-band key check. Additive field; older clients ignore it.
    pub email_verified: crate::db::EmailProof,
    pub display_name: ambre_core::Validated<ambre_core::DisplayName>,
    pub signing_pubkey: FixedBytes<PublicKey>,
    pub exchange_pubkey: FixedBytes<ExchangePublicKey>,
    /// The X-Wing key and the ML-DSA-65 key of the account, absent before it
    /// registered them (`SRV-420`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub xwing_pubkey: Option<FixedBytes<XWingPublicKey>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mldsa_pubkey: Option<FixedBytes<MlDsaPublicKey>>,
}
#[derive(serde::Serialize)]
pub struct UserSearchResult {
    pub users: Vec<UserInfoJson>,
}
/// Public keys for a user, fetched by the inviter during sharing.
#[derive(serde::Serialize)]
pub struct PubkeysResponse {
    pub signing_pubkey: FixedBytes<PublicKey>,
    pub exchange_pubkey: FixedBytes<ExchangePublicKey>,
    /// The X-Wing key and the ML-DSA-65 key of the account, absent before it
    /// registered them (`SRV-420`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub xwing_pubkey: Option<FixedBytes<XWingPublicKey>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mldsa_pubkey: Option<FixedBytes<MlDsaPublicKey>>,
}

/// The query string of `GET /users/search`. A text too short to search reads
/// as no search, and answers no user.
#[derive(serde::Deserialize)]
pub struct SearchUsersParams {
    #[serde(default, deserialize_with = "search_text")]
    query: Option<db::Validated<db::UserSearch>>,
}

/// Reads the `query` parameter through the rule of a [`db::UserSearch`].
fn search_text<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<db::Validated<db::UserSearch>>, D::Error> {
    let text: std::borrow::Cow<'de, str> = serde::Deserialize::deserialize(deserializer)?;
    Ok(db::Validated::<db::UserSearch>::parse(text).ok())
}

pub async fn search_users(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    Query(params): Query<SearchUsersParams>,
) -> Result<impl IntoResponse, AppError> {
    let _s = auth;
    let Some(query) = params.query else {
        return Ok(axum::Json(UserSearchResult { users: Vec::new() }));
    };
    let users = db::search_users(&state.db, &query).await?;
    let json: Vec<_> = users
        .into_iter()
        .map(|u| {
            let user_id = u.id;
            UserInfoJson {
                id: user_id,
                email: u.email,
                email_verified: u.email_verified,
                display_name: u.display_name,
                signing_pubkey: u.signing_pubkey,
                exchange_pubkey: u.exchange_pubkey,
                xwing_pubkey: u.xwing_pubkey,
                mldsa_pubkey: u.mldsa_pubkey,
            }
        })
        .collect();
    Ok(axum::Json(UserSearchResult { users: json }))
}

pub async fn get_pubkeys(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    ids: PathId<Id<User>>,
) -> Result<impl IntoResponse, AppError> {
    let uid = ids.into_inner();
    let _s = auth;
    let u = db::get_user(&state.db, &uid)
        .await?
        .ok_or(AppError::NotFound {
            resource: Resource::User,
        })?;
    // An account that has not registered its keys has none to share to, and
    // answers like an unknown one (`SRV-163`).
    let (Some(signing_pubkey), Some(exchange_pubkey)) = (u.signing_pubkey, u.exchange_pubkey)
    else {
        return Err(AppError::NotFound {
            resource: Resource::User,
        });
    };
    let post_quantum = db::post_quantum_keys(&state.db, &uid).await?;
    Ok(axum::Json(PubkeysResponse {
        signing_pubkey,
        exchange_pubkey,
        xwing_pubkey: post_quantum.xwing,
        mldsa_pubkey: post_quantum.mldsa,
    }))
}

// -- Members -------------------------------------------------------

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
