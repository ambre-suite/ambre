use super::*;

impl SyncState {
    // -- Session handlers ------------------------------------------------------

    /// Open the keys the relay stores for the signed-in account under
    /// `passphrase`. An unlock creates no key: an account that owes its keys
    /// hears that a setup is owed, and `SetUpKeys` alone creates them
    /// (`SYNC-270`, `SYNC-134`).
    pub(crate) fn handle_unlock(
        &mut self,
        id: Seq<Request>,
        passphrase: ambre_core::Confidential<ambre_core::Passphrase>,
    ) {
        crate::log::info!("Sync: Unlock");
        let Some(tx) = self.event_tx.clone() else {
            // No relay stores the keys, so there is nothing to open.
            drop(passphrase);
            self.send_to_logic(LogicEvent::AuthError {
                cause: AuthFailure::Api(ApiFailure::Local(ambre_core::LocalFailure::NoRelay)),
            });
            return;
        };
        let logic_tx = self.logic_tx.clone();
        let api = crate::http::Url::<crate::http::ApiRoot>::of(self.url_scheme, &self.api_base);
        let auth = self.auth_context();
        crate::spawn(async move {
            let outcome = open_keys(&http::Fetch, &auth, &api, &passphrase).await;
            // The passphrase wipes its bytes here (H4).
            drop(passphrase);
            match outcome {
                Ok(OpenedKeys { master_seed, me }) => {
                    let tokens = match session_tokens(&auth.tokens) {
                        Ok(tokens) => tokens,
                        Err(failure) => {
                            let _ = logic_tx.send(*failure);
                            return;
                        }
                    };
                    let _ = tx.send(SyncEvent::SessionReady {
                        id: Some(id),
                        user_id: me.user_id,
                        display_name: me.display_name,
                        email: me.email,
                        address: me.address_reclaimed,
                        signing_key: master_seed.derive_signing_key(),
                        exchange_key: master_seed.derive_exchange_key(),
                        master_seed,
                        tokens,
                        kept: crate::kept::Keeping::Under(crate::kept::DeviceKey::Fresh),
                    });
                }
                // The same answer as a request the relay refused for a setup
                // owed: the client shows the setup, never an error.
                Err(UnlockFailure::SetupOwed) => {
                    let _ = logic_tx.send(LogicEvent::SetupRequired);
                }
                Err(UnlockFailure::Auth(cause)) => {
                    let _ = logic_tx.send(LogicEvent::AuthError { cause });
                }
                Err(UnlockFailure::Http(e)) => {
                    let _ = logic_tx.send(auth_failed(e));
                }
            }
        });
    }

