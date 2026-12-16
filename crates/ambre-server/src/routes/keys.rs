use axum::extract::State;
use axum::response::IntoResponse;
use std::sync::Arc;

use ambre_core::{
    ExchangePublicKey, FixedBytes, MasterKeySalt, MlDsaPublicKey, PublicKey, XWingPublicKey,
};

use crate::auth;
use crate::db;
use crate::error::{AppError, Resource};
use crate::extract::Json;
use crate::state::AppState;
use ambre_core::{Sec, TimeSpan};

/// Request body for first-time master key upload.
/// All binary fields are hex- or base64url-encoded. A key of another width
/// than its role refuses the body when it is read (`SRV-232`, `SRV-242`). No
/// row is written then.
#[derive(serde::Deserialize)]
pub struct StoreMasterKeysRequest {
    pub master_key_enc: ambre_core::Encoded<ambre_core::WrappedMasterKey>,
    pub master_key_salt: FixedBytes<MasterKeySalt>,
    pub signing_pubkey: FixedBytes<PublicKey>,
    pub exchange_pubkey: FixedBytes<ExchangePublicKey>,
    /// The X-Wing key of the account (`SRV-406`).
    pub xwing_pubkey: FixedBytes<XWingPublicKey>,
    /// The ML-DSA-65 key of the account (`SRV-406`).
    pub mldsa_pubkey: FixedBytes<MlDsaPublicKey>,
    /// The signature of `signing_pubkey` over the account and the four keys
    /// (`ambre_protocol::key_registration`). It proves that the caller holds
    /// the key it registers (`SRV-294`).
    pub signature: FixedBytes<ambre_core::Signature>,
}

/// Refuses a key store that the signing key it registers does not sign over
/// `account` and the four keys (`SRV-294`). A key that is no Ed25519 point
/// fails the same way.
fn verify_registration(
    account: &ambre_core::id::Id<ambre_core::id::User>,
    req: &StoreMasterKeysRequest,
) -> Result<(), AppError> {
    use ed25519_dalek::VerifyingKey;
    let transcript = ambre_protocol::key_registration::registration_transcript(
        account,
        ambre_protocol::key_registration::RegisteredKeys {
            signing: &req.signing_pubkey,
            exchange: &req.exchange_pubkey,
            xwing: &req.xwing_pubkey,
            mldsa: &req.mldsa_pubkey,
        },
    );
    let signature = ed25519_dalek::Signature::from_bytes(req.signature.as_array());
    VerifyingKey::from_bytes(req.signing_pubkey.as_array())
        .and_then(|key| key.verify_strict(transcript.as_bytes(), &signature))
        .map_err(|_| AppError::InvalidSignature)
}

pub async fn store_master_keys(
    State(state): State<Arc<AppState>>,
    auth: auth::AccountSession,
    body: Json<StoreMasterKeysRequest>,
) -> Result<impl IntoResponse, AppError> {
    let req = body.into_inner();
    let s = auth;
    // The proof is checked before any write: a key the caller does not hold
    // is registered nowhere (`SRV-294`).
    verify_registration(&s.user_id, &req)?;
    let mk_enc = req.master_key_enc;
    let mk_salt = req.master_key_salt;
    let (spk, epk) = (req.signing_pubkey, req.exchange_pubkey);
    let (xwing, mldsa) = (&req.xwing_pubkey, &req.mldsa_pubkey);

    // Write the master key material and the four pubkeys in ONE statement. They
    // describe a single identity. A partial write (new master_key_enc but stale
    // pubkeys, or vice versa) would leave the account unable to unwrap its own
    // material. A single UPDATE to the one row is atomic without a transaction
    // round-trip.
    //
    // First-time only: the `master_key_enc IS NULL` guard makes this endpoint the
    // one-shot setup path it is documented to be. Without it, a second call would
    // overwrite `signing_pubkey`/`exchange_pubkey` unconditionally. Every
    // `doc_key_enc` already wrapped to the previous exchange key on shared
    // documents would then become undecryptable. The caller would silently lose
    // access to its own shared documents. A legitimate passphrase change keeps the
    // seed and goes through `rotate_master_keys`, which touches only enc + salt. A
    // re-store here is always a mistake, and is rejected.
    let uid = uuid::Uuid::from_bytes(*s.user_id.uuid().as_bytes());
    let result = sqlx::query(
        "UPDATE users SET master_key_enc = $2, master_key_salt = $3, signing_pubkey = $4, exchange_pubkey = $5, xwing_pubkey = $6, mldsa_pubkey = $7 WHERE id = $1 AND master_key_enc IS NULL"
    )
    .bind(uid)
    .bind(mk_enc.as_bytes())
    .bind(mk_salt.as_slice())
    .bind(spk.as_slice())
    .bind(epk.as_slice())
    .bind(xwing.as_slice())
    .bind(mldsa.as_slice())
    .execute(&state.db)
    .await
    .map_err(db::map_email_conflict)?;
    if result.rows_affected() == 0 {
        // The row already holds master key material (or does not exist): this is a
        // re-store, not the first-time upload. Reject rather than clobber the
        // identity keys.
        return Err(AppError::Conflict {
            detail: "master key already set; use rotate to change the passphrase".into(),
        });
    }

    // The signing pubkey just changed, so the claims carried by the current
    // access token (and any refresh) are now stale. Issue a fresh pair bound to
    // the new key and return it; the client swaps its in-memory tokens.
    let new_signing_pubkey = spk;
    let tokens = auth::issue_session(&state, s.user_id, Some(new_signing_pubkey)).await?;
    tracing::debug!(user_id = %s.user_id, "master key stored");

    Ok(axum::Json(KeysStoredResponse {
        status: ambre_core::WriteStatus::Stored,
        access_token: tokens.access_token,
        refresh_token: tokens.refresh_token,
        access_expires_in: tokens.access_expires_in,
    }))
}

