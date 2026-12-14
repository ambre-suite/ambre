use super::*;
use crate::http::{Credential, TokenPair};

fn worker() -> (SyncState, ambre_bus::conduit::Receiver<LogicEvent>) {
    let (sink, rx) = LogicSink::channel();
    (
        SyncState::new(
            sink,
            crate::http::Url::<crate::RelayHost>::new(String::new()),
        ),
        rx,
    )
}

/// `ZK-036` on the setup of a signed-in account: a weak passphrase draws
/// its weakness, and nothing else, before any key exists.
#[test]
fn a_weak_setup_passphrase_draws_its_weakness_alone() {
    let (mut state, rx) = worker();
    state.handle_set_up_keys(
        ambre_bus::next_request(),
        ambre_core::Confidential::<ambre_core::Passphrase>::new("password".to_owned()),
    );
    let told: Vec<LogicEvent> = rx.try_iter().collect();
    assert!(
        matches!(
            told.as_slice(),
            [LogicEvent::AuthError {
                cause: AuthFailure::WeakPassphrase(_)
            }]
        ),
        "told {told:?}"
    );
    assert!(state.master_seed.is_none());
}

#[cfg(not(target_arch = "wasm32"))]
/// `SYNC-293`, `SYNC-294`: a recovery answered by the relay opens the
/// session on the recovered keys. Logic hears the recovery, then the
/// session, and no second unlock is asked. A session that holds keys
/// already keeps them and its socket, and hears the recovery alone.
#[test]
fn a_recovery_ends_on_the_session_of_the_recovered_keys() {
    let recovered = |state: &mut SyncState, seed: MasterSeed, user_id: Id<User>| {
        let id = ambre_bus::next_request();
        state.handle_sync_event(SyncEvent::AccountRecovered {
            id,
            signing_key: seed.derive_signing_key(),
            exchange_key: seed.derive_exchange_key(),
            master_seed: seed,
            tokens: TokenPair::new(
                Credential::new("access-1".to_owned()),
                Credential::new("refresh-1".to_owned()),
                ambre_core::TimeSpan::<ambre_core::Sec>::new(900),
            ),
            user_id,
            display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse("Ada").unwrap(),
            email: "ada@example.org".into(),
            address: ambre_core::AddressStanding::Held,
        });
        id
    };
    let (mut state, rx) = worker();
    let seed = MasterSeed::generate();
    let signing = seed.derive_signing_key().verifying_key().to_bytes();
    let user_id = Id::<User>::mint();
    let id = recovered(&mut state, seed, user_id);

    assert_eq!(state.user_id, Some(user_id));
    assert_eq!(state.socket_opens.get(), 1);
    let held = state
        .signing_key
        .as_ref()
        .expect("the recovered keys are held");
    assert_eq!(held.verifying_key().to_bytes(), signing);
    let told: Vec<LogicEvent> = rx
        .try_iter()
        .filter(|e| matches!(e, LogicEvent::Rest { .. }))
        .collect();
    assert!(
        matches!(
            told.as_slice(),
            [
                LogicEvent::Rest {
                    id: Some(answered),
                    evt: RestEvent::AccountRecovered,
                },
                LogicEvent::Rest {
                    id: None,
                    evt: RestEvent::SessionReady { user_id: ready, .. },
                },
            ] if *answered == id && *ready == user_id
        ),
        "told {told:?}"
    );

    // The same seed again, over the session it opened.
    let again = recovered(&mut state, MasterSeed::generate(), user_id);
    assert_eq!(state.socket_opens.get(), 1, "a second socket opened");
    assert_eq!(
        state
            .signing_key
            .as_ref()
            .map(|key| key.verifying_key().to_bytes()),
        Some(signing),
        "the held keys moved"
    );
    let told: Vec<LogicEvent> = rx
        .try_iter()
        .filter(|e| matches!(e, LogicEvent::Rest { .. }))
        .collect();
    assert!(
        matches!(
            told.as_slice(),
            [LogicEvent::Rest {
                id: Some(answered),
                evt: RestEvent::AccountRecovered,
            }] if *answered == again
        ),
        "told {told:?}"
    );
}

