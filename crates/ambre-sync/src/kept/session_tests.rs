use std::cell::Cell;

use super::*;
use crate::http::scripted::{Scripted, renewed};
use crate::http::{Credential, HttpBody, Incoming, Outgoing, TokenPair, TransportError};
use ambre_core::Payload;

fn profile(name: &str) -> KeptProfile {
    KeptProfile {
        display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse(name).unwrap(),
        email: format!("{name}@example.org").into(),
    }
}

fn pair(access: &str, refresh: &str) -> TokenPair {
    TokenPair::new(
        Credential::new(access.to_owned()),
        Credential::new(refresh.to_owned()),
        ambre_core::TimeSpan::<ambre_core::Sec>::new(900),
    )
}

fn api() -> http::Url<http::ApiRoot> {
    http::Url::<http::ApiRoot>::of(
        http::UrlScheme::Https,
        &http::Url::<http::RelayHost>::new("relay.test".to_owned()),
    )
}

/// The record of `user`, named `name`, under `seed`, holding `refresh`.
fn record_of(user: Id<User>, name: &str, refresh: &str, seed: [u8; 32]) -> Confidential<Plaintext> {
    encode(
        user,
        &profile(name),
        &Credential::new(refresh.to_owned()),
        &MasterSeed::from_array(seed),
    )
    .unwrap()
}

/// A memory vault that keeps the record of `user` holding `refresh`.
fn vault_with(user: Id<User>, refresh: &str) -> (Vault, Rc<MemoryShared>) {
    let shared = Rc::new(MemoryShared::default());
    shared.vault.borrow_mut().record = Some(record_of(user, "Ada", refresh, [7; 32]));
    (Vault::Memory(Rc::clone(&shared)), shared)
}

/// The refresh token the vault keeps, if any.
fn kept_token(shared: &MemoryShared) -> Option<String> {
    let kept = shared.vault.borrow().kept()?;
    ["refresh-1", "refresh-2", "refresh-3"]
        .into_iter()
        .find(|t| {
            kept.refresh_token
                .matches(&Credential::new((*t).to_owned()))
        })
        .map(str::to_owned)
}

fn signing_key_of(seed: &MasterSeed) -> [u8; 32] {
    seed.derive_signing_key().verifying_key().to_bytes()
}

/// The account answer of `user`, with its reclaim flag when `reclaimed`
/// is set.
fn me(user: Id<User>, reclaimed: Option<bool>) -> serde_json::Value {
    let mut answer = serde_json::json!({
        "user_id": user.to_string(),
        "display_name": "Ada",
        "email": "ada@example.org",
    });
    if let Some(reclaimed) = reclaimed {
        answer["address_reclaimed"] = serde_json::Value::Bool(reclaimed);
    }
    answer
}

/// The refresh token the body of a renewal `request` carries.
fn sent_token(request: &Outgoing) -> String {
    let body = request.body.as_ref().map(|(_, b)| b.as_bytes().to_vec());
    let body: serde_json::Value = serde_json::from_slice(&body.unwrap()).unwrap();
    body["refresh_token"].as_str().unwrap().to_owned()
}

/// The delays a pause was asked for, in milliseconds, oldest first.
type Waited = Rc<RefCell<Vec<u64>>>;

/// A pause that records each delay it was asked for, and waits none. A retry
/// with no limit would never end over it, so it stops the test at sixteen.
fn recorder() -> (Waited, impl Fn(TimeSpan<Ms>) -> std::future::Ready<()>) {
    let waited = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::clone(&waited);
    (waited, move |span: TimeSpan<Ms>| {
        assert!(log.borrow().len() < 16, "the retries have no limit");
        log.borrow_mut().push(span.get());
        std::future::ready(())
    })
}

/// `SRV-323`: a kept record opens as the same person, the same refresh
/// token and the same seed. A record of no known form opens nothing.
#[test]
fn a_kept_record_opens_as_the_same_person_token_and_seed() {
    let user = Id::<User>::mint();
    let kept = decode(&record_of(user, "Ada", "refresh-1", [7; 32])).unwrap();
    assert_eq!(kept.user_id, user);
    assert_eq!(kept.profile.display_name.as_str(), "Ada");
    assert!(
        kept.refresh_token
            .matches(&Credential::new("refresh-1".to_owned()))
    );
    assert_eq!(
        signing_key_of(&kept.master_seed),
        signing_key_of(&MasterSeed::from_array([7; 32]))
    );
    assert!(decode(&Confidential::<Plaintext>::new(vec![9; 40])).is_none());
}

