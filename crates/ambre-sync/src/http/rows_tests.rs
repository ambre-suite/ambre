use super::scripted::{Scripted, renewed, session};
use super::*;

/// A URL prints its kind and its text, and a failure its variant: the log
/// reads technical text, and the view makes the words.
#[test]
fn a_url_and_a_failure_print_what_a_log_reads() {
    let url = Url::<RelayHost>::new("https://relay.test".to_owned());
    assert_eq!(format!("{url:?}"), r#"RelayHost("https://relay.test")"#);
    assert_eq!(
        Failed::local(ambre_core::LocalFailure::NoRelay).to_string(),
        "Local(NoRelay)"
    );
}

/// `SYNC-277`, audit `W206`: a meter takes bytes up to its ceiling, and
/// refuses the chunk that passes it, before the chunk is kept.
#[test]
fn a_body_meter_refuses_the_chunk_past_its_ceiling() {
    let ceiling = ambre_core::Count::<ambre_core::Octets>::new(10);
    let mut meter = BodyMeter::new(ceiling);
    assert!(meter.take(ambre_core::Count::new(6)).is_ok());
    assert!(
        meter.take(ambre_core::Count::new(4)).is_ok(),
        "the ceiling itself"
    );
    assert!(matches!(
        meter.take(ambre_core::Count::new(1)),
        Err(TransportError::Oversized(c)) if c == ceiling
    ));
}

/// `SYNC-277`, audit `W206`: an answer whose body passes the ceiling of
/// its request is no answer, whatever transport read it. An object
/// request holds a larger ceiling than a relay answer.
#[tokio::test]
async fn an_answer_past_its_ceiling_is_no_answer() {
    let large = "a".repeat(17 * 1024 * 1024);
    let transport = Scripted::new([
        Ok((200, serde_json::json!(large.clone()))),
        Ok((200, serde_json::json!(large))),
    ]);
    let answer = Outgoing::new(Method::Get, Target::relay("https://relay.test/api/x"));
    assert_eq!(answer.ceiling, ambre_core::Count::new(16_777_216), "16 MiB");
    assert!(matches!(
        exchange(&transport, &answer).await,
        Err(HttpError::NoAnswer {
            reason: TransportError::Oversized(_),
            ..
        })
    ));
    let object = Outgoing {
        ceiling: OBJECT_CEILING,
        ..answer
    };
    assert!(exchange(&transport, &object).await.is_ok());
}

/// `SYNC-277`: a download from the store reads under the ceiling of an
/// object. A snapshot past the ceiling of a relay answer still opens.
#[tokio::test]
async fn a_download_from_the_store_holds_the_ceiling_of_an_object() {
    let large = "a".repeat(17 * 1024 * 1024);
    let transport = Scripted::new([Ok((200, serde_json::json!(large)))]);
    let link = ambre_core::Credential::<ambre_core::PresignedUrl>::new(
        "https://store.test/bucket/object".to_owned(),
    );
    let body = fetch_bytes_via(&transport, &link).await.expect("an object");
    assert_eq!(
        body.as_bytes().len(),
        17 * 1024 * 1024 + 2,
        "the JSON quotes"
    );
    assert_eq!(
        transport.sent.borrow().first().map(|sent| sent.ceiling),
        Some(OBJECT_CEILING)
    );
}

/// The refusal of a `GET` or a `POST`, as the relay's answer builds it.
fn refusal(method: &str, url: &str, status: u16, code: Option<RefusalCode>) -> HttpError {
    let method = if method == "GET" {
        Method::Get
    } else {
        Method::Post
    };
    HttpError::refused(method, &Target::relay(url), HttpStatus::new(status), code)
}

/// A relay on this machine speaks plain HTTP, and any other relay TLS, so
/// a remote relay never sees a request in the clear. Two addresses are
/// one address only when their text is.
#[test]
fn only_a_relay_on_this_machine_speaks_plain_http() {
    let scheme = |host: &str| UrlScheme::of(&Url::<RelayHost>::new(host.to_owned()));
    assert_eq!(scheme("localhost:3000"), UrlScheme::Http);
    assert_eq!(scheme("127.0.0.1:3000"), UrlScheme::Http);
    assert_eq!(scheme("relay.example"), UrlScheme::Https);
    let host = Url::<RelayHost>::new("relay.example".to_owned());
    assert!(host == host.clone());
    assert!(host != Url::<RelayHost>::new("other.example".to_owned()));
}

/// `SYNC-271`: the protocol of the page picks the scheme. A stack served
/// over TLS on this machine is reached over TLS. A page served in the
/// clear on another host is reached in the clear.
#[test]
fn the_scheme_of_the_page_wins_over_the_host() {
    let page = |scheme: Option<UrlScheme>, host: &str| {
        UrlScheme::of_page(scheme, &Url::<RelayHost>::new(host.to_owned()))
    };
    assert_eq!(
        page(Some(UrlScheme::Https), "localhost:8443"),
        UrlScheme::Https
    );
    assert_eq!(
        page(Some(UrlScheme::Https), "127.0.0.1:8443"),
        UrlScheme::Https
    );
    assert_eq!(
        page(Some(UrlScheme::Http), "192.168.1.20:8080"),
        UrlScheme::Http
    );
    assert_eq!(page(None, "localhost:3000"), UrlScheme::Http);
    assert_eq!(page(None, "relay.example"), UrlScheme::Https);
}

/// An answer body becomes a fetched blob with every byte kept, and each
/// prints its role and its length alone.
#[test]
fn an_answer_body_becomes_a_fetched_blob() {
    let body = Payload::<HttpBody>::new(b"token".to_vec());
    assert_eq!(format!("{body:?}"), "HttpBody(5 bytes)");
    let blob: Payload<crate::pipeline::FetchedBlob> = body.into_role();
    assert_eq!(blob, b"token");
    assert_eq!(format!("{blob:?}"), "FetchedBlob(5 bytes)");
}

/// The relay's JSON `bool` reads as a [`ambre_core::Creation`] and an
/// `SYNC-181`: the client reads the number the relay sends, on the
/// relay's clock. The relay half is `ambre_server::routes::tests::
/// handler_tests::a_listed_document_sends_its_update_time_as_relay_milliseconds`,
/// which pins the same number.
#[test]
fn a_listed_document_reads_its_update_time_unchanged() {
    let document = Id::<Document>::mint();
    let listed: DocumentListResponse = serde_json::from_value(serde_json::json!({
        "documents": [{
            "id": document.to_string(), "doc_type": "prose", "role": "owner",
            "updated_at": 1_767_312_245_123_u64,
        }],
    }))
    .expect("a listing");
    let listing = listed.read();
    let entry = listing.read.first().expect("one entry");
    assert_eq!(
        entry.updated_at,
        ambre_core::Instant::<ambre_core::Relayed>::new(1_767_312_245_123)
    );
    let text: DocumentListResponse = serde_json::from_value(serde_json::json!({
        "documents": [{
            "id": document.to_string(), "doc_type": "prose", "role": "owner",
            "updated_at": "2026-01-02T00:04:05.123+00:00",
        }],
    }))
    .expect("a listing");
    let text = text.read();
    assert!(
        text.read.is_empty() && text.unreadable == [Some(document)],
        "a text time is refused, never read as the epoch"
    );
}

/// `SYNC-386`: a row of the trash reads as a listed one, with the date of its
/// delete, the date of its erasure and its bytes. A row of the home, and one
/// of an older relay, reads with none of them.
#[test]
fn a_row_of_the_trash_reads_its_dates_and_its_bytes() {
    let row = |extra: serde_json::Value| {
        let mut row = serde_json::json!({
            "id": Id::<Document>::mint().to_string(), "doc_type": "prose", "role": "owner",
            "updated_at": 1_u64,
        });
        if let (Some(row), Some(extra)) = (row.as_object_mut(), extra.as_object()) {
            row.extend(extra.clone());
        }
        let listed: DocumentListResponse =
            serde_json::from_value(serde_json::json!({ "documents": [row] })).expect("a listing");
        listed.read().read.remove(0)
    };
    let at = ambre_core::Instant::<ambre_core::Relayed>::new;
    let trashed = row(serde_json::json!({
        "trashed_at": 5_u64, "expires_at": 9_u64, "stored_bytes": 640_u64,
    }));
    assert_eq!(trashed.trashed_at, Some(at(5)));
    assert_eq!(trashed.expires_at, Some(at(9)));
    assert_eq!(
        trashed.stored_bytes,
        Some(ambre_core::Count::<ambre_core::Octets>::new(640))
    );
    let live = row(serde_json::json!({}));
    assert_eq!((live.trashed_at, live.stored_bytes), (None, None));
}

/// `SYNC-342`, `CHROME-588`: one entry that does not read drops alone,
/// and its document is read for the console. A key wrapped before the
/// version byte keeps its refusal, so the entry never reads with a key of
/// that layout. An entry whose id does not read either drops with no
/// name.
#[test]
fn an_unreadable_listed_entry_is_dropped_and_the_others_read() {
    let kept = Id::<Document>::mint();
    let old = Id::<Document>::mint();
    let unversioned =
        ambre_core::Encoded::<ambre_core::WrappedDocKey>::new(vec![7; 104]).to_base64();
    let listed: DocumentListResponse = serde_json::from_value(serde_json::json!({
        "documents": [
            {
                "id": old.to_string(), "doc_type": "prose", "role": "owner",
                "updated_at": 1_u64, "doc_key_enc": unversioned,
            },
            {
                "id": kept.to_string(), "doc_type": "trame", "role": "owner",
                "updated_at": 2_u64,
            },
            { "id": "not an id", "doc_type": "prose" },
        ],
    }))
    .expect("the listing reads, whatever one entry holds");
    let listing = listed.read();
    let read: Vec<Id<Document>> = listing.read.iter().map(|entry| entry.id).collect();
    assert_eq!(read, [kept], "the other entry reads");
    assert_eq!(listing.unreadable, [Some(old), None]);
}

/// [`ambre_core::activity::Activity`]: the answers keep the shape the relay writes.
#[test]
fn a_relay_bool_reads_as_its_flag() {
    use ambre_core::{Creation, activity::Activity};
    let segment = Id::<Segment>::mint();
    let document = Id::<Document>::mint();
    let channel = Id::<Channel>::mint();
    let closed: ClosedSegmentResponse = serde_json::from_value(serde_json::json!({
        "active": segment.to_string(), "created": true,
    }))
    .expect("a close answer");
    assert_eq!(closed.created, Creation::Created);
    let amended: AmendmentsResponse = serde_json::from_value(serde_json::json!({
        "amendments": document.to_string(), "created": false,
    }))
    .expect("an amendments answer");
    assert_eq!(amended.created, Creation::Existing);
    let thread: ThreadResponse = serde_json::from_value(serde_json::json!({
        "thread": document.to_string(), "created": true,
    }))
    .expect("a thread answer");
    assert_eq!(thread.created, Creation::Created);
    let direct: DirectMessageResponse = serde_json::from_value(serde_json::json!({
        "channel_id": channel.to_string(), "created": false,
    }))
    .expect("a direct message answer");
    assert_eq!(direct.created, Creation::Existing);
    let entry: ActivityEntry = serde_json::from_value(serde_json::json!({
        "channel_id": channel.to_string(), "document_id": document.to_string(),
        "kind": "segment", "active": true,
    }))
    .expect("an activity entry");
    assert_eq!(entry.active, Activity::Active);
}

/// `SYNC-179`: a query value reaches the relay as the text it was, each
/// reserved character, the percent sign, a space and a non-ASCII letter
/// encoded.
#[test]
fn a_query_value_is_percent_encoded_whole() {
    let url = Url::<ApiRoot>::of(
        UrlScheme::Https,
        &Url::<RelayHost>::new("relay.test".to_owned()),
    )
    .route("/users/search")
    .query(QueryKey::Query, "a&b=c#d+e%f g@h-\u{e9}~");
    assert_eq!(
        url.as_str(),
        "https://relay.test/api/users/search?query=a%26b%3Dc%23d%2Be%25f%20g%40h-%C3%A9~"
    );
}

/// `SYNC-292`: an error on a search shows the route, never the address
/// the query searched, encoded or not.
#[test]
fn an_error_on_a_search_shows_no_searched_address() {
    let url = Url::<ApiRoot>::of(
        UrlScheme::Https,
        &Url::<RelayHost>::new("relay.test".to_owned()),
    )
    .route("/users/search")
    .query(QueryKey::Query, "ada@example.org");
    let target = Target::from(&url);
    let refused = HttpError::refused(Method::Get, &target, HttpStatus::new(500), None);
    for shown in [refused.to_string(), target.shown().to_string()] {
        assert!(shown.contains("/api/users/search"), "{shown}");
        for leak in ["ada", "example.org", "%40", "query="] {
            assert!(!shown.contains(leak), "{shown} shows {leak}");
        }
    }
}

fn is_setup_refusal(error: &HttpError) -> bool {
    error.is(RefusalCode::SetupRequired)
}

fn is_forbidden(error: &HttpError) -> bool {
    error.is(RefusalCode::Forbidden)
}

fn is_members_changed(error: &HttpError) -> bool {
    error.is(RefusalCode::MembersChanged)
}

fn is_key_changed(error: &HttpError) -> bool {
    error.is(RefusalCode::KeyChanged)
}

fn is_log_moved(error: &HttpError) -> bool {
    error.is(RefusalCode::LogMoved)
}

fn is_conflict(error: &HttpError) -> bool {
    error.is_conflict()
}

fn is_unknown_word(error: &HttpError) -> bool {
    error.failure()
        == ApiFailure::Unreadable {
            cause: UnreadableCause::UnknownWord,
        }
}

/// The `Authorization` value a request carried, if any.
fn bearer_of(request: &Outgoing) -> Option<String> {
    request
        .bearer
        .as_ref()
        .map(|token| token.present_bearer(str::to_owned))
}

/// A route the token travels to is built from the session's own API
/// root, so it names the relay and nothing else. A presigned storage link
/// is a `&str`, and no `*_auth` helper takes one.
/// A refusal keeps the relay's status and code as values, and reads as the
/// text it read before. A code the status does not carry is dropped.
#[test]
fn a_refusal_carries_its_status_and_code() {
    let url = "https://relay.example/api/documents/d/share";
    let changed = HttpError::refused(
        Method::Post,
        &Target::relay(url),
        HttpStatus::new(409),
        Some(RefusalCode::KeyChanged),
    );
    assert_eq!(
        changed.failure(),
        ApiFailure::Relay {
            status: HttpStatus::new(409),
            code: Some(RefusalCode::KeyChanged),
        }
    );
    assert_eq!(changed.to_string(), format!("POST {url}: KEY_CHANGED"));
    let plain = HttpError::refused(
        Method::Post,
        &Target::relay(url),
        HttpStatus::new(500),
        Some(RefusalCode::KeyChanged),
    );
    assert_eq!(plain.code(), None);
    assert_eq!(plain.failure().status(), Some(HttpStatus::new(500)));
    assert_eq!(plain.to_string(), format!("POST {url}: HTTP 500"));
    assert_eq!(
        HttpError::Local(ambre_core::LocalFailure::NoRelay).failure(),
        ApiFailure::Local(ambre_core::LocalFailure::NoRelay)
    );
}

#[tokio::test]
async fn a_relay_url_is_built_from_the_api_root() {
    let auth = session("access-1", "refresh-1");
    let url = auth.api_root().route("/documents/d").join("/members");
    assert_eq!(url.as_str(), "https://relay.test/api/documents/d/members");
    assert_eq!(url.to_string(), url.as_str());

    let transport = Scripted::new([Ok((200, serde_json::json!({ "ok": 1 })))]);
    let _: serde_json::Value = get_json_auth_via(&transport, &url, &auth).await.unwrap();
    let sent = transport.sent.borrow();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].url.reveal(), url.as_str());
    assert_eq!(bearer_of(&sent[0]).as_deref(), Some("Bearer access-1"));
}

