use super::*;
// The tests that read the socket opens run on the native mock transport alone.
#[cfg(not(target_arch = "wasm32"))]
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

#[cfg(not(target_arch = "wasm32"))]
fn signed_in(keys_stored: ambre_bus::KeySetup) -> SyncEvent {
    SyncEvent::ProviderSignedIn {
        id: ambre_bus::next_request(),
        user_id: Id::<User>::mint(),
        display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse("Ada").unwrap(),
        email: "ada@example.org".into(),
        keys_stored,
        tokens: TokenPair::new(
            Credential::new("access-s3cr3t".to_owned()),
            Credential::new("refresh-s3cr3t".to_owned()),
            ambre_core::TimeSpan::<ambre_core::Sec>::new(900),
        ),
    }
}

#[cfg(not(target_arch = "wasm32"))]
/// A provider sign-in leaves its tokens on the worker (`CHROME-096`). What
/// Logic hears of it names the person, and carries no byte of a token.
/// No key is held yet, so no socket opens.
#[test]
fn a_provider_sign_in_keeps_its_tokens_on_the_worker() {
    let (mut state, rx) = worker();
    state.handle_sync_event(signed_in(ambre_bus::KeySetup::Stored));

    let stored = state.tokens.borrow();
    let stored = stored.as_ref().expect("the worker holds the session");
    assert_eq!(stored.access_token().secret().expose(), "access-s3cr3t");
    assert_eq!(stored.refresh_token().secret().expose(), "refresh-s3cr3t");
    assert_eq!(state.socket_opens.get(), 0);
    assert_eq!(state.setup_owed, KeySetupDebt::Settled);

    let told: Vec<LogicEvent> = rx.try_iter().collect();
    assert!(told.iter().any(|e| matches!(
        e,
        LogicEvent::Rest {
            evt: RestEvent::ProviderSignedIn {
                keys_stored: ambre_bus::KeySetup::Stored,
                display_name,
                ..
            },
            ..
        } if display_name.as_str() == "Ada"
    )));
    let heard = format!("{told:?}");
    assert!(!heard.contains("s3cr3t"), "a token reached Logic: {heard}");
}

/// The message Logic heard of a sign-in that had no relay to ask.
fn no_relay(rx: &ambre_bus::conduit::Receiver<LogicEvent>) -> bool {
    rx.try_iter().any(|event| {
        matches!(
            event,
            LogicEvent::AuthError {
                cause: AuthFailure::Api(ApiFailure::Local(ambre_core::LocalFailure::NoRelay))
            }
        )
    })
}

/// With no relay to ask, a provider sign-in and a provider return each
/// fail at once, and say so. No answer would ever come.
#[test]
fn a_provider_sign_in_with_no_relay_fails_at_once() {
    let (mut state, rx) = worker();
    state.handle_provider_sign_in(ambre_bus::next_request(), ambre_core::OidcProvider::Google);
    assert!(no_relay(&rx), "the sign-in");
    state.handle_provider_return(
        ambre_bus::next_request(),
        ambre_core::OidcProvider::Google,
        ambre_core::Credential::new("code".to_owned()),
        ambre_core::Credential::new("state".to_owned()),
    );
    assert!(no_relay(&rx), "the return");
}

#[cfg(not(target_arch = "wasm32"))]
/// `SYNC-270`: with no relay, an unlock fails at once and holds no key.
/// An unlock never mints the keys it did not find.
#[test]
fn an_unlock_with_no_relay_creates_no_key() {
    let (mut state, rx) = worker();
    state.handle_unlock(
        ambre_bus::next_request(),
        ambre_core::Confidential::<ambre_core::Passphrase>::new("anchovy glider".to_owned()),
    );
    assert!(no_relay(&rx));
    assert!(state.master_seed.is_none());
    assert!(state.signing_key.is_none());
    assert_eq!(state.socket_opens.get(), 0);
}

/// With no relay, a development sign-in adopts the identity its username
/// derives, and answers that the session is ready.
#[cfg(feature = "dev-login")]
#[test]
fn a_dev_login_with_no_relay_adopts_the_identity_of_its_username() {
    let (mut state, rx) = worker();
    let name = ambre_core::Validated::<ambre_core::DisplayName>::parse("Ada").unwrap();
    state.handle_dev_login(Some(ambre_bus::next_request()), name.clone());
    let derived = ambre_crypto::hash::dev_seed(&name).derive_signing_key();
    assert_eq!(
        state.signing_key.as_ref().map(|key| key.verifying_key()),
        Some(derived.verifying_key())
    );
    assert!(rx.try_iter().any(|event| matches!(
        event,
        LogicEvent::Rest {
            evt: RestEvent::SessionReady { display_name, .. },
            ..
        } if display_name.as_str() == "Ada"
    )));
}

#[cfg(not(target_arch = "wasm32"))]
/// A build without the development sign-in refuses a sign-in by a bare
/// name (`ZK-045`). No key is derived and the socket stays closed. A
/// failed refresh then signs in again with no name either.
#[cfg(not(feature = "dev-login"))]
#[test]
fn a_build_without_the_dev_sign_in_derives_no_key_from_a_name() {
    let (mut state, rx) = worker();
    let name = ambre_core::Validated::<ambre_core::DisplayName>::parse("Ada").unwrap();
    state.handle_command(SyncCommand::Rest {
        id: ambre_bus::next_request(),
        cmd: RestCommand::DevLogin { username: name },
    });
    assert!(state.signing_key.is_none() && state.master_seed.is_none());
    assert!(matches!(
        rx.try_iter().collect::<Vec<_>>().as_slice(),
        [LogicEvent::AuthError {
            cause: AuthFailure::NoDevSignIn
        }]
    ));
    state.handle_sync_event(SyncEvent::Reauthenticated {
        outcome: Reauth::Failed,
    });
    assert!(state.signing_key.is_none());
    assert_eq!(state.socket_opens.get(), 0);
}

#[cfg(not(target_arch = "wasm32"))]
/// An account that owes its keys is marked so, which keeps the socket
/// closed until the setup stores them.
#[test]
fn a_provider_sign_in_without_keys_marks_the_setup_owed() {
    let (mut state, _rx) = worker();
    state.handle_sync_event(signed_in(ambre_bus::KeySetup::Absent));
    assert_eq!(state.setup_owed, KeySetupDebt::Owed);
    state.handle_sync_event(SyncEvent::ReconnectNow);
    assert_eq!(state.socket_opens.get(), 0);
}
