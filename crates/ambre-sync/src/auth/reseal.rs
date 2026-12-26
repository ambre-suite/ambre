//! A passphrase change and a recovery both seal the seed again and store it
//! on the relay. A recovery then opens the session on the seed it stored
//! (`SYNC-293`).

use super::*;

impl SyncState {
    /// Hold the strength floor on a passphrase that will seal the Master Seed.
    /// A passphrase an offline guess finds seals nothing, so a weak one is
    /// refused with its weakness alone and `None` ends the caller. The relay
    /// learns neither the passphrase nor its estimate (`ZK-035`, `ZK-036`).
    pub(super) fn admit_new_passphrase(
        &self,
        passphrase: ambre_core::Confidential<ambre_core::Passphrase>,
    ) -> Option<ambre_crypto::strength::ChosenPassphrase> {
        ambre_crypto::strength::ChosenPassphrase::check(passphrase)
            .map_err(|weakness| {
                self.send_to_logic(LogicEvent::AuthError {
                    cause: AuthFailure::WeakPassphrase(weakness),
                });
            })
            .ok()
    }

    pub(crate) fn handle_change_passphrase(
        &mut self,
        id: Seq<Request>,
        current_passphrase: ambre_core::Confidential<ambre_core::Passphrase>,
        new_passphrase: ambre_core::Confidential<ambre_core::Passphrase>,
    ) {
        crate::log::info!("Sync: ChangePassphrase");
        // The new passphrase takes the floor before the current one is read,
        // so a weak choice costs no derivation and no request (`ZK-042`).
        let Some(new_passphrase) = self.admit_new_passphrase(new_passphrase) else {
            return;
        };
        let Some((auth, api)) = self.reseal_target() else {
            return;
        };
        self.spawn_reseal(id, RestEvent::PassphraseChanged, async move {
            let outcome = reseal_changed_passphrase(
                &http::Fetch,
                &auth,
                &api,
                &current_passphrase,
                &new_passphrase,
            )
            .await;
            // Both passphrases wipe their bytes here (H4). The user unlocks
            // under the new passphrase from now on.
            drop((current_passphrase, new_passphrase));
            outcome
        });
    }

    pub(crate) fn handle_recover_account(
        &mut self,
        id: Seq<Request>,
        recovery_words: Confidential<RecoveryWords>,
        new_passphrase: ambre_core::Confidential<ambre_core::Passphrase>,
    ) {
        crate::log::info!("Sync: RecoverAccount");
        // The new passphrase takes the floor before the recovery words are
        // read: the words rebuild the seed, which a weak passphrase would
        // then seal (`ZK-042`).
        let Some(new_passphrase) = self.admit_new_passphrase(new_passphrase) else {
            return;
        };
        // The words are read whole before any key is derived: a mistyped
        // word or a bad checksum ends the recovery here (`ZK-043`).
        let master_seed = match ambre_crypto::keys::MasterSeed::from_recovery_words(&recovery_words)
        {
            Ok(master_seed) => master_seed,
            Err(refusal) => {
                self.send_to_logic(LogicEvent::AuthError {
                    cause: AuthFailure::BadRecoveryWords(refusal),
                });
                return;
            }
        };
        // The words are spent: only the seed they spell goes on (H4).
        drop(recovery_words);
        let Some((auth, api)) = self.reseal_target() else {
            return;
        };
        self.spawn_recovery(id, auth, api, master_seed, new_passphrase);
    }

    /// Run the re-seal of a recovery, then open the session on the seed it
    /// stored (`SYNC-293`). A refusal answers as a re-seal refusal does.
    // Its whole body is a task spawned on the event loop of the browser, as
    // for `spawn_reseal`. `recover_session` holds its steps on host.
    #[cfg_attr(test, mutants::skip)]
    fn spawn_recovery(
        &self,
        id: Seq<Request>,
        auth: http::AuthContext,
        api: crate::http::Url<crate::http::ApiRoot>,
        master_seed: MasterSeed,
        new_passphrase: ambre_crypto::strength::ChosenPassphrase,
    ) {
        let Some(tx) = self.event_tx.clone() else {
            return;
        };
        let logic_tx = self.logic_tx.clone();
        crate::spawn(async move {
            let outcome =
                recover_session(&http::Fetch, &auth, &api, &master_seed, &new_passphrase).await;
            // The passphrase wipes its bytes here (H4). The seed moves into
            // the session, or drops with the refusal.
            drop(new_passphrase);
            let me = match outcome {
                Ok(me) => me,
                Err(failure) => {
                    let _ = logic_tx.send(reseal_refused(failure));
                    return;
                }
            };
            let tokens = match session_tokens(&auth.tokens) {
                Ok(tokens) => tokens,
                Err(failure) => {
                    let _ = logic_tx.send(*failure);
                    return;
                }
            };
            let _ = tx.send(SyncEvent::AccountRecovered {
                id,
                signing_key: master_seed.derive_signing_key(),
                exchange_key: master_seed.derive_exchange_key(),
                master_seed,
                tokens,
                user_id: me.user_id,
                display_name: me.display_name,
                email: me.email,
                address: me.address_reclaimed,
            });
        });
    }