/// `SRV-323`, `SRV-327`: the relay renews the kept refresh token, and the
/// session resumes under the kept seed with the new pair. The renewal
/// carries the kept token alone, and the record keeps the next one.
#[tokio::test]
async fn a_kept_session_resumes_with_the_renewed_pair() {
    let user = Id::<User>::mint();
    let (vault, shared) = vault_with(user, "refresh-1");
    let transport = Scripted::new([Ok((200, renewed("access-2"))), Ok((200, me(user, None)))]);
    let (waited, pause) = recorder();
    let Resumed::Ready { kept, tokens, .. } = resume_via(&transport, &api(), &vault, pause).await
    else {
        panic!("the session did not resume");
    };
    assert_eq!(
        signing_key_of(&kept.master_seed),
        signing_key_of(&MasterSeed::from_array([7; 32]))
    );
    assert!(
        tokens
            .refresh_token()
            .matches(&Credential::new("refresh-2".to_owned()))
    );
    assert_eq!(kept_token(&shared).as_deref(), Some("refresh-2"));
    assert!(waited.borrow().is_empty());
    let sent = transport.sent.borrow();
    assert_eq!(sent[0].url.reveal(), "https://relay.test/api/auth/refresh");
    assert!(sent[0].bearer.is_none(), "no access token at boot");
    assert_eq!(sent_token(&sent[0]), "refresh-1");
}

/// `SRV-329`: a resumed session reads the account answer under the
/// renewed access token. `SRV-332`: it carries the reclaim flag into the
/// session event, as a sign-in does. The worker then tells the reclaim
/// after the session.
#[tokio::test]
async fn a_resumed_session_reads_the_reclaim_of_its_address() {
    for (flag, standing) in [
        (Some(true), ambre_core::AddressStanding::Reclaimed),
        (Some(false), ambre_core::AddressStanding::Held),
        (None, ambre_core::AddressStanding::Held),
    ] {
        let user = Id::<User>::mint();
        let (vault, _) = vault_with(user, "refresh-1");
        let transport = Scripted::new([Ok((200, renewed("access-2"))), Ok((200, me(user, flag)))]);
        let (_, pause) = recorder();
        let Resumed::Ready { kept, tokens, me } =
            resume_via(&transport, &api(), &vault, pause).await
        else {
            panic!("the session did not resume");
        };
        assert_eq!(
            transport.calls()[1],
            (
                http::Method::Get,
                "https://relay.test/api/auth/me".to_owned()
            )
        );
        assert!(
            transport.sent.borrow()[1]
                .bearer
                .as_ref()
                .is_some_and(|b| b.matches(&Credential::new("access-2".to_owned())))
        );

        let (mut state, rx) = worker();
        let id = ambre_bus::next_request();
        let event = resumed_session(id, kept, tokens, me);
        let SyncEvent::SessionReady { address, kept, .. } = &event else {
            panic!("a resume answers a session");
        };
        assert_eq!(*address, standing);
        assert_eq!(*kept, Keeping::Current);
        state.handle_sync_event(event);
        let reclaim_told = rx.try_iter().any(|e| {
            matches!(
                e,
                LogicEvent::Rest {
                    evt: RestEvent::AddressReclaimed,
                    ..
                }
            )
        });
        assert_eq!(
            reclaim_told,
            standing == ambre_core::AddressStanding::Reclaimed
        );
    }
}