/// `SYNC-062`: a request refused for an expired token renews the pair
/// once, with the refresh token alone. It then replays the same request
/// under the new token. Every request carries the per-request timeout.
#[tokio::test]
async fn a_refused_token_is_renewed_and_the_request_replayed_once() {
    let transport = Scripted::new([
        Ok((401, serde_json::json!({}))),
        Ok((200, renewed("access-2"))),
        Ok((200, serde_json::json!({ "ok": 1 }))),
    ]);
    let auth = session("access-1", "refresh-1");
    let url = &Url::<ApiRoot>::of(
        UrlScheme::Https,
        &Url::<RelayHost>::new("relay.test".to_owned()),
    )
    .route("/documents");

    let answer: serde_json::Value =
        post_json_auth_via(&transport, url, &serde_json::json!({ "n": 7 }), &auth)
            .await
            .unwrap();

    assert_eq!(answer, serde_json::json!({ "ok": 1 }));
    let sent = transport.sent.borrow();
    let [first, renewal, replay] = sent.as_slice() else {
        panic!("expected three requests, got {}", sent.len());
    };
    assert_eq!(bearer_of(first).as_deref(), Some("Bearer access-1"));
    assert_eq!(renewal.url.reveal(), "https://relay.test/api/auth/refresh");
    assert_eq!(
        bearer_of(renewal),
        None,
        "the renewal carries no access token"
    );
    let asked: serde_json::Value =
        serde_json::from_slice(renewal.body.as_ref().unwrap().1.as_bytes()).unwrap();
    assert_eq!(asked, serde_json::json!({ "refresh_token": "refresh-1" }));
    assert_eq!(bearer_of(replay).as_deref(), Some("Bearer access-2"));
    assert_eq!(
        (replay.method, replay.url.reveal(), &replay.body),
        (first.method, first.url.reveal(), &first.body)
    );
    assert!(sent.iter().all(|r| r.timeout == REQUEST_TIMEOUT));
}