    /// Dev-only login: authenticate as `username` with keys derived
    /// deterministically from the username (no passphrase, no master-key
    /// round-trip). The server creates the user on the fly and is the sole gate
    /// (it rejects this unless `DEV_MODE` is set). Lets `?user=<name>` test
    /// multi-user behaviour on one machine; an edit survives a refresh because
    /// the same username always derives the same identity.
    /// `id` is `None` for the silent re-login, which no request asked for.
    /// Behind the `dev-login` feature, which no release build turns on
    /// (`ZK-045`).
    #[cfg(feature = "dev-login")]
    // The feature twin: the mutation run builds no feature, so it compiles
    // none of its mutants. `just test-native` runs it with the feature.
    #[cfg_attr(test, mutants::skip)]
    pub(crate) fn handle_dev_login(
        &mut self,
        id: Option<Seq<Request>>,
        username: ambre_core::Validated<ambre_core::DisplayName>,
    ) {
        crate::log::info!("Sync: DevLogin (username={username:?})");
        // Remember it so a WS auth rejection (close 4401) whose refresh also fails
        // can silently re-login with the same deterministic identity.
        self.dev_username = Some(username.clone());

        let logic_tx = self.logic_tx.clone();
        let api_base = self.api_base.clone();
        let url_scheme = self.url_scheme;
        let event_tx = self.event_tx.clone();

        // Deterministic seed: domain-separated BLAKE2b of the username. The same
        // username always yields the same keys, so a refresh re-derives the
        // identity with no server-side key storage.
        let master_seed = ambre_crypto::hash::dev_seed(&username);
        let signing_key = master_seed.derive_signing_key();
        let exchange_key = master_seed.derive_exchange_key();

        if let Some(tx) = event_tx {
            let signing_pub_key =
                ambre_core::FixedBytes::from_array(signing_key.verifying_key().to_bytes());
            let exchange_pub_key = crate::sharing::own_exchange_key(&exchange_key);
            let xwing_pub_key = master_seed.derive_xwing_key().public_key();
            let mldsa_pub_key = master_seed.derive_mldsa_key().public_key();
            crate::spawn(async move {
                let url = crate::http::Url::<crate::http::ApiRoot>::of(url_scheme, &api_base)
                    .route("/auth/dev/login");
                let body = http::DevLoginRequest {
                    username,
                    signing_pub_key,
                    exchange_pub_key,
                    xwing_pub_key,
                    mldsa_pub_key,
                };
                match http::post_json::<_, http::DevLoginResponse>(&url, &body).await {
                    Ok(resp) => {
                        let user_id = resp.user_id;
                        let _ = tx.send(SyncEvent::SessionReady {
                            id,
                            user_id,
                            display_name: resp.display_name,
                            email: ambre_core::Email::new(String::new()),
                            address: ambre_core::AddressStanding::Held,
                            master_seed,
                            signing_key,
                            exchange_key,
                            tokens: resp.tokens,
                            // The name derives the session again at the
                            // next boot, so the device keeps nothing.
                            kept: crate::kept::Keeping::Nothing,
                        });
                    }
                    Err(e) => {
                        let _ = logic_tx.send(auth_failed(e));
                    }
                }
            });
        } else {
            // Host-test / offline path: adopt the deterministic keys locally.
            self.hold_keys(master_seed, signing_key, exchange_key);
            self.open_websocket();
            // The user it announces is the one it holds, so an opened
            // document gets a session identity (`AUTHOR-002`).
            let user_id = *self.user_id.get_or_insert_with(Id::<User>::mint);
            self.send_to_logic(LogicEvent::Rest {
                id,
                evt: RestEvent::SessionReady {
                    user_id,
                    display_name: username,
                    email: ambre_core::Email::new(String::new()),
                },
            });
        }
    }

    /// A build without the `dev-login` feature holds no development sign-in
    /// (`ZK-045`). The command derives no key, sends nothing to the relay
    /// and keeps no name, whatever the relay says of its development mode.
    /// The refusal tells the page why no session follows.
    #[cfg(not(feature = "dev-login"))]
    pub(crate) fn handle_dev_login(
        &mut self,
        _id: Option<Seq<Request>>,
        _username: ambre_core::Validated<ambre_core::DisplayName>,
    ) {
        crate::log::warning!("Sync: DevLogin refused, this build holds no development sign-in");
        self.send_to_logic(LogicEvent::AuthError {
            cause: AuthFailure::NoDevSignIn,
        });
    }

    /// The name a development session signed in with, kept for the silent
    /// re-login after a failed refresh. `None` in a provider session.
    #[cfg(feature = "dev-login")]
    // The feature twin, skipped for the reason `handle_dev_login` gives.
    #[cfg_attr(test, mutants::skip)]
    pub(crate) fn dev_user(&self) -> Option<ambre_core::Validated<ambre_core::DisplayName>> {
        self.dev_username.clone()
    }

    /// A build without the `dev-login` feature holds no development name to
    /// sign in again with (`ZK-045`).
    #[cfg(not(feature = "dev-login"))]
    pub(crate) fn dev_user(&self) -> Option<ambre_core::Validated<ambre_core::DisplayName>> {
        None
    }

    /// Ask the relay for `provider`'s authorization address and hand it to
    /// the UI, which sends the browser there (`CHROME-095`). Unauthenticated:
    /// no session exists yet.
    pub(crate) fn handle_provider_sign_in(
        &mut self,
        id: Seq<Request>,
        provider: ambre_core::OidcProvider,
    ) {
        crate::log::info!("Sync: ProviderSignIn ({provider})");
        if self.event_tx.is_none() {
            self.send_to_logic(LogicEvent::AuthError {
                cause: AuthFailure::Api(ApiFailure::Local(ambre_core::LocalFailure::NoRelay)),
            });
            return;
        }
        let logic_tx = self.logic_tx.clone();
        let url = crate::http::Url::<crate::http::ApiRoot>::of(self.url_scheme, &self.api_base)
            .route(format!("/auth/{provider}/login"));
        crate::spawn(async move {
            let evt = match http::get_json::<http::ProviderLoginResponse>(&url).await {
                Ok(resp) => LogicEvent::Rest {
                    id: Some(id),
                    evt: RestEvent::ProviderAddress {
                        url: resp.url,
                        state: resp.state,
                    },
                },
                Err(message) => auth_failed(message),
            };
            let _ = logic_tx.send(evt);
        });
    }