/// `SRV-326`: a kept refresh token the relay refuses at boot with `401`,
/// the one answer it gives a dead token, erases the record. A record whose
/// form does not open is erased too. No record sends nothing.
#[tokio::test]
async fn a_refused_or_unreadable_record_is_erased_and_resumes_nothing() {
    let user = Id::<User>::mint();
    let (vault, shared) = vault_with(user, "refresh-1");
    let refused = Scripted::new([Ok((401, serde_json::json!({"error": "UNAUTHORIZED"})))]);
    let (waited, pause) = recorder();
    let resumed = resume_via(&refused, &api(), &vault, pause).await;
    assert!(matches!(resumed, Resumed::Refused(_)));
    // The page reads that the session on this device ended (`CHROME-561`).
    assert!(matches!(
        resumed.unresumed(),
        Some(RestEvent::KeptSessionEnded)
    ));
    assert!(shared.vault.borrow().kept().is_none(), "the record stayed");
    assert!(waited.borrow().is_empty(), "a refusal is never retried");

    shared.vault.borrow_mut().record = Some(Confidential::<Plaintext>::new(vec![1; 16]));
    let silent = Scripted::new([]);
    let (_, pause) = recorder();
    let resumed = resume_via(&silent, &api(), &vault, pause).await;
    assert!(matches!(resumed, Resumed::Unreadable));
    assert!(matches!(
        resumed.unresumed(),
        Some(RestEvent::NoKeptSession)
    ));
    assert!(shared.vault.borrow().record.is_none());

    let (_, pause) = recorder();
    let resumed = resume_via(&silent, &api(), &vault, pause).await;
    assert!(matches!(resumed, Resumed::Absent));
    assert!(matches!(
        resumed.unresumed(),
        Some(RestEvent::NoKeptSession)
    ));
    assert!(silent.sent.borrow().is_empty(), "no record sends nothing");
}

/// `SYNC-384`: a device that was off while the user ended its session learns
/// it at its next boot, by the code of the refusal. Its record is erased.
#[tokio::test]
async fn a_boot_after_the_end_of_its_session_says_who_ended_it() {
    let (vault, shared) = vault_with(Id::<User>::mint(), "refresh-1");
    let ended = Scripted::new([Ok((401, serde_json::json!({"error": "SESSION_ENDED"})))]);
    let (_, pause) = recorder();
    let resumed = resume_via(&ended, &api(), &vault, pause).await;
    assert!(matches!(resumed.unresumed(), Some(RestEvent::SessionEnded)));
    assert!(shared.vault.borrow().kept().is_none(), "the record stayed");
}

/// `SYNC-388`: a device that was off while the user deleted the account
/// learns it at its next boot, by the code of the refusal.
#[tokio::test]
async fn a_boot_after_the_deletion_of_the_account_says_so() {
    let (vault, shared) = vault_with(Id::<User>::mint(), "refresh-1");
    let gone = Scripted::new([Ok((401, serde_json::json!({"error": "ACCOUNT_DELETED"})))]);
    let (_, pause) = recorder();
    let resumed = resume_via(&gone, &api(), &vault, pause).await;
    assert!(matches!(
        resumed.unresumed(),
        Some(RestEvent::AccountDeleted)
    ));
    assert!(shared.vault.borrow().kept().is_none(), "the record stayed");
}

/// `SRV-331`: a rate limit, any other refusal, a fault of the relay and a
/// network failure keep the record. The resume waits, then renews the
/// same token again.
#[tokio::test]
async fn a_transient_failure_keeps_the_record_and_retries() {
    let transient = [
        Ok((429, serde_json::json!({}))),
        Ok((400, serde_json::json!({}))),
        Ok((403, serde_json::json!({}))),
        Ok((422, serde_json::json!({}))),
        Ok((500, serde_json::json!({}))),
        Ok((503, serde_json::json!({}))),
        Err("the network is down".to_owned()),
    ];
    for failure in transient {
        let user = Id::<User>::mint();
        let (vault, shared) = vault_with(user, "refresh-1");
        let transport = Scripted::new([
            failure,
            Ok((200, renewed("access-2"))),
            Ok((200, me(user, None))),
        ]);
        let (waited, pause) = recorder();
        let resumed = resume_via(&transport, &api(), &vault, pause).await;
        assert!(matches!(resumed, Resumed::Ready { .. }));
        assert_eq!(*waited.borrow(), [1_000]);
        let sent = transport.sent.borrow();
        assert_eq!(sent_token(&sent[0]), "refresh-1");
        assert_eq!(sent_token(&sent[1]), "refresh-1", "the same token again");
        assert_eq!(kept_token(&shared).as_deref(), Some("refresh-2"));
    }
}