/// `SYNC-177`: a sign-out revokes the refresh token at the relay, under
/// the access token. After a renewal it revokes the token the renewal
/// handed out, not the one it replaced.
#[tokio::test]
async fn a_sign_out_revokes_the_refresh_token_it_holds() {
    let body_of = |request: &Outgoing| -> serde_json::Value {
        serde_json::from_slice(request.body.as_ref().unwrap().1.as_bytes()).unwrap()
    };
    let logout = "https://relay.test/api/auth/logout";

    let transport = Scripted::new([Ok((200, serde_json::json!({})))]);
    session("access-1", "refresh-1")
        .revoke_via(&transport)
        .await
        .unwrap();
    let sent = transport.sent.take();
    let [only] = sent.as_slice() else {
        panic!("expected one request, got {}", sent.len());
    };
    assert_eq!((only.method, only.url.reveal()), (Method::Post, logout));
    assert_eq!(bearer_of(only).as_deref(), Some("Bearer access-1"));
    assert_eq!(
        body_of(only),
        serde_json::json!({ "refresh_token": "refresh-1" })
    );

    let transport = Scripted::new([
        Ok((401, serde_json::json!({}))),
        Ok((200, renewed("access-2"))),
        Ok((200, serde_json::json!({}))),
    ]);
    session("access-1", "refresh-1")
        .revoke_via(&transport)
        .await
        .unwrap();
    let sent = transport.sent.take();
    let [_, _, replay] = sent.as_slice() else {
        panic!("expected three requests, got {}", sent.len());
    };
    assert_eq!(replay.url.reveal(), logout);
    assert_eq!(bearer_of(replay).as_deref(), Some("Bearer access-2"));
    assert_eq!(
        body_of(replay),
        serde_json::json!({ "refresh_token": "refresh-2" })
    );

    let refused = Scripted::new([Ok((500, serde_json::json!({})))]);
    assert!(
        session("a", "r").revoke_via(&refused).await.is_err(),
        "a refusal is reported"
    );
}

