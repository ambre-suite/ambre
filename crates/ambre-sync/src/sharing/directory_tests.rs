use super::*;

/// The tries of a rotation as the tests count posts.
const ROTATION_TRIES: usize = super::ROTATION_TRIES.get() as usize;
use ambre_core::id::Meta;
use ambre_crypto::MasterSeed;
use x25519_dalek::PublicKey;

/// A deterministic (secret, public) X25519 pair for a fake peer.
fn keypair(seed: u8) -> (StaticSecret, FixedBytes<ambre_core::ExchangePublicKey>) {
    let xk = MasterSeed::from_array([seed; 32]).derive_exchange_key();
    let public = FixedBytes::from_array(PublicKey::from(&xk).to_bytes());
    (xk, public)
}

fn member(
    uid: &str,
    exchange_pub_key: FixedBytes<ambre_core::ExchangePublicKey>,
) -> http::DocumentMemberEntry {
    http::DocumentMemberEntry {
        user_id: Id::<User>::parse_str(uid).expect("a test id"),
        display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse("Member").unwrap(),
        email: "m@test.local".into(),
        signing_pub_key: http::ServedKey::of(crate::sharing::test_signing(&exchange_pub_key)),
        exchange_pub_key: http::ServedKey::of(exchange_pub_key),
        doc_key_enc: ambre_core::Encoded::new(Vec::new()),
        role: Role::Editor,
        wrapper_exchange_pub_key: http::ServedKey::of(exchange_pub_key),
        wrapper_signing_pub_key: http::ServedKey::default(),
        xwing_pub_key: http::ServedKey::of(crate::sharing::test_post_quantum(&exchange_pub_key).1),
        mldsa_pub_key: http::ServedKey::of(crate::sharing::test_post_quantum(&exchange_pub_key).2),
        consent: ambre_bus::Consent::Accepted,
        avatar: None,
    }
}

/// The document the pure wrap tests wrap a key of.
const TEST_DOC: Id<Document> = Id::<Document>::from_bytes([0x5d; 16]);

/// Decode helper: the inverse of `wrap_anchored_b64` for `document`,
/// used by recipients.
/// The copy of version 2 `doc_key_enc` of `document`, opened by the test
/// account of the exchange key of `recipient`, as `wrapper` wrapped it.
fn open_v2(
    recipient: &StaticSecret,
    wrapper: &FixedBytes<ambre_core::PublicKey>,
    document: Id<Document>,
    doc_key_enc: &ambre_core::Encoded<ambre_core::WrappedDocKey>,
) -> Result<(DocumentKey, Option<FixedBytes<EntryDigest>>), SyncError> {
    let own_pub = own_exchange_key(recipient);
    let own = OwnKeys::for_test(recipient.clone(), crate::sharing::test_signing(&own_pub));
    unwrap_own(
        &own,
        document,
        [(&own_pub, doc_key_enc, None, Some(wrapper))],
    )
}

/// The batch a test client of the exchange key `exchange` wraps through.
fn kem_wrapper(
    exchange: &FixedBytes<ambre_core::ExchangePublicKey>,
) -> ambre_crypto::kem_wrap::KemWrapper {
    ambre_crypto::kem_wrap::KemWrapper::new(crate::sharing::test_signing(exchange))
}

fn unwrap_b64(
    recipient: &StaticSecret,
    wrapper_pub: &FixedBytes<ambre_core::ExchangePublicKey>,
    document: Id<Document>,
    doc_key_enc: &ambre_core::Encoded<ambre_core::WrappedDocKey>,
) -> Result<DocumentKey, SyncError> {
    unwrap_anchor_b64(recipient, wrapper_pub, document, doc_key_enc).map(|(key, _)| key)
}

/// As [`unwrap_b64`], with the anchor sealed beside the key.
fn unwrap_anchor_b64(
    recipient: &StaticSecret,
    wrapper_pub: &FixedBytes<ambre_core::ExchangePublicKey>,
    document: Id<Document>,
    doc_key_enc: &ambre_core::Encoded<ambre_core::WrappedDocKey>,
) -> Result<(DocumentKey, Option<FixedBytes<EntryDigest>>), SyncError> {
    let own = own_exchange_key(recipient);
    unwrap_own(
        &crate::sharing::OwnKeys::test(recipient),
        document,
        [(&own, doc_key_enc, Some(wrapper_pub), None)],
    )
}

/// An exchange key that is not hex of the right width refuses the answer
/// that carries it when it is read. So no member row holds one.
#[test]
fn decode_exchange_pubkey_rejects_bad_input() {
    let read = |exchange_pubkey: String| {
        serde_json::from_value::<http::PubkeysResponse>(serde_json::json!({
            "signing_pubkey": "cd".repeat(32),
            "exchange_pubkey": exchange_pubkey, "xwing_pubkey": crate::sharing::xwing_hex(&exchange_pubkey), "mldsa_pubkey": crate::sharing::mldsa_hex(&exchange_pubkey),
        }))
    };
    assert!(read("not-hex".to_owned()).is_err());
    // 31 bytes -> wrong length.
    assert!(read("ab".repeat(31)).is_err());
    assert!(read("ab".repeat(32)).is_ok());
}

/// The test account of the exchange key `exchange`, as the recipient of a
/// copy of version 2.
fn recipient_of(exchange: &FixedBytes<ambre_core::ExchangePublicKey>) -> Recipient {
    Recipient {
        signing: crate::sharing::test_signing(exchange),
        xwing: crate::sharing::test_post_quantum(exchange).1,
    }
}

#[test]
fn invite_request_wraps_for_the_invitee_only() {
    let (my_xk, my_pub) = keypair(1);
    let (invitee_xk, invitee_pub_hex) = keypair(2);
    let (stranger_xk, _) = keypair(3);
    let doc_key = DocumentKey::generate();

    let inviter = crate::sharing::test_signing(&my_pub);
    let req = build_invite_request(
        inviter,
        &recipient_of(&invitee_pub_hex),
        TEST_DOC,
        InviteeName::Email("invitee@test.local".into()),
        &doc_key,
        Role::Editor,
        None,
        |_| Ok(None),
    )
    .expect("valid pubkey");

    assert_eq!(
        req.invitee_email.as_ref().map(ambre_core::Email::as_str),
        Some("invitee@test.local")
    );
    assert_eq!(req.invitee_id, None);
    assert_eq!(req.role, Role::Editor);
    // The invitee opens it under the inviter's signing key: succeeds.
    assert!(open_v2(&invitee_xk, &inviter, TEST_DOC, &req.doc_key_enc).is_ok());
    // A stranger cannot: its X-Wing key decapsulates another secret.
    assert!(open_v2(&stranger_xk, &inviter, TEST_DOC, &req.doc_key_enc).is_err());
    let _ = my_xk;
}

#[test]
fn invite_request_propagates_bad_pubkey() {
    let (_, my_pub) = keypair(1);
    // An X-Wing key that is no valid key, which the wrap refuses.
    let err = build_invite_request(
        crate::sharing::test_signing(&my_pub),
        &Recipient {
            signing: FixedBytes::from_array([0; 32]),
            xwing: FixedBytes::from_array([0xff; 1216]),
        },
        TEST_DOC,
        InviteeName::Email("x@y.z".into()),
        &DocumentKey::generate(),
        Role::Viewer,
        None,
        |_| Ok(None),
    );
    assert!(err.is_err());
}

/// A log that signs, for each of `members`, the exchange key its row
/// serves.
fn signed_by_the_log(members: &[http::DocumentMemberEntry]) -> Log {
    let signed: Vec<_> = members
        .iter()
        .filter_map(|m| Some((m.user_id, *m.exchange_pub_key.key()?)))
        .collect();
    crate::membership_log::tests::signing(&signed)
}

/// Holds `SYNC-198` and `SYNC-375`. A rotation wraps the next
/// key at version 2 for a row only under keys a valid entry of the log
/// signs. A row the relay adds, and a row whose key the relay swapped, each
/// get no copy and are reported by name. This client's own row needs its
/// entry too.
#[test]
fn a_rotation_wraps_for_no_exchange_key_the_log_does_not_sign() {
    let (_, my_pub) = keypair(1);
    let (alice_xk, alice_pub) = keypair(2);
    let (bob_signed_xk, bob_signed) = keypair(3);
    let (relay_xk, relay_pub) = keypair(4);
    let named = |name: &str, mut row: http::DocumentMemberEntry| {
        row.display_name = ambre_core::Validated::parse(name).unwrap();
        row
    };
    let me = || named("Me", member("10000000-0000-0000-0000-000000000000", my_pub));
    let alice = || {
        named(
            "Alice",
            member("20000000-0000-0000-0000-000000000000", alice_pub),
        )
    };
    // The relay serves its own key on Bob's row, and a row of its own.
    let bob = named(
        "Bob",
        member("30000000-0000-0000-0000-000000000000", relay_pub),
    );
    let mallory = named(
        "Mallory",
        member("40000000-0000-0000-0000-000000000000", relay_pub),
    );
    let log = crate::membership_log::tests::signing(&[
        (me().user_id, my_pub),
        (alice().user_id, alice_pub),
        (bob.user_id, bob_signed),
    ]);
    let rows = [me(), alice(), bob, mallory];
    let new_key = DocumentKey::generate();
    let rotator = crate::sharing::test_signing(&my_pub);
    let (entries, unwrapped) = rotate_entries_for(
        &mut kem_wrapper(&my_pub),
        TEST_DOC,
        &new_key,
        &AnchoredLog::assumed(log),
        &rows,
    );
    let wrapped: Vec<_> = entries.iter().map(|e| e.user_id).collect();
    assert_eq!(wrapped, [me().user_id, alice().user_id]);
    assert!(entries.iter().all(|e| is_version_2(&e.doc_key_enc)));
    let names: Vec<_> = unwrapped.iter().map(|n| n.as_str().to_owned()).collect();
    assert_eq!(names, ["Bob", "Mallory"]);
    // Alice opens her copy; the relay's key opens none, nor Bob's own.
    assert!(open_v2(&alice_xk, &rotator, TEST_DOC, &entries[1].doc_key_enc).is_ok());
    for entry in &entries {
        assert!(open_v2(&relay_xk, &rotator, TEST_DOC, &entry.doc_key_enc).is_err());
        assert!(open_v2(&bob_signed_xk, &rotator, TEST_DOC, &entry.doc_key_enc).is_err());
    }
    // A log that verifies nobody vouches for no row, this client's own too.
    let unanchored = Log::walk(
        Id::<Document>::from_bytes([7; 16]),
        None,
        &[],
        crate::membership_log::no_self_join,
    );
    let (entries, unwrapped) = rotate_entries_for(
        &mut kem_wrapper(&my_pub),
        TEST_DOC,
        &new_key,
        &AnchoredLog::assumed(unanchored),
        &[me(), alice()],
    );
    assert!(entries.is_empty());
    assert_eq!(unwrapped.len(), 2);
}

#[cfg(not(target_arch = "wasm32"))]
proptest::proptest! {
    /// Holds `SYNC-198` and `SYNC-375` over any mix of rows. A copy goes to a row exactly
    /// when the log signs the keys it serves, this client's own row
    /// included. Every other row is reported. Two paths agree: the rows the
    /// property marks, and the copies the rotation posts.
    #[test]
    fn a_copy_goes_to_a_signed_key_alone(kinds in proptest::collection::vec(0u8..4, 1..8)) {
        let (_, my_pub) = keypair(1);
        let mut rows = Vec::new();
        let mut signed = Vec::new();
        let mut expected = Vec::new();
        // One account holds one signing key: a second own row is signed.
        let first_own = kinds.iter().position(|kind| *kind == 3);
        for (place, kind) in kinds.iter().enumerate() {
            let kind = &if *kind == 3 && Some(place) != first_own { 0 } else { *kind };
            let seed = u8::try_from(place).unwrap() + 10;
            let (_, served) = keypair(seed);
            let uid = format!("{:08x}-0000-0000-0000-000000000000", place);
            // 0: signed, 1: injected, 2: swapped by the relay, 3: own.
            let row = member(&uid, if *kind == 3 { my_pub } else { served });
            match kind {
                0 => signed.push((row.user_id, served)),
                2 => signed.push((row.user_id, keypair(seed + 100).1)),
                3 => signed.push((row.user_id, my_pub)),
                _ => {}
            }
            if matches!(kind, 0 | 3) {
                expected.push(row.user_id);
            }
            rows.push(row);
        }
        let log = crate::membership_log::tests::signing(&signed);
        let (entries, unwrapped) =
            rotate_entries_for(&mut kem_wrapper(&my_pub), TEST_DOC, &DocumentKey::generate(), &AnchoredLog::assumed(log), &rows);
        let wrapped: Vec<_> = entries.iter().map(|e| e.user_id).collect();
        proptest::prop_assert_eq!(&wrapped, &expected);
        proptest::prop_assert_eq!(wrapped.len() + unwrapped.len(), rows.len());
    }
}

#[test]
fn rotate_entries_cover_valid_members_and_report_malformed() {
    let (_my_xk, my_pub) = keypair(1);
    let (a_xk, a_pub) = keypair(2);
    let (_b_xk, b_pub) = keypair(3);
    let new_key = DocumentKey::generate();

    // The middle member's row serves no X-Wing key, so no wrap takes it.
    let mut members = vec![
        member("11111111-1111-1111-1111-111111111111", a_pub),
        member(
            "22222222-2222-2222-2222-222222222222",
            FixedBytes::from_array([0; 32]),
        ),
        member("33333333-3333-3333-3333-333333333333", b_pub),
    ];
    members[1].xwing_pub_key = http::ServedKey::default();
    let log = signed_by_the_log(&members);
    let (entries, unwrapped) = rotate_entries_for(
        &mut kem_wrapper(&my_pub),
        TEST_DOC,
        &new_key,
        &AnchoredLog::assumed(log),
        &members,
    );

    // The member the wrap refuses is returned for the report; the two
    // valid ones are wrapped (`SYNC-043`).
    assert_eq!(unwrapped.len(), 1);
    assert_eq!(entries.len(), 2);
    let id = |s| Id::<User>::parse_str(s).unwrap();
    assert_eq!(
        entries[0].user_id,
        id("11111111-1111-1111-1111-111111111111")
    );
    assert_eq!(
        entries[1].user_id,
        id("33333333-3333-3333-3333-333333333333")
    );
    // Member A can open its own rotated entry.
    let rotator = crate::sharing::test_signing(&my_pub);
    assert!(open_v2(&a_xk, &rotator, TEST_DOC, &entries[0].doc_key_enc).is_ok());
}

/// `SYNC-043`: a member whose exchange key the relay serves malformed
/// stays in the answer, is wrapped for by nobody, and is reported by name.
#[test]
fn a_malformed_exchange_key_reaches_the_report_by_name() {
    let (_, my_pub) = keypair(1);
    let (_, a_pub) = keypair(2);
    let row = |user_id: &str, name: &str, exchange: String, signing: String| {
        serde_json::json!({
            "user_id": user_id,
            "display_name": name, "email": "m@test.local",
            "signing_pub_key": signing, "exchange_pub_key": exchange, "xwing_pub_key": crate::sharing::xwing_hex(&exchange), "mldsa_pub_key": crate::sharing::mldsa_hex(&exchange),
            "doc_key_enc": ambre_core::Encoded::<ambre_core::WrappedDocKey>::new(vec![0; 73]),
            "role": "editor", "wrapper_exchange_pub_key": "ab".repeat(32),
        })
    };
    let answer = serde_json::from_value::<http::DocumentMembersResponse>(serde_json::json!({
        "members": [
            row(
                "11111111-1111-1111-1111-111111111111",
                "Alice",
                a_pub.to_hex(),
                crate::sharing::test_signing(&a_pub).to_hex(),
            ),
            row(
                "22222222-2222-2222-2222-222222222222",
                "Carol",
                "zz-not-hex".to_owned(),
                crate::sharing::test_signing(&keypair(3).1).to_hex(),
            ),
        ]
    }))
    .expect("a malformed key never refuses the whole answer");
    let new_key = DocumentKey::generate();
    // The log signs a sound key for Carol: the malformed row alone keeps
    // her out.
    let log = crate::membership_log::tests::signing(&[
        (answer.members[0].user_id, a_pub),
        (answer.members[1].user_id, keypair(3).1),
    ]);
    let (entries, unwrapped) = rotate_entries_for(
        &mut kem_wrapper(&my_pub),
        TEST_DOC,
        &new_key,
        &AnchoredLog::assumed(log),
        &answer.members,
    );
    assert_eq!(entries.len(), 1);
    assert_eq!(
        entries[0].user_id,
        Id::<User>::parse_str("11111111-1111-1111-1111-111111111111").unwrap()
    );
    assert_eq!(
        unwrapped,
        [ambre_core::Validated::<ambre_core::DisplayName>::parse("Carol").unwrap()]
    );
}

#[test]
fn map_members_parses_roles_and_refuses_malformed_ids() {
    // The whole members answer is read, as the relay serves it, so the
    // test pins the path production takes.
    let read = |user_id: &str, role: &str| {
        serde_json::from_value::<http::DocumentMembersResponse>(serde_json::json!({
            "members": [ {
                "user_id": user_id,
                "display_name": "Member",
                "email": "m@test.local",
                "signing_pub_key": "cd".repeat(32),
                "exchange_pub_key": "ab".repeat(32), "xwing_pub_key": crate::sharing::xwing_hex(&("ab".repeat(32))), "mldsa_pub_key": crate::sharing::mldsa_hex(&("ab".repeat(32))),
                "doc_key_enc": ambre_core::Encoded::<ambre_core::WrappedDocKey>::new(vec![0; 73]),
                "role": role,
                "wrapper_exchange_pub_key": "ab".repeat(32),
            } ]
        }))
    };
    let sound_id = "44444444-4444-4444-4444-444444444444";
    // An unparsable id refuses the answer when it is read, so nothing is
    // left to replace by an invented one (`SYNC-038`).
    assert!(read("not-a-uuid", "editor").is_err());
    // So does a role word no build wrote, and a spelling of a known one
    // (`SRV-180`).
    assert!(read(sound_id, "bogus").is_err());
    assert!(read(sound_id, "Editor").is_err());
    let sound = read(sound_id, "editor").expect("a sound answer");
    let none = Log::walk(
        Id::<Document>::mint(),
        None,
        &[],
        membership_log::no_self_join,
    );
    let mapped = map_members(sound.members, &none);
    assert_eq!(mapped[0].user_id, Id::<User>::parse_str(sound_id).unwrap());
    assert_eq!(mapped[0].role, Role::Editor);
}

// -- Orchestration tasks (Tier 2): driven natively against a fake transport.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};

/// One recorded HTTP call (method + url + serialized body for POSTs).
#[derive(Debug)]
enum Call {
    Get(String),
    Post(String, serde_json::Value),
    Delete(String, serde_json::Value),
    Patch(String, serde_json::Value),
}

/// A scripted [`ShareHttp`]. It returns the queued responses in order and
/// records every call, so a test can assert what the task did (and did NOT)
/// fire. A response is `Ok(json)` (deserialized into the requested type) or
/// `Err(message)` (the transport-level failure the real fetch would yield).
struct FakeHttp {
    responses: RefCell<VecDeque<Result<serde_json::Value, http::HttpError>>>,
    calls: RefCell<Vec<Call>>,
}

impl FakeHttp {
    fn new(responses: Vec<Result<serde_json::Value, http::HttpError>>) -> Self {
        Self {
            responses: RefCell::new(responses.into()),
            calls: RefCell::new(Vec::new()),
        }
    }
    fn next(&self) -> Result<serde_json::Value, http::HttpError> {
        self.responses
            .borrow_mut()
            .pop_front()
            .expect("unexpected extra HTTP call")
    }
    fn calls(&self) -> std::cell::Ref<'_, Vec<Call>> {
        self.calls.borrow()
    }
}

impl ShareHttp for FakeHttp {
    async fn get_json<T: DeserializeOwned>(
        &self,
        url: &crate::http::Url<http::Route>,
    ) -> Result<T, http::HttpError> {
        self.calls.borrow_mut().push(Call::Get(url.to_string()));
        let v = self.next()?;
        serde_json::from_value(v)
            .map_err(|_| http::HttpError::Local(ambre_core::LocalFailure::UnexpectedAnswer))
    }
    async fn post_json<B: Serialize, R: DeserializeOwned>(
        &self,
        url: &crate::http::Url<http::Route>,
        body: &B,
    ) -> Result<R, http::HttpError> {
        let bv = serde_json::to_value(body).unwrap();
        self.calls
            .borrow_mut()
            .push(Call::Post(url.to_string(), bv));
        let v = self.next()?;
        serde_json::from_value(v)
            .map_err(|_| http::HttpError::Local(ambre_core::LocalFailure::UnexpectedAnswer))
    }
    async fn delete<B: Serialize>(
        &self,
        url: &crate::http::Url<http::Route>,
        body: &B,
    ) -> Result<(), http::HttpError> {
        let bv = serde_json::to_value(body).unwrap();
        self.calls
            .borrow_mut()
            .push(Call::Delete(url.to_string(), bv));
        self.next().map(|_| ())
    }
    async fn patch<B: Serialize>(
        &self,
        url: &crate::http::Url<http::Route>,
        body: &B,
    ) -> Result<(), http::HttpError> {
        let bv = serde_json::to_value(body).unwrap();
        self.calls
            .borrow_mut()
            .push(Call::Patch(url.to_string(), bv));
        self.next().map(|_| ())
    }
}

/// The footing of the log `texts` serve for `document_id`, at its last
/// valid head, as an open that accepted it holds it.
fn footing_of(
    document_id: Id<Document>,
    texts: &[ambre_core::Encoded<ambre_core::EncodedLogEntry>],
) -> Footing {
    let anchor = membership_log::decode(texts)
        .first()
        .and_then(membership_log::digest)
        .unwrap_or(FixedBytes::from_array([0; 32]));
    Footing::sealed_in_catalogue(document_id, anchor)
        .walk(texts, &LogRule::document())
        .expect("a footing at the empty head holds any log")
        .footing()
}

/// The author every task test signs as.
fn author() -> Author {
    Author {
        user_id: Id::<User>::mint(),
        signing_key: MasterSeed::from_array([9; 32]).derive_signing_key(),
        member_keys: crate::sharing::test_member_keys(&ambre_core::FixedBytes::from_array([0; 32])),
    }
}

/// The author of the test account of the exchange key `exchange`. Its
/// signing key and its member keys digest are the ones the fixtures serve
/// for that account ([`crate::sharing::test_signing`]).
fn author_of(exchange: &StaticSecret) -> Author {
    let public = own_exchange_key(exchange);
    Author {
        user_id: Id::<User>::mint(),
        signing_key: MasterSeed::from_array(*public.as_array()).derive_signing_key(),
        member_keys: crate::sharing::test_member_keys(&public),
    }
}

