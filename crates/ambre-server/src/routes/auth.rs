use axum::extract::{Path, State};
use axum::response::IntoResponse;
use std::sync::Arc;

use ambre_core::OidcProvider;
use ambre_core::id::{Id, User};

use crate::auth;
use crate::db;
use crate::error::AppError;
use crate::extract::Json;
use crate::oidc::{self, CallbackRequest, CallbackResponse};
use crate::redis_ops;
use crate::state::AppState;
use ambre_core::Flag as _;
use ambre_core::{Sec, TimeSpan};

/// Response for the unauthenticated `GET /api/auth/config`.
///
/// Lets the SPA decide which sign-in affordance to show on the landing page
/// before any session exists. That is a dev-login field when `dev_mode` is
/// set, the OIDC button otherwise. Exposes only this one non-sensitive
/// flag.
#[derive(serde::Serialize)]
pub struct AuthConfigResponse {
    #[serde(serialize_with = "dev_flag")]
    pub dev_mode: crate::state::DevMode,
}

/// Writes the mode as the JSON flag the SPA reads: `true` in development.
fn dev_flag<S: serde::Serializer>(
    mode: &crate::state::DevMode,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.serialize_bool(*mode == crate::state::DevMode::On)
}

/// `GET /auth/config` (unauthenticated)
///
/// Public bootstrap flag for the SPA's login UI. Reveals nothing beyond whether
/// dev login is enabled on this server.
pub async fn auth_config(
    State(state): State<Arc<AppState>>,
) -> Result<impl IntoResponse, AppError> {
    Ok(axum::Json(AuthConfigResponse {
        dev_mode: state.config.dev_mode,
    }))
}

/// Request body for the dev-only `POST /api/auth/dev/login`.
///
/// The pubkeys are hex-encoded and derived deterministically client-side from
/// the username; the server stores them so it can verify signatures. The name
/// is the account's display name, so a body whose name breaks that rule does
/// not decode (`SRV-234`). Nor does a key of the wrong length, so it is refused
/// before any row is written (`SRV-232`).
///
/// A body with neither key signs in as a provider account that owes its keys.
/// The account keeps the keys it holds, or holds none until its first key
/// store. The development tiers reach the key setup this way, now that no
/// anonymous account setup exists (`SRV-319`). A body with one key alone is
/// refused.
#[derive(serde::Deserialize)]
pub struct DevLoginRequest {
    pub username: ambre_core::Validated<ambre_core::DisplayName>,
    #[serde(default)]
    pub signing_pub_key: Option<ambre_core::FixedBytes<ambre_core::PublicKey>>,
    #[serde(default)]
    pub exchange_pub_key: Option<ambre_core::FixedBytes<ambre_core::ExchangePublicKey>>,
    /// The two post-quantum keys the name derives, which a development
    /// account registers beside its classical pair (`SRV-421`). A body that
    /// names no classical key names none of them.
    #[serde(default)]
    pub xwing_pub_key: Option<ambre_core::FixedBytes<ambre_core::XWingPublicKey>>,
    #[serde(default)]
    pub mldsa_pub_key: Option<ambre_core::FixedBytes<ambre_core::MlDsaPublicKey>>,
}

/// The two public keys of a development sign-in, or none.
fn dev_keys(req: &DevLoginRequest) -> Result<Option<db::DevKeys<'_>>, AppError> {
    match (&req.signing_pub_key, &req.exchange_pub_key) {
        (Some(signing), Some(exchange)) => Ok(Some(db::DevKeys {
            signing,
            exchange,
            xwing: req.xwing_pub_key.as_ref(),
            mldsa: req.mldsa_pub_key.as_ref(),
        })),
        (None, None) if req.xwing_pub_key.is_none() && req.mldsa_pub_key.is_none() => Ok(None),
        _ => Err(AppError::BadRequest(
            "a development sign-in carries both keys or neither".into(),
        )),
    }
}

/// Response for `POST /api/auth/dev/login`.
#[derive(serde::Serialize)]
pub struct DevLoginResponse {
    #[serde(with = "ambre_core::serde_id::text")]
    pub user_id: Id<User>,
    pub display_name: ambre_core::Validated<ambre_core::DisplayName>,
    /// Access JWT, kept in client memory and sent as `Authorization: Bearer`.
    pub access_token: ambre_protocol::ws::Credential<ambre_protocol::ws::AccessToken>,
    /// Opaque refresh token, exchanged at `/auth/refresh` for a new access JWT.
    pub refresh_token: ambre_protocol::ws::Credential<ambre_protocol::ws::RefreshToken>,
    /// Access-token lifetime in seconds, so the client can schedule a refresh.
    pub access_expires_in: TimeSpan<Sec>,
}