/// `SRV-331`: past the last retry, the page stays on the sign-in screen
/// and the record stays for the next boot. Each delay doubles the last.
#[tokio::test]
async fn a_relay_down_past_the_last_retry_keeps_the_record() {
    let user = Id::<User>::mint();
    let (vault, shared) = vault_with(user, "refresh-1");
    let transport = Scripted::new([]);
    let (waited, pause) = recorder();
    let resumed = resume_via(&transport, &api(), &vault, pause).await;
    assert!(matches!(resumed, Resumed::Unreachable));
    // The page reads that the relay is out of reach (`CHROME-562`).
    assert!(matches!(
        resumed.unresumed(),
        Some(RestEvent::KeptSessionUnreachable)
    ));
    assert_eq!(*waited.borrow(), [1_000, 2_000, 4_000, 8_000, 16_000]);
    assert_eq!(transport.sent.borrow().len(), 6);
    assert_eq!(kept_token(&shared).as_deref(), Some("refresh-1"));
}

/// `SRV-331`: the account answer after the renewal retries under the
/// same limit. One failure waits, then reads the answer. Past the last
/// retry the resume reads nothing more, and the record keeps the renewed
/// token for the next boot. The renewal stops at its own last retry.
#[tokio::test]
async fn the_account_answer_retries_under_the_limit_of_the_renewal() {
    let user = Id::<User>::mint();
    let fault = || Ok((500, serde_json::json!({})));
    let (vault, _) = vault_with(user, "refresh-1");
    let transport = Scripted::new([
        Ok((200, renewed("access-2"))),
        fault(),
        Ok((200, me(user, None))),
    ]);
    let (waited, pause) = recorder();
    let resumed = resume_via(&transport, &api(), &vault, pause).await;
    assert!(matches!(resumed, Resumed::Ready { .. }));
    assert!(resumed.unresumed().is_none());
    assert_eq!(*waited.borrow(), [1_000]);

    let (vault, shared) = vault_with(user, "refresh-1");
    let transport = Scripted::new(
        std::iter::once(Ok((200, renewed("access-2"))))
            .chain(std::iter::repeat_with(fault).take(6))
            .chain([Ok((200, me(user, None)))]),
    );
    let (waited, pause) = recorder();
    let resumed = resume_via(&transport, &api(), &vault, pause).await;
    assert!(matches!(resumed, Resumed::Unreachable));
    assert_eq!(*waited.borrow(), [1_000, 2_000, 4_000, 8_000, 16_000]);
    assert_eq!(kept_token(&shared).as_deref(), Some("refresh-2"));

    // Past the last retry of the renewal, a relay that answers again is
    // never asked.
    let (vault, shared) = vault_with(user, "refresh-1");
    let transport = Scripted::new(
        std::iter::repeat_with(fault)
            .take(6)
            .chain([Ok((200, renewed("access-2"))), Ok((200, me(user, None)))]),
    );
    let (_, pause) = recorder();
    let resumed = resume_via(&transport, &api(), &vault, pause).await;
    assert!(matches!(resumed, Resumed::Unreachable));
    assert_eq!(transport.sent.borrow().len(), 6);
    assert_eq!(kept_token(&shared).as_deref(), Some("refresh-1"));
}

/// A relay that honours each refresh token once, as `SRV-009` states.
/// It yields before it answers, so two renewals in flight interleave.
struct OnceRelay {
    live: RefCell<String>,
    minted: Cell<u32>,
    sent: RefCell<Vec<Outgoing>>,
}

impl OnceRelay {
    fn new(live: &str, minted: u32) -> Self {
        Self {
            live: RefCell::new(live.to_owned()),
            minted: Cell::new(minted),
            sent: RefCell::new(Vec::new()),
        }
    }
}

impl http::Transport for OnceRelay {
    async fn send(&self, request: &Outgoing) -> Result<Incoming, TransportError> {
        self.sent.borrow_mut().push(request.clone());
        tokio::task::yield_now().await;
        let token = sent_token(request);
        let (status, body) = if token == *self.live.borrow() {
            let n = self.minted.get() + 1;
            self.minted.set(n);
            *self.live.borrow_mut() = format!("refresh-{n}");
            let body = serde_json::json!({
                "access_token": format!("access-{n}"),
                "refresh_token": format!("refresh-{n}"),
                "access_expires_in": 900,
            });
            (200, body)
        } else {
            (401, serde_json::json!({"error": "UNAUTHORIZED"}))
        };
        Ok(Incoming {
            status: HttpStatus::new(status),
            body: Payload::<HttpBody>::new(serde_json::to_vec(&body).unwrap()),
        })
    }