/// A hex public key of 32 bytes, as the relay serves it.
fn signing_hex(key: &SigningKey) -> String {
    key.verifying_key()
        .to_bytes()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Fresh event + logic queues with their receivers.
fn channels() -> (
    ambre_bus::conduit::UnboundedSender<SyncEvent>,
    ambre_bus::conduit::Receiver<SyncEvent>,
    LogicSink,
    ambre_bus::conduit::Receiver<LogicEvent>,
) {
    let (etx, erx) = ambre_bus::conduit::unbounded();
    let (sink, lrx) = LogicSink::channel();
    (etx, erx, sink, lrx)
}

/// The user the search answers, and whom phase 1 confirmed.
const INVITEE: &str = "55555555-5555-5555-5555-555555555555";

fn user_search_json(
    email: &str,
    exchange_pub_hex: &FixedBytes<ambre_core::ExchangePublicKey>,
) -> serde_json::Value {
    serde_json::json!({ "users": [ {
        "id": INVITEE,
        "email": email,
        "display_name": "Invitee",
        "signing_pubkey": crate::sharing::test_signing(exchange_pub_hex),
        "exchange_pubkey": exchange_pub_hex, "xwing_pubkey": crate::sharing::xwing_hex(&exchange_pub_hex), "mldsa_pubkey": crate::sharing::mldsa_hex(&exchange_pub_hex),
    } ] })
}

fn invite_params(expect: FixedBytes<ambre_core::ExchangePublicKey>) -> InviteParams {
    let document_id = Id::<Document>::mint();
    InviteParams {
        id: ambre_bus::next_request(),
        document_id,
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        invitee_email: Some("invitee@test.local".into()),
        invitee: Id::<User>::parse_str(INVITEE).expect("an id"),
        role: Role::Editor,
        doc_key: DocumentKey::generate(),
        expect_exchange_pub_key: expect,
        expect_signing_pub_key: None,
        author: author(),
        footing: footing_of(document_id, &[]),
        rule: LogRule::document(),
    }
}

/// The prefixes `Trunk.toml` proxies as WebSockets. Such a proxy refuses a plain request.
fn websocket_proxies() -> Vec<String> {
    let trunk = include_str!("../../../../Trunk.toml");
    trunk
        .split("[[proxy]]")
        .skip(1)
        .filter(|block| block.lines().any(|l| l.trim() == "ws = true"))
        .filter_map(|block| {
            block.lines().find_map(|l| {
                l.trim()
                    .strip_prefix("rewrite = \"")
                    .and_then(|r| r.strip_suffix('"'))
                    .map(str::to_owned)
            })
        })
        .collect()
}

/// The ask of who is in a call is a plain GET. Behind `trunk serve`, the plain proxy of the
/// API carries it to the relay, and no WebSocket proxy may catch it.
#[tokio::test]
async fn the_roster_ask_leaves_the_page_on_a_route_no_websocket_proxy_catches() {
    let http = FakeHttp::new(vec![Err(http::HttpError::Local(
        ambre_core::LocalFailure::UnexpectedAnswer,
    ))]);
    let base = crate::http::Url::<crate::http::RelayHost>::new("127.0.0.1:8080".to_owned());
    let read = call_roster_task(
        &http,
        Id::<ambre_core::id::Call>::mint(),
        Id::<Channel>::mint(),
        crate::http::UrlScheme::Http,
        &base,
        None,
    )
    .await;
    assert!(read.roster.is_none(), "the scripted answer fails");
    let calls = http.calls();
    let [Call::Get(url)] = calls.as_slice() else {
        panic!("one GET leaves the page, got {calls:?}");
    };
    let path = url
        .strip_prefix("http://127.0.0.1:8080")
        .expect("the ask goes to the relay of the page");
    let proxies = websocket_proxies();
    assert!(!proxies.is_empty(), "Trunk.toml proxies the sockets");
    for proxy in &proxies {
        assert!(!path.starts_with(proxy.as_str()), "{proxy} catches {path}");
    }
    assert!(
        path.starts_with("/api/"),
        "the plain proxy of the API carries {path}"
    );
}

#[tokio::test]
async fn invite_success_posts_wrapped_key_and_emits_invitesent() {
    let (_my_xk, _) = keypair(1);
    let (invitee_xk, invitee_pub_hex) = keypair(2);
    let invitee_pub = invitee_pub_hex;

    let http = FakeHttp::new(vec![
        Ok(user_search_json("invitee@test.local", &invitee_pub_hex)),
        Ok(serde_json::json!({ "members": [] })),
        Ok(serde_json::json!({
            "user_id": "55555555-5555-5555-5555-555555555555",
            "display_name": "Invitee",
        })),
    ]);
    let (etx, erx, sink, lrx) = channels();
    let params = invite_params(invitee_pub);
    let document_id = params.document_id;
    invite_task(&http, params, &etx, &sink).await;

    // Success event, no error. It carries the pin of the key that signs
    // the inviter's entries, for the invite link (`SYNC-208`).
    match erx.try_recv().expect("InviteSent emitted") {
        SyncEvent::InviteSent {
            display_name,
            inviter,
            invitee,
            ..
        } => {
            assert_eq!(display_name.as_str(), "Invitee");
            assert_eq!(
                inviter,
                ambre_crypto::inviter_pin(&author().public(), &author().member_keys)
            );
            // The pin of the signing key the entry names for the invitee
            // (`SYNC-237`).
            assert_eq!(
                invitee,
                ambre_crypto::inviter_pin(
                    &crate::sharing::test_signing(&invitee_pub),
                    &crate::sharing::test_member_keys(&invitee_pub)
                )
            );
        }
        _ => panic!("unexpected event (want InviteSent)"),
    }
    assert!(lrx.try_recv().is_err(), "no ApiError on success");

    // Three calls: search, members, then share. The share body wraps a key
    // only the invitee can unwrap, and a document with no log gets no entry.
    let calls = http.calls();
    assert_eq!(calls.len(), 3);
    match &calls[2] {
        Call::Post(url, body) => {
            assert!(url.ends_with("/share"));
            let enc = &serde_json::from_value::<ambre_core::Encoded<ambre_core::WrappedDocKey>>(
                body["doc_key_enc"].clone(),
            )
            .unwrap();
            assert!(open_v2(&invitee_xk, &author().public(), document_id, enc).is_ok());
            assert!(body.get("entry").is_none());
        }
        other => panic!("expected share POST, got {other:?}"),
    }
}

// --- SYNC-172 ---

/// An invitee known by id alone has its keys fetched by that id, and
/// the share names the id, never an email.
#[tokio::test]
async fn an_invite_by_id_fetches_the_keys_of_that_id_and_shares_by_it() {
    let (_my_xk, _) = keypair(1);
    let (invitee_xk, invitee_pub_hex) = keypair(2);
    let invitee_pub = invitee_pub_hex;
    let http = FakeHttp::new(vec![
        Ok(serde_json::json!({
            "signing_pubkey": crate::sharing::test_signing(&invitee_pub_hex),
            "exchange_pubkey": invitee_pub_hex, "xwing_pubkey": crate::sharing::xwing_hex(&invitee_pub_hex), "mldsa_pubkey": crate::sharing::mldsa_hex(&invitee_pub_hex),
        })),
        Ok(serde_json::json!({ "members": [] })),
        Ok(serde_json::json!({ "user_id": INVITEE, "display_name": "Invitee" })),
    ]);
    let (etx, erx, sink, lrx) = channels();
    let params = InviteParams {
        invitee_email: None,
        ..invite_params(invitee_pub)
    };
    let document_id = params.document_id;
    invite_task(&http, params, &etx, &sink).await;

    assert!(matches!(erx.try_recv(), Ok(SyncEvent::InviteSent { .. })));
    assert!(lrx.try_recv().is_err(), "no ApiError on success");
    let calls = http.calls();
    assert!(
        matches!(&calls[0], Call::Get(url) if url.ends_with(&format!("/users/{INVITEE}/pubkeys"))),
        "the keys of the id are fetched, and no search runs: {calls:?}"
    );
    match &calls[2] {
        Call::Post(url, body) => {
            assert!(url.ends_with("/share"));
            assert_eq!(body["invitee_id"], INVITEE);
            assert!(body.get("invitee_email").is_none());
            let enc = &serde_json::from_value::<ambre_core::Encoded<ambre_core::WrappedDocKey>>(
                body["doc_key_enc"].clone(),
            )
            .unwrap();
            assert!(open_v2(&invitee_xk, &author().public(), document_id, enc).is_ok());
        }
        other => panic!("expected share POST, got {other:?}"),
    }
}

/// A key served by id that differs from the pin refuses the invite
/// before any wrap, as the email path does.
#[tokio::test]
async fn an_invite_by_id_refuses_a_key_other_than_the_pin() {
    let (_, confirmed_hex) = keypair(2);
    let confirmed = confirmed_hex;
    let (_, substituted_hex) = keypair(9);
    let http = FakeHttp::new(vec![Ok(serde_json::json!({
        "signing_pubkey": "00".repeat(32),
        "exchange_pubkey": substituted_hex, "xwing_pubkey": crate::sharing::xwing_hex(&substituted_hex), "mldsa_pubkey": crate::sharing::mldsa_hex(&substituted_hex),
    }))]);
    let (etx, erx, sink, lrx) = channels();
    let params = InviteParams {
        invitee_email: None,
        ..invite_params(confirmed)
    };
    invite_task(&http, params, &etx, &sink).await;

    assert!(matches!(
        lrx.try_recv(),
        Ok(LogicEvent::ApiError {
            failure: ApiFailure::Local(LocalFailure::PinMismatch(_)),
            ..
        })
    ));
    assert!(erx.try_recv().is_err(), "no InviteSent on mismatch");
    assert_eq!(http.calls().len(), 1, "only the key fetch ran");
}

#[tokio::test]
async fn invite_user_not_found_emits_404_and_skips_share() {
    let http = FakeHttp::new(vec![Ok(serde_json::json!({ "users": [] }))]);
    let (etx, erx, sink, lrx) = channels();
    invite_task(
        &http,
        invite_params(FixedBytes::from_array([0u8; 32])),
        &etx,
        &sink,
    )
    .await;

    match lrx.try_recv().expect("ApiError emitted") {
        LogicEvent::ApiError { failure, .. } => {
            assert_eq!(failure, ApiFailure::Local(LocalFailure::UserNotFound));
        }
        other => panic!("unexpected: {other:?}"),
    }
    assert!(erx.try_recv().is_err(), "no success event");
    // Only the search ran; no share POST attempted.
    assert_eq!(http.calls().len(), 1);
}

/// `SYNC-179`: both searches of an invite carry the address whole. A bare
/// plus reads as a space in a query, and the relay then finds nobody.
#[tokio::test]
async fn an_invite_searches_the_address_as_it_was_typed() {
    let nobody = || FakeHttp::new(vec![Ok(serde_json::json!({ "users": [] }))]);
    let typed = "ada+work@test.local";
    let (etx, _erx, sink, _lrx) = channels();

    let shares = nobody();
    let mut invite = invite_params(FixedBytes::from_array([0u8; 32]));
    invite.invitee_email = Some(typed.into());
    invite_task(&shares, invite, &etx, &sink).await;
    let looks = nobody();
    let mut look = fetch_key_params();
    look.invitee_email = typed.into();
    fetch_invitee_key_task(&looks, look, &etx, &sink).await;

    for http in [shares, looks] {
        let calls = http.calls();
        let [Call::Get(url)] = calls.as_slice() else {
            panic!("one search and nothing else: {calls:?}");
        };
        assert_eq!(
            url,
            "https://api.test/api/users/search?query=ada%2Bwork%40test.local"
        );
    }
}

/// `SYNC-417`: the dialog that sent an invite finds its own failure.
#[tokio::test]
async fn a_refused_invite_names_its_request() {
    let http = FakeHttp::new(vec![Err(http::HttpError::Local(
        ambre_core::LocalFailure::NoRelay,
    ))]);
    let (etx, _erx, sink, lrx) = channels();
    let params = invite_params(FixedBytes::from_array([0u8; 32]));
    let asked = params.id;
    invite_task(&http, params, &etx, &sink).await;

    match lrx.try_recv().expect("ApiError emitted") {
        LogicEvent::ApiError { id, failure, .. } => {
            assert_eq!(id, Some(asked));
            assert_eq!(failure, ApiFailure::Local(LocalFailure::NoRelay))
        }
        other => panic!("unexpected: {other:?}"),
    }
}

#[tokio::test]
async fn invite_pin_mismatch_refuses_and_never_wraps() {
    // The server serves a DIFFERENT key at phase 2 than the one pinned at
    // phase 1 (the TOCTOU attack). The pin must refuse before any wrap.
    let (_confirmed_xk, confirmed_hex) = keypair(2);
    let confirmed = confirmed_hex;
    let (_substituted_xk, substituted_hex) = keypair(9);

    let http = FakeHttp::new(vec![Ok(user_search_json(
        "invitee@test.local",
        &substituted_hex, // server returns the substituted key
    ))]);
    let (etx, erx, sink, lrx) = channels();
    // We confirmed `confirmed`, not the substituted key the server now serves.
    invite_task(&http, invite_params(confirmed), &etx, &sink).await;

    match lrx.try_recv().expect("ApiError emitted") {
        LogicEvent::ApiError { failure, .. } => {
            assert!(matches!(
                failure,
                ApiFailure::Local(LocalFailure::PinMismatch(_))
            ));
        }
        other => panic!("unexpected: {other:?}"),
    }
    assert!(erx.try_recv().is_err(), "no InviteSent on mismatch");
    // Only the search ran: nothing was wrapped, no share POST fired.
    assert_eq!(http.calls().len(), 1);
}

/// Audit `P44`: the fingerprint the user confirmed covered the signing
/// key beside the exchange key. The relay serves the true exchange key at
/// phase 2 beside a signing key of its own, and the invite is refused
/// before any wrap. The signing key shown passes.
#[tokio::test]
async fn an_invite_refuses_a_signing_key_other_than_the_one_shown() {
    let (_invitee_xk, invitee_pub) = keypair(2);
    let shown = FixedBytes::<ambre_core::PublicKey>::from_array([7; 32]);
    // The search serves the test signing key of the invitee, not the one
    // shown.
    let http = FakeHttp::new(vec![Ok(user_search_json(
        "invitee@test.local",
        &invitee_pub,
    ))]);
    let (etx, erx, sink, lrx) = channels();
    let params = InviteParams {
        expect_signing_pub_key: Some(shown),
        ..invite_params(invitee_pub)
    };
    invite_task(&http, params, &etx, &sink).await;
    match lrx.try_recv().expect("ApiError emitted") {
        LogicEvent::ApiError { failure, .. } => {
            assert!(matches!(
                failure,
                ApiFailure::Local(LocalFailure::PinMismatch(_))
            ));
        }
        other => panic!("unexpected: {other:?}"),
    }
    assert!(erx.try_recv().is_err(), "no InviteSent on a swapped key");
    assert_eq!(http.calls().len(), 1, "only the search ran");

    // The signing key shown comes back: the invite goes on to the share.
    let http = FakeHttp::new(vec![
        Ok(user_search_json("invitee@test.local", &invitee_pub)),
        Ok(serde_json::json!({ "members": [] })),
        Ok(serde_json::json!({ "user_id": INVITEE, "display_name": "Invitee" })),
    ]);
    let (etx, erx, sink, _lrx) = channels();
    let params = InviteParams {
        expect_signing_pub_key: Some(crate::sharing::test_signing(&invitee_pub)),
        ..invite_params(invitee_pub)
    };
    invite_task(&http, params, &etx, &sink).await;
    assert!(matches!(erx.try_recv(), Ok(SyncEvent::InviteSent { .. })));
    assert_eq!(http.calls().len(), 3);
}

#[tokio::test]
async fn an_email_naming_another_user_refuses_the_invite() {
    // The relay answers the email with the confirmed key, but under
    // another user than the one phase 1 answered.
    let (_invitee_xk, invitee_hex) = keypair(2);
    let invitee_pub = invitee_hex;
    let http = FakeHttp::new(vec![Ok(user_search_json(
        "invitee@test.local",
        &invitee_hex,
    ))]);
    let (etx, erx, sink, lrx) = channels();
    let mut params = invite_params(invitee_pub);
    params.invitee = Id::<User>::mint();
    invite_task(&http, params, &etx, &sink).await;

    match lrx.try_recv().expect("ApiError emitted") {
        LogicEvent::ApiError { failure, .. } => {
            assert_eq!(failure, ApiFailure::Local(LocalFailure::InviteeChanged));
        }
        other => panic!("unexpected: {other:?}"),
    }
    assert!(erx.try_recv().is_err(), "no InviteSent for another user");
    assert_eq!(http.calls().len(), 1, "nothing wrapped, no share posted");
}

fn fetch_key_params() -> FetchInviteeKeyParams {
    FetchInviteeKeyParams {
        id: ambre_bus::next_request(),
        document_id: Id::<Document>::mint(),
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        invitee_email: "invitee@test.local".into(),
    }
}

#[tokio::test]
async fn fetch_invitee_key_emits_key_and_matching_fingerprint() {
    let (_invitee_xk, invitee_pub_hex) = keypair(2);
    let invitee_pub = invitee_pub_hex;

    let http = FakeHttp::new(vec![Ok(user_search_json(
        "invitee@test.local",
        &invitee_pub_hex,
    ))]);
    let (etx, erx, sink, lrx) = channels();
    fetch_invitee_key_task(&http, fetch_key_params(), &etx, &sink).await;

    match erx.try_recv().expect("InviteeKeyReady emitted") {
        SyncEvent::InviteeKeyReady {
            exchange_pub_key,
            fingerprint,
            email,
            ..
        } => {
            assert_eq!(exchange_pub_key, invitee_pub);
            assert_eq!(email, ambre_core::Email::from("invitee@test.local"));
            // The fingerprint is the one the chrome will display: it matches
            // an independent recomputation of version 3 over the four keys
            // the relay served (`CHROME-632`). Another signing key reads
            // another string (audit `P44`).
            let keys = |signing: FixedBytes<ambre_core::PublicKey>| ambre_crypto::IdentityKeys {
                exchange: invitee_pub,
                signing,
            };
            let (_, xwing, mldsa) = crate::sharing::test_post_quantum(&invitee_pub);
            let pq = ambre_crypto::PostQuantumKeys { xwing, mldsa };
            let served = crate::sharing::test_signing(&invitee_pub);
            assert_eq!(
                fingerprint,
                ambre_crypto::fingerprint_v3(&keys(served), &pq)
            );
            let other = FixedBytes::from_array([1; 32]);
            assert_ne!(fingerprint, ambre_crypto::fingerprint_v3(&keys(other), &pq));
        }
        _ => panic!("unexpected event (want InviteeKeyReady)"),
    }
    assert!(lrx.try_recv().is_err(), "no ApiError on success");
    // Phase 1 only searches: no wrapping, no share POST.
    assert_eq!(http.calls().len(), 1);
}

/// `CHROME-632`: an account the relay serves with no post-quantum key
/// shows no fingerprint, for an invitee and for a member alike.
#[tokio::test]
async fn an_account_with_no_post_quantum_key_shows_no_fingerprint() {
    let (_invitee_xk, invitee_pub_hex) = keypair(2);
    let mut answer = user_search_json("invitee@test.local", &invitee_pub_hex);
    if let Some(row) = answer["users"][0].as_object_mut() {
        row.remove("xwing_pubkey");
        row.remove("mldsa_pubkey");
    }
    let http = FakeHttp::new(vec![Ok(answer)]);
    let (etx, erx, sink, lrx) = channels();
    fetch_invitee_key_task(&http, fetch_key_params(), &etx, &sink).await;
    assert!(erx.try_recv().is_err(), "no fingerprint for an invitee");
    assert!(matches!(lrx.try_recv(), Ok(LogicEvent::ApiError { .. })));

    let http = FakeHttp::new(vec![Ok(serde_json::json!({
        "signing_pubkey": "00".repeat(32),
        "exchange_pubkey": invitee_pub_hex,
    }))]);
    let (etx, erx, sink, lrx) = channels();
    fetch_member_key_task(&http, member_key_params(Id::<User>::mint()), &etx, &sink).await;
    assert!(erx.try_recv().is_err(), "no fingerprint for a member");
    assert!(matches!(lrx.try_recv(), Ok(LogicEvent::ApiError { .. })));
}

/// `CHROME-138`: phase 1 carries whether a provider proved the address.
/// A relay that sends no flag reads as an unproven address.
#[tokio::test]
async fn fetch_invitee_key_carries_the_proof_of_the_address() {
    let (_invitee_xk, invitee_pub_hex) = keypair(2);
    let mut verified = user_search_json("invitee@test.local", &invitee_pub_hex);
    verified["users"][0]["email_verified"] = serde_json::json!(true);
    let mut asserted = verified.clone();
    asserted["users"][0]["email_verified"] = serde_json::json!(false);
    let unsent = user_search_json("invitee@test.local", &invitee_pub_hex);
    for (answer, proof) in [
        (verified, ambre_core::EmailProof::Verified),
        (asserted, ambre_core::EmailProof::Asserted),
        (unsent, ambre_core::EmailProof::Asserted),
    ] {
        let http = FakeHttp::new(vec![Ok(answer)]);
        let (etx, erx, sink, _lrx) = channels();
        fetch_invitee_key_task(&http, fetch_key_params(), &etx, &sink).await;
        match erx.try_recv().expect("InviteeKeyReady emitted") {
            SyncEvent::InviteeKeyReady { email_proof, .. } => assert_eq!(email_proof, proof),
            _ => panic!("unexpected event (want InviteeKeyReady)"),
        }
    }
}

fn member_key_params(user_id: Id<User>) -> FetchMemberKeyParams {
    FetchMemberKeyParams {
        id: ambre_bus::next_request(),
        user_id,
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
    }
}

/// A member's key is fetched by the id the client names, and answered
/// under that id with its fingerprint. One GET, and nothing is wrapped.
#[tokio::test]
async fn a_member_key_is_fetched_by_user_id_and_wraps_nothing() {
    let (_member_xk, member_pub_hex) = keypair(3);
    let member_pub = member_pub_hex;
    let user_id = Id::<User>::mint();
    let http = FakeHttp::new(vec![Ok(serde_json::json!({
        "signing_pubkey": "00".repeat(32),
        "exchange_pubkey": member_pub_hex, "xwing_pubkey": crate::sharing::xwing_hex(&member_pub_hex), "mldsa_pubkey": crate::sharing::mldsa_hex(&member_pub_hex),
    }))]);
    let (etx, erx, sink, lrx) = channels();
    fetch_member_key_task(&http, member_key_params(user_id), &etx, &sink).await;

    match erx.try_recv().expect("MemberKeyReady emitted") {
        SyncEvent::MemberKeyReady {
            user_id: answered,
            exchange_pub_key,
            fingerprint,
            ..
        } => {
            assert_eq!(answered, user_id);
            assert_eq!(exchange_pub_key, member_pub);
            let (_, xwing, mldsa) = crate::sharing::test_post_quantum(&member_pub);
            assert_eq!(
                fingerprint,
                ambre_crypto::fingerprint_v3(
                    &ambre_crypto::IdentityKeys {
                        exchange: member_pub,
                        signing: FixedBytes::from_array([0; 32]),
                    },
                    &ambre_crypto::PostQuantumKeys { xwing, mldsa },
                )
            );
        }
        _ => panic!("unexpected event (want MemberKeyReady)"),
    }
    assert!(lrx.try_recv().is_err(), "no ApiError on success");
    let calls = http.calls();
    assert_eq!(calls.len(), 1);
    assert!(
        matches!(&calls[0], Call::Get(url) if url == &format!("https://api.test/api/users/{user_id}/pubkeys"))
    );
}

/// A refused fetch or a malformed key answers an error, and no key.
#[tokio::test]
async fn a_member_key_that_fails_or_is_malformed_answers_an_error() {
    let malformed = serde_json::json!({
        "signing_pubkey": "00".repeat(32),
        "exchange_pubkey": "ab".repeat(31), "xwing_pubkey": crate::sharing::xwing_hex(&("ab".repeat(31))), "mldsa_pubkey": crate::sharing::mldsa_hex(&("ab".repeat(31))),
    });
    for answer in [
        Err(http::HttpError::Local(ambre_core::LocalFailure::NoRelay)),
        Ok(malformed),
    ] {
        let http = FakeHttp::new(vec![answer]);
        let (etx, erx, sink, lrx) = channels();
        fetch_member_key_task(&http, member_key_params(Id::<User>::mint()), &etx, &sink).await;
        assert!(erx.try_recv().is_err(), "no key answered");
        assert!(matches!(
            lrx.try_recv(),
            Ok(LogicEvent::ApiError {
                failure: ApiFailure::Local(_),
                ..
            })
        ));
    }
}

#[tokio::test]
async fn fetch_invitee_key_unknown_user_emits_404() {
    let http = FakeHttp::new(vec![Ok(serde_json::json!({ "users": [] }))]);
    let (etx, erx, sink, lrx) = channels();
    fetch_invitee_key_task(&http, fetch_key_params(), &etx, &sink).await;

    match lrx.try_recv().expect("ApiError emitted") {
        LogicEvent::ApiError { failure, .. } => {
            assert_eq!(failure, ApiFailure::Local(LocalFailure::UserNotFound));
        }
        other => panic!("unexpected: {other:?}"),
    }
    assert!(erx.try_recv().is_err(), "no key event for unknown user");
}

fn revoke_params(my_xk: &StaticSecret) -> RevokeParams {
    let document_id = Id::<Document>::mint();
    RevokeParams {
        open: OpenCopies::default(),
        id: ambre_bus::next_request(),
        document_id,
        user_id: Id::<User>::mint(),
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        previous: DocumentKey::generate(),
        author: author_of(my_xk),
        footing: footing_of(document_id, &[]),
        rule: LogRule::document(),
        applied: HashMap::new(),
        channel_applied: Vec::new(),
    }
}

/// The link a request carried, read back as the relay would.
fn posted_link(body: &serde_json::Value) -> ambre_protocol::KeyLink {
    let link: ambre_core::Encoded<ambre_core::EncodedKeyLink> =
        serde_json::from_value(body["link"].clone()).expect("the request carries a link");
    ambre_protocol::KeyLink::decode(&link).unwrap()
}

/// A members row, for the revoke and the debt tests.
fn member_row(
    uid: &str,
    name: &str,
    pub_hex: &FixedBytes<ambre_core::ExchangePublicKey>,
) -> serde_json::Value {
    serde_json::json!({
        "user_id": uid,
        "display_name": name, "email": "m@test.local",
        "signing_pub_key": crate::sharing::test_signing(pub_hex), "exchange_pub_key": pub_hex, "xwing_pub_key": crate::sharing::xwing_hex(&pub_hex), "mldsa_pub_key": crate::sharing::mldsa_hex(&pub_hex),
        "doc_key_enc": ambre_core::Encoded::<ambre_core::WrappedDocKey>::new(vec![0; 73]), "role": "editor",
        "wrapper_exchange_pub_key": pub_hex,
    })
}

/// The log `owner` creates for `document_id`. It invites each of
/// `invited` as an editor, under the exchange key given beside it. The
/// answer is the entries in request form, and the row of `owner`, whose
/// copy seals the anchor.
fn log_inviting(
    document_id: Id<Document>,
    owner: &Author,
    owner_xk: &StaticSecret,
    invited: &[(&str, &FixedBytes<ambre_core::ExchangePublicKey>)],
) -> (
    Vec<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
    serde_json::Value,
) {
    let Creation {
        doc_key_enc: enc,
        entry: first,
        seal,
    } = creation(
        document_id,
        &DocumentKey::generate(),
        &OwnKeys::test(owner_xk),
        owner,
    )
    .unwrap();
    let own_pub = own_exchange_key(owner_xk);
    let mut row = member_row(&owner.user_id.to_string(), "Me", &own_pub);
    row["doc_key_enc"] = serde_json::json!(enc);
    (
        inviting_after(document_id, owner, &[first, seal], invited),
        row,
    )
}

/// The entries of `texts`, then one invite by `owner` of each of
/// `invited` as an editor, in request form.
fn inviting_after(
    document_id: Id<Document>,
    owner: &Author,
    texts: &[ambre_core::Encoded<ambre_core::EncodedLogEntry>],
    invited: &[(&str, &FixedBytes<ambre_core::ExchangePublicKey>)],
) -> Vec<ambre_core::Encoded<ambre_core::EncodedLogEntry>> {
    let mut entries = membership_log::decode(texts);
    for (uid, exchange) in invited {
        let next = LogHead {
            position: ambre_protocol::place_after(entries.len()),
            previous: entries.last().and_then(membership_log::digest),
        };
        let draft = Draft {
            document: document_id,
            member: Id::<User>::parse_str(uid).unwrap(),
            // A key binds one member alone (audit `P58`): each takes
            // the bytes of its own exchange key.
            member_key: crate::sharing::test_signing(exchange),
            member_keys: crate::sharing::test_member_keys(exchange),
            wrap: None,
            act: MembershipAct::Invite,
            role: Role::Editor,
            key: None,
        };
        entries.push(membership_log::sign(draft, next, owner.user_id, &owner.signing_key).unwrap());
    }
    entries
        .iter()
        .map(|entry| membership_log::encode(entry).unwrap())
        .collect()
}

/// Holds `SYNC-199` at the revoke. A member row the relay serves with no
/// entry of the log behind it receives no copy of the next key. The user
/// who revoked is told its name.
#[tokio::test]
async fn a_row_the_relay_injects_receives_no_key_at_a_revoke() {
    let (my_xk, my_pub) = keypair(1);
    let (_a_xk, a_pub) = keypair(2);
    let (_c_xk, c_pub) = keypair(3);
    let (relay_xk, relay_pub) = keypair(4);
    let mut params = revoke_params(&my_xk);
    let removed = params.user_id.to_string();
    let a = "11111111-1111-1111-1111-111111111111";
    let (log, own) = log_inviting(
        params.document_id,
        &params.author,
        &my_xk,
        &[(a, &a_pub), (&removed, &c_pub)],
    );
    params.footing = footing_of(params.document_id, &log);
    let http = FakeHttp::new(vec![
        Ok(serde_json::json!({ "members": [
            own,
            member_row(a, "A", &a_pub),
            member_row(&removed, "Carol", &c_pub),
            member_row("66666666-6666-6666-6666-666666666666", "Mallory", &relay_pub),
        ], "log": log })),
        Ok(serde_json::json!({ "status": "revoked" })),
    ]);
    let me = params.author.user_id.to_string();
    let document_id = params.document_id;
    let (etx, erx, sink, lrx) = channels();
    revoke_task(&http, params, &etx, &sink).await;
    assert!(matches!(
        erx.try_recv(),
        Ok(SyncEvent::RevocationComplete { .. })
    ));
    let Ok(LogicEvent::KeyNotShared { members, .. }) = lrx.try_recv() else {
        panic!("the injected row is reported");
    };
    assert_eq!(
        members.iter().map(|m| m.as_str()).collect::<Vec<_>>(),
        ["Mallory"]
    );
    let calls = http.calls();
    let Call::Post(_, body) = &calls[1] else {
        panic!("expected the revoke POST: {calls:?}");
    };
    let keys = body["keys"].as_array().unwrap();
    let wrapped: Vec<_> = keys
        .iter()
        .map(|k| k["user_id"].as_str().unwrap())
        .collect();
    assert_eq!(wrapped, [me.as_str(), a]);
    // No copy the relay holds opens under the relay's own key.
    for key in keys {
        let enc: ambre_core::Encoded<ambre_core::WrappedDocKey> =
            serde_json::from_value(key["doc_key_enc"].clone()).unwrap();
        assert!(unwrap_b64(&relay_xk, &my_pub, document_id, &enc).is_err());
    }
}

/// `SYNC-353`, audit `W606`: the relay hides the row of the member to
/// remove, whom the walked log holds present. The revoke signs nothing, posts
/// nothing and swaps no key, and the user who revoked reads a failure.
#[tokio::test]
async fn a_revoke_whose_row_the_relay_hides_posts_nothing() {
    let (my_xk, _) = keypair(1);
    let (_a_xk, a_pub) = keypair(2);
    let (_c_xk, c_pub) = keypair(3);
    let mut params = revoke_params(&my_xk);
    let removed = params.user_id.to_string();
    let a = "11111111-1111-1111-1111-111111111111";
    let (log, own) = log_inviting(
        params.document_id,
        &params.author,
        &my_xk,
        &[(a, &a_pub), (&removed, &c_pub)],
    );
    params.footing = footing_of(params.document_id, &log);
    let http = FakeHttp::new(vec![
        Ok(serde_json::json!({ "members": [own, member_row(a, "A", &a_pub)], "log": log })),
        Ok(serde_json::json!({ "status": "revoked" })),
    ]);
    let (etx, erx, sink, lrx) = channels();
    revoke_task(&http, params, &etx, &sink).await;
    assert!(erx.try_recv().is_err(), "no key to install");
    assert!(matches!(
        lrx.try_recv().expect("ApiError"),
        LogicEvent::ApiError {
            failure: ApiFailure::Local(_),
            ..
        }
    ));
    assert_eq!(http.calls().len(), 1, "the members read, and no post");
}

/// A revoke posts the removal and the copies in one request, and wraps the
/// new key for everyone but the member removed (`SYNC-041`, `SYNC-126`).
#[tokio::test]
async fn a_revoke_posts_the_removal_and_the_copies_in_one_request() {
    let (my_xk, _) = keypair(1);
    let (_a_xk, a_pub) = keypair(2);
    let (_c_xk, c_pub) = keypair(3);
    let mut params = revoke_params(&my_xk);
    let removed = params.user_id.to_string();
    let document_id = params.document_id;
    let previous = params.previous.id();
    let me = params.author.user_id.to_string();
    let a = "11111111-1111-1111-1111-111111111111";
    let (log, own) = log_inviting(
        document_id,
        &params.author,
        &my_xk,
        &[(a, &a_pub), (&removed, &c_pub)],
    );
    params.footing = footing_of(document_id, &log);
    let http = FakeHttp::new(vec![
        Ok(serde_json::json!({ "members": [
            own,
            member_row(a, "A", &a_pub),
            member_row(&removed, "Carol", &c_pub),
        ], "log": log })), // GET members
        Ok(serde_json::json!({ "status": "revoked" })), // POST revoke
    ]);
    let (etx, erx, sink, lrx) = channels();
    revoke_task(&http, params, &etx, &sink).await;

    let SyncEvent::RevocationComplete {
        new_doc_key, link, ..
    } = erx.try_recv().expect("RevocationComplete")
    else {
        panic!("expected RevocationComplete");
    };
    assert!(lrx.try_recv().is_err());
    // The link the revoke posted seals the key it replaced under the new
    // one, and the client keeps the same link (`SYNC-116`, `SYNC-118`).
    let opened = crate::pipeline::open_link(&link, document_id, &new_doc_key).unwrap();
    assert_eq!(opened.id(), previous);

    let calls = http.calls();
    assert_eq!(calls.len(), 2, "one read, then one write");
    assert!(matches!(&calls[0], Call::Get(u) if u.contains("/members?standing=")));
    match &calls[1] {
        Call::Post(url, body) => {
            assert!(url.ends_with("/revoke"));
            assert_eq!(body["user_id"], removed.as_str());
            let keys = body["keys"].as_array().unwrap();
            let wrapped: Vec<_> = keys
                .iter()
                .map(|k| k["user_id"].as_str().unwrap())
                .collect();
            assert_eq!(wrapped, [me.as_str(), a], "no copy for the member removed");
            assert_eq!(posted_entry(body).act, MembershipAct::Revoke);
            assert_eq!(posted_link(body), link);
            // The link commits to each copy the revoke posted, in member
            // order, under the rotator's signature (`SYNC-371`).
            let mut committed: Vec<_> = keys
                .iter()
                .map(|k| ambre_protocol::WrapCommit {
                    member: Id::<User>::parse_str(k["user_id"].as_str().unwrap()).unwrap(),
                    wrap: ambre_crypto::kem_wrap::wrap_digest(
                        &serde_json::from_value(k["doc_key_enc"].clone()).unwrap(),
                    ),
                })
                .collect();
            committed.sort_by_key(|c| *c.member.as_bytes());
            assert_eq!(link.wraps, committed);
            let mut dropped = link.clone();
            dropped.wraps.pop();
            assert!(
                crate::pipeline::open_link(&dropped, document_id, &new_doc_key).is_err(),
                "a link with a wrap dropped does not open"
            );
        }
        other => panic!("expected the revoke POST, got {other:?}"),
    }
}

/// `SYNC-143`: a member joined between the revoke's read and its post. The
/// relay refused it whole, so the revoke reads the members again and wraps
/// the same new key for the newcomer too. Each post names what it read.
#[tokio::test]
async fn a_revoke_refused_for_a_newcomer_is_built_again_under_a_new_key() {
    let (my_xk, _) = keypair(1);
    let (_a_xk, a_pub) = keypair(2);
    let (_c_xk, c_pub) = keypair(3);
    let (_n_xk, n_pub) = keypair(4);
    let mut params = revoke_params(&my_xk);
    let removed = params.user_id.to_string();
    let a = "11111111-1111-1111-1111-111111111111";
    let newcomer = "44444444-4444-4444-4444-444444444444";
    let me = params.author.user_id.to_string();
    let (log, own) = log_inviting(
        params.document_id,
        &params.author,
        &my_xk,
        &[(a, &a_pub), (&removed, &c_pub)],
    );
    // The newcomer's entry extends the log the first try read.
    let log_after = inviting_after(
        params.document_id,
        &params.author,
        &log,
        &[(newcomer, &n_pub)],
    );
    let own_after = own.clone();
    params.footing = footing_of(params.document_id, &log);

    let http = FakeHttp::new(vec![
        Ok(serde_json::json!({ "members": [
            own, member_row(a, "A", &a_pub), member_row(&removed, "Carol", &c_pub),
        ], "log": log })),
        Err(http::HttpError::refused(
            http::Method::Post,
            &crate::http::Target::relay("https://api.test/revoke"),
            ambre_core::HttpStatus::new(409),
            Some(RefusalCode::MembersChanged),
        )),
        Ok(serde_json::json!({ "members": [
            own_after, member_row(a, "A", &a_pub), member_row(&removed, "Carol", &c_pub),
            member_row(newcomer, "New", &n_pub),
        ], "log": log_after })),
        Ok(serde_json::json!({ "status": "revoked" })),
    ]);
    let (etx, erx, sink, lrx) = channels();
    revoke_task(&http, params, &etx, &sink).await;

    let Ok(SyncEvent::RevocationComplete { link, .. }) = erx.try_recv() else {
        panic!("expected RevocationComplete");
    };
    assert!(
        lrx.try_recv().is_err(),
        "a retry that lands reports nothing"
    );
    let calls = http.calls();
    assert_eq!(calls.len(), 4, "read, refused post, read again, post");
    let (Call::Post(_, first), Call::Post(_, second)) = (&calls[1], &calls[3]) else {
        panic!("expected two posts: {calls:?}");
    };
    assert_eq!(first["members"], serde_json::json!([me, a]));
    assert_eq!(second["members"], serde_json::json!([me, a, newcomer]));
    let wrapped: Vec<_> = second["keys"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| k["user_id"].as_str().unwrap())
        .collect();
    assert_eq!(
        wrapped,
        vec![me.as_str(), a, newcomer],
        "the newcomer gets a copy"
    );
    let (first, second) = (posted_link(first), posted_link(second));
    // `SYNC-352`: each try draws its own key, so the copy the refused try
    // wrapped opens nothing that the second try's key seals.
    assert_eq!(first.previous, second.previous, "one key replaced");
    assert_ne!(first.key, second.key, "a new key per try");
    // Each try signs the head it read (`SYNC-204`): the creation, its seal
    // and two invites, then the newcomer's invite too.
    assert_eq!(first.head.position, ambre_core::Seq::new(4));
    assert_eq!(second.head.position, ambre_core::Seq::new(5));
    assert_eq!(second, link);
}

/// `SYNC-143`: members that keep joining end the revoke after its tries,
/// with the refusal reported and no key swapped.
#[tokio::test]
async fn a_revoke_gives_up_after_its_tries() {
    let (my_xk, _) = keypair(1);
    let (_a_xk, a_pub) = keypair(2);
    let members = serde_json::json!({ "members": [
        member_row("11111111-1111-1111-1111-111111111111", "A", &a_pub),
    ] });
    let mut script = Vec::new();
    for _ in 0..ROTATION_TRIES {
        script.push(Ok(members.clone()));
        script.push(Err(http::HttpError::refused(
            http::Method::Post,
            &crate::http::Target::relay("https://api.test/revoke"),
            ambre_core::HttpStatus::new(409),
            Some(RefusalCode::MembersChanged),
        )));
    }
    let http = FakeHttp::new(script);
    let (etx, erx, sink, lrx) = channels();
    revoke_task(&http, revoke_params(&my_xk), &etx, &sink).await;
    assert!(erx.try_recv().is_err(), "no key swapped");
    assert!(matches!(
        lrx.try_recv(),
        Ok(LogicEvent::ApiError {
            failure: ApiFailure::Relay {
                status,
                code: Some(RefusalCode::MembersChanged),
            },
            ..
        }) if status.get() == 409
    ));
    assert_eq!(http.calls().len(), 2 * ROTATION_TRIES);
}

/// `SYNC-143`: an owed rotation refused for a newcomer reads the members
/// again, and the payment wraps for the newcomer too.
#[tokio::test]
async fn an_owed_rotation_refused_for_a_newcomer_is_paid_for_them() {
    let (my_xk, _) = keypair(1);
    let (_n_xk, n_pub) = keypair(4);
    let me = "11111111-1111-1111-1111-111111111111";
    let newcomer = "44444444-4444-4444-4444-444444444444";
    let mut params = settle_params(&my_xk);
    let owner = Author {
        user_id: Id::<User>::parse_str(me).unwrap(),
        ..author_of(&my_xk)
    };
    let (log, own) = log_inviting(params.document_id, &owner, &my_xk, &[]);
    let log_after = inviting_after(params.document_id, &owner, &log, &[(newcomer, &n_pub)]);
    let own_after = own.clone();
    params.footing = footing_of(params.document_id, &log);
    let http = FakeHttp::new(vec![
        Ok(serde_json::json!({ "members": [ own ],
            "rotation_owed": true, "log": log })),
        Err(http::HttpError::refused(
            http::Method::Post,
            &crate::http::Target::relay("https://api.test/rotate-key"),
            ambre_core::HttpStatus::new(409),
            Some(RefusalCode::MembersChanged),
        )),
        Ok(serde_json::json!({ "members": [
            own_after, member_row(newcomer, "New", &n_pub),
        ], "rotation_owed": true, "log": log_after })),
        Ok(serde_json::json!({ "status": "rotated" })),
    ]);
    let (etx, erx, _sink, _lrx) = channels();
    settle_task(&http, params, &etx).await;
    assert!(matches!(erx.try_recv(), Ok(SyncEvent::DebtSettled { .. })));
    let calls = http.calls();
    let Call::Post(_, body) = &calls[3] else {
        panic!("expected the second payment: {calls:?}");
    };
    assert_eq!(body["members"], serde_json::json!([me, newcomer]));
    assert_eq!(body["keys"].as_array().unwrap().len(), 2);
}

/// `SYNC-143`: an invitation names the key its copy wraps, so the relay
/// can refuse one a rotation overtook.
#[test]
fn an_invitation_names_the_key_it_wraps() {
    let (_, my_pub) = keypair(1);
    let (_i_xk, i_pub) = keypair(2);
    let doc_key = DocumentKey::generate();
    let req = build_invite_request(
        crate::sharing::test_signing(&my_pub),
        &recipient_of(&i_pub),
        TEST_DOC,
        InviteeName::Email("i@test".into()),
        &doc_key,
        Role::Editor,
        None,
        |_| Ok(None),
    )
    .unwrap();
    assert_eq!(req.key_id, doc_key.id());
}

/// `SYNC-143`: an invitation the relay refused for a key that changed is
/// reported as such, and nothing is sent as invited.
#[tokio::test]
async fn an_invitation_overtaken_by_a_rotation_is_reported() {
    let (_i_xk, i_pub) = keypair(2);
    let expect = i_pub;
    let http = FakeHttp::new(vec![
        Ok(user_search_json("invitee@test.local", &i_pub)),
        Ok(serde_json::json!({ "members": [] })),
        Err(http::HttpError::refused(
            http::Method::Post,
            &crate::http::Target::relay("https://api.test/share"),
            ambre_core::HttpStatus::new(409),
            Some(RefusalCode::KeyChanged),
        )),
    ]);
    let (etx, erx, sink, lrx) = channels();
    invite_task(&http, invite_params(expect), &etx, &sink).await;
    assert!(erx.try_recv().is_err());
    assert!(matches!(
        lrx.try_recv(),
        Ok(LogicEvent::ApiError {
            failure: ApiFailure::Relay {
                status,
                code: Some(RefusalCode::KeyChanged),
            },
            ..
        }) if status.get() == 409
    ));

    // Another refusal is no rotation: it says so in its own words.
    let http = FakeHttp::new(vec![
        Ok(user_search_json("invitee@test.local", &i_pub)),
        Ok(serde_json::json!({ "members": [] })),
        Err(http::HttpError::refused(
            http::Method::Post,
            &crate::http::Target::relay("https://api.test/share"),
            ambre_core::HttpStatus::new(403),
            None,
        )),
    ]);
    let (etx, _erx, sink, lrx) = channels();
    invite_task(&http, invite_params(expect), &etx, &sink).await;
    assert!(matches!(
        lrx.try_recv(),
        Ok(LogicEvent::ApiError {
            failure: ApiFailure::Relay { code: None, .. },
            ..
        })
    ));
}

/// A member who leaves a channel finds its `meta`. They post their own
/// removal there, signed and alone: the members who stay owe the
/// rotation. Holds `SYNC-311` for a departure. The entry caps the leaver
/// in the `meta` and in each other open document of the channel. Each
/// cap is the clock of its document, and no document of another log
/// takes one.
#[tokio::test]
async fn leaving_a_channel_posts_this_users_removal_on_its_meta() {
    let owner = Peer::new(1);
    let bob = Peer::new(2);
    let mut logged = Logged::new(&owner);
    logged.invite(&owner, &bob, Role::Editor);
    let me = bob.author.user_id;
    let meta = logged.document_id;
    let channel_id = Id::<Channel>::mint();
    let (segment, thread, elsewhere) = (
        Id::<Document>::from_bytes([0xd0; 16]),
        Id::<Document>::from_bytes([0x10; 16]),
        Id::<Document>::mint(),
    );
    let listing = serde_json::json!({ "documents": [
        { "document_id": segment.to_string(), "kind": "segment" },
        { "document_id": meta.to_string(), "kind": "meta" },
    ]});
    let http = FakeHttp::new(vec![
        Ok(listing),
        Ok(logged.answer()),
        Ok(serde_json::json!({ "status": "left" })),
    ]);
    let params = ChannelLeaveParams {
        channel_id,
        author: same(&bob.author),
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        own: crate::sharing::OwnKeys::test(&bob.xk),
        written: vec![
            (segment, meta, Seq::<DeltaAuthor>::new(7)),
            (meta, meta, Seq::<DeltaAuthor>::new(2)),
            (thread, meta, Seq::<DeltaAuthor>::new(0)),
            (elsewhere, elsewhere, Seq::<DeltaAuthor>::new(9)),
        ],
    };
    assert_eq!(leave_channel_task(&http, params).await, Ok(()));

    let calls = http.calls();
    assert_eq!(calls.len(), 3, "the listing, the members, the removal");
    assert!(
        matches!(&calls[0], Call::Get(url) if url.ends_with(&format!("/channels/{channel_id}/documents")))
    );
    assert!(
        matches!(&calls[1], Call::Get(url) if url.ends_with(&format!("/{meta}/members?standing={me}")))
    );
    let Call::Delete(url, body) = &calls[2] else {
        panic!("expected the leave DELETE, got {:?}", calls[2]);
    };
    assert!(url.ends_with(&format!("/documents/{meta}/share/{me}")));
    let entry = posted_entry(body);
    assert_eq!(
        (entry.member, entry.author, entry.act),
        (me, me, MembershipAct::Revoke)
    );
    assert_eq!(entry.cap, Some(Seq::<DeltaAuthor>::new(2)), "the meta");
    assert_eq!(
        entry.elsewhere,
        ambre_protocol::Elsewhere::Zero,
        "every other document of the channel takes zero (`SYNC-315`)"
    );
    let cap = |document, clock| ambre_protocol::DocumentCap {
        document,
        cap: Seq::<DeltaAuthor>::new(clock),
    };
    assert_eq!(
        entry.document_caps,
        [cap(thread, 0), cap(segment, 7)],
        "each open document of the channel at its own clock, in order"
    );
    assert!(body.get("keys").is_none(), "the leaver picks no key");
}

/// A leave the relay refuses, or a channel with no `meta`, answers the
/// reason, and nothing more is posted.
#[tokio::test]
async fn a_refused_leave_answers_its_reason() {
    let params = || ChannelLeaveParams {
        channel_id: Id::<Channel>::mint(),
        author: author(),
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        own: crate::sharing::OwnKeys::test(&keypair(1).0),
        written: Vec::new(),
    };
    let http = FakeHttp::new(vec![Err(http::HttpError::Local(
        ambre_core::LocalFailure::NoRelay,
    ))]);
    assert_eq!(
        leave_channel_task(&http, params()).await,
        Err(http::HttpError::Local(ambre_core::LocalFailure::NoRelay))
    );

    let no_meta = serde_json::json!({ "documents": [
        { "document_id": Id::<Document>::mint().to_string(), "kind": "segment" },
    ]});
    let http = FakeHttp::new(vec![Ok(no_meta)]);
    assert!(leave_channel_task(&http, params()).await.is_err());
    assert_eq!(http.calls().len(), 1, "nothing is posted");

    let listing = serde_json::json!({ "documents": [
        { "document_id": Id::<Document>::mint().to_string(), "kind": "meta" },
    ]});
    let http = FakeHttp::new(vec![
        Ok(listing),
        Ok(serde_json::json!({ "members": [] })),
        Err(http::HttpError::Local(ambre_core::LocalFailure::NoRelay)),
    ]);
    assert!(leave_channel_task(&http, params()).await.is_err());
    assert_eq!(http.calls().len(), 3, "a refusal is not tried again");
}

fn close_params(successor: Id<Segment>) -> SegmentCloseParams {
    SegmentCloseParams {
        channel_id: Id::<Channel>::mint(),
        closing: Id::<Segment>::mint(),
        successor,
        meta_key: DocumentKey::generate(),
        author: author(),
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        own: OwnKeys::test(&keypair(1).0),
    }
}

/// Holds `SYNC-163`. A close creates its successor, then asks the relay.
/// A winner deletes nothing; a loser deletes the successor it created,
/// and both learn the active segment.
#[tokio::test]
async fn a_lost_close_deletes_the_successor_it_created() {
    let created = serde_json::json!({
        "document_id": Id::<Document>::mint().to_string(), "doc_type": "murmure",
    });
    let mine = Id::<Segment>::mint();
    let answer = |active: Id<Segment>, created: bool| serde_json::json!({ "active": active.to_string(), "created": created });
    let http = FakeHttp::new(vec![Ok(created.clone()), Ok(answer(mine, true))]);
    let won = close_segment_task(&http, close_params(mine)).await;
    assert_eq!(
        won,
        Ok(http::ClosedSegmentResponse {
            active: mine,
            created: ambre_core::Creation::Created
        })
    );
    {
        let calls = http.calls();
        let [Call::Post(create, body), Call::Post(close, _)] = calls.as_slice() else {
            panic!("expected a create then a close, got {:?}", calls.len());
        };
        assert!(create.ends_with("/api/documents"));
        assert_eq!(body["document_id"], mine.document_id().to_string());
        assert!(close.ends_with("/segments"));
    }

    let winner = Id::<Segment>::mint();
    let http = FakeHttp::new(vec![
        Ok(created.clone()),
        Ok(answer(winner, false)),
        Ok(serde_json::Value::Null),
    ]);
    let lost = close_segment_task(&http, close_params(mine)).await;
    assert_eq!(
        lost,
        Ok(http::ClosedSegmentResponse {
            active: winner,
            created: ambre_core::Creation::Existing
        })
    );
    {
        let calls = http.calls();
        let Some(Call::Delete(url, _)) = calls.last() else {
            panic!("the loser deleted nothing");
        };
        assert!(url.ends_with(&format!("/documents/{}", mine.document_id())));
    }

    let http = FakeHttp::new(vec![
        Ok(created),
        Err(http::HttpError::Local(ambre_core::LocalFailure::NoRelay)),
    ]);
    let failed = close_segment_task(&http, close_params(mine)).await;
    assert_eq!(
        failed,
        Err(http::HttpError::Local(ambre_core::LocalFailure::NoRelay))
    );
    assert_eq!(http.calls().len(), 2, "a failed close deletes nothing");
}

/// `SYNC-164`: a close asked again names the successor it created. The
/// relay's answer reads as this client's own close, so nothing is
/// deleted.
#[tokio::test]
async fn a_close_asked_again_keeps_its_successor() {
    let mine = Id::<Segment>::mint();
    let created = serde_json::json!({
        "document_id": mine.document_id().to_string(), "doc_type": "murmure",
    });
    let answer = serde_json::json!({ "active": mine.to_string(), "created": true });
    let http = FakeHttp::new(vec![Ok(created), Ok(answer)]);
    let again = close_segment_task(&http, close_params(mine)).await;
    assert_eq!(
        again,
        Ok(http::ClosedSegmentResponse {
            active: mine,
            created: ambre_core::Creation::Created
        })
    );
    let calls = http.calls();
    let [Call::Post(_, create), Call::Post(_, close)] = calls.as_slice() else {
        panic!("expected a create then a close, got {:?}", calls.len());
    };
    assert_eq!(create["document_id"], mine.document_id().to_string());
    assert_eq!(close["successor"], mine.to_string());
}

fn amendments_params(amendments: Id<Document>) -> AmendmentsParams {
    AmendmentsParams {
        channel_id: Id::<Channel>::mint(),
        segment: Id::<Segment>::mint(),
        amendments,
        meta_key: DocumentKey::generate(),
        author: author(),
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        own: OwnKeys::test(&keypair(1).0),
    }
}

/// Holds `SYNC-166`. The amendments document is created, then
/// registered. A loser deletes its own and learns the winner's; a failed
/// registration deletes nothing.
#[tokio::test]
async fn a_lost_registration_deletes_the_amendments_it_created() {
    let mine = Id::<Document>::mint();
    let created = serde_json::json!({
        "document_id": mine.to_string(), "doc_type": "murmure",
    });
    let answer = |held: Id<Document>, created: bool| serde_json::json!({ "amendments": held.to_string(), "created": created });
    let http = FakeHttp::new(vec![Ok(created.clone()), Ok(answer(mine, true))]);
    assert_eq!(
        amendments_task(&http, amendments_params(mine)).await,
        Ok(mine)
    );
    {
        let calls = http.calls();
        let [Call::Post(create, body), Call::Post(link, linked)] = calls.as_slice() else {
            panic!(
                "expected a create then a registration, got {:?}",
                calls.len()
            );
        };
        assert!(create.ends_with("/api/documents"));
        assert_eq!(body["document_id"], mine.to_string());
        assert!(link.ends_with("/amendments"));
        assert_eq!(linked["amendments"], mine.to_string());
    }

    let winner = Id::<Document>::mint();
    let http = FakeHttp::new(vec![
        Ok(created.clone()),
        Ok(answer(winner, false)),
        Ok(serde_json::Value::Null),
    ]);
    assert_eq!(
        amendments_task(&http, amendments_params(mine)).await,
        Ok(winner)
    );
    {
        let calls = http.calls();
        let Some(Call::Delete(url, _)) = calls.last() else {
            panic!("the loser deleted nothing");
        };
        assert!(url.ends_with(&format!("/documents/{mine}")));
    }

    let http = FakeHttp::new(vec![
        Ok(created),
        Err(http::HttpError::Local(ambre_core::LocalFailure::NoRelay)),
    ]);
    let failed = amendments_task(&http, amendments_params(mine)).await;
    assert_eq!(
        failed,
        Err(http::HttpError::Local(ambre_core::LocalFailure::NoRelay))
    );
    assert_eq!(
        http.calls().len(),
        2,
        "a failed registration deletes nothing"
    );
}

/// The receipt a development relay signs over `thread` in `channel`.
fn dev_receipt(channel: Id<Channel>, thread: Id<Document>) -> FixedBytes<Signature> {
    let transcript = ambre_protocol::thread_erasure::link_transcript(channel, thread);
    let relay = SigningKey::from_bytes(&[0x4c; 32]);
    FixedBytes::from_array(ed25519_dalek::Signer::sign(&relay, transcript.as_bytes()).to_bytes())
}

/// Holds `SYNC-332`. An answer with no receipt fails the link, so no
/// root names the thread. So does a receipt that the link key did not
/// sign over that thread and that channel. A lost registration still
/// deletes the document it created first.
#[tokio::test]
async fn a_link_under_no_receipt_that_counts_names_no_thread() {
    let mine = Id::<Document>::mint();
    let params = thread_params(mine);
    let channel = params.channel_id;
    let created = serde_json::json!({
        "document_id": mine.to_string(), "doc_type": "murmure",
    });
    let unproven = [
        None,
        Some(FixedBytes::<Signature>::from_array([7; 64])),
        Some(dev_receipt(channel, Id::<Document>::mint())),
        Some(dev_receipt(Id::<Channel>::mint(), mine)),
        Some(FixedBytes::from_array(
            ed25519_dalek::Signer::sign(
                &author().signing_key,
                ambre_protocol::thread_erasure::link_transcript(channel, mine).as_bytes(),
            )
            .to_bytes(),
        )),
    ];
    for receipt in unproven {
        let mut answer = serde_json::json!({ "thread": mine.to_string(), "created": true });
        if let Some(receipt) = receipt {
            answer["receipt"] = serde_json::to_value(receipt).unwrap();
        }
        let http = FakeHttp::new(vec![Ok(created.clone()), Ok(answer)]);
        let mut p = thread_params(mine);
        p.channel_id = channel;
        assert_eq!(
            thread_task(&http, p).await,
            Err(http::HttpError::Local(
                ambre_core::LocalFailure::UnexpectedAnswer
            )),
            "{receipt:?} proves no link"
        );
    }

    let winner = Id::<Document>::mint();
    let lost = serde_json::json!({ "thread": winner.to_string(), "created": false });
    let http = FakeHttp::new(vec![Ok(created), Ok(lost), Ok(serde_json::Value::Null)]);
    assert!(thread_task(&http, params).await.is_err());
    assert!(
        matches!(http.calls().last(), Some(Call::Delete(url, _)) if url.ends_with(&format!("/documents/{mine}"))),
        "the loser deletes its own document before it fails"
    );
}

/// Holds `SYNC-334`. A root under a receipt that counts needs no fresh
/// one, whatever else it holds. One under none asks the receipt of the
/// link the relay holds, creates and deletes nothing, and takes the
/// answer only when it counts. A receipt over another thread, over
/// another channel or by another key gives nothing.
#[tokio::test]
async fn a_root_under_no_receipt_that_counts_asks_a_fresh_one() {
    let thread = Id::<Document>::mint();
    let mut params = thread_params(thread);
    params.step = ThreadStep::Held;
    let (channel, root) = (params.channel_id, params.root);
    let held = |signature| ambre_bus::LinkReceipt { thread, signature };
    let garbage = FixedBytes::<Signature>::from_array([7; 64]);
    let valid = dev_receipt(channel, thread);
    assert!(!fresh_needed(
        channel,
        thread,
        &[held(garbage), held(valid)]
    ));
    assert!(fresh_needed(channel, thread, &[held(garbage)]));
    assert!(fresh_needed(channel, thread, &[]));

    let answer = |receipt: Option<FixedBytes<Signature>>| {
        let mut answer = serde_json::json!({ "thread": thread.to_string(), "created": false });
        if let Some(receipt) = receipt {
            answer["receipt"] = serde_json::to_value(receipt).unwrap();
        }
        answer
    };
    let http = FakeHttp::new(vec![Ok(answer(Some(valid)))]);
    assert_eq!(
        thread_task(&http, params).await,
        Ok((thread, Some(valid))),
        "the relay's fresh receipt passes through"
    );
    assert!(
        matches!(http.calls().as_slice(), [Call::Post(url, body)]
            if url.ends_with(&format!("/api/channels/{channel}/threads/receipt"))
                && body["root"] == root.to_string()),
        "one ask, of that link, and no document created or deleted"
    );

    let unproven = [
        None,
        Some(garbage),
        Some(dev_receipt(channel, Id::<Document>::mint())),
        Some(dev_receipt(Id::<Channel>::mint(), thread)),
        Some(FixedBytes::from_array(
            ed25519_dalek::Signer::sign(
                &author().signing_key,
                ambre_protocol::thread_erasure::link_transcript(channel, thread).as_bytes(),
            )
            .to_bytes(),
        )),
    ];
    for receipt in unproven {
        let http = FakeHttp::new(vec![Ok(answer(receipt))]);
        let mut p = thread_params(thread);
        (p.channel_id, p.step) = (channel, ThreadStep::Held);
        assert!(
            thread_task(&http, p).await.is_err(),
            "{receipt:?} is no fresh receipt"
        );
    }
}

fn thread_params(thread: Id<Document>) -> ThreadParams {
    ThreadParams {
        channel_id: Id::<Channel>::mint(),
        root: Id::<Message>::mint(),
        thread,
        step: ThreadStep::Create {
            meta_key: DocumentKey::generate(),
            author: author(),
            own: OwnKeys::test(&keypair(1).0),
        },
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
    }
}

/// Holds `SYNC-169`. The thread document is created, then registered
/// for its root. A loser deletes its own and learns the winner's; a
/// failed registration deletes nothing.
#[tokio::test]
async fn a_lost_registration_deletes_the_thread_it_created() {
    let mine = Id::<Document>::mint();
    let params = thread_params(mine);
    let root = params.root;
    let created = serde_json::json!({
        "document_id": mine.to_string(), "doc_type": "murmure",
    });
    let channel = params.channel_id;
    let answer = |held: Id<Document>, created: bool| {
        let receipt = dev_receipt(channel, held);
        serde_json::json!({ "thread": held.to_string(), "created": created, "receipt": receipt })
    };
    let http = FakeHttp::new(vec![Ok(created.clone()), Ok(answer(mine, true))]);
    assert_eq!(
        thread_task(&http, params).await,
        Ok((mine, Some(dev_receipt(channel, mine)))),
        "the relay's receipt passes through"
    );
    {
        let calls = http.calls();
        let [Call::Post(create, body), Call::Post(link, linked)] = calls.as_slice() else {
            panic!("expected a create then a registration");
        };
        assert!(create.ends_with("/api/documents"));
        assert_eq!(body["document_id"], mine.to_string());
        assert!(link.ends_with("/threads"));
        assert_eq!(linked["thread"], mine.to_string());
        assert_eq!(linked["root"], root.to_string());
    }

    let winner = Id::<Document>::mint();
    let http = FakeHttp::new(vec![
        Ok(created.clone()),
        Ok(answer(winner, false)),
        Ok(serde_json::Value::Null),
    ]);
    let mut lost = thread_params(mine);
    lost.channel_id = channel;
    assert_eq!(
        thread_task(&http, lost).await,
        Ok((winner, Some(dev_receipt(channel, winner))))
    );
    {
        let calls = http.calls();
        let Some(Call::Delete(url, _)) = calls.last() else {
            panic!("the loser deleted nothing");
        };
        assert!(url.ends_with(&format!("/documents/{mine}")));
    }

    let http = FakeHttp::new(vec![
        Ok(created),
        Err(http::HttpError::Local(ambre_core::LocalFailure::NoRelay)),
    ]);
    let failed = thread_task(&http, thread_params(mine)).await;
    assert_eq!(
        failed,
        Err(http::HttpError::Local(ambre_core::LocalFailure::NoRelay))
    );
    assert_eq!(
        http.calls().len(),
        2,
        "a failed registration deletes nothing"
    );
}

/// A revoke the relay refuses changes nothing here either: no key is
/// swapped, and the user is told (`SYNC-041`).
#[tokio::test]
async fn a_refused_revoke_swaps_no_key() {
    let (my_xk, _) = keypair(1);
    let (_a_xk, a_pub) = keypair(2);
    let http = FakeHttp::new(vec![
        Ok(serde_json::json!({ "members": [
            member_row("11111111-1111-1111-1111-111111111111", "A", &a_pub),
        ] })),
        Err(http::HttpError::Local(ambre_core::LocalFailure::NoRelay)),
    ]);
    let (etx, erx, sink, lrx) = channels();
    revoke_task(&http, revoke_params(&my_xk), &etx, &sink).await;
    assert!(erx.try_recv().is_err(), "no key to install");
    assert!(matches!(
        lrx.try_recv().expect("ApiError"),
        LogicEvent::ApiError {
            failure: ApiFailure::Local(_),
            ..
        }
    ));
    assert_eq!(http.calls().len(), 2);
}

/// Leaving deletes this user's own share and posts nothing else: no key is
/// generated, so none reaches the members who stay (`SYNC-127`, `SYNC-130`).
#[tokio::test]
async fn leaving_posts_the_removal_alone_and_chooses_no_key() {
    let owner = Peer::new(1);
    let bob = Peer::new(2);
    let mut logged = Logged::new(&owner);
    logged.invite(&owner, &bob, Role::Editor);
    let me = bob.author.user_id;
    let http = FakeHttp::new(vec![
        Ok(logged.answer()),
        Ok(serde_json::json!({ "status": "left" })),
    ]);
    let (etx, erx, sink, lrx) = channels();
    let params = LeaveParams {
        open: OpenCopies::default(),
        id: ambre_bus::next_request(),
        document_id: logged.document_id,
        author: same(&bob.author),
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        own: crate::sharing::OwnKeys::test(&bob.xk),
        cap: Seq::<DeltaAuthor>::new(5),
        footing: None,
        rule: LogRule::document(),
    };
    leave_task(&http, params, &etx, &sink).await;
    assert!(matches!(
        erx.try_recv().expect("DocumentLeft"),
        SyncEvent::DocumentLeft { .. }
    ));
    assert!(lrx.try_recv().is_err());
    let calls = http.calls();
    assert_eq!(
        calls.len(),
        2,
        "the members read, then the removal: no POST"
    );
    assert!(matches!(&calls[0], Call::Get(_)));
    assert!(matches!(&calls[1], Call::Delete(u, _) if u.ends_with(&format!("/share/{me}"))));
    // The departure signs the last clock this user wrote (`SYNC-306`).
    let Call::Delete(_, body) = &calls[1] else {
        panic!("expected the leave DELETE: {calls:?}");
    };
    let entry = posted_entry(body);
    assert_eq!(entry.act, MembershipAct::Revoke);
    assert_eq!(entry.author, me);
    assert_eq!(entry.cap, Some(Seq::<DeltaAuthor>::new(5)));
}

/// A leave the relay refuses reaches the Logic thread as the relay's
/// refusal, its code kept. A setup still owed then reads as the setup,
/// never as a failure on this device.
#[tokio::test]
async fn a_refused_leave_keeps_the_relay_refusal() {
    let refusal = || {
        http::HttpError::refused(
            http::Method::Delete,
            &crate::http::Target::relay("https://api.test/share"),
            ambre_core::HttpStatus::new(403),
            Some(RefusalCode::SetupRequired),
        )
    };
    let http = FakeHttp::new(vec![
        Ok(serde_json::json!({ "members": [] })),
        Err(refusal()),
    ]);
    let (etx, _erx, sink, lrx) = channels();
    let params = LeaveParams {
        open: OpenCopies::default(),
        id: ambre_bus::next_request(),
        document_id: Id::<Document>::mint(),
        author: author(),
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        own: crate::sharing::OwnKeys::test(&keypair(1).0),
        cap: Seq::<DeltaAuthor>::new(0),
        footing: None,
        rule: LogRule::document(),
    };
    leave_task(&http, params, &etx, &sink).await;
    assert!(matches!(
        lrx.try_recv().expect("the refusal"),
        LogicEvent::SetupRequired
    ));

    let listing = serde_json::json!({ "documents": [
        { "document_id": Id::<Document>::mint().to_string(), "kind": "meta" },
    ]});
    let http = FakeHttp::new(vec![
        Ok(listing),
        Ok(serde_json::json!({ "members": [] })),
        Err(refusal()),
    ]);
    let params = ChannelLeaveParams {
        channel_id: Id::<Channel>::mint(),
        author: author(),
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        own: crate::sharing::OwnKeys::test(&keypair(1).0),
        written: Vec::new(),
    };
    let left = leave_channel_task(&http, params).await;
    assert!(left.is_err_and(|e| e.is(RefusalCode::SetupRequired)));
}

fn settle_params(my_xk: &StaticSecret) -> SettleParams {
    let document_id = Id::<Document>::mint();
    SettleParams {
        document_id,
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        previous: DocumentKey::generate(),
        signing_key: author_of(my_xk).signing_key,
        footing: footing_of(document_id, &[]),
        rule: LogRule::document(),
        catalogue: None,
    }
}

/// An owed rotation is paid with a fresh key wrapped for every member. The
/// key reaches the caller only once the relay stored it (`SYNC-128`).
#[tokio::test]
async fn an_owed_rotation_is_paid_for_every_member() {
    let (my_xk, _) = keypair(1);
    let (_a_xk, a_pub) = keypair(2);
    let mut params = settle_params(&my_xk);
    let owner = Author {
        user_id: Id::<User>::mint(),
        ..author_of(&my_xk)
    };
    let a = "22222222-2222-2222-2222-222222222222";
    let (log, own) = log_inviting(params.document_id, &owner, &my_xk, &[(a, &a_pub)]);
    params.footing = footing_of(params.document_id, &log);
    let http = FakeHttp::new(vec![
        Ok(serde_json::json!({ "rotation_owed": true, "members": [
            own,
            member_row(a, "A", &a_pub),
        ], "log": log })),
        Ok(serde_json::json!({ "status": "rotated" })),
    ]);
    let (etx, erx, _sink, _lrx) = channels();
    let (document_id, previous) = (params.document_id, params.previous.id());
    settle_task(&http, params, &etx).await;
    let SyncEvent::DebtSettled {
        new_doc_key, link, ..
    } = erx.try_recv().expect("DebtSettled")
    else {
        panic!("expected DebtSettled");
    };
    let opened = crate::pipeline::open_link(&link, document_id, &new_doc_key).unwrap();
    assert_eq!(opened.id(), previous, "the rotation leaves its link");
    match &http.calls()[1] {
        Call::Post(url, body) => {
            assert!(url.ends_with("/rotate-key"));
            assert_eq!(body["keys"].as_array().unwrap().len(), 2);
            assert_eq!(posted_link(body), link);
        }
        other => panic!("expected the rotate POST, got {other:?}"),
    }
}

/// A space admin re-keys a public channel for the members meta lists, and
/// reads them again when one joined meanwhile (the Murmure spaces spec).
/// The new key comes back sealed under the current space key, with meta's
/// anchor. The link it leaves opens the old key.
#[tokio::test]
async fn a_public_channel_is_rekeyed_under_the_current_space_key() {
    let (my_xk, my_pub) = keypair(1);
    let (_a_xk, a_pub) = keypair(2);
    let (space_id, channel_id) = (Id::<Space>::mint(), Id::<Channel>::mint());
    let meta = Id::<Meta>::mint();
    let head = serde_json::json!({
        "meta_id": meta.to_string(), "role": "editor", "length": 1,
    });
    // Meta's log, which another member created, signs A's key.
    let a = "22222222-2222-2222-2222-222222222222";
    let creator = Author {
        user_id: Id::<User>::mint(),
        signing_key: MasterSeed::from_array([8; 32]).derive_signing_key(),
        member_keys: crate::sharing::test_member_keys(&ambre_core::FixedBytes::from_array([0; 32])),
    };
    let me = "11111111-1111-1111-1111-111111111111";
    let (log, _) = log_inviting(
        meta.document_id(),
        &creator,
        &keypair(8).0,
        &[(me, &my_pub), (a, &a_pub)],
    );
    let anchor = membership_log::decode(&log[..1])
        .first()
        .and_then(membership_log::digest)
        .unwrap();
    let one = serde_json::json!({ "members": [
        member_row("11111111-1111-1111-1111-111111111111", "Me", &my_pub),
    ], "log": log });
    let two = serde_json::json!({ "members": [
        member_row("11111111-1111-1111-1111-111111111111", "Me", &my_pub),
        member_row(a, "A", &a_pub),
    ], "log": log });
    let changed = http::HttpError::refused(
        http::Method::Post,
        &crate::http::Target::relay("x"),
        ambre_core::HttpStatus::new(409),
        Some(RefusalCode::MembersChanged),
    );
    let http = FakeHttp::new(vec![
        Ok(head),
        Ok(one),
        Err(changed),
        Ok(two.clone()),
        Ok(serde_json::json!({ "status": "rotated" })),
    ]);
    let (etx, erx, _sink, _lrx) = channels();
    let (previous, space_key) = (DocumentKey::generate(), DocumentKey::generate());
    let wrapper = Rc::new(RefCell::new(kem_wrapper(&own_exchange_key(&my_xk))));
    let params = RotateChannelParams {
        space_id,
        channel_id,
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        signing_key: MasterSeed::from_array([9; 32]).derive_signing_key(),
        previous: previous.clone(),
        anchor,
        space_key: space_key.clone(),
        wrapper: Rc::clone(&wrapper),
        word: membership_log::SpaceWord::default(),
        footing: None,
    };
    rotate_channel_task(&http, params, &etx).await;
    let SyncEvent::ChannelRotated {
        space_id: s,
        channel_id: c,
        result: Ok((sealed, _)),
    } = erx.try_recv().expect("ChannelRotated")
    else {
        panic!("expected a rotated channel");
    };
    assert_eq!((s, c), (space_id, channel_id));
    assert_eq!(crate::channels::sealed_under(&sealed), Some(space_key.id()));
    let keys = crate::channels::tests::ring(&space_key, &[]);
    let (new_key, sealed_anchor) =
        crate::channels::unseal_channel_key(channel_id, &sealed, &keys).unwrap();
    assert_eq!(sealed_anchor, Some(anchor));
    {
        let calls = http.calls();
        assert_eq!(calls.len(), 5);
        assert!(
            matches!(&calls[0], Call::Get(u) if u.ends_with(&format!("/channels/{channel_id}/join")))
        );
        let rotate = format!("/documents/{}/rotate-key", meta.document_id());
        match &calls[4] {
            Call::Post(url, body) => {
                assert!(url.ends_with(&rotate));
                assert_eq!(body["keys"].as_array().unwrap().len(), 2, "read again");
                let link = posted_link(body);
                let opened =
                    crate::pipeline::open_link(&link, meta.document_id(), &new_key).unwrap();
                assert_eq!(opened.id(), previous.id());
            }
            other => panic!("expected the rotate POST, got {other:?}"),
        }
    }
    // `SYNC-346`: two reads of the members, one encapsulation per member.
    assert_eq!(wrapper.borrow().encapsulations().get(), 2);

    // A second channel of the same leave wraps for the same members, and
    // the wrapper derives no new pair key.
    let second = Id::<Channel>::mint();
    let http = FakeHttp::new(vec![
        Ok(serde_json::json!({
            "meta_id": meta.to_string(), "role": "editor", "length": 1,
        })),
        Ok(two.clone()),
        Ok(serde_json::json!({ "status": "rotated" })),
    ]);
    let params = RotateChannelParams {
        space_id,
        channel_id: second,
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        signing_key: MasterSeed::from_array([9; 32]).derive_signing_key(),
        previous: previous.clone(),
        anchor,
        space_key: space_key.clone(),
        wrapper: Rc::clone(&wrapper),
        word: membership_log::SpaceWord::default(),
        footing: None,
    };
    rotate_channel_task(&http, params, &etx).await;
    let Ok(SyncEvent::ChannelRotated { result: Ok(_), .. }) = erx.try_recv() else {
        panic!("expected the second channel rotated");
    };
    match &http.calls()[2] {
        Call::Post(_, body) => {
            assert_eq!(body["keys"].as_array().unwrap().len(), 2, "both members");
        }
        other => panic!("expected the rotate POST, got {other:?}"),
    }
    assert_eq!(
        wrapper.borrow().encapsulations().get(),
        2,
        "no new exchange"
    );

    // A refusal ends the rotation with its error.
    let http = FakeHttp::new(vec![Err(http::HttpError::Local(
        ambre_core::LocalFailure::NoRelay,
    ))]);
    let params = RotateChannelParams {
        space_id,
        channel_id,
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        signing_key: MasterSeed::from_array([9; 32]).derive_signing_key(),
        previous,
        anchor,
        space_key,
        wrapper,
        word: membership_log::SpaceWord::default(),
        footing: None,
    };
    rotate_channel_task(&http, params, &etx).await;
    assert!(matches!(
        erx.try_recv(),
        Ok(SyncEvent::ChannelRotated { result: Err(_), .. })
    ));
}

/// Audit `P27`: a footing held for another document than meta ends the
/// re-key before any write. It never stands in for meta's own anchor.
#[tokio::test]
async fn a_footing_of_another_document_ends_the_rekey() {
    let (my_xk, my_pub) = keypair(1);
    let meta = Id::<Meta>::mint();
    let creator = Author {
        user_id: Id::<User>::mint(),
        signing_key: MasterSeed::from_array([8; 32]).derive_signing_key(),
        member_keys: crate::sharing::test_member_keys(&ambre_core::FixedBytes::from_array([0; 32])),
    };
    let (log, _) = log_inviting(meta.document_id(), &creator, &keypair(8).0, &[]);
    let anchor = membership_log::decode(&log[..1])
        .first()
        .and_then(membership_log::digest)
        .unwrap();
    let http = FakeHttp::new(vec![
        Ok(serde_json::json!({
            "meta_id": meta.to_string(), "role": "editor", "length": 1,
        })),
        Ok(serde_json::json!({ "members": [
            member_row("11111111-1111-1111-1111-111111111111", "Me", &my_pub),
        ], "log": log })),
        Ok(serde_json::json!({ "status": "rotated" })),
    ]);
    let (etx, erx, _sink, _lrx) = channels();
    let other = Footing::sealed_in_catalogue(Id::<Document>::mint(), anchor);
    let params = RotateChannelParams {
        space_id: Id::<Space>::mint(),
        channel_id: Id::<Channel>::mint(),
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        signing_key: MasterSeed::from_array([9; 32]).derive_signing_key(),
        previous: DocumentKey::generate(),
        anchor,
        space_key: DocumentKey::generate(),
        wrapper: Rc::new(RefCell::new(kem_wrapper(&own_exchange_key(&my_xk)))),
        word: membership_log::SpaceWord::default(),
        footing: Some(other),
    };
    rotate_channel_task(&http, params, &etx).await;
    assert!(matches!(
        erx.try_recv(),
        Ok(SyncEvent::ChannelRotated { result: Err(_), .. })
    ));
    assert_eq!(http.calls().len(), 2, "no write after the members read");
}

/// Audit `N30`. Two members joined the channel
/// alone, past its creation. A space admin re-keys it under the word of
/// the space, so each self-joiner gets a copy. With no word, the walk
/// stops at the first self-join and only the admin's own copy remains.
#[tokio::test]
async fn a_channel_rekey_wraps_for_every_self_joiner() {
    let (my_xk, my_pub) = keypair(1);
    let meta = Id::<Meta>::mint();
    let creator = Author {
        user_id: Id::<User>::mint(),
        signing_key: MasterSeed::from_array([8; 32]).derive_signing_key(),
        member_keys: crate::sharing::test_member_keys(&ambre_core::FixedBytes::from_array([0; 32])),
    };
    let me = "11111111-1111-1111-1111-111111111111";
    let (mut log, _) = log_inviting(
        meta.document_id(),
        &creator,
        &keypair(8).0,
        &[(me, &my_pub)],
    );
    let mut entries = membership_log::decode(&log);
    let mut rows = vec![member_row(me, "Me", &my_pub)];
    let mut word = membership_log::SpaceWord::default();
    for (seed, uid) in [
        (2, "22222222-2222-2222-2222-222222222222"),
        (3, "33333333-3333-3333-3333-333333333333"),
    ] {
        let (joiner_xk, exchange) = keypair(seed);
        let joiner = Author {
            user_id: Id::<User>::parse_str(uid).unwrap(),
            ..author_of(&joiner_xk)
        };
        let member_key = FixedBytes::from_array(joiner.signing_key.verifying_key().to_bytes());
        let next = LogHead {
            position: ambre_protocol::place_after(entries.len()),
            previous: entries.last().and_then(membership_log::digest),
        };
        let draft = Draft {
            document: meta.document_id(),
            member: joiner.user_id,
            member_key,
            member_keys: crate::sharing::test_member_keys(&exchange),
            wrap: None,
            act: MembershipAct::SelfJoin,
            role: Role::Editor,
            key: None,
        };
        let entry = membership_log::sign(draft, next, joiner.user_id, &joiner.signing_key).unwrap();
        log.push(membership_log::encode(&entry).unwrap());
        entries.push(entry);
        rows.push(member_row(uid, "Joiner", &exchange));
        let keys = membership_log::MemberKeys {
            key: member_key,
            keys: crate::sharing::test_member_keys(&exchange),
        };
        word.present.insert(joiner.user_id, keys);
    }
    let anchor = entries.first().and_then(membership_log::digest).unwrap();
    let members = serde_json::json!({ "members": rows, "log": log });
    let wrapped = |word: membership_log::SpaceWord| {
        let http = FakeHttp::new(vec![
            Ok(serde_json::json!({
                "meta_id": meta.to_string(), "role": "editor", "length": 1,
            })),
            Ok(members.clone()),
            Ok(serde_json::json!({ "status": "rotated" })),
        ]);
        let params = RotateChannelParams {
            space_id: Id::<Space>::mint(),
            channel_id: Id::<Channel>::mint(),
            url_scheme: crate::http::UrlScheme::Https,
            api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
            signing_key: MasterSeed::from_array([9; 32]).derive_signing_key(),
            previous: DocumentKey::generate(),
            anchor,
            space_key: DocumentKey::generate(),
            wrapper: Rc::new(RefCell::new(kem_wrapper(&own_exchange_key(&my_xk)))),
            word,
            footing: None,
        };
        async move {
            let (etx, erx, _sink, _lrx) = channels();
            rotate_channel_task(&http, params, &etx).await;
            assert!(matches!(
                erx.try_recv(),
                Ok(SyncEvent::ChannelRotated { result: Ok(_), .. })
            ));
            match &http.calls()[2] {
                Call::Post(_, body) => body["keys"].as_array().unwrap().len(),
                other => panic!("expected the rotate POST, got {other:?}"),
            }
        }
    };
    assert_eq!(wrapped(word).await, 3, "the admin and both self-joiners");
    assert_eq!(
        wrapped(membership_log::SpaceWord::default()).await,
        1,
        "a word that holds no joiner wraps for the admin alone"
    );
}

/// `SYNC-143`: a rotation that keeps meeting newcomers ends after its
/// tries, an owed one and a channel's alike. Another refusal ends a
/// channel's at once.
#[tokio::test]
async fn a_rotation_that_keeps_meeting_newcomers_ends_after_the_tries() {
    let (my_xk, my_pub) = keypair(1);
    let members = serde_json::json!({ "rotation_owed": true, "members": [
        member_row("11111111-1111-1111-1111-111111111111", "Me", &my_pub),
    ] });
    let refused = |code| {
        http::HttpError::refused(
            http::Method::Post,
            &crate::http::Target::relay("x"),
            ambre_core::HttpStatus::new(409),
            code,
        )
    };
    let mut script = Vec::new();
    for _ in 0..ROTATION_TRIES {
        script.extend([
            Ok(members.clone()),
            Err(refused(Some(RefusalCode::MembersChanged))),
        ]);
    }
    let http = FakeHttp::new(script);
    let (etx, erx, _sink, _lrx) = channels();
    settle_task(&http, settle_params(&my_xk), &etx).await;
    assert!(matches!(
        erx.try_recv(),
        Ok(SyncEvent::DebtUnsettled { .. })
    ));
    assert_eq!(http.calls().len(), 2 * ROTATION_TRIES);

    let head = serde_json::json!({
        "meta_id": Id::<Meta>::mint().to_string(), "role": "editor", "length": 1,
    });
    let params = || RotateChannelParams {
        space_id: Id::<Space>::mint(),
        channel_id: Id::<Channel>::mint(),
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        signing_key: MasterSeed::from_array([9; 32]).derive_signing_key(),
        previous: DocumentKey::generate(),
        anchor: FixedBytes::from_array([5; 32]),
        space_key: DocumentKey::generate(),
        wrapper: Rc::new(RefCell::new(kem_wrapper(&own_exchange_key(&my_xk)))),
        word: membership_log::SpaceWord::default(),
        footing: None,
    };
    let mut script = vec![Ok(head.clone())];
    for _ in 0..ROTATION_TRIES {
        script.extend([
            Ok(members.clone()),
            Err(refused(Some(RefusalCode::MembersChanged))),
        ]);
    }
    let http = FakeHttp::new(script);
    rotate_channel_task(&http, params(), &etx).await;
    assert!(matches!(
        erx.try_recv(),
        Ok(SyncEvent::ChannelRotated { result: Err(_), .. })
    ));
    assert_eq!(http.calls().len(), 1 + 2 * ROTATION_TRIES);

    let http = FakeHttp::new(vec![Ok(head), Ok(members), Err(refused(None))]);
    rotate_channel_task(&http, params(), &etx).await;
    assert!(matches!(
        erx.try_recv(),
        Ok(SyncEvent::ChannelRotated { result: Err(_), .. })
    ));
    assert_eq!(http.calls().len(), 3, "another refusal is not tried again");
}

/// A debt already paid posts nothing, and a failed payment leaves the debt
/// for the next edit (`SYNC-128`).
#[tokio::test]
async fn a_paid_debt_posts_nothing_and_a_failed_one_is_retried() {
    let (my_xk, _) = keypair(1);
    let http = FakeHttp::new(vec![Ok(serde_json::json!({ "members": [] }))]);
    let (etx, erx, _sink, _lrx) = channels();
    settle_task(&http, settle_params(&my_xk), &etx).await;
    assert!(matches!(
        erx.try_recv().expect("DebtGone"),
        SyncEvent::DebtGone { .. }
    ));
    assert_eq!(http.calls().len(), 1);

    let http = FakeHttp::new(vec![
        Ok(serde_json::json!({ "rotation_owed": true, "members": [] })),
        Err(http::HttpError::Local(ambre_core::LocalFailure::NoRelay)),
    ]);
    settle_task(&http, settle_params(&my_xk), &etx).await;
    assert!(matches!(
        erx.try_recv().expect("DebtUnsettled"),
        SyncEvent::DebtUnsettled { .. }
    ));
}

/// A malformed identifier from the server stops the key verification. The
/// search answer is refused when read, so no key is pinned under an
/// invented id (`CHROME-074`).
#[tokio::test]
async fn fetch_invitee_key_refuses_a_malformed_id() {
    let (_invitee_xk, invitee_pub_hex) = keypair(2);
    let mut json = user_search_json("invitee@test.local", &invitee_pub_hex);
    json["users"][0]["id"] = serde_json::json!("not-a-uuid");
    let http = FakeHttp::new(vec![Ok(json)]);
    let (etx, erx, sink, lrx) = channels();
    fetch_invitee_key_task(&http, fetch_key_params(), &etx, &sink).await;
    assert!(erx.try_recv().is_err(), "no key to pin");
    assert!(matches!(
        lrx.try_recv().expect("ApiError"),
        LogicEvent::ApiError {
            failure: ApiFailure::Local(_),
            ..
        }
    ));
}

/// A member the rotation cannot re-wrap for is reported by name, after the
/// rotation went through for the others (`SYNC-043`).
#[tokio::test]
async fn revoke_reports_a_member_it_could_not_rewrap_for() {
    let (my_xk, _) = keypair(1);
    let (_a_xk, a_pub) = keypair(2);
    let http = FakeHttp::new(vec![
        Ok(serde_json::json!({ "members": [
            {
                "user_id": "11111111-1111-1111-1111-111111111111",
                "display_name": "A", "email": "a@test.local",
                "signing_pub_key": crate::sharing::test_signing(&a_pub), "exchange_pub_key": a_pub, "xwing_pub_key": crate::sharing::xwing_hex(&a_pub), "mldsa_pub_key": crate::sharing::mldsa_hex(&a_pub),
                "doc_key_enc": ambre_core::Encoded::<ambre_core::WrappedDocKey>::new(vec![0; 73]), "role": "editor",
                "wrapper_exchange_pub_key": a_pub,
            },
            {
                // The identity point: a key no wrap takes (`SYNC-035`).
                "user_id": "22222222-2222-2222-2222-222222222222",
                "display_name": "Broken", "email": "b@test.local",
                "signing_pub_key": "00".repeat(32), "exchange_pub_key": "00".repeat(32), "xwing_pub_key": crate::sharing::xwing_hex(&("00".repeat(32))), "mldsa_pub_key": crate::sharing::mldsa_hex(&("00".repeat(32))),
                "doc_key_enc": ambre_core::Encoded::<ambre_core::WrappedDocKey>::new(vec![0; 73]), "role": "editor",
                "wrapper_exchange_pub_key": "00".repeat(32),
            },
        ] })),
        Ok(serde_json::json!({ "status": "revoked" })),
    ]);
    let (etx, erx, sink, lrx) = channels();
    revoke_task(&http, revoke_params(&my_xk), &etx, &sink).await;
    assert!(matches!(
        erx.try_recv().expect("RevocationComplete"),
        SyncEvent::RevocationComplete { .. }
    ));
    match lrx.try_recv().expect("the skipped member is reported") {
        LogicEvent::KeyNotShared { members, .. } => {
            assert!(
                members.iter().any(|m| m.as_str() == "Broken"),
                "{members:?}"
            );
        }
        other => panic!("unexpected: {other:?}"),
    }
}

#[tokio::test]
async fn revoke_stops_when_the_members_cannot_be_read() {
    let (my_xk, _) = keypair(1);
    let http = FakeHttp::new(vec![Err(http::HttpError::Local(
        ambre_core::LocalFailure::NoRelay,
    ))]);
    let (etx, erx, sink, lrx) = channels();
    revoke_task(&http, revoke_params(&my_xk), &etx, &sink).await;

    match lrx.try_recv().expect("ApiError emitted") {
        LogicEvent::ApiError { failure, .. } => {
            assert_eq!(failure, ApiFailure::Local(LocalFailure::NoRelay))
        }
        other => panic!("unexpected: {other:?}"),
    }
    assert!(erx.try_recv().is_err());
    // Stopped after the failed read: nothing posted, so nothing removed.
    assert_eq!(http.calls().len(), 1);
}

fn list_params() -> ListMembersParams {
    let document_id = Id::<Document>::mint();
    ListMembersParams {
        id: Some(ambre_bus::next_request()),
        asked: ambre_core::Seq::nth(1),
        document_id,
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        own: crate::sharing::OwnKeys::test(&keypair(1).0),
        rule: LogRule::document(),
        log_document: document_id,
        footing: None,
        catalogue: None,
    }
}

#[tokio::test]
async fn list_members_maps_on_success_and_errors_otherwise() {
    // Success.
    let http = FakeHttp::new(vec![Ok(serde_json::json!({ "members": [ {
        "user_id": "11111111-1111-1111-1111-111111111111",
        "display_name": "A", "email": "a@test.local",
        "signing_pub_key": "00".repeat(32), "exchange_pub_key": "ab".repeat(32), "xwing_pub_key": crate::sharing::xwing_hex(&("ab".repeat(32))), "mldsa_pub_key": crate::sharing::mldsa_hex(&("ab".repeat(32))),
        "doc_key_enc": ambre_core::Encoded::<ambre_core::WrappedDocKey>::new(vec![0; 73]), "role": "viewer",
        "wrapper_exchange_pub_key": "ab".repeat(32),
    } ] }))]);
    let (etx, erx, _sink, _lrx) = channels();
    list_members_task(&http, list_params(), &etx).await;
    match erx.try_recv().expect("DocumentMembersReady") {
        SyncEvent::DocumentMembersReady { members, .. } => {
            assert_eq!(members.len(), 1);
            assert_eq!(members[0].role, Role::Viewer);
        }
        _ => panic!("unexpected event (want DocumentMembersReady)"),
    }

    // Failure -> HttpError.
    let http = FakeHttp::new(vec![Err(http::HttpError::Local(
        ambre_core::LocalFailure::NoRelay,
    ))]);
    let (etx, erx, _sink, _lrx) = channels();
    list_members_task(&http, list_params(), &etx).await;
    assert!(matches!(
        erx.try_recv().expect("HttpError"),
        SyncEvent::HttpError { .. }
    ));
}

// -- Presence directory (`sync`, "Presence identity") ----------------------

#[test]
fn presence_directory_maps_valid_entries() {
    let uid = Id::<User>::parse_str("11111111-1111-1111-1111-111111111111").unwrap();
    let key = FixedBytes::from_array([0xaa; 32]);
    let dir = presence_directory([(uid, Some(&key))]);

    assert_eq!(dir, vec![(FixedBytes::from_array([0xaa; 32]), uid)]);
}

/// Holds `SYNC-215`: the relay serves Alice's row with Mallory's key, so
/// that Mallory's deltas read as Alice's. The log bound that key to
/// Mallory, and the row is dropped; Mallory's own row stands. With no
/// anchored log, every row stands, as before the log.
#[test]
fn a_row_naming_a_key_the_log_binds_to_another_member_is_dropped() {
    use crate::membership_log::tests::{DOC, Person, append, created};
    let (alice, bob, mallory) = (Person::new(1), Person::new(2), Person::new(9));
    let mut entries = created(&alice, &bob);
    append(
        &mut entries,
        &alice,
        &mallory,
        MembershipAct::Invite,
        Role::Editor,
    );
    let anchor = entries.first().and_then(membership_log::digest);
    let rows = [
        (alice.id, mallory.public()),
        (mallory.id, mallory.public()),
        (bob.id, bob.public()),
    ];
    let served = || rows.iter().map(|(user, key)| (*user, Some(key)));
    let log = Log::walk(DOC, anchor, &entries, membership_log::no_self_join);
    assert_eq!(
        presence_directory_under(&log, served()),
        vec![(mallory.public(), mallory.id), (bob.public(), bob.id)]
    );
    let unanchored = Log::walk(DOC, None, &entries, membership_log::no_self_join);
    assert_eq!(presence_directory_under(&unanchored, served()).len(), 3);
}

#[test]
fn presence_directory_skips_unparsable_rows_without_inventing_ids() {
    // The answer reads whole, and the directory skips each row whose
    // signing key does not parse. A fabricated id would attribute a cursor
    // to the wrong person, which is what keying presence on the Id<User>
    // prevents.
    let row = |user_id: &str, signing_pub_key: String| {
        serde_json::json!({
            "user_id": user_id,
            "display_name": "A", "email": "a@test.local",
            "signing_pub_key": signing_pub_key, "exchange_pub_key": "ab".repeat(32), "xwing_pub_key": crate::sharing::xwing_hex(&("ab".repeat(32))), "mldsa_pub_key": crate::sharing::mldsa_hex(&("ab".repeat(32))),
            "doc_key_enc": ambre_core::Encoded::<ambre_core::WrappedDocKey>::new(vec![0; 73]),
            "role": "viewer", "wrapper_exchange_pub_key": "ab".repeat(32),
        })
    };
    let answer = serde_json::from_value::<http::DocumentMembersResponse>(serde_json::json!({
        "members": [
            row("33333333-3333-3333-3333-333333333333", "zz-not-hex".to_owned()),
            // 31 bytes: not a valid Ed25519 key.
            row("44444444-4444-4444-4444-444444444444", "bb".repeat(31)),
            row("11111111-1111-1111-1111-111111111111", "bb".repeat(32)),
        ]
    }))
    .expect("a malformed key never refuses the whole answer");
    assert_eq!(answer.members.len(), 3);
    let dir = presence_directory(
        answer
            .members
            .iter()
            .map(|m| (m.user_id, m.signing_pub_key.key())),
    );
    let good_uid = Id::<User>::parse_str("11111111-1111-1111-1111-111111111111").unwrap();
    assert_eq!(dir, vec![(FixedBytes::from_array([0xbb; 32]), good_uid)]);
}

// -- Own role (architecture) -----------------------------------------

#[test]
fn own_role_reads_our_own_row() {
    let me = Id::<User>::parse_str("11111111-1111-1111-1111-111111111111").unwrap();
    let other = Id::<User>::parse_str("22222222-2222-2222-2222-222222222222").unwrap();
    let role = own_role([(other, Role::Owner), (me, Role::Viewer)], Some(me));

    // Our own row wins: a peer being owner says nothing about our access.
    assert_eq!(role, Role::Viewer);
}

#[test]
fn own_role_falls_back_to_viewer_when_unresolvable() {
    let me = Id::<User>::parse_str("11111111-1111-1111-1111-111111111111").unwrap();
    let other = Id::<User>::parse_str("22222222-2222-2222-2222-222222222222").unwrap();

    // No session id yet.
    assert_eq!(own_role([(other, Role::Owner)], None), Role::Viewer);
    // No row for us in the response.
    assert_eq!(own_role([(other, Role::Owner)], Some(me)), Role::Viewer);
    // A valid role that is not a document role (channel / org side).
    assert_eq!(own_role([(me, Role::Admin)], Some(me)), Role::Viewer);
}

#[test]
fn own_role_reads_writable_roles() {
    let me = Id::<User>::parse_str("11111111-1111-1111-1111-111111111111").unwrap();
    for role in [Role::Owner, Role::Editor] {
        assert_eq!(own_role([(me, role)], Some(me)), role);
        assert!(role.can_write_document());
    }
}

#[tokio::test]
async fn list_members_refreshes_the_presence_directory() {
    let uid = "11111111-1111-1111-1111-111111111111";
    let key_hex = "cc".repeat(32);
    let http = FakeHttp::new(vec![Ok(serde_json::json!({ "members": [ {
        "user_id": uid,
        "display_name": "A", "email": "a@test.local",
        "signing_pub_key": key_hex, "exchange_pub_key": "ab".repeat(32), "xwing_pub_key": crate::sharing::xwing_hex(&("ab".repeat(32))), "mldsa_pub_key": crate::sharing::mldsa_hex(&("ab".repeat(32))),
        "doc_key_enc": ambre_core::Encoded::<ambre_core::WrappedDocKey>::new(vec![0; 73]), "role": "viewer",
        "wrapper_exchange_pub_key": "ab".repeat(32),
    } ] }))]);
    let (etx, erx, _sink, _lrx) = channels();
    list_members_task(&http, list_params(), &etx).await;

    match erx.try_recv().expect("DocumentMembersReady") {
        SyncEvent::DocumentMembersReady { signing_keys, .. } => {
            assert_eq!(
                signing_keys,
                vec![(
                    FixedBytes::from_array([0xcc; 32]),
                    Id::<User>::parse_str(uid).unwrap()
                )]
            );
        }
        _ => panic!("unexpected event (want DocumentMembersReady)"),
    }
}

// -- The signed membership log (`ambre-spec-membership.md`).

use ambre_bus::MemberStanding;
use ambre_core::Seq;
use ambre_protocol::LogPlaces;

/// A copy of `author`, for a task that takes its own.
fn same(author: &Author) -> Author {
    Author {
        user_id: author.user_id,
        signing_key: author.signing_key.clone(),
        member_keys: author.member_keys,
    }
}

/// One member of a logged document: an identity, a signing key and an
/// exchange key.
struct Peer {
    author: Author,
    xk: StaticSecret,
}

impl Peer {
    fn new(seed: u8) -> Self {
        let xk = keypair(seed).0;
        Self {
            author: Author {
                user_id: Id::<User>::from_bytes([seed; 16]),
                ..author_of(&xk)
            },
            xk,
        }
    }

    fn exchange_hex(&self) -> String {
        hex::encode(PublicKey::from(&self.xk).to_bytes())
    }
}

/// A document `owner` created with a log: its key, the rows and the
/// entries the relay serves for it.
struct Logged {
    document_id: Id<Document>,
    doc_key: DocumentKey,
    anchor: FixedBytes<EntryDigest>,
    owner_exchange: String,
    owner_signing: String,
    rows: Vec<serde_json::Value>,
    log: Vec<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
}

impl Logged {
    fn new(owner: &Peer) -> Self {
        Self::of(Id::<Document>::mint(), owner)
    }

    /// The log `owner` creates for `document_id`.
    fn of(document_id: Id<Document>, owner: &Peer) -> Self {
        let doc_key = DocumentKey::generate();
        let Creation {
            doc_key_enc: enc,
            entry,
            seal,
        } = creation(
            document_id,
            &doc_key,
            &OwnKeys::test(&owner.xk),
            &owner.author,
        )
        .unwrap();
        let anchor = membership_log::decode(std::slice::from_ref(&entry))
            .first()
            .and_then(membership_log::digest)
            .unwrap();
        let mut logged = Self {
            document_id,
            doc_key,
            anchor,
            owner_exchange: owner.exchange_hex(),
            owner_signing: signing_hex(&owner.author.signing_key),
            rows: Vec::new(),
            log: vec![entry, seal],
        };
        logged.row(owner, enc, Role::Owner);
        logged
    }

    fn row(
        &mut self,
        peer: &Peer,
        doc_key_enc: ambre_core::Encoded<ambre_core::WrappedDocKey>,
        role: Role,
    ) {
        self.rows.push(serde_json::json!({
            "user_id": peer.author.user_id.to_string(),
            "display_name": "Member", "email": "m@test.local",
            "signing_pub_key": signing_hex(&peer.author.signing_key),
            "exchange_pub_key": peer.exchange_hex(), "xwing_pub_key": crate::sharing::xwing_hex(&peer.exchange_hex()), "mldsa_pub_key": crate::sharing::mldsa_hex(&peer.exchange_hex()),
            "wrapper_exchange_pub_key": self.owner_exchange,
            "wrapper_signing_pub_key": self.owner_signing,
            "doc_key_enc": doc_key_enc, "role": role.to_string(),
        }));
    }

    /// The log walked from the anchor, with `more` entries after it.
    fn walk(&self, more: &[&str]) -> Log {
        let mut texts = self.log.clone();
        texts.extend(
            more.iter()
                .map(|text| serde_json::from_value(serde_json::json!(text)).unwrap()),
        );
        walk_served_under(
            self.document_id,
            Some(self.anchor),
            &texts,
            &LogRule::document(),
        )
    }

    /// `owner` invites `peer`: the entry joins the log and the row joins
    /// the members, with a copy sealing the anchor.
    fn invite(&mut self, owner: &Peer, peer: &Peer, role: Role) {
        let draft = Draft {
            document: self.document_id,
            member: peer.author.user_id,
            member_key: FixedBytes::from_array(peer.author.signing_key.verifying_key().to_bytes()),
            member_keys: crate::sharing::test_member_keys(&(own_exchange_key(&peer.xk))),
            wrap: None,
            act: MembershipAct::Invite,
            role,
            key: Some(self.doc_key.id()),
        };
        let entry = entry_at(self.walk(&[]).next(), draft, &owner.author)
            .unwrap()
            .unwrap();
        self.log.push(entry);
        let peer_pub = own_exchange_key(&peer.xk);
        let enc = wrap_anchored_b64(
            &owner.xk,
            &peer_pub,
            self.document_id,
            &self.doc_key,
            Some(self.anchor),
        )
        .unwrap();
        self.row(peer, enc, role);
    }

    /// `owner` revokes `peer`: the entry joins the log, and the row of
    /// `peer` stays, as a relay that keeps it serves it.
    fn revoke(&mut self, owner: &Peer, peer: &Peer) {
        let draft = Draft {
            document: self.document_id,
            member: peer.author.user_id,
            member_key: FixedBytes::from_array(peer.author.signing_key.verifying_key().to_bytes()),
            member_keys: crate::sharing::test_member_keys(&(own_exchange_key(&peer.xk))),
            wrap: None,
            act: MembershipAct::Revoke,
            role: Role::Editor,
            key: Some(DocumentKey::generate().id()),
        };
        let entry = entry_at(self.walk(&[]).next(), draft, &owner.author)
            .unwrap()
            .unwrap();
        self.log.push(entry);
    }

    /// The footing an open of this log accepts.
    fn footing(&self) -> Footing {
        footing_of(self.document_id, &self.log)
    }

    fn answer(&self) -> serde_json::Value {
        serde_json::json!({ "members": self.rows, "log": self.log })
    }
}

/// The entry a request body carries, decoded.
fn posted_entry(body: &serde_json::Value) -> ambre_protocol::MembershipEntry {
    let text = body["entry"]
        .as_str()
        .expect("the request carries an entry");
    membership_log::decode(&[serde_json::from_value(serde_json::json!(text)).unwrap()])
        .pop()
        .expect("the entry decodes")
}

/// Holds `SYNC-132` and `SYNC-104` at the creation: the creator signs the
/// first entry, and its own copy of the key seals that entry's digest. Holds
/// `SYNC-376` too: the second entry commits to the digest of that copy.
#[test]
fn a_new_document_signs_its_first_entry_and_seals_its_digest() {
    let owner = Peer::new(1);
    let logged = Logged::new(&owner);
    let resp: http::DocumentMembersResponse = serde_json::from_value(logged.answer()).unwrap();
    let (log, anchor) = served_log(
        logged.document_id,
        &crate::sharing::OwnKeys::test(&owner.xk),
        &resp,
    );
    assert_eq!(anchor, Some(logged.anchor));
    assert_eq!(
        log.standing(owner.author.user_id),
        (MemberStanding::Verified, Some(Role::Owner))
    );
    assert_eq!(log.wraps(owner.author.user_id), Some(logged.doc_key.id()));
    // The creator's own copy is a wrap of version 2 (`SYNC-375`), and the
    // seal after the creation commits to its digest (`SYNC-376`).
    let copy = &resp.members[0].doc_key_enc;
    assert!(is_version_2(copy));
    assert_eq!(
        log.copies(),
        [crate::membership_log::CommittedCopy {
            member: owner.author.user_id,
            key: logged.doc_key.id(),
            wrap: ambre_crypto::kem_wrap::wrap_digest(copy),
        }]
    );
}

/// Whether `copy` opens with the byte of the wrap of version 2.
fn is_version_2(copy: &ambre_core::Encoded<ambre_core::WrappedDocKey>) -> bool {
    copy.as_bytes().first() == Some(&ambre_crypto::WrapVersion::V2.byte())
}

/// Holds `SYNC-369` at the invite. An account the relay serves with no
/// post-quantum key gets no entry, and nothing is posted. The user reads a
/// failure that names the cause. The relay would refuse an entry that names
/// no digest of the keys it registered.
#[tokio::test]
async fn an_invitee_with_no_post_quantum_key_gets_no_entry() {
    let owner = Peer::new(1);
    let logged = Logged::new(&owner);
    let (_, invitee_hex) = keypair(2);
    let mut params = invite_params(invitee_hex);
    params.document_id = logged.document_id;
    params.doc_key = logged.doc_key.clone();
    params.author = same(&owner.author);
    params.footing = logged.footing();
    let mut search = user_search_json("invitee@test.local", &invitee_hex);
    let row = search["users"][0].as_object_mut().unwrap();
    row.remove("xwing_pubkey");
    row.remove("mldsa_pubkey");
    let http = FakeHttp::new(vec![Ok(search), Ok(logged.answer())]);
    let (etx, erx, sink, lrx) = channels();
    invite_task(&http, params, &etx, &sink).await;
    assert!(erx.try_recv().is_err(), "no invite is sent");
    // The user reads why, by a failure of its own.
    match lrx.try_recv().expect("ApiError emitted") {
        LogicEvent::ApiError { failure, .. } => {
            assert_eq!(failure, ApiFailure::Local(LocalFailure::NoPostQuantumKeys));
        }
        other => panic!("unexpected: {other:?}"),
    }
    assert!(
        http.calls()
            .iter()
            .all(|call| !matches!(call, Call::Post(..))),
        "nothing is posted"
    );
}

/// Holds `SYNC-105`, `SYNC-123` and `SYNC-132` at the invite. One request
/// carries the copy and the entry. The entry names the key the copy wraps
/// and links to the log, and the copy seals the anchor (`SYNC-104`).
#[tokio::test]
async fn an_invite_posts_its_signed_entry_beside_the_copy() {
    let owner = Peer::new(1);
    let logged = Logged::new(&owner);
    let (invitee_xk, invitee_hex) = keypair(2);
    let mut params = invite_params(invitee_hex);
    params.document_id = logged.document_id;
    params.doc_key = logged.doc_key.clone();
    params.author = same(&owner.author);
    params.footing = logged.footing();
    let http = FakeHttp::new(vec![
        Ok(user_search_json("invitee@test.local", &invitee_hex)),
        Ok(logged.answer()),
        Ok(serde_json::json!({
            "user_id": "55555555-5555-5555-5555-555555555555",
            "display_name": "Invitee",
        })),
    ]);
    let (etx, erx, sink, _lrx) = channels();
    invite_task(&http, params, &etx, &sink).await;
    assert!(matches!(erx.try_recv(), Ok(SyncEvent::InviteSent { .. })));

    let calls = http.calls();
    let Call::Post(_, body) = &calls[2] else {
        panic!("expected the share POST: {calls:?}");
    };
    let entry = posted_entry(body);
    let invitee = Id::<User>::parse_str("55555555-5555-5555-5555-555555555555").unwrap();
    assert_eq!(entry.act, MembershipAct::Invite);
    assert_eq!(entry.member, invitee);
    assert_eq!(entry.key, Some(logged.doc_key.id()));
    // The digest of the keys the search served (`SYNC-369`).
    assert_eq!(
        entry.member_keys,
        crate::sharing::test_member_keys(&invitee_hex)
    );
    // The entry commits to the copy beside it (`SYNC-371`).
    let copy: ambre_core::Encoded<ambre_core::WrappedDocKey> =
        serde_json::from_value(body["doc_key_enc"].clone()).unwrap();
    assert_eq!(entry.wrap, Some(ambre_crypto::kem_wrap::wrap_digest(&copy)));
    // The copy is a wrap of version 2 (`SYNC-375`).
    assert!(is_version_2(&copy));
    let text = body["entry"].as_str().unwrap();
    assert_eq!(
        logged.walk(&[text]).standing(invitee),
        (MemberStanding::Verified, Some(Role::Editor))
    );
    let (key, anchor) = open_v2(
        &invitee_xk,
        &owner.author.public(),
        logged.document_id,
        &copy,
    )
    .unwrap();
    assert_eq!(key.id(), logged.doc_key.id());
    assert_eq!(anchor, Some(logged.anchor));
}

/// An invite whose place another entry took is signed again after that
/// entry, so the log never forks (`SYNC-132`).
#[tokio::test]
async fn an_invite_overtaken_in_the_log_is_signed_again_after_it() {
    let owner = Peer::new(1);
    let mut logged = Logged::new(&owner);
    let first = logged.answer();
    let footing = logged.footing();
    logged.invite(&owner, &Peer::new(3), Role::Viewer);
    let (_invitee_xk, invitee_hex) = keypair(2);
    let mut params = invite_params(invitee_hex);
    params.document_id = logged.document_id;
    params.doc_key = logged.doc_key.clone();
    params.author = same(&owner.author);
    params.footing = footing;
    let http = FakeHttp::new(vec![
        Ok(user_search_json("invitee@test.local", &invitee_hex)),
        Ok(first),
        Err(http::HttpError::refused(
            http::Method::Post,
            &crate::http::Target::relay("https://api.test/share"),
            ambre_core::HttpStatus::new(409),
            Some(RefusalCode::LogMoved),
        )),
        Ok(logged.answer()),
        Ok(serde_json::json!({
            "user_id": "55555555-5555-5555-5555-555555555555",
            "display_name": "Invitee",
        })),
    ]);
    let (etx, erx, sink, lrx) = channels();
    invite_task(&http, params, &etx, &sink).await;
    assert!(matches!(erx.try_recv(), Ok(SyncEvent::InviteSent { .. })));
    assert!(lrx.try_recv().is_err());
    let calls = http.calls();
    let positions: Vec<Seq<LogPlaces>> = calls
        .iter()
        .filter_map(|call| match call {
            Call::Post(_, body) => Some(posted_entry(body).position),
            _ => None,
        })
        .collect();
    assert_eq!(
        positions,
        vec![Seq::<LogPlaces>::new(2), Seq::<LogPlaces>::new(3)]
    );
}

/// The rows a rotation of `logged` reads: the owner's under its own key,
/// and one row per `(peer, served key)`.
fn rotation_rows(
    owner: &Peer,
    served: &[(&Peer, FixedBytes<ambre_core::ExchangePublicKey>)],
) -> Vec<http::DocumentMemberEntry> {
    std::iter::once((owner, own_exchange_key(&owner.xk)))
        .chain(served.iter().map(|(peer, key)| (*peer, *key)))
        .map(|(peer, key)| member(&peer.author.user_id.to_string(), key))
        .collect()
}

/// `owner` re-invites the present or absent member `peer` by id, under
/// `exchange`, the key the user confirmed. Returns the body the share
/// posts, once the invite landed.
async fn invite_by_id(
    logged: &Logged,
    owner: &Peer,
    peer: &Peer,
    exchange: FixedBytes<ambre_core::ExchangePublicKey>,
) -> serde_json::Value {
    let mut params = invite_params(exchange);
    params.invitee_email = None;
    params.invitee = peer.author.user_id;
    params.document_id = logged.document_id;
    params.doc_key = logged.doc_key.clone();
    params.author = same(&owner.author);
    params.footing = logged.footing();
    let http = FakeHttp::new(vec![
        Ok(serde_json::json!({
            "signing_pubkey": signing_hex(&peer.author.signing_key),
            "exchange_pubkey": exchange, "xwing_pubkey": crate::sharing::xwing_hex(&exchange), "mldsa_pubkey": crate::sharing::mldsa_hex(&exchange),
        })),
        Ok(logged.answer()),
        Ok(serde_json::json!({
            "user_id": peer.author.user_id.to_string(),
            "display_name": "Member",
        })),
    ]);
    let (etx, erx, sink, lrx) = channels();
    invite_task(&http, params, &etx, &sink).await;
    assert!(matches!(erx.try_recv(), Ok(SyncEvent::InviteSent { .. })));
    assert!(lrx.try_recv().is_err(), "no ApiError on success");
    let calls = http.calls();
    let Some(Call::Post(_, body)) = calls.get(2) else {
        panic!("expected the share POST: {calls:?}");
    };
    body.clone()
}

/// `owner` invites `peer` by id while the relay serves `signing` and
/// `exchange` for them, and the share must refuse. Returns the failure
/// the Logic thread reads, after checking that no share left.
async fn refused_invite_by_id(
    logged: &Logged,
    owner: &Peer,
    peer: &Peer,
    signing: &SigningKey,
    exchange: FixedBytes<ambre_core::ExchangePublicKey>,
) -> LocalFailure {
    let mut params = invite_params(exchange);
    params.invitee_email = None;
    params.invitee = peer.author.user_id;
    params.document_id = logged.document_id;
    params.doc_key = logged.doc_key.clone();
    params.author = same(&owner.author);
    params.footing = logged.footing();
    let http = FakeHttp::new(vec![
        Ok(serde_json::json!({
            "signing_pubkey": signing_hex(signing),
            "exchange_pubkey": exchange, "xwing_pubkey": crate::sharing::xwing_hex(&exchange), "mldsa_pubkey": crate::sharing::mldsa_hex(&exchange),
        })),
        Ok(logged.answer()),
    ]);
    let (etx, erx, sink, lrx) = channels();
    invite_task(&http, params, &etx, &sink).await;
    assert!(erx.try_recv().is_err(), "no InviteSent");
    assert_eq!(http.calls().len(), 2, "the keys and the members alone");
    match lrx.try_recv().expect("ApiError emitted") {
        LogicEvent::ApiError {
            failure: ApiFailure::Local(failure),
            ..
        } => failure,
        other => panic!("unexpected: {other:?}"),
    }
}

/// Holds `SYNC-326`. Bob was an editor, and the owner revoked him. The
/// relay serves another exchange key for him, another signing key, or
/// both. The owner's re-invite of Bob reads each as a relay fault and
/// posts no share, as for a present member. The re-invite under the pair
/// the log last bound to Bob lands, and Bob is present again under it.
#[tokio::test]
async fn a_re_invite_of_a_revoked_member_under_other_keys_posts_nothing() {
    let owner = Peer::new(1);
    let bob = Peer::new(2);
    let relay = Peer::new(40);
    let mut logged = Logged::new(&owner);
    logged.invite(&owner, &bob, Role::Editor);
    logged.revoke(&owner, &bob);
    let rule = LogRule::document();
    let revoked = logged.footing().walk(&logged.log, &rule).unwrap();
    assert_eq!(
        revoked.log().standing(bob.author.user_id).0,
        MemberStanding::Revoked
    );
    let bob_pub = own_exchange_key(&bob.xk);
    let relay_pub = own_exchange_key(&relay.xk);
    for (case, signing, exchange) in [
        ("another exchange key", &bob.author.signing_key, relay_pub),
        ("another signing key", &relay.author.signing_key, bob_pub),
        ("both keys", &relay.author.signing_key, relay_pub),
    ] {
        let failure = refused_invite_by_id(&logged, &owner, &bob, signing, exchange).await;
        assert!(
            matches!(failure, LocalFailure::KeyReplaced(user) if user == bob.author.user_id),
            "{case}: {failure:?}"
        );
    }

    let body = invite_by_id(&logged, &owner, &bob, bob_pub).await;
    let text = body["entry"].as_str().unwrap();
    logged
        .log
        .push(serde_json::from_value(serde_json::json!(text)).unwrap());
    let after = logged.footing().walk(&logged.log, &rule).unwrap();
    assert_eq!(
        after.log().present_keys_digest(bob.author.user_id),
        Some(crate::sharing::test_member_keys(&bob_pub))
    );
    assert_eq!(
        after.log().standing(bob.author.user_id),
        (MemberStanding::Verified, Some(Role::Editor))
    );
}

/// Holds `SYNC-324`. Bob is a present editor. The relay serves another
/// exchange key for him, another signing key, or both. The owner's
/// invite of Bob reads each as a relay fault and posts no share. So no
/// entry signs a key of the relay's choice, and no rotation wraps for it.
/// The invite under the keys the log signs still lands, and Bob keeps
/// them.
#[tokio::test]
async fn an_invite_of_a_present_member_under_other_keys_posts_nothing() {
    let owner = Peer::new(1);
    let bob = Peer::new(2);
    let relay = Peer::new(40);
    let mut logged = Logged::new(&owner);
    logged.invite(&owner, &bob, Role::Editor);
    let bob_pub = own_exchange_key(&bob.xk);
    let relay_pub = own_exchange_key(&relay.xk);
    for (case, signing, exchange) in [
        ("another exchange key", &bob.author.signing_key, relay_pub),
        ("another signing key", &relay.author.signing_key, bob_pub),
        ("both keys", &relay.author.signing_key, relay_pub),
    ] {
        let failure = refused_invite_by_id(&logged, &owner, &bob, signing, exchange).await;
        assert!(
            matches!(failure, LocalFailure::KeyReplaced(user) if user == bob.author.user_id),
            "{case}: {failure:?}"
        );
    }

    let body = invite_by_id(&logged, &owner, &bob, bob_pub).await;
    let entry = posted_entry(&body);
    assert_eq!(
        entry.member_keys,
        crate::sharing::test_member_keys(&bob_pub)
    );
    let text = body["entry"].as_str().unwrap();
    logged
        .log
        .push(serde_json::from_value(serde_json::json!(text)).unwrap());
    let after = logged
        .footing()
        .walk(&logged.log, &LogRule::document())
        .unwrap();
    assert_eq!(
        after.log().present_keys_digest(bob.author.user_id),
        Some(crate::sharing::test_member_keys(&bob_pub))
    );
    assert_eq!(
        after.log().standing(bob.author.user_id),
        (MemberStanding::Verified, Some(Role::Editor))
    );
}

/// Holds `SYNC-286`. Carol holds a row that no entry of the log signs.
/// A rotation reports her and gives her no copy. The owner signs a fresh
/// invite of Carol under the key the user confirmed. She gets a copy of
/// the key in force, and the next rotation wraps for her.
#[tokio::test]
async fn a_member_left_out_of_a_rotation_gets_the_key_back_through_a_fresh_invite() {
    let owner = Peer::new(1);
    let carol = Peer::new(3);
    let mut logged = Logged::new(&owner);
    let carol_pub = own_exchange_key(&carol.xk);
    let rows = rotation_rows(&owner, &[(&carol, carol_pub)]);
    let rule = LogRule::document();

    let before = logged.footing().walk(&logged.log, &rule).unwrap();
    let (entries, unwrapped) = rotate_entries_for(
        &mut kem_wrapper(&own_exchange_key(&owner.xk)),
        logged.document_id,
        &DocumentKey::generate(),
        &before,
        &rows,
    );
    assert_eq!(entries.len(), 1, "the owner's own copy alone");
    assert_eq!(unwrapped.len(), 1, "Carol is reported");

    let body = invite_by_id(&logged, &owner, &carol, carol_pub).await;
    let enc = serde_json::from_value::<ambre_core::Encoded<ambre_core::WrappedDocKey>>(
        body["doc_key_enc"].clone(),
    )
    .unwrap();
    let wrapper = owner.author.public();
    let (key, anchor) = open_v2(&carol.xk, &wrapper, logged.document_id, &enc).unwrap();
    assert_eq!(key.id(), logged.doc_key.id(), "the key in force comes back");
    assert_eq!(anchor, Some(logged.anchor));
    let text = body["entry"].as_str().unwrap();
    logged
        .log
        .push(serde_json::from_value(serde_json::json!(text)).unwrap());
    let after = logged.footing().walk(&logged.log, &rule).unwrap();
    assert_eq!(
        after.log().standing(carol.author.user_id).0,
        MemberStanding::Verified
    );
    let next_key = DocumentKey::generate();
    let (entries, unwrapped) = rotate_entries_for(
        &mut kem_wrapper(&own_exchange_key(&owner.xk)),
        logged.document_id,
        &next_key,
        &after,
        &rows,
    );
    assert!(unwrapped.is_empty(), "nobody is left out");
    let copy = entries
        .iter()
        .find(|e| e.user_id == carol.author.user_id)
        .expect("the rotation wraps for Carol, invited back");
    assert_eq!(
        open_v2(&carol.xk, &wrapper, logged.document_id, &copy.doc_key_enc)
            .unwrap()
            .0
            .id(),
        next_key.id()
    );
}

/// Holds `SYNC-132` at the revoke: the request carries the entry that
/// removes the member and names the key the rotation installs. Holds
/// `SYNC-300` there too: the entry caps the member at the latest of
/// their deltas this client applied, under the key the log holds.
#[tokio::test]
async fn a_revoke_posts_the_entry_that_removes_the_member() {
    let owner = Peer::new(1);
    let carol = Peer::new(3);
    let mut logged = Logged::new(&owner);
    logged.invite(&owner, &carol, Role::Editor);
    let mut params = revoke_params(&owner.xk);
    params.document_id = logged.document_id;
    params.footing = logged.footing();
    params.user_id = carol.author.user_id;
    params.previous = logged.doc_key.clone();
    params.author = same(&owner.author);
    params.applied = HashMap::from([
        (carol.author.public(), Seq::<DeltaAuthor>::new(6)),
        (owner.author.public(), Seq::<DeltaAuthor>::new(9)),
    ]);
    let http = FakeHttp::new(vec![
        Ok(logged.answer()),
        Ok(serde_json::json!({ "status": "revoked" })),
    ]);
    let (etx, erx, sink, _lrx) = channels();
    revoke_task(&http, params, &etx, &sink).await;
    let Ok(SyncEvent::RevocationComplete { new_doc_key, .. }) = erx.try_recv() else {
        panic!("expected RevocationComplete");
    };
    let calls = http.calls();
    let Call::Post(_, body) = &calls[1] else {
        panic!("expected the revoke POST: {calls:?}");
    };
    let entry = posted_entry(body);
    assert_eq!(entry.act, MembershipAct::Revoke);
    assert_eq!(entry.key, Some(new_doc_key.id()));
    assert_eq!(entry.cap, Some(Seq::<DeltaAuthor>::new(6)));
    let text = body["entry"].as_str().unwrap();
    let log = logged.walk(&[text]);
    assert_eq!(
        log.standing(carol.author.user_id).0,
        MemberStanding::Revoked
    );
}

/// Holds `SYNC-311` at a revoke on the log of a channel's `meta`. The
/// entry caps the member in the `meta` and in each open document of the
/// channel. Each cap is the member's highest clock applied there, or
/// zero. The walk then binds each cap to its own document alone, and a
/// document the entry names no cap for takes zero (`SYNC-315`).
#[tokio::test]
async fn a_channel_revoke_caps_the_member_in_each_open_document() {
    let owner = Peer::new(1);
    let carol = Peer::new(3);
    let mut logged = Logged::new(&owner);
    logged.invite(&owner, &carol, Role::Editor);
    let meta = logged.document_id;
    let (segment, thread, unopened) = (
        Id::<Document>::from_bytes([0xd0; 16]),
        Id::<Document>::from_bytes([0x10; 16]),
        Id::<Document>::mint(),
    );
    let clock = Seq::<DeltaAuthor>::new;
    let mut params = revoke_params(&owner.xk);
    params.document_id = meta;
    params.footing = logged.footing();
    params.user_id = carol.author.user_id;
    params.previous = logged.doc_key.clone();
    params.author = same(&owner.author);
    params.applied = HashMap::from([(carol.author.public(), clock(2))]);
    params.channel_applied = vec![
        (
            segment,
            HashMap::from([
                (carol.author.public(), clock(40)),
                (owner.author.public(), clock(90)),
            ]),
        ),
        (thread, HashMap::from([(owner.author.public(), clock(5))])),
    ];
    let http = FakeHttp::new(vec![
        Ok(logged.answer()),
        Ok(serde_json::json!({ "status": "revoked" })),
    ]);
    let (etx, erx, sink, _lrx) = channels();
    revoke_task(&http, params, &etx, &sink).await;
    assert!(matches!(
        erx.try_recv(),
        Ok(SyncEvent::RevocationComplete { .. })
    ));
    let calls = http.calls();
    let Call::Post(_, body) = &calls[1] else {
        panic!("expected the revoke POST: {calls:?}");
    };
    let entry = posted_entry(body);
    assert_eq!(entry.cap, Some(clock(2)), "the meta at its own clock");
    let cap = |document, at| ambre_protocol::DocumentCap {
        document,
        cap: clock(at),
    };
    assert_eq!(
        entry.document_caps,
        [cap(thread, 0), cap(segment, 40)],
        "each open document at Carol's clock there, zero where she wrote nothing"
    );

    let log = logged.walk(&[body["entry"].as_str().unwrap()]);
    let carol_key = carol.author.public();
    let head = ambre_protocol::LogHead::EMPTY;
    let admits = |document, at| {
        membership_log::Writers::of_in(&log, document).admits_delta(&carol_key, clock(at), head)
    };
    assert!(admits(meta, 2) && !admits(meta, 3), "the meta cap");
    assert!(
        admits(segment, 40) && !admits(segment, 41),
        "the segment cap"
    );
    assert!(
        !admits(thread, 1),
        "a thread she never wrote in takes nothing"
    );
    assert!(
        !admits(unopened, 1),
        "a document the revoke names no cap for takes zero (`SYNC-315`)"
    );
}

/// Holds `SYNC-319` at a revoke on the log of a channel's `meta`. A
/// channel of 40 documents past the `meta` takes the revoke and two
/// continuations, each within the caps of one entry, in one request.
/// The walk then caps Carol in every document, at her clock there, and
/// the footing the task hands back stands past the whole run.
#[tokio::test]
async fn a_revoke_from_a_large_channel_caps_every_document_over_a_run_of_entries() {
    let owner = Peer::new(1);
    let carol = Peer::new(3);
    let mut logged = Logged::new(&owner);
    logged.invite(&owner, &carol, Role::Editor);
    let meta = logged.document_id;
    let clock = Seq::<DeltaAuthor>::new;
    let documents: Vec<Id<Document>> = (0..40u8)
        .map(|n| Id::<Document>::from_bytes([n.wrapping_add(0x40); 16]))
        .collect();
    let mut params = revoke_params(&owner.xk);
    params.document_id = meta;
    params.footing = logged.footing();
    params.user_id = carol.author.user_id;
    params.previous = logged.doc_key.clone();
    params.author = same(&owner.author);
    params.applied = HashMap::from([(carol.author.public(), clock(2))]);
    params.channel_applied = documents
        .iter()
        .zip(1u64..)
        .map(|(document, at)| {
            (
                *document,
                HashMap::from([(carol.author.public(), clock(at))]),
            )
        })
        .collect();
    let http = FakeHttp::new(vec![
        Ok(logged.answer()),
        Ok(serde_json::json!({ "status": "revoked" })),
    ]);
    let (etx, erx, sink, _lrx) = channels();
    revoke_task(&http, params, &etx, &sink).await;
    assert!(matches!(
        erx.try_recv(),
        Ok(SyncEvent::RevocationComplete { .. })
    ));
    let Ok(SyncEvent::FootingAdvanced { footing, .. }) = erx.try_recv() else {
        panic!("the footing advances past the run");
    };
    let calls = http.calls();
    let Call::Post(_, body) = &calls[1] else {
        panic!("expected the revoke POST: {calls:?}");
    };
    let continued: Vec<&str> = body["continued"]
        .as_array()
        .map(|all| all.iter().filter_map(serde_json::Value::as_str).collect())
        .unwrap_or_default();
    assert_eq!(
        continued.len(),
        2,
        "40 caps take the revoke and two continuations"
    );
    let mut sent = vec![body["entry"].as_str().unwrap()];
    sent.extend(continued);
    let entries = membership_log::decode(
        &sent
            .iter()
            .map(|text| serde_json::from_value(serde_json::json!(text)).unwrap())
            .collect::<Vec<_>>(),
    );
    assert!(
        entries
            .iter()
            .all(
                |e| ambre_core::Count::<ambre_protocol::DocumentCaps>::of(e.document_caps.len())
                    <= ambre_protocol::DOCUMENT_CAPS_MAX
            ),
        "no entry carries more caps than its budget row"
    );
    assert!(
        entries
            .iter()
            .skip(1)
            .all(|e| e.key.is_none() && e.cap.is_none()),
        "a continuation names no key and no cap of its own"
    );
    assert_eq!(
        entries.first().map(|e| e.elsewhere),
        Some(ambre_protocol::Elsewhere::Zero),
        "the revoke floors every other document (`SYNC-315`)"
    );

    let log = logged.walk(&sent);
    let mut texts = logged.log.clone();
    texts.extend(
        sent.iter()
            .map(|text| serde_json::from_value(serde_json::json!(text)).unwrap()),
    );
    assert_eq!(
        footing,
        footing_of(meta, &texts),
        "the footing passes the revoke and each continuation"
    );
    let carol_key = carol.author.public();
    let head = ambre_protocol::LogHead::EMPTY;
    let admits = |document, at| {
        membership_log::Writers::of_in(&log, document).admits_delta(&carol_key, clock(at), head)
    };
    assert!(admits(meta, 2) && !admits(meta, 3), "the meta cap");
    for (document, at) in documents.iter().zip(1u64..) {
        assert!(
            admits(*document, at) && !admits(*document, at + 1),
            "each document at Carol's clock there"
        );
    }
}

/// One row of the list the relay serves of the snapshots that stand
/// (`SRV-490`): `signer` signed for `author`'s snapshot of `document`.
fn listed(
    document: Id<Document>,
    author: &Peer,
    signer: &Peer,
    blob: u8,
) -> ambre_protocol::snapshot_confirm::ListedSnapshot {
    use ambre_protocol::snapshot_confirm::{Confirmed, confirm_transcript};
    let snapshot_id = Id::<ambre_core::id::Snapshot>::mint();
    let covered_seq = Seq::<ambre_core::Relay>::new(4);
    let digest = FixedBytes::from_array([blob; 32]);
    let public = author.author.public();
    let transcript = confirm_transcript(Confirmed {
        document_id: document,
        snapshot_id,
        covered_seq,
        author: &public,
        blob: &digest,
        head: None,
    });
    ambre_protocol::snapshot_confirm::ListedSnapshot {
        document_id: document,
        snapshot_id,
        covered_seq,
        author: public,
        confirmation: ambre_protocol::snapshot_confirm::SignedConfirmation {
            confirmer: signer.author.public(),
            signature: ambre_crypto::signature::sign_message(
                &signer.author.signing_key,
                &transcript,
            ),
            head: None,
            blob: Some(digest),
        },
    }
}

/// Holds `SYNC-401` and `SYNC-402`. Bob is revoked, leaves a document, or
/// leaves a channel. Each removal names the snapshots he sealed or confirmed
/// that the relay lists with a proof. A row leaves no name when its digest,
/// its document or its horizon was swapped. Nor does one another member signed
/// for another author, one a stranger signed, or one that does not read. The
/// removal is posted all the same, with no list at all too.
#[tokio::test]
async fn every_removal_names_the_standing_snapshots_it_can_prove() {
    #[derive(Debug, Clone, Copy)]
    enum Way {
        Revoked,
        LeavesTheDocument,
        LeavesTheChannel,
    }
    let (owner, bob, carol, eve) = (Peer::new(1), Peer::new(2), Peer::new(3), Peer::new(4));
    let mut logged = Logged::new(&owner);
    logged.invite(&owner, &bob, Role::Editor);
    logged.invite(&owner, &carol, Role::Editor);
    let meta = logged.document_id;
    let segment = Id::<Document>::from_bytes([0xd0; 16]);
    let hidden = Id::<Document>::from_bytes([0xd1; 16]);
    let clock = Seq::<DeltaAuthor>::new;

    let mut swapped_digest = listed(meta, &bob, &bob, 20);
    swapped_digest.confirmation.blob = Some(FixedBytes::from_array([21; 32]));
    let mut swapped_document = listed(segment, &bob, &bob, 22);
    swapped_document.document_id = meta;
    let mut swapped_horizon = listed(meta, &bob, &bob, 23);
    swapped_horizon.covered_seq = Seq::<ambre_core::Relay>::new(5);
    let mut no_digest = listed(meta, &bob, &bob, 24);
    no_digest.confirmation.blob = None;
    let mut rows: Vec<serde_json::Value> = [
        listed(meta, &bob, &bob, 1),
        listed(meta, &carol, &bob, 2),
        listed(meta, &bob, &carol, 3),
        listed(segment, &bob, &bob, 4),
        swapped_digest,
        swapped_document,
        swapped_horizon,
        no_digest,
        listed(meta, &carol, &carol, 25),
        listed(meta, &bob, &eve, 26),
        listed(hidden, &bob, &bob, 27),
    ]
    .iter()
    .map(|row| serde_json::to_value(row).unwrap())
    .collect();
    rows.push(serde_json::json!({ "document_id": "not an id" }));
    rows.push(serde_json::json!(null));

    let name = |document, byte: u8| ambre_protocol::StandingSnapshot {
        document,
        blob: FixedBytes::from_array([byte; 32]),
    };
    for way in [Way::Revoked, Way::LeavesTheDocument, Way::LeavesTheChannel] {
        for served in [Some(&rows), None] {
            let mut answer = logged.answer();
            if let Some(rows) = served {
                answer["standing"] = serde_json::json!(rows);
            }
            let done = Ok(serde_json::json!({ "status": "revoked" }));
            let (etx, _erx, sink, _lrx) = channels();
            let api_base = crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned());
            let http = match way {
                Way::Revoked => {
                    let mut params = revoke_params(&owner.xk);
                    params.document_id = meta;
                    params.footing = logged.footing();
                    params.user_id = bob.author.user_id;
                    params.previous = logged.doc_key.clone();
                    params.author = same(&owner.author);
                    params.channel_applied = vec![(segment, HashMap::new())];
                    let http = FakeHttp::new(vec![Ok(answer), done]);
                    revoke_task(&http, params, &etx, &sink).await;
                    http
                }
                Way::LeavesTheDocument => {
                    let params = LeaveParams {
                        open: OpenCopies::default(),
                        id: ambre_bus::next_request(),
                        document_id: meta,
                        author: same(&bob.author),
                        url_scheme: crate::http::UrlScheme::Https,
                        api_base,
                        own: crate::sharing::OwnKeys::test(&bob.xk),
                        cap: clock(3),
                        footing: None,
                        rule: LogRule::document(),
                    };
                    let http = FakeHttp::new(vec![Ok(answer), done]);
                    leave_task(&http, params, &etx, &sink).await;
                    http
                }
                Way::LeavesTheChannel => {
                    let listing = serde_json::json!({ "documents": [
                        { "document_id": segment.to_string(), "kind": "segment" },
                        { "document_id": meta.to_string(), "kind": "meta" },
                    ]});
                    let params = ChannelLeaveParams {
                        channel_id: Id::<Channel>::mint(),
                        author: same(&bob.author),
                        url_scheme: crate::http::UrlScheme::Https,
                        api_base,
                        own: crate::sharing::OwnKeys::test(&bob.xk),
                        written: vec![(meta, meta, clock(2)), (segment, meta, clock(7))],
                    };
                    let http = FakeHttp::new(vec![Ok(listing), Ok(answer), done]);
                    assert_eq!(leave_channel_task(&http, params).await, Ok(()));
                    http
                }
            };
            let calls = http.calls();
            let (Some(Call::Post(_, body)) | Some(Call::Delete(_, body))) = calls.last() else {
                panic!("{way:?}: no removal in {calls:?}");
            };
            let mut expected = Vec::new();
            if served.is_some() {
                expected.extend([name(meta, 1), name(meta, 2), name(meta, 3)]);
                if !matches!(way, Way::LeavesTheDocument) {
                    expected.push(name(segment, 4));
                }
                expected.sort_by(ambre_protocol::StandingSnapshot::order);
            }
            assert_eq!(posted_entry(body).standing, expected, "{way:?}");
        }
    }
}