/// The answer of a first key store: the fresh token pair, bound to the new
/// signing key.
#[derive(serde::Serialize)]
pub struct KeysStoredResponse {
    pub status: ambre_core::WriteStatus,
    pub access_token: ambre_protocol::ws::Credential<ambre_protocol::ws::AccessToken>,
    pub refresh_token: ambre_protocol::ws::Credential<ambre_protocol::ws::RefreshToken>,
    /// Access-token lifetime in seconds.
    pub access_expires_in: TimeSpan<Sec>,
}

/// Response containing the full key material for the authenticated user.
/// The client decrypts `master_key_enc` with the User Key derived from the passphrase.
/// Each is `null` until the key setup: no empty value stands for an absent one.
#[derive(serde::Serialize)]
pub struct MasterKeysResponse {
    pub master_key_enc: Option<ambre_core::Encoded<ambre_core::WrappedMasterKey>>,
    pub master_key_salt: Option<FixedBytes<MasterKeySalt>>,
    pub signing_pubkey: Option<FixedBytes<PublicKey>>,
    pub exchange_pubkey: Option<FixedBytes<ExchangePublicKey>>,
    /// `null` for an account set up before it held post-quantum keys.
    pub xwing_pubkey: Option<FixedBytes<XWingPublicKey>>,
    pub mldsa_pubkey: Option<FixedBytes<MlDsaPublicKey>>,
}

pub async fn get_master_keys(
    State(state): State<Arc<AppState>>,
    auth: auth::AccountSession,
) -> Result<impl IntoResponse, AppError> {
    let s = auth;
    let u = db::get_user(&state.db, &s.user_id)
        .await?
        .ok_or(AppError::NotFound {
            resource: Resource::User,
        })?;
    let post_quantum = db::post_quantum_keys(&state.db, &s.user_id).await?;
    Ok(axum::Json(MasterKeysResponse {
        master_key_enc: u.master_key_enc,
        master_key_salt: u.master_key_salt,
        signing_pubkey: u.signing_pubkey,
        exchange_pubkey: u.exchange_pubkey,
        xwing_pubkey: post_quantum.xwing,
        mldsa_pubkey: post_quantum.mldsa,
    }))
}

/// What a key rotation answers, the master key's or a document's (`SRV-180`).
#[derive(serde::Serialize)]
pub struct RotatedResponse {
    pub status: ambre_core::RotationStatus,
}

impl RotatedResponse {
    /// The answer of a rotation that landed.
    pub(crate) fn rotated() -> axum::Json<Self> {
        axum::Json(Self {
            status: ambre_core::RotationStatus::Rotated,
        })
    }
}

/// `PUT /keys/master/rotate`: store the Master Seed sealed under a new
/// passphrase, after a passphrase change or a recovery. The seed and both
/// public keys stay.
///
/// The session alone does not authorize the write. The body carries a proof
/// that the account's signing key signed the new sealed seed and the salt of
/// the one it replaces. A proof that does not verify answers
/// `INVALID_SIGNATURE`, and nothing is written (`SRV-278`). A proof over a
/// sealed seed the relay no longer holds answers `CONFLICT`, and nothing is
/// written (`SRV-279`).
pub async fn rotate_master_keys(
    State(state): State<Arc<AppState>>,
    auth: auth::AuthSession,
    body: Json<ambre_protocol::master_rotation::MasterRotation>,
) -> Result<impl IntoResponse, AppError> {
    use ed25519_dalek::{Signature, VerifyingKey};
    let rotation = body.into_inner();
    // The session's signing key is the one the account registered: the token
    // is minted from the register, and the register never moves it (`SRV-030`).
    let signature = Signature::from_bytes(rotation.signature.as_array());
    VerifyingKey::from_bytes(auth.signing_pubkey.as_array())
        .and_then(|key| key.verify_strict(rotation.transcript().as_bytes(), &signature))
        .map_err(|_| AppError::InvalidSignature)?;
    db::replace_master_key(
        &state.db,
        &auth.user_id,
        &rotation.replaces,
        &rotation.sealed,
    )
    .await?;
    tracing::debug!(user_id = %auth.user_id, "master key rotated");
    Ok(RotatedResponse::rotated())
}
