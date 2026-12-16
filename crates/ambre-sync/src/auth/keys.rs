//! An unlock opens the keys the relay stores and creates none. A setup
//! alone creates them (`SYNC-270`).

use super::*;

/// What the first store of a signed-in account leaves the worker. That is
/// the seed the relay holds, the pair the relay bound to its signing key, and
/// who the account is.
pub(super) struct StoredKeys {
    pub(super) master_seed: MasterSeed,
    pub(super) tokens: http::TokenPair,
    pub(super) me: http::AuthMeResponse,
}

/// What a first key store sends: a new seed for `account`, sealed under
/// `passphrase`. `typed` is the same passphrase before the floor, which opens
/// keys the relay holds already.
pub(super) struct NewKeys<'a> {
    pub(super) account: Id<User>,
    pub(super) master_seed: MasterSeed,
    pub(super) passphrase: &'a ambre_crypto::strength::ChosenPassphrase,
    pub(super) typed: &'a ambre_core::Confidential<ambre_core::Passphrase>,
}

/// Store a new seed on the account `auth` signed in, sealed under the
/// passphrase (`SYNC-255`).
///
/// The one write carries the sealed seed, its salt and the four public keys
/// the seed derives. It adds the proof of the signing key, and nothing else
/// (`SYNC-256`, `SRV-294`, `SYNC-344`). The relay answers a fresh pair, bound to the new
/// signing key, and the identity is read under it. The stored pair is stale
/// from the write on, so it reads nothing more.
///
/// A conflict means the account holds keys already: a store that landed
/// before a reload, for example. The worker then answers with those keys
/// when the passphrase opens them, and never with a second seed (`SYNC-296`).
pub(super) async fn store_new_keys(
    transport: &impl http::Transport,
    auth: &http::AuthContext,
    api: &crate::http::Url<crate::http::ApiRoot>,
    keys: NewKeys<'_>,
) -> Result<StoredKeys, KeyWriteFailure> {
    let NewKeys {
        account,
        master_seed,
        passphrase,
        typed,
    } = keys;
    let SealedSeed {
        master_key_enc,
        master_key_salt,
    } = seal_seed(&master_seed, passphrase).map_err(KeyWriteFailure::Auth)?;
    let signing_key = master_seed.derive_signing_key();
    let signing_pubkey = ambre_core::FixedBytes::from_array(signing_key.verifying_key().to_bytes());
    let exchange_pubkey = crate::sharing::own_exchange_key(&master_seed.derive_exchange_key());
    // The two post-quantum keys ride in the same write, so no account holds
    // its classical pair without them (`SYNC-344`).
    let xwing_pubkey = master_seed.derive_xwing_key().public_key();
    let mldsa_pubkey = master_seed.derive_mldsa_key().public_key();
    let transcript = ambre_protocol::key_registration::registration_transcript(
        &account,
        ambre_protocol::key_registration::RegisteredKeys {
            signing: &signing_pubkey,
            exchange: &exchange_pubkey,
            xwing: &xwing_pubkey,
            mldsa: &mldsa_pubkey,
        },
    );
    let signature = ed25519_dalek::Signer::sign(&signing_key, transcript.as_bytes()).to_bytes();
    let body = http::StoreMasterKeysRequest {
        master_key_enc,
        master_key_salt,
        signing_pubkey,
        exchange_pubkey,
        xwing_pubkey,
        mldsa_pubkey,
        signature: ambre_core::FixedBytes::from_array(signature),
    };
    let stored: http::KeysStoredResponse = match http::send_json_auth_read_via(
        transport,
        http::Method::Put,
        &api.route("/keys/master"),
        &body,
        auth,
    )
    .await
    {
        Ok(stored) => stored,
        Err(refused) if refused.is_conflict() => {
            return held_keys(transport, auth, api, typed, refused).await;
        }
        Err(e) => return Err(KeyWriteFailure::Http(e)),
    };
    let fresh = http::AuthContext {
        api_base: auth.api_base.clone(),
        url_scheme: auth.url_scheme,
        tokens: Rc::new(RefCell::new(Some(stored.tokens))),
        renewing: Rc::new(futures_util::lock::Mutex::new(())),
        renewed: None,
        kept: None,
    };
    let me: http::AuthMeResponse =
        http::get_json_auth_via(transport, &api.route("/auth/me"), &fresh)
            .await
            .map_err(KeyWriteFailure::Http)?;
    let tokens = fresh
        .tokens
        .borrow_mut()
        .take()
        .ok_or(KeyWriteFailure::Auth(AuthFailure::SessionEnded))?;
    Ok(StoredKeys {
        master_seed,
        tokens,
        me,
    })
}