    async fn elapse(&self, _span: TimeSpan<Ms>) {
        std::future::pending().await
    }
}

/// One tab of a session of `user` kept in `vault`: its own pair and its
/// own gate, the record and its lock shared.
fn tab(vault: &Vault, user: Id<User>, access: &str) -> http::AuthContext {
    let mut tab = http::scripted::session(access, "refresh-1");
    tab.kept = Some(KeptLink {
        vault: vault.clone(),
        user_id: user,
    });
    tab
}

/// `SRV-330`, `SRV-333`: two tabs renew one kept session at the same
/// instant. The second waits for the lock and re-reads the record. It
/// sends the token the first one kept, so the relay refuses neither, and
/// the record holds the last token.
#[tokio::test]
async fn two_tabs_renew_one_kept_token_in_turn() {
    let user = Id::<User>::mint();
    let (vault, shared) = vault_with(user, "refresh-1");
    let first = tab(&vault, user, "access-a");
    let second = tab(&vault, user, "access-b");
    let relay = OnceRelay::new("refresh-1", 1);
    let (stale_a, stale_b) = (
        Credential::new("access-a".to_owned()),
        Credential::new("access-b".to_owned()),
    );
    let (a, b) = futures_util::join!(
        first.renew_via(&relay, &stale_a),
        second.renew_via(&relay, &stale_b),
    );
    assert_eq!(a, Ok(()));
    assert_eq!(b, Ok(()));
    let sent: Vec<String> = relay.sent.borrow().iter().map(sent_token).collect();
    assert_eq!(sent, ["refresh-1", "refresh-2"]);
    assert_eq!(kept_token(&shared).as_deref(), Some("refresh-3"));
}

/// `SRV-330`: a tab whose pair holds a token another tab renewed since
/// sends the token the record keeps, never its own.
#[tokio::test]
async fn a_tab_behind_the_record_sends_the_kept_token() {
    let user = Id::<User>::mint();
    let (vault, shared) = vault_with(user, "refresh-2");
    let behind = tab(&vault, user, "access-a");
    let relay = OnceRelay::new("refresh-2", 2);
    let renewed = behind
        .renew_via(&relay, &Credential::new("access-a".to_owned()))
        .await;
    assert_eq!(renewed, Ok(()));
    assert_eq!(sent_token(&relay.sent.borrow()[0]), "refresh-2");
    assert_eq!(kept_token(&shared).as_deref(), Some("refresh-3"));
}

/// `SRV-330`: a renewal finds no record of its account, because another
/// tab signed out or another account signed in. It sends its own token
/// and writes nothing over what that tab left.
#[tokio::test]
async fn a_renewal_writes_no_record_another_tab_erased_or_replaced() {
    let user = Id::<User>::mint();
    let (vault, shared) = vault_with(user, "refresh-2");
    shared.vault.borrow_mut().record = None;
    let relay = OnceRelay::new("refresh-1", 1);
    let alone = tab(&vault, user, "access-a");
    let renewed = alone
        .renew_via(&relay, &Credential::new("access-a".to_owned()))
        .await;
    assert_eq!(renewed, Ok(()));
    assert!(shared.vault.borrow().record.is_none());

    let other = Id::<User>::mint();
    let (vault, shared) = vault_with(other, "refresh-3");
    let relay = OnceRelay::new("refresh-1", 1);
    let foreign = tab(&vault, user, "access-a");
    let renewed = foreign
        .renew_via(&relay, &Credential::new("access-a".to_owned()))
        .await;
    assert_eq!(renewed, Ok(()));
    assert_eq!(sent_token(&relay.sent.borrow()[0]), "refresh-1");
    let kept = shared.vault.borrow().kept().unwrap();
    assert_eq!(kept.user_id, other);
    assert_eq!(kept_token(&shared).as_deref(), Some("refresh-3"));
}

fn worker() -> (SyncState, ambre_bus::conduit::Receiver<LogicEvent>) {
    let (sink, rx) = LogicSink::channel();
    (
        SyncState::new(sink, http::Url::<http::RelayHost>::new(String::new())),
        rx,
    )
}