/// How a member leaves a space.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SpaceExit {
    /// Their own press on Leave.
    Leaves,
    /// The deletion of their account, which reads no cap.
    DeletesTheAccount,
    /// An owner removes them.
    Removed,
}

/// The channels a members answer lists for the removal of a member from their
/// space, `total` of them.
fn space_channels(
    listed: &[(
        &Logged,
        Vec<ambre_protocol::snapshot_confirm::ListedSnapshot>,
    )],
    total: usize,
) -> serde_json::Value {
    let listed: Vec<_> = listed
        .iter()
        .map(|(channel, standing)| {
            serde_json::json!({
                "head": {
                    "meta_id": channel.document_id.to_string(), "role": "editor",
                    "length": channel.log.len(), "last": channel.log.last(),
                },
                "standing": standing,
            })
        })
        .collect();
    serde_json::json!({ "listed": listed, "total": total })
}

/// Bob ends his membership of `space` by `way`, against the scripted answers.
async fn exit_space(
    way: SpaceExit,
    http: &FakeHttp,
    space: &Logged,
    (owner, bob): (&Peer, &Peer),
    open: OpenCopies,
) -> Option<ApiFailure> {
    let (etx, _erx, sink, lrx) = channels();
    let api_base = crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned());
    match way {
        SpaceExit::Removed => {
            let mut params = revoke_params(&owner.xk);
            params.document_id = space.document_id;
            params.footing = space.footing();
            params.user_id = bob.author.user_id;
            params.previous = space.doc_key.clone();
            params.author = same(&owner.author);
            params.open = open;
            revoke_task(http, params, &etx, &sink).await;
        }
        SpaceExit::Leaves => {
            let params = LeaveParams {
                id: ambre_bus::next_request(),
                document_id: space.document_id,
                author: same(&bob.author),
                url_scheme: crate::http::UrlScheme::Https,
                api_base,
                own: OwnKeys::test(&bob.xk),
                cap: Seq::<DeltaAuthor>::new(3),
                footing: Some(space.footing()),
                rule: LogRule::document(),
                open,
            };
            leave_task(http, params, &etx, &sink).await;
        }
        SpaceExit::DeletesTheAccount => {
            let left = leave_document(
                http,
                space.document_id,
                &bob.author,
                Written {
                    open,
                    ..Written::default()
                },
                &crate::http::Url::<crate::http::ApiRoot>::of(
                    crate::http::UrlScheme::Https,
                    &api_base,
                ),
                &OwnKeys::test(&bob.xk),
                None,
            )
            .await;
            return left.err().map(|e| crate::http::Reported::failure(&e));
        }
    }
    lrx.try_iter().find_map(|event| match event {
        LogicEvent::ApiError { failure, .. } => Some(failure),
        _ => None,
    })
}