/// `POST /auth/dev/login` (dev only)
///
/// Authenticates as `username`, creating the user on the fly. Bypasses OIDC and
/// the passphrase/master-key dance: the client derives its keys deterministically
/// from the username and submits the pubkeys here. Mints an access JWT plus a
/// revocable refresh token, exactly like `oidc_callback`. Returns 401 unless
/// `Config::dev_mode` is set, so a production server always rejects it.
pub async fn dev_login(
    State(state): State<Arc<AppState>>,
    body: Json<DevLoginRequest>,
) -> Result<impl IntoResponse, AppError> {
    let req = body.into_inner();
    if state.config.dev_mode == crate::state::DevMode::Off {
        return Err(AppError::Unauthorized);
    }
    let user = db::dev_upsert_user(&state.db, &req.username, dev_keys(&req)?).await?;

    let user_id = user.id;
    // A keyless sign-in of an account that owes its keys mints a keyless
    // session, as a provider sign-in does (`SRV-027`).
    let signing_pubkey = account_session_key(&user);

    let tokens = crate::sessions::open(&state, user_id, signing_pubkey).await?;
    tracing::debug!(user_id = %user_id, provider = "dev", "login");

    Ok(axum::Json(DevLoginResponse {
        user_id,
        display_name: user.display_name,
        access_token: tokens.access_token,
        refresh_token: tokens.refresh_token,
        access_expires_in: tokens.access_expires_in,
    }))
}

/// The signing key a sign-in mints its session under.
///
/// A provider account is created before its keys exist, and its row holds no
/// key until the one-shot key write. Until then the session carries no key,
/// and only the setup routes accept it (`SRV-027`).
///
/// A stored key that does not parse never reaches here: the row read refuses
/// it, rather than a fallback key every such account would share.
fn account_session_key(
    user: &db::UserRow,
) -> Option<ambre_core::FixedBytes<ambre_core::PublicKey>> {
    user.signing_pubkey
}

/// The signing key the account `user_id` registered, or `None` while it owes
/// its keys. An account the register no longer holds mints no session.
async fn registered_key(
    state: &AppState,
    user_id: &Id<User>,
) -> Result<Option<ambre_core::FixedBytes<ambre_core::PublicKey>>, AppError> {
    db::get_user(&state.db, user_id)
        .await?
        .map(|user| account_session_key(&user))
        .ok_or(AppError::Unauthorized)
}

/// Request body for `POST /api/auth/refresh`: the opaque refresh token.
#[derive(serde::Deserialize)]
pub struct RefreshRequest {
    pub refresh_token: ambre_protocol::ws::Credential<ambre_protocol::ws::RefreshToken>,
}

/// Response for `POST /api/auth/refresh`: a freshly rotated token pair.
#[derive(serde::Serialize)]
pub struct RefreshResponse {
    pub access_token: ambre_protocol::ws::Credential<ambre_protocol::ws::AccessToken>,
    pub refresh_token: ambre_protocol::ws::Credential<ambre_protocol::ws::RefreshToken>,
    pub access_expires_in: TimeSpan<Sec>,
}

/// `POST /auth/refresh` (unauthenticated; the refresh token is the credential)
///
/// Atomically claims the refresh token in Redis, and returns a new access +
/// refresh pair. The rotation means a stolen token replayed after its first
/// legitimate use is rejected. A revoked, expired, or already-claimed token yields
/// 401. So does the token of an ended session, under a code of its own
/// (`SRV-466`).
///
/// The claim has to be atomic. Reading the record and then deleting it would let
/// two concurrent requests bearing the same token both mint a session.
pub async fn refresh(
    State(state): State<Arc<AppState>>,
    body: Json<RefreshRequest>,
) -> Result<impl IntoResponse, AppError> {
    let req = body.into_inner();
    let (data, session) = crate::sessions::renew(&state, &req.refresh_token).await?;
    let signing_pubkey = match data.signing_pubkey {
        Some(key) => Some(key),
        // A session minted before the keys reads the register: a key store
        // may have landed since, in another tab or before a reload. The
        // renewal then carries the key the account registered (`SRV-320`).
        None => registered_key(&state, &data.user_id).await?,
    };
    let tokens = auth::mint_pair(&state, data.user_id, signing_pubkey, session).await?;
    Ok(axum::Json(RefreshResponse {
        access_token: tokens.access_token,
        refresh_token: tokens.refresh_token,
        access_expires_in: tokens.access_expires_in,
    }))
}

/// The provider a sign-in path names, and the client the relay discovered for
/// it. A word outside the closed set and a provider this deployment did not
/// configure get the one refusal, which echoes the word the path carried.
fn provider_client<'a>(
    state: &'a AppState,
    word: &str,
) -> Result<(OidcProvider, &'a oidc::OidcProviderState), AppError> {
    OidcProvider::parse(word)
        .and_then(|provider| Some((provider, state.oidc_clients.get(&provider)?)))
        .ok_or_else(|| AppError::UnknownProvider(word.to_owned()))
}