fn memory(state: &SyncState) -> Rc<MemoryShared> {
    match &state.kept.vault {
        Vault::Memory(memory) => Rc::clone(memory),
        #[cfg(target_arch = "wasm32")]
        Vault::Web(_) => panic!("a host worker keeps its session in memory"),
    }
}

/// A session of `name` under `seed` is ready, keeping as `kept` says.
fn ready(state: &mut SyncState, name: &str, seed: [u8; 32], kept: Keeping) -> Id<User> {
    let user_id = Id::<User>::mint();
    let master_seed = MasterSeed::from_array(seed);
    let profile = profile(name);
    state.handle_sync_event(SyncEvent::SessionReady {
        id: None,
        user_id,
        display_name: profile.display_name,
        email: profile.email,
        address: ambre_core::AddressStanding::Held,
        signing_key: master_seed.derive_signing_key(),
        exchange_key: master_seed.derive_exchange_key(),
        master_seed,
        tokens: pair("access-1", "refresh-1"),
        kept,
    });
    user_id
}

/// `SRV-323`, `SRV-324`: a provider session is kept as it starts, and a
/// sign-out erases the record, so nothing on the device opens.
#[test]
fn a_session_is_kept_and_a_sign_out_erases_it() {
    let (mut state, _rx) = worker();
    let user = ready(&mut state, "Ada", [7; 32], Keeping::Under(DeviceKey::Fresh));
    let vault = memory(&state);
    assert_eq!(vault.vault.borrow().kept().map(|k| k.user_id), Some(user));

    state.handle_sign_out(ambre_bus::next_request());
    assert!(
        vault.vault.borrow().kept().is_none(),
        "the sign-out left a record"
    );
    state.handle_sync_event(SyncEvent::TokensRenewed);
    assert!(
        vault.vault.borrow().kept().is_none(),
        "a late renewal kept the session again"
    );
    assert!(state.kept_link().is_none(), "a renewal reaches no record");
}

/// `SRV-325`: the sign-in of another account on the device keeps its own
/// session under a fresh key, in place of the first. The first record no
/// longer opens: its key is gone with it.
#[test]
fn another_account_keeps_its_session_under_a_fresh_key() {
    let (mut state, _rx) = worker();
    ready(&mut state, "Ada", [7; 32], Keeping::Under(DeviceKey::Fresh));
    let bob = ready(&mut state, "Bob", [8; 32], Keeping::Under(DeviceKey::Fresh));
    let vault = memory(&state);
    let kept = vault.vault.borrow().kept().unwrap();
    assert_eq!(kept.user_id, bob);
    assert_eq!(
        signing_key_of(&kept.master_seed),
        signing_key_of(&MasterSeed::from_array([8; 32]))
    );
    assert_eq!(
        vault.vault.borrow().keys(),
        [DeviceKey::Fresh, DeviceKey::Fresh]
    );
}

/// `SRV-327`: a renewal of the running session keeps the next refresh
/// token under the key held, since the relay honours the previous one
/// once. The renewal writes it, under the lock.
#[tokio::test]
async fn a_renewal_keeps_the_next_refresh_token() {
    let (mut state, _rx) = worker();
    ready(&mut state, "Ada", [7; 32], Keeping::Under(DeviceKey::Fresh));
    let auth = state.auth_context();
    assert!(
        auth.kept.is_some(),
        "a kept session renews through its record"
    );
    let relay = OnceRelay::new("refresh-1", 1);
    let renewed = auth
        .renew_via(&relay, &Credential::new("access-1".to_owned()))
        .await;
    assert_eq!(renewed, Ok(()));
    let vault = memory(&state);
    assert_eq!(kept_token(&vault).as_deref(), Some("refresh-2"));
    assert_eq!(
        vault.vault.borrow().keys(),
        [DeviceKey::Fresh, DeviceKey::Held]
    );
    state.handle_sync_event(SyncEvent::TokensRenewed);
    assert_eq!(
        vault.vault.borrow().keys(),
        [DeviceKey::Fresh, DeviceKey::Held],
        "the renewed event writes nothing outside the lock"
    );
}