/// The body of the last write `http` took.
fn last_write(http: &FakeHttp) -> serde_json::Value {
    match http.calls().last() {
        Some(Call::Post(_, body) | Call::Delete(_, body)) => body.clone(),
        other => panic!("no write: {other:?}"),
    }
}

/// Holds `SYNC-403`. Bob leaves a space, deletes his account, or an owner
/// removes him. One request carries the entry of the space and one for each
/// channel listed. Each names the snapshots of his that stand there. It caps
/// him in the documents open here. Every other one stays uncapped, so no
/// word of his is lost in a channel nobody opened.
#[tokio::test]
async fn every_exit_from_a_space_signs_for_each_channel() {
    let (owner, bob) = (Peer::new(1), Peer::new(2));
    let mut logs: Vec<Logged> = (0..3).map(|_| Logged::new(&owner)).collect();
    for log in &mut logs {
        log.invite(&owner, &bob, Role::Editor);
    }
    let [space, opened, closed] = &logs[..] else {
        panic!("three logs");
    };
    let segment = Id::<Document>::from_bytes([0xd0; 16]);
    let unread = Id::<Document>::from_bytes([0xd1; 16]);
    let hidden = Id::<Document>::from_bytes([0xd2; 16]);
    let clock = Seq::<DeltaAuthor>::new;
    let bob_key = bob.author.public();
    let wrote = |at| Applied::from([(bob_key, clock(at))]);
    for way in [
        SpaceExit::Leaves,
        SpaceExit::DeletesTheAccount,
        SpaceExit::Removed,
    ] {
        let mut answer = space.answer();
        answer["channels"] = space_channels(
            &[
                (opened, vec![listed(segment, &bob, &owner, 4)]),
                (closed, vec![listed(hidden, &bob, &bob, 5)]),
            ],
            2,
        );
        let http = FakeHttp::new(vec![
            Ok(answer),
            Ok(serde_json::json!({ "status": "revoked" })),
        ]);
        let open = OpenCopies {
            documents: vec![
                (opened.document_id, opened.document_id, wrote(2)),
                (segment, opened.document_id, wrote(7)),
                (unread, opened.document_id, wrote(0)),
            ],
            footings: HashMap::new(),
        };
        assert_eq!(
            exit_space(way, &http, space, (&owner, &bob), open).await,
            None,
            "{way:?}"
        );

        let body = last_write(&http);
        assert_eq!(posted_entry(&body).document, space.document_id, "{way:?}");
        let sent = body["channels"].as_array().expect("the channels");
        assert_eq!(sent.len(), 2, "{way:?}");
        let head = ambre_protocol::LogHead::EMPTY;
        for (channel, posted) in [opened, closed].into_iter().zip(sent) {
            assert_eq!(
                posted["meta_id"],
                channel.document_id.to_string(),
                "{way:?}"
            );
            let log = channel.walk(&[posted["entry"].as_str().unwrap()]);
            assert_eq!(log.present_key(bob.author.user_id), None, "{way:?}");
            let admits = |document, at| {
                membership_log::Writers::of_in(&log, document).admits_delta(
                    &bob_key,
                    clock(at),
                    head,
                )
            };
            let stands = |document, byte| {
                membership_log::Writers::of_in(&log, document)
                    .names_standing(&bob_key, &FixedBytes::from_array([byte; 32]))
            };
            if channel.document_id == opened.document_id {
                assert!(admits(channel.document_id, 2) && !admits(channel.document_id, 3));
                assert!(admits(segment, 7) && !admits(segment, 8), "{way:?}");
                assert!(stands(segment, 4), "{way:?}");
            } else {
                assert!(admits(channel.document_id, 90), "{way:?}");
                assert!(stands(hidden, 5), "{way:?}");
            }
            // A document not open here, or whose words by Bob are unknown,
            // takes no cap.
            assert!(admits(hidden, 90) && admits(unread, 90), "{way:?}");
        }
    }
}