    /// Exchange a provider return for a session, then ask whether the account
    /// holds its keys. The tokens travel to [`handle_sync_event`] and stop
    /// there: the UI hears who signed in, never with what (`CHROME-096`).
    ///
    /// [`handle_sync_event`]: Self::handle_sync_event
    pub(crate) fn handle_provider_return(
        &mut self,
        id: Seq<Request>,
        provider: ambre_core::OidcProvider,
        code: ambre_core::Credential<ambre_core::OidcCode>,
        state: ambre_core::Credential<ambre_core::OidcState>,
    ) {
        crate::log::info!("Sync: ProviderReturn ({provider})");
        let Some(tx) = self.event_tx.clone() else {
            self.send_to_logic(LogicEvent::AuthError {
                cause: AuthFailure::Api(ApiFailure::Local(ambre_core::LocalFailure::NoRelay)),
            });
            return;
        };
        let logic_tx = self.logic_tx.clone();
        let api_base = self.api_base.clone();
        let url_scheme = self.url_scheme;
        crate::spawn(async move {
            let url = crate::http::Url::<crate::http::ApiRoot>::of(url_scheme, &api_base)
                .route(format!("/auth/{provider}/callback"));
            let body = http::ProviderCallbackRequest { code, state };
            let resp = match http::post_json::<_, http::ProviderCallbackWire>(&url, &body)
                .await
                .map(http::ProviderCallbackResponse::from)
            {
                Ok(resp) => resp,
                Err(message) => {
                    let _ = logic_tx.send(auth_failed(message));
                    return;
                }
            };
            // A context of its own: the worker's store takes the tokens only
            // once the whole sign-in has succeeded.
            let auth = http::AuthContext {
                api_base: api_base.clone(),
                url_scheme,
                tokens: Rc::new(RefCell::new(Some(resp.tokens))),
                renewing: Rc::new(futures_util::lock::Mutex::new(())),
                renewed: None,
                kept: None,
            };
            let keys_url = crate::http::Url::<crate::http::ApiRoot>::of(url_scheme, &api_base)
                .route("/keys/master");
            let keys = match http::get_json_auth::<http::MasterKeyResponse>(&keys_url, auth.clone())
                .await
            {
                Ok(keys) => keys,
                Err(message) => {
                    let _ = logic_tx.send(auth_failed(message));
                    return;
                }
            };
            let Some(tokens) = auth.tokens.borrow_mut().take() else {
                return;
            };
            let _ = tx.send(SyncEvent::ProviderSignedIn {
                id,
                user_id: resp.user_id,
                display_name: resp.display_name,
                email: resp.email,
                keys_stored: ambre_bus::KeySetup::from_bool(!keys.setup_owed()),
                tokens,
            });
        });
    }