/// `SYNC-062`: the replay is the only one. A second refusal, or a renewal
/// the relay refuses, ends the request with an error.
#[tokio::test]
async fn a_request_is_replayed_at_most_once() {
    let url = &Url::<ApiRoot>::of(
        UrlScheme::Https,
        &Url::<RelayHost>::new("relay.test".to_owned()),
    )
    .route("/documents");
    let refused_twice = Scripted::new([
        Ok((401, serde_json::json!({}))),
        Ok((200, renewed("access-2"))),
        Ok((401, serde_json::json!({}))),
    ]);
    let auth = session("access-1", "refresh-1");
    let err = get_json_auth_via::<serde_json::Value>(&refused_twice, url, &auth)
        .await
        .unwrap_err();
    assert_eq!(err.to_string(), format!("GET {url}: HTTP 401"));
    assert_eq!(refused_twice.sent.borrow().len(), 3);

    let renewal_refused = Scripted::new([
        Ok((401, serde_json::json!({}))),
        Ok((401, serde_json::json!({}))),
    ]);
    let auth = session("access-1", "refresh-1");
    let err = get_json_auth_via::<serde_json::Value>(&renewal_refused, url, &auth)
        .await
        .unwrap_err();
    assert!(
        err.to_string().ends_with("/api/auth/refresh: HTTP 401"),
        "{err}"
    );
    assert_eq!(
        renewal_refused.sent.borrow().len(),
        2,
        "no replay without a token"
    );
}

/// The links of a chain read in order, and one that does not decode is
/// dropped: the walk stops before it.
#[test]
fn the_links_of_a_chain_read_in_order_and_drop_an_unreadable_one() {
    let document_id = Id::<Document>::mint();
    let signing_key = ed25519_dalek::SigningKey::from_bytes(&[7; 32]);
    let keys: Vec<_> = (0..3)
        .map(|_| ambre_crypto::DocumentKey::generate())
        .collect();
    let links: Vec<_> = keys
        .windows(2)
        .map(|pair| {
            crate::pipeline::seal_link(
                document_id,
                &pair[0],
                &pair[1],
                ambre_protocol::LogHead::EMPTY,
                &signing_key,
            )
            .expect("seal")
        })
        .collect();
    let mut texts: Vec<_> = links
        .iter()
        .map(|l| encode_link(l).expect("encode"))
        .collect();
    texts.insert(1, ambre_core::Encoded::new(b"not a link".to_vec()));
    let read = decode_links(KeyLinksResponse { links: texts });
    assert_eq!(read, links);
}