/// Holds `SYNC-403`: a log that moved is read again whole, and a channel log
/// cut before a head this session walked signs nothing.
#[tokio::test]
async fn an_exit_from_a_space_reads_again_and_refuses_a_cut_log() {
    let (owner, bob, carol) = (Peer::new(1), Peer::new(2), Peer::new(3));
    let mut space = Logged::new(&owner);
    let mut channel = Logged::new(&owner);
    space.invite(&owner, &bob, Role::Editor);
    channel.invite(&owner, &bob, Role::Editor);
    let answer = |channel: &Logged| {
        let mut answer = space.answer();
        answer["channels"] = space_channels(&[(channel, Vec::new())], 1);
        answer
    };
    let short = answer(&channel);
    channel.invite(&owner, &carol, Role::Editor);
    let whole = answer(&channel);
    for way in [
        SpaceExit::Leaves,
        SpaceExit::DeletesTheAccount,
        SpaceExit::Removed,
    ] {
        let moved = || {
            Err(http::HttpError::refused(
                http::Method::Delete,
                &crate::http::Target::relay("https://api.test/share"),
                ambre_core::HttpStatus::new(409),
                Some(RefusalCode::LogMoved),
            ))
        };
        let done = Ok(serde_json::json!({ "status": "revoked" }));
        let http = FakeHttp::new(vec![Ok(short.clone()), moved(), Ok(whole.clone()), done]);
        let peers = (&owner, &bob);
        let failed = exit_space(way, &http, &space, peers, OpenCopies::default()).await;
        assert_eq!(failed, None, "{way:?}");
        let body = last_write(&http);
        let log = channel.walk(&[body["channels"][0]["entry"].as_str().unwrap()]);
        assert_eq!(log.present_key(bob.author.user_id), None, "{way:?}");

        let open = || OpenCopies {
            documents: Vec::new(),
            footings: HashMap::from([(channel.document_id, channel.footing())]),
        };
        let done = Ok(serde_json::json!({ "status": "revoked" }));
        let http = FakeHttp::new(vec![Ok(whole.clone()), done]);
        assert_eq!(
            exit_space(way, &http, &space, peers, open()).await,
            None,
            "{way:?}: the log reaches the head this session walked"
        );

        let http = FakeHttp::new(vec![Ok(short.clone())]);
        assert_eq!(
            exit_space(way, &http, &space, peers, open()).await,
            Some(ApiFailure::Local(LocalFailure::LogDiverged)),
            "{way:?}"
        );
        assert_eq!(http.calls().len(), 1, "{way:?}: nothing was posted");
    }
}

