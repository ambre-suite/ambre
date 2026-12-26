use super::*;
use crate::http::Method;
use crate::http::scripted::{Scripted, session};
use ambre_crypto::keys::MasterSeed;

const LAPTOP: DeviceName = DeviceName {
    browser: Browser::Firefox,
    system: System::Linux,
};
const PHONE: DeviceName = DeviceName {
    browser: Browser::Safari,
    system: System::Ios,
};

fn key(byte: u8) -> StoreKey {
    MasterSeed::from_array([byte; 32]).derive_store_key()
}

/// The answer of the relay: this session named `mine`, and a phone.
fn list(
    here: Id<Session>,
    mine: Option<Encoded<SealedDevice>>,
    there: Id<Session>,
    key: &StoreKey,
) -> Vec<u8> {
    let hour = ambre_core::Instant::new;
    let rows = [
        SessionRow {
            id: here,
            name: mine,
            signed_in_at: Some(hour(3_600_000)),
            last_used_at: hour(7_200_000),
        },
        SessionRow {
            id: there,
            name: seal(PHONE, &there, key),
            signed_in_at: None,
            last_used_at: hour(3_600_000),
        },
    ];
    postcard::to_allocvec(rows.as_slice()).unwrap()
}

const ROOT: &str = "https://relay.test/api/sessions";

/// `SYNC-382`: a device the relay holds no name of names itself, and one it
/// holds the right name of does not. The list opens the name of the other.
#[tokio::test]
async fn a_device_names_itself_once() {
    let (here, there) = (Id::<Session>::mint(), Id::<Session>::mint());
    let key = key(7);
    let named = seal(LAPTOP, &here, &key);
    let stale = seal(PHONE, &here, &key);
    for (mine, writes) in [(None, true), (stale, true), (named, false)] {
        let relay = Scripted::new([])
            .then_bytes(list(here, mine, there, &key))
            .then([Ok((204, serde_json::Value::Null))]);
        let auth = session("a", "r");
        let sessions = list_via(&relay, &auth, &key, LAPTOP).await.unwrap();
        let read: Vec<_> = sessions
            .iter()
            .map(|s| (s.id, s.place, s.device, s.signed_in_at.is_some()))
            .collect();
        assert_eq!(
            read,
            [
                (here, SessionPlace::Here, Some(LAPTOP), true),
                (there, SessionPlace::Elsewhere, Some(PHONE), false),
            ]
        );
        let mut expected = vec![(Method::Get, ROOT.to_owned())];
        if writes {
            expected.push((Method::Put, format!("{ROOT}/current/name")));
            let sent = relay.sent.borrow();
            let (_, body) = sent[1].body.as_ref().unwrap();
            let body: serde_json::Value = serde_json::from_slice(body.as_bytes()).unwrap();
            let name = serde_json::from_value(body["name"].clone()).unwrap();
            assert_eq!(open(name, &here, &key), Some(LAPTOP));
        }
        assert_eq!(relay.calls(), expected);
    }
}

/// `SYNC-383`: a name opens for the account and the session that sealed it,
/// and for no other.
#[test]
fn a_name_moved_to_another_session_opens_as_none() {
    let (mine, other) = (Id::<Session>::mint(), Id::<Session>::mint());
    let sealed = || seal(LAPTOP, &mine, &key(7)).unwrap();
    assert_eq!(open(sealed(), &mine, &key(7)), Some(LAPTOP));
    assert_eq!(open(sealed(), &other, &key(7)), None);
    assert_eq!(open(sealed(), &mine, &key(8)), None);
}

/// `SYNC-383`: each browser and each system reads back from the byte it is
/// sealed as, so no build renames a device another one named.
#[test]
fn each_member_keeps_its_byte() {
    for (at, browser) in Browser::ALL.into_iter().enumerate() {
        assert_eq!(browser as usize, at);
    }
    for (at, system) in System::ALL.into_iter().enumerate() {
        assert_eq!(system as usize, at);
    }
}

/// `SYNC-382`: the browser and the system a person knows, from the text each
/// one sends. A browser also writes the names of others.
#[test]
fn a_device_is_named_after_its_browser_and_its_system() {
    use Browser as B;
    use System as S;
    let agents = [
        (
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36",
            B::Chrome,
            S::Windows,
        ),
        (
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36 Edg/143.0.0.0",
            B::Edge,
            S::Windows,
        ),
        (
            "Mozilla/5.0 (X11; Linux x86_64; rv:146.0) Gecko/20100101 Firefox/146.0",
            B::Firefox,
            S::Linux,
        ),
        (
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.1 Safari/605.1.15",
            B::Safari,
            S::MacOs,
        ),
        (
            "Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.1 Mobile/15E148 Safari/604.1",
            B::Safari,
            S::Ios,
        ),
        (
            "Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) CriOS/143.0.0.0 Mobile/15E148 Safari/604.1",
            B::Chrome,
            S::Ios,
        ),
        (
            "Mozilla/5.0 (Linux; Android 16) AppleWebKit/537.36 (KHTML, like Gecko) SamsungBrowser/29.0 Chrome/136.0.0.0 Mobile Safari/537.36",
            B::Samsung,
            S::Android,
        ),
        (
            "Mozilla/5.0 (X11; CrOS x86_64 14541.0.0) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36 OPR/125.0.0.0",
            B::Opera,
            S::ChromeOs,
        ),
        ("curl/8.0", B::Other, S::Other),
        ("", B::Other, S::Other),
    ];
    for (agent, browser, system) in agents {
        assert_eq!(device_of(agent), DeviceName { browser, system }, "{agent}");
    }
}

