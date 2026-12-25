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

/// The sealed form of `name`, as the relay's JSON writes it.
fn wire(name: DeviceName, of: &Id<Session>, key: &StoreKey) -> serde_json::Value {
    serde_json::to_value(seal(name, of, key).unwrap()).unwrap()
}

/// The answer of the relay: this session named `mine`, and a phone.
fn list(
    here: Id<Session>,
    mine: serde_json::Value,
    there: Id<Session>,
    key: &StoreKey,
) -> serde_json::Value {
    let mut own = serde_json::json!({
        "id": here.to_string(), "signed_in_at": 3_600_000_u64, "last_used_at": 7_200_000_u64,
    });
    if !mine.is_null() {
        own["name"] = mine;
    }
    serde_json::json!({
        "current": here.to_string(),
        "sessions": [
            own,
            { "id": there.to_string(), "name": wire(PHONE, &there, key),
              "last_used_at": 3_600_000_u64 },
        ],
    })
}

const ROOT: &str = "https://relay.test/api/sessions";

/// `SYNC-382`: a device the relay holds no name of names itself, and one it
/// holds the right name of does not. The list opens the name of the other.
#[tokio::test]
async fn a_device_names_itself_once() {
    let (here, there) = (Id::<Session>::mint(), Id::<Session>::mint());
    let key = key(7);
    let named = wire(LAPTOP, &here, &key);
    let stale = wire(PHONE, &here, &key);
    for (mine, writes) in [
        (serde_json::Value::Null, true),
        (stale, true),
        (named, false),
    ] {
        let relay = Scripted::new([
            Ok((200, list(here, mine, there, &key))),
            Ok((204, serde_json::Value::Null)),
        ]);
        let auth = session("a", "r");
        let sessions = answer_via(&relay, &auth, &key, LAPTOP, SessionAsk::List)
            .await
            .unwrap();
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

/// `SYNC-382`: an end names its session, the end of the others names none,
/// and both answer the list after it. One another device ended first is no
/// failure.
#[tokio::test]
async fn an_end_is_answered_by_the_list_after_it() {
    let (here, there) = (Id::<Session>::mint(), Id::<Session>::mint());
    let key = key(7);
    for (ask, url, status) in [
        (SessionAsk::End(there), format!("{ROOT}/{there}"), 204),
        (SessionAsk::End(there), format!("{ROOT}/{there}"), 404),
        (SessionAsk::EndOthers, ROOT.to_owned(), 204),
    ] {
        let after = list(here, wire(LAPTOP, &here, &key), there, &key);
        let relay = Scripted::new([Ok((status, serde_json::json!({}))), Ok((200, after))]);
        let answer = answer_via(&relay, &session("a", "r"), &key, LAPTOP, ask).await;
        assert_eq!(answer.unwrap().len(), 2);
        assert_eq!(
            relay.calls(),
            [(Method::Delete, url), (Method::Get, ROOT.to_owned())]
        );
    }
    let relay = Scripted::new([Ok((500, serde_json::json!({})))]);
    let refused = answer_via(
        &relay,
        &session("a", "r"),
        &key,
        LAPTOP,
        SessionAsk::EndOthers,
    )
    .await;
    assert!(refused.is_err());
    assert_eq!(relay.calls().len(), 1, "a failed end reads no list");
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

/// `SYNC-384`: an ended session leaves no key and no token in the worker, and
/// the page is told once.
#[test]
fn an_ended_session_leaves_no_key_and_tells_the_page() {
    let (sink, rx) = crate::sink::LogicSink::channel();
    let mut state = SyncState::new(sink, http::Url::<http::RelayHost>::new(String::new()));
    state.master_seed = Some(MasterSeed::from_array([7; 32]));
    *state.tokens.borrow_mut() = session("a", "r").tokens.borrow_mut().take();
    state.handle_sync_event(crate::SyncEvent::SessionEnded);
    assert!(state.master_seed.is_none());
    assert!(state.tokens.borrow().is_none());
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