/// `GET /auth/{provider}/login`
///
/// Generates an OIDC authorization URL (with PKCE, CSRF state, and nonce),
/// and stores the transient auth state in Redis (TTL 10 min). Returns the
/// URL + state, so the client can redirect the browser to the OIDC
/// provider.
pub async fn oidc_login(
    State(state): State<Arc<AppState>>,
    Path(provider): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let (provider, oidc_state) = provider_client(&state, &provider)?;

    let (login_resp, auth_state) = oidc::login_url(oidc_state).await?;

    // Persisting the transient auth state must succeed: the callback validates
    // the returned CSRF `state` against this Redis entry. If the write is
    // dropped, the client authenticates at the provider and only then hits a
    // `SessionExpired` on callback. That is a confusing failure after
    // credentials were already handed over. Surface the failure now instead.
    redis_ops::oidc_state_set(&state.redis, &login_resp.state, provider, &auth_state).await?;

    Ok(axum::Json(login_resp))
}

/// `POST /auth/{provider}/callback`
///
/// Receives the authorization code and CSRF state from the client (obtained
/// after the OIDC provider redirect). Validates the state against Redis,
/// exchanges the code for tokens, and verifies the ID token. Upserts the
/// user, creates a Redis session, and returns the token pair in the response
/// body. No cookie is set (`ambre-spec-sync.md`, `SYNC-060`).
pub async fn oidc_callback(
    State(state): State<Arc<AppState>>,
    Path(provider): Path<String>,
    body: Json<CallbackRequest>,
) -> Result<impl IntoResponse, AppError> {
    let req = body.into_inner();
    let (provider, provider_state) = provider_client(&state, &provider)?;

    let stored_state = redis_ops::oidc_state_take(&state.redis, &req.state, provider).await?;

    let claims = oidc::exchange_code(provider_state, &req.code, &stored_state).await?;

    let oidc_subject = claims.subject().clone();
    let email = proven_address(claims.email(), claims.email_verified())?;
    let display_name = provider_display_name(
        claims.name().and_then(|l| l.get(None)).map(|s| s.as_str()),
        claims
            .given_name()
            .and_then(|l| l.get(None))
            .map(|s| s.as_str()),
        &email,
        oidc_subject.as_str(),
    )
    .ok_or_else(|| AppError::BadRequest("OIDC provider returned a blank subject".into()))?;

    let db::OidcSignIn { user, reclaims } = db::sign_in_from_oidc(
        &state.db,
        provider,
        &provider_state.issuer,
        &oidc_subject,
        &email,
        &display_name,
    )
    .await?;
    tell_reclaims(&state, &reclaims).await;

    let user_id = user.id;
    let signing_pubkey = account_session_key(&user);

    let tokens = crate::sessions::open(&state, user_id, signing_pubkey).await?;
    tracing::debug!(user_id = %user_id, provider = %provider, "login");

    Ok(axum::Json(CallbackResponse {
        user_id,
        email,
        display_name,
        is_new_user: oidc::SignIn::from_bool(user.master_key_enc.is_none()),
        access_token: tokens.access_token,
        refresh_token: tokens.refresh_token,
        access_expires_in: tokens.access_expires_in,
    }))
}

/// Tells each inviter of a reclaimed account that the member it invited no
/// longer holds the address it was invited under (`SRV-295`). The notice goes
/// to the inviter's own topic, so a member the inviter never invited hears
/// nothing. A lost notice leaves the member list, which shows the member
/// unproven and without the address.
pub(crate) async fn tell_reclaims(state: &AppState, reclaims: &[db::ReclaimNotice]) {
    for notice in reclaims {
        let msg = crate::payload::StoredPayload::server_msg(
            &ambre_protocol::ws::WsServerMsg::AddressReclaimed {
                document_id: notice.document,
                member: notice.member,
            },
        );
        if let Err(e) = redis_ops::user_broadcast(&state.redis, &notice.inviter, &msg).await {
            tracing::warn!(error = %e, "an address reclaim was not told to an inviter");
        }
    }
}