/// Holds `SYNC-404`: a member of more channels than one request signs for
/// leaves nothing, and learns how many channels to leave first. An owner
/// removes them all the same.
#[tokio::test]
async fn too_many_channels_hold_back_a_leave_and_no_removal() {
    let (owner, bob) = (Peer::new(1), Peer::new(2));
    let mut space = Logged::new(&owner);
    space.invite(&owner, &bob, Role::Editor);
    let mut channel = Logged::new(&owner);
    channel.invite(&owner, &bob, Role::Editor);
    let most = usize::try_from(ambre_protocol::SPACE_REMOVALS_MAX.get()).unwrap();
    for (total, over) in [(most, None), (most + 3, Some(3))] {
        for way in [
            SpaceExit::Leaves,
            SpaceExit::DeletesTheAccount,
            SpaceExit::Removed,
        ] {
            let mut answer = space.answer();
            answer["channels"] = space_channels(&[(&channel, Vec::new())], total);
            let done = Ok(serde_json::json!({ "status": "revoked" }));
            let http = FakeHttp::new(vec![Ok(answer), done]);
            let peers = (&owner, &bob);
            let failed = exit_space(way, &http, &space, peers, OpenCopies::default()).await;
            let held = over.filter(|_| way != SpaceExit::Removed);
            assert_eq!(
                failed,
                held.map(|over| ApiFailure::Local(LocalFailure::TooManySpaceChannels(
                    ambre_core::Count::new(over)
                ))),
                "{way:?} of {total}"
            );
            let calls = if held.is_some() { 1 } else { 2 };
            assert_eq!(http.calls().len(), calls, "{way:?} of {total}");
        }
    }
}

/// Holds `SYNC-404` in bytes. Every channel of a departure at the bound caps
/// and names as much as one entry holds, and the relay reads the whole body.
#[tokio::test]
async fn a_departure_at_the_bound_fits_one_request() {
    let (owner, bob) = (Peer::new(1), Peer::new(2));
    let mut space = Logged::new(&owner);
    space.invite(&owner, &bob, Role::Editor);
    let most = ambre_protocol::SPACE_REMOVALS_MAX.get();
    let mut logs = Vec::new();
    let mut open = OpenCopies::default();
    for n in 0..most {
        let mut channel = Logged::new(&owner);
        channel.invite(&owner, &bob, Role::Editor);
        let documents: Vec<Id<Document>> = (0..ambre_protocol::DOCUMENT_CAPS_MAX.get())
            .map(|_| Id::<Document>::mint())
            .collect();
        open.documents.extend(documents.iter().map(|document| {
            let clocks = Applied::from([(bob.author.public(), Seq::new(u64::from(n) + 1_000))]);
            (*document, channel.document_id, clocks)
        }));
        let names = (0..ambre_protocol::STANDING_SNAPSHOTS_MAX.get())
            .map(|blob| listed(documents[0], &bob, &bob, u8::try_from(blob).unwrap()))
            .collect();
        logs.push((channel, names));
    }
    let listed: Vec<_> = logs
        .iter()
        .map(|(log, names): &(Logged, Vec<_>)| (log, names.clone()))
        .collect();
    let mut answer = space.answer();
    answer["channels"] = space_channels(&listed, listed.len());
    let done = Ok(serde_json::json!({ "status": "revoked" }));
    let http = FakeHttp::new(vec![Ok(answer), done]);
    let failed = exit_space(SpaceExit::Leaves, &http, &space, (&owner, &bob), open).await;
    assert_eq!(failed, None);
    let body = last_write(&http);
    assert_eq!(
        body["channels"].as_array().map(Vec::len),
        Some(listed.len())
    );
    let bytes = body.to_string().len();
    let read = usize::try_from(ambre_protocol::REQUEST_BODY_MAX.get()).unwrap();
    assert!(bytes < read / 4, "{bytes} bytes");
}

/// A leave the relay refuses for the size of its body reports that refusal, so
/// the user reads it (`SYNC-404`).
#[tokio::test]
async fn a_departure_past_the_body_bound_says_so() {
    let (owner, bob) = (Peer::new(1), Peer::new(2));
    let mut space = Logged::new(&owner);
    space.invite(&owner, &bob, Role::Editor);
    let refused = ApiFailure::refused(ambre_core::RefusalCode::PayloadTooLarge);
    let too_large = http::HttpError::refused(
        http::Method::Delete,
        &crate::http::Target::relay("https://api.test/share"),
        ambre_core::HttpStatus::new(413),
        Some(ambre_core::RefusalCode::PayloadTooLarge),
    );
    let http = FakeHttp::new(vec![Ok(space.answer()), Err(too_large)]);
    let peers = (&owner, &bob);
    let failed = exit_space(
        SpaceExit::Leaves,
        &http,
        &space,
        peers,
        OpenCopies::default(),
    )
    .await;
    assert_eq!(failed, Some(refused));
}

/// Holds `SYNC-132` at a leave: the member signs their own removal.
#[tokio::test]
async fn a_member_who_leaves_signs_their_own_removal() {
    let owner = Peer::new(1);
    let bob = Peer::new(2);
    let mut logged = Logged::new(&owner);
    logged.invite(&owner, &bob, Role::Editor);
    let params = LeaveParams {
        open: OpenCopies::default(),
        id: ambre_bus::next_request(),
        document_id: logged.document_id,
        author: same(&bob.author),
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        own: crate::sharing::OwnKeys::test(&bob.xk),
        cap: Seq::<DeltaAuthor>::new(3),
        footing: None,
        rule: LogRule::document(),
    };
    let http = FakeHttp::new(vec![
        Ok(logged.answer()),
        Ok(serde_json::json!({ "status": "left" })),
    ]);
    let (etx, erx, sink, _lrx) = channels();
    leave_task(&http, params, &etx, &sink).await;
    assert!(matches!(erx.try_recv(), Ok(SyncEvent::DocumentLeft { .. })));
    let calls = http.calls();
    let Call::Delete(_, body) = &calls[1] else {
        panic!("expected the removal: {calls:?}");
    };
    let entry = posted_entry(body);
    assert_eq!(
        (entry.member, entry.author),
        (bob.author.user_id, bob.author.user_id)
    );
    assert_eq!(entry.role, Role::Editor, "the role the leaver held");
    let text = body["entry"].as_str().unwrap();
    let log = logged.walk(&[text]);
    assert_eq!(log.standing(bob.author.user_id).0, MemberStanding::Revoked);
}

/// `SYNC-356`, audit `W613`: a member who walked the log to the invite of
/// Carol leaves. The relay serves the log cut before that invite. The
/// departure signs nothing on the cut log, and the user reads a failure.
#[tokio::test]
async fn a_departure_signs_nothing_on_a_log_cut_before_its_footing() {
    let owner = Peer::new(1);
    let bob = Peer::new(2);
    let carol = Peer::new(3);
    let mut logged = Logged::new(&owner);
    logged.invite(&owner, &bob, Role::Editor);
    let cut = logged.answer();
    logged.invite(&owner, &carol, Role::Editor);
    let params = LeaveParams {
        open: OpenCopies::default(),
        id: ambre_bus::next_request(),
        document_id: logged.document_id,
        author: same(&bob.author),
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        own: crate::sharing::OwnKeys::test(&bob.xk),
        cap: Seq::<DeltaAuthor>::new(3),
        footing: Some(logged.footing()),
        rule: LogRule::document(),
    };
    let http = FakeHttp::new(vec![Ok(cut), Ok(serde_json::json!({ "status": "left" }))]);
    let (etx, erx, sink, lrx) = channels();
    leave_task(&http, params, &etx, &sink).await;
    assert!(erx.try_recv().is_err(), "no departure lands");
    assert!(matches!(
        lrx.try_recv().expect("ApiError"),
        LogicEvent::ApiError { .. }
    ));
    assert_eq!(http.calls().len(), 1, "the members read, and no removal");
}

/// `SYNC-356`, audit `W613`, from the command: the departure takes the footing
/// the open document holds. The relay serves the log cut before it, over the
/// `fetch` of the browser, and no removal leaves.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test::wasm_bindgen_test]
async fn a_departure_walks_from_the_footing_of_its_document() {
    use crate::http::scripted::{answer_fetch, fetched, session};
    use futures_util::future::{Either, select};
    let owner = Peer::new(1);
    let bob = Peer::new(2);
    let mut logged = Logged::new(&owner);
    logged.invite(&owner, &bob, Role::Editor);
    answer_fetch(200, &logged.answer());
    logged.invite(&owner, &Peer::new(3), Role::Editor);

    let (etx, erx, sink, lrx) = channels();
    let relay = crate::http::Url::<crate::http::RelayHost>::new("relay.test".to_owned());
    let mut state = crate::SyncState::new(sink, relay);
    state.tokens = session("access-1", "refresh-1").tokens;
    state.event_tx = Some(etx);
    state.user_id = Some(bob.author.user_id);
    state.signing_key = Some(bob.author.signing_key.clone());
    state.member_keys = Some(bob.author.member_keys);
    state.exchange_key = Some(bob.xk.clone());
    let mut doc = crate::SyncDocumentState::new(
        logged.document_id,
        DocumentKey::generate(),
        ambre_core::DocType::Trame,
        crate::Existence::OnRelay,
    );
    doc.footing = Some(logged.footing());
    state.documents.insert(logged.document_id, doc);

    state.leave_now(ambre_bus::next_request(), logged.document_id);
    let refused = std::pin::pin!(lrx.recv());
    let left = std::pin::pin!(erx.recv());
    let Either::Left((Ok(LogicEvent::ApiError { .. }), _)) = select(refused, left).await else {
        panic!("the departure signed on a cut log");
    };
    let asked = fetched();
    assert_eq!(
        asked.len(),
        1,
        "the members read, and no removal: {asked:?}"
    );
}