    /// The session and the API root a re-seal writes to. With no relay, the
    /// worker answers the refusal itself and `None` ends the caller: nothing
    /// can take the re-seal.
    fn reseal_target(&self) -> Option<(http::AuthContext, crate::http::Url<crate::http::ApiRoot>)> {
        if self.event_tx.is_none() {
            self.send_to_logic(LogicEvent::AuthError {
                cause: AuthFailure::Api(ApiFailure::Local(ambre_core::LocalFailure::NoRelay)),
            });
            return None;
        }
        let api = crate::http::Url::<crate::http::ApiRoot>::of(self.url_scheme, &self.api_base);
        Some((self.auth_context(), api))
    }

    /// Run a re-seal, then answer request `id` with `done`, or with the
    /// refusal the re-seal met. A recovery and a passphrase change answer
    /// through this one path.
    // Its whole body is a task spawned on the event loop of the browser.
    // Only a relay reaches it, and no host test runs one, as for `crate::spawn`.
    #[cfg_attr(test, mutants::skip)]
    fn spawn_reseal(
        &self,
        id: Seq<Request>,
        done: RestEvent,
        reseal: impl std::future::Future<Output = Result<(), KeyWriteFailure>> + 'static,
    ) {
        let logic_tx = self.logic_tx.clone();
        crate::spawn(async move {
            let evt = match reseal.await {
                Ok(()) => LogicEvent::Rest {
                    id: Some(id),
                    evt: done,
                },
                Err(failure) => reseal_refused(failure),
            };
            let _ = logic_tx.send(evt);
        });
    }
}

/// The event a refused re-seal raises. A refusal of the worker or a stale
/// seal keeps its own kind (`SYNC-295`); a failed request reads as its
/// failure.
pub(super) fn reseal_refused(failure: KeyWriteFailure) -> LogicEvent {
    match failure {
        KeyWriteFailure::Auth(cause) => LogicEvent::AuthError { cause },
        KeyWriteFailure::Http(e) => auth_failed(e),
    }
}

/// Why a write of sealed keys did not land: a recovery's re-seal, or the
/// first store of a signed-in account.
pub(crate) enum KeyWriteFailure {
    /// The worker refused the step itself: foreign words, or a seal that
    /// failed.
    Auth(AuthFailure),
    /// A request to the relay failed.
    Http(http::HttpError),
}

/// Reads the sealed seed of the session's account and opens it under
/// `passphrase`. Answers the seed, and the salt that names its seal.
pub(crate) async fn open_account(
    transport: &impl http::Transport,
    auth: &http::AuthContext,
    api: &crate::http::Url<crate::http::ApiRoot>,
    passphrase: &ambre_core::Confidential<ambre_core::Passphrase>,
) -> Result<
    (
        MasterSeed,
        ambre_core::FixedBytes<ambre_core::MasterKeySalt>,
    ),
    KeyWriteFailure,
> {
    let stored: http::MasterKeyResponse =
        http::get_json_auth_via(transport, &api.route("/keys/master"), auth)
            .await
            .map_err(KeyWriteFailure::Http)?;
    let seed = open_stored_seed(&stored, passphrase).map_err(KeyWriteFailure::Auth)?;
    // The open above read the salt, so the stored material holds one.
    let Some(salt) = stored.master_key_salt else {
        return Err(KeyWriteFailure::Auth(AuthFailure::CorruptAccount));
    };
    Ok((seed, salt))
}