/// The address a provider proves for a sign-in, or a refusal.
///
/// An unverified address is refused. The address is the resolution key for
/// document sharing (`get_user_by_email`). An unverified one would let an
/// attacker squat a victim's address, and receive what is shared to it. A
/// provider that omits the claim is treated as unverified. A sign-in with no
/// address is refused too. An empty address would sign in one person, and
/// break the unique index for the next (`SRV-408`, audit `W615`).
fn proven_address(
    email: Option<&openidconnect::EndUserEmail>,
    verified: Option<bool>,
) -> Result<ambre_core::Email, AppError> {
    match (email.map(|e| e.as_str().trim()), verified) {
        (Some(address), Some(true)) if !address.is_empty() => {
            Ok(ambre_core::Email::new(address.to_owned()))
        }
        _ => Err(AppError::BadRequest(
            "OIDC provider returned no verified email".into(),
        )),
    }
}

/// The display name a provider's claims give. It is the first of the full
/// name, the given name, the address and the subject that holds more than
/// blanks. A name past the cap is cut to it (`SRV-234`). `None` only for a
/// blank subject, which a provider never sends.
fn provider_display_name(
    name: Option<&str>,
    given_name: Option<&str>,
    email: &ambre_core::Email,
    subject: &str,
) -> Option<ambre_core::Validated<ambre_core::DisplayName>> {
    [name, given_name, Some(email.as_str()), Some(subject)]
        .into_iter()
        .flatten()
        .find_map(ambre_core::cut_display_name_to_fit)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SRV-408`, audit `W615`: a sign-in with no address, a blank one or an
    /// unproven one is refused, and a proven one is kept.
    #[test]
    fn a_sign_in_takes_a_proven_address_alone() {
        let address = |text: &str| openidconnect::EndUserEmail::new(text.to_owned());
        let (blank, ada) = (address("  "), address("ada@example.com"));
        for (email, verified) in [
            (None, Some(true)),
            (None, None),
            (Some(&blank), Some(true)),
            (Some(&ada), None),
            (Some(&ada), Some(false)),
        ] {
            assert!(
                matches!(
                    proven_address(email, verified),
                    Err(AppError::BadRequest(_))
                ),
                "{email:?} {verified:?}"
            );
        }
        assert_eq!(
            proven_address(Some(&ada), Some(true)).unwrap().as_str(),
            "ada@example.com"
        );
    }

    /// `SRV-234`: a provider's name is trimmed and cut to the cap, and a blank
    /// one falls through to the next claim.
    #[test]
    fn a_provider_name_is_trimmed_and_cut_to_the_cap() {
        let email = ambre_core::Email::from("ada@example.com");
        let long = "a".repeat(ambre_core::NAME_MAX_CHARS + 40);
        let cut = provider_display_name(Some(&long), None, &email, "sub").unwrap();
        assert_eq!(cut.as_str().chars().count(), ambre_core::NAME_MAX_CHARS);
        let padded = provider_display_name(Some("  Ada  "), None, &email, "sub").unwrap();
        assert_eq!(padded.as_str(), "Ada");
        let blank = provider_display_name(Some("  "), Some(" Ada "), &email, "sub").unwrap();
        assert_eq!(blank.as_str(), "Ada");
        let bare = ambre_core::Email::from("");
        let subject = provider_display_name(None, None, &bare, "sub-1").unwrap();
        assert_eq!(subject.as_str(), "sub-1");
        assert_eq!(provider_display_name(None, None, &bare, " "), None);
    }

    #[test]
    fn a_stored_key_that_does_not_parse_mints_no_session() {
        assert!(matches!(
            crate::db::decode_key(vec![3u8; 31]),
            Err(sqlx::Error::Decode(_))
        ));
        assert!(crate::db::decode_key(Vec::new()).is_err());
        assert_eq!(
            crate::db::decode_key(vec![3u8; 32]).unwrap(),
            ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array([3u8; 32])
        );
    }

    fn provider_row(
        signing_pubkey: Option<ambre_core::FixedBytes<ambre_core::PublicKey>>,
    ) -> db::UserRow {
        db::UserRow {
            id: Id::<User>::mint(),
            email: "a@example.com".into(),
            email_verified: db::EmailProof::Verified,
            display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse("A").unwrap(),
            master_key_enc: signing_pubkey
                .as_ref()
                .map(|_| ambre_core::Encoded::new(vec![1u8; 56])),
            master_key_salt: None,
            exchange_pubkey: signing_pubkey.as_ref().map(|_| {
                ambre_core::FixedBytes::<ambre_core::ExchangePublicKey>::from_array([4u8; 32])
            }),
            signing_pubkey,
        }
    }

    /// `SRV-027`: a provider account that has not registered its keys gets a
    /// session with no key, never one under a placeholder.
    #[test]
    fn a_provider_account_without_keys_gets_no_signing_key() {
        let fresh = provider_row(None);
        assert_eq!(account_session_key(&fresh), None);

        let set_up = provider_row(Some(
            ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array([3u8; 32]),
        ));
        assert_eq!(
            account_session_key(&set_up),
            Some(ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array(
                [3u8; 32]
            ))
        );
    }
}