/// An upload to a presigned link carries the sealed bytes whole, as
/// octets, and nothing else (`SYNC-049`).
#[tokio::test]
async fn an_upload_carries_the_sealed_blob_as_its_body() {
    let link = ambre_core::Credential::<ambre_core::PresignedUrl>::new(
        "https://store.test/bucket/object".to_owned(),
    );
    let blob = crate::pipeline::object_blob(
        &ambre_core::Payload::new(b"media".to_vec()),
        &ambre_core::Aad::of(b"aad"),
        &ambre_crypto::DocumentKey::generate(),
        &ed25519_dalek::SigningKey::from_bytes(&[7; 32]),
    )
    .expect("seal");
    let store = Scripted::new([Ok((200, serde_json::json!({})))]);
    put_sealed_via(&store, &link, &blob).await.expect("stored");
    let sent = store.sent.borrow();
    let [request] = sent.as_slice() else {
        panic!("one request");
    };
    assert_eq!(request.method, Method::Put);
    assert!(request.bearer.is_none(), "the link is its own credential");
    let (kind, body) = request.body.as_ref().expect("a body");
    assert_eq!(*kind, ContentType::Octets);
    assert_eq!(body.as_bytes(), blob.as_bytes());
}

/// A transport that yields once before each answer, as a network does,
/// so two requests in flight interleave.
struct Yielding(Scripted);

impl Transport for Yielding {
    async fn send(&self, request: &Outgoing) -> Result<Incoming, TransportError> {
        tokio::task::yield_now().await;
        self.0.send(request).await
    }

    async fn elapse(&self, span: TimeSpan<Ms>) {
        self.0.elapse(span).await;
    }
}

/// The bodies of the renewals `transport` sent, in order.
fn renewals(transport: &Scripted) -> Vec<serde_json::Value> {
    transport
        .sent
        .borrow()
        .iter()
        .filter(|r| r.url.reveal().ends_with("/api/auth/refresh"))
        .map(|r| serde_json::from_slice(r.body.as_ref().unwrap().1.as_bytes()).unwrap())
        .collect()
}

/// `SYNC-184`: two requests refused for one expired token renew the pair
/// once. The second waits for the renewal in flight and replays under its
/// token, where a renewal of its own would reuse a spent refresh token.
#[tokio::test]
async fn two_refusals_of_one_token_renew_the_pair_once() {
    let transport = Yielding(Scripted::new([
        Ok((401, serde_json::json!({}))),
        Ok((401, serde_json::json!({}))),
        Ok((200, renewed("access-2"))),
        Ok((200, serde_json::json!({ "ok": 1 }))),
        Ok((200, serde_json::json!({ "ok": 2 }))),
    ]));
    let auth = session("access-1", "refresh-1");
    let url = &Url::<ApiRoot>::of(
        UrlScheme::Https,
        &Url::<RelayHost>::new("relay.test".to_owned()),
    )
    .route("/documents");

    let (first, second) = futures_util::future::join(
        get_json_auth_via::<serde_json::Value>(&transport, url, &auth),
        get_json_auth_via::<serde_json::Value>(&transport, url, &auth),
    )
    .await;

    assert!(first.is_ok() && second.is_ok(), "{first:?} {second:?}");
    assert_eq!(
        renewals(&transport.0),
        [serde_json::json!({ "refresh_token": "refresh-1" })]
    );
    let sent = transport.0.sent.borrow();
    let replays: Vec<_> = sent.iter().skip(3).filter_map(bearer_of).collect();
    assert_eq!(replays, ["Bearer access-2", "Bearer access-2"]);
}

/// `SYNC-183`: a renewal ahead of the expiry replaces the pair with the
/// relay's answer and its announced lifetime. A request after it carries
/// the new token and meets no refusal.
#[tokio::test]
async fn a_renewal_ahead_of_the_expiry_spares_the_refusal() {
    let transport = Scripted::new([
        Ok((
            200,
            serde_json::json!({
                "access_token": "access-2",
                "refresh_token": "refresh-2",
                "access_expires_in": 600,
            }),
        )),
        Ok((200, serde_json::json!({ "ok": 1 }))),
    ]);
    let auth = session("access-1", "refresh-1");
    let url = &Url::<ApiRoot>::of(
        UrlScheme::Https,
        &Url::<RelayHost>::new("relay.test".to_owned()),
    )
    .route("/documents");

    let stale = auth.access_token().unwrap();
    auth.renew_via(&transport, &stale).await.unwrap();
    assert_eq!(
        auth.tokens.borrow().as_ref().map(TokenPair::lifetime),
        Some(TimeSpan::<Sec>::new(600))
    );
    // The pair is renewed already: a late caller with the old token
    // sends nothing.
    auth.renew_via(&transport, &stale).await.unwrap();
    get_json_auth_via::<serde_json::Value>(&transport, url, &auth)
        .await
        .unwrap();

    let sent = transport.sent.borrow();
    let [renewal, request] = sent.as_slice() else {
        panic!("expected two requests, got {}", sent.len());
    };
    assert!(renewal.url.reveal().ends_with("/api/auth/refresh"));
    assert_eq!(bearer_of(request).as_deref(), Some("Bearer access-2"));
}

