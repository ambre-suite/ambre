use super::*;
use crate::http::scripted::{Scripted, session};
use ambre_bus::{RefusalCode, Role};
use ed25519_dalek::SigningKey;

/// The root the calls under test reach.
fn root() -> crate::http::Url<crate::http::ApiRoot> {
    crate::http::Url::<crate::http::ApiRoot>::of(
        crate::http::UrlScheme::Https,
        &crate::http::Url::<crate::http::RelayHost>::new("relay.test".to_owned()),
    )
}

/// A display name, as the relay writes one.
fn name(text: &str) -> ambre_core::Validated<ambre_core::DisplayName> {
    serde_json::from_value(serde_json::json!(text)).expect("a display name")
}

/// The decliner every decline test signs as.
fn decliner() -> Decliner {
    Decliner {
        author: crate::sharing::Author {
            user_id: Id::<User>::mint(),
            signing_key: SigningKey::from_bytes(&[4; 32]),
            member_keys: crate::sharing::test_member_keys(&FixedBytes::from_array([0; 32])),
        },
    }
}

/// The first entry of the log of `meta`, which a head names as its last.
fn first_entry(meta: Id<Meta>) -> ambre_protocol::MembershipEntry {
    let owner = SigningKey::from_bytes(&[6; 32]);
    membership_log::sign(
        membership_log::Draft {
            document: meta.document_id(),
            member: Id::<User>::mint(),
            member_key: FixedBytes::from_array(owner.verifying_key().to_bytes()),
            member_keys: crate::sharing::test_member_keys(&FixedBytes::from_array([6; 32])),
            wrap: None,
            act: ambre_protocol::MembershipAct::Create,
            role: Role::Owner,
            key: Some(DocumentKey::generate().id()),
        },
        membership_log::LogHead::EMPTY,
        Id::<User>::mint(),
        &owner,
    )
    .expect("sign")
}

/// The relay's listing of requests reads as one request per row, in its
/// order. Each names whoever added this user, and the others.
#[tokio::test]
async fn a_request_listing_reads_each_request_in_order() {
    let (first, second) = (Id::<Channel>::mint(), Id::<Channel>::mint());
    let (alice, bob) = (Id::<User>::mint(), Id::<User>::mint());
    let transport = Scripted::new([Ok((
        200,
        serde_json::json!({ "requests": [
            { "channel_id": first.to_string(), "meta_id": Id::<Meta>::mint().to_string(),
              "from": alice.to_string(), "from_name": "Alice", "peers": [] },
            { "channel_id": second.to_string(), "meta_id": Id::<Meta>::mint().to_string(),
              "from": bob.to_string(), "from_name": "Bob", "peers": ["Carol"] },
        ]}),
    ))]);
    let listed = list_direct_requests(&transport, &session("a", "r"), &root())
        .await
        .expect("listed");
    assert_eq!(
        listed,
        vec![
            DirectRequest {
                channel_id: first,
                from: alice,
                from_name: name("Alice"),
                peers: Vec::new(),
            },
            DirectRequest {
                channel_id: second,
                from: bob,
                from_name: name("Bob"),
                peers: vec![name("Carol")],
            },
        ]
    );
    assert_eq!(
        transport.calls(),
        vec![(
            http::Method::Get,
            "https://relay.test/api/channels/requests".to_owned()
        )]
    );
}

/// An accept posts once to its route. The relay's 204 reads as done, and a
/// 403 as a request that is gone. Any other refusal is a failure that keeps
/// the request.
#[tokio::test]
async fn an_accept_reads_the_verdict_of_the_relay() {
    let channel = Id::<Channel>::mint();
    let transport = Scripted::new([
        Ok((204, serde_json::Value::Null)),
        Ok((403, serde_json::json!({ "code": "FORBIDDEN" }))),
        Ok((500, serde_json::json!({ "code": "INTERNAL_ERROR" }))),
    ]);
    let auth = session("a", "r");
    let mut outcomes = Vec::new();
    for _ in 0..3 {
        outcomes.push(
            answer_direct_request(&transport, &auth, &root(), channel, &Answering::Accept).await,
        );
    }
    assert_eq!(
        outcomes,
        [
            AnswerOutcome::Done,
            AnswerOutcome::Gone,
            AnswerOutcome::Failed
        ]
    );
    let url = format!("https://relay.test/api/channels/{channel}/accept");
    assert_eq!(
        transport.calls(),
        vec![
            (http::Method::Post, url.clone()),
            (http::Method::Post, url.clone()),
            (http::Method::Post, url),
        ]
    );
}

/// A decline reads the head of the log of `meta`, then posts the revoke the
/// decliner signs of themself after it, with no key.
#[tokio::test]
async fn a_decline_signs_its_own_removal_after_the_served_head() {
    let (channel, meta) = (Id::<Channel>::mint(), Id::<Meta>::mint());
    let first = first_entry(meta);
    let head = serde_json::json!({
        "meta_id": meta.to_string(),
        "role": Role::Editor,
        "length": 1,
        "last": membership_log::encode(&first).expect("encode"),
    });
    let transport = Scripted::new([Ok((200, head)), Ok((204, serde_json::Value::Null))]);
    let decliner = decliner();
    let me = decliner.author.user_id;
    let outcome = answer_direct_request(
        &transport,
        &session("a", "r"),
        &root(),
        channel,
        &Answering::Decline(Box::new(decliner)),
    )
    .await;
    assert_eq!(outcome, AnswerOutcome::Done);
    let url = format!("https://relay.test/api/channels/{channel}/decline");
    assert_eq!(
        transport.calls(),
        vec![(http::Method::Get, url.clone()), (http::Method::Post, url)]
    );
    let sent = transport.sent.borrow();
    let body: serde_json::Value =
        serde_json::from_slice(sent[1].body.as_ref().expect("a body").1.as_bytes()).expect("json");
    let entry: ambre_core::Encoded<ambre_core::EncodedLogEntry> =
        serde_json::from_value(body["entry"].clone()).expect("an entry");
    let decoded = membership_log::decode(std::slice::from_ref(&entry));
    let [removal] = decoded.as_slice() else {
        panic!("one entry");
    };
    assert_eq!(removal.act, ambre_protocol::MembershipAct::Revoke);
    assert_eq!(
        (removal.document, removal.member, removal.key),
        (meta.document_id(), me, None)
    );
    assert_eq!(removal.position, ambre_core::Seq::new(1));
    assert_eq!(removal.previous, membership_log::digest(&first));
}