#[cfg(not(target_arch = "wasm32"))]
/// `SYNC-255`: once the keys are stored, the worker holds them and the new
/// pair, and opens the socket the setup owed. It tells Logic the words,
/// then the session.
#[test]
fn stored_keys_answer_the_words_then_the_session() {
    let (mut state, rx) = worker();
    state.setup_owed = KeySetupDebt::Owed;
    let seed = MasterSeed::generate();
    let id = ambre_bus::next_request();
    let user_id = Id::<User>::mint();
    state.handle_sync_event(SyncEvent::KeysSetUp {
        id,
        recovery_words: seed.recovery_words(),
        signing_key: seed.derive_signing_key(),
        exchange_key: seed.derive_exchange_key(),
        master_seed: seed,
        tokens: TokenPair::new(
            Credential::new("access-2".to_owned()),
            Credential::new("refresh-2".to_owned()),
            ambre_core::TimeSpan::<ambre_core::Sec>::new(900),
        ),
        user_id,
        display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse("Ada").unwrap(),
        email: "ada@example.org".into(),
        address: ambre_core::AddressStanding::Held,
    });
    assert_eq!(state.setup_owed, KeySetupDebt::Settled);
    assert_eq!(state.socket_opens.get(), 1);
    assert_eq!(state.user_id, Some(user_id));
    assert!(state.signing_key.is_some());
    let told: Vec<LogicEvent> = rx
        .try_iter()
        .filter(|e| matches!(e, LogicEvent::Rest { .. }))
        .collect();
    assert!(
        matches!(
            told.as_slice(),
            [
                LogicEvent::Rest {
                    id: Some(answered),
                    evt: RestEvent::AccountCreated { .. },
                },
                LogicEvent::Rest {
                    id: None,
                    evt: RestEvent::SessionReady { user_id: ready, .. },
                },
            ] if *answered == id && *ready == user_id
        ),
        "told {told:?}"
    );
}
/// `CHROME-146`: the relay's account answer reads its reclaim
/// flag, and an answer without it reads as held. A session whose address
/// was reclaimed tells Logic the session, then the reclaim. A session
/// that holds its address tells the session alone.
#[test]
fn a_reclaimed_address_follows_the_session_it_belongs_to() {
    let me = |json: &str| {
        serde_json::from_str::<http::AuthMeResponse>(json)
            .expect("an account answer")
            .address_reclaimed
    };
    let user = Id::<User>::mint();
    let answer = |reclaimed: &str| {
        format!(
            r#"{{"user_id":"{user}","display_name":"Ada","email":"ada@example.org"{reclaimed}}}"#
        )
    };
    assert_eq!(
        me(&answer(r#","address_reclaimed":true"#)),
        ambre_core::AddressStanding::Reclaimed
    );
    assert_eq!(
        me(&answer(r#","address_reclaimed":false"#)),
        ambre_core::AddressStanding::Held
    );
    assert_eq!(me(&answer("")), ambre_core::AddressStanding::Held);

    for address in [
        ambre_core::AddressStanding::Held,
        ambre_core::AddressStanding::Reclaimed,
    ] {
        let (mut state, rx) = worker();
        let seed = MasterSeed::generate();
        let id = ambre_bus::next_request();
        state.handle_sync_event(SyncEvent::SessionReady {
            id: Some(id),
            user_id: user,
            display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse("Ada").unwrap(),
            email: "ada@example.org".into(),
            address,
            signing_key: seed.derive_signing_key(),
            exchange_key: seed.derive_exchange_key(),
            master_seed: seed,
            tokens: TokenPair::new(
                Credential::new("access-3".to_owned()),
                Credential::new("refresh-3".to_owned()),
                ambre_core::TimeSpan::<ambre_core::Sec>::new(900),
            ),
            kept: crate::kept::Keeping::Nothing,
        });
        let told: Vec<LogicEvent> = rx
            .try_iter()
            .filter(|e| matches!(e, LogicEvent::Rest { .. }))
            .collect();
        match address {
            ambre_core::AddressStanding::Held => assert!(
                matches!(
                    told.as_slice(),
                    [LogicEvent::Rest {
                        evt: RestEvent::SessionReady { .. },
                        ..
                    }]
                ),
                "told {told:?}"
            ),
            ambre_core::AddressStanding::Reclaimed => assert!(
                matches!(
                    told.as_slice(),
                    [
                        LogicEvent::Rest {
                            id: Some(answered),
                            evt: RestEvent::SessionReady { .. },
                        },
                        LogicEvent::Rest {
                            id: None,
                            evt: RestEvent::AddressReclaimed,
                        },
                    ] if *answered == id
                ),
                "told {told:?}"
            ),
        }
    }
}