/// Holds `SYNC-132` and `SYNC-110` at a role change: the owner signs the
/// entry, and the role the log then gives is the new one.
#[tokio::test]
async fn a_role_change_posts_the_entry_that_gives_the_role() {
    let owner = Peer::new(1);
    let bob = Peer::new(2);
    let mut logged = Logged::new(&owner);
    logged.invite(&owner, &bob, Role::Editor);
    let params = RoleChangeParams {
        id: ambre_bus::next_request(),
        document_id: logged.document_id,
        user_id: bob.author.user_id,
        role: Role::Viewer,
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        author: same(&owner.author),
        footing: logged.footing(),
        rule: LogRule::document(),
    };
    let http = FakeHttp::new(vec![
        Ok(logged.answer()),
        Ok(serde_json::json!({ "status": "updated" })),
    ]);
    let (etx, erx, sink, _lrx) = channels();
    role_change_task(&http, params, &etx, &sink).await;
    assert!(matches!(
        erx.try_recv(),
        Ok(SyncEvent::MemberRoleUpdatedEvent {
            role: Role::Viewer,
            ..
        })
    ));
    let calls = http.calls();
    let Call::Patch(url, body) = &calls[1] else {
        panic!("expected the role PATCH: {calls:?}");
    };
    assert!(url.ends_with(&format!("/members/{}", bob.author.user_id)));
    assert_eq!(body["role"], "viewer");
    assert_eq!(
        posted_entry(body).member_key,
        FixedBytes::from_array(bob.author.signing_key.verifying_key().to_bytes()),
        "the entry names the key of the member it changes"
    );
    let text = body["entry"].as_str().unwrap();
    let log = logged.walk(&[text]);
    assert_eq!(log.standing(bob.author.user_id).1, Some(Role::Viewer));
}

/// The refusal of a log that moved, as the relay answers it.
fn log_moved() -> http::HttpError {
    http::HttpError::refused(
        http::Method::Post,
        &crate::http::Target::relay("https://api.test/share"),
        ambre_core::HttpStatus::new(409),
        Some(RefusalCode::LogMoved),
    )
}

/// `SYNC-132`: a log that keeps moving ends an invite and a leave after
/// their tries, each read again before it is signed again.
#[tokio::test]
async fn a_log_that_keeps_moving_ends_after_the_tries() {
    let owner = Peer::new(1);
    let bob = Peer::new(2);
    let mut logged = Logged::new(&owner);
    logged.invite(&owner, &bob, Role::Editor);

    let (_invitee_xk, invitee_hex) = keypair(3);
    let mut params = invite_params(invitee_hex);
    params.document_id = logged.document_id;
    params.doc_key = logged.doc_key.clone();
    params.author = same(&owner.author);
    let mut script = vec![Ok(user_search_json("invitee@test.local", &invitee_hex))];
    for _ in 0..ROTATION_TRIES {
        script.extend([Ok(logged.answer()), Err(log_moved())]);
    }
    let http = FakeHttp::new(script);
    let (etx, erx, sink, lrx) = channels();
    invite_task(&http, params, &etx, &sink).await;
    assert!(erx.try_recv().is_err(), "nothing was invited");
    assert!(matches!(lrx.try_recv(), Ok(LogicEvent::ApiError { .. })));
    assert_eq!(http.calls().len(), 1 + 2 * ROTATION_TRIES);

    let params = LeaveParams {
        open: OpenCopies::default(),
        id: ambre_bus::next_request(),
        document_id: logged.document_id,
        author: same(&bob.author),
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        own: crate::sharing::OwnKeys::test(&bob.xk),
        cap: Seq::<DeltaAuthor>::new(3),
        footing: None,
        rule: LogRule::document(),
    };
    let mut script = Vec::new();
    for _ in 0..ROTATION_TRIES {
        script.extend([Ok(logged.answer()), Err(log_moved())]);
    }
    let http = FakeHttp::new(script);
    let (etx, erx, sink, lrx) = channels();
    leave_task(&http, params, &etx, &sink).await;
    assert!(erx.try_recv().is_err(), "nothing was left");
    assert!(matches!(lrx.try_recv(), Ok(LogicEvent::ApiError { .. })));
    assert_eq!(http.calls().len(), 2 * ROTATION_TRIES);
}

/// `SYNC-132`: a role change whose log keeps moving ends after its
/// tries, and another refusal ends it at once.
#[tokio::test]
async fn a_role_change_ends_after_its_tries() {
    let owner = Peer::new(1);
    let bob = Peer::new(2);
    let mut logged = Logged::new(&owner);
    logged.invite(&owner, &bob, Role::Editor);
    let params = || RoleChangeParams {
        id: ambre_bus::next_request(),
        document_id: logged.document_id,
        user_id: bob.author.user_id,
        role: Role::Viewer,
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        author: same(&owner.author),
        footing: logged.footing(),
        rule: LogRule::document(),
    };
    let mut script = Vec::new();
    for _ in 0..ROTATION_TRIES {
        script.extend([Ok(logged.answer()), Err(log_moved())]);
    }
    let http = FakeHttp::new(script);
    let (etx, erx, sink, lrx) = channels();
    role_change_task(&http, params(), &etx, &sink).await;
    assert!(erx.try_recv().is_err());
    assert!(matches!(lrx.try_recv(), Ok(LogicEvent::ApiError { .. })));
    assert_eq!(http.calls().len(), 2 * ROTATION_TRIES);

    let forbidden = http::HttpError::refused(
        http::Method::Patch,
        &crate::http::Target::relay("x"),
        ambre_core::HttpStatus::new(403),
        None,
    );
    let http = FakeHttp::new(vec![Ok(logged.answer()), Err(forbidden)]);
    role_change_task(&http, params(), &etx, &sink).await;
    assert!(matches!(lrx.try_recv(), Ok(LogicEvent::ApiError { .. })));
    assert_eq!(http.calls().len(), 2, "another refusal is not tried again");
}

/// Holds `SYNC-108` and `SYNC-110` at the list: a row no valid entry
/// reaches reads unverified, and a logged row takes the log's role.
#[test]
fn the_member_list_shows_what_the_log_verifies() {
    let owner = Peer::new(1);
    let bob = Peer::new(2);
    let mut logged = Logged::new(&owner);
    logged.invite(&owner, &bob, Role::Viewer);
    // The relay claims a role the log never gave, and adds a stranger.
    logged.rows[1]["role"] = "owner".into();
    logged.row(
        &Peer::new(9),
        ambre_core::Encoded::new(vec![0; 73]),
        Role::Editor,
    );
    let resp: http::DocumentMembersResponse = serde_json::from_value(logged.answer()).unwrap();
    let (log, _) = served_log(
        logged.document_id,
        &crate::sharing::OwnKeys::test(&owner.xk),
        &resp,
    );
    let shown = map_members(resp.members, &log);
    let standing: Vec<_> = shown.iter().map(|m| (m.standing, m.role)).collect();
    assert_eq!(
        standing,
        vec![
            (MemberStanding::Verified, Role::Owner),
            (MemberStanding::Verified, Role::Viewer),
            (MemberStanding::Unverified, Role::Editor),
        ]
    );
}

/// Holds `SYNC-106` at the list. A self-join verifies only in a log the
/// caller walks under the public-channel rule: the meta of a channel a
/// catalogue lists. Holds `SYNC-227` there too: with no space word at
/// hand, the self-join verifies nothing.
#[tokio::test]
async fn the_member_list_admits_a_self_join_only_in_a_marked_log() {
    let owner = Peer::new(1);
    let joiner = Peer::new(2);
    let mut logged = Logged::new(&owner);
    let draft = Draft {
        document: logged.document_id,
        member: joiner.author.user_id,
        member_key: FixedBytes::from_array(joiner.author.signing_key.verifying_key().to_bytes()),
        member_keys: crate::sharing::test_member_keys(&(own_exchange_key(&joiner.xk))),
        wrap: None,
        act: MembershipAct::SelfJoin,
        role: Role::Editor,
        key: Some(logged.doc_key.id()),
    };
    let entry = entry_at(logged.walk(&[]).next(), draft, &joiner.author)
        .unwrap()
        .unwrap();
    logged.log.push(entry);
    logged.row(&joiner, ambre_core::Encoded::new(vec![0; 73]), Role::Editor);
    // The space holds the joiner present under the keys the self-join
    // names (`SYNC-227`).
    let joiner_keys = membership_log::MemberKeys {
        key: FixedBytes::from_array(joiner.author.signing_key.verifying_key().to_bytes()),
        keys: crate::sharing::test_member_keys(&(own_exchange_key(&joiner.xk))),
    };
    let space = membership_log::SpaceWord {
        present: HashMap::from([(joiner.author.user_id, joiner_keys)]),
        ..Default::default()
    };
    let rules: [(membership_log::SelfJoinRule, Option<_>, MemberStanding); 3] = [
        (
            membership_log::public_channel_self_join,
            Some(space.clone()),
            MemberStanding::Verified,
        ),
        (
            membership_log::public_channel_self_join,
            None,
            MemberStanding::Unverified,
        ),
        (
            membership_log::no_self_join,
            Some(space),
            MemberStanding::Unverified,
        ),
    ];
    for (rule, space, standing) in rules {
        let http = FakeHttp::new(vec![Ok(logged.answer())]);
        let (etx, erx, _sink, _lrx) = channels();
        let mut params = list_params();
        params.document_id = logged.document_id;
        params.log_document = logged.document_id;
        params.own = crate::sharing::OwnKeys::test(&owner.xk);
        params.rule = LogRule {
            self_join: rule,
            space,
        };
        list_members_task(&http, params, &etx).await;
        match erx.try_recv().expect("DocumentMembersReady") {
            SyncEvent::DocumentMembersReady { members, .. } => {
                assert_eq!(members[1].standing, standing);
            }
            _ => panic!("unexpected event (want DocumentMembersReady)"),
        }
    }
}

/// The log of the channel of a call is read from the members of its `meta` and answered
/// as `CallLog`. A failed read answers nothing.
#[tokio::test]
async fn the_log_of_a_call_is_read_from_its_meta() {
    let owner = Peer::new(1);
    let logged = Logged::new(&owner);
    let params = || CallLogParams {
        document_id: logged.document_id,
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        own: crate::sharing::OwnKeys::test(&owner.xk),
        rule: LogRule::document(),
        // The session knows its own signing key, which signed the creation
        // (`SYNC-210`).
        roots: crate::key_vouch::Roots {
            signer: Some(owner.author.public()),
            ..crate::key_vouch::Roots::default()
        },
    };
    let http = FakeHttp::new(vec![Ok(logged.answer())]);
    let (etx, erx, _sink, _lrx) = channels();
    call_log_task(&http, params(), &etx).await;
    match erx.try_recv() {
        Ok(SyncEvent::CallLog { meta, log }) => {
            assert_eq!(meta, logged.document_id);
            assert!(log.is_some_and(|log| log.present_key(owner.author.user_id).is_some()));
        }
        _ => panic!("no CallLog"),
    }
    let http = FakeHttp::new(vec![Err(http::HttpError::Local(
        ambre_core::LocalFailure::NoRelay,
    ))]);
    let (etx, erx, _sink, _lrx) = channels();
    call_log_task(&http, params(), &etx).await;
    assert!(erx.try_recv().is_err());
}

/// A log the relay roots on a copy it wrapped itself admits no one to a call (`CALL-134`,
/// audit `N27`). The relay creates the log and invites this client under a key of its
/// own. With no root of this client, the read answers no log. Once a root of the session
/// signed the log, the same answer is the log of the call.
#[tokio::test]
async fn a_call_log_the_relay_alone_roots_admits_no_one() {
    let (relay, victim) = (Peer::new(66), Peer::new(2));
    let mut logged = Logged::new(&relay);
    logged.invite(&relay, &victim, Role::Editor);
    let params = |roots| CallLogParams {
        document_id: logged.document_id,
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        own: crate::sharing::OwnKeys::test(&victim.xk),
        rule: LogRule::document(),
        roots,
    };
    let read = async |roots| {
        let http = FakeHttp::new(vec![Ok(logged.answer())]);
        let (etx, erx, _sink, _lrx) = channels();
        call_log_task(&http, params(roots), &etx).await;
        match erx.try_recv() {
            Ok(SyncEvent::CallLog { log, .. }) => log,
            _ => panic!("no CallLog"),
        }
    };
    assert!(read(crate::key_vouch::Roots::default()).await.is_none());
    let relay_key = FixedBytes::from_array(relay.author.signing_key.verifying_key().to_bytes());
    let rooted = crate::key_vouch::Roots {
        session: vec![ambre_crypto::inviter_pin(
            &relay_key,
            &relay.author.member_keys,
        )],
        ..crate::key_vouch::Roots::default()
    };
    let log = read(rooted).await;
    assert!(log.is_some_and(|log| log.present_key(victim.author.user_id).is_some()));
}

// -- The write paths trust no fresh members answer (audits `P26`, `P27`).

/// The answer a relay forges for `genuine`: a log of its own for the same
/// document. It invites `me` under a copy the relay wrapped, and each of
/// `others` beside. The log signs the exchange key of the relay.
fn forged(genuine: &Logged, me: &Peer, others: &[&Peer]) -> serde_json::Value {
    let relay = Peer::new(66);
    let mut forged = Logged::of(genuine.document_id, &relay);
    forged.invite(&relay, me, Role::Owner);
    for other in others {
        forged.invite(&relay, other, Role::Editor);
    }
    forged.answer()
}

/// Whether any call posted or patched a body.
fn wrote(http: &FakeHttp) -> bool {
    http.calls()
        .iter()
        .any(|call| matches!(call, Call::Post(..) | Call::Patch(..) | Call::Delete(..)))
}

fn settle_as(me: &Peer, logged: &Logged) -> SettleParams {
    SettleParams {
        document_id: logged.document_id,
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        previous: logged.doc_key.clone(),
        signing_key: me.author.signing_key.clone(),
        footing: logged.footing(),
        rule: LogRule::document(),
        catalogue: None,
    }
}

/// Audit `P26` at the settle. The relay names a debt, and serves a log it
/// rooted on a copy it wrapped. The settle posts nothing, so no copy of
/// the next key reaches an exchange key of the relay.
#[tokio::test]
async fn a_settle_posts_nothing_on_a_log_the_relay_rooted() {
    let (me, alice) = (Peer::new(1), Peer::new(2));
    let mut genuine = Logged::new(&me);
    genuine.invite(&me, &alice, Role::Editor);
    let mut answer = forged(&genuine, &me, &[&alice]);
    answer["rotation_owed"] = serde_json::json!(true);
    let http = FakeHttp::new(vec![
        Ok(answer),
        Ok(serde_json::json!({ "status": "rotated" })),
    ]);
    let (etx, erx, _sink, _lrx) = channels();
    settle_task(&http, settle_as(&me, &genuine), &etx).await;
    assert!(matches!(
        erx.try_recv(),
        Ok(SyncEvent::DebtUnsettled { .. })
    ));
    assert!(!wrote(&http), "nothing is posted: {:?}", http.calls());
}

/// Audit `P27` at the settle. Eve was revoked, and this client walked the
/// revoke. The relay serves the genuine log cut before it, with her row.
/// The settle posts nothing, so Eve receives no copy of the next key.
#[tokio::test]
async fn a_settle_posts_nothing_on_a_log_cut_before_a_head_it_walked() {
    let (me, alice, eve) = (Peer::new(1), Peer::new(2), Peer::new(3));
    let mut genuine = Logged::new(&me);
    genuine.invite(&me, &alice, Role::Editor);
    genuine.invite(&me, &eve, Role::Editor);
    let cut = genuine.log.clone();
    genuine.revoke(&me, &eve);
    let answer = serde_json::json!({
        "rotation_owed": true, "members": genuine.rows, "log": cut,
    });
    let http = FakeHttp::new(vec![
        Ok(answer),
        Ok(serde_json::json!({ "status": "rotated" })),
    ]);
    let (etx, erx, _sink, _lrx) = channels();
    settle_task(&http, settle_as(&me, &genuine), &etx).await;
    assert!(matches!(
        erx.try_recv(),
        Ok(SyncEvent::DebtUnsettled { .. })
    ));
    assert!(!wrote(&http), "nothing is posted: {:?}", http.calls());
}

/// Audit `P27` at the re-key of a channel. Eve was removed from the
/// channel and stays in the space, so its word holds her. This client
/// walked her removal. The relay serves the log of meta cut before it,
/// with her row, and the re-key posts nothing. On the genuine log, the
/// re-key wraps for the members it holds, and Eve is not one of them.
#[tokio::test]
async fn a_channel_rekey_posts_nothing_on_a_log_cut_before_a_head_it_walked() {
    let (me, alice, eve) = (Peer::new(1), Peer::new(2), Peer::new(3));
    let meta = Id::<Meta>::mint();
    let mut genuine = Logged::of(meta.document_id(), &me);
    genuine.invite(&me, &alice, Role::Editor);
    genuine.invite(&me, &eve, Role::Editor);
    let cut = genuine.log.clone();
    genuine.revoke(&me, &eve);
    let rekey = |named: Id<Meta>,
                 log: &[ambre_core::Encoded<ambre_core::EncodedLogEntry>],
                 footing: Option<Footing>| {
        let http = FakeHttp::new(vec![
            Ok(serde_json::json!({
                "meta_id": named.to_string(), "role": "editor", "length": 1,
            })),
            Ok(serde_json::json!({ "members": genuine.rows, "log": log })),
            Ok(serde_json::json!({ "status": "rotated" })),
        ]);
        let params = RotateChannelParams {
            space_id: Id::<Space>::mint(),
            channel_id: Id::<Channel>::mint(),
            url_scheme: crate::http::UrlScheme::Https,
            api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
            signing_key: me.author.signing_key.clone(),
            previous: genuine.doc_key.clone(),
            anchor: genuine.anchor,
            space_key: DocumentKey::generate(),
            wrapper: Rc::new(RefCell::new(kem_wrapper(&own_exchange_key(&me.xk)))),
            word: membership_log::SpaceWord::default(),
            footing,
        };
        async move {
            let (etx, erx, _sink, _lrx) = channels();
            rotate_channel_task(&http, params, &etx).await;
            let Ok(SyncEvent::ChannelRotated { result, .. }) = erx.try_recv() else {
                panic!("expected ChannelRotated");
            };
            (result.map(|(_, footing)| footing), http)
        }
    };
    let (result, http) = rekey(meta, &cut, Some(genuine.footing())).await;
    assert!(result.is_err(), "the cut log is refused");
    assert!(!wrote(&http), "nothing is posted: {:?}", http.calls());

    // The relay names another meta: the held footing is not its own.
    let (result, http) = rekey(Id::<Meta>::mint(), &cut, Some(genuine.footing())).await;
    assert!(result.is_err(), "another meta is refused");
    assert!(!wrote(&http), "nothing is posted: {:?}", http.calls());

    let (result, http) = rekey(meta, &genuine.log, Some(genuine.footing())).await;
    assert_eq!(result.ok(), Some(genuine.footing()), "the head stays");
    match &http.calls()[2] {
        Call::Post(_, body) => {
            assert_eq!(body["keys"].as_array().unwrap().len(), 2, "me and Alice");
        }
        other => panic!("expected the rotate POST, got {other:?}"),
    }

    // A first re-key holds no head: it stands on the sealed anchor, and
    // the head it walked becomes the footing of the next one.
    let (result, _) = rekey(meta, &genuine.log, None).await;
    assert_eq!(result.ok(), Some(genuine.footing()), "the head it walked");
    let other = Logged::new(&me).footing().sealed_at(genuine.anchor);
    assert!(other.is_none(), "another log walks from another anchor");
}

/// Audit `P26` at the revoke. The removal posts nothing on a log the
/// relay rooted, and the user reads why.
#[tokio::test]
async fn a_revoke_posts_nothing_on_a_log_the_relay_rooted() {
    let (me, alice, carol) = (Peer::new(1), Peer::new(2), Peer::new(3));
    let mut genuine = Logged::new(&me);
    genuine.invite(&me, &alice, Role::Editor);
    genuine.invite(&me, &carol, Role::Editor);
    let params = RevokeParams {
        open: OpenCopies::default(),
        id: ambre_bus::next_request(),
        document_id: genuine.document_id,
        user_id: carol.author.user_id,
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        previous: genuine.doc_key.clone(),
        author: same(&me.author),
        footing: genuine.footing(),
        rule: LogRule::document(),
        applied: HashMap::new(),
        channel_applied: Vec::new(),
    };
    let http = FakeHttp::new(vec![
        Ok(forged(&genuine, &me, &[&alice, &carol])),
        Ok(serde_json::json!({ "status": "revoked" })),
    ]);
    let (etx, erx, sink, lrx) = channels();
    revoke_task(&http, params, &etx, &sink).await;
    assert!(erx.try_recv().is_err(), "no revoke completes");
    assert!(matches!(lrx.try_recv(), Ok(LogicEvent::ApiError { .. })));
    assert!(!wrote(&http), "nothing is posted: {:?}", http.calls());
}

/// Audit `P26` at the invite. The share posts nothing on a log the relay
/// rooted: no entry after the relay's log, and no copy sealing its anchor.
#[tokio::test]
async fn an_invite_posts_nothing_on_a_log_the_relay_rooted() {
    let (me, alice) = (Peer::new(1), Peer::new(2));
    let mut genuine = Logged::new(&me);
    genuine.invite(&me, &alice, Role::Editor);
    let (_, invitee_pub) = keypair(7);
    let mut params = invite_params(invitee_pub);
    params.document_id = genuine.document_id;
    params.author = same(&me.author);
    params.doc_key = genuine.doc_key.clone();
    params.footing = genuine.footing();
    let http = FakeHttp::new(vec![
        Ok(user_search_json("invitee@test.local", &invitee_pub)),
        Ok(forged(&genuine, &me, &[&alice])),
        Ok(serde_json::json!({ "user_id": INVITEE, "display_name": "Invitee" })),
    ]);
    let (etx, erx, sink, lrx) = channels();
    invite_task(&http, params, &etx, &sink).await;
    assert!(erx.try_recv().is_err(), "no invite is sent");
    assert!(matches!(lrx.try_recv(), Ok(LogicEvent::ApiError { .. })));
    assert!(!wrote(&http), "nothing is posted: {:?}", http.calls());
}

/// Audit `P26` at a role change. The change patches nothing on a log the
/// relay rooted.
#[tokio::test]
async fn a_role_change_patches_nothing_on_a_log_the_relay_rooted() {
    let (me, bob) = (Peer::new(1), Peer::new(2));
    let mut genuine = Logged::new(&me);
    genuine.invite(&me, &bob, Role::Editor);
    let params = RoleChangeParams {
        id: ambre_bus::next_request(),
        document_id: genuine.document_id,
        user_id: bob.author.user_id,
        role: Role::Viewer,
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        author: same(&me.author),
        footing: genuine.footing(),
        rule: LogRule::document(),
    };
    let http = FakeHttp::new(vec![
        Ok(forged(&genuine, &me, &[&bob])),
        Ok(serde_json::json!({ "status": "updated" })),
    ]);
    let (etx, erx, sink, lrx) = channels();
    role_change_task(&http, params, &etx, &sink).await;
    assert!(erx.try_recv().is_err(), "no role changes");
    assert!(matches!(lrx.try_recv(), Ok(LogicEvent::ApiError { .. })));
    assert!(!wrote(&http), "nothing is patched: {:?}", http.calls());
}

/// Audit `P27` for a head this client signed. A revoke leaves the footing
/// at the head after its own entry. A settle then refuses the log cut
/// before that entry, and accepts the log that holds it.
#[tokio::test]
async fn a_write_stands_on_the_head_this_client_signed() {
    let (me, alice, eve) = (Peer::new(1), Peer::new(2), Peer::new(3));
    let mut genuine = Logged::new(&me);
    genuine.invite(&me, &alice, Role::Editor);
    genuine.invite(&me, &eve, Role::Editor);
    let params = RevokeParams {
        open: OpenCopies::default(),
        id: ambre_bus::next_request(),
        document_id: genuine.document_id,
        user_id: eve.author.user_id,
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        previous: genuine.doc_key.clone(),
        author: same(&me.author),
        footing: genuine.footing(),
        rule: LogRule::document(),
        applied: HashMap::new(),
        channel_applied: Vec::new(),
    };
    let http = FakeHttp::new(vec![
        Ok(genuine.answer()),
        Ok(serde_json::json!({ "status": "revoked" })),
    ]);
    let (etx, erx, sink, _lrx) = channels();
    revoke_task(&http, params, &etx, &sink).await;
    assert!(matches!(
        erx.try_recv(),
        Ok(SyncEvent::RevocationComplete { .. })
    ));
    let Ok(SyncEvent::FootingAdvanced { footing, .. }) = erx.try_recv() else {
        panic!("the revoke leaves its footing");
    };
    let revoke = match &http.calls()[1] {
        Call::Post(_, body) => serde_json::from_value(body["entry"].clone()).unwrap(),
        other => panic!("expected the revoke POST: {other:?}"),
    };
    let mut held = genuine.log.clone();
    held.push(revoke);
    assert!(footing.walk(&held, &LogRule::document()).is_ok());
    // The relay serves the log cut before the revoke, with Eve's row.
    let mut cut = genuine.answer();
    cut["rotation_owed"] = serde_json::json!(true);
    let mut settle = settle_as(&me, &genuine);
    settle.footing = footing;
    let http = FakeHttp::new(vec![
        Ok(cut),
        Ok(serde_json::json!({ "status": "rotated" })),
    ]);
    let (etx, erx, _sink, _lrx) = channels();
    settle_task(&http, settle, &etx).await;
    assert!(matches!(
        erx.try_recv(),
        Ok(SyncEvent::DebtUnsettled { .. })
    ));
    assert!(!wrote(&http), "nothing is posted: {:?}", http.calls());
}

/// A footing moves to a later head of its own log alone. An earlier head,
/// or a head of a log on another anchor, leaves it as it is.
#[test]
fn a_footing_moves_forward_on_its_own_log_alone() {
    let (me, alice) = (Peer::new(1), Peer::new(2));
    let mut genuine = Logged::new(&me);
    let early = genuine.footing();
    genuine.invite(&me, &alice, Role::Editor);
    let late = genuine.footing();
    let mut held = early;
    held.advance(late);
    assert_eq!(held, late);
    held.advance(early);
    assert_eq!(held, late, "an earlier head never rolls it back");
    let mut other = Logged::of(genuine.document_id, &Peer::new(66));
    other.invite(&Peer::new(66), &alice, Role::Editor);
    other.invite(&Peer::new(66), &me, Role::Editor);
    held.advance(other.footing());
    assert_eq!(held, late, "a log on another anchor moves nothing");
}

// -- Every read of the members walks from the footing (audits `W200`, `W201`).

/// Alice owns a document, Bob and Eve edit it, and Alice revokes Eve.
/// Returns the log, the log cut before the revoke, and Bob's footing,
/// which stands past the revoke.
fn revoked_eve() -> (
    Peer,
    Logged,
    Vec<ambre_core::Encoded<ambre_core::EncodedLogEntry>>,
    Footing,
) {
    let (alice, bob, eve) = (Peer::new(1), Peer::new(2), Peer::new(3));
    let mut logged = Logged::new(&alice);
    logged.invite(&alice, &bob, Role::Editor);
    logged.invite(&alice, &eve, Role::Editor);
    let cut = logged.log.clone();
    logged.revoke(&alice, &eve);
    let held = logged.footing();
    (bob, logged, cut, held)
}

/// Audit `W200`: a fetched rotation and a reopen walk from the footing
/// the session holds. A log cut before a revoke this client walked is
/// refused, and so is a wrap that seals another anchor. A log that
/// extends the footing walks, and a first open walks from the wrap.
#[test]
fn a_key_read_refuses_a_log_cut_before_a_revoke_the_session_walked() {
    let (_bob, logged, cut, held) = revoked_eve();
    let rule = LogRule::document();
    let doc = logged.document_id;
    let anchor = Some(logged.anchor);

    let refused = walk_from_footing(Some(held), doc, anchor, &cut, &rule);
    assert!(matches!(refused, Err(SyncError::LogDiverged)), "a cut log");

    let elsewhere = Some(FixedBytes::from_array([9; 32]));
    let refused = walk_from_footing(Some(held), doc, elsewhere, &logged.log, &rule);
    assert!(
        matches!(refused, Err(SyncError::LogDiverged)),
        "another anchor"
    );

    let other = Footing::sealed_in_catalogue(Id::<Document>::mint(), logged.anchor);
    let refused = walk_from_footing(Some(other), doc, anchor, &logged.log, &rule);
    assert!(
        matches!(refused, Err(SyncError::LogDiverged)),
        "another log"
    );

    let (log, footing) =
        walk_from_footing(Some(held), doc, anchor, &logged.log, &rule).expect("extends");
    assert_eq!(footing, Some(held));
    assert!(log.revoked_at().is_some(), "the revoke stands");

    let (first, footing) = walk_from_footing(None, doc, anchor, &cut, &rule).expect("a first open");
    assert_eq!(footing, None);
    assert!(first.revoked_at().is_none());
}

/// Holds `SYNC-230` on the Sync side, fail closed. An invitee joined a
/// public channel alone, and its session kept a footing past that join.
/// A reopen before its space is read walks under the rule of a document,
/// which admits no self-join. The log does not reach the kept head, and
/// no key is trusted. Only the rule of the space walks it, through a
/// later revoke. A space whose word refuses the join refuses the reopen.
#[test]
fn a_reopen_before_its_space_refuses_the_self_join_it_kept() {
    use crate::membership_log::tests::{DOC, Person, append};
    use crate::membership_log::{MemberKeys, SpaceWord, digest, encode};
    use ambre_protocol::{MembershipAct, MembershipEntry};
    let (carol, bob, eve) = (Person::new(1), Person::new(2), Person::new(3));
    let texts = |log: &[MembershipEntry]| {
        log.iter()
            .map(|entry| encode(entry).unwrap())
            .collect::<Vec<_>>()
    };
    let mut log = Vec::new();
    append(&mut log, &carol, &carol, MembershipAct::Create, Role::Owner);
    append(&mut log, &bob, &bob, MembershipAct::SelfJoin, Role::Editor);
    let anchor = digest(&log[0]).expect("an anchor");
    let space = |present: Vec<&Person>| {
        Some(SpaceWord {
            present: present
                .into_iter()
                .map(|p| {
                    let keys = MemberKeys {
                        key: p.public(),
                        keys: crate::sharing::test_member_keys(&p.exchange()),
                    };
                    (p.id, keys)
                })
                .collect(),
            writers: [carol.public()].into_iter().collect(),
            ..SpaceWord::default()
        })
    };
    let public = LogRule {
        self_join: membership_log::public_channel_self_join,
        space: space(vec![&bob]),
    };
    let held = Footing::sealed_in_catalogue(DOC, anchor)
        .walk(&texts(&log), &public)
        .expect("the first session walks the join")
        .footing();
    append(&mut log, &carol, &eve, MembershipAct::Invite, Role::Editor);
    append(&mut log, &carol, &eve, MembershipAct::Revoke, Role::Editor);
    let at = Some(anchor);

    let unlisted = walk_from_footing(Some(held), DOC, at, &texts(&log), &LogRule::document());
    assert!(
        matches!(unlisted, Err(SyncError::LogDiverged)),
        "no space read: the join counts for nothing"
    );
    let refusing = LogRule {
        space: space(Vec::new()),
        ..public.clone()
    };
    let refused = walk_from_footing(Some(held), DOC, at, &texts(&log), &refusing);
    assert!(
        matches!(refused, Err(SyncError::LogDiverged)),
        "a space that refuses the join"
    );
    let (walked, footing) = walk_from_footing(Some(held), DOC, at, &texts(&log), &public)
        .expect("the rule of the space reaches the kept head");
    assert!(footing.is_some_and(|f| f != held), "past the kept head");
    assert!(walked.revoked_at().is_some(), "the revoke stands");
}