    /// Set up the keys of the account this session signed in with the
    /// provider (`CHROME-098`). The floor runs first. A new seed is sealed
    /// under the passphrase and stored on that account. The worker then
    /// answers the recovery words, and the session opens (`SYNC-255`).
    ///
    /// A store the relay refuses because the account holds keys already
    /// answers with those keys, when the passphrase opens them (`SYNC-296`).
    pub(crate) fn handle_set_up_keys(
        &mut self,
        id: Seq<Request>,
        passphrase: ambre_core::Confidential<ambre_core::Passphrase>,
    ) {
        crate::log::info!("Sync: SetUpKeys");
        // A clone shares the one wiping value: it opens the keys a store
        // found stored already, and nothing else.
        let typed = passphrase.clone();
        let Some(passphrase) = self.admit_new_passphrase(passphrase) else {
            return;
        };
        let (Some(tx), Some(account)) = (self.event_tx.clone(), self.user_id) else {
            // No relay holds the account, or no sign-in named it, so nothing
            // can take the keys.
            let cause = if self.event_tx.is_none() {
                ambre_core::LocalFailure::NoRelay
            } else {
                ambre_core::LocalFailure::NotSignedIn
            };
            self.send_to_logic(LogicEvent::AuthError {
                cause: AuthFailure::Api(ApiFailure::Local(cause)),
            });
            return;
        };
        let logic_tx = self.logic_tx.clone();
        let api = crate::http::Url::<crate::http::ApiRoot>::of(self.url_scheme, &self.api_base);
        let auth = self.auth_context();
        crate::spawn(async move {
            let new_keys = NewKeys {
                account,
                master_seed: MasterSeed::generate(),
                passphrase: &passphrase,
                typed: &typed,
            };
            let outcome = store_new_keys(&http::Fetch, &auth, &api, new_keys).await;
            // The passphrase wipes its bytes here (H4).
            drop((passphrase, typed));
            match outcome {
                Ok(StoredKeys {
                    master_seed,
                    tokens,
                    me,
                }) => {
                    let _ = tx.send(SyncEvent::KeysSetUp {
                        id,
                        recovery_words: master_seed.recovery_words(),
                        signing_key: master_seed.derive_signing_key(),
                        exchange_key: master_seed.derive_exchange_key(),
                        master_seed,
                        tokens,
                        user_id: me.user_id,
                        display_name: me.display_name,
                        email: me.email,
                        address: me.address_reclaimed,
                    });
                }
                Err(KeyWriteFailure::Auth(cause)) => {
                    let _ = logic_tx.send(LogicEvent::AuthError { cause });
                }
                Err(KeyWriteFailure::Http(e)) => {
                    let _ = logic_tx.send(auth_failed(e));
                }
            }
        });
    }

    /// Tear down the session (WebSocket, document sessions, keys). The
    /// `LoggedOut` response -- when there is a request to answer -- is sent by the
    /// caller (`Shutdown` performs the teardown without replying).
    pub(crate) fn handle_logout(&mut self) {
        // The handlers are detached before the close, since the closures drop
        // just below. The close event fires later, and a dropped closure
        // throws in the worker.
        if let Some(ws) = self.ws.take() {
            ws.set_onmessage(None);
            ws.set_onclose(None);
            ws.set_onerror(None);
            ws.set_onopen(None);
            let _ = ws.close();
        }
        self.mock_ws_tx = None;
        self._onmessage = None;
        self._onclose = None;
        self._onerror = None;
        self._onopen = None;
        self._reconnect_timer = None;
        self.lifecycle.reset();
        // The sign-out closed the link itself, and the page reloads home: a
        // drop reported after it reaches no Logic thread (`SYNC-066`,
        // `SYNC-337`).
        self.relay_link = Some(ambre_core::LinkState::Disconnected);
        // A call of the session ends with it, and the call worker drops its
        // keys (`CALL-029`).
        self.end_call();
        self.forget_session();
        self.master_seed = None;
        self.signing_key = None;
        self.exchange_key = None;
        self.member_keys = None;
        self.xwing_key = None;
        *self.tokens.borrow_mut() = None;
        self.renewal.cancel();
        // The event queue is the generation of the session. Each task the
        // session spawned holds a sender of the queue that ends here. What
        // it answers after the sign-out lands nowhere, so no document key
        // comes back (`SYNC-281`, audit `W204`).
        if self.event_tx.is_some() {
            let (tx, rx) = ambre_bus::conduit::unbounded();
            self.event_tx = Some(tx);
            self.next_events = Some(rx);
        }
        crate::log::info!("Sync: logged out, all keys zeroized");
    }