/// `SYNC-185`: a renewal ahead of the expiry that fails leaves the pair in
/// place. The refusal that follows renews it, and the request is
/// replayed.
#[tokio::test]
async fn a_failed_renewal_ahead_falls_back_to_the_refusal() {
    let transport = Scripted::new([
        Ok((500, serde_json::json!({}))),
        Ok((401, serde_json::json!({}))),
        Ok((200, renewed("access-2"))),
        Ok((200, serde_json::json!({ "ok": 1 }))),
    ]);
    let auth = session("access-1", "refresh-1");
    let url = &Url::<ApiRoot>::of(
        UrlScheme::Https,
        &Url::<RelayHost>::new("relay.test".to_owned()),
    )
    .route("/documents");

    let stale = auth.access_token().unwrap();
    assert!(auth.renew_via(&transport, &stale).await.is_err());
    assert!(auth.holds(&stale), "the pair stays");
    get_json_auth_via::<serde_json::Value>(&transport, url, &auth)
        .await
        .unwrap();
    assert_eq!(
        renewals(&transport),
        [
            serde_json::json!({ "refresh_token": "refresh-1" }),
            serde_json::json!({ "refresh_token": "refresh-1" }),
        ]
    );
}

/// A presigned link is its own credential. A failed upload or download
/// reads with no byte of its query, because the text reaches a log and a
/// toast.
#[tokio::test]
async fn a_failed_presigned_request_reads_without_its_signature() {
    let link = ambre_core::Credential::<ambre_core::PresignedUrl>::new(
        "https://store.test/bucket/object?X-Amz-Signature=secret-sig".to_owned(),
    );
    let blob = crate::pipeline::object_blob(
        &ambre_core::Payload::new(b"media".to_vec()),
        &ambre_core::Aad::of(b"aad"),
        &ambre_crypto::DocumentKey::generate(),
        &ed25519_dalek::SigningKey::from_bytes(&[7; 32]),
    )
    .expect("seal");
    let refused = Scripted::new([Ok((403, serde_json::json!({})))]);
    let error = put_sealed_via(&refused, &link, &blob).await.unwrap_err();
    let unanswered = Scripted::new([Err("network down".to_owned())]);
    let silent = put_sealed_via(&unanswered, &link, &blob).await.unwrap_err();
    for text in [error.to_string(), silent.to_string()] {
        assert!(!text.contains("secret-sig"), "{text}");
        assert!(
            text.starts_with("PUT https://store.test/bucket/object"),
            "{text}"
        );
    }
}

/// `SYNC-071`: a request the relay never answers ends with an error once
/// its deadline passes. It is sent once, and nothing is replayed.
#[tokio::test]
async fn a_request_with_no_answer_is_abandoned_at_its_deadline() {
    let transport = Scripted::default();
    transport.silent.set(true);
    let url = &Url::<ApiRoot>::of(
        UrlScheme::Https,
        &Url::<RelayHost>::new("relay.test".to_owned()),
    )
    .route("/documents");

    let error = post_json_auth_via::<_, serde_json::Value>(
        &transport,
        url,
        &serde_json::json!({}),
        &session("access-1", "refresh-1"),
    )
    .await
    .unwrap_err();

    assert_eq!(
        error.to_string(),
        format!("POST {url}: no answer within {} ms", REQUEST_TIMEOUT.get())
    );
    assert_eq!(transport.calls(), [(Method::Post, url.to_string())]);
    assert_eq!(*transport.waited.borrow(), [REQUEST_TIMEOUT]);
}

/// Each answer reads as what the caller acts on. A refusal keeps the
/// relay's code on the status that carries it, and a 404 is an absence.
/// A request with no answer names its method and its URL. None of them
/// renews the token or replays the request (`SYNC-099`).
#[tokio::test]
async fn each_answer_maps_to_its_error() {
    let url = &Url::<ApiRoot>::of(
        UrlScheme::Https,
        &Url::<RelayHost>::new("relay.test".to_owned()),
    )
    .route("/documents/d/members");
    let auth = session("access-1", "refresh-1");
    let body = serde_json::json!({});
    let answer = |status: u16, code: RefusalCode| {
        Ok((status, serde_json::json!({ "error": code.as_str() })))
    };
    let transport = Scripted::new([
        answer(409, RefusalCode::MembersChanged),
        answer(403, RefusalCode::SetupRequired),
        answer(500, RefusalCode::SetupRequired),
        Ok((404, serde_json::json!({}))),
        Err("network down".to_owned()),
    ]);
    let send = || send_json_auth_via(&transport, Method::Patch, url, &body, &auth);

    assert!(is_members_changed(&send().await.unwrap_err()));
    assert!(is_setup_refusal(&send().await.unwrap_err()));
    assert_eq!(
        send().await.unwrap_err().to_string(),
        format!("PATCH {url}: HTTP 500")
    );
    let absent = get_json_opt_via::<serde_json::Value>(&transport, url, &auth).await;
    assert_eq!(absent, Ok(None));
    assert_eq!(
        send().await.unwrap_err().to_string(),
        format!("PATCH {url}: network down")
    );
    assert_eq!(transport.calls().len(), 5, "one request per answer");
    assert!(
        transport
            .calls()
            .iter()
            .all(|(_, called)| called == url.as_str())
    );
}

/// Holds `SRV-181`: a write answer reads the relay's typed body, beside
/// any other field. Only the outcome of the write asked passes.
#[test]
fn a_write_answer_passes_the_outcome_asked_alone() {
    use ambre_core::WriteStatus::{Confirmed, Revoked};
    let read = |body| serde_json::from_value::<WriteAnswer>(body).unwrap();
    let confirmed = serde_json::json!({ "status": "confirmed", "content_hash": "ab" });
    assert_eq!(read(confirmed.clone()).expect(Confirmed), Ok(()));
    let error = read(confirmed).expect(Revoked).unwrap_err();
    assert_eq!(
        error,
        HttpError::Local(ambre_core::LocalFailure::UnexpectedAnswer)
    );
}

