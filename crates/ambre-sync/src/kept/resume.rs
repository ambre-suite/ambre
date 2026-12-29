//! Every renewal of a kept session runs under the lock of its record
//! (`SRV-330`). At boot the worker renews the kept refresh token, then reads
//! the account answer, and retries a failure short of a refusal (`SRV-329`,
//! `SRV-331`). This file reaches no browser storage: the vault does.

use super::*;

/// The delay before the first retry of a resume that failed short of a
/// refusal, doubled at each failure (`ambre-spec-budgets.md` section 8).
const RESUME_RETRY_BASE: TimeSpan<Ms> = TimeSpan::<Ms>::new(1_000);

/// The failures in a row a resume retries. One more leaves the page on the
/// sign-in screen, with the record kept for the next boot
/// (`ambre-spec-budgets.md` section 8, `SRV-331`).
const RESUME_RETRY_LIMIT: Count<Failures> = Count::new(5);

/// Whether a refused renewal ends the refresh token for good. The relay
/// answers `401` alone for a token it no longer honours: revoked, expired or
/// claimed already (`SRV-009`). A rate limit, another refusal, a fault of
/// the relay and a network failure say nothing of the token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    /// The token opens nothing any more.
    Final,
    /// The same token may still renew later.
    Transient,
}

impl Verdict {
    /// The verdict a failed renewal `e` carries (`SRV-326`, `SRV-331`).
    fn of(e: &HttpError) -> Self {
        match e.failure() {
            ApiFailure::Relay { status, .. } if status == HttpStatus::new(401) => Self::Final,
            _ => Self::Transient,
        }
    }
}

/// What one renewal under the lock of the record came to.
enum Rotation {
    /// The relay renewed the token into `tokens`. `kept` is the record the
    /// renewal read and wrote again, `None` when the device keeps no record
    /// of the session.
    Renewed {
        tokens: http::TokenPair,
        kept: Option<Kept>,
    },
    /// The device keeps no record, and the caller holds no token: nothing
    /// was sent.
    Absent,
    /// The record does not open, or opens as no session. It was erased.
    Unreadable,
    /// The relay refused the token for good. A record that held it was
    /// erased.
    Refused(HttpError),
    /// The relay did not renew the token, and may later.
    Failed(HttpError),
}

/// Renews the session the record keeps, under the lock of the record that
/// every tab of the origin shares (`SRV-330`).
///
/// The renewal re-reads the record under the lock. It sends the refresh
/// token of the record when the record holds a session of `owner`, or of
/// anyone when `owner` is `None`. Another tab may have renewed the one
/// `held` names. It then
/// writes the next token before the lock is released (`SRV-327`). Without
/// such a record, the renewal sends `held` and writes nothing, so a record
/// another tab erased or replaced stays as that tab left it.
async fn rotate_under(
    transport: &impl http::Transport,
    api: &http::Url<http::ApiRoot>,
    vault: &Vault,
    owner: Option<Id<User>>,
    held: Option<http::Credential<http::RefreshToken>>,
) -> Rotation {
    vault
        .exclusive(async {
            let read = match vault.load().await {
                Loaded::Absent => None,
                Loaded::Unopened => Some(None),
                Loaded::Opened(record) => Some(decode(&record)),
            };
            let (mine, unreadable) = match read {
                None => (None, false),
                Some(None) => (None, true),
                Some(Some(kept)) if owner.is_none_or(|owner| owner == kept.user_id) => {
                    (Some(kept), false)
                }
                Some(Some(_)) => (None, false),
            };
            let sent = match (&mine, held) {
                (Some(kept), _) => kept.refresh_token.clone(),
                (None, Some(held)) => held,
                (None, None) if unreadable => {
                    vault.erase_now().await;
                    return Rotation::Unreadable;
                }
                (None, None) => return Rotation::Absent,
            };
            match http::redeem_via(transport, api, &sent).await {
                Ok(tokens) => {
                    if let Some(kept) = &mine {
                        match encode(
                            kept.user_id,
                            &kept.profile,
                            tokens.refresh_token(),
                            &kept.master_seed,
                        ) {
                            Some(plaintext) => vault.put(plaintext).await,
                            None => {
                                crate::log::warning!("Sync: the renewed session did not encode");
                            }
                        }
                    }
                    Rotation::Renewed { tokens, kept: mine }
                }
                Err(e) if Verdict::of(&e) == Verdict::Final => {
                    if mine.is_some() {
                        vault.erase_now().await;
                    }
                    Rotation::Refused(e)
                }
                Err(e) => Rotation::Failed(e),
            }
        })
        .await
}

/// The record of a running session, as a renewal reaches it.
#[derive(Clone)]
pub(crate) struct KeptLink {
    pub(super) vault: Vault,
    pub(super) user_id: Id<User>,
}