    /// Drops every map that holds something of the session. That is the
    /// document keys, the roots and pins it vouched, and the plaintext deltas
    /// buffered before an open. It is the logs, footings and names too
    /// (`SYNC-275`, audit `W204`). A sign-in that follows starts from none.
    fn forget_session(&mut self) {
        self.user_id = None;
        self.profile = None;
        self.forget_kept_profile();
        self.setup_owed = KeySetupDebt::Settled;
        self.documents.clear();
        self.doc_metadata.clear();
        self.log_footings.clear();
        self.shown_identities.clear();
        self.kept_logs.clear();
        self.kept_chains.clear();
        self.session_nonces.clear();
        self.light.clear();
        self.self_join_logs.clear();
        self.channel_metas.clear();
        self.listed_channels.clear();
        self.listing_metas.clear();
        self.listed_keys.clear();
        self.walked_writers.clear();
        self.catalogue_pins.clear();
        self.creating_public.clear();
        self.space_rotations.clear();
        self.new_spaces.clear();
        self.held_creations.clear();
        self.roster_logs.clear();
        #[cfg(not(target_arch = "wasm32"))]
        self.roster_asks.clear();
        self.pending_opens.clear();
        self.censuses.clear();
        self.census_docs.clear();
        self.census_signals.borrow_mut().clear();
        self.pinned_inviters.clear();
        self.account_pins = Default::default();
        self.murmure_roots.clear();
        self.typed_opens.clear();
        self.pending_pre_session_updates.clear();
        self.opening.clear();
        self.held_outbox.borrow_mut().clear();
        self.replay_stops.clear();
        self.replay_asks.borrow_mut().clear();
        self.owed_cursors = crate::cursors::OwedCursors::default();
        #[cfg(feature = "dev-login")]
        {
            self.dev_username = None;
        }
    }

    /// A sign-out the user asked for. The session ends on the worker at once.
    /// The record is then erased under its lock, and the relay revokes its
    /// refresh token (`SYNC-177`). Only then does `LoggedOut` answer. The
    /// page reloads on that answer, so the erase has landed first (`SRV-409`,
    /// audit `W419`). A failed revocation still signs out: the keys are gone
    /// already, and the token expires on its own.
    pub(crate) fn handle_sign_out(&mut self, id: Seq<Request>) {
        // The kept session goes first, so a reload during the revocation
        // finds nothing to resume (`SRV-324`).
        let vault = self.kept.vault.clone();
        self.erase_kept();
        let held = self.tokens.borrow_mut().take();
        let device = self.push_device.take();
        self.handle_logout();
        if self.event_tx.is_none() {
            // No event loop runs the worker, so nothing renews and the erase
            // above already landed.
            self.send_to_logic(LogicEvent::Rest {
                id: Some(id),
                evt: RestEvent::LoggedOut,
            });
            return;
        }
        // A context of its own, so a sign-in that follows at once starts
        // from an empty store.
        let auth = held.map(|tokens| http::AuthContext {
            api_base: self.api_base.clone(),
            url_scheme: self.url_scheme,
            tokens: Rc::new(RefCell::new(Some(tokens))),
            renewing: Rc::new(futures_util::lock::Mutex::new(())),
            renewed: None,
            kept: None,
        });
        let device = device.map(|device| {
            let base = http::Url::<http::ApiRoot>::of(self.url_scheme, &self.api_base);
            (base, device)
        });
        crate::spawn(finish_sign_out(
            vault,
            auth,
            device,
            self.logic_tx.clone(),
            id,
        ));
    }
}

/// The end of a sign-out: the erase under the lock of the record, the
/// removal of this device's push subscription, the revocation, then
/// `LoggedOut`. The removal goes before the revocation, which voids the
/// tokens it presents (`PUSH-023`). A renewal in flight in any tab writes its
/// token before the erase, never after it (`SRV-409`, audit `W626`).
pub(crate) async fn finish_sign_out(
    vault: crate::kept::Vault,
    auth: Option<http::AuthContext>,
    device: Option<(
        http::Url<http::ApiRoot>,
        ambre_core::id::Id<ambre_core::id::PushSubscription>,
    )>,
    logic_tx: LogicSink,
    id: Seq<Request>,
) {
    vault.erase_under_lock().await;
    if let (Some(auth), Some((base, device))) = (&auth, device) {
        crate::push::unsubscribe_device(&http::Fetch, &base, device, auth).await;
    }
    if let Some(auth) = auth
        && let Err(e) = auth.revoke().await
    {
        crate::log::warning!("Sync: the refresh token was not revoked: {e}");
    }
    let _ = logic_tx.send(LogicEvent::Rest {
        id: Some(id),
        evt: RestEvent::LoggedOut,
    });
}

/// The token pair an unlock announces once `/auth/me` answered. That request
/// presented the access token, so only a sign-out during the await empties
/// the store. The unlock then fails and announces no session: an empty token
/// is no bearer.
pub(super) fn session_tokens(store: &http::TokenStore) -> Result<http::TokenPair, Box<LogicEvent>> {
    store.borrow().as_ref().cloned().ok_or_else(|| {
        Box::new(LogicEvent::AuthError {
            cause: AuthFailure::SessionEnded,
        })
    })
}