/// `SYNC-385`: the end of one session names it, the end of the others names
/// none, and a list ends nothing.
#[test]
fn an_end_names_the_session_it_ends() {
    let session = Id::<Session>::mint();
    let shown = |ask| end_route(ask).map(|route| route.as_str().to_owned());
    assert_eq!(shown(SessionAsk::List), None);
    assert_eq!(
        shown(SessionAsk::End(session)),
        Some(format!("/sessions/{session}"))
    );
    assert_eq!(shown(SessionAsk::EndOthers), Some("/sessions".to_owned()));
}

/// The events a renewal the relay refuses with `code` sends the worker.
async fn refused_renewal(code: &str) -> Vec<crate::SyncEvent> {
    let (tx, rx) = ambre_bus::conduit::unbounded();
    let mut auth = session("a", "r");
    auth.renewed = Some(tx);
    let relay = Scripted::new([Ok((401, serde_json::json!({ "error": code })))]);
    let stale = ambre_core::Credential::new("a".to_owned());
    let failed = auth.renew_via(&relay, &stale).await.unwrap_err();
    assert!(matches!(
        failed.failure(),
        ambre_core::ApiFailure::Relay { status, .. } if status == ambre_core::HttpStatus::new(401)
    ));
    rx.try_iter().collect()
}

/// `SYNC-384`: a renewal refused because the session ended says so to the
/// worker. A bare refusal does not: it names no act of the user.
#[tokio::test]
async fn a_renewal_tells_the_end_of_its_session() {
    assert!(matches!(
        refused_renewal("SESSION_ENDED").await.as_slice(),
        [crate::SyncEvent::SessionEnded]
    ));
    assert!(refused_renewal("UNAUTHORIZED").await.is_empty());
}

/// `SYNC-384`: an ended session leaves no key, no token and no held edit in
/// the worker, and the page is told once.
#[test]
fn an_ended_session_leaves_no_key_and_tells_the_page() {
    let (sink, rx) = crate::sink::LogicSink::channel();
    let mut state = SyncState::new(sink, http::Url::<http::RelayHost>::new(String::new()));
    state.master_seed = Some(MasterSeed::from_array([7; 32]));
    *state.tokens.borrow_mut() = session("a", "r").tokens.borrow_mut().take();
    // An edit held for an open must not leave under the next session.
    let held = ambre_core::id::Id::mint();
    state.opening.insert(held, None);
    let edit = ambre_core::Payload::new(b"edit".to_vec());
    state.pending_pre_session_updates.push((held, edit, None));
    state.handle_sync_event(crate::SyncEvent::SessionEnded);
    assert!(state.master_seed.is_none());
    assert!(state.tokens.borrow().is_none());
    assert!(state.opening.is_empty());
    assert!(state.pending_pre_session_updates.is_empty());
    let told: Vec<LogicEvent> = rx.try_iter().collect();
    assert!(
        matches!(
            told.as_slice(),
            [LogicEvent::Rest {
                id: None,
                evt: RestEvent::SessionEnded
            }]
        ),
        "{told:?}"
    );
}

/// Each act on the sessions and on the trash is answered, so no view waits
/// for good. A worker with no relay answers at once.
#[test]
fn each_act_on_the_sessions_and_the_trash_is_answered() {
    let (sink, rx) = crate::sink::LogicSink::channel();
    let mut state = SyncState::new(sink, http::Url::<http::RelayHost>::new(String::new()));
    let ask = Seq::<Request>::new(7);
    let answer = || {
        let mut told: Vec<LogicEvent> = rx.try_iter().collect();
        assert_eq!(told.len(), 1, "{told:?}");
        match told.remove(0) {
            LogicEvent::Rest { id, evt } => {
                assert_eq!(id, Some(ask));
                evt
            }
            other => panic!("{other:?}"),
        }
    };
    state.handle_sessions(ask, SessionAsk::List);
    assert!(matches!(answer(), RestEvent::Sessions { sessions } if sessions.is_empty()));
    state.handle_sessions(ask, SessionAsk::EndOthers);
    assert!(matches!(answer(), RestEvent::SessionsChanged));
    state.handle_trash(ask, ambre_bus::TrashAct::Empty);
    assert!(matches!(answer(), RestEvent::TrashChanged));
}