/// `SRV-328`: a development session keeps nothing, and its renewals keep
/// nothing either.
#[test]
fn a_development_session_keeps_nothing() {
    let (mut state, _rx) = worker();
    ready(&mut state, "Ada", [7; 32], Keeping::Nothing);
    state.handle_sync_event(SyncEvent::TokensRenewed);
    let vault = memory(&state);
    assert!(vault.vault.borrow().kept().is_none());
    assert!(vault.vault.borrow().keys().is_empty());
    assert!(state.kept_link().is_none());
}

/// `SRV-330`: a resumed session holds the record the resume wrote, and
/// writes it no second time.
#[test]
fn a_resumed_session_writes_no_second_record() {
    let (mut state, _rx) = worker();
    ready(&mut state, "Ada", [7; 32], Keeping::Current);
    let vault = memory(&state);
    assert!(vault.vault.borrow().keys().is_empty());
    assert!(state.kept_link().is_some());
}

/// `SRV-330`: a teardown that is no sign-out keeps the record
/// and forgets who it is for. A later session that keeps nothing hands
/// its renewals no record of the device.
#[test]
fn a_session_after_a_teardown_renews_no_kept_record() {
    let (mut state, _rx) = worker();
    let ada = ready(&mut state, "Ada", [7; 32], Keeping::Under(DeviceKey::Fresh));
    assert!(state.kept_link().is_some());
    state.handle_logout();
    let vault = memory(&state);
    assert_eq!(vault.vault.borrow().kept().map(|k| k.user_id), Some(ada));
    ready(&mut state, "Bob", [8; 32], Keeping::Nothing);
    assert!(
        state.kept_link().is_none(),
        "a renewal of Bob reaches the record"
    );
}

/// `SRV-326`: with no relay, a resume answers that no session is kept.
#[test]
fn a_resume_with_no_relay_answers_no_kept_session() {
    let (mut state, rx) = worker();
    let id = ambre_bus::next_request();
    state.handle_resume(id);
    let told: Vec<LogicEvent> = rx.try_iter().collect();
    assert!(matches!(
        told.as_slice(),
        [LogicEvent::Rest {
            evt: RestEvent::NoKeptSession,
            ..
        }]
    ));
}

/// `SRV-409`, audit `W626`: a renewal in flight when the sign-out starts
/// writes its token, then the erase under the lock removes the record. The
/// next boot resumes nothing. `LoggedOut` answers once the erase landed.
#[tokio::test]
async fn a_sign_out_erases_after_a_renewal_in_flight() {
    let user = Id::<User>::mint();
    let (vault, shared) = vault_with(user, "refresh-1");
    let renewing = tab(&vault, user, "access-a");
    let relay = OnceRelay::new("refresh-1", 1);
    let (sink, rx) = LogicSink::channel();
    let id = ambre_bus::next_request();
    let stale = Credential::new("access-a".to_owned());
    let (renewed, ()) = futures_util::join!(renewing.renew_via(&relay, &stale), async {
        // The renewal holds the lock and awaits the relay.
        tokio::task::yield_now().await;
        crate::auth::finish_sign_out(vault.clone(), None, None, sink, id).await;
    },);
    assert_eq!(renewed, Ok(()));
    assert_eq!(
        relay.sent.borrow().len(),
        1,
        "the renewal reached the relay"
    );
    assert!(
        shared.vault.borrow().record.is_none(),
        "the renewal wrote the session back after the sign-out"
    );
    assert!(matches!(
        rx.try_recv(),
        Ok(LogicEvent::Rest {
            evt: RestEvent::LoggedOut,
            ..
        })
    ));
}

/// Holds `ZK-011` at the kept record (audit `W710`). The record is encoded
/// once into a buffer of its exact size, and it opens back. So no outgrown
/// buffer is freed with a prefix of the recovery words or the refresh token.
#[test]
fn a_kept_record_encodes_once_into_its_exact_size() {
    let user = Id::<User>::mint();
    let record = record_of(user, "Ada", "a-refresh-token-long-enough", [7; 32]);
    let bytes = record.secret().expose();
    assert_eq!(bytes.capacity(), bytes.len(), "one buffer, never regrown");
    let kept = decode(&record).expect("the record opens");
    assert_eq!(kept.user_id, user);
    assert_eq!(
        kept.master_seed.derive_signing_key().verifying_key(),
        MasterSeed::from_array([7; 32])
            .derive_signing_key()
            .verifying_key()
    );
}