/// Holds `SYNC-152`: an answer naming a word this build does not know
/// reads as one. An adapter or a derived enum may refuse it. A malformed
/// identifier or a missing field does not read as one.
#[tokio::test]
async fn only_an_unknown_word_reads_as_one() {
    #[derive(Debug, serde::Deserialize)]
    struct Row {
        #[serde(with = "ambre_core::serde_id::text")]
        _user_id: Id<User>,
        #[serde(with = "ambre_core::serde_enums::role")]
        _role: ambre_core::Role,
        _status: ambre_core::SnapshotStatus,
    }
    let url = &Url::<ApiRoot>::of(
        UrlScheme::Https,
        &Url::<RelayHost>::new("relay.test".to_owned()),
    )
    .route("/documents/d/members");
    let auth = session("access-1", "refresh-1");
    let user = &Id::<User>::mint().to_string();
    let row = |user: &str, role: &str, status: &str| {
        Ok((
            200,
            serde_json::json!({ "_user_id": user, "_role": role, "_status": status }),
        ))
    };
    let transport = Scripted::new([
        row(user, "editor", "self"),
        row(user, "auditor", "self"),
        row(user, "editor", "vouched"),
        row("not-an-id", "editor", "self"),
        Ok((200, serde_json::json!({ "_user_id": user }))),
    ]);
    let read = || get_json_auth_via::<Row>(&transport, url, &auth);

    assert!(read().await.is_ok());
    assert!(is_unknown_word(&read().await.unwrap_err()), "a role");
    assert!(is_unknown_word(&read().await.unwrap_err()), "a status");
    assert!(!is_unknown_word(&read().await.unwrap_err()), "an id");
    assert!(!is_unknown_word(&read().await.unwrap_err()), "a field");
}

/// Only a 403 carrying the setup code reads as a setup refusal, and no
/// URL makes another status read as one (`SYNC-134`).
#[test]
fn only_a_setup_refusal_reads_as_one() {
    use RefusalCode::{Forbidden, SetupRequired};
    let url = "https://relay.example/api/documents";
    assert!(is_setup_refusal(&refusal(
        "GET",
        url,
        403,
        Some(SetupRequired)
    )));
    assert!(!is_setup_refusal(&refusal(
        "GET",
        url,
        403,
        Some(Forbidden)
    )));
    assert!(!is_setup_refusal(&refusal("GET", url, 403, None)));
    assert!(!is_setup_refusal(&refusal(
        "GET",
        url,
        500,
        Some(SetupRequired)
    )));
    let crafted = "https://relay.example/api/users/search?q=: SETUP_REQUIRED";
    assert!(!is_setup_refusal(&refusal("GET", crafted, 500, None)));
}

/// Only a 403 carrying the forbidden code reads as a want of access. A
/// setup refusal, a bare 403 and another status do not.
#[test]
fn only_a_forbidden_refusal_reads_as_one() {
    use RefusalCode::{Forbidden, SetupRequired};
    let url = "https://relay.example/api/channels/c/documents";
    assert!(is_forbidden(&refusal("GET", url, 403, Some(Forbidden))));
    assert!(!is_forbidden(&refusal(
        "GET",
        url,
        403,
        Some(SetupRequired)
    )));
    assert!(!is_forbidden(&refusal("GET", url, 403, None)));
    assert!(!is_forbidden(&refusal("GET", url, 404, Some(Forbidden))));
}

/// A 409 with no code of its own reads as a conflict, and no other status
/// or code does.
#[test]
fn a_bare_409_reads_as_a_conflict() {
    let url = "https://relay.example/api/channels/c/segments/s/lease";
    assert!(is_conflict(&refusal("POST", url, 409, None)));
    assert!(is_conflict(&refusal(
        "POST",
        url,
        409,
        Some(RefusalCode::Conflict)
    )));
    assert!(!is_conflict(&refusal(
        "POST",
        url,
        409,
        Some(RefusalCode::LogMoved)
    )));
    assert!(!is_conflict(&refusal("POST", url, 500, None)));
}

/// A 409 keeps the code of a membership or a key that moved, and no other
/// status or code reads as either (`SYNC-143`).
#[test]
fn a_moved_membership_or_key_reads_as_its_own_refusal() {
    use RefusalCode::{Conflict, KeyChanged, LogMoved, MembersChanged};
    let url = "https://relay.example/api/documents/d/revoke";
    assert!(is_members_changed(&refusal(
        "POST",
        url,
        409,
        Some(MembersChanged)
    )));
    assert!(is_key_changed(&refusal("POST", url, 409, Some(KeyChanged))));
    assert!(is_log_moved(&refusal("POST", url, 409, Some(LogMoved))));
    assert!(!is_members_changed(&refusal(
        "POST",
        url,
        409,
        Some(Conflict)
    )));
    assert!(!is_members_changed(&refusal(
        "POST",
        url,
        500,
        Some(MembersChanged)
    )));
    assert!(!is_key_changed(&refusal(
        "POST",
        url,
        409,
        Some(MembersChanged)
    )));
}