/// The keys the relay holds for the account, after a first store it refused
/// as `refused` (`SYNC-296`).
///
/// The worker reads the master material and opens the seed under `typed`, as
/// an unlock does. It then renews the pair: the relay mints the next one under
/// the registered key (`SRV-320`). An account that still owes its keys fails
/// with the refusal itself. A passphrase that does not open the stored seed
/// fails as a wrong passphrase, and nothing is written.
async fn held_keys(
    transport: &impl http::Transport,
    auth: &http::AuthContext,
    api: &crate::http::Url<crate::http::ApiRoot>,
    typed: &ambre_core::Confidential<ambre_core::Passphrase>,
    refused: http::HttpError,
) -> Result<StoredKeys, KeyWriteFailure> {
    let held: http::MasterKeyResponse =
        http::get_json_auth_via(transport, &api.route("/keys/master"), auth)
            .await
            .map_err(KeyWriteFailure::Http)?;
    if held.setup_owed() {
        return Err(KeyWriteFailure::Http(refused));
    }
    let master_seed = open_stored_seed(&held, typed).map_err(KeyWriteFailure::Auth)?;
    auth.renew_held_via(transport)
        .await
        .map_err(KeyWriteFailure::Http)?;
    let me: http::AuthMeResponse = http::get_json_auth_via(transport, &api.route("/auth/me"), auth)
        .await
        .map_err(KeyWriteFailure::Http)?;
    let tokens = auth
        .tokens
        .borrow()
        .as_ref()
        .cloned()
        .ok_or(KeyWriteFailure::Auth(AuthFailure::SessionEnded))?;
    Ok(StoredKeys {
        master_seed,
        tokens,
        me,
    })
}

/// The keys an unlock opened, and the identity of their account.
pub(super) struct OpenedKeys {
    pub(super) master_seed: MasterSeed,
    pub(super) me: http::AuthMeResponse,
}

/// Why an unlock opened no key.
pub(super) enum UnlockFailure {
    /// The relay stores no key for the account: a setup is owed.
    SetupOwed,
    /// The worker refused the step itself: a wrong passphrase.
    Auth(AuthFailure),
    /// A request to the relay failed.
    Http(http::HttpError),
}

/// Read the sealed seed of the signed-in account, open it under `passphrase`,
/// then read the identity of the account (`SYNC-270`).
///
/// The unlock creates no key. An account that owes its keys ends on
/// `SetupOwed` before any key exists, and nothing is written to the relay.
/// An account set up before it held post-quantum keys registers the two its
/// seed derives (`SYNC-370`). That write is the one an unlock makes.
pub(super) async fn open_keys(
    transport: &impl http::Transport,
    auth: &http::AuthContext,
    api: &crate::http::Url<crate::http::ApiRoot>,
    passphrase: &ambre_core::Confidential<ambre_core::Passphrase>,
) -> Result<OpenedKeys, UnlockFailure> {
    let stored: http::MasterKeyResponse =
        http::get_json_auth_via(transport, &api.route("/keys/master"), auth)
            .await
            .map_err(UnlockFailure::Http)?;
    if stored.setup_owed() {
        return Err(UnlockFailure::SetupOwed);
    }
    let master_seed = open_stored_seed(&stored, passphrase).map_err(UnlockFailure::Auth)?;
    let me: http::AuthMeResponse = http::get_json_auth_via(transport, &api.route("/auth/me"), auth)
        .await
        .map_err(UnlockFailure::Http)?;
    if stored.xwing_pubkey.is_none() || stored.mldsa_pubkey.is_none() {
        // The unlock goes on when the store fails: the next one tries again.
        // Until then, nobody can invite the account (`SYNC-369`).
        if let Err(e) =
            register_post_quantum_keys(transport, auth, api, &master_seed, me.user_id).await
        {
            crate::log::warning!("Sync: the post-quantum keys were not registered: {e}");
        }
    }
    Ok(OpenedKeys { master_seed, me })
}

/// Registers the X-Wing key and the ML-DSA-65 key `master_seed` derives on
/// `account`, which holds neither (`SYNC-370`). The signing key signs the
/// account and the four keys, as a first key store does. The relay checks
/// the proof against the keys it holds (`SRV-428`).
async fn register_post_quantum_keys(
    transport: &impl http::Transport,
    auth: &http::AuthContext,
    api: &crate::http::Url<crate::http::ApiRoot>,
    master_seed: &MasterSeed,
    account: Id<User>,
) -> Result<(), http::HttpError> {
    let signing_key = master_seed.derive_signing_key();
    let signing_pubkey = ambre_core::FixedBytes::from_array(signing_key.verifying_key().to_bytes());
    let exchange_pubkey = crate::sharing::own_exchange_key(&master_seed.derive_exchange_key());
    let xwing_pubkey = master_seed.derive_xwing_key().public_key();
    let mldsa_pubkey = master_seed.derive_mldsa_key().public_key();
    let transcript = ambre_protocol::key_registration::registration_transcript(
        &account,
        ambre_protocol::key_registration::RegisteredKeys {
            signing: &signing_pubkey,
            exchange: &exchange_pubkey,
            xwing: &xwing_pubkey,
            mldsa: &mldsa_pubkey,
        },
    );
    let signature = ed25519_dalek::Signer::sign(&signing_key, transcript.as_bytes()).to_bytes();
    let body = http::StorePostQuantumKeysRequest {
        xwing_pubkey,
        mldsa_pubkey,
        signature: ambre_core::FixedBytes::from_array(signature),
    };
    let _: http::PostQuantumStoredResponse = http::send_json_auth_read_via(
        transport,
        http::Method::Put,
        &api.route("/keys/post-quantum"),
        &body,
        auth,
    )
    .await?;
    Ok(())
}