impl KeptLink {
    /// Renews the session through `transport` to the relay at `api`, under
    /// the lock of the record (`SRV-330`). `held` is the refresh token the
    /// session holds in memory. It is sent only when the record holds no
    /// session of this account.
    pub(crate) async fn rotate_via(
        &self,
        transport: &impl http::Transport,
        api: &http::Url<http::ApiRoot>,
        held: http::Credential<http::RefreshToken>,
    ) -> Result<http::TokenPair, HttpError> {
        match rotate_under(transport, api, &self.vault, Some(self.user_id), Some(held)).await {
            Rotation::Renewed { tokens, .. } => Ok(tokens),
            Rotation::Refused(e) | Rotation::Failed(e) => Err(e),
            // A held token is always sent, so neither is reached.
            Rotation::Absent | Rotation::Unreadable => {
                Err(HttpError::Local(LocalFailure::NotSignedIn))
            }
        }
    }
}

/// What the boot of a page found of a kept session.
#[cfg_attr(
    all(not(target_arch = "wasm32"), not(test)),
    expect(dead_code, reason = "only the worker resumes a kept session")
)]
pub(crate) enum Resumed {
    /// The device keeps no record.
    Absent,
    /// The record does not open, or opens as no session. It was erased.
    Unreadable,
    /// The relay refused the kept refresh token for good. The record was
    /// erased. The code of the refusal says how the session ended.
    Refused(HttpError),
    /// The relay did not answer, or failed, past the last retry. The record
    /// stays for a later boot.
    Unreachable,
    /// The relay renewed the kept refresh token into `tokens`, and `me` is
    /// its account answer.
    Ready {
        kept: Kept,
        tokens: http::TokenPair,
        me: http::AuthMeResponse,
    },
}

/// Resumes the session the record of `vault` keeps, through `transport` to
/// the relay at `api` (`SRV-323`, `SRV-326`, `SRV-329`, `SRV-331`).
///
/// The kept refresh token is the one credential the renewal sends. The
/// access token it brings then reads the account answer, so the session
/// learns whether a provider sign-in reclaimed its address. A failure short
/// of a refusal waits through `pause`, then tries again, up to the limit.
#[cfg_attr(
    all(not(target_arch = "wasm32"), not(test)),
    expect(dead_code, reason = "only the worker resumes a kept session")
)]
pub(crate) async fn resume_via<F: Future<Output = ()>>(
    transport: &impl http::Transport,
    api: &http::Url<http::ApiRoot>,
    vault: &Vault,
    pause: impl Fn(TimeSpan<Ms>) -> F,
) -> Resumed {
    let mut failures = Count::<Failures>::new(0);
    let (kept, tokens) = loop {
        match rotate_under(transport, api, vault, None, None).await {
            Rotation::Renewed {
                tokens,
                kept: Some(kept),
            } => break (kept, tokens),
            Rotation::Renewed { kept: None, .. } | Rotation::Absent => return Resumed::Absent,
            Rotation::Unreadable => return Resumed::Unreadable,
            Rotation::Refused(e) => return Resumed::Refused(e),
            Rotation::Failed(e) if failures < RESUME_RETRY_LIMIT => {
                crate::log::warning!("Sync: the kept session did not renew, retrying: {e}");
                pause(RESUME_RETRY_BASE.doubled(failures)).await;
                failures = failures.incremented();
            }
            Rotation::Failed(_) => return Resumed::Unreachable,
        }
    };
    let url = api.route("/auth/me");
    let me = loop {
        match http::get_json_bearer_via::<http::AuthMeResponse>(
            transport,
            &url,
            tokens.access_token(),
        )
        .await
        {
            Ok(me) => break me,
            Err(e) if failures < RESUME_RETRY_LIMIT => {
                crate::log::warning!("Sync: the account answer did not read, retrying: {e}");
                pause(RESUME_RETRY_BASE.doubled(failures)).await;
                failures = failures.incremented();
            }
            // The record already holds the renewed token, so a later boot
            // resumes from it.
            Err(_) => return Resumed::Unreachable,
        }
    };
    if me.user_id != kept.user_id {
        // The relay answers for another account than the record names: the
        // record opens no session of its own.
        vault.exclusive(vault.erase_now()).await;
        return Resumed::Unreadable;
    }
    Resumed::Ready { kept, tokens, me }
}

/// The event a resumed session answers: the session of `kept`, under the
/// renewed `tokens`, as the account answer `me` names the person. The record
/// holds it already, so the worker writes nothing more.
#[cfg_attr(
    all(not(target_arch = "wasm32"), not(test)),
    expect(dead_code, reason = "only the worker resumes a kept session")
)]
pub(super) fn resumed_session(
    id: Seq<Request>,
    kept: Kept,
    tokens: http::TokenPair,
    me: http::AuthMeResponse,
) -> SyncEvent {
    SyncEvent::SessionReady {
        id: Some(id),
        user_id: kept.user_id,
        display_name: me.display_name,
        email: me.email,
        // The same flag a sign-in reads, so the launcher names a reclaim
        // after a reload too (`SRV-329`, `CHROME-146`).
        address: me.address_reclaimed,
        signing_key: kept.master_seed.derive_signing_key(),
        exchange_key: kept.master_seed.derive_exchange_key(),
        master_seed: kept.master_seed,
        tokens,
        kept: Keeping::Current,
    }
}