/// A decline whose head the relay refuses with a 403 posts nothing, and
/// reads as a request that is gone.
#[tokio::test]
async fn a_decline_of_a_request_gone_posts_nothing() {
    let channel = Id::<Channel>::mint();
    let transport = Scripted::new([Ok((403, serde_json::json!({ "code": "FORBIDDEN" })))]);
    let outcome = answer_direct_request(
        &transport,
        &session("a", "r"),
        &root(),
        channel,
        &Answering::Decline(Box::new(decliner())),
    )
    .await;
    assert_eq!(outcome, AnswerOutcome::Gone);
    assert_eq!(transport.calls().len(), 1);
}

/// A Sync state with no relay, whose events to Logic `rx` reads.
fn bare_state() -> (SyncState, ambre_bus::conduit::Receiver<LogicEvent>) {
    let (sink, rx) = LogicSink::channel();
    let state = SyncState::new(
        sink,
        crate::http::Url::<crate::RelayHost>::new(String::new()),
    );
    (state, rx)
}

/// Each open of the socket reads the requests again, as no
/// push tells of one. The answer reaches Logic as no request's, and one a
/// later listing overtook hands nothing on.
#[test]
fn a_socket_open_reads_the_requests_again() {
    let (mut state, rx) = bare_state();
    state.handle_sync_event(SyncEvent::WsOpened);
    state.handle_sync_event(SyncEvent::WsOpened);
    let latest = state.direct_requests_asked.latest();
    assert_eq!(latest, ambre_core::Seq::nth(2), "one listing per open");
    let alice = DirectRequest {
        channel_id: Id::<Channel>::mint(),
        from: Id::<User>::mint(),
        from_name: name("Alice"),
        peers: Vec::new(),
    };
    state.direct_requests_listed((None, ambre_core::Seq::nth(1)), Ok(Vec::new()));
    state.direct_requests_listed((None, latest), Ok(vec![alice.clone()]));
    let answered: Vec<_> = rx
        .try_iter()
        .filter_map(|event| match event {
            LogicEvent::Rest {
                id: None,
                evt: RestEvent::DirectRequests { requests },
            } => Some(requests),
            _ => None,
        })
        .collect();
    assert_eq!(answered, [vec![alice]]);
}

/// With no relay, an answer to a request reaches no one. Logic hears that it
/// failed, so the row the view held is settled.
#[test]
fn an_answer_with_no_relay_settles_as_failed() {
    let (state, rx) = bare_state();
    let channel_id = Id::<Channel>::mint();
    for answer in [DirectAnswer::Accept, DirectAnswer::Decline] {
        state.handle_answer_direct_request(ambre_core::Seq::nth(3), channel_id, answer);
        let heard: Vec<_> = rx.try_iter().collect();
        assert!(
            matches!(
                heard.as_slice(),
                [LogicEvent::Rest {
                    id: Some(id),
                    evt: RestEvent::DirectRequestAnswered {
                        channel_id: of,
                        answer: given,
                        outcome: AnswerOutcome::Failed,
                    },
                }] if *id == ambre_core::Seq::nth(3) && *of == channel_id && *given == answer
            ),
            "{heard:?}"
        );
    }
}

/// A departure whose log moved reads the log again, up to
/// [`ROTATION_TRIES`] times, and then hands on the refusal. Another refusal
/// ends it at the first try.
#[tokio::test]
async fn a_departure_tries_again_only_while_its_log_moves() {
    let meta = Id::<Meta>::mint();
    let last = membership_log::encode(&first_entry(meta)).expect("encode");
    let head = serde_json::json!({
        "meta_id": meta.to_string(), "role": "editor", "length": 1, "last": last
    });
    let tried = usize::try_from(ROTATION_TRIES.get()).unwrap();
    for (status, code, refusal, tries) in [
        (409, "LOG_MOVED", RefusalCode::LogMoved, tried),
        (403, "FORBIDDEN", RefusalCode::Forbidden, 1),
    ] {
        let answers = (0..=tried).flat_map(|_| {
            [
                Ok((200, head.clone())),
                Ok((status, serde_json::json!({ "error": code }))),
            ]
        });
        let relay = Scripted::new(answers);
        let (read, write) = (
            root().route("/read".to_owned()),
            root().route("/write".to_owned()),
        );
        let route = LeaveRoute {
            read: &read,
            write: (http::Method::Delete, &write),
            elsewhere: ambre_protocol::Elsewhere::Uncapped,
        };
        let ended = depart(&relay, &session("a", "r"), &decliner().author, route).await;
        assert!(ended.is_err_and(|e| e.is(refusal)), "{code}");
        assert_eq!(relay.calls().len(), 2 * tries, "{code}");
    }
}