/// Open the Master Seed the relay stores under `passphrase`. The unlock reads
/// the seed through this one path, so a re-seal it cannot open fails a test
/// rather than a user (`SYNC-248`).
///
/// An error names its kind alone. Crypto detail would leak the shape of the
/// account to whatever renders it: an algorithm name, a key length, the cause
/// of a failed open. The worker logs the cause instead.
pub(super) fn open_stored_seed(
    stored: &http::MasterKeyResponse,
    passphrase: &ambre_core::Confidential<ambre_core::Passphrase>,
) -> Result<MasterSeed, AuthFailure> {
    let (Some(master_key_enc), Some(salt)) = (&stored.master_key_enc, &stored.master_key_salt)
    else {
        crate::log::warning!("Sync: master key without its salt");
        return Err(AuthFailure::CorruptAccount);
    };
    let user_key = ambre_crypto::passphrase::derive_user_key(passphrase, salt).map_err(|e| {
        crate::log::warning!("Sync: user-key derivation failed: {e}");
        AuthFailure::BadPassphrase
    })?;
    // The seed opens straight into its wrapper, so no bare copy of it is left
    // on this path (`ZK-019`).
    // The seal binds the salt and the signing key the relay names for the
    // account. So a seed served for another account does not open
    // (`ZK-047`). No seal without the version byte opens (audit `P59`).
    MasterSeed::open_from_storage(
        master_key_enc,
        &user_key,
        salt,
        stored.signing_pubkey.as_ref(),
    )
    .map_err(|e| match e {
        // Almost always the wrong passphrase; a tampered row reads the same.
        ambre_crypto::CryptoError::AeadFailed => {
            crate::log::warning!("Sync: master-seed AEAD open failed: {e}");
            AuthFailure::BadPassphrase
        }
        e => {
            crate::log::warning!("Sync: the stored master seed does not open: {e}");
            AuthFailure::CorruptAccount
        }
    })
}

/// Seal `master_seed` under `passphrase` and a fresh salt, as the relay
/// stores it. The setup and the recovery seal through this one path, and the
/// seed never leaves the worker in the clear (`SYNC-248`). Each step fails only
/// on a broken platform or a bug.
pub(crate) fn seal_seed(
    master_seed: &MasterSeed,
    passphrase: &ambre_crypto::strength::ChosenPassphrase,
) -> Result<SealedSeed, AuthFailure> {
    let mut salt = [0u8; 32];
    getrandom::fill(&mut salt).map_err(|e| {
        crate::log::warning!("Sync: no CSPRNG for the account salt: {e}");
        AuthFailure::SeedNotWrapped
    })?;
    let master_key_salt = ambre_core::FixedBytes::<ambre_core::MasterKeySalt>::from_array(salt);
    let sealing_key = ambre_crypto::passphrase::derive_sealing_key(passphrase, &master_key_salt)
        .map_err(|e| {
            crate::log::warning!("Sync: user-key derivation failed: {e}");
            AuthFailure::SeedNotWrapped
        })?;
    let master_key_enc = master_seed
        .wrap_for_storage(&sealing_key, &master_key_salt)
        .map_err(|e| {
            crate::log::warning!("Sync: master-seed wrap failed: {e}");
            AuthFailure::SeedNotWrapped
        })?;
    Ok(SealedSeed {
        master_key_enc,
        master_key_salt,
    })
}

/// Store the seed a recovery read back, sealed under the new passphrase.
///
/// The worker first reads the master material of the account. It refuses
/// words whose seed derives another signing key than the relay holds, before
/// any write. The re-seal moves no public key, so a foreign seed would leave
/// the account unopenable (`SYNC-249`). The one write carries the sealed seed,
/// its salt and the proof of the seed's signing key (`SYNC-248`, `SYNC-250`,
/// `SYNC-254`).
pub(super) async fn reseal_recovered_seed(
    transport: &impl http::Transport,
    auth: &http::AuthContext,
    api: &crate::http::Url<crate::http::ApiRoot>,
    master_seed: &MasterSeed,
    new_passphrase: &ambre_crypto::strength::ChosenPassphrase,
) -> Result<(), KeyWriteFailure> {
    let stored: http::MasterKeyResponse =
        http::get_json_auth_via(transport, &api.route("/keys/master"), auth)
            .await
            .map_err(KeyWriteFailure::Http)?;
    let own = ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array(
        master_seed.derive_signing_key().verifying_key().to_bytes(),
    );
    if stored.signing_pubkey.as_ref() != Some(&own) {
        return Err(KeyWriteFailure::Auth(AuthFailure::ForeignRecoveryWords));
    }
    // The proof names the seal it replaces. An account with no sealed seed
    // has none to replace, and the relay would refuse the write.
    let Some(replaces) = stored.master_key_salt else {
        crate::log::warning!("Sync: recovery of an account with no sealed seed");
        return Err(KeyWriteFailure::Auth(AuthFailure::CorruptAccount));
    };
    let sealed = seal_seed(master_seed, new_passphrase).map_err(KeyWriteFailure::Auth)?;
    send_rotation(
        transport,
        auth,
        api,
        prove_rotation(master_seed, replaces, sealed),
    )
    .await
}