/// Holds `SRV-182`: Sync reads the refusal's code from its closed set. A
/// code this build does not hold reads as the bare status, never as a
/// moved membership.
#[tokio::test]
async fn a_refusal_code_outside_the_set_reads_as_its_status() {
    let url = &Url::<ApiRoot>::of(
        UrlScheme::Https,
        &Url::<RelayHost>::new("relay.test".to_owned()),
    )
    .route("/documents/d/rotate");
    let auth = session("access-1", "refresh-1");
    let body = serde_json::json!({});
    let transport = Scripted::new([
        Ok((
            409,
            serde_json::json!({ "error": "LOG_MOVED", "message": "m" }),
        )),
        Ok((
            409,
            serde_json::json!({ "error": "QUOTA_EXCEEDED", "message": "m" }),
        )),
        Ok((
            409,
            serde_json::json!({ "error": "log_moved", "message": "m" }),
        )),
    ]);
    let send = || send_json_auth_via(&transport, Method::Post, url, &body, &auth);

    assert!(is_log_moved(&send().await.unwrap_err()));
    assert_eq!(
        send().await.unwrap_err().to_string(),
        format!("POST {url}: HTTP 409")
    );
    assert_eq!(
        send().await.unwrap_err().to_string(),
        format!("POST {url}: HTTP 409")
    );
}

/// A 507 carries the storage cap, which the worker keeps an upload for
/// (`SYNC-341`).
#[tokio::test]
async fn a_refusal_on_the_cap_reads_as_the_cap() {
    let url = &Url::<ApiRoot>::of(
        UrlScheme::Https,
        &Url::<RelayHost>::new("relay.test".to_owned()),
    )
    .route("/documents/d/media/upload-url");
    let auth = session("access-1", "refresh-1");
    let body = serde_json::json!({});
    let transport = Scripted::new([Ok((
        507,
        serde_json::json!({ "error": "STORAGE_FULL", "message": "m" }),
    ))]);
    let refused = send_json_auth_via(&transport, Method::Post, url, &body, &auth)
        .await
        .unwrap_err();
    assert!(is_capped(&refused.failure()));
    assert!(!is_capped(
        &refusal("POST", "u", 409, Some(RefusalCode::StorageFull)).failure()
    ));
}

/// An unlock finding no master material reads as a setup owed, not as a
/// corrupted account (`SYNC-134`).
#[test]
fn an_account_without_master_material_owes_its_setup() {
    let owed: MasterKeyResponse =
        serde_json::from_str(r#"{"master_key_enc":null,"master_key_salt":null}"#).unwrap();
    assert!(owed.setup_owed());
    let stored = serde_json::json!({
        "master_key_enc": ambre_core::Encoded::<ambre_core::WrappedMasterKey>::new(vec![1; 73]),
        "master_key_salt": ambre_core::FixedBytes::<ambre_core::MasterKeySalt>::from_array([2; 32]),
    });
    let stored: MasterKeyResponse = serde_json::from_value(stored).unwrap();
    assert!(!stored.setup_owed());
}

/// Both legs of an upload carry the keyed address and the sealed size,
/// and no other field: no media type, no plaintext hash (`SYNC-053`).
#[test]
fn an_upload_names_only_the_address_and_the_size() {
    let fields = |value: serde_json::Value| {
        let mut keys: Vec<String> = value
            .as_object()
            .expect("an object")
            .keys()
            .cloned()
            .collect();
        keys.sort();
        keys
    };
    let expected = ["content_hash", "size_bytes"];
    let ask = UploadUrlRequest {
        content_hash: ambre_core::Validated::<ambre_core::ContentHash>::parse("ab".repeat(32))
            .expect("a hash"),
        size: ambre_core::Count::<ambre_core::Octets>::new(64),
    };
    let confirm = ConfirmUploadRequest {
        content_hash: ambre_core::Validated::<ambre_core::ContentHash>::parse("ab".repeat(32))
            .expect("a hash"),
        size: ambre_core::Count::<ambre_core::Octets>::new(64),
    };
    assert_eq!(
        fields(serde_json::to_value(&ask).expect("serializes")),
        expected
    );
    assert_eq!(
        fields(serde_json::to_value(&confirm).expect("serializes")),
        expected
    );
}

/// The limits of the relay reach the client each under its own name, and a
/// relay that answers none leaves the client with none.
#[test]
fn the_limits_the_relay_answers_reach_the_client() {
    let answered: LimitsResponse = serde_json::from_value(serde_json::json!({
        "cap": { "cap_bytes": 1000, "stored_bytes": 40 },
        "retention_secs": 3600,
    }))
    .expect("the limits");
    assert_eq!(
        answered.limits(),
        ambre_bus::InstanceLimits {
            cap: Some(ambre_bus::StorageUse {
                cap: ambre_core::Count::new(1000),
                stored: ambre_core::Count::new(40),
            }),
            retention: Some(ambre_core::TimeSpan::new(3600)),
        }
    );
    let none: LimitsResponse = serde_json::from_value(serde_json::json!({})).expect("no limit");
    assert_eq!(none.limits(), ambre_bus::InstanceLimits::default());
}

/// An answer is one JSON value. White space may follow it, and anything else
/// refuses the whole answer.
#[tokio::test]
async fn an_answer_with_text_after_its_value_is_refused() {
    let auth = session("access-1", "refresh-1");
    let url = auth.api_root().route("/documents/d");
    for (body, read) in [("{} \n", true), ("{} {}", false), ("{}x", false)] {
        let answer: Result<serde_json::Value, _> =
            get_json_auth_via(&Scripted::body(body), &url, &auth).await;
        match answer {
            Ok(_) => assert!(read, "{body:?} holds more than one value"),
            Err(e) => assert!(
                !read && matches!(e, HttpError::Unreadable { .. }),
                "{body:?}: {e}"
            ),
        }
    }
}