impl SyncState {
    /// A session is ready to run: keeps it as `keeping` says.
    pub(crate) fn adopt_kept(&mut self, keeping: Keeping, profile: KeptProfile) {
        self.profile = Some(profile.clone());
        match keeping {
            Keeping::Nothing => {}
            Keeping::Current => self.kept.profile = Some(profile),
            Keeping::Under(key) => {
                self.kept.profile = Some(profile);
                self.keep_session(key);
            }
        }
    }

    /// The record a renewal of the running session reads and writes, or
    /// `None` when the device keeps no session (`SRV-330`).
    pub(crate) fn kept_link(&self) -> Option<KeptLink> {
        self.kept.profile.as_ref()?;
        Some(KeptLink {
            vault: self.kept.vault.clone(),
            user_id: self.user_id?,
        })
    }

    /// Seals and stores what the session holds now, under `key`. A session
    /// with no profile, no seed or no pair keeps nothing.
    fn keep_session(&self, key: DeviceKey) {
        let (Some(profile), Some(user_id), Some(seed)) =
            (&self.kept.profile, self.user_id, self.master_seed.as_ref())
        else {
            return;
        };
        let Some(refresh_token) = self
            .tokens
            .borrow()
            .as_ref()
            .map(|t| t.refresh_token().clone())
        else {
            return;
        };
        match encode(user_id, profile, &refresh_token, seed) {
            Some(plaintext) => self.kept.vault.keep(plaintext, key),
            None => crate::log::warning!("Sync: the session did not encode, nothing kept"),
        }
    }

    /// Erases the kept session (`SRV-324`). The record and its key go
    /// together, so nothing left on the device opens.
    pub(crate) fn erase_kept(&mut self) {
        self.kept.profile = None;
        self.kept.vault.erase();
    }

    /// Forgets who the kept session is for, and keeps the record. A teardown
    /// that is no sign-out ends the session in memory alone.
    pub(crate) fn forget_kept_profile(&mut self) {
        self.kept.profile = None;
    }

    /// The page booted with no other sign-in: resumes the session the device
    /// keeps (`SRV-323`). A ready session answers `SessionReady`. Anything
    /// else answers the event [`Resumed::unresumed`] names, and the page says
    /// why it shows the sign-in screen (`SRV-326`, `SRV-331`).
    pub(crate) fn handle_resume(&mut self, id: Seq<Request>) {
        crate::log::info!("Sync: ResumeSession");
        #[cfg(target_arch = "wasm32")]
        if let (Some(tx), Vault::Web(_)) = (self.event_tx.clone(), &self.kept.vault) {
            use http::Transport as _;

            let vault = self.kept.vault.clone();
            let logic_tx = self.logic_tx.clone();
            let api = http::Url::<http::ApiRoot>::of(self.url_scheme, &self.api_base);
            crate::spawn(async move {
                let pause = |span| async move { http::Fetch.elapse(span).await };
                let resumed = resume_via(&http::Fetch, &api, &vault, pause).await;
                if let Some(evt) = resumed.unresumed() {
                    let _ = logic_tx.send(LogicEvent::Rest { id: Some(id), evt });
                } else if let Resumed::Ready { kept, tokens, me } = resumed {
                    let _ = tx.send(resumed_session(id, kept, tokens, me));
                }
            });
            return;
        }
        // No relay, or no device store: nothing resumes.
        self.reply(id, RestEvent::NoKeptSession);
    }
}

impl Resumed {
    /// The event the page reads for a resume that opened no session, or
    /// `None` for a ready one. An absent or unreadable record is no session
    /// at all. A refusal ended the session on this device (`CHROME-561`). Its
    /// code says when the user ended it (`SYNC-384`) or deleted the account
    /// (`SYNC-388`). A relay out
    /// of reach keeps it (`CHROME-562`).
    #[cfg_attr(
        all(not(target_arch = "wasm32"), not(test)),
        expect(dead_code, reason = "only the worker resumes a kept session")
    )]
    pub(crate) fn unresumed(&self) -> Option<RestEvent> {
        match self {
            Self::Absent | Self::Unreadable => Some(RestEvent::NoKeptSession),
            Self::Refused(e) => Some(match e.code() {
                Some(ambre_core::RefusalCode::SessionEnded) => RestEvent::SessionEnded,
                Some(ambre_core::RefusalCode::AccountDeleted) => RestEvent::AccountDeleted,
                _ => RestEvent::KeptSessionEnded,
            }),
            Self::Unreachable => Some(RestEvent::KeptSessionUnreachable),
            Self::Ready { .. } => None,
        }
    }
}