/// Audit `W201`: a members refresh walks from the footing the session
/// holds. A log cut before a revoke lands no directory, no writers and no
/// heads. A head under check hears of a failed read.
#[tokio::test]
async fn a_members_refresh_on_a_cut_log_changes_nothing() {
    let (bob, logged, cut, held) = revoked_eve();
    let served = serde_json::json!({ "members": logged.rows, "log": cut });
    let http = FakeHttp::new(vec![Ok(served)]);
    let (etx, erx, _sink, _lrx) = channels();
    let params = ListMembersParams {
        id: None,
        document_id: logged.document_id,
        log_document: logged.document_id,
        own: crate::sharing::OwnKeys::test(&bob.xk),
        footing: Some(held),
        ..list_params()
    };
    list_members_task(&http, params, &etx).await;

    let events: Vec<SyncEvent> = erx.try_iter().collect();
    assert_eq!(events.len(), 1, "one event, and no footing moves");
    assert!(matches!(
        events.first(),
        Some(SyncEvent::DocumentMembersFailed { document_id, .. })
            if *document_id == logged.document_id
    ));
}

/// Holds `SYNC-223` for a public channel. Bob leaves it. The space
/// holds him and the catalogue pins the key, so a refresh names no departure.
/// An open client then owes no rotation, and its edits leave. A leaver the
/// space does not hold, or no pinned key, names the departure.
#[tokio::test]
async fn a_members_refresh_names_only_a_departure_that_owes_a_rotation() {
    let (alice, bob) = (Peer::new(1), Peer::new(2));
    let mut logged = Logged::new(&alice);
    logged.invite(&alice, &bob, Role::Editor);
    logged.revoke(&bob, &bob);
    let present = membership_log::SpaceWord {
        present: HashMap::from([(
            bob.author.user_id,
            membership_log::MemberKeys {
                key: bob.author.public(),
                keys: crate::sharing::test_member_keys(&own_exchange_key(&bob.xk)),
            },
        )]),
        ..Default::default()
    };
    let pin = Some(crate::key_vouch::CataloguePin::Key(logged.doc_key.id()));
    let stranger = membership_log::SpaceWord::default();
    for (word, catalogue, owes) in [
        (present.clone(), pin, false),
        (stranger, pin, true),
        (present, None, true),
    ] {
        let http = FakeHttp::new(vec![Ok(logged.answer())]);
        let (etx, erx, _sink, _lrx) = channels();
        let params = ListMembersParams {
            document_id: logged.document_id,
            log_document: logged.document_id,
            own: crate::sharing::OwnKeys::test(&alice.xk),
            rule: LogRule {
                self_join: membership_log::public_channel_self_join,
                space: Some(word),
            },
            catalogue,
            ..list_params()
        };
        list_members_task(&http, params, &etx).await;
        match erx.try_recv() {
            Ok(SyncEvent::DocumentMembersReady { departed, .. }) => {
                assert_eq!(departed.is_some(), owes, "{catalogue:?}");
            }
            _ => panic!("no DocumentMembersReady"),
        }
    }
}

/// Audit `W201`: a refresh that extends the footing lands as before, and
/// moves the footing on.
#[tokio::test]
async fn a_members_refresh_that_extends_the_footing_lands() {
    let (bob, logged, _cut, held) = revoked_eve();
    let http = FakeHttp::new(vec![Ok(logged.answer())]);
    let (etx, erx, _sink, _lrx) = channels();
    let params = ListMembersParams {
        id: None,
        document_id: logged.document_id,
        log_document: logged.document_id,
        own: crate::sharing::OwnKeys::test(&bob.xk),
        footing: Some(held),
        ..list_params()
    };
    list_members_task(&http, params, &etx).await;

    let events: Vec<SyncEvent> = erx.try_iter().collect();
    assert!(matches!(
        events.first(),
        Some(SyncEvent::DocumentMembersReady {
            revoked: Some(_),
            ..
        })
    ));
    assert!(matches!(
        events.get(1),
        Some(SyncEvent::FootingAdvanced { footing, .. }) if *footing == held
    ));
}

/// `SYNC-323`: an owner of the log signs an erasure of a hidden thread
/// that none covers, and posts it. The census passes once it is recorded.
/// A held erasure of an owner posts nothing. A user the log holds as no
/// owner posts nothing and fails, and so does an erasure the relay refuses.
#[tokio::test]
async fn an_owner_erases_a_hidden_thread_and_no_one_else_does() {
    use crate::erasure::{ErasureEntry, ErasureParams, erase_hidden, sign_erasure, unerased};
    let (owner_xk, _) = keypair(1);
    let meta = Id::<Document>::mint();
    let channel_id = Id::<Channel>::mint();
    let phantom = Id::<Document>::mint();
    let (log, own) = log_inviting(meta, &author(), &owner_xk, &[]);
    let members = serde_json::json!({ "members": [own], "log": log });
    let params = |author| ErasureParams {
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        channel_id,
        meta,
        hidden: vec![phantom],
        receipts: Vec::new(),
        confirmed: vec![phantom],
        footing: footing_of(meta, &log),
        rule: LogRule::document(),
        author,
    };
    let none = serde_json::json!({ "erasures": [] });
    let erased = serde_json::json!({ "threads": [phantom.to_string()] });

    let held = serde_json::json!({ "erasures": [ErasureEntry {
        thread: phantom,
        signer: author().public(),
        signature: sign_erasure(&author(), channel_id, phantom),
    }] });
    let http = FakeHttp::new(vec![
        Ok(members.clone()),
        Ok(none.clone()),
        Ok(erased.clone()),
        Ok(held.clone()),
    ]);
    assert!(erase_hidden(&http, params(author())).await.is_ok());
    let posted = match http.calls().get(2) {
        Some(Call::Post(url, body))
            if url.ends_with(&format!("/channels/{channel_id}/erasures")) =>
        {
            body.clone()
        }
        other => panic!("the owner posts the erasure: {other:?}"),
    };
    let entry = ErasureEntry {
        thread: phantom,
        signer: author().public(),
        signature: serde_json::from_value(posted["erasures"][0]["signature"].clone())
            .expect("a signature"),
    };
    let owners = std::collections::HashSet::from([author().public()]);
    assert!(
        unerased(channel_id, &[phantom], &[entry], &owners).is_empty(),
        "the posted erasure clears the thread for every census"
    );

    let http = FakeHttp::new(vec![Ok(members.clone()), Ok(held)]);
    assert!(erase_hidden(&http, params(author())).await.is_ok());
    assert_eq!(http.calls().len(), 2, "a held erasure posts nothing");

    let stranger = Author {
        user_id: Id::<User>::mint(),
        signing_key: MasterSeed::from_array([7; 32]).derive_signing_key(),
        member_keys: crate::sharing::test_member_keys(&ambre_core::FixedBytes::from_array([0; 32])),
    };
    let http = FakeHttp::new(vec![Ok(members.clone()), Ok(none.clone())]);
    assert!(matches!(
        erase_hidden(&http, params(stranger)).await,
        Err(http::HttpError::Local(LocalFailure::ChannelDocumentHidden))
    ));
    assert_eq!(http.calls().len(), 2, "no owner, no erasure");

    let refused = http::HttpError::Local(LocalFailure::UnexpectedAnswer);
    let http = FakeHttp::new(vec![Ok(members.clone()), Ok(none.clone()), Err(refused)]);
    assert!(erase_hidden(&http, params(author())).await.is_err());
}

/// `SYNC-366`: the relay answers a post as erased but keeps no erasure. The
/// run reads the listing again, finds the thread still hidden, and fails.
#[tokio::test]
async fn an_erasure_the_relay_does_not_keep_fails_the_run() {
    use crate::erasure::{ErasureParams, erase_hidden};
    let (owner_xk, _) = keypair(1);
    let meta = Id::<Document>::mint();
    let channel_id = Id::<Channel>::mint();
    let phantom = Id::<Document>::mint();
    let (log, own) = log_inviting(meta, &author(), &owner_xk, &[]);
    let members = serde_json::json!({ "members": [own], "log": log });
    let params = ErasureParams {
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        channel_id,
        meta,
        hidden: vec![phantom],
        receipts: Vec::new(),
        confirmed: vec![phantom],
        footing: footing_of(meta, &log),
        rule: LogRule::document(),
        author: author(),
    };
    let none = serde_json::json!({ "erasures": [] });
    let erased = serde_json::json!({ "threads": [phantom.to_string()] });
    let http = FakeHttp::new(vec![Ok(members), Ok(none.clone()), Ok(erased), Ok(none)]);
    assert!(matches!(
        erase_hidden(&http, params).await,
        Err(http::HttpError::Local(LocalFailure::ChannelDocumentHidden))
    ));
    assert!(
        matches!(http.calls().last(), Some(Call::Get(url)) if url.ends_with("/erasures")),
        "the run reads the listing again after its post"
    );
}

/// `SYNC-367`: a removal that erases more threads than one request
/// carries posts them in batches at the bound, each thread once.
#[tokio::test]
async fn a_removal_past_the_bound_posts_its_erasures_in_batches() {
    use crate::erasure::{ErasureEntry, ErasureParams, erase_hidden, sign_erasure};
    use ambre_protocol::thread_erasure::ERASURES_MAX_PER_REQUEST;
    let (owner_xk, _) = keypair(1);
    let meta = Id::<Document>::mint();
    let channel_id = Id::<Channel>::mint();
    let hidden: Vec<_> = (0..=ERASURES_MAX_PER_REQUEST)
        .map(|_| Id::<Document>::mint())
        .collect();
    let (log, own) = log_inviting(meta, &author(), &owner_xk, &[]);
    let members = serde_json::json!({ "members": [own], "log": log });
    let params = ErasureParams {
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        channel_id,
        meta,
        hidden: hidden.clone(),
        receipts: Vec::new(),
        confirmed: hidden.clone(),
        footing: footing_of(meta, &log),
        rule: LogRule::document(),
        author: author(),
    };
    let (first, rest) = hidden.split_at(ERASURES_MAX_PER_REQUEST);
    let answer = |threads: &[Id<Document>]| {
        let threads: Vec<_> = threads.iter().map(ToString::to_string).collect();
        Ok(serde_json::json!({ "threads": threads }))
    };
    let kept: Vec<_> = hidden
        .iter()
        .map(|&thread| ErasureEntry {
            thread,
            signer: author().public(),
            signature: sign_erasure(&author(), channel_id, thread),
        })
        .collect();
    let http = FakeHttp::new(vec![
        Ok(members),
        Ok(serde_json::json!({ "erasures": [] })),
        answer(first),
        answer(rest),
        Ok(serde_json::json!({ "erasures": kept })),
    ]);
    assert!(erase_hidden(&http, params).await.is_ok());
    let batches: Vec<usize> = http
        .calls()
        .iter()
        .filter_map(|call| match call {
            Call::Post(_, body) => body["erasures"].as_array().map(Vec::len),
            Call::Get(_) | Call::Delete(..) | Call::Patch(..) => None,
        })
        .collect();
    assert_eq!(batches, [ERASURES_MAX_PER_REQUEST, 1]);
}

/// `SYNC-333`: a hidden thread under no proof and no erasure is set
/// apart until the owner confirms its erasure, and nothing posts. The
/// set apart is the hidden threads alone, less those a held erasure
/// covers. Once the owner confirmed, the run erases every such thread it
/// finds, one the writer named since included. A thread named past them
/// takes no erasure.
#[tokio::test]
async fn an_owner_erases_no_thread_with_no_proof_before_confirming() {
    use crate::erasure::{Cleared, ErasureEntry, ErasureParams, erase_hidden, sign_erasure};
    let (owner_xk, _) = keypair(1);
    let meta = Id::<Document>::mint();
    let channel_id = Id::<Channel>::mint();
    let (phantom, other, held, stray) = (
        Id::<Document>::mint(),
        Id::<Document>::mint(),
        Id::<Document>::mint(),
        Id::<Document>::mint(),
    );
    let (log, own) = log_inviting(meta, &author(), &owner_xk, &[]);
    let members = serde_json::json!({ "members": [own], "log": log });
    let params = |confirmed| ErasureParams {
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        channel_id,
        meta,
        hidden: vec![phantom, other, held],
        receipts: Vec::new(),
        confirmed,
        footing: footing_of(meta, &log),
        rule: LogRule::document(),
        author: author(),
    };
    let listed = serde_json::json!({ "erasures": [ErasureEntry {
        thread: held,
        signer: author().public(),
        signature: sign_erasure(&author(), channel_id, held),
    }] });

    for (confirmed, apart) in [(Vec::new(), vec![phantom, other])] {
        let http = FakeHttp::new(vec![Ok(members.clone()), Ok(listed.clone())]);
        assert_eq!(
            erase_hidden(&http, params(confirmed)).await.ok(),
            Some(Cleared::Unproven(apart))
        );
        assert_eq!(http.calls().len(), 2, "nothing posts before the word");
    }

    let erased = serde_json::json!({ "threads": [phantom.to_string(), other.to_string()] });
    let entry = |t| ErasureEntry {
        thread: t,
        signer: author().public(),
        signature: sign_erasure(&author(), channel_id, t),
    };
    let kept = serde_json::json!({ "erasures": [entry(held), entry(phantom), entry(other)] });
    let http = FakeHttp::new(vec![Ok(members), Ok(listed), Ok(erased), Ok(kept)]);
    assert_eq!(
        erase_hidden(&http, params(vec![phantom, stray])).await.ok(),
        Some(Cleared::All)
    );
    let posted: Vec<String> = http
        .calls()
        .iter()
        .flat_map(|call| match call {
            Call::Post(_, body) => body["erasures"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|erasure| erasure["thread"].as_str().map(str::to_owned))
                .collect(),
            Call::Get(_) | Call::Delete(..) | Call::Patch(..) => Vec::new(),
        })
        .collect();
    assert_eq!(
        http.calls()
            .iter()
            .filter(|call| matches!(call, Call::Post(..)))
            .count(),
        1,
        "one request carries every erasure"
    );
    assert_eq!(
        posted,
        [phantom.to_string(), other.to_string()],
        "the confirmed and hidden alone"
    );
}

/// `SYNC-329`: a thread a valid revoke of the log caps stood in the
/// channel, so a listing that leaves it out hides it. The census fails
/// and asks for no erasure, under a held erasure of the owner too. A
/// thread no revoke caps still takes the owner's erasure.
#[tokio::test]
async fn a_thread_a_signed_revoke_caps_takes_no_erasure() {
    use crate::erasure::{ErasureEntry, ErasureParams, erase_hidden, sign_erasure};
    let (owner_xk, _) = keypair(1);
    let (_, bob_xk) = keypair(2);
    let bob = Id::<User>::mint();
    let meta = Id::<Document>::mint();
    let channel_id = Id::<Channel>::mint();
    let (linked, phantom) = (Id::<Document>::mint(), Id::<Document>::mint());
    let owner = author();
    let (log, own) = log_inviting(meta, &owner, &owner_xk, &[(&bob.to_string(), &bob_xk)]);
    let mut entries = membership_log::decode(&log);
    let next = LogHead {
        position: ambre_protocol::place_after(entries.len()),
        previous: entries.last().and_then(membership_log::digest),
    };
    let revoke = Draft {
        document: meta,
        member: bob,
        member_key: FixedBytes::from_array(*bob_xk.as_array()),
        member_keys: crate::sharing::test_member_keys(&bob_xk),
        wrap: None,
        act: MembershipAct::Revoke,
        role: Role::Editor,
        key: None,
    };
    let caps = vec![ambre_protocol::DocumentCap {
        document: linked,
        cap: Seq::<DeltaAuthor>::new(0),
    }];
    entries.extend(
        membership_log::sign_channel_capped(
            revoke,
            membership_log::Marks::caps(None, ambre_protocol::Elsewhere::Zero, caps),
            next,
            owner.user_id,
            &owner.signing_key,
        )
        .unwrap(),
    );
    let log: Vec<_> = entries
        .iter()
        .map(|entry| membership_log::encode(entry).unwrap())
        .collect();
    let walked = footing_of(meta, &log)
        .walk(&log, &LogRule::document())
        .unwrap();
    assert!(walked.log().caps_document(linked), "the revoke walks");
    let members = serde_json::json!({ "members": [own], "log": log });
    let params = |hidden: Vec<Id<Document>>| ErasureParams {
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        channel_id,
        meta,
        hidden: hidden.clone(),
        receipts: Vec::new(),
        confirmed: hidden,
        footing: footing_of(meta, &log),
        rule: LogRule::document(),
        author: author(),
    };
    let held = serde_json::json!({ "erasures": [ErasureEntry {
        thread: linked,
        signer: author().public(),
        signature: sign_erasure(&author(), channel_id, linked),
    }] });
    let none = serde_json::json!({ "erasures": [] });
    for listed in [held, none.clone()] {
        let http = FakeHttp::new(vec![Ok(members.clone()), Ok(listed)]);
        assert!(matches!(
            erase_hidden(&http, params(vec![linked])).await,
            Err(http::HttpError::Local(LocalFailure::ChannelDocumentHidden))
        ));
        assert_eq!(http.calls().len(), 1, "no erasure is read or posted");
    }

    let erased = serde_json::json!({ "threads": [phantom.to_string()] });
    let kept = serde_json::json!({ "erasures": [ErasureEntry {
        thread: phantom,
        signer: author().public(),
        signature: sign_erasure(&author(), channel_id, phantom),
    }] });
    let http = FakeHttp::new(vec![Ok(members), Ok(none), Ok(erased), Ok(kept)]);
    assert!(erase_hidden(&http, params(vec![phantom])).await.is_ok());
    assert!(matches!(
        http.calls().get(2),
        Some(Call::Post(url, _)) if url.ends_with("/erasures")
    ));
}

/// `SYNC-330`, `SYNC-331`: a hidden thread under a receipt the pinned
/// link key signed over this channel and that thread was linked by the
/// relay. The census fails before any request, under a held erasure of
/// the owner too. A receipt over another channel, of another thread, or
/// by another key proves nothing, and the owner erases as before.
#[tokio::test]
async fn a_thread_under_a_link_receipt_takes_no_erasure() {
    use crate::erasure::{ErasureEntry, ErasureParams, erase_hidden, sign_erasure};
    use ambre_protocol::thread_erasure::link_transcript;
    let (owner_xk, _) = keypair(1);
    let meta = Id::<Document>::mint();
    let channel_id = Id::<Channel>::mint();
    let thread = Id::<Document>::mint();
    let (log, own) = log_inviting(meta, &author(), &owner_xk, &[]);
    let members = serde_json::json!({ "members": [own], "log": log });
    let receipt = |key: &SigningKey, channel, linked, named| ambre_bus::LinkReceipt {
        thread: named,
        signature: FixedBytes::from_array(
            ed25519_dalek::Signer::sign(key, link_transcript(channel, linked).as_bytes())
                .to_bytes(),
        ),
    };
    let relay = SigningKey::from_bytes(&[0x4c; 32]);
    let params = |receipts| ErasureParams {
        confirmed: vec![thread],
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        channel_id,
        meta,
        hidden: vec![thread],
        receipts,
        footing: footing_of(meta, &log),
        rule: LogRule::document(),
        author: author(),
    };
    let held = serde_json::json!({ "erasures": [ErasureEntry {
        thread,
        signer: author().public(),
        signature: sign_erasure(&author(), channel_id, thread),
    }] });
    let valid = receipt(&relay, channel_id, thread, thread);
    for listed in [held.clone(), serde_json::json!({ "erasures": [] })] {
        let http = FakeHttp::new(vec![Ok(members.clone()), Ok(listed)]);
        assert!(matches!(
            erase_hidden(&http, params(vec![valid])).await,
            Err(http::HttpError::Local(LocalFailure::ChannelDocumentHidden))
        ));
        assert!(http.calls().is_empty(), "no erasure is read or posted");
    }

    let other = Id::<Document>::mint();
    let proving_nothing = [
        receipt(&relay, Id::<Channel>::mint(), thread, thread),
        receipt(&relay, channel_id, other, thread),
        receipt(&relay, channel_id, thread, other),
        receipt(&author().signing_key, channel_id, thread, thread),
    ];
    for receipt in proving_nothing {
        let erased = serde_json::json!({ "threads": [thread.to_string()] });
        let none = serde_json::json!({ "erasures": [] });
        let http = FakeHttp::new(vec![
            Ok(members.clone()),
            Ok(none),
            Ok(erased),
            Ok(held.clone()),
        ]);
        assert!(erase_hidden(&http, params(vec![receipt])).await.is_ok());
        assert!(matches!(
            http.calls().get(2),
            Some(Call::Post(url, _)) if url.ends_with("/erasures")
        ));
    }
}

/// `SYNC-327`: a direct message leaves no owner, so each present writer
/// of its log erases a hidden thread. The leaver posts an erasure when
/// the relay lists none. It also posts when the listed one is by a
/// stranger key or under a forged signature. Another writer's held
/// erasure posts nothing. A stranger to the log posts nothing and fails.
/// An editor under an owner fails too, as does an answer of another
/// thread.
#[tokio::test]
async fn a_writer_of_a_direct_message_erases_a_hidden_thread() {
    use crate::erasure::{ErasureEntry, ErasureParams, erase_hidden, sign_erasure};
    let signer = |seed| Author {
        user_id: Id::<User>::mint(),
        signing_key: MasterSeed::from_array([seed; 32]).derive_signing_key(),
        member_keys: crate::sharing::test_member_keys(&ambre_core::FixedBytes::from_array([0; 32])),
    };
    let (carol, bob, eve) = (signer(3), signer(5), signer(7));
    let (carol_xk, _) = keypair(3);
    let (_, alice_pub) = keypair(1);
    let (_, bob_pub) = keypair(2);
    let invited = [
        (
            ambre_bus::DirectMember {
                user_id: author().user_id,
                exchange_pub_key: alice_pub,
            },
            author().public(),
        ),
        (
            ambre_bus::DirectMember {
                user_id: bob.user_id,
                exchange_pub_key: bob_pub,
            },
            bob.public(),
        ),
    ];
    let invited: Vec<_> = invited
        .iter()
        .map(|(m, key)| {
            (
                m,
                crate::channels::InvitedKeys {
                    signing: *key,
                    keys: crate::sharing::test_member_keys(&m.exchange_pub_key),
                    xwing: crate::sharing::test_post_quantum(&m.exchange_pub_key).1,
                },
            )
        })
        .collect();
    let channel_id = Id::<Channel>::mint();
    let meta = Id::<ambre_core::id::Meta>::mint();
    let log = crate::channels::direct_message_request(
        &carol,
        &OwnKeys::for_test(carol_xk.clone(), carol.public()),
        channel_id,
        (meta, Id::<ambre_core::id::Segment>::mint()),
        &invited,
    )
    .expect("a direct message")
    .entries;
    let meta = meta.document_id();
    let phantom = Id::<Document>::mint();
    let params = |author, log: &[ambre_core::Encoded<ambre_core::EncodedLogEntry>]| ErasureParams {
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("api.test".to_owned()),
        channel_id,
        meta,
        hidden: vec![phantom],
        receipts: Vec::new(),
        confirmed: vec![phantom],
        footing: footing_of(meta, log),
        rule: LogRule::document(),
        author,
    };
    let members = serde_json::json!({ "members": [], "log": log });
    let listing = |erasures: Vec<ErasureEntry>| serde_json::json!({ "erasures": erasures });
    let erased = serde_json::json!({ "threads": [phantom.to_string()] });
    let by = |who: &Author| ErasureEntry {
        thread: phantom,
        signer: who.public(),
        signature: sign_erasure(who, channel_id, phantom),
    };
    let forged = ErasureEntry {
        signature: sign_erasure(&eve, channel_id, phantom),
        ..by(&bob)
    };

    for refused in [Vec::new(), vec![by(&eve)], vec![forged]] {
        let http = FakeHttp::new(vec![
            Ok(members.clone()),
            Ok(listing(refused)),
            Ok(erased.clone()),
            Ok(listing(vec![by(&author())])),
        ]);
        assert!(erase_hidden(&http, params(author(), &log)).await.is_ok());
        assert!(
            matches!(http.calls().get(2), Some(Call::Post(url, _)) if url.ends_with("/erasures")),
            "the leaver posts its own erasure"
        );
    }

    let http = FakeHttp::new(vec![Ok(members.clone()), Ok(listing(vec![by(&bob)]))]);
    assert!(erase_hidden(&http, params(author(), &log)).await.is_ok());
    assert_eq!(
        http.calls().len(),
        2,
        "a writer's held erasure posts nothing"
    );

    let http = FakeHttp::new(vec![Ok(members.clone()), Ok(listing(Vec::new()))]);
    assert!(matches!(
        erase_hidden(&http, params(eve, &log)).await,
        Err(http::HttpError::Local(LocalFailure::ChannelDocumentHidden))
    ));
    assert_eq!(http.calls().len(), 2, "a stranger posts nothing");

    let other = serde_json::json!({ "threads": [Id::<Document>::mint().to_string()] });
    let http = FakeHttp::new(vec![Ok(members), Ok(listing(Vec::new())), Ok(other)]);
    assert!(erase_hidden(&http, params(author(), &log)).await.is_err());

    // A log that holds an owner keeps the erasure to its owners.
    let (owner_xk, _) = keypair(4);
    let editor =
        FixedBytes::<ambre_core::ExchangePublicKey>::from_array(*author().public().as_array());
    let (owned, own) = log_inviting(
        meta,
        &carol,
        &owner_xk,
        &[(&author().user_id.to_string(), &editor)],
    );
    let members = serde_json::json!({ "members": [own], "log": owned });
    let http = FakeHttp::new(vec![Ok(members), Ok(listing(Vec::new()))]);
    assert!(erase_hidden(&http, params(author(), &owned)).await.is_err());
    assert_eq!(
        http.calls().len(),
        2,
        "an editor under an owner posts nothing"
    );
}

/// Holds `SYNC-374`. A copy of version 2 opens with this
/// client's X-Wing key, under the signing key of its wrapper the row serves.
/// Another wrapper's key, no wrapper key (read as this client's own), or a
/// client without its X-Wing key
/// opens nothing.
#[test]
fn a_copy_of_version_2_opens_with_the_own_x_wing_key() {
    let seed = MasterSeed::from_array([0x52; 32]);
    let exchange = seed.derive_exchange_key();
    let xwing = std::rc::Rc::new(seed.derive_xwing_key());
    let xwing_pub = xwing.public_key();
    let signing = FixedBytes::<ambre_core::PublicKey>::from_array(
        seed.derive_signing_key().verifying_key().to_bytes(),
    );
    let own = OwnKeys::of(exchange.clone(), xwing, signing);
    let wrapper = FixedBytes::<ambre_core::PublicKey>::from_array([0x77; 32]);
    let doc_key = DocumentKey::generate();
    let anchor = FixedBytes::<EntryDigest>::from_array([0x15; 32]);
    let copy = ambre_crypto::kem_wrap::KemWrapper::new(wrapper)
        .wrap(&signing, &xwing_pub, TEST_DOC, &doc_key, Some(&anchor))
        .expect("a wrap");
    let own_pub = own_exchange_key(&exchange);
    let opens = |keys: &OwnKeys, wrapper: Option<&FixedBytes<ambre_core::PublicKey>>| {
        unwrap_own(keys, TEST_DOC, [(&own_pub, &copy, None, wrapper)])
    };
    let (opened, sealed) = opens(&own, Some(&wrapper)).expect("the copy opens");
    assert_eq!((opened.id(), sealed), (doc_key.id(), Some(anchor)));
    let other = FixedBytes::<ambre_core::PublicKey>::from_array([0x78; 32]);
    assert!(opens(&own, Some(&other)).is_err(), "another wrapper");
    assert!(opens(&own, None).is_err(), "no wrapper key");
    assert!(
        opens(&OwnKeys::classical(exchange), Some(&wrapper)).is_err(),
        "no X-Wing key"
    );
}

/// Holds `SYNC-347`. A copy of version 1 opens nothing, even one in this
/// client's own name, whatever wrapper the row names.
#[test]
fn a_copy_of_version_1_is_refused() {
    let (exchange, own_pub) = keypair(0x53);
    let own = OwnKeys::test(&exchange);
    let doc_key = DocumentKey::generate();
    let anchor = FixedBytes::<EntryDigest>::from_array([0x16; 32]);
    let v2 =
        crate::sharing::wrap_anchored_b64(&exchange, &own_pub, TEST_DOC, &doc_key, Some(anchor))
            .expect("a wrap");
    let mut bytes = v2.as_bytes().to_vec();
    bytes[0] = ambre_crypto::WrapVersion::V1.byte();
    let copy = ambre_core::Encoded::<ambre_core::WrappedDocKey>::new(bytes);
    let signing = crate::sharing::test_signing(&own_pub);
    for wrapper in [None, Some(&signing)] {
        let opened = unwrap_own(&own, TEST_DOC, [(&own_pub, &copy, Some(&own_pub), wrapper)]);
        assert!(opened.is_err(), "a copy of version 1 under {wrapper:?}");
    }
}