/// Re-seal the seed a recovery read back, then read who the account is, so
/// the session opens on that seed (`SYNC-293`). The identity is read under
/// the pair the session holds: the re-seal moves no key, so the pair stays
/// valid.
pub(super) async fn recover_session(
    transport: &impl http::Transport,
    auth: &http::AuthContext,
    api: &crate::http::Url<crate::http::ApiRoot>,
    master_seed: &MasterSeed,
    new_passphrase: &ambre_crypto::strength::ChosenPassphrase,
) -> Result<http::AuthMeResponse, KeyWriteFailure> {
    reseal_recovered_seed(transport, auth, api, master_seed, new_passphrase).await?;
    http::get_json_auth_via(transport, &api.route("/auth/me"), auth)
        .await
        .map_err(KeyWriteFailure::Http)
}

/// Store the seed sealed under a new passphrase, in place of the seal under
/// the current one.
///
/// The worker reads the master material of the account and opens the seed
/// under `current`, as the unlock does. A passphrase that does not open it is
/// refused before any write (`SYNC-252`). The one write carries the seed
/// sealed under `new`, a fresh salt and the proof of the seed's signing key
/// (`SYNC-251`, `SYNC-253`, `SYNC-254`).
pub(super) async fn reseal_changed_passphrase(
    transport: &impl http::Transport,
    auth: &http::AuthContext,
    api: &crate::http::Url<crate::http::ApiRoot>,
    current: &ambre_core::Confidential<ambre_core::Passphrase>,
    new: &ambre_crypto::strength::ChosenPassphrase,
) -> Result<(), KeyWriteFailure> {
    let (master_seed, replaces) = open_account(transport, auth, api, current).await?;
    let sealed = seal_seed(&master_seed, new).map_err(KeyWriteFailure::Auth)?;
    send_rotation(
        transport,
        auth,
        api,
        prove_rotation(&master_seed, replaces, sealed),
    )
    .await
}

/// The re-seal of `sealed` in place of the seal salted `replaces`, signed by
/// the signing key of `master_seed` (`SYNC-254`). The relay writes it only
/// under that key, and only over that seal (`SRV-278`, `SRV-279`).
fn prove_rotation(
    master_seed: &MasterSeed,
    replaces: ambre_core::FixedBytes<ambre_core::MasterKeySalt>,
    sealed: SealedSeed,
) -> MasterRotation {
    let transcript = ambre_protocol::master_rotation::rotation_transcript(&replaces, &sealed);
    let signing_key = master_seed.derive_signing_key();
    let signature = ed25519_dalek::Signer::sign(&signing_key, transcript.as_bytes()).to_bytes();
    MasterRotation {
        sealed,
        replaces,
        signature: ambre_core::FixedBytes::from_array(signature),
    }
}

/// Send the one write of a re-seal.
///
/// A bare `CONFLICT` says the relay no longer holds the seal the proof
/// replaces: another device re-sealed it after the read (`SRV-279`). That
/// refusal is its own, so the view asks for a new try rather than showing an
/// HTTP failure (`SYNC-295`).
async fn send_rotation(
    transport: &impl http::Transport,
    auth: &http::AuthContext,
    api: &crate::http::Url<crate::http::ApiRoot>,
    rotation: MasterRotation,
) -> Result<(), KeyWriteFailure> {
    http::send_json_auth_via(
        transport,
        http::Method::Put,
        &api.route("/keys/master/rotate"),
        &rotation,
        auth,
    )
    .await
    .map_err(|e| {
        if e.is_conflict() {
            KeyWriteFailure::Auth(AuthFailure::StaleReseal)
        } else {
            KeyWriteFailure::Http(e)
        }
    })
}
