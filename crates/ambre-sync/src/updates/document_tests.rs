use super::*;
use ambre_bus::Sending;

/// The quarantine bounds as the tests count updates.
const QUARANTINE_LIMIT: usize = crate::QUARANTINE_LIMIT.get() as usize;
use crate::http::scripted::{Scripted, session};
use ambre_core::{Ms, TimeSpan};
use ambre_protocol::SeqUpdate;

/// The root a relay call under test reaches: `https://relay.test/api`.
fn root() -> crate::http::Url<crate::http::ApiRoot> {
    crate::http::Url::<crate::http::ApiRoot>::of(
        crate::http::UrlScheme::Https,
        &crate::http::Url::<crate::http::RelayHost>::new("relay.test".to_owned()),
    )
}

#[test]
fn a_failed_members_request_is_not_an_absent_document() {
    let lost = crate::http::HttpError::Local(ambre_core::LocalFailure::NoRelay);
    let failed = MembersAnswer::<()>::classify(Err(lost.clone()));
    assert_eq!(failed, MembersAnswer::Failed(lost));
    assert_eq!(
        MembersAnswer::<()>::classify(Ok(None)),
        MembersAnswer::Absent
    );
    assert_eq!(
        MembersAnswer::classify(Ok(Some(7))),
        MembersAnswer::Exists(7)
    );
}

/// A relay that refuses the members request did answer. The open keeps
/// its refusal, and never tells the user the relay could not be reached
/// (`SYNC-040`).
#[test]
fn a_refused_members_request_keeps_the_relay_refusal() {
    let refused = crate::http::HttpError::refused(
        crate::http::Method::Get,
        &crate::http::Target::relay("https://relay.test/api/documents/d/members"),
        ambre_core::HttpStatus::new(403),
        Some(ambre_core::RefusalCode::Forbidden),
    );
    let answer = MembersAnswer::<()>::classify(Err(refused.clone()));
    assert_eq!(answer, MembersAnswer::Failed(refused.clone()));
    assert_eq!(
        members_failure_cause(&refused),
        OpenFailure::Refused {
            code: Some(ambre_core::RefusalCode::Forbidden)
        }
    );
    assert!(matches!(refused.failure(), ApiFailure::Relay { .. }));
    let lost = crate::http::HttpError::Local(ambre_core::LocalFailure::NoRelay);
    assert_eq!(members_failure_cause(&lost), OpenFailure::Transient);
}

/// A relay that refuses the members request with a `4xx` refused the
/// open. Asking again meets the same answer, so the open fails as
/// refused, with the relay's code. A lost answer, or a `5xx`, stays
/// transient (`SYNC-173`).
#[test]
fn a_refused_members_request_fails_the_open_as_refused() {
    let at = crate::http::Target::relay("https://relay.test/api/documents/d/members");
    let refused = crate::http::HttpError::refused(
        crate::http::Method::Get,
        &at,
        ambre_core::HttpStatus::new(403),
        Some(ambre_core::RefusalCode::Forbidden),
    );
    assert_eq!(
        members_failure_cause(&refused),
        OpenFailure::Refused {
            code: Some(ambre_core::RefusalCode::Forbidden)
        }
    );
    let down = crate::http::HttpError::refused(
        crate::http::Method::Get,
        &at,
        ambre_core::HttpStatus::new(503),
        None,
    );
    assert_eq!(members_failure_cause(&down), OpenFailure::Transient);
    let lost = crate::http::HttpError::Local(ambre_core::LocalFailure::NoRelay);
    assert_eq!(members_failure_cause(&lost), OpenFailure::Transient);
}

/// The document whose rows [`member_row`] wraps a key for.
const ROWS_DOC: Id<Document> = Id::<Document>::from_bytes([0x6a; 16]);

/// One members row of [`ROWS_DOC`] for `uid`, its key wrapped by
/// `wrapper` for `holder`.
fn member_row(
    uid: Id<User>,
    holder: &x25519_dalek::StaticSecret,
    wrapper: &x25519_dalek::StaticSecret,
    doc_key: &DocumentKey,
    role: ambre_core::Role,
) -> http::MemberEntry {
    let holder_pub = crate::sharing::own_exchange_key(holder);
    let wrapper_pub = crate::sharing::own_exchange_key(wrapper);
    http::MemberEntry {
        user_id: uid,
        signing_pub_key: http::ServedKey::of(FixedBytes::from_array([uid.as_bytes()[0]; 32])),
        exchange_pub_key: http::ServedKey::of(holder_pub),
        doc_key_enc: crate::sharing::wrap_anchored_b64(
            wrapper,
            &holder_pub,
            ROWS_DOC,
            doc_key,
            None,
        )
        .unwrap(),
        role,
        wrapper_exchange_pub_key: http::ServedKey::of(wrapper_pub),
        wrapper_signing_pub_key: http::ServedKey::of(crate::sharing::test_signing(&wrapper_pub)),
    }
}

/// Holds `SYNC-092`: the key, the directory and the role all come out of
/// the one answer handed in, and nothing else is consulted.
#[test]
fn the_key_the_directory_and_the_role_come_from_one_answer() {
    let me = Id::<User>::mint();
    let peer = Id::<User>::mint();
    let my_xk = ambre_crypto::MasterSeed::from_array([3; 32]).derive_exchange_key();
    let peer_xk = ambre_crypto::MasterSeed::from_array([4; 32]).derive_exchange_key();
    let doc_key = DocumentKey::generate();
    let resp = http::MembersResponse {
        members: vec![
            member_row(me, &my_xk, &peer_xk, &doc_key, ambre_core::Role::Editor),
            member_row(peer, &peer_xk, &peer_xk, &doc_key, ambre_core::Role::Owner),
        ],
        rotation_owed: ambre_core::RotationDebt::Owed,
        log: Vec::new(),
    };
    let opened = SyncState::opened_from_members(
        &resp,
        (ROWS_DOC, ROWS_DOC),
        &crate::sharing::OwnKeys::test(&my_xk),
        Some(me),
        &membership_log::LogRule::document(),
        &crate::key_vouch::Roots::default(),
        None,
    )
    .unwrap();
    assert!(opened.doc_key.id() == doc_key.id());
    assert_eq!(opened.role, Role::Editor);
    let ids: Vec<Id<User>> = opened.signing_keys.iter().map(|(_, id)| *id).collect();
    assert_eq!(ids, vec![me, peer]);
    assert_eq!(opened.rotation_owed, ambre_core::RotationDebt::Owed);
}

/// Holds `SYNC-012`: a key row that does not unwrap fails the open, and no
/// key is generated in its place.
#[test]
fn a_key_that_does_not_unwrap_opens_nothing() {
    let me = Id::<User>::mint();
    let my_xk = ambre_crypto::MasterSeed::from_array([3; 32]).derive_exchange_key();
    let peer_xk = ambre_crypto::MasterSeed::from_array([4; 32]).derive_exchange_key();
    let mut row = member_row(
        me,
        &my_xk,
        &peer_xk,
        &DocumentKey::generate(),
        ambre_core::Role::Editor,
    );
    let mut raw = row.doc_key_enc.as_bytes().to_vec();
    let last = raw.len() - 1;
    raw[last] ^= 1;
    row.doc_key_enc = ambre_core::Encoded::new(raw.to_vec());
    let resp = http::MembersResponse {
        members: vec![row],
        rotation_owed: ambre_core::RotationDebt::Settled,
        log: Vec::new(),
    };
    let refused = SyncState::opened_from_members(
        &resp,
        (ROWS_DOC, ROWS_DOC),
        &crate::sharing::OwnKeys::test(&my_xk),
        Some(me),
        &membership_log::LogRule::document(),
        &crate::key_vouch::Roots::default(),
        None,
    );
    // The open fails as a key that has not reached this device
    // (`SYNC-173`).
    assert!(matches!(refused, Err((OpenFailure::KeyNotReceived, _))));
}

/// Holds `SYNC-124`: a key the invitation does not name is refused, unless
/// a link reaches the named key from it, as after a rotation. A log that
/// does not verify our row names no key, and the open goes on (`SYNC-111`).
#[test]
fn a_key_the_invitation_does_not_name_is_refused() {
    let document_id = Id::<Document>::mint();
    let named = DocumentKey::generate();
    let rotated = DocumentKey::generate();
    let signer = ambre_crypto::MasterSeed::from_array([5; 32]).derive_signing_key();
    let link = crate::pipeline::seal_link(
        document_id,
        &named,
        &rotated,
        ambre_protocol::LogHead::EMPTY,
        &signer,
    )
    .unwrap();
    let held = |key: &DocumentKey, links: &[ambre_protocol::KeyLink]| {
        SyncState::named_key_holds(document_id, key, Some(named.id()), links)
    };
    assert!(held(&named, &[]).is_ok());
    assert!(held(&rotated, std::slice::from_ref(&link)).is_ok());
    let swapped = held(&DocumentKey::generate(), &[link]);
    assert!(matches!(swapped, Err((OpenFailure::KeyNotReceived, _))));
    assert!(SyncState::named_key_holds(document_id, &rotated, None, &[]).is_ok());
}

/// Holds `SYNC-284`. A rename of a document not open reads the members and
/// the key links over its transport. It takes the key only once the checks
/// of an open pass (audit `P45`). The key Alice named opens. The relay then
/// wraps a key for Bob under an exchange key of its own, beside the genuine
/// log. That key is refused, so no name is sealed under it.
#[tokio::test]
async fn a_rename_of_a_document_not_open_takes_a_checked_key_alone() {
    use crate::membership_log::tests::Person;
    use crate::membership_log::{Draft, LogHead, digest, sign};
    let document_id = Id::<Document>::mint();
    let (alice, bob) = (Person::new(0x41), Person::new(0x42));
    let alice_xk = ambre_crypto::MasterSeed::from_array([0x41; 32]).derive_exchange_key();
    let bob_xk = ambre_crypto::MasterSeed::from_array([0x42; 32]).derive_exchange_key();
    let relay_xk = ambre_crypto::MasterSeed::from_array([0x66; 32]).derive_exchange_key();
    let k0 = DocumentKey::generate();
    let draft = |member: &Person, xk: &x25519_dalek::StaticSecret, act, role| Draft {
        document: document_id,
        member: member.id,
        member_key: member.public(),
        member_keys: crate::sharing::test_member_keys(&(crate::sharing::own_exchange_key(xk))),
        wrap: None,
        act,
        role,
        key: Some(k0.id()),
    };
    let create = sign(
        draft(
            &alice,
            &alice_xk,
            ambre_protocol::MembershipAct::Create,
            Role::Owner,
        ),
        LogHead::EMPTY,
        alice.id,
        &alice.key,
    )
    .unwrap();
    let anchor = digest(&create).unwrap();
    // Alice wraps Bob's copy, and her invite commits to it (`SYNC-371`).
    let bob_copy = crate::sharing::wrap_anchored_b64(
        &alice_xk,
        &crate::sharing::own_exchange_key(&bob_xk),
        document_id,
        &k0,
        Some(anchor),
    )
    .unwrap();
    let invite = sign(
        Draft {
            wrap: Some(ambre_crypto::kem_wrap::wrap_digest(&bob_copy)),
            ..draft(
                &bob,
                &bob_xk,
                ambre_protocol::MembershipAct::Invite,
                Role::Editor,
            )
        },
        LogHead::EMPTY.after(anchor),
        alice.id,
        &alice.key,
    )
    .unwrap();
    let log: Vec<_> = [&create, &invite]
        .iter()
        .map(|entry| membership_log::encode(entry).unwrap())
        .collect();
    let row = |who: &Person,
               holder: &x25519_dalek::StaticSecret,
               wrapper: &x25519_dalek::StaticSecret,
               key: &DocumentKey| {
        let holder_pub = crate::sharing::own_exchange_key(holder);
        let committed = who.id == bob.id
            && crate::sharing::own_exchange_key(wrapper)
                == crate::sharing::own_exchange_key(&alice_xk)
            && key.id() == k0.id();
        let wrapped = if committed {
            bob_copy.clone()
        } else {
            crate::sharing::wrap_anchored_b64(wrapper, &holder_pub, document_id, key, Some(anchor))
                .unwrap()
        };
        serde_json::json!({
            "user_id": who.id.to_string(),
            "signing_pub_key": who.public().to_hex(),
            "exchange_pub_key": holder_pub.to_hex(), "xwing_pub_key": crate::sharing::xwing_hex(&holder_pub.to_hex()), "mldsa_pub_key": crate::sharing::mldsa_hex(&holder_pub.to_hex()),
            "doc_key_enc": wrapped,
            "role": "editor",
            "wrapper_exchange_pub_key": crate::sharing::own_exchange_key(wrapper).to_hex(),
            "wrapper_signing_pub_key": crate::sharing::test_signing(&crate::sharing::own_exchange_key(wrapper)).to_hex(),
        })
    };
    let answer = |rows: Vec<serde_json::Value>| serde_json::json!({ "members": rows, "rotation_owed": false, "log": log });
    // Bob renames from the launcher, the document closed, and holds the
    // pin of the link Alice sent him (`SYNC-205`).
    let check = || KeyCheck {
        document_id,
        log_document: document_id,
        own: crate::sharing::OwnKeys::test(&bob_xk),
        my_user_id: Some(bob.id),
        rule: membership_log::LogRule::document(),
        roots: crate::key_vouch::Roots {
            pin: Some(link_pin(&alice)),
            signer: Some(bob.public()),
            ..Default::default()
        },
        held: None,
        url_scheme: crate::http::UrlScheme::Https,
        api_base: crate::http::Url::<crate::http::RelayHost>::new("relay.test".to_owned()),
        auth: session("access-1", "refresh-1"),
    };
    let no_links = serde_json::json!({ "links": [] });

    let honest = Scripted::new([
        Ok((
            200,
            answer(vec![
                row(&alice, &alice_xk, &alice_xk, &k0),
                row(&bob, &bob_xk, &alice_xk, &k0),
            ]),
        )),
        Ok((200, no_links.clone())),
    ]);
    let key = members_key_via(&honest, check())
        .await
        .unwrap_or_else(|_| panic!("the key Alice named passes the checks"));
    assert_eq!(key.id(), k0.id());
    let base = format!("https://relay.test/api/documents/{document_id}");
    assert_eq!(
        honest.calls(),
        [
            (http::Method::Get, format!("{base}/members")),
            (http::Method::Get, format!("{base}/key-links")),
        ]
    );

    // The relay wraps a key of its own for Bob, under its own exchange
    // key. The unwrap succeeds, and the checks refuse the key.
    let chosen = DocumentKey::generate();
    let forged = Scripted::new([
        Ok((
            200,
            answer(vec![
                row(&alice, &alice_xk, &alice_xk, &k0),
                row(&bob, &bob_xk, &relay_xk, &chosen),
            ]),
        )),
        Ok((200, no_links)),
    ]);
    let refused = members_key_via(&forged, check()).await;
    assert!(
        refused.err().map(|failed| failed.failure)
            == Some(crate::http::Reported::failure(
                &crate::error::SyncError::KeyOutOfReach
            )),
        "the relay's key is refused as out of reach"
    );
}

/// Holds `SYNC-368`: the role of the open comes from the walked log. Alice
/// invites Bob as a viewer, and the relay serves his row as an owner. The
/// open reads him as a viewer. With no log, the served role stands.
#[test]
fn the_role_of_an_open_is_the_one_the_log_names() {
    use crate::membership_log::tests::Person;
    use crate::membership_log::{Draft, LogHead, digest, sign};
    let document_id = Id::<Document>::mint();
    let (alice, bob) = (Person::new(0x41), Person::new(0x42));
    let alice_xk = ambre_crypto::MasterSeed::from_array([0x41; 32]).derive_exchange_key();
    let bob_xk = ambre_crypto::MasterSeed::from_array([0x42; 32]).derive_exchange_key();
    let k0 = DocumentKey::generate();
    let draft = |member: &Person, xk: &x25519_dalek::StaticSecret, act, role| Draft {
        document: document_id,
        member: member.id,
        member_key: member.public(),
        member_keys: crate::sharing::test_member_keys(&crate::sharing::own_exchange_key(xk)),
        wrap: None,
        act,
        role,
        key: Some(k0.id()),
    };
    let create = sign(
        draft(
            &alice,
            &alice_xk,
            ambre_protocol::MembershipAct::Create,
            Role::Owner,
        ),
        LogHead::EMPTY,
        alice.id,
        &alice.key,
    )
    .unwrap();
    let anchor = digest(&create).unwrap();
    let invite = sign(
        draft(
            &bob,
            &bob_xk,
            ambre_protocol::MembershipAct::Invite,
            Role::Viewer,
        ),
        LogHead::EMPTY.after(anchor),
        alice.id,
        &alice.key,
    )
    .unwrap();
    let row = |who: &Person, holder: &x25519_dalek::StaticSecret, anchored, role| {
        let holder_pub = crate::sharing::own_exchange_key(holder);
        http::MemberEntry {
            user_id: who.id,
            signing_pub_key: http::ServedKey::of(who.public()),
            exchange_pub_key: http::ServedKey::of(holder_pub),
            doc_key_enc: crate::sharing::wrap_anchored_b64(
                &alice_xk,
                &holder_pub,
                document_id,
                &k0,
                anchored,
            )
            .unwrap(),
            role,
            wrapper_exchange_pub_key: http::ServedKey::of(crate::sharing::own_exchange_key(
                &alice_xk,
            )),
            wrapper_signing_pub_key: http::ServedKey::of(crate::sharing::test_signing(
                &crate::sharing::own_exchange_key(&alice_xk),
            )),
        }
    };
    let opened_role = |resp: &http::MembersResponse| {
        SyncState::opened_from_members(
            resp,
            (document_id, document_id),
            &crate::sharing::OwnKeys::test(&bob_xk),
            Some(bob.id),
            &membership_log::LogRule::document(),
            &crate::key_vouch::Roots::default(),
            None,
        )
        .map(|opened| opened.role)
        .map_err(|(cause, _)| cause)
    };
    let logged = http::MembersResponse {
        members: vec![
            row(&alice, &alice_xk, Some(anchor), Role::Owner),
            row(&bob, &bob_xk, Some(anchor), Role::Owner),
        ],
        rotation_owed: ambre_core::RotationDebt::Settled,
        log: [&create, &invite]
            .iter()
            .map(|e| membership_log::encode(e).unwrap())
            .collect(),
    };
    assert_eq!(opened_role(&logged), Ok(Role::Viewer), "the log's word");
    let unlogged = http::MembersResponse {
        members: vec![row(&bob, &bob_xk, None, Role::Editor)],
        rotation_owed: ambre_core::RotationDebt::Settled,
        log: Vec::new(),
    };
    assert_eq!(
        opened_role(&unlogged),
        Ok(Role::Editor),
        "no log, the served row"
    );
}

/// Holds `SYNC-200` and `SYNC-348` at the open. A relay wraps a key of its
/// own for Bob with the genuine anchor. It puts its exchange key on
/// Alice's row and drops Bob's invite, so the invite check stays silent. The
/// unwrap succeeds, and the open still refuses the key. The same swap under
/// the whole log, for the key Alice named, is refused too.
#[test]
fn a_key_the_relay_substitutes_is_refused_at_open() {
    use crate::membership_log::tests::Person;
    use crate::membership_log::{Draft, LogHead, digest, sign};
    let document_id = Id::<Document>::mint();
    let (alice, bob) = (Person::new(0x31), Person::new(0x32));
    let alice_xk = ambre_crypto::MasterSeed::from_array([0x31; 32]).derive_exchange_key();
    let bob_xk = ambre_crypto::MasterSeed::from_array([0x32; 32]).derive_exchange_key();
    let k0 = DocumentKey::generate();
    let draft = |member: &Person, xk: &x25519_dalek::StaticSecret, act, role| Draft {
        document: document_id,
        member: member.id,
        member_key: member.public(),
        member_keys: crate::sharing::test_member_keys(&(crate::sharing::own_exchange_key(xk))),
        wrap: None,
        act,
        role,
        key: Some(k0.id()),
    };
    let create = sign(
        draft(
            &alice,
            &alice_xk,
            ambre_protocol::MembershipAct::Create,
            Role::Owner,
        ),
        LogHead::EMPTY,
        alice.id,
        &alice.key,
    )
    .unwrap();
    let anchor = digest(&create).unwrap();
    // Alice wraps Bob's copy, and her invite commits to it (`SYNC-371`).
    let bob_copy = crate::sharing::wrap_anchored_b64(
        &alice_xk,
        &crate::sharing::own_exchange_key(&bob_xk),
        document_id,
        &k0,
        Some(anchor),
    )
    .unwrap();
    let invite = sign(
        Draft {
            wrap: Some(ambre_crypto::kem_wrap::wrap_digest(&bob_copy)),
            ..draft(
                &bob,
                &bob_xk,
                ambre_protocol::MembershipAct::Invite,
                Role::Editor,
            )
        },
        LogHead::EMPTY.after(anchor),
        alice.id,
        &alice.key,
    )
    .unwrap();
    let row = |who: &Person,
               holder: &x25519_dalek::StaticSecret,
               wrapper: &x25519_dalek::StaticSecret,
               key: &DocumentKey| {
        let holder_pub = crate::sharing::own_exchange_key(holder);
        let committed = who.id == bob.id
            && crate::sharing::own_exchange_key(wrapper)
                == crate::sharing::own_exchange_key(&alice_xk)
            && key.id() == k0.id();
        http::MemberEntry {
            user_id: who.id,
            signing_pub_key: http::ServedKey::of(who.public()),
            exchange_pub_key: http::ServedKey::of(holder_pub),
            doc_key_enc: if committed {
                bob_copy.clone()
            } else {
                crate::sharing::wrap_anchored_b64(
                    wrapper,
                    &holder_pub,
                    document_id,
                    key,
                    Some(anchor),
                )
                .unwrap()
            },
            role: Role::Editor,
            wrapper_exchange_pub_key: http::ServedKey::of(crate::sharing::own_exchange_key(
                wrapper,
            )),
            wrapper_signing_pub_key: http::ServedKey::of(crate::sharing::test_signing(
                &crate::sharing::own_exchange_key(wrapper),
            )),
        }
    };
    // Bob opens from the link Alice sent him (`SYNC-205`).
    let alice_pin = link_pin(&alice);
    let opens = |resp: &http::MembersResponse| {
        let opened = SyncState::opened_from_members(
            resp,
            (document_id, document_id),
            &crate::sharing::OwnKeys::test(&bob_xk),
            Some(bob.id),
            &membership_log::LogRule::document(),
            &crate::key_vouch::Roots {
                pin: Some(alice_pin),
                ..Default::default()
            },
            None,
        )
        .unwrap();
        SyncState::named_key_holds(document_id, &opened.doc_key, opened.named_key, &[])
            .map_err(|(cause, _)| cause)?;
        opened
            .vouch
            .check(document_id, &opened.doc_key, &[])
            .map_err(crate::key_vouch::KeyRefusal::open_failure)
    };
    let encoded = |entries: &[&ambre_protocol::MembershipEntry]| {
        entries
            .iter()
            .map(|e| membership_log::encode(e).unwrap())
            .collect()
    };
    let honest = http::MembersResponse {
        members: vec![
            row(&alice, &alice_xk, &alice_xk, &k0),
            row(&bob, &bob_xk, &alice_xk, &k0),
        ],
        rotation_owed: ambre_core::RotationDebt::Settled,
        log: encoded(&[&create, &invite]),
    };
    assert_eq!(opens(&honest), Ok(()));

    let relay_xk = ambre_crypto::MasterSeed::from_array([0x66; 32]).derive_exchange_key();
    let chosen = DocumentKey::generate();
    let mut alice_row = row(&alice, &alice_xk, &alice_xk, &k0);
    alice_row.exchange_pub_key = http::ServedKey::of(crate::sharing::own_exchange_key(&relay_xk));
    let substituted = http::MembersResponse {
        members: vec![alice_row, row(&bob, &bob_xk, &relay_xk, &chosen)],
        rotation_owed: ambre_core::RotationDebt::Settled,
        log: encoded(&[&create]),
    };
    // No writer named the relay's key, so the open names the relay's fault,
    // whatever wrapper it put on Alice's row (`SYNC-212`).
    assert_eq!(opens(&substituted), Err(OpenFailure::KeyUnsigned));

    // A copy of a key no writer named, under a wrapper the log verifies.
    // No member signed that key, so the open names the relay's fault,
    // never a key still to arrive (`SYNC-212`).
    let unnamed = http::MembersResponse {
        members: vec![
            row(&alice, &alice_xk, &alice_xk, &k0),
            row(&bob, &bob_xk, &alice_xk, &chosen),
        ],
        rotation_owed: ambre_core::RotationDebt::Settled,
        log: encoded(&[&create]),
    };
    assert_eq!(opens(&unnamed), Err(OpenFailure::KeyUnsigned));

    // The relay serves the whole log, and swaps the exchange key on
    // Alice's row for its own. The log signs Alice's true key, so the
    // copy the relay wrapped is refused, even for the key Alice named.
    let mut swapped_row = row(&alice, &alice_xk, &alice_xk, &k0);
    swapped_row.exchange_pub_key = http::ServedKey::of(crate::sharing::own_exchange_key(&relay_xk));
    let swapped = http::MembersResponse {
        members: vec![swapped_row, row(&bob, &bob_xk, &relay_xk, &k0)],
        rotation_owed: ambre_core::RotationDebt::Settled,
        log: encoded(&[&create, &invite]),
    };
    assert_eq!(opens(&swapped), Err(OpenFailure::KeyNotReceived));
}

/// Holds `SYNC-226` at the open (audit `P14`). Alice invites Bob and
/// Carol under `k0`, then revokes Carol under `k1`. At Bob's first open
/// the relay serves his genuine copy of `k0` and withholds the link from
/// `k1`. The open fails as a key not received, and the honest answer,
/// `k1` with its link, opens.
#[test]
fn a_first_open_refuses_a_key_behind_the_latest_key_the_log_names() {
    use crate::membership_log::tests::Person;
    use crate::membership_log::{Draft, LogHead, digest, sign};
    use ambre_protocol::MembershipAct;
    let document_id = Id::<Document>::mint();
    let people = [0x31, 0x32, 0x33].map(|seed| {
        let xk = ambre_crypto::MasterSeed::from_array([seed; 32]).derive_exchange_key();
        (Person::new(seed), xk)
    });
    let [(alice, alice_xk), (bob, bob_xk), (carol, carol_xk)] = &people;
    let (k0, k1) = (DocumentKey::generate(), DocumentKey::generate());
    let mut entries: Vec<ambre_protocol::MembershipEntry> = Vec::new();
    let steps = [
        (alice, alice_xk, MembershipAct::Create, Role::Owner, &k0),
        (bob, bob_xk, MembershipAct::Invite, Role::Editor, &k0),
        (carol, carol_xk, MembershipAct::Invite, Role::Editor, &k0),
        (carol, carol_xk, MembershipAct::Revoke, Role::Editor, &k1),
    ];
    for (member, xk, act, role, key) in steps {
        let draft = Draft {
            document: document_id,
            member: member.id,
            member_key: member.public(),
            member_keys: crate::sharing::test_member_keys(&(crate::sharing::own_exchange_key(xk))),
            wrap: None,
            act,
            role,
            key: Some(key.id()),
        };
        let head = entries
            .iter()
            .fold(LogHead::EMPTY, |head, e| head.after(digest(e).unwrap()));
        entries.push(sign(draft, head, alice.id, &alice.key).unwrap());
    }
    let anchor = digest(&entries[0]).unwrap();
    // Each copy is wrapped once, so the link commits to the bytes the rows
    // serve (`SYNC-371`).
    let copies = std::cell::RefCell::new(std::collections::HashMap::new());
    let copy = |who: &Person, holder: &x25519_dalek::StaticSecret, key: &DocumentKey| {
        let holder_pub = crate::sharing::own_exchange_key(holder);
        copies
            .borrow_mut()
            .entry((who.id, key.id()))
            .or_insert_with(|| {
                crate::sharing::wrap_anchored_b64(
                    alice_xk,
                    &holder_pub,
                    document_id,
                    key,
                    Some(anchor),
                )
                .unwrap()
            })
            .clone()
    };
    let row = |who: &Person, holder: &x25519_dalek::StaticSecret, key: &DocumentKey| {
        let holder_pub = crate::sharing::own_exchange_key(holder);
        http::MemberEntry {
            user_id: who.id,
            signing_pub_key: http::ServedKey::of(who.public()),
            exchange_pub_key: http::ServedKey::of(holder_pub),
            doc_key_enc: copy(who, holder, key),
            role: Role::Editor,
            wrapper_exchange_pub_key: http::ServedKey::of(crate::sharing::own_exchange_key(
                alice_xk,
            )),
            wrapper_signing_pub_key: http::ServedKey::of(crate::sharing::test_signing(
                &crate::sharing::own_exchange_key(alice_xk),
            )),
        }
    };
    let alice_pin = link_pin(alice);
    let opens = |key: &DocumentKey, links: &[ambre_protocol::KeyLink]| {
        let resp = http::MembersResponse {
            members: vec![row(alice, alice_xk, key), row(bob, bob_xk, key)],
            rotation_owed: ambre_core::RotationDebt::Settled,
            log: entries
                .iter()
                .map(|e| membership_log::encode(e).unwrap())
                .collect(),
        };
        let opened = SyncState::opened_from_members(
            &resp,
            (document_id, document_id),
            &crate::sharing::OwnKeys::test(bob_xk),
            Some(bob.id),
            &membership_log::LogRule::document(),
            &crate::key_vouch::Roots {
                pin: Some(alice_pin),
                signer: None,
                ..Default::default()
            },
            None,
        )
        .unwrap();
        SyncState::named_key_holds(document_id, &opened.doc_key, opened.named_key, links)
            .map_err(|(cause, _)| cause)?;
        opened
            .vouch
            .check(document_id, &opened.doc_key, links)
            .map_err(|_| OpenFailure::KeyNotReceived)
    };
    assert_eq!(opens(&k0, &[]), Err(OpenFailure::KeyNotReceived));
    let head = entries
        .iter()
        .fold(LogHead::EMPTY, |head, e| head.after(digest(e).unwrap()));
    let wraps = [(alice, alice_xk), (bob, bob_xk)]
        .iter()
        .map(|(who, xk)| ambre_protocol::WrapCommit {
            member: who.id,
            wrap: ambre_crypto::kem_wrap::wrap_digest(&copy(who, xk, &k1)),
        })
        .collect();
    let link =
        crate::pipeline::seal_link_committing(document_id, (&k0, &k1), head, wraps, &alice.key)
            .unwrap();
    assert_eq!(opens(&k1, &[link]), Ok(()));
}

/// Holds `SYNC-229`. A segment serves the rows, the links and the log of
/// its `meta`. Its open names that `meta`. So the walk grants the meta's
/// writers, and the chain keeps the meta's link back to the key the
/// invite named. The key checks pass.
///
/// A key the relay wraps itself is refused. An open that names no `meta`
/// walks nothing and reaches no key.
#[test]
fn a_channel_document_opens_under_the_log_and_links_of_its_meta() {
    use crate::membership_log::tests::Person;
    use crate::membership_log::{Draft, LogHead, digest, sign};
    let (sink, _rx) = LogicSink::channel();
    let mut state = SyncState::new(
        sink,
        crate::http::Url::<crate::RelayHost>::new(String::new()),
    );
    let meta = Id::<Meta>::mint();
    let segment = Id::<Document>::mint();
    let (alice, bob) = (Person::new(0x41), Person::new(0x42));
    let alice_xk = ambre_crypto::MasterSeed::from_array([0x41; 32]).derive_exchange_key();
    let bob_xk = ambre_crypto::MasterSeed::from_array([0x42; 32]).derive_exchange_key();
    let (k0, k1) = (DocumentKey::generate(), DocumentKey::generate());
    let draft = |member: &Person, xk: &x25519_dalek::StaticSecret, act, role| Draft {
        document: meta.document_id(),
        member: member.id,
        member_key: member.public(),
        member_keys: crate::sharing::test_member_keys(&(crate::sharing::own_exchange_key(xk))),
        wrap: None,
        act,
        role,
        key: Some(k0.id()),
    };
    let create = sign(
        draft(
            &alice,
            &alice_xk,
            ambre_protocol::MembershipAct::Create,
            Role::Owner,
        ),
        LogHead::EMPTY,
        alice.id,
        &alice.key,
    )
    .unwrap();
    let anchor = digest(&create).unwrap();
    let invite = sign(
        draft(
            &bob,
            &bob_xk,
            ambre_protocol::MembershipAct::Invite,
            Role::Editor,
        ),
        LogHead::EMPTY.after(anchor),
        alice.id,
        &alice.key,
    )
    .unwrap();
    // Alice rotated the channel: the link lives under the meta.
    let head = LogHead::EMPTY
        .after(anchor)
        .after(membership_log::digest(&invite).unwrap());
    let row = |who: &Person, holder: &x25519_dalek::StaticSecret, wrapper, key| {
        let holder_pub = crate::sharing::own_exchange_key(holder);
        http::MemberEntry {
            user_id: who.id,
            signing_pub_key: http::ServedKey::of(who.public()),
            exchange_pub_key: http::ServedKey::of(holder_pub),
            doc_key_enc: crate::sharing::wrap_anchored_b64(
                wrapper,
                &holder_pub,
                meta.document_id(),
                key,
                Some(anchor),
            )
            .unwrap(),
            role: Role::Editor,
            wrapper_exchange_pub_key: http::ServedKey::of(crate::sharing::own_exchange_key(
                wrapper,
            )),
            wrapper_signing_pub_key: http::ServedKey::of(crate::sharing::test_signing(
                &crate::sharing::own_exchange_key(wrapper),
            )),
        }
    };
    let log = vec![
        membership_log::encode(&create).unwrap(),
        membership_log::encode(&invite).unwrap(),
    ];
    let served = |members| http::MembersResponse {
        members,
        rotation_owed: ambre_core::RotationDebt::Settled,
        log: log.clone(),
    };
    let honest = served(vec![
        row(&alice, &alice_xk, &alice_xk, &k1),
        row(&bob, &bob_xk, &alice_xk, &k1),
    ]);
    // The link commits to the copies of k1 the rows serve (`SYNC-371`).
    let wraps = honest
        .members
        .iter()
        .map(|m| ambre_protocol::WrapCommit {
            member: m.user_id,
            wrap: ambre_crypto::kem_wrap::wrap_digest(&m.doc_key_enc),
        })
        .collect();
    let link =
        pipeline::seal_link_committing(meta.document_id(), (&k0, &k1), head, wraps, &alice.key)
            .unwrap();
    // Bob opened the Murmure link Alice sent him (`SYNC-235`).
    state.handle_command(ambre_bus::SyncCommand::PinMurmureInviter {
        inviter: link_pin(&alice),
    });
    let roots = state.roots(segment, DocType::Murmure);
    let opens = |resp: &http::MembersResponse, log_document: Id<Document>| {
        let opened = SyncState::opened_from_members(
            resp,
            (log_document, log_document),
            &crate::sharing::OwnKeys::test(&bob_xk),
            Some(bob.id),
            &membership_log::LogRule::document(),
            &roots,
            None,
        )
        // A copy bound to the meta does not unwrap as one of the
        // segment (audit `P59`).
        .map_err(|(cause, _)| cause)?;
        let links = crate::chain::signed_by_writers(vec![link.clone()], &opened.link_signers);
        SyncState::named_key_holds(log_document, &opened.doc_key, opened.named_key, &links)
            .map_err(|(cause, _)| cause)?;
        opened
            .vouch
            .check(log_document, &opened.doc_key, &links)
            .map_err(|_| OpenFailure::KeyNotReceived)?;
        Ok::<_, OpenFailure>(opened.writers)
    };

    // The open names the meta, as the Logic thread read it.
    state.handle_command(ambre_bus::SyncCommand::OpenDocument {
        document_id: segment,
        doc_type: DocType::Murmure,
        meta: Some(meta),
    });
    assert_eq!(state.log_document(segment), meta.document_id());
    let writers = opens(&honest, state.log_document(segment)).unwrap();
    assert!(writers.admits(&alice.public()) && writers.admits(&bob.public()));
    assert!(!writers.admits(&Person::new(0x43).public()));

    // The relay re-wraps a key of its own for Bob, on Alice's row.
    let relay_xk = ambre_crypto::MasterSeed::from_array([0x66; 32]).derive_exchange_key();
    let chosen = DocumentKey::generate();
    let mut alice_row = row(&alice, &alice_xk, &alice_xk, &chosen);
    alice_row.exchange_pub_key = http::ServedKey::of(crate::sharing::own_exchange_key(&relay_xk));
    let substituted = served(vec![alice_row, row(&bob, &bob_xk, &relay_xk, &chosen)]);
    assert_eq!(
        opens(&substituted, meta.document_id()).err(),
        Some(OpenFailure::KeyNotReceived)
    );

    // Walked under the segment itself, the log grants nobody and no
    // link opens: no log names the key.
    assert_eq!(
        opens(&honest, segment).err(),
        Some(OpenFailure::KeyNotReceived)
    );

    // The session the open makes keeps the meta's link in its chain.
    state.handle_sync_event(SyncEvent::OpenDocumentReady {
        document_id: segment,
        doc_key: crate::vouched::Vouched::assumed(k1.clone()),
        snapshot_payload: None,
        snapshot_id: Id::<Snapshot>::genesis(segment),
        covered_seq: Seq::<Relay>::ZERO,
        answer: crate::document::SnapshotAnswer::Unproven,
        held_snapshot: None,
        fallback: None,
        doc_type: DocType::Murmure,
        existence: crate::Existence::OnRelay,
        signing_keys: Vec::new(),
        role: Role::Editor,
        rotation_owed: ambre_core::RotationDebt::Settled,
        links: vec![link.clone()],
        writers,
        departed: None,
    });
    let opened = state.documents[&segment].key_named(k0.id());
    assert_eq!(opened.map(|key| key.id()), Some(k0.id()));
    // A close forgets the meta: a later open names it again.
    state.handle_command(ambre_bus::SyncCommand::CloseDocument {
        document_id: segment,
    });
    assert_eq!(state.log_document(segment), segment);
}

/// Holds `SYNC-236` and `SYNC-237` on the Sync loop. The pin of a Murmure
/// link roots every Murmure open of the session, and no Prose open. The
/// members of an accepted Murmure log join the roots, while an accepted
/// Prose log adds none.
#[test]
fn a_murmure_link_and_an_accepted_murmure_log_root_the_murmure_opens_alone() {
    let (sink, _rx) = LogicSink::channel();
    let mut state = SyncState::new(
        sink,
        crate::http::Url::<crate::RelayHost>::new(String::new()),
    );
    let document_id = Id::<Document>::mint();
    let pin = FixedBytes::<ambre_core::InviterPin>::from_array([4; 32]);
    state.handle_command(ambre_bus::SyncCommand::PinMurmureInviter { inviter: pin });
    assert_eq!(
        state.roots(document_id, DocType::Murmure).session,
        vec![pin]
    );
    for doc_type in [DocType::Prose, DocType::Trame, DocType::Toile] {
        let roots = state.roots(document_id, doc_type);
        assert!(roots.session.is_empty() && roots.pin.is_none());
    }
    let member = FixedBytes::<ambre_core::InviterPin>::from_array([5; 32]);
    assert!(roots_vouched(DocType::Prose, vec![member]).is_none());
    let Some(vouched) = roots_vouched(DocType::Murmure, vec![member]) else {
        panic!("a Murmure log roots its members");
    };
    state.handle_sync_event(vouched);
    let mut session = state.roots(document_id, DocType::Murmure).session;
    session.sort();
    let mut expected = vec![pin, member];
    expected.sort();
    assert_eq!(session, expected);

    // An invite this client signed into a Murmure document roots its
    // invitee. One into a Prose document roots nobody.
    let invited = |state: &mut SyncState, doc_type, seed| {
        let document_id = Id::<Document>::mint();
        state.documents.insert(
            document_id,
            SyncDocumentState::new(
                document_id,
                DocumentKey::generate(),
                doc_type,
                crate::Existence::OnRelay,
            ),
        );
        let invitee = FixedBytes::<ambre_core::InviterPin>::from_array([seed; 32]);
        state.handle_sync_event(SyncEvent::InviteSent {
            id: ambre_bus::next_request(),
            document_id,
            user_id: Id::<User>::mint(),
            display_name: ambre_core::display_handle(&Id::<User>::mint()),
            inviter: pin,
            invitee,
        });
        state
            .roots(document_id, DocType::Murmure)
            .session
            .contains(&invitee)
    };
    assert!(invited(&mut state, DocType::Murmure, 6));
    assert!(!invited(&mut state, DocType::Prose, 7));
}

/// Holds `SYNC-241` on the Sync loop. A restarted worker holds no root
/// of the session. The pin the Main thread hands back from the local
/// store roots the Murmure open of its own document, and of no other.
#[test]
fn a_kept_murmure_pin_roots_its_document_alone_after_a_restart() {
    let (sink, _rx) = LogicSink::channel();
    let mut state = SyncState::new(
        sink,
        crate::http::Url::<crate::RelayHost>::new(String::new()),
    );
    let (space, other) = (Id::<Document>::mint(), Id::<Document>::mint());
    let kept = FixedBytes::<ambre_core::InviterPin>::from_array([9; 32]);
    let roots = state.roots(space, DocType::Murmure);
    assert!(roots.pin.is_none() && roots.session.is_empty());
    state.handle_command(ambre_bus::SyncCommand::PinInviter {
        document_id: space,
        inviter: kept,
    });
    assert_eq!(state.roots(space, DocType::Murmure).pin, Some(kept));
    let roots = state.roots(other, DocType::Murmure);
    assert!(roots.pin.is_none() && roots.session.is_empty());
}

/// Holds `SYNC-205` at the open. The relay builds a whole log of its own.
/// A creator whose keys it holds invites Bob. The relay wraps a key of its
/// own for him, under the anchor of its own creation. Pinned to Alice from
/// her link, the open refuses that log and opens hers. Unpinned, it refuses
/// both (`SYNC-210`).
#[test]
fn an_open_pinned_to_its_inviter_refuses_a_log_the_relay_rooted() {
    use crate::membership_log::tests::Person;
    use crate::membership_log::{Draft, LogHead, digest, sign};
    let document_id = Id::<Document>::mint();
    let bob = Person::new(0x32);
    let bob_xk = ambre_crypto::MasterSeed::from_array([0x32; 32]).derive_exchange_key();
    // The answer a creator of seed `seed` serves for Bob's open.
    let served_by = |seed: u8| {
        let creator = Person::new(seed);
        let creator_xk = ambre_crypto::MasterSeed::from_array([seed; 32]).derive_exchange_key();
        let key = DocumentKey::generate();
        let draft = |member: &Person, xk: &x25519_dalek::StaticSecret, act, role| Draft {
            document: document_id,
            member: member.id,
            member_key: member.public(),
            member_keys: crate::sharing::test_member_keys(&(crate::sharing::own_exchange_key(xk))),
            wrap: None,
            act,
            role,
            key: Some(key.id()),
        };
        let create = sign(
            draft(
                &creator,
                &creator_xk,
                ambre_protocol::MembershipAct::Create,
                Role::Owner,
            ),
            LogHead::EMPTY,
            creator.id,
            &creator.key,
        )
        .unwrap();
        let anchor = digest(&create).unwrap();
        let wrap = |holder: &x25519_dalek::StaticSecret| {
            crate::sharing::wrap_anchored_b64(
                &creator_xk,
                &crate::sharing::own_exchange_key(holder),
                document_id,
                &key,
                Some(anchor),
            )
            .unwrap()
        };
        // The invite commits to Bob's copy (`SYNC-371`).
        let bob_copy = wrap(&bob_xk);
        let invite = sign(
            Draft {
                wrap: Some(ambre_crypto::kem_wrap::wrap_digest(&bob_copy)),
                ..draft(
                    &bob,
                    &bob_xk,
                    ambre_protocol::MembershipAct::Invite,
                    Role::Editor,
                )
            },
            LogHead::EMPTY.after(anchor),
            creator.id,
            &creator.key,
        )
        .unwrap();
        let row = |who: &Person, holder: &x25519_dalek::StaticSecret| {
            let holder_pub = crate::sharing::own_exchange_key(holder);
            http::MemberEntry {
                user_id: who.id,
                signing_pub_key: http::ServedKey::of(who.public()),
                exchange_pub_key: http::ServedKey::of(holder_pub),
                doc_key_enc: if who.id == bob.id {
                    bob_copy.clone()
                } else {
                    wrap(holder)
                },
                role: Role::Editor,
                wrapper_exchange_pub_key: http::ServedKey::of(crate::sharing::own_exchange_key(
                    &creator_xk,
                )),
                wrapper_signing_pub_key: http::ServedKey::of(crate::sharing::test_signing(
                    &crate::sharing::own_exchange_key(&creator_xk),
                )),
            }
        };
        let resp = http::MembersResponse {
            members: vec![row(&creator, &creator_xk), row(&bob, &bob_xk)],
            rotation_owed: ambre_core::RotationDebt::Settled,
            log: [&create, &invite]
                .iter()
                .map(|e| membership_log::encode(e).unwrap())
                .collect(),
        };
        (resp, link_pin(&creator))
    };
    let opens = |resp: &http::MembersResponse, pin: Option<&FixedBytes<ambre_core::InviterPin>>| {
        let opened = SyncState::opened_from_members(
            resp,
            (document_id, document_id),
            &crate::sharing::OwnKeys::test(&bob_xk),
            Some(bob.id),
            &membership_log::LogRule::document(),
            &crate::key_vouch::Roots {
                pin: pin.copied(),
                session: Vec::new(),
                signer: Some(bob.public()),
                catalogue: None,
            },
            None,
        )
        .unwrap();
        SyncState::named_key_holds(document_id, &opened.doc_key, opened.named_key, &[])
            .map_err(|(cause, _)| cause)?;
        opened
            .vouch
            .check(document_id, &opened.doc_key, &[])
            .map_err(crate::key_vouch::KeyRefusal::open_failure)
    };
    let (honest, alice_pin) = served_by(0x31);
    let (forged, _) = served_by(0x66);
    // With no link, the open fails closed on either log, since Bob
    // signed no entry of it (`SYNC-210`).
    assert_eq!(opens(&forged, None), Err(OpenFailure::NeedsLink));
    assert_eq!(opens(&honest, None), Err(OpenFailure::NeedsLink));
    // Pinned, the log Alice never signed names a key no member signed
    // (`SYNC-212`).
    assert_eq!(
        opens(&forged, Some(&alice_pin)),
        Err(OpenFailure::KeyUnsigned)
    );
    assert_eq!(opens(&honest, Some(&alice_pin)), Ok(()));
}

/// A `SyncState` with one opened document, a controlled `doc_key` and a known
/// signing key, plus the drainable Logic receiver and the document's known
/// snapshot id.
pub(super) fn setup() -> (
    SyncState,
    ambre_bus::conduit::Receiver<LogicEvent>,
    Id<Document>,
    DocumentKey,
    SigningKey,
    Id<Snapshot>,
) {
    let (sink, rx) = LogicSink::channel();
    let mut state = SyncState::new(
        sink,
        crate::http::Url::<crate::RelayHost>::new(String::new()),
    );
    let document_id = Id::<Document>::mint();
    let doc_key = DocumentKey::generate();
    let signing_key = MasterSeed::generate().derive_signing_key();
    let doc_state = SyncDocumentState::new(
        document_id,
        doc_key.clone(),
        DocType::Trame,
        crate::Existence::OnRelay,
    );
    let known_snapshot = doc_state.current_snapshot_id;
    state.documents.insert(document_id, doc_state);
    state.session_nonces.insert(document_id, TEST_NONCE);
    (state, rx, document_id, doc_key, signing_key, known_snapshot)
}

/// The `n`-th number past a missing one: the relay sent 2 and later, and 1
/// never came. So an update whose parent is unknown waits.
fn past_a_hole(n: u64) -> Seq<Relay> {
    Seq::<Relay>::new(n + 1)
}

fn make_update(
    document_id: Id<Document>,
    snapshot_id: Id<Snapshot>,
    clock: Seq<DeltaAuthor>,
    payload: &[u8],
    doc_key: &DocumentKey,
    signing_key: &SigningKey,
) -> Update {
    make_update_under(
        (document_id, snapshot_id),
        (clock, ambre_protocol::LogHead::EMPTY),
        payload,
        doc_key,
        signing_key,
    )
}

/// An update as [`make_update`] builds it, that signs the log head
/// `head` beside its clock.
fn make_update_under(
    (document_id, snapshot_id): (Id<Document>, Id<Snapshot>),
    (clock, log_head): (Seq<DeltaAuthor>, ambre_protocol::LogHead),
    payload: &[u8],
    doc_key: &DocumentKey,
    signing_key: &SigningKey,
) -> Update {
    let pub_key = FixedBytes::<PublicKey>::from_array(signing_key.verifying_key().to_bytes());
    let public_data = UpdatePublicData {
        document_id,
        pub_key,
        key_id: doc_key.id(),
        snapshot_id,
        clock,
        log_head,
        log_entry: None,
    };
    let body =
        pipeline::update_body(&TEST_NONCE, None, &payload.to_vec().into()).expect("no summary");
    pipeline::seal_update(&body, public_data, doc_key, signing_key).expect("seal")
}

/// The session nonce every update of these tests carries.
pub(super) const TEST_NONCE: FixedBytes<SessionNonce> = FixedBytes::from_array([6; 16]);

/// A frame opens with the one key it names (`SYNC-045`). A previous key
/// still cached opens its own frames, and a key this client never held
/// is refused before any open is attempted.
#[test]
fn a_frame_opens_with_the_key_it_names_and_no_other() {
    let (mut state, _rx, document_id, old_key, signing_key, snapshot) = setup();
    let new_key = DocumentKey::generate();
    let stranger = DocumentKey::generate();
    let doc_state = state.documents.get_mut(&document_id).unwrap();
    doc_state.rotate_key(crate::vouched::Vouched::assumed(new_key.clone()));

    let under = |key: &DocumentKey| {
        make_update(
            document_id,
            snapshot,
            Seq::<DeltaAuthor>::new(1),
            b"d",
            key,
            &signing_key,
        )
    };
    let opened = |key: &DocumentKey| {
        doc_state
            .open_signed_update(&under(key), Seq::<Relay>::new(1))
            .unwrap()
    };
    assert_eq!(opened(&new_key).payload, b"d");
    assert_eq!(opened(&old_key).payload, b"d");
    assert_eq!(
        doc_state.key_named(old_key.id()).map(|key| key.id()),
        Some(old_key.id())
    );

    assert!(doc_state.key_named(stranger.id()).is_none());
    assert!(matches!(
        doc_state.open_update_named(&under(&stranger)),
        Err(pipeline::PipelineError::WrongKey)
    ));
}

/// A document opened twelve rotations after its snapshot, past the
/// ten-key cache, opens the snapshot and an old frame through the chain
/// the relay served. The current key stays the one the open installed
/// (`SYNC-119`, `SYNC-122`).
#[test]
fn an_open_walks_the_chain_to_a_snapshot_older_than_the_cache() {
    let (mut state, rx, doc, first, sk, _snap) = setup();
    state.documents.remove(&doc);
    let mut keys = vec![first];
    keys.extend((0..12).map(|_| DocumentKey::generate()));
    let links: Vec<_> = keys
        .windows(2)
        .map(|pair| {
            pipeline::seal_link(doc, &pair[0], &pair[1], ambre_protocol::LogHead::EMPTY, &sk)
                .unwrap()
        })
        .collect();
    let current = keys.last().unwrap().clone();
    let snapshot_id = Id::<Snapshot>::mint();
    let blob = snapshot_blob(doc, served(snapshot_id, 3), b"snap", &keys[0], &sk);
    state.handle_sync_event(SyncEvent::OpenDocumentReady {
        document_id: doc,
        doc_key: crate::vouched::Vouched::assumed(current.clone()),
        snapshot_payload: Some(started(blob, &sk)),
        snapshot_id,
        covered_seq: Seq::<Relay>::new(3),
        answer: crate::document::SnapshotAnswer::Unproven,
        held_snapshot: None,
        fallback: None,
        doc_type: DocType::Trame,
        existence: crate::Existence::OnRelay,
        signing_keys: Vec::new(),
        role: Role::Owner,
        rotation_owed: ambre_core::RotationDebt::Settled,
        links,
        writers: Default::default(),
        departed: None,
    });
    let opened = drain(&rx)
        .into_iter()
        .any(|e| matches!(e, LogicEvent::RemoteSnapshot { ref payload, .. } if payload == b"snap"));
    assert!(opened, "the snapshot opens under a key the chain recovers");

    let doc_state = &state.documents[&doc];
    let old = make_update(
        doc,
        snapshot_id,
        Seq::<DeltaAuthor>::new(1),
        b"d",
        &keys[1],
        &sk,
    );
    assert_eq!(
        doc_state
            .open_signed_update(&old, Seq::<Relay>::new(1))
            .unwrap()
            .payload,
        b"d"
    );
    assert_eq!(doc_state.doc_key.id(), current.id());
    assert!(
        doc_state.old_keys.is_empty(),
        "a recovered key is not cached"
    );
}

/// What a relay names for `snapshot_id` at the horizon `covered`.
fn served(snapshot_id: Id<Snapshot>, covered: u64) -> pipeline::ServedSnapshot {
    pipeline::ServedSnapshot {
        snapshot_id,
        covered_seq: Seq::<Relay>::new(covered),
    }
}

/// `blob` as the snapshot an open adopts whole, trusted as `author`'s.
fn started(blob: Payload<pipeline::FetchedBlob>, author: &SigningKey) -> StartBlob {
    StartBlob {
        blob,
        author: FixedBytes::from_array(author.verifying_key().to_bytes()),
        proof: None,
    }
}

/// The blob object storage holds for a snapshot of `document_id`, sealing
/// the identifier and the horizon `sealed` names.
fn snapshot_blob(
    document_id: Id<Document>,
    sealed: pipeline::ServedSnapshot,
    payload: &[u8],
    doc_key: &DocumentKey,
    signing_key: &SigningKey,
) -> Payload<pipeline::FetchedBlob> {
    snapshot_blob_folding(
        document_id,
        sealed,
        payload,
        (doc_key, signing_key),
        Vec::new(),
    )
}

/// A snapshot blob as [`snapshot_blob`] builds it, that folds the
/// deltas `folded` names, the latest clock of each author.
fn snapshot_blob_folding(
    document_id: Id<Document>,
    sealed: pipeline::ServedSnapshot,
    payload: &[u8],
    (doc_key, signing_key): (&DocumentKey, &SigningKey),
    folded: Vec<(FixedBytes<PublicKey>, Seq<DeltaAuthor>)>,
) -> Payload<pipeline::FetchedBlob> {
    let public_data = SnapshotPublicData {
        document_id,
        pub_key: FixedBytes::<PublicKey>::from_array(signing_key.verifying_key().to_bytes()),
        key_id: doc_key.id(),
        snapshot_id: sealed.snapshot_id,
        covered_seq: sealed.covered_seq,
        parent_snapshot_proof: None,
        parent_snapshot_update_clocks: folded,
    };
    let snapshot = pipeline::seal_snapshot(
        &ambre_core::Payload::new(payload.to_vec()),
        public_data,
        doc_key,
        signing_key,
    )
    .expect("seal");
    Payload::<pipeline::FetchedBlob>::new(postcard::to_allocvec(&snapshot).expect("encode"))
}

pub(super) fn drain(rx: &ambre_bus::conduit::Receiver<LogicEvent>) -> Vec<LogicEvent> {
    rx.try_iter().collect()
}

#[test]
fn update_with_known_snapshot_delivered_immediately() {
    let (mut state, rx, doc, key, sk, snap) = setup();
    let update = make_update(doc, snap, Seq::<DeltaAuthor>::new(1), b"hello", &key, &sk);

    state.receive_update(Seq::<Relay>::new(1), update);

    let events = drain(&rx);
    assert_eq!(events.len(), 1);
    match &events[0] {
        LogicEvent::RemoteUpdate { document_id, delta } => {
            assert_eq!(*document_id, doc);
            assert_eq!(delta.payload, b"hello");
        }
        other => panic!("expected RemoteUpdate, got {other:?}"),
    }
    assert_eq!(state.documents[&doc].quarantine_len().get(), 0);
}

/// Holds `SYNC-144`: an opened update hands the Logic thread the summary
/// its body carried, beside the delta. One with none hands none.
#[test]
fn an_opened_update_hands_logic_its_summary_beside_the_delta() {
    use ambre_core::activity::{ActivityKind, ActivitySummary};
    let (mut state, rx, doc, key, sk, snap) = setup();
    let summary = ActivitySummary {
        kind: ActivityKind::Reaction,
        mentions: Vec::new(),
        mentions_all: ambre_bus::MentionScope::All,
        anchor: None,
        call: None,
    };
    let public_data = UpdatePublicData {
        document_id: doc,
        pub_key: FixedBytes::<PublicKey>::from_array(sk.verifying_key().to_bytes()),
        key_id: key.id(),
        snapshot_id: snap,
        clock: Seq::<DeltaAuthor>::new(1),
        log_head: ambre_protocol::LogHead::EMPTY,
        log_entry: None,
    };
    let body = pipeline::update_body(&TEST_NONCE, Some(&summary), &b"liked".to_vec().into())
        .expect("bounds");
    let sealed = pipeline::seal_update(&body, public_data, &key, &sk).expect("seal");
    state.receive_update(Seq::<Relay>::new(1), sealed);
    state.receive_update(
        Seq::<Relay>::new(2),
        make_update(doc, snap, Seq::<DeltaAuthor>::new(2), b"plain", &key, &sk),
    );
    let handed: Vec<_> = drain(&rx)
        .into_iter()
        .filter_map(|e| match e {
            LogicEvent::RemoteUpdate { delta, .. } => {
                Some((delta.payload.into_bytes(), delta.summary))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        handed,
        vec![
            (b"liked".to_vec(), Some(summary.into())),
            (b"plain".to_vec(), None)
        ]
    );
}

/// An opened update reaches the Logic thread with the nonce its body
/// carried and the PeerID its signer and that nonce derive. It also names
/// the member the directory holds for its signer (`SYNC-114`, `AUTHOR-013`). A signer the
/// directory does not name resolves to no member.
#[test]
fn an_opened_update_reaches_logic_with_its_nonce_its_peer_and_its_signer() {
    let (mut state, rx, doc, key, sk, snap) = setup();
    let alice = Id::<User>::mint();
    let signer = FixedBytes::<PublicKey>::from_array(sk.verifying_key().to_bytes());
    state
        .documents
        .get_mut(&doc)
        .unwrap()
        .set_signing_keys([(signer, alice)]);
    state.receive_update(
        Seq::<Relay>::new(1),
        make_update(doc, snap, Seq::<DeltaAuthor>::new(1), b"hello", &key, &sk),
    );
    let stranger = MasterSeed::generate().derive_signing_key();
    state.receive_update(
        Seq::<Relay>::new(2),
        make_update(
            doc,
            snap,
            Seq::<DeltaAuthor>::new(1),
            b"hi",
            &key,
            &stranger,
        ),
    );

    let deltas: Vec<SignedDelta> = drain(&rx)
        .into_iter()
        .map(|e| match e {
            LogicEvent::RemoteUpdate { delta, .. } => delta,
            other => panic!("expected RemoteUpdate, got {other:?}"),
        })
        .collect();
    let expected = SignedDelta {
        seq: ambre_bus::Seq::<ambre_bus::Relay>::new(1),
        payload: b"hello".to_vec().into(),
        nonce: TEST_NONCE,
        peer: ambre_crypto::peer::derive_peer_id(&signer, &TEST_NONCE),
        user: Some(alice),
        summary: None,
    };
    assert_eq!(deltas.first(), Some(&expected));
    let unknown = deltas.get(1).unwrap();
    assert_eq!(unknown.user, None);
    assert_eq!(
        unknown.peer,
        ambre_crypto::peer::derive_peer_id(
            &FixedBytes::<PublicKey>::from_array(stranger.verifying_key().to_bytes()),
            &TEST_NONCE
        )
    );
}

/// Each open of a document draws a new PeerID (`AUTHOR-002`). A second
/// open of a document still open keeps the one its operations derive.
#[test]
fn each_open_draws_a_new_peer_and_a_repeated_open_keeps_it() {
    let (mut state, rx, doc, _key, sk, _snap) = setup();
    state.session_nonces.clear();
    state.signing_key = Some(sk);
    state.user_id = Some(Id::<User>::mint());
    let issue = |state: &mut SyncState| {
        state.issue_session_identity(doc);
        drain(&rx)
            .into_iter()
            .find_map(|e| match e {
                LogicEvent::SessionIdentity { peer, .. } => Some(peer),
                _ => None,
            })
            .unwrap()
    };
    let first = issue(&mut state);
    assert_eq!(issue(&mut state), first);
    state.handle_close_document(doc);
    assert_ne!(issue(&mut state), first);
}

/// An update whose body is too short for the nonce and the marker is
/// dropped with a warning, and nothing reaches the document.
#[test]
fn an_update_too_short_for_its_parts_is_dropped() {
    let (mut state, rx, doc, key, sk, snap) = setup();
    let public_data = UpdatePublicData {
        document_id: doc,
        pub_key: FixedBytes::<PublicKey>::from_array(sk.verifying_key().to_bytes()),
        key_id: key.id(),
        snapshot_id: snap,
        clock: Seq::<DeltaAuthor>::new(1),
        log_head: ambre_protocol::LogHead::EMPTY,
        log_entry: None,
    };
    let short = UpdateFrame::from_bytes(vec![6; 16]);
    let short = pipeline::seal_update(&short, public_data, &key, &sk).unwrap();
    state.receive_update(Seq::<Relay>::new(1), short);
    let events = drain(&rx);
    assert!(matches!(
        events.as_slice(),
        [LogicEvent::SyncWarning {
            code: SyncWarningCode::DecryptFailed,
            ..
        }]
    ));
}

/// `SYNC-279`, audit `W208`: a 404 opens a document local-only only when
/// no invite link pinned its inviter.
#[test]
fn a_pinned_document_never_opens_local_on_a_404() {
    use crate::LogWalk::{Never, Walked};
    let pinned = crate::key_vouch::Roots {
        pin: Some(FixedBytes::from_array([3; 32])),
        ..Default::default()
    };
    assert_eq!(
        absence(DocType::Prose, &crate::key_vouch::Roots::default(), Never),
        Absence::OpensLocal
    );
    for walked in [Never, Walked] {
        assert_eq!(
            absence(DocType::Prose, &pinned, walked),
            Absence::Fails(OpenFailure::KeyNotReceived)
        );
    }
}

/// `SYNC-381`: a 404 fails the open as an erasure once this device walked the
/// log of the document. No unsent edit then creates it again. The settings
/// and the documents of a channel keep their own path.
#[test]
fn an_erased_document_never_opens_local() {
    let roots = crate::key_vouch::Roots::default();
    let erased = Absence::Fails(OpenFailure::Refused {
        code: Some(ambre_core::RefusalCode::NotFound),
    });
    for (doc_type, expected) in [
        (DocType::Prose, erased.clone()),
        (DocType::Trame, erased.clone()),
        (DocType::Toile, erased),
        (DocType::Murmure, Absence::OpensLocal),
        (DocType::Settings, Absence::OpensLocal),
    ] {
        assert_eq!(
            absence(doc_type, &roots, crate::LogWalk::Walked),
            expected,
            "{doc_type:?}"
        );
    }
}

/// `SYNC-387`: the relay's word on the trash drops the session and reaches
/// Logic, for a document held here and for one the home alone lists. The word
/// of a restore reaches it too.
#[test]
fn the_word_of_the_trash_drops_the_session_and_reaches_logic() {
    use ambre_bus::TrashState;
    let (mut state, rx, doc, ..) = setup();
    state.issue_session_identity(doc);
    drain(&rx);
    for (held, state_said) in [
        (doc, TrashState::InTrash),
        (Id::<Document>::mint(), TrashState::InTrash),
        (doc, TrashState::Restored),
    ] {
        state.handle_ws_message(match state_said {
            TrashState::Restored => WsServerMsg::DocumentRestored { document_id: held },
            _ => WsServerMsg::Error {
                document_id: Some(held),
                code: ambre_core::RefusalCode::InTrash,
            },
        });
        assert!(!state.documents.contains_key(&held));
        assert!(!state.session_nonces.contains_key(&held));
        let events = drain(&rx);
        assert!(
            matches!(
                events.as_slice(),
                [LogicEvent::DocumentTrash { document_id, state }]
                    if *document_id == held && *state == state_said
            ),
            "{events:?}"
        );
    }
}

/// Audit `W207`: a frame that names this client's key moves the clock
/// only under a signature that verifies. The relay can forge the rest.
#[test]
fn an_echo_moves_the_clock_only_under_its_signature() {
    let (mut state, _rx, doc, key, sk, snap) = setup();
    state.signing_key = Some(sk.clone());
    let mut forged = make_update(doc, snap, Seq::<DeltaAuthor>::new(40), b"x", &key, &sk);
    forged.signature = FixedBytes::from_array([0; 64]);
    state.receive_update(Seq::<Relay>::new(1), forged);
    assert_eq!(state.documents[&doc].local_clock.get(), 0, "a forged echo");
    let echo = make_update(doc, snap, Seq::<DeltaAuthor>::new(7), b"x", &key, &sk);
    state.receive_update(Seq::<Relay>::new(2), echo);
    assert_eq!(state.documents[&doc].local_clock.get(), 7, "a signed echo");
}

#[test]
fn update_with_unknown_snapshot_quarantined() {
    let (mut state, rx, doc, key, sk, _snap) = setup();
    let unknown = Id::<Snapshot>::mint();
    let update = make_update(
        doc,
        unknown,
        Seq::<DeltaAuthor>::new(1),
        b"later",
        &key,
        &sk,
    );

    state.receive_update(past_a_hole(1), update);

    assert!(drain(&rx).is_empty(), "nothing should be delivered yet");
    assert_eq!(state.documents[&doc].quarantine_len().get(), 1);
}

#[test]
fn quarantine_released_in_clock_order() {
    let (mut state, rx, doc, key, sk, _snap) = setup();
    let parent = Id::<Snapshot>::mint();
    // Arrive out of clock order: clock 5 then clock 2.
    state.receive_update(
        past_a_hole(1),
        make_update(doc, parent, Seq::<DeltaAuthor>::new(5), b"five", &key, &sk),
    );
    state.receive_update(
        past_a_hole(2),
        make_update(doc, parent, Seq::<DeltaAuthor>::new(2), b"two", &key, &sk),
    );
    assert!(drain(&rx).is_empty());
    assert_eq!(state.documents[&doc].quarantine_len().get(), 2);

    state.snapshot_known(doc, parent);

    let payloads: Vec<Vec<u8>> = drain(&rx)
        .into_iter()
        .map(|e| match e {
            LogicEvent::RemoteUpdate { delta, .. } => delta.payload.into_bytes(),
            other => panic!("expected RemoteUpdate, got {other:?}"),
        })
        .collect();
    assert_eq!(payloads, vec![b"two".to_vec(), b"five".to_vec()]);
    assert_eq!(state.documents[&doc].quarantine_len().get(), 0);
}

/// A Murmure document takes the quarantine and the delta order of the
/// document plane (the Murmure segments spec).
#[test]
fn a_murmure_document_takes_the_quarantine_and_the_delta_order() {
    let (mut state, rx, _doc, key, sk, _snap) = setup();
    let doc = Id::<Document>::mint();
    state.documents.insert(
        doc,
        SyncDocumentState::new(
            doc,
            key.clone(),
            DocType::Murmure,
            crate::Existence::OnRelay,
        ),
    );
    let parent = Id::<Snapshot>::mint();
    state.receive_update(
        past_a_hole(1),
        make_update(doc, parent, Seq::<DeltaAuthor>::new(5), b"five", &key, &sk),
    );
    state.receive_update(
        past_a_hole(2),
        make_update(doc, parent, Seq::<DeltaAuthor>::new(2), b"two", &key, &sk),
    );
    assert!(drain(&rx).is_empty(), "an unknown parent holds both");
    assert_eq!(state.documents[&doc].quarantine_len().get(), 2);

    state.snapshot_known(doc, parent);
    let payloads: Vec<Vec<u8>> = drain(&rx)
        .into_iter()
        .filter_map(|e| match e {
            LogicEvent::RemoteUpdate { delta, .. } => Some(delta.payload.into_bytes()),
            _ => None,
        })
        .collect();
    assert_eq!(payloads, vec![b"two".to_vec(), b"five".to_vec()]);
    assert_eq!(state.documents[&doc].quarantine_len().get(), 0);
}

#[test]
fn quarantine_overflow_drops_oldest_and_warns() {
    let (mut state, rx, doc, key, sk, _snap) = setup();
    let parent = Id::<Snapshot>::mint();
    for clock in 1..=(QUARANTINE_LIMIT as u64) {
        state.receive_update(
            past_a_hole(clock),
            make_update(doc, parent, Seq::<DeltaAuthor>::new(clock), b"x", &key, &sk),
        );
    }

    let warnings = drain(&rx)
        .into_iter()
        .filter(|e| matches!(e, LogicEvent::SyncWarning { code, .. } if *code == SyncWarningCode::QuarantineOverflow))
        .count();
    assert_eq!(warnings, 1, "exactly one overflow warning at the hard cap");
    assert_eq!(
        state.documents[&doc].quarantine_len().get() as usize,
        QUARANTINE_LIMIT - 1
    );
}

/// `SYNC-276`, audit `W206`: the quarantine is bounded in bytes too.
/// Three updates of 12 MiB pass the cap of 32 MiB, far under the count
/// cap. The oldest is dropped, and one warning is raised.
#[test]
fn a_quarantine_past_its_bytes_drops_the_oldest() {
    let (mut state, rx, doc, key, sk, _snap) = setup();
    let parent = Id::<Snapshot>::mint();
    for clock in 1..=3u64 {
        let mut update = make_update(doc, parent, Seq::<DeltaAuthor>::new(clock), b"x", &key, &sk);
        update.ciphertext = Payload::new(vec![0; 12 * 1024 * 1024]);
        state.receive_update(past_a_hole(clock), update);
    }
    let warnings = drain(&rx)
        .into_iter()
        .filter(|e| matches!(e, LogicEvent::SyncWarning { code, .. } if *code == SyncWarningCode::QuarantineOverflow))
        .count();
    assert_eq!(warnings, 1);
    let held: std::collections::BTreeSet<u64> = state.documents[&doc]
        .quarantine
        .values()
        .flatten()
        .map(|(_, u)| u.public_data.clock.get())
        .collect();
    assert_eq!(held, std::collections::BTreeSet::from([2, 3]));
}

/// `SYNC-276`: a quarantine at its cap of 32 MiB fits. Two updates of
/// 16 MiB stay with no warning, and one byte more drops the oldest.
#[test]
fn a_quarantine_at_its_bytes_keeps_every_entry() {
    let (mut state, rx, doc, key, sk, _snap) = setup();
    let parent = Id::<Snapshot>::mint();
    let mut receive = |clock: u64, bytes: usize| {
        let mut update = make_update(doc, parent, Seq::<DeltaAuthor>::new(clock), b"x", &key, &sk);
        update.ciphertext = Payload::new(vec![0; bytes]);
        state.receive_update(past_a_hole(clock), update);
    };
    receive(1, 16 * 1024 * 1024);
    receive(2, 16 * 1024 * 1024);
    let overflows = |rx: &_| {
        drain(rx)
            .into_iter()
            .filter(|e| matches!(e, LogicEvent::SyncWarning { code, .. } if *code == SyncWarningCode::QuarantineOverflow))
            .count()
    };
    assert_eq!(overflows(&rx), 0, "the cap itself fits");
    receive(3, 1);
    assert_eq!(overflows(&rx), 1);
    let held: std::collections::BTreeSet<u64> = state.documents[&doc]
        .quarantine
        .values()
        .flatten()
        .map(|(_, u)| u.public_data.clock.get())
        .collect();
    assert_eq!(held, std::collections::BTreeSet::from([2, 3]));
}

/// `SYNC-310`: the deltas held for a listing, and those a listing
/// refused, keep the byte cap of the quarantine. Three of 12 MiB pass
/// 32 MiB under the count cap: the oldest leaves, and one warning is
/// raised.
#[test]
fn a_hold_past_its_bytes_drops_the_oldest() {
    let (mut state, rx, doc, key, sk, snap) = setup();
    let big = |clock: u64| {
        let mut update = make_update(doc, snap, Seq::<DeltaAuthor>::new(clock), b"x", &key, &sk);
        update.ciphertext = Payload::new(vec![0; 12 * 1024 * 1024]);
        (Seq::<Relay>::new(clock), update)
    };
    state.hold_unvouched(doc, (1..=3).map(big));
    let held: Vec<u64> = state.documents[&doc]
        .unvouched
        .iter()
        .map(|held| held.seq.get())
        .collect();
    assert_eq!(held, [2, 3]);
    let warnings = drain(&rx)
        .into_iter()
        .filter(|e| matches!(e, LogicEvent::SyncWarning { code, .. } if *code == SyncWarningCode::WriterRefused))
        .count();
    assert_eq!(warnings, 1);

    // The refused hold goes through the same trim.
    let seen = ambre_core::Seq::nth(1);
    let mut refused: Vec<crate::Unvouched> = (4..=6)
        .map(big)
        .map(|(seq, update)| crate::Unvouched { seen, seq, update })
        .collect();
    assert_eq!(crate::trim_held(&mut refused).get(), 1);
    assert_eq!(
        refused
            .iter()
            .map(|held| held.seq.get())
            .collect::<Vec<_>>(),
        [5, 6]
    );
    assert!(
        crate::trim_held(&mut refused).is_zero(),
        "a hold that fits loses nothing"
    );
}

/// `SYNC-007`: the overflow drops the update with the lowest clock, across
/// every parent it waits on. That update arrives neither first nor last,
/// so dropping by arrival at either end fails.
#[test]
fn a_quarantine_overflow_drops_the_lowest_clock() {
    let (mut state, _rx, doc, key, sk, _snap) = setup();
    let parents = [Id::<Snapshot>::mint(), Id::<Snapshot>::mint()];
    // Clock 2 first, clock 1 second, then 3 up to the cap, alternating
    // between the two parents.
    let clocks = [2, 1].into_iter().chain(3..=(QUARANTINE_LIMIT as u64));
    for (i, clock) in clocks.enumerate() {
        let parent = parents[i % 2];
        state.receive_update(
            past_a_hole(i as u64 + 1),
            make_update(doc, parent, Seq::<DeltaAuthor>::new(clock), b"x", &key, &sk),
        );
    }
    let held: std::collections::BTreeSet<u64> = state.documents[&doc]
        .quarantine
        .values()
        .flatten()
        .map(|(_, u)| u.public_data.clock.get())
        .collect();
    assert_eq!(held.len(), QUARANTINE_LIMIT - 1);
    assert!(!held.contains(&1), "the lowest clock left");
    assert!(held.contains(&2) && held.contains(&(QUARANTINE_LIMIT as u64)));
}

// -- Snapshot lifecycle (upload adoption + cold-start seq gating) ----------

/// Drain the WsClientMsg this state sent to its mock WS, decoded.
fn drain_ws(
    rx: &ambre_bus::conduit::Receiver<Payload<ambre_protocol::WireFrame>>,
) -> Vec<WsClientMsg> {
    rx.try_iter()
        .filter_map(|wire| ambre_protocol::ws::decode_client_msg(&wire).ok())
        .collect()
}

/// An edit buffered before the session waits, for a relay document, until
/// the replay brought its clock up: the open sends nothing of it.
#[test]
fn an_edit_buffered_before_the_session_waits_for_the_replay() {
    let (mut state, _rx, doc, key, sk, _snap) = setup();
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    state.handle_send_update(doc, b"early".to_vec());
    state.signing_key = Some(sk);
    state.handle_sync_event(SyncEvent::OpenDocumentReady {
        document_id: doc,
        doc_key: crate::vouched::Vouched::assumed(key),
        snapshot_payload: None,
        snapshot_id: Id::<Snapshot>::mint(),
        covered_seq: Seq::<Relay>::new(0),
        answer: crate::document::SnapshotAnswer::Unproven,
        held_snapshot: None,
        fallback: None,
        doc_type: DocType::Trame,
        existence: crate::Existence::OnRelay,
        signing_keys: Vec::new(),
        role: Role::Owner,
        rotation_owed: ambre_core::RotationDebt::Settled,
        links: Vec::new(),
        writers: Default::default(),
        departed: None,
    });
    assert!(
        !drain_ws(&ws_rx)
            .iter()
            .any(|m| matches!(m, WsClientMsg::Update(_))),
        "the edit left before the replay"
    );
    assert_eq!(state.pending_pre_session_updates.len(), 1);
}

/// The answer of an open of `document_id` labelled `doc_type`, which
/// installs `doc_key`.
fn ready(document_id: Id<Document>, doc_key: DocumentKey, doc_type: DocType) -> SyncEvent {
    SyncEvent::OpenDocumentReady {
        document_id,
        doc_key: crate::vouched::Vouched::assumed(doc_key),
        snapshot_payload: None,
        snapshot_id: Id::<Snapshot>::genesis(document_id),
        covered_seq: Seq::<Relay>::ZERO,
        answer: crate::document::SnapshotAnswer::Unproven,
        held_snapshot: None,
        fallback: None,
        doc_type,
        existence: crate::Existence::OnRelay,
        signing_keys: Vec::new(),
        role: Role::Owner,
        rotation_owed: ambre_core::RotationDebt::Settled,
        links: Vec::new(),
        writers: Default::default(),
        departed: None,
    }
}

/// Holds `SYNC-408`. Logic hears that the relay holds nothing of a document
/// when the relay said so twice: no snapshot, then an empty replay. An answer
/// that never came, or a delta this client refuses, is not nothing. A later
/// empty replay says nothing either.
#[test]
fn a_document_the_relay_holds_nothing_of_is_told_blank_once() {
    use crate::document::SnapshotAnswer::{Absent, Unproven};
    for (said, refused, blank) in [(Absent, false, 1), (Unproven, false, 0), (Absent, true, 0)] {
        let (mut state, rx, doc, key, sk, snap) = setup();
        let (ws_tx, _ws_rx) = ambre_bus::conduit::unbounded();
        state.set_mock_ws(ws_tx);
        let mut event = ready(doc, key, DocType::Murmure);
        if let SyncEvent::OpenDocumentReady { answer, .. } = &mut event {
            *answer = said;
        }
        state.handle_sync_event(event);
        let updates = if refused {
            let other = DocumentKey::generate();
            let update = make_update(doc, snap, Seq::<DeltaAuthor>::new(1), b"x", &other, &sk);
            vec![ambre_protocol::SeqUpdate {
                seq: Seq::<Relay>::new(1),
                update,
            }]
        } else {
            Vec::new()
        };
        for updates in [updates, Vec::new()] {
            state.handle_ws_message(WsServerMsg::MissingUpdates {
                document_id: doc,
                updates,
            });
        }
        let told: Vec<bool> = drain(&rx)
            .iter()
            .filter_map(|event| match event {
                LogicEvent::DocumentBlank { .. } => Some(true),
                LogicEvent::DocumentReady { .. } => Some(false),
                _ => None,
            })
            .collect();
        assert_eq!(
            told.iter().filter(|b| **b).count(),
            blank,
            "{said:?} {refused}"
        );
        assert_eq!(told.last(), Some(&false), "the ready comes last");
    }
}

/// Holds `SYNC-260`. The relay lists a Toile document as a channel, so
/// an open labels it Murmure and checks the key against a channel. The
/// open the Toile view made keeps the document and its key, and the
/// Murmure open installs nothing, as a command or as an answer. A
/// document no other open named still opens as Murmure.
#[test]
fn a_document_relabelled_murmure_keeps_the_key_its_own_open_installed() {
    let (sink, _rx) = LogicSink::channel();
    let mut state = SyncState::new(
        sink,
        crate::http::Url::<crate::RelayHost>::new(String::new()),
    );
    let toile = Id::<Document>::mint();
    state.handle_open_document(toile, DocType::Toile);
    let checked = state.documents[&toile].doc_key.id();

    let forged = DocumentKey::generate();
    state.handle_open_document(toile, DocType::Murmure);
    state.handle_sync_event(ready(toile, forged.clone(), DocType::Murmure));
    let held = &state.documents[&toile];
    assert_eq!(held.doc_type, DocType::Toile);
    assert_eq!(
        held.doc_key.id(),
        checked,
        "the Murmure label replaced the key"
    );

    let channel = Id::<Document>::mint();
    state.handle_sync_event(ready(channel, forged.clone(), DocType::Murmure));
    assert_eq!(state.documents[&channel].doc_key.id(), forged.id());
}

/// Holds `SYNC-260` from the other side: the refusal of a Murmure open
/// binds to a document another open typed. A channel no other open
/// named opens as Murmure.
#[test]
fn a_channel_no_other_open_named_opens_as_murmure() {
    let (sink, _rx) = LogicSink::channel();
    let mut state = SyncState::new(
        sink,
        crate::http::Url::<crate::RelayHost>::new(String::new()),
    );
    let channel = Id::<Document>::mint();
    state.handle_open_document(channel, DocType::Murmure);
    assert_eq!(
        state.documents.get(&channel).map(|doc| doc.doc_type),
        Some(DocType::Murmure)
    );
}

/// Holds `SYNC-260` in the other order. A Murmure open installed a key
/// first, then the Toile view opens the same document. The key the
/// Murmure open installed is gone before the Toile open answers, and a
/// late Murmure answer installs nothing.
#[test]
fn an_open_under_another_type_drops_the_key_a_murmure_open_installed() {
    let (sink, _rx) = LogicSink::channel();
    let mut state = SyncState::new(
        sink,
        crate::http::Url::<crate::RelayHost>::new(String::new()),
    );
    let doc = Id::<Document>::mint();
    let forged = DocumentKey::generate();
    state.handle_sync_event(ready(doc, forged.clone(), DocType::Murmure));
    assert_eq!(state.documents[&doc].doc_key.id(), forged.id());

    // The Toile open waits for the session, as it waits for the relay.
    let (event_tx, _events) = ambre_bus::conduit::unbounded();
    state.set_event_tx(event_tx);
    state.handle_open_document(doc, DocType::Toile);
    assert!(
        !state.documents.contains_key(&doc),
        "the unchecked key outlived the open of the Toile view"
    );

    state.handle_sync_event(ready(doc, forged.clone(), DocType::Murmure));
    assert!(!state.documents.contains_key(&doc));
}

/// A downloaded snapshot covering up to seq N must make the post-open
/// `RequestMissing` start AFTER N. Only the deltas the snapshot does not
/// already contain are replayed, not the whole history since genesis.
#[test]
fn open_document_ready_gates_request_missing_on_covered_seq() {
    let (mut state, _rx, doc, key, _sk, _snap) = setup();
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    let snapshot_id = Id::<Snapshot>::mint();

    let blob = snapshot_blob(doc, served(snapshot_id, 1500), b"snap", &key, &_sk);
    state.handle_sync_event(SyncEvent::OpenDocumentReady {
        document_id: doc,
        doc_key: crate::vouched::Vouched::assumed(key),
        snapshot_payload: Some(started(blob, &_sk)),
        snapshot_id,
        covered_seq: Seq::<Relay>::new(1500),
        answer: crate::document::SnapshotAnswer::Unproven,
        held_snapshot: None,
        fallback: None,
        doc_type: DocType::Trame,
        existence: crate::Existence::OnRelay,
        signing_keys: Vec::new(),
        role: Role::Owner,
        rotation_owed: ambre_core::RotationDebt::Settled,
        links: Vec::new(),
        writers: Default::default(),
        departed: None,
    });

    // The replay cursor advanced to the snapshot's covered seq.
    assert_eq!(state.documents[&doc].last_seq, Seq::<Relay>::new(1500));
    // The downloaded snapshot id is registered as a known parent.
    assert!(state.documents[&doc].known_snapshots.contains(&snapshot_id));

    let msgs = drain_ws(&ws_rx);
    let after = msgs.iter().find_map(|m| match m {
        WsClientMsg::RequestMissing { after_seq, .. } => Some(*after_seq),
        _ => None,
    });
    assert_eq!(
        after,
        Some(Seq::<Relay>::new(1500)),
        "RequestMissing must skip the history folded into the snapshot"
    );
}

/// With no snapshot to download (`covered_seq == 0`), the open still requests
/// the full history from seq 0 -- the prior, replay-everything behavior.
#[test]
fn open_document_ready_without_snapshot_requests_full_history() {
    let (mut state, _rx, doc, key, _sk, _snap) = setup();
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);

    state.handle_sync_event(SyncEvent::OpenDocumentReady {
        document_id: doc,
        doc_key: crate::vouched::Vouched::assumed(key),
        snapshot_payload: None,
        snapshot_id: Id::<Snapshot>::genesis(doc),
        covered_seq: Seq::<Relay>::new(0),
        answer: crate::document::SnapshotAnswer::Unproven,
        held_snapshot: None,
        fallback: None,
        doc_type: DocType::Trame,
        existence: crate::Existence::OnRelay,
        signing_keys: Vec::new(),
        role: Role::Owner,
        rotation_owed: ambre_core::RotationDebt::Settled,
        links: Vec::new(),
        writers: Default::default(),
        departed: None,
    });

    assert_eq!(state.documents[&doc].last_seq, Seq::<Relay>::new(0));
    let msgs = drain_ws(&ws_rx);
    let after = msgs.iter().find_map(|m| match m {
        WsClientMsg::RequestMissing { after_seq, .. } => Some(*after_seq),
        _ => None,
    });
    assert_eq!(after, Some(Seq::<Relay>::new(0)));
}

/// Count of `DocumentReady` events for `doc` in a drained event list.
fn ready_count(events: &[LogicEvent], doc: Id<Document>) -> usize {
    events
        .iter()
        .filter(
            |e| matches!(e, LogicEvent::DocumentReady { document_id, .. } if *document_id == doc),
        )
        .count()
}

/// A departure is attributed by the member directory, exactly like a cursor
/// (`PRESENCE-014`). The relay names the key, and the key resolves to the
/// `Id<User>` the view keys presence by. A key nobody knows is dropped rather
/// than attributed to a guess -- the peer then ages out of the live set.
#[test]
fn peer_left_resolves_the_key_the_relay_named() {
    let (mut state, rx, doc, _key, signing_key, _snap) = setup();
    let pub_key = FixedBytes::<PublicKey>::from_array(signing_key.verifying_key().to_bytes());
    let alice = Id::<User>::mint();
    state
        .documents
        .get_mut(&doc)
        .expect("document")
        .signing_keys
        .insert(pub_key, alice);

    state.handle_ws_message(WsServerMsg::PeerLeft {
        document_id: doc,
        pub_key,
    });
    let events = drain(&rx);
    assert!(
        events.iter().any(|e| matches!(
            e,
            LogicEvent::PeerLeft { document_id, user_id }
                if *document_id == doc && *user_id == alice
        )),
        "the departure names the resolved user: {events:?}"
    );

    // A key the member directory does not carry is dropped in silence.
    let stranger = FixedBytes::<PublicKey>::from_array([7u8; 32]);
    state.handle_ws_message(WsServerMsg::PeerLeft {
        document_id: doc,
        pub_key: stranger,
    });
    assert!(
        !drain(&rx)
            .iter()
            .any(|e| matches!(e, LogicEvent::PeerLeft { .. })),
        "an unattributable departure is dropped"
    );
}

/// A dropped snapshot leaves one line in the console, which names no member
/// and no document. Each member but the author finalizes the segment again
/// when the relay asks. The host alone captures the lines.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_dropped_snapshot_leaves_one_line_that_names_nobody() {
    let (mut state, rx, doc, _key, signing_key, snapshot) = setup();
    let author = FixedBytes::<PublicKey>::from_array(signing_key.verifying_key().to_bytes());
    let reporter = FixedBytes::<PublicKey>::from_array([7u8; 32]);
    let dropped = |state: &mut SyncState| {
        state.handle_ws_message(WsServerMsg::SnapshotDropped {
            document_id: doc,
            snapshot_id: snapshot,
            author,
            reporter,
            after: ambre_core::AfterDrop::Refinalize,
        });
    };
    let lines = crate::log::tests::lines_of(|| dropped(&mut state));
    let [(tracing::Level::WARN, line)] = lines.as_slice() else {
        panic!("one line, got {lines:?}");
    };
    assert!(
        line.ends_with(": Sync: a member refused a saved copy, and the relay dropped it"),
        "{line}"
    );
    assert!(
        drain(&rx).iter().any(|e| matches!(
            e,
            LogicEvent::SnapshotDropped { document_id, after: ambre_core::AfterDrop::Refinalize }
                if *document_id == doc
        )),
        "this member finalizes again"
    );
    state.signing_key = Some(signing_key);
    dropped(&mut state);
    assert!(
        drain(&rx).iter().any(|e| matches!(
            e,
            LogicEvent::SnapshotDropped {
                after: ambre_core::AfterDrop::Keep,
                ..
            }
        )),
        "the author leaves the segment to another member"
    );
}

/// The rows a `MembersChanged` event hands Logic, if one was sent.
fn rows_handed(events: &[LogicEvent]) -> Option<Vec<Id<User>>> {
    events.iter().find_map(|e| match e {
        LogicEvent::MembersChanged { members, .. } => {
            Some(members.iter().map(|m| m.user_id).collect())
        }
        _ => None,
    })
}

fn listed(user_id: Id<User>) -> MemberInfo {
    MemberInfo {
        user_id,
        display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse("Carol").unwrap(),
        email: "carol@example.org".into(),
        role: Role::Editor,
        standing: ambre_bus::MemberStanding::Verified,
        consent: ambre_bus::Consent::Accepted,
        avatar: None,
    }
}

/// Holds `SYNC-151`: the relay's word that the members changed costs one
/// listing. Its answer reaches Logic with the rows, so a view asks for
/// nothing more. A crossed older answer hands nothing on, and a document
/// not open here lists nothing.
#[test]
fn a_change_of_members_costs_one_listing_whose_rows_reach_logic() {
    let (mut state, rx, doc, _key, _signing_key, _snap) = setup();
    state.handle_ws_message(WsServerMsg::MembersChanged { document_id: doc });
    assert_eq!(
        state.documents[&doc].directory_asked.latest(),
        ambre_core::Seq::nth(1),
        "one listing"
    );
    assert_eq!(rows_handed(&drain(&rx)), None, "nothing before the answer");

    let carol = Id::<User>::mint();
    state.handle_sync_event(SyncEvent::DocumentMembersReady {
        id: None,
        asked: ambre_core::Seq::nth(1),
        document_id: doc,
        word: Default::default(),
        rotation_owed: ambre_core::RotationDebt::Settled,
        members: vec![listed(carol)],
        signing_keys: vec![(FixedBytes::<PublicKey>::from_array([2u8; 32]), carol)],
        heads: Default::default(),
        writers: Default::default(),
        departed: None,
        revoked: None,
        root: Default::default(),
    });
    let events = drain(&rx);
    assert_eq!(
        rows_handed(&events),
        Some(vec![carol]),
        "the rows reach Logic"
    );
    assert!(!events.iter().any(|e| matches!(e, LogicEvent::Rest { .. })));

    state.handle_sync_event(SyncEvent::DocumentMembersReady {
        id: None,
        asked: ambre_core::Seq::nth(1),
        document_id: doc,
        word: Default::default(),
        rotation_owed: ambre_core::RotationDebt::Settled,
        members: Vec::new(),
        signing_keys: Vec::new(),
        heads: Default::default(),
        writers: Default::default(),
        departed: None,
        revoked: None,
        root: Default::default(),
    });
    assert_eq!(
        rows_handed(&drain(&rx)),
        None,
        "a crossed answer hands nothing"
    );

    let elsewhere = Id::<Document>::mint();
    state.handle_ws_message(WsServerMsg::MembersChanged {
        document_id: elsewhere,
    });
    assert_eq!(
        state.documents[&doc].directory_asked.latest(),
        ambre_core::Seq::nth(1)
    );
    assert_eq!(rows_handed(&drain(&rx)), None, "a document not open here");
}

/// Closing a document ends its session here. Its state goes, with the
/// document key and every older key, so nothing of it is read again.
#[test]
fn closing_a_document_forgets_its_keys() {
    let (mut state, _rx, doc, _key, _signing_key, _snap) = setup();
    state.handle_close_document(doc);
    assert!(!state.documents.contains_key(&doc));
}

/// The relay's word that the members changed makes Sync list them again,
/// so a newcomer's key resolves without a view asking (`SYNC-037`). Two
/// listings may cross: the answer to the older one changes nothing.
#[test]
fn a_change_of_members_reads_the_directory_again_and_a_crossed_answer_changes_nothing() {
    let (mut state, rx, doc, _key, _signing_key, _snap) = setup();
    state.handle_ws_message(WsServerMsg::MembersChanged { document_id: doc });
    state.handle_ws_message(WsServerMsg::MembersChanged { document_id: doc });
    assert_eq!(
        state.documents[&doc].directory_asked.latest(),
        ambre_core::Seq::nth(2),
        "each word lists again"
    );
    drain(&rx);

    let carol = Id::<User>::mint();
    state.handle_sync_event(SyncEvent::DocumentMembersReady {
        id: None,
        asked: ambre_core::Seq::nth(2),
        document_id: doc,
        word: Default::default(),
        rotation_owed: ambre_core::RotationDebt::Settled,
        members: Vec::new(),
        signing_keys: vec![(FixedBytes::<PublicKey>::from_array([2u8; 32]), carol)],
        heads: Default::default(),
        writers: Default::default(),
        departed: None,
        revoked: None,
        root: Default::default(),
    });
    let bob = Id::<User>::mint();
    state.handle_sync_event(SyncEvent::DocumentMembersReady {
        id: None,
        asked: ambre_core::Seq::nth(1),
        document_id: doc,
        word: Default::default(),
        rotation_owed: ambre_core::RotationDebt::Settled,
        members: Vec::new(),
        signing_keys: vec![(FixedBytes::<PublicKey>::from_array([1u8; 32]), bob)],
        heads: Default::default(),
        writers: Default::default(),
        departed: None,
        revoked: None,
        root: Default::default(),
    });

    let keys = &state.documents[&doc].signing_keys;
    assert_eq!(
        keys.get(&FixedBytes::<PublicKey>::from_array([2u8; 32])),
        Some(&carol),
        "the newer answer holds"
    );
    assert!(
        !keys.contains_key(&FixedBytes::<PublicKey>::from_array([1u8; 32])),
        "the crossed answer changes nothing"
    );
    assert!(
        !drain(&rx)
            .iter()
            .any(|e| matches!(e, LogicEvent::Rest { .. })),
        "a refresh of the directory alone answers no request"
    );
}

/// Holds `SYNC-150`: the relay's acknowledgement of a subscription lists
/// the members again. A newcomer committed after the open read its members,
/// and before the relay sent this client any word, resolves. A document not
/// open here, or not yet on the relay, lists nothing.
#[test]
fn a_subscription_reads_the_members_a_change_during_the_open_left_out() {
    let (mut state, rx, doc, _key, _signing_key, _snap) = setup();
    let carol = Id::<User>::mint();
    assert!(
        !state.documents[&doc]
            .signing_keys
            .contains_key(&FixedBytes::<PublicKey>::from_array([3u8; 32]))
    );

    state.handle_ws_message(WsServerMsg::Subscribed { document_id: doc });
    assert_eq!(
        state.documents[&doc].directory_asked.latest(),
        ambre_core::Seq::nth(1),
        "one listing"
    );
    drain(&rx);
    state.handle_sync_event(SyncEvent::DocumentMembersReady {
        id: None,
        asked: ambre_core::Seq::nth(1),
        document_id: doc,
        word: Default::default(),
        rotation_owed: ambre_core::RotationDebt::Settled,
        members: vec![listed(carol)],
        signing_keys: vec![(FixedBytes::<PublicKey>::from_array([3u8; 32]), carol)],
        heads: Default::default(),
        writers: Default::default(),
        departed: None,
        revoked: None,
        root: Default::default(),
    });
    let keys = &state.documents[&doc].signing_keys;
    assert_eq!(
        keys.get(&FixedBytes::<PublicKey>::from_array([3u8; 32])),
        Some(&carol),
        "the newcomer resolves"
    );
    let handed = rows_handed(&drain(&rx));
    assert_eq!(handed, Some(vec![carol]), "an open view gets the rows too");

    let local = Id::<Document>::mint();
    state.documents.insert(
        local,
        SyncDocumentState::new(
            local,
            DocumentKey::generate(),
            DocType::Trame,
            crate::Existence::LocalOnly,
        ),
    );
    for document_id in [local, Id::<Document>::mint()] {
        state.handle_ws_message(WsServerMsg::Subscribed { document_id });
    }
    assert_eq!(
        state.documents[&local].directory_asked.latest(),
        ambre_core::Seq::nth(0)
    );
    assert!(
        !drain(&rx)
            .iter()
            .any(|e| matches!(e, LogicEvent::MembersChanged { .. })),
        "nothing to list for a document the relay does not serve here"
    );
}

/// `AUTHOR-030`: the snapshot an open adopts whole must verify under the
/// author its trust names. A blob another member signed under the same
/// identifier and horizon is refused, so a confirmation stands for one
/// blob alone. The author's own blob opens.
#[test]
fn a_start_blob_signed_by_another_author_is_refused() {
    let impostor = MasterSeed::generate().derive_signing_key();
    for opens in [false, true] {
        let (mut state, rx, doc, key, author, _snap) = setup();
        let signer = if opens { &author } else { &impostor };
        let snapshot_id = Id::<Snapshot>::mint();
        let blob = snapshot_blob(doc, served(snapshot_id, 3), b"snap", &key, signer);
        state.handle_sync_event(SyncEvent::OpenDocumentReady {
            document_id: doc,
            doc_key: crate::vouched::Vouched::assumed(key),
            snapshot_payload: Some(started(blob, &author)),
            snapshot_id,
            covered_seq: Seq::<Relay>::new(3),
            answer: crate::document::SnapshotAnswer::Unproven,
            held_snapshot: None,
            fallback: None,
            doc_type: DocType::Trame,
            existence: crate::Existence::OnRelay,
            signing_keys: Vec::new(),
            role: Role::Owner,
            rotation_owed: ambre_core::RotationDebt::Settled,
            links: Vec::new(),
            writers: Default::default(),
            departed: None,
        });
        let events = drain(&rx);
        let adopted = events
            .iter()
            .any(|e| matches!(e, LogicEvent::RemoteSnapshot { .. }));
        assert_eq!(adopted, opens, "signed by the named author: {opens}");
        let replay_from = state.documents[&doc].last_seq;
        let expected = if opens { 3 } else { 0 };
        assert_eq!(replay_from, Seq::<Relay>::new(expected));
    }
}

/// A server document opened over a live WS is only fully hydrated once its
/// post-open catch-up replay (`MissingUpdates`) lands. The snapshot does not
/// cover deltas committed after it, and a delta-only document has NO snapshot
/// at all. So `DocumentReady`, which dismisses the UI loading overlay, must
/// be DEFERRED to that first replay rather than fired at open. Firing at open
/// would clear the overlay while the grid is still empty, exactly the
/// 5-second empty-grid bug. The snapshot is still emitted at open.
#[test]
fn open_document_ready_deferred_to_initial_replay() {
    let (mut state, rx, doc, key, sk, _snap) = setup();
    let (ws_tx, _ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    let snapshot_id = Id::<Snapshot>::mint();
    let blob = snapshot_blob(doc, served(snapshot_id, 0), b"snap", &key, &sk);

    state.handle_sync_event(SyncEvent::OpenDocumentReady {
        document_id: doc,
        doc_key: crate::vouched::Vouched::assumed(key),
        snapshot_payload: Some(started(blob, &sk)),
        snapshot_id,
        covered_seq: Seq::<Relay>::new(0),
        answer: crate::document::SnapshotAnswer::Unproven,
        held_snapshot: None,
        fallback: None,
        doc_type: DocType::Trame,
        existence: crate::Existence::OnRelay,
        signing_keys: Vec::new(),
        role: Role::Owner,
        rotation_owed: ambre_core::RotationDebt::Settled,
        links: Vec::new(),
        writers: Default::default(),
        departed: None,
    });
    let at_open = drain(&rx);
    assert!(
        at_open
            .iter()
            .any(|e| matches!(e, LogicEvent::RemoteSnapshot { .. })),
        "snapshot still emitted at open"
    );
    assert_eq!(
        ready_count(&at_open, doc),
        0,
        "DocumentReady must NOT fire at open while the replay is pending"
    );

    // The initial catch-up reply (empty here -- nothing newer than the
    // snapshot) marks hydration complete and releases exactly one
    // DocumentReady.
    state.handle_ws_message(WsServerMsg::MissingUpdates {
        document_id: doc,
        updates: Vec::new(),
    });
    let after_replay = drain(&rx);
    assert_eq!(
        ready_count(&after_replay, doc),
        1,
        "exactly one DocumentReady once the initial replay lands"
    );

    // A later reconnect replay must not fire a duplicate.
    state.handle_ws_message(WsServerMsg::MissingUpdates {
        document_id: doc,
        updates: Vec::new(),
    });
    assert_eq!(
        ready_count(&drain(&rx), doc),
        0,
        "no duplicate DocumentReady on a subsequent replay"
    );
}

/// `AUTHOR-022`: an open that holds back its latest snapshot starts from
/// the reference, and checks the held one only once the replay is done.
#[test]
fn a_held_snapshot_is_checked_once_the_replay_is_done() {
    let (mut state, rx, doc, key, sk, _snap) = setup();
    let (ws_tx, _ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    let reference = Id::<Snapshot>::mint();
    let held = Id::<Snapshot>::mint();
    state.handle_sync_event(SyncEvent::OpenDocumentReady {
        document_id: doc,
        doc_key: crate::vouched::Vouched::assumed(key.clone()),
        snapshot_payload: Some(started(
            snapshot_blob(doc, served(reference, 3), b"reference", &key, &sk),
            &sk,
        )),
        snapshot_id: reference,
        covered_seq: Seq::<Relay>::new(3),
        answer: crate::document::SnapshotAnswer::Unproven,
        held_snapshot: Some(HeldSnapshot {
            snapshot_id: held,
            covered_seq: Seq::<Relay>::new(9),
            blob: snapshot_blob(doc, served(held, 9), b"latest", &key, &sk),
        }),
        fallback: None,
        doc_type: DocType::Trame,
        existence: crate::Existence::OnRelay,
        signing_keys: Vec::new(),
        role: Role::Owner,
        rotation_owed: ambre_core::RotationDebt::Settled,
        links: Vec::new(),
        writers: Default::default(),
        departed: None,
    });
    let at_open = drain(&rx);
    assert!(
        !at_open
            .iter()
            .any(|e| matches!(e, LogicEvent::PendingSnapshot { .. })),
        "the held snapshot was checked before the replay: {at_open:?}"
    );
    assert!(state.documents[&doc].known_snapshots.contains(&held));

    state.handle_ws_message(WsServerMsg::MissingUpdates {
        document_id: doc,
        updates: Vec::new(),
    });
    let after_replay = drain(&rx);
    assert!(
        after_replay.iter().any(|e| matches!(
            e,
            LogicEvent::PendingSnapshot { payload, covered_seq, purpose: SnapshotPurpose::Open, .. }
                if payload == b"latest" && covered_seq.get() == 9
        )),
        "the held snapshot is checked after the replay: {after_replay:?}"
    );
    // A delta past the held snapshot waits on it, so the open is ready
    // only once the verdict is in (`AUTHOR-025`).
    assert!(
        !after_replay
            .iter()
            .any(|e| matches!(e, LogicEvent::DocumentReady { .. })),
        "the open was ready before the held snapshot's verdict: {after_replay:?}"
    );
}

/// `SYNC-257`, audit P6. The relay holds two snapshots of one document,
/// each signed by a writer. It serves one in place of the other. The open, the held snapshot and an announced snapshot each
/// refuse it with a warning. Nothing of it reaches the Logic thread, and
/// the identifier asked for stays unknown.
#[test]
fn a_snapshot_whose_sealed_identifier_differs_is_refused() {
    let (mut state, rx, doc, key, sk, _snap) = setup();
    let (ws_tx, _ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    let (asked, other) = (Id::<Snapshot>::mint(), Id::<Snapshot>::mint());
    let swapped = |covered| snapshot_blob(doc, served(other, covered), b"other", &key, &sk);
    let applied = |events: &[LogicEvent]| {
        events.iter().any(|e| {
            matches!(
                e,
                LogicEvent::RemoteSnapshot { .. } | LogicEvent::PendingSnapshot { .. }
            )
        })
    };
    let refused = |events: &[LogicEvent]| {
        events.iter().any(|e| {
            matches!(
                e,
                LogicEvent::SyncWarning {
                    code: SyncWarningCode::DecryptFailed,
                    ..
                }
            )
        })
    };

    // The open asks for `asked` and the relay serves `other`, as the
    // start and as the held snapshot.
    state.handle_sync_event(SyncEvent::OpenDocumentReady {
        document_id: doc,
        doc_key: crate::vouched::Vouched::assumed(key.clone()),
        snapshot_payload: Some(started(swapped(3), &sk)),
        snapshot_id: asked,
        covered_seq: Seq::<Relay>::new(3),
        answer: crate::document::SnapshotAnswer::Unproven,
        held_snapshot: Some(HeldSnapshot {
            snapshot_id: asked,
            covered_seq: Seq::<Relay>::new(9),
            blob: swapped(9),
        }),
        fallback: None,
        doc_type: DocType::Trame,
        existence: crate::Existence::OnRelay,
        signing_keys: Vec::new(),
        role: Role::Owner,
        rotation_owed: ambre_core::RotationDebt::Settled,
        links: Vec::new(),
        writers: Default::default(),
        departed: None,
    });
    let at_open = drain(&rx);
    assert!(
        !applied(&at_open),
        "a swapped start was applied: {at_open:?}"
    );
    assert!(
        refused(&at_open),
        "a swapped start raised no warning: {at_open:?}"
    );
    assert_eq!(state.documents[&doc].last_seq, Seq::<Relay>::ZERO);
    assert_ne!(state.documents[&doc].current_snapshot_id, asked);

    assert!(!state.check_held_snapshot(doc));
    let held = drain(&rx);
    assert!(
        !applied(&held),
        "a swapped held snapshot was checked: {held:?}"
    );
    assert!(!state.documents[&doc].checks.contains_key(&asked));

    // An announced snapshot, fetched by its id, comes back as the other.
    let announced = Id::<Snapshot>::mint();
    state.handle_sync_event(SyncEvent::SnapshotFetched {
        document_id: doc,
        snapshot_id: announced,
        covered_seq: Seq::<Relay>::new(12),
        blob: Some(swapped(12)),
    });
    let fetched = drain(&rx);
    assert!(
        !applied(&fetched),
        "a swapped fetch was applied: {fetched:?}"
    );
    assert!(
        refused(&fetched),
        "a swapped fetch raised no warning: {fetched:?}"
    );
    assert!(!state.documents[&doc].known_snapshots.contains(&announced));
}

/// `SYNC-259`. Each snapshot seals the horizon 7. A relay serves it at
/// a horizon short of that, then past it, at the open, as the held
/// snapshot and on a fetch. Each raises a warning and hands the Logic
/// thread nothing. The replay cursor stays at zero, so no delta is
/// skipped on the relay's word. Served at its own horizon, the open
/// adopts it and the replay starts past 7.
#[test]
fn a_snapshot_whose_sealed_horizon_differs_is_refused() {
    const SEALED: u64 = 7;
    let applied = |events: &[LogicEvent]| {
        events.iter().any(|e| {
            matches!(
                e,
                LogicEvent::RemoteSnapshot { .. } | LogicEvent::PendingSnapshot { .. }
            )
        })
    };
    let refused = |events: &[LogicEvent]| {
        events.iter().any(|e| {
            matches!(
                e,
                LogicEvent::SyncWarning {
                    code: SyncWarningCode::DecryptFailed,
                    ..
                }
            )
        })
    };
    for covered in [SEALED - 1, SEALED + 1, SEALED] {
        let (mut state, rx, doc, key, sk, _snap) = setup();
        let (ws_tx, _ws_rx) = ambre_bus::conduit::unbounded();
        state.set_mock_ws(ws_tx);
        let (start, held, announced) = (
            Id::<Snapshot>::mint(),
            Id::<Snapshot>::mint(),
            Id::<Snapshot>::mint(),
        );
        let sealed = |id| snapshot_blob(doc, served(id, SEALED), b"base", &key, &sk);
        let honest = covered == SEALED;

        state.handle_sync_event(SyncEvent::OpenDocumentReady {
            document_id: doc,
            doc_key: crate::vouched::Vouched::assumed(key.clone()),
            snapshot_payload: Some(started(sealed(start), &sk)),
            snapshot_id: start,
            covered_seq: Seq::<Relay>::new(covered),
            answer: crate::document::SnapshotAnswer::Unproven,
            held_snapshot: Some(HeldSnapshot {
                snapshot_id: held,
                covered_seq: Seq::<Relay>::new(covered),
                blob: sealed(held),
            }),
            fallback: None,
            doc_type: DocType::Trame,
            existence: crate::Existence::OnRelay,
            signing_keys: Vec::new(),
            role: Role::Owner,
            rotation_owed: ambre_core::RotationDebt::Settled,
            links: Vec::new(),
            writers: Default::default(),
            departed: None,
        });
        let at_open = drain(&rx);
        assert_eq!(applied(&at_open), honest, "{covered}: {at_open:?}");
        assert_eq!(refused(&at_open), !honest, "{covered}: {at_open:?}");
        let cursor = if honest { SEALED } else { 0 };
        assert_eq!(
            state.documents[&doc].last_seq,
            Seq::<Relay>::new(cursor),
            "{covered}: the replay starts past the sealed horizon alone"
        );

        assert_eq!(state.check_held_snapshot(doc), honest, "{covered}");
        let at_check = drain(&rx);
        assert_eq!(applied(&at_check), honest, "{covered}: {at_check:?}");
        assert_eq!(
            state.documents[&doc].checks.contains_key(&held),
            honest,
            "{covered}"
        );

        state.handle_sync_event(SyncEvent::SnapshotFetched {
            document_id: doc,
            snapshot_id: announced,
            covered_seq: Seq::<Relay>::new(covered),
            blob: Some(sealed(announced)),
        });
        let fetched = drain(&rx);
        assert_eq!(applied(&fetched), honest, "{covered}: {fetched:?}");
        assert_eq!(refused(&fetched), !honest, "{covered}: {fetched:?}");
        assert_eq!(
            state.documents[&doc].known_snapshots.contains(&announced),
            honest,
            "{covered}"
        );
    }
}

/// A local-only (not yet server-created) or offline open has no replay to
/// wait for, so `DocumentReady` fires immediately at open. Otherwise the
/// overlay would hang forever with no `MissingUpdates` ever coming.
#[test]
fn open_document_ready_immediate_without_replay() {
    // Offline open (no WS): on the relay but not connected.
    let (mut state, rx, doc, key, _sk, _snap) = setup();
    state.handle_sync_event(SyncEvent::OpenDocumentReady {
        document_id: doc,
        doc_key: crate::vouched::Vouched::assumed(key),
        snapshot_payload: None,
        snapshot_id: Id::<Snapshot>::genesis(doc),
        covered_seq: Seq::<Relay>::new(0),
        answer: crate::document::SnapshotAnswer::Unproven,
        held_snapshot: None,
        fallback: None,
        doc_type: DocType::Trame,
        existence: crate::Existence::OnRelay,
        signing_keys: Vec::new(),
        role: Role::Owner,
        rotation_owed: ambre_core::RotationDebt::Settled,
        links: Vec::new(),
        writers: Default::default(),
        departed: None,
    });
    assert_eq!(
        ready_count(&drain(&rx), doc),
        1,
        "offline open signals readiness immediately (no replay to await)"
    );
}

/// Extract the role carried by the single `DocumentReady` for `doc`.
fn ready_role(events: &[LogicEvent], doc: Id<Document>) -> Option<Role> {
    events.iter().find_map(|e| match e {
        LogicEvent::DocumentReady { document_id, role } if *document_id == doc => Some(*role),
        _ => None,
    })
}

/// The role resolved at open must reach Logic on `DocumentReady`
/// (`architecture`) -- on BOTH emission paths. The deferred one is the
/// fragile case. The event fires from the replay handler, long after the
/// open, so the role has to survive on `SyncDocumentState` rather than ride
/// the call stack.
#[test]
fn document_ready_carries_the_role_on_both_paths() {
    // Deferred path: server document over a live WS, ready only after replay.
    let (mut state, rx, doc, key, _sk, _snap) = setup();
    let (ws_tx, _ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    state.handle_sync_event(SyncEvent::OpenDocumentReady {
        document_id: doc,
        doc_key: crate::vouched::Vouched::assumed(key),
        snapshot_payload: None,
        snapshot_id: Id::<Snapshot>::genesis(doc),
        covered_seq: Seq::<Relay>::new(0),
        answer: crate::document::SnapshotAnswer::Unproven,
        held_snapshot: None,
        fallback: None,
        doc_type: DocType::Trame,
        existence: crate::Existence::OnRelay,
        signing_keys: Vec::new(),
        role: Role::Viewer,
        rotation_owed: ambre_core::RotationDebt::Settled,
        links: Vec::new(),
        writers: Default::default(),
        departed: None,
    });
    let _ = drain(&rx);
    state.handle_ws_message(WsServerMsg::MissingUpdates {
        document_id: doc,
        updates: Vec::new(),
    });
    assert_eq!(
        ready_role(&drain(&rx), doc),
        Some(Role::Viewer),
        "the role resolved at open must survive to the deferred ready"
    );

    // Immediate path: offline open, ready fires at open.
    let (mut state, rx, doc, key, _sk, _snap) = setup();
    state.handle_sync_event(SyncEvent::OpenDocumentReady {
        document_id: doc,
        doc_key: crate::vouched::Vouched::assumed(key),
        snapshot_payload: None,
        snapshot_id: Id::<Snapshot>::genesis(doc),
        covered_seq: Seq::<Relay>::new(0),
        answer: crate::document::SnapshotAnswer::Unproven,
        held_snapshot: None,
        fallback: None,
        doc_type: DocType::Trame,
        existence: crate::Existence::OnRelay,
        signing_keys: Vec::new(),
        role: Role::Editor,
        rotation_owed: ambre_core::RotationDebt::Settled,
        links: Vec::new(),
        writers: Default::default(),
        departed: None,
    });
    assert_eq!(ready_role(&drain(&rx), doc), Some(Role::Editor));
}

/// A completed snapshot upload adopts the server-assigned snapshot id as the
/// document's current parent and registers it as known. Later deltas
/// parented on it are then delivered, not quarantined.
#[test]
fn snapshot_uploaded_adopts_snapshot_id() {
    let (mut state, _rx, doc, _key, _sk, _snap) = setup();
    let new_id = Id::<Snapshot>::mint();

    state.handle_sync_event(SyncEvent::SnapshotUploaded {
        document_id: doc,
        snapshot_id: new_id,
    });

    assert_eq!(state.documents[&doc].current_snapshot_id, new_id);
    assert!(state.documents[&doc].known_snapshots.contains(&new_id));
}

/// On the host (no event queue), `SendSnapshot` seals the payload without
/// attempting any network upload and leaves the document state untouched.
#[test]
fn send_snapshot_on_host_path_seals_without_upload() {
    let (mut state, _rx, doc, _key, _sk, snap) = setup();
    // Session keys are required to reach the seal step.
    state.signing_key = Some(MasterSeed::generate().derive_signing_key());

    state.handle_send_snapshot(
        doc,
        b"crdt-snapshot-state".to_vec().into(),
        Seq::<Relay>::new(0),
    );

    // No event_tx in this setup: the upload path is skipped, the current
    // snapshot id is unchanged (no SnapshotUploaded round-trip).
    assert_eq!(state.documents[&doc].current_snapshot_id, snap);
}

/// A snapshot a peer announced is not a known parent until its contents
/// reach the Logic thread (`SYNC-030`): the announcement alone releases
/// nothing.
#[test]
fn an_announced_snapshot_releases_nothing_until_fetched() {
    let (mut state, rx, doc, key, sk, _snap) = setup();
    let announced = Id::<Snapshot>::mint();
    state.receive_update(
        past_a_hole(1),
        make_update(
            doc,
            announced,
            Seq::<DeltaAuthor>::new(1),
            b"after",
            &key,
            &sk,
        ),
    );
    state.handle_ws_message(WsServerMsg::SnapshotAvailable {
        document_id: doc,
        snapshot_id: announced,
        covered_seq: Seq::<Relay>::new(0),
    });
    assert!(
        drain(&rx).is_empty(),
        "nothing delivered on the announcement"
    );
    assert!(!state.documents[&doc].known_snapshots.contains(&announced));

    let blob = snapshot_blob(doc, served(announced, 0), b"base", &key, &sk);
    state.handle_sync_event(SyncEvent::SnapshotFetched {
        document_id: doc,
        snapshot_id: announced,
        covered_seq: Seq::<Relay>::new(0),
        blob: Some(blob),
    });
    let events = drain(&rx);
    assert!(
        matches!(&events[..], [
            LogicEvent::PendingSnapshot {
                payload: base,
                purpose: SnapshotPurpose::Confirm,
                ..
            },
            LogicEvent::RemoteUpdate { delta: after, .. },
        ] if base == b"base" && after.payload == b"after"),
        "the snapshot reaches Logic to check before what rests on it: {events:?}"
    );
}

/// `AUTHOR-021`, `AUTHOR-022`: the snapshot an open held back is checked
/// once the replay is done. It is adopted when it matches and every
/// operation only it holds resolves to its author; otherwise the document
/// stays on its reference.
#[test]
fn a_held_snapshot_is_adopted_only_when_its_extras_resolve_to_its_author() {
    let nonce = FixedBytes::<ambre_core::SessionNonce>::from_array([7; 16]);
    let mallory = MasterSeed::generate().derive_signing_key();
    for (signer, verdict_is_match, adopted) in [
        (true, true, true),
        (false, true, false),
        (true, false, false),
    ] {
        let (mut state, rx, doc, key, sk, reference) = setup();
        let held = Id::<Snapshot>::mint();
        let blob = snapshot_blob(doc, served(held, 7), b"base", &key, &sk);
        state.documents.get_mut(&doc).expect("open").held_snapshot = Some(HeldSnapshot {
            snapshot_id: held,
            covered_seq: Seq::<Relay>::new(7),
            blob,
        });
        state.check_held_snapshot(doc);
        assert!(matches!(
            &drain(&rx)[..],
            [LogicEvent::PendingSnapshot { payload, covered_seq, purpose: SnapshotPurpose::Open, .. }]
                if payload == b"base" && covered_seq.get() == 7
        ));

        let author = if signer { &sk } else { &mallory };
        let (peer, entry) =
            ambre_crypto::peer::session_identity(author, Id::<User>::mint(), doc, nonce);
        let verdict = if verdict_is_match {
            SnapshotVerdict::Match {
                extras: vec![(
                    peer,
                    ambre_core::Payload::<ambre_core::PeerEntryBytes>::from(&entry),
                )],
            }
        } else {
            SnapshotVerdict::Mismatch
        };
        state.handle_snapshot_verdict(doc, held, SnapshotPurpose::Open, verdict);
        let events = drain(&rx);
        // Either way the open that waited on the verdict is ready, after
        // the adopted snapshot if any (`AUTHOR-025`).
        if adopted {
            assert!(matches!(
                &events[..],
                [
                    LogicEvent::RemoteSnapshot { payload, covered_seq, .. },
                    LogicEvent::DocumentReady { .. },
                ] if payload == b"base" && covered_seq.get() == 7
            ));
            assert_eq!(state.documents[&doc].current_snapshot_id, held);
        } else {
            assert!(
                matches!(&events[..], [LogicEvent::DocumentReady { .. }]),
                "a refused snapshot reached Logic: {events:?}"
            );
            assert_eq!(state.documents[&doc].current_snapshot_id, reference);
        }
    }
}

/// `AUTHOR-016`, `AUTHOR-017`: a pending snapshot the Logic thread matched
/// is confirmed to the relay. One that contradicts its deltas is reported
/// instead, signed over its author, and one left unchecked is neither.
#[tokio::test]
async fn a_checked_snapshot_is_confirmed_or_reported_to_the_relay() {
    let base = "https://relay.test";
    for verdict in [
        SnapshotVerdict::Match { extras: Vec::new() },
        SnapshotVerdict::Mismatch,
        SnapshotVerdict::Unchecked,
    ] {
        let (mut state, rx, doc, key, author, _) = setup();
        let reporter = MasterSeed::generate().derive_signing_key();
        state.signing_key = Some(reporter.clone());
        let pending = Id::<Snapshot>::mint();
        let blob = snapshot_blob(doc, served(pending, 3), b"base", &key, &author);
        let digest = crate::pipeline::blob_digest(&blob);
        state.adopt_fetched_snapshot(doc, pending, Seq::<Relay>::new(3), Some(blob));
        drain(&rx);
        let expected = match verdict {
            SnapshotVerdict::Match { .. } => Some("confirm"),
            SnapshotVerdict::Mismatch => Some("report"),
            SnapshotVerdict::Unchecked => None,
        };

        let vouch = state.handle_snapshot_verdict(doc, pending, SnapshotPurpose::Confirm, verdict);

        let Some(route) = expected else {
            assert_eq!(
                vouch, None,
                "an unchecked snapshot is neither confirmed nor reported"
            );
            continue;
        };
        let vouch = vouch.expect("a checked snapshot is answered");
        let answer = match vouch {
            Vouch::Confirm(_) => (200, serde_json::json!({ "folded": null })),
            Vouch::Report(_) => (204, serde_json::Value::Null),
        };
        let transport = Scripted::new([Ok(answer)]);
        let auth = session("access-1", "refresh-1");
        let folded = send_vouch(&transport, &auth, &root(), doc, pending, &vouch)
            .await
            .expect("posted");
        assert_eq!(folded, None, "no fold settles here");
        let url = format!("{base}/api/documents/{doc}/snapshots/{pending}/{route}");
        assert_eq!(transport.calls(), [(http::Method::Post, url)]);
        // `AUTHOR-031`: the confirmation signs the document, the
        // snapshot, its horizon and the key its blob verified under. It
        // signs the digest of the blob this client checked too (audit
        // `W101`).
        if let Vouch::Confirm(confirmation) = vouch {
            assert_eq!(confirmation.blob, digest, "the blob this client checked");
            let transcript = ambre_protocol::snapshot_confirm::confirm_transcript(
                ambre_protocol::snapshot_confirm::Confirmed {
                    document_id: doc,
                    snapshot_id: pending,
                    covered_seq: Seq::<Relay>::new(3),
                    author: &FixedBytes::<PublicKey>::from_array(author.verifying_key().to_bytes()),
                    blob: &digest,
                    head: None,
                },
            );
            let reporter_key = FixedBytes::from_array(reporter.verifying_key().to_bytes());
            assert!(
                ambre_crypto::signature::verify_message(
                    &reporter_key,
                    &transcript,
                    &confirmation.signature
                )
                .is_ok()
            );
            let sent = transport.sent.borrow();
            let body: serde_json::Value =
                serde_json::from_slice(sent[0].body.as_ref().unwrap().1.as_bytes()).unwrap();
            let hex = hex::encode(confirmation.signature.as_array());
            let blob = hex::encode(digest.as_array());
            assert_eq!(body, serde_json::json!({ "signature": hex, "blob": blob }));
        }
        if let Vouch::Report(signature) = vouch {
            let transcript = ambre_protocol::snapshot_report::report_transcript(
                doc,
                pending,
                &FixedBytes::<PublicKey>::from_array(author.verifying_key().to_bytes()),
            );
            let bytes: [u8; 64] = *signature.as_array();
            let signature = ed25519_dalek::Signature::from_bytes(&bytes);
            assert!(
                reporter
                    .verifying_key()
                    .verify_strict(transcript.as_bytes(), &signature)
                    .is_ok()
            );
            let sent = transport.sent.borrow();
            let body: serde_json::Value =
                serde_json::from_slice(sent[0].body.as_ref().unwrap().1.as_bytes()).unwrap();
            assert_eq!(body, serde_json::json!({ "signature": hex::encode(bytes) }));
        }
    }
}

/// `AUTHOR-021`: a snapshot its author uploads is confirmed by that
/// author, under the id the relay gave it, once the relay holds its
/// metadata. A step that fails confirms nothing. `SYNC-182`: the metadata
/// names no id of the client's own.
#[tokio::test]
async fn an_uploaded_snapshot_is_confirmed_by_its_author_once_stored() {
    let base = "https://relay.test";
    let (_state, _rx, doc, key, sk, reference) = setup();
    let upload = || {
        let public_data = SnapshotPublicData {
            document_id: doc,
            pub_key: FixedBytes::<PublicKey>::from_array(sk.verifying_key().to_bytes()),
            key_id: key.id(),
            snapshot_id: reference,
            covered_seq: Seq::<Relay>::new(3),
            parent_snapshot_proof: None,
            parent_snapshot_update_clocks: Vec::new(),
        };
        SnapshotUpload {
            document_id: doc,
            author_pubkey: FixedBytes::from_array(sk.verifying_key().to_bytes()),
            draft: pipeline::SnapshotDraft::new(
                ambre_core::Payload::new(b"base".to_vec()),
                public_data,
                key.clone(),
                sk.clone(),
            )
            .unwrap(),
        }
    };
    let given = Id::<Snapshot>::mint();
    let link = serde_json::json!({
        "upload_url": "https://store.test/o?sig=x",
        "s3_key": "k",
        "snapshot_id": given.to_string(),
    });
    let steps = |stored: u16| {
        vec![
            (
                http::Method::Post,
                format!("{base}/api/documents/{doc}/snapshot/upload-id"),
            ),
            (
                http::Method::Post,
                format!("{base}/api/documents/{doc}/snapshot/upload-url"),
            ),
            (http::Method::Put, "https://store.test/o?sig=x".to_owned()),
            (
                http::Method::Post,
                format!("{base}/api/documents/{doc}/snapshot"),
            ),
        ]
        .into_iter()
        .chain((stored == 200).then(|| {
            let url = format!("{base}/api/documents/{doc}/snapshots/{given}/confirm");
            (http::Method::Post, url)
        }))
        .collect::<Vec<_>>()
    };

    for stored in [200, 500] {
        let transport = Scripted::new([
            Ok((200, serde_json::json!({ "snapshot_id": given.to_string() }))),
            Ok((200, link.clone())),
            Ok((200, serde_json::Value::Null)),
            Ok((
                stored,
                serde_json::json!({ "snapshot_id": given.to_string() }),
            )),
            Ok((200, serde_json::json!({ "folded": null }))),
        ]);
        let auth = session("access-1", "refresh-1");

        let uploaded = upload_snapshot(&transport, &auth, &root(), upload()).await;

        assert_eq!(uploaded.is_ok(), stored == 200, "{uploaded:?}");
        if stored == 200 {
            assert_eq!(uploaded, Ok(given));
        }
        assert_eq!(transport.calls(), steps(stored));
        let sent = transport.sent.borrow();
        assert!(
            sent[2].bearer.is_none(),
            "the presigned link carries no session token"
        );
        // `SYNC-258`: the object seals the id the relay minted for its
        // link, at the size the link was asked for.
        let size: serde_json::Value =
            serde_json::from_slice(sent[0].body.as_ref().unwrap().1.as_bytes()).unwrap();
        let asked: serde_json::Value =
            serde_json::from_slice(sent[1].body.as_ref().unwrap().1.as_bytes()).unwrap();
        let object = sent[2].body.as_ref().unwrap().1.as_bytes();
        assert_eq!(size["size_bytes"], object.len());
        assert_eq!(asked["size_bytes"], object.len());
        assert_eq!(asked["snapshot_id"], given.to_string());
        // `SRV-313`: the link is asked for the SHA-256 digest of the
        // object, and the put carries the same digest.
        let checksum = ambre_crypto::hash::object_checksum(object);
        assert_eq!(asked["sha256"], serde_json::to_value(checksum).unwrap());
        assert_eq!(sent[2].checksum, Some(checksum));
        let stored = Payload::<pipeline::FetchedBlob>::new(object.to_vec());
        // `SYNC-259`: it seals the horizon the metadata names.
        assert!(pipeline::decode_snapshot_blob(&stored, doc, served(given, 3)).is_ok());
        // `SYNC-182`: the metadata names no snapshot id and no clocks.
        let metadata: serde_json::Value =
            serde_json::from_slice(sent[3].body.as_ref().unwrap().1.as_bytes()).unwrap();
        let fields: Vec<&str> = metadata
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        assert_eq!(fields, ["author_pubkey", "covered_seq", "s3_key"]);
    }
}

/// `SYNC-364`, audit `W633`: the relay records the snapshot under another
/// identifier than the one it minted and the blob seals. The upload fails,
/// and the author confirms nothing.
#[tokio::test]
async fn a_snapshot_recorded_under_another_identifier_is_not_confirmed() {
    let base = "https://relay.test";
    let (_state, _rx, doc, key, sk, reference) = setup();
    let public_data = SnapshotPublicData {
        document_id: doc,
        pub_key: FixedBytes::<PublicKey>::from_array(sk.verifying_key().to_bytes()),
        key_id: key.id(),
        snapshot_id: reference,
        covered_seq: Seq::<Relay>::new(3),
        parent_snapshot_proof: None,
        parent_snapshot_update_clocks: Vec::new(),
    };
    let upload = SnapshotUpload {
        document_id: doc,
        author_pubkey: FixedBytes::from_array(sk.verifying_key().to_bytes()),
        draft: pipeline::SnapshotDraft::new(
            ambre_core::Payload::new(b"base".to_vec()),
            public_data,
            key.clone(),
            sk.clone(),
        )
        .unwrap(),
    };
    let (minted, other) = (Id::<Snapshot>::mint(), Id::<Snapshot>::mint());
    let transport = Scripted::new([
        Ok((
            200,
            serde_json::json!({ "snapshot_id": minted.to_string() }),
        )),
        Ok((
            200,
            serde_json::json!({
                "upload_url": "https://store.test/o?sig=x",
                "s3_key": "k",
                "snapshot_id": minted.to_string(),
            }),
        )),
        Ok((200, serde_json::Value::Null)),
        Ok((200, serde_json::json!({ "snapshot_id": other.to_string() }))),
        Ok((200, serde_json::json!({ "folded": null }))),
    ]);
    let auth = session("access-1", "refresh-1");
    let uploaded = upload_snapshot(&transport, &auth, &root(), upload).await;
    assert!(uploaded.is_err(), "{uploaded:?}");
    let calls = transport.calls();
    assert_eq!(calls.len(), 4, "no confirmation after the record");
    assert_eq!(
        calls[3],
        (
            http::Method::Post,
            format!("{base}/api/documents/{doc}/snapshot")
        )
    );
}

/// A snapshot that does not open, or never arrived, stays unknown and is
/// reported (`SYNC-030`); a blob sealed for another document is refused.
#[test]
fn a_snapshot_that_does_not_open_stays_unknown() {
    let (mut state, rx, doc, key, sk, _snap) = setup();
    let announced = Id::<Snapshot>::mint();
    let foreign = snapshot_blob(
        Id::<Document>::mint(),
        served(announced, 0),
        b"x",
        &key,
        &sk,
    );
    for blob in [
        None,
        Some(Payload::<pipeline::FetchedBlob>::new(b"garbage".to_vec())),
        Some(foreign),
    ] {
        state.handle_sync_event(SyncEvent::SnapshotFetched {
            document_id: doc,
            snapshot_id: announced,
            covered_seq: Seq::<Relay>::new(0),
            blob,
        });
    }
    let events = drain(&rx);
    assert_eq!(events.len(), 3);
    assert!(
        events
            .iter()
            .all(|e| matches!(e, LogicEvent::SyncWarning { .. }))
    );
    assert!(!state.documents[&doc].known_snapshots.contains(&announced));
}

/// `SYNC-128`: a payment that cannot start leaves the debt owed, so the
/// next edit pays it.
#[test]
fn a_payment_that_cannot_start_leaves_the_debt_owed() {
    let (mut state, _rx, doc, _key, _sk, _snap) = setup();
    let rekey = &mut state.documents.get_mut(&doc).expect("open").rekey;
    rekey.found_debt();
    assert!(rekey.pay_now());
    state.start_settle(doc);
    let rekey = &mut state.documents.get_mut(&doc).expect("open").rekey;
    assert!(
        rekey.pay_now(),
        "the debt waits on a payment that never left"
    );
}

/// `SYNC-033`, `SYNC-086`: a reconnect subscribes the document again and
/// asks for what came after the last number it holds.
#[test]
fn a_reconnect_subscribes_again_and_asks_after_the_last_number() {
    let (mut state, _rx, doc, _key, _sk, _snap) = setup();
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    state
        .documents
        .get_mut(&doc)
        .expect("open")
        .start_at(Seq::<Relay>::new(7));
    state.handle_reconnect(doc);
    let sent = drain_ws(&ws_rx);
    assert!(
        matches!(
            sent.as_slice(),
            [
                WsClientMsg::Subscribe { document_id: a },
                WsClientMsg::RequestMissing { document_id: b, after_seq },
            ] if *a == doc && *b == doc && after_seq.get() == 7
        ),
        "{sent:?}"
    );
}

/// `SYNC-031`: an update held behind a missing number asks for the history
/// from that number on, once, however many arrive behind it. The next hole
/// asks again, and a hole that holds nothing back asks for nothing.
#[test]
fn the_quarantine_asks_once_per_gap() {
    let (mut state, rx, doc, key, sk, known) = setup();
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    let arrive = |state: &mut SyncState, seq: u64, parent| {
        let update = make_update(doc, parent, Seq::<DeltaAuthor>::new(seq), b"x", &key, &sk);
        state.receive_update(Seq::<Relay>::new(seq), update);
    };
    let asked = || -> Vec<u64> {
        drain_ws(&ws_rx)
            .iter()
            .filter_map(|m| match m {
                WsClientMsg::RequestMissing { after_seq, .. } => Some(after_seq.get()),
                _ => None,
            })
            .collect()
    };
    arrive(&mut state, 1, Id::<Snapshot>::mint());
    assert!(asked().is_empty(), "no number is missing below it");
    arrive(&mut state, 3, known);
    assert!(asked().is_empty(), "a known parent waits for nothing");
    arrive(&mut state, 4, Id::<Snapshot>::mint());
    arrive(&mut state, 5, Id::<Snapshot>::mint());
    assert_eq!(asked(), [1], "from the missing number on, once");
    drain(&rx);
    arrive(&mut state, 2, known);
    assert_eq!(drain(&rx).len(), 3, "the late number releases both");
    state.pass_replay_window();
    arrive(&mut state, 7, Id::<Snapshot>::mint());
    assert_eq!(asked(), [5], "the next hole");
}

/// `SYNC-083`: the relay spent a number on a delta it could not store. The
/// updates behind it wait until the relay answers without that number, then
/// they reach Logic in one batch. An answer that stops below them releases
/// none.
#[test]
fn a_number_the_relay_never_stored_holds_nothing_past_its_answer() {
    let (mut state, rx, doc, key, sk, known) = setup();
    let update = |seq: u64, parent| ambre_protocol::SeqUpdate {
        seq: Seq::<Relay>::new(seq),
        update: make_update(doc, parent, Seq::<DeltaAuthor>::new(seq), b"x", &key, &sk),
    };
    let unseen = Id::<Snapshot>::mint();
    state.receive_update(Seq::<Relay>::new(3), update(3, unseen).update);
    state.receive_update(Seq::<Relay>::new(4), update(4, unseen).update);
    let mut answer = |updates| {
        state.handle_ws_message(WsServerMsg::MissingUpdates {
            document_id: doc,
            updates,
        });
        drain(&rx)
            .into_iter()
            .filter_map(|event| match event {
                LogicEvent::RemoteUpdateBatch { deltas, .. } => Some(deltas),
                _ => None,
            })
            .flatten()
            .map(|delta| delta.seq.get())
            .collect::<Vec<_>>()
    };
    assert_eq!(answer(vec![update(1, known)]), [1]);
    let rest = vec![update(3, unseen), update(4, unseen)];
    assert_eq!(answer(rest), [3, 4], "2 never comes");
}

/// Each update sent, as its clock, the key it names and its plaintext.
fn sent_updates(
    rx: &ambre_bus::conduit::Receiver<Payload<ambre_protocol::WireFrame>>,
    keys: &[&DocumentKey],
) -> Vec<(u64, FixedBytes<KeyId>, Vec<u8>)> {
    opened_updates(drain_ws(rx), keys)
}

/// Each update among `msgs`, as its clock, the key it names and its
/// plaintext.
fn opened_updates(
    msgs: Vec<WsClientMsg>,
    keys: &[&DocumentKey],
) -> Vec<(u64, FixedBytes<KeyId>, Vec<u8>)> {
    msgs.into_iter()
        .filter_map(|msg| match msg {
            WsClientMsg::Update(u) => {
                let key = keys.iter().find(|k| k.id() == u.public_data.key_id)?;
                let body = pipeline::open_update(&u, key).expect("opens");
                let delta = pipeline::split_update_body(body).expect("splits").delta;
                Some((
                    u.public_data.clock.get(),
                    u.public_data.key_id,
                    delta.into_bytes(),
                ))
            }
            _ => None,
        })
        .collect()
}

/// The signature of each update among `msgs`, in order.
fn signatures(msgs: &[WsClientMsg]) -> Vec<FixedBytes<Signature>> {
    msgs.iter()
        .filter_map(|msg| match msg {
            WsClientMsg::Update(u) => Some(u.signature),
            _ => None,
        })
        .collect()
}

/// `SYNC-147`: another session of this user took clock 1. The relay
/// refuses this session's delta 1 and drops delta 2 behind it. The answer
/// names the refused delta, then both leave again in order from clock 2.
/// A late refusal of delta 2's first seal is answered and sends nothing.
#[test]
fn a_delta_refused_for_its_clock_leaves_again_with_every_later_one() {
    let (mut state, _rx, doc, key, sk, _snap) = setup();
    state.signing_key = Some(sk);
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    state.handle_send_update(doc, b"a".to_vec());
    state.handle_send_update(doc, b"b".to_vec());
    let first = signatures(&drain_ws(&ws_rx));
    assert_eq!(first.len(), 2);

    state.handle_ws_message(WsServerMsg::ClockRefused {
        document_id: doc,
        clock: Seq::<DeltaAuthor>::new(1),
        expected: Seq::<DeltaAuthor>::new(2),
        signature: first[0],
    });
    let mut msgs = drain_ws(&ws_rx);
    assert!(
        matches!(msgs.first(), Some(WsClientMsg::ClockResync { signature, .. }) if *signature == first[0]),
        "the answer leaves first: {msgs:?}"
    );
    let resent = opened_updates(msgs.split_off(1), &[&key]);
    assert_eq!(
        resent,
        vec![(2, key.id(), b"a".to_vec()), (3, key.id(), b"b".to_vec())]
    );

    state.handle_ws_message(WsServerMsg::ClockRefused {
        document_id: doc,
        clock: Seq::<DeltaAuthor>::new(2),
        expected: Seq::<DeltaAuthor>::new(2),
        signature: first[1],
    });
    let late = drain_ws(&ws_rx);
    assert!(
        matches!(late.as_slice(), [WsClientMsg::ClockResync { signature, .. }] if *signature == first[1]),
        "a late refusal sends its answer alone: {late:?}"
    );
}

/// The relay refuses the delta signed `signature`, naming it.
fn refuse_by_name(state: &mut SyncState, doc: Id<Document>, signature: FixedBytes<Signature>) {
    state.handle_ws_message(WsServerMsg::DeltaRefused {
        document_id: doc,
        signature,
        code: ambre_core::RefusalCode::PayloadTooLarge,
    });
}

/// `SYNC-165`: a delta refused for a locked segment returns to the Logic
/// thread with the delta sent behind it, once, in order. The document is
/// not held: its next delta leaves.
#[test]
fn a_delta_refused_for_the_lock_returns_to_logic_with_every_later_one() {
    let (mut state, rx, doc, _key, sk, _snap) = setup();
    state.signing_key = Some(sk);
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    state.handle_send_update(doc, b"a".to_vec());
    state.handle_send_update(doc, b"b".to_vec());
    let sent = signatures(&drain_ws(&ws_rx));
    let _ = drain(&rx);

    for signature in [sent[0], sent[1]] {
        state.handle_ws_message(WsServerMsg::DeltaRefused {
            document_id: doc,
            signature,
            code: ambre_core::RefusalCode::SegmentLocked,
        });
    }
    let told = drain(&rx);
    assert!(
        matches!(
            told.as_slice(),
            [LogicEvent::DeltasLocked { document_id, deltas }]
                if *document_id == doc && *deltas == [b"a".to_vec(), b"b".to_vec()]
        ),
        "the refusal was told as {told:?}"
    );
    let rekey = &state.documents[&doc].rekey;
    assert_eq!(rekey.unconfirmed(), 0);
    assert!(!rekey.holds_refused(), "a locked segment held its document");
    state.handle_send_update(doc, b"c".to_vec());
    assert_eq!(
        signatures(&drain_ws(&ws_rx)).len(),
        1,
        "the next delta left"
    );
}

/// `SYNC-155`: a delta refused by name leaves the unconfirmed log with the
/// delta sent behind it. The document is reported once as holding an edit
/// the relay lacks, and it no longer reads as settled.
#[test]
fn a_delta_refused_by_name_leaves_the_log_and_is_reported_once() {
    let (mut state, rx, doc, _key, sk, _snap) = setup();
    state.signing_key = Some(sk);
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    state.handle_send_update(doc, b"a".to_vec());
    state.handle_send_update(doc, b"b".to_vec());
    let sent = signatures(&drain_ws(&ws_rx));
    let _ = drain(&rx);

    refuse_by_name(&mut state, doc, sent[0]);
    refuse_by_name(&mut state, doc, sent[1]);
    let rekey = &state.documents[&doc].rekey;
    assert_eq!(rekey.unconfirmed(), 0, "a refused delta stayed unconfirmed");
    assert!(
        !rekey.settled(),
        "a document missing an edit read as settled"
    );
    let told = drain(&rx);
    assert!(
        matches!(
            told.as_slice(),
            [LogicEvent::Sending { document_id, sending: Sending::Stopped }]
                if *document_id == doc
        ),
        "the refusal was told as {told:?}"
    );
}

/// `SYNC-338`, `SYNC-339`: a delta the relay refused on the cap stays
/// on this device with every later one and each new edit, and nothing
/// leaves. The hold is told once. A read of the limits with room under
/// the cap sends them all again, in order, from the refused clock.
#[test]
fn a_delta_the_cap_refused_waits_with_every_later_one_until_room() {
    let (mut state, rx, doc, key, sk, _snap) = setup();
    state.signing_key = Some(sk);
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    state.handle_send_update(doc, b"a".to_vec());
    state.handle_send_update(doc, b"b".to_vec());
    let sent = signatures(&drain_ws(&ws_rx));
    let _ = drain(&rx);

    for signature in [sent[0], sent[1]] {
        state.handle_ws_message(WsServerMsg::DeltaRefused {
            document_id: doc,
            signature,
            code: ambre_core::RefusalCode::StorageFull,
        });
    }
    state.handle_send_update(doc, b"c".to_vec());
    assert!(drain_ws(&ws_rx).is_empty(), "a held edit left");
    let told = drain(&rx);
    assert!(
        matches!(
            told.as_slice(),
            [LogicEvent::SyncWarning { document_id, code: SyncWarningCode::StorageFull, .. }]
                if *document_id == doc
        ),
        "the hold was told as {told:?}"
    );

    let listing = |stored: u64| SyncEvent::DocumentList {
        id: ambre_core::Seq::<ambre_bus::Request>::new(1),
        asked: ambre_core::Seq::ZERO,
        documents: Vec::new(),
        limits: ambre_bus::InstanceLimits {
            cap: Some(ambre_bus::StorageUse {
                cap: ambre_core::Count::<ambre_core::Octets>::new(1000),
                stored: ambre_core::Count::<ambre_core::Octets>::new(stored),
            }),
            retention: None,
        },
    };
    state.handle_sync_event(listing(1000));
    assert!(drain_ws(&ws_rx).is_empty(), "a full cap sent a held edit");
    state.handle_sync_event(listing(900));
    let resent = opened_updates(drain_ws(&ws_rx), &[&key]);
    assert_eq!(
        resent,
        vec![
            (1, key.id(), b"a".to_vec()),
            (2, key.id(), b"b".to_vec()),
            (3, key.id(), b"c".to_vec())
        ]
    );
}

/// `SYNC-405`: a listing a later one overtook answers nothing. It was read
/// before a delete the later one follows, so it would bring the document back,
/// whichever answers first.
#[test]
fn a_listing_of_documents_a_later_one_overtook_answers_nothing() {
    for order in [[1, 2], [2, 1]] {
        let (mut state, rx, ..) = setup();
        let _ = drain(&rx);
        let asked = [state.documents_asked.issue(), state.documents_asked.issue()];
        for n in order {
            state.handle_sync_event(SyncEvent::DocumentList {
                id: ambre_core::Seq::<ambre_bus::Request>::new(n),
                asked: asked[usize::try_from(n).expect("small") - 1],
                documents: Vec::new(),
                limits: ambre_bus::InstanceLimits::default(),
            });
        }
        let told = drain(&rx);
        assert!(
            matches!(
                told.as_slice(),
                [LogicEvent::Rest { id: Some(id), evt: RestEvent::DocumentList { .. } }]
                    if *id == ambre_core::Seq::<ambre_bus::Request>::new(2)
            ),
            "{order:?}: {told:?}"
        );
    }
}

/// A channel document hands what the cap refused to the Logic thread,
/// with no warning. The hold ends once the channel took it back, so
/// room under the cap sends nothing again (`SYNC-340`).
#[test]
fn a_channel_takes_back_what_the_cap_refused_and_the_hold_ends() {
    let (mut state, rx, doc, _key, sk, _snap) = setup();
    state.signing_key = Some(sk);
    state.documents.get_mut(&doc).expect("open").doc_type = DocType::Murmure;
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    state.handle_send_update(doc, b"a".to_vec());
    state.handle_send_update(doc, b"b".to_vec());
    let sent = signatures(&drain_ws(&ws_rx));
    let _ = drain(&rx);

    state.handle_ws_message(WsServerMsg::DeltaRefused {
        document_id: doc,
        signature: sent[0],
        code: ambre_core::RefusalCode::StorageFull,
    });
    let told = drain(&rx);
    assert!(
        matches!(
            told.as_slice(),
            [LogicEvent::DeltasCapped { document_id, deltas }]
                if *document_id == doc && deltas.len() == 2
        ),
        "the refusal was told as {told:?}"
    );

    state.handle_command(SyncCommand::DropCapped { document_id: doc });
    state.handle_sync_event(SyncEvent::DocumentList {
        id: ambre_core::Seq::<ambre_bus::Request>::new(1),
        asked: ambre_core::Seq::ZERO,
        documents: Vec::new(),
        limits: ambre_bus::InstanceLimits {
            cap: Some(ambre_bus::StorageUse {
                cap: ambre_core::Count::<ambre_core::Octets>::new(1000),
                stored: ambre_core::Count::<ambre_core::Octets>::new(10),
            }),
            retention: None,
        },
    });
    assert!(drain_ws(&ws_rx).is_empty(), "a dropped hold left again");
    state.handle_send_update(doc, b"c".to_vec());
    assert_eq!(
        signatures(&drain_ws(&ws_rx)).len(),
        1,
        "the next edit leaves"
    );
}

/// A file and a snapshot the cap refused wait, the newest snapshot alone,
/// and the file is reported held. A read of the limits with room sends
/// both again, and the file's request then answers (`SYNC-341`).
#[test]
fn an_upload_the_cap_refused_waits_and_leaves_again_on_room() {
    let (mut state, rx, doc, _key, sk, _snap) = setup();
    state.signing_key = Some(sk);
    let _ = drain(&rx);
    assert!(crate::http::is_capped(&ambre_bus::ApiFailure::Relay {
        status: ambre_core::HttpStatus::new(507),
        code: Some(ambre_core::RefusalCode::StorageFull),
    }));
    let id = ambre_bus::next_request();
    state.handle_sync_event(SyncEvent::UploadCapped {
        document_id: doc,
        upload: crate::CappedUpload::Media {
            id,
            data: b"picture".to_vec().into(),
        },
    });
    for covered in [3, 5] {
        state.handle_sync_event(SyncEvent::UploadCapped {
            document_id: doc,
            upload: crate::CappedUpload::Snapshot {
                payload: b"snap".to_vec().into(),
                covered_seq: Seq::<Relay>::new(covered),
            },
        });
    }
    let held = &state.documents[&doc].capped_uploads;
    assert_eq!(held.len(), 2, "the file and the newest snapshot");
    assert!(matches!(
        held[1],
        crate::CappedUpload::Snapshot { covered_seq, .. } if covered_seq == Seq::<Relay>::new(5)
    ));
    let told = drain(&rx);
    assert!(
        matches!(
            told.as_slice(),
            [LogicEvent::SyncWarning { document_id, code: SyncWarningCode::StorageFull }]
                if *document_id == doc
        ),
        "the file was told as {told:?}"
    );

    state.handle_sync_event(SyncEvent::DocumentList {
        id: ambre_core::Seq::<ambre_bus::Request>::new(1),
        asked: ambre_core::Seq::ZERO,
        documents: Vec::new(),
        limits: ambre_bus::InstanceLimits {
            cap: Some(ambre_bus::StorageUse {
                cap: ambre_core::Count::<ambre_core::Octets>::new(1000),
                stored: ambre_core::Count::<ambre_core::Octets>::new(10),
            }),
            retention: None,
        },
    });
    assert!(state.documents[&doc].capped_uploads.is_empty());
    assert!(drain(&rx).iter().any(|e| matches!(
        e,
        LogicEvent::Rest { id: Some(answered), evt: RestEvent::MediaUploaded { .. } }
            if *answered == id
    )));
}

/// A copy whose edit is unanswered waits to finalize, and one the relay
/// refused an edit of withdraws (the Murmure segments spec). Neither
/// seals a snapshot.
#[test]
fn a_copy_the_relay_lacks_an_edit_of_never_finalizes() {
    let (mut state, rx, doc, _key, sk, _snap) = setup();
    state.signing_key = Some(sk);
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    let (channel, segment) = (Id::<Channel>::mint(), Id::<Segment>::from_document(doc));
    let finalize = |state: &SyncState| {
        state.handle_finalize_segment(
            channel,
            segment,
            Id::<Lease>::mint(),
            ambre_bus::Seq::<ambre_bus::Relay>::new(3),
            &ambre_core::Payload::new(b"s".to_vec()),
        );
    };
    let ends = |events: &[LogicEvent]| -> Vec<ambre_core::FinalizeEnd> {
        events
            .iter()
            .filter_map(|e| match e {
                LogicEvent::SegmentFinalizeFailed { end, .. } => Some(*end),
                _ => None,
            })
            .collect()
    };

    let messages = |events: &[LogicEvent]| -> Vec<ApiFailure> {
        events
            .iter()
            .filter_map(|e| match e {
                LogicEvent::SegmentFinalizeFailed { failure, .. } => Some(*failure),
                _ => None,
            })
            .collect()
    };
    // A settled copy seals its snapshot, and stops only for want of a
    // relay on this transport.
    let _ = drain(&rx);
    finalize(&state);
    assert_eq!(
        messages(&drain(&rx)),
        [ApiFailure::Local(ambre_core::LocalFailure::NoRelay)]
    );

    state.handle_send_update(doc, b"a".to_vec());
    let sent = signatures(&drain_ws(&ws_rx));
    let _ = drain(&rx);
    finalize(&state);
    assert_eq!(
        messages(&drain(&rx)),
        [ApiFailure::Local(ambre_core::LocalFailure::EditPending)],
        "it waits for the echo"
    );

    refuse_by_name(&mut state, doc, sent[0]);
    let _ = drain(&rx);
    finalize(&state);
    assert_eq!(
        ends(&drain(&rx)),
        vec![ambre_core::FinalizeEnd::Withdrawn],
        "it withdraws"
    );
}

/// `SYNC-156`: once a delta is refused by name, no later delta of its
/// document leaves. Neither a new edit nor one a refused clock sends again
/// gets out. The document opened afresh sends once more.
#[test]
fn a_document_with_a_refused_delta_sends_no_further_delta() {
    let (mut state, _rx, doc, key, sk, _snap) = setup();
    state.signing_key = Some(sk);
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    state.handle_send_update(doc, b"a".to_vec());
    state.handle_send_update(doc, b"b".to_vec());
    let sent = signatures(&drain_ws(&ws_rx));

    refuse_by_name(&mut state, doc, sent[0]);
    state.handle_send_update(doc, b"c".to_vec());
    state.handle_ws_message(WsServerMsg::ClockRefused {
        document_id: doc,
        clock: Seq::<DeltaAuthor>::new(2),
        expected: Seq::<DeltaAuthor>::new(1),
        signature: sent[1],
    });
    assert!(
        signatures(&drain_ws(&ws_rx)).is_empty(),
        "a delta left a document holding a refused one"
    );

    let reopened = SyncDocumentState::new(doc, key, DocType::Trame, crate::Existence::OnRelay);
    state.documents.insert(doc, reopened);
    state.handle_send_update(doc, b"d".to_vec());
    assert_eq!(signatures(&drain_ws(&ws_rx)).len(), 1);
}

/// The relay failed to sequence the delta signed `signature`.
fn fail_sequencing(
    state: &mut SyncState,
    doc: Id<Document>,
    signature: FixedBytes<Signature>,
) -> ambre_core::Seq<crate::generation::ResendTicket> {
    state.handle_ws_message(WsServerMsg::DeltaRefused {
        document_id: doc,
        signature,
        code: ambre_core::RefusalCode::InternalError,
    });
    state.resend_ticket.latest()
}

/// `SYNC-159`: a delta the relay failed to sequence waits for its timer.
/// Then the answer lifts the fence, and the delta leaves again at its own
/// clock with the one sent behind it. A stale timer sends nothing.
#[test]
fn a_delta_the_relay_failed_to_sequence_leaves_again_with_every_later_one() {
    let (mut state, rx, doc, key, sk, _snap) = setup();
    state.signing_key = Some(sk);
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    state.handle_send_update(doc, b"a".to_vec());
    state.handle_send_update(doc, b"b".to_vec());
    let sent = signatures(&drain_ws(&ws_rx));
    let _ = drain(&rx);

    let ticket = fail_sequencing(&mut state, doc, sent[0]);
    assert!(
        drain_ws(&ws_rx).is_empty(),
        "a failed delta left before its timer"
    );
    state.handle_sync_event(SyncEvent::ResendRetry {
        document_id: doc,
        ticket: ticket.next(),
    });
    assert!(drain_ws(&ws_rx).is_empty(), "a stale timer sent a delta");

    state.handle_sync_event(SyncEvent::ResendRetry {
        document_id: doc,
        ticket,
    });
    let mut msgs = drain_ws(&ws_rx);
    assert!(
        matches!(msgs.first(), Some(WsClientMsg::ClockResync { signature, .. }) if *signature == sent[0]),
        "the answer leaves first: {msgs:?}"
    );
    let resent = opened_updates(msgs.split_off(1), &[&key]);
    assert_eq!(
        resent,
        vec![(1, key.id(), b"a".to_vec()), (2, key.id(), b"b".to_vec())]
    );
    assert_eq!(state.documents[&doc].rekey.unconfirmed(), 2);
    assert!(
        drain(&rx).is_empty(),
        "a failure within the budget was reported"
    );
}

/// A replay timer and a resend timer count apart. Each starts from the same first ticket, and each fires its own work
/// alone: the replay asks the missing deltas, the resend lifts the fence.
#[test]
fn a_replay_timer_and_a_resend_timer_fire_their_own_work_alone() {
    let (mut state, _rx, doc, _key, sk, _snap) = setup();
    state.signing_key = Some(sk);
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    state.handle_send_update(doc, b"a".to_vec());
    let sent = signatures(&drain_ws(&ws_rx));
    let resend = fail_sequencing(&mut state, doc, sent[0]);
    state.handle_ws_message(WsServerMsg::ReplayStopped {
        document_id: doc,
        after_seq: Seq::<Relay>::new(0),
    });
    let replay = state.replay_ticket.latest();
    assert!(drain_ws(&ws_rx).is_empty(), "no timer fired yet");

    state.handle_sync_event(SyncEvent::ReplayRetry {
        document_id: doc,
        ticket: replay,
    });
    let asked = drain_ws(&ws_rx);
    assert!(
        matches!(asked.as_slice(), [WsClientMsg::RequestMissing { .. }]),
        "the replay timer asks the missing deltas alone: {asked:?}"
    );

    state.handle_sync_event(SyncEvent::ResendRetry {
        document_id: doc,
        ticket: resend,
    });
    let resent = drain_ws(&ws_rx);
    assert!(
        matches!(resent.first(), Some(WsClientMsg::ClockResync { signature, .. }) if *signature == sent[0]),
        "the resend timer lifts the fence: {resent:?}"
    );
    assert!(
        !resent
            .iter()
            .any(|m| matches!(m, WsClientMsg::RequestMissing { .. })),
        "the resend timer asks no replay"
    );
}

/// The states of the edits told since the last drain (`BUS-070`).
fn sendings(events: &[LogicEvent]) -> Vec<Sending> {
    events
        .iter()
        .filter_map(|event| match event {
            LogicEvent::Sending { sending, .. } => Some(*sending),
            _ => None,
        })
        .collect()
}

/// `SYNC-159`: a delta that keeps failing waits longer each time. Past the
/// budget the page hears once that the edits wait, and the worker goes on. The
/// echo of the delta ends it, and nothing was lost.
#[test]
fn a_delta_failing_past_the_budget_leaves_again_until_the_relay_takes_it() {
    let failure = ambre_core::Count::<ambre_core::Failures>::new;
    assert_eq!(resend_retry_delay(failure(1)), RESEND_RETRY_BASE);
    assert_eq!(
        resend_retry_delay(failure(2)),
        TimeSpan::<Ms>::new(2 * RESEND_RETRY_BASE.get())
    );
    for past in [RESEND_RETRY_LIMIT.incremented(), failure(1_000)] {
        assert_eq!(resend_retry_delay(past), RESEND_RETRY_PERIOD);
    }

    let (mut state, rx, doc, key, sk, _snap) = setup();
    state.signing_key = Some(sk);
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    state.handle_send_update(doc, b"a".to_vec());
    let mut frames = drain_ws(&ws_rx);
    let _ = drain(&rx);
    let mut told = Vec::new();
    for _ in 0..RESEND_RETRY_LIMIT.get() + 3 {
        let ticket = fail_sequencing(&mut state, doc, signatures(&frames)[0]);
        told.push(sendings(&drain(&rx)));
        state.handle_sync_event(SyncEvent::ResendRetry {
            document_id: doc,
            ticket,
        });
        frames = drain_ws(&ws_rx);
    }
    let mut expected = vec![vec![]; RESEND_RETRY_LIMIT.get() as usize + 3];
    expected[RESEND_RETRY_LIMIT.get() as usize] = vec![Sending::Retries];
    assert_eq!(told, expected);

    let Some(WsClientMsg::Update(echo)) = frames.pop() else {
        panic!("the delta left again");
    };
    state.receive_update(Seq::<Relay>::new(1), echo);
    assert_eq!(sendings(&drain(&rx)), [Sending::Flows]);
    assert_eq!(state.documents[&doc].rekey.unconfirmed(), 0);
    state.handle_send_update(doc, b"b".to_vec());
    assert_eq!(
        opened_updates(drain_ws(&ws_rx), &[&key]),
        [(2, key.id(), b"b".to_vec())]
    );
}

/// `SYNC-159`: the relay fails a delta and the one behind it. The wait keeps
/// the first, so both leave again.
#[test]
fn a_failure_behind_a_failed_delta_loses_none() {
    let (mut state, _rx, doc, key, sk, _snap) = setup();
    state.signing_key = Some(sk);
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    state.handle_send_update(doc, b"a".to_vec());
    state.handle_send_update(doc, b"b".to_vec());
    let sent = signatures(&drain_ws(&ws_rx));
    let ticket = fail_sequencing(&mut state, doc, sent[0]);
    fail_sequencing(&mut state, doc, sent[1]);
    let _ = drain_ws(&ws_rx);
    state.handle_sync_event(SyncEvent::ResendRetry {
        document_id: doc,
        ticket,
    });
    assert_eq!(
        opened_updates(drain_ws(&ws_rx), &[&key]),
        [(1, key.id(), b"a".to_vec()), (2, key.id(), b"b".to_vec())]
    );
}

/// `SYNC-426`: one operation past the bound of the relay never leaves, since
/// the relay would close the socket on it at each reconnect. The page hears
/// that the edits stopped, and the other documents go on.
#[test]
fn an_edit_past_the_bound_of_the_relay_never_leaves() {
    let (mut state, rx, doc, _key, sk, _snap) = setup();
    state.signing_key = Some(sk);
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    let past = usize::try_from(LARGEST_BODY.get()).expect("a size") + 1;
    state.handle_send_update(doc, vec![7; past]);
    state.handle_send_update(doc, b"next".to_vec());
    assert!(signatures(&drain_ws(&ws_rx)).is_empty(), "nothing leaves");
    assert_eq!(sendings(&drain(&rx)), [Sending::Stopped], "told once");
}

/// `SYNC-424`: with no socket, a sent delta the relay never took and each new
/// edit wait. Once a replay tells what the relay holds, they leave in order,
/// each once, a batch at a time.
#[test]
fn what_a_dropped_link_lost_leaves_after_the_replay_in_order() {
    let (mut state, rx, doc, key, sk, _snap) = setup();
    state.signing_key = Some(sk);
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx.clone());
    state.handle_send_update(doc, b"taken".to_vec());
    state.handle_send_update(doc, b"lost".to_vec());
    let mut sent = drain_ws(&ws_rx);
    sent.truncate(1);
    let Some(WsClientMsg::Update(taken)) = sent.pop() else {
        panic!("a delta left");
    };

    state.mock_ws_tx = None;
    state.handle_ws_disconnected(None, String::new());
    let typed = crate::rekey::UNCONFIRMED_LIMIT.get() + 2;
    for at in 0..typed {
        state.handle_send_update(doc, at.to_le_bytes().to_vec());
    }
    state.set_mock_ws(ws_tx);
    state.handle_send_update(doc, b"before the replay".to_vec());
    assert!(signatures(&drain_ws(&ws_rx)).is_empty());

    state.handle_ws_message(WsServerMsg::MissingUpdates {
        document_id: doc,
        updates: vec![SeqUpdate {
            seq: Seq::<Relay>::new(1),
            update: taken,
        }],
    });
    let mut left = Vec::new();
    let mut seq = 1;
    loop {
        let frames = drain_ws(&ws_rx);
        let batch = signatures(&frames).len();
        if batch == 0 {
            break;
        }
        assert!(batch <= crate::rekey::QUEUE_BATCH.to_usize());
        for frame in &frames {
            if let WsClientMsg::Update(echo) = frame {
                seq += 1;
                state.receive_update(Seq::<Relay>::new(seq), echo.clone());
            }
        }
        left.extend(opened_updates(frames, &[&key]));
        state.handle_sync_event(SyncEvent::QueueDue { document_id: doc });
    }
    let expected: Vec<_> = std::iter::once(b"lost".to_vec())
        .chain((0..typed).map(|at| at.to_le_bytes().to_vec()))
        .chain([b"before the replay".to_vec()])
        .zip(2..)
        .map(|(body, clock)| (clock, key.id(), body))
        .collect();
    assert_eq!(left, expected);
    assert!(state.documents[&doc].rekey.settled());
    assert!(sendings(&drain(&rx)).is_empty(), "the header says Offline");
}

/// `SYNC-147`: the relay asks for a clock below the delta it refused. The ones
/// between never reached it, and leave again first.
#[test]
fn a_clock_refusal_sends_again_the_deltas_the_relay_never_saw() {
    let (mut state, _rx, doc, key, sk, _snap) = setup();
    state.signing_key = Some(sk);
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    for body in [b"a", b"b", b"c"] {
        state.handle_send_update(doc, body.to_vec());
    }
    let sent = signatures(&drain_ws(&ws_rx));
    state.handle_ws_message(WsServerMsg::ClockRefused {
        document_id: doc,
        clock: Seq::<DeltaAuthor>::new(3),
        expected: Seq::<DeltaAuthor>::new(2),
        signature: sent[2],
    });
    assert_eq!(
        opened_updates(drain_ws(&ws_rx), &[&key]),
        [(2, key.id(), b"b".to_vec()), (3, key.id(), b"c".to_vec())]
    );
}

/// `SYNC-148`: the echo of another session's delta, under this user's key
/// and at the clock of a delta this session sent, confirms nothing. The
/// echo of this session's own delta does.
#[test]
fn the_echo_of_another_sessions_delta_confirms_nothing_here() {
    let (mut state, _rx, doc, key, sk, snap) = setup();
    state.signing_key = Some(sk.clone());
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    state.handle_send_update(doc, b"a".to_vec());
    let ours = drain_ws(&ws_rx);
    assert_eq!(state.documents[&doc].rekey.sent_len(), 1);

    let theirs = make_update(
        doc,
        snap,
        Seq::<DeltaAuthor>::new(1),
        b"other session",
        &key,
        &sk,
    );
    state.receive_update(Seq::<Relay>::new(1), theirs);
    assert_eq!(
        state.documents[&doc].rekey.sent_len(),
        1,
        "still unconfirmed"
    );

    let Some(WsClientMsg::Update(echo)) = ours.into_iter().next() else {
        panic!("an update left");
    };
    state.receive_update(Seq::<Relay>::new(2), echo);
    assert_eq!(state.documents[&doc].rekey.sent_len(), 0);
}

/// A frame refused while a rotation is owed waits for the rotation, then is
/// sealed again at its own clock under the new key. An edit made meanwhile
/// takes the next clock, and a late refusal of the first sealing sends
/// nothing (`SYNC-128`, `SYNC-129`).
#[test]
fn a_frame_refused_for_an_owed_rotation_is_sent_again_at_its_clock() {
    let (mut state, _rx, doc, k1, sk, _snap) = setup();
    state.signing_key = Some(sk);
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);

    state.handle_send_update(doc, b"a".to_vec());
    assert_eq!(
        sent_updates(&ws_rx, &[&k1]),
        vec![(1, k1.id(), b"a".to_vec())]
    );

    state.handle_ws_message(WsServerMsg::KeyRefused {
        document_id: doc,
        key_id: k1.id(),
        clock: Seq::<DeltaAuthor>::new(1),
    });
    state.handle_send_update(doc, b"b".to_vec());
    assert!(drain_ws(&ws_rx).is_empty(), "nothing leaves before the key");

    let k2 = DocumentKey::generate();
    let link = pipeline::seal_link(
        doc,
        &k1,
        &k2,
        ambre_protocol::LogHead::EMPTY,
        state.signing_key.as_ref().unwrap(),
    )
    .unwrap();
    state.handle_sync_event(SyncEvent::DebtSettled {
        document_id: doc,
        new_doc_key: crate::vouched::Vouched::assumed(k2.clone()),
        link,
        departed: None,
    });
    assert_eq!(
        sent_updates(&ws_rx, &[&k1, &k2]),
        vec![(1, k2.id(), b"a".to_vec()), (2, k2.id(), b"b".to_vec())]
    );

    state.handle_ws_message(WsServerMsg::KeyRefused {
        document_id: doc,
        key_id: k1.id(),
        clock: Seq::<DeltaAuthor>::new(1),
    });
    assert!(drain_ws(&ws_rx).is_empty(), "a late refusal is stale");
}

/// `SYNC-396`, `SYNC-397`: a member left a private channel, so its `meta` owes a rotation
/// and the relay refuses a delta of its segment. The debt is paid on `meta`,
/// and the key it installs there reaches the segment, whose delta leaves
/// again. A payment that fails leaves both owing, and a paid key that another
/// member chose reaches the segment the same way.
#[test]
fn a_segment_refused_for_a_debt_pays_it_on_the_meta_of_its_channel() {
    for (paid_here, fails_first) in [(true, false), (true, true), (false, false)] {
        let (mut state, _rx, segment, k1, sk, _snap) = setup();
        state.signing_key = Some(sk);
        let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
        state.set_mock_ws(ws_tx);
        let meta = Id::<ambre_core::id::Meta>::mint();
        let log = meta.document_id();
        for document in [log, segment] {
            let doc_state = SyncDocumentState::new(
                document,
                k1.clone(),
                DocType::Murmure,
                crate::Existence::OnRelay,
            );
            state.documents.insert(document, doc_state);
            state.session_nonces.insert(document, TEST_NONCE);
            state.channel_metas.insert(document, meta);
        }
        state.handle_send_update(segment, b"a".to_vec());
        let _ = drain_ws(&ws_rx);

        // No event queue runs here, so the payment itself cannot start.
        state.handle_ws_message(WsServerMsg::KeyRefused {
            document_id: segment,
            key_id: k1.id(),
            clock: Seq::<DeltaAuthor>::new(1),
        });
        assert!(state.documents[&log].rekey.owes(), "the meta owes it");
        if fails_first {
            state.handle_sync_event(SyncEvent::DebtUnsettled {
                document_id: log,
                message: "offline".to_owned(),
            });
        }
        state.handle_send_update(segment, b"b".to_vec());
        assert!(drain_ws(&ws_rx).is_empty(), "nothing leaves before the key");

        let k2 = DocumentKey::generate();
        let link = pipeline::seal_link(
            log,
            &k1,
            &k2,
            ambre_protocol::LogHead::EMPTY,
            state.signing_key.as_ref().unwrap(),
        )
        .unwrap();
        let new_doc_key = crate::vouched::Vouched::assumed(k2.clone());
        state.handle_sync_event(if paid_here {
            SyncEvent::DebtSettled {
                document_id: log,
                new_doc_key,
                link,
                departed: None,
            }
        } else {
            SyncEvent::KeyRotated {
                document_id: log,
                new_doc_key,
                links: vec![link],
                departed: None,
            }
        });
        assert_eq!(
            sent_updates(&ws_rx, &[&k1, &k2]),
            vec![(1, k2.id(), b"a".to_vec()), (2, k2.id(), b"b".to_vec())]
        );
        for document in [log, segment] {
            assert!(!state.documents[&document].rekey.owes(), "paid once");
        }
    }
}

/// `SYNC-355`, audit `W600`: a rotated key fetched while the document was
/// closed ran no check of an open. Once the document is open, that key never
/// becomes current.
#[test]
fn a_key_fetched_before_the_open_is_never_installed_unchecked() {
    let (mut state, _rx, doc, k1, _sk, _snap) = setup();
    let chosen = DocumentKey::generate();
    state.handle_sync_event(SyncEvent::UncheckedKeyRotated {
        document_id: doc,
        new_doc_key: chosen.clone(),
    });
    let current = state.documents.get(&doc).map(|d| d.doc_key.id());
    assert_eq!(current, Some(k1.id()), "the key of the open stays");
    assert_ne!(current, Some(chosen.id()));
}

/// A refusal that names a key older than the current one is answered at
/// once. The frame is sealed again under the current key, at its clock
/// (`SYNC-129`).
#[test]
fn a_frame_refused_under_an_older_key_is_sent_again_at_once() {
    let (mut state, _rx, doc, k1, sk, _snap) = setup();
    state.signing_key = Some(sk);
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);

    state.handle_send_update(doc, b"a".to_vec());
    let k2 = DocumentKey::generate();
    state.handle_sync_event(SyncEvent::KeyRotated {
        document_id: doc,
        new_doc_key: crate::vouched::Vouched::assumed(k2.clone()),
        links: Vec::new(),
        departed: None,
    });
    let _ = drain_ws(&ws_rx);

    state.handle_ws_message(WsServerMsg::KeyRefused {
        document_id: doc,
        key_id: k1.id(),
        clock: Seq::<DeltaAuthor>::new(1),
    });
    assert_eq!(
        sent_updates(&ws_rx, &[&k1, &k2]),
        vec![(1, k2.id(), b"a".to_vec())]
    );
}

/// The rotation notice closes nothing (`SYNC-081`), and taking on the new
/// key installs it and caches the previous one (`SYNC-080`). The document
/// stays open throughout, and no departure reaches the Logic thread.
#[test]
fn a_rotation_installs_the_new_key_and_keeps_the_document_open() {
    let (mut state, rx, doc, k1, sk, snap) = setup();
    state.handle_ws_message(WsServerMsg::KeyRotationRequired { document_id: doc });
    assert!(state.documents.contains_key(&doc));

    let k2 = DocumentKey::generate();
    state.handle_sync_event(SyncEvent::KeyRotated {
        document_id: doc,
        new_doc_key: crate::vouched::Vouched::assumed(k2.clone()),
        links: Vec::new(),
        departed: None,
    });
    let doc_state = &state.documents[&doc];
    assert_eq!(doc_state.doc_key.id(), k2.id());
    let cached: Vec<_> = doc_state.old_keys.iter().map(DocumentKey::id).collect();
    assert_eq!(cached, vec![k1.id()]);
    let late = make_update(doc, snap, Seq::<DeltaAuthor>::new(1), b"late", &k1, &sk);
    assert_eq!(
        doc_state
            .open_signed_update(&late, Seq::<Relay>::new(1))
            .unwrap()
            .payload,
        b"late"
    );
    let departed = drain(&rx).into_iter().any(|e| {
        matches!(
            e,
            LogicEvent::MemberRevoked { .. } | LogicEvent::ApiError { .. }
        )
    });
    assert!(!departed, "a rotation reports no departure");
}

/// Holds `SYNC-213`: a rotation that names a key the current one
/// replaced installs nothing. The relay served K1 again with no link,
/// and K2 stays current, whether K1 sits in the cache or down the chain.
#[test]
fn a_rotation_back_to_a_replaced_key_is_refused() {
    let (mut state, _rx, doc, k1, _sk, _snap) = setup();
    let k2 = DocumentKey::generate();
    state.handle_sync_event(SyncEvent::KeyRotated {
        document_id: doc,
        new_doc_key: crate::vouched::Vouched::assumed(k2.clone()),
        links: Vec::new(),
        departed: None,
    });
    state.handle_sync_event(SyncEvent::KeyRotated {
        document_id: doc,
        new_doc_key: crate::vouched::Vouched::assumed(k1.clone()),
        links: Vec::new(),
        departed: None,
    });
    let doc_state = &state.documents[&doc];
    assert_eq!(doc_state.doc_key.id(), k2.id());
    // Down the chain alone: the cache no longer holds K1.
    let doc_state = state.documents.get_mut(&doc).unwrap();
    doc_state.old_keys.clear();
    let signing = ed25519_dalek::SigningKey::from_bytes(&[5; 32]);
    let link = crate::pipeline::seal_link(doc, &k1, &k2, ambre_protocol::LogHead::EMPTY, &signing)
        .unwrap();
    doc_state.chain.push(link);
    state.handle_sync_event(SyncEvent::KeyRotated {
        document_id: doc,
        new_doc_key: crate::vouched::Vouched::assumed(k1.clone()),
        links: Vec::new(),
        departed: None,
    });
    assert_eq!(state.documents[&doc].doc_key.id(), k2.id());
}

/// Holds `SYNC-223`. The relay answers each listing settled. A walk that
/// holds a departure past the one the current key was checked against
/// leaves an editor owing, and a viewer nothing. A payment the relay
/// answers with the current key leaves the debt standing. Only a fresh
/// key checked against that departure pays it, and the same walk then
/// owes nothing more.
#[test]
fn a_departure_the_relay_calls_settled_still_owes_a_rotation() {
    let left = Some(ambre_core::Seq::<ambre_protocol::LogPlaces>::nth(3));
    let answer = |doc, asked, departed| SyncEvent::DocumentMembersReady {
        id: None,
        asked: ambre_core::Seq::nth(asked),
        document_id: doc,
        word: Default::default(),
        rotation_owed: ambre_core::RotationDebt::Settled,
        members: Vec::new(),
        signing_keys: Vec::new(),
        heads: Default::default(),
        writers: Default::default(),
        departed,
        revoked: None,
        root: Default::default(),
    };
    let (mut viewer, _rx, doc, _k, _sk, _snap) = setup();
    viewer.documents.get_mut(&doc).unwrap().role = Role::Viewer;
    viewer.handle_sync_event(answer(doc, 1, left));
    assert!(
        !viewer.documents[&doc].rekey.owes(),
        "a viewer seals nothing"
    );

    let (mut state, _rx, doc, k1, _sk, _snap) = setup();
    state.handle_sync_event(answer(doc, 1, None));
    assert!(!state.documents[&doc].rekey.owes());
    state.handle_sync_event(answer(doc, 2, left));
    assert!(state.documents[&doc].rekey.owes(), "the leaver holds k1");

    // The payment met a settled answer, and the relay served k1 again.
    state.handle_sync_event(SyncEvent::KeyRotated {
        document_id: doc,
        new_doc_key: crate::vouched::Vouched::assumed(k1.clone()),
        links: Vec::new(),
        departed: left,
    });
    assert_eq!(state.documents[&doc].doc_key.id(), k1.id());
    assert!(state.documents[&doc].rekey.owes(), "k1 pays no debt");

    let k2 = DocumentKey::generate();
    state.handle_sync_event(SyncEvent::KeyRotated {
        document_id: doc,
        new_doc_key: crate::vouched::Vouched::assumed(k2.clone()),
        links: Vec::new(),
        departed: left,
    });
    assert_eq!(state.documents[&doc].doc_key.id(), k2.id());
    assert!(!state.documents[&doc].rekey.owes());
    state.handle_sync_event(answer(doc, 3, left));
    assert!(!state.documents[&doc].rekey.owes(), "k2 postdates it");
}

/// Holds `SYNC-224`. An editor seals under `k0` when a walk holds a revoke
/// that installed `k1`, and the relay withholds the rotation. Every edit
/// then waits, and no payment starts. The relay serving `k0` again, or a
/// key whose link leads back to `k0` alone, ends nothing. `k1` ends the
/// wait, and the held edit leaves under it at the next clock. A walk
/// whose revoke the current key leads to holds nothing, and a viewer
/// holds nothing either.
#[test]
fn a_revoke_whose_key_is_withheld_holds_every_edit() {
    let place = ambre_core::Seq::<ambre_protocol::LogPlaces>::nth(4);
    let answer = |doc, asked, key: &DocumentKey| SyncEvent::DocumentMembersReady {
        id: None,
        asked: ambre_core::Seq::nth(asked),
        document_id: doc,
        word: Default::default(),
        rotation_owed: ambre_core::RotationDebt::Settled,
        members: Vec::new(),
        signing_keys: Vec::new(),
        heads: Default::default(),
        writers: Default::default(),
        departed: None,
        revoked: Some(membership_log::NamedKey {
            place,
            key: key.id(),
        }),
        root: Default::default(),
    };
    let rotated = |doc, key: &DocumentKey, links| SyncEvent::KeyRotated {
        document_id: doc,
        new_doc_key: crate::vouched::Vouched::assumed(key.clone()),
        links,
        departed: None,
    };
    let k1 = DocumentKey::generate();

    let (mut viewer, _rx, doc, _k0, _sk, _snap) = setup();
    viewer.documents.get_mut(&doc).unwrap().role = Role::Viewer;
    viewer.handle_sync_event(answer(doc, 1, &k1));
    assert!(
        !viewer.documents[&doc].rekey.owes(),
        "a viewer seals nothing"
    );

    let (mut state, _rx, doc, k0, sk, _snap) = setup();
    state.signing_key = Some(sk);
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    state.handle_send_update(doc, b"a".to_vec());
    assert_eq!(
        sent_updates(&ws_rx, &[&k0]),
        vec![(1, k0.id(), b"a".to_vec())]
    );

    state.handle_sync_event(answer(doc, 1, &k1));
    state.handle_send_update(doc, b"b".to_vec());
    assert!(drain_ws(&ws_rx).is_empty(), "the revoked member holds k0");

    state.handle_sync_event(rotated(doc, &k0, Vec::new()));
    let astray = DocumentKey::generate();
    let sk = state.signing_key.clone().unwrap();
    let from_k0 =
        pipeline::seal_link(doc, &k0, &astray, ambre_protocol::LogHead::EMPTY, &sk).unwrap();
    state.handle_sync_event(rotated(doc, &astray, vec![from_k0]));
    assert_eq!(state.documents[&doc].doc_key.id(), k0.id());
    assert!(drain_ws(&ws_rx).is_empty(), "no key past k1 came");

    let link = pipeline::seal_link(doc, &k0, &k1, ambre_protocol::LogHead::EMPTY, &sk).unwrap();
    state.handle_sync_event(rotated(doc, &k1, vec![link]));
    assert_eq!(
        sent_updates(&ws_rx, &[&k0, &k1]),
        vec![(2, k1.id(), b"b".to_vec())]
    );
    state.handle_sync_event(answer(doc, 2, &k1));
    state.handle_send_update(doc, b"c".to_vec());
    assert_eq!(
        sent_updates(&ws_rx, &[&k1]),
        vec![(3, k1.id(), b"c".to_vec())],
        "k1 follows the revoke"
    );
}

/// Holds `SYNC-224`. The wait for the key a revoke installed ends on a
/// later key too, when its link leads back to that key.
#[test]
fn a_key_past_the_withheld_revoke_ends_the_wait() {
    let (mut state, _rx, doc, k0, sk, _snap) = setup();
    state.signing_key = Some(sk.clone());
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    let k1 = DocumentKey::generate();
    let k2 = DocumentKey::generate();
    state.handle_sync_event(SyncEvent::DocumentMembersReady {
        id: None,
        asked: ambre_core::Seq::nth(1),
        document_id: doc,
        word: Default::default(),
        rotation_owed: ambre_core::RotationDebt::Settled,
        members: Vec::new(),
        signing_keys: Vec::new(),
        heads: Default::default(),
        writers: Default::default(),
        departed: None,
        revoked: Some(membership_log::NamedKey {
            place: ambre_core::Seq::nth(4),
            key: k1.id(),
        }),
        root: Default::default(),
    });
    state.handle_send_update(doc, b"a".to_vec());
    assert!(drain_ws(&ws_rx).is_empty());

    let links = vec![
        pipeline::seal_link(doc, &k0, &k1, ambre_protocol::LogHead::EMPTY, &sk).unwrap(),
        pipeline::seal_link(doc, &k1, &k2, ambre_protocol::LogHead::EMPTY, &sk).unwrap(),
    ];
    state.handle_sync_event(SyncEvent::KeyRotated {
        document_id: doc,
        new_doc_key: crate::vouched::Vouched::assumed(k2.clone()),
        links,
        departed: None,
    });
    assert_eq!(
        sent_updates(&ws_rx, &[&k2]),
        vec![(1, k2.id(), b"a".to_vec())]
    );
}

/// The cache of previous keys holds ten (`SYNC-044`). Eleven rotations
/// keep the ten latest previous keys, newest first, and the first key
/// no longer opens anything without a link.
#[test]
fn the_previous_key_cache_holds_ten() {
    let (mut state, _rx, doc, first, _sk, _snap) = setup();
    let mut held = vec![first.clone()];
    for _ in 0..11 {
        let next = DocumentKey::generate();
        state.handle_sync_event(SyncEvent::KeyRotated {
            document_id: doc,
            new_doc_key: crate::vouched::Vouched::assumed(next.clone()),
            links: Vec::new(),
            departed: None,
        });
        held.push(next);
    }
    let doc_state = &state.documents[&doc];
    let cached: Vec<_> = doc_state.old_keys.iter().map(DocumentKey::id).collect();
    let expected: Vec<_> = held[1..11].iter().rev().map(DocumentKey::id).collect();
    assert_eq!(cached, expected);
    assert!(doc_state.key_named(first.id()).is_none());
}

/// A copy opens under the signing key of whoever wrapped it, never under
/// its holder's (`SYNC-034`). A row that names the holder as its wrapper, or
/// names no wrapper, opens only a copy the holder wrapped itself.
#[test]
fn a_copy_unwraps_against_its_wrapper_and_never_its_holder() {
    let me = Id::<User>::mint();
    let my_xk = ambre_crypto::MasterSeed::from_array([3; 32]).derive_exchange_key();
    let peer_xk = ambre_crypto::MasterSeed::from_array([4; 32]).derive_exchange_key();
    let doc_key = DocumentKey::generate();
    // The row `wrapper` wrapped, its wrapper field rewritten to `named`.
    let unwrapped = |wrapper: &x25519_dalek::StaticSecret,
                     named: Option<Option<FixedBytes<ambre_core::PublicKey>>>| {
        let mut row = member_row(me, &my_xk, wrapper, &doc_key, ambre_core::Role::Editor);
        if let Some(named) = named {
            row.wrapper_signing_pub_key = named.map(http::ServedKey::of).unwrap_or_default();
        }
        SyncState::unwrap_document_key(&my_xk, ROWS_DOC, &[row])
            .map(|key| key.id())
            .ok()
    };
    let mine = crate::sharing::test_signing(&crate::sharing::own_exchange_key(&my_xk));

    assert_eq!(unwrapped(&peer_xk, None), Some(doc_key.id()));
    assert!(unwrapped(&peer_xk, Some(Some(mine))).is_none());
    assert!(unwrapped(&peer_xk, Some(None)).is_none());
    assert_eq!(unwrapped(&my_xk, Some(Some(mine))), Some(doc_key.id()));
    assert_eq!(unwrapped(&my_xk, Some(None)), Some(doc_key.id()));
}

/// Every refusal of a live frame reaches the Logic thread as one warning
/// naming the document (`SYNC-091`). Its code names the check that
/// failed, so a missed re-key reads apart from a corrupt frame.
#[test]
fn every_refused_frame_reaches_logic_as_a_warning() {
    let (mut state, rx, doc, key, sk, snap) = setup();
    let mut unsigned = make_update(doc, snap, Seq::<DeltaAuthor>::new(1), b"a", &key, &sk);
    unsigned.signature = FixedBytes::from_array([0; 64]);
    let stranger = DocumentKey::generate();
    let under_stranger = make_update(doc, snap, Seq::<DeltaAuthor>::new(2), b"b", &stranger, &sk);
    let mut corrupt = make_update(doc, snap, Seq::<DeltaAuthor>::new(3), b"c", &key, &sk);
    corrupt.commitment_tag = FixedBytes::from_array([0; 32]);

    let mut messages = Vec::new();
    for (seq, update) in [(1, unsigned), (2, under_stranger), (3, corrupt)] {
        state.receive_update(Seq::<Relay>::new(seq), update);
        match drain(&rx).as_slice() {
            [LogicEvent::SyncWarning { document_id, code }] if *document_id == doc => {
                messages.push(*code)
            }
            other => panic!("one warning per refused frame, got {other:?}"),
        }
    }
    assert_ne!(messages[0], messages[1]);
    assert_ne!(messages[1], messages[2]);
}

/// A writer that opens a document owing a rotation sends nothing before it
/// pays; a reader records no debt (`SYNC-128`).
#[test]
fn a_writer_opening_an_owed_document_pays_before_its_first_frame() {
    for (role, held) in [(Role::Editor, true), (Role::Viewer, false)] {
        let (mut state, _rx, _doc, _k, sk, _snap) = setup();
        state.signing_key = Some(sk);
        let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
        state.set_mock_ws(ws_tx);
        let doc = Id::<Document>::mint();
        state.handle_sync_event(SyncEvent::OpenDocumentReady {
            document_id: doc,
            doc_key: crate::vouched::Vouched::assumed(DocumentKey::generate()),
            snapshot_payload: None,
            snapshot_id: Id::<Snapshot>::genesis(doc),
            covered_seq: Seq::<Relay>::new(0),
            answer: crate::document::SnapshotAnswer::Unproven,
            held_snapshot: None,
            fallback: None,
            doc_type: DocType::Trame,
            existence: crate::Existence::OnRelay,
            signing_keys: Vec::new(),
            role,
            rotation_owed: ambre_core::RotationDebt::Owed,
            links: Vec::new(),
            writers: Default::default(),
            departed: None,
        });
        let _ = drain_ws(&ws_rx);
        state.session_nonces.insert(doc, TEST_NONCE);
        state.handle_send_update(doc, b"a".to_vec());
        assert_eq!(drain_ws(&ws_rx).is_empty(), held, "{role:?}");
    }
}

/// Holds `SYNC-024`: each update takes a clock above every one this client
/// used. A reopened document starts again from the echoes of its own
/// frames, never from one.
#[test]
fn each_update_takes_a_clock_above_every_one_used() {
    let (mut state, _rx, doc, key, sk, snap) = setup();
    state.signing_key = Some(sk.clone());
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);

    state.handle_send_update(doc, b"a".to_vec());
    state.handle_send_update(doc, b"b".to_vec());
    let clocks: Vec<u64> = sent_updates(&ws_rx, &[&key])
        .into_iter()
        .map(|(clock, ..)| clock)
        .collect();
    assert_eq!(clocks, [1, 2]);

    // A reload forgets the counter; the replay echoes the two frames back.
    state.documents.insert(
        doc,
        SyncDocumentState::new(doc, key.clone(), DocType::Trame, crate::Existence::OnRelay),
    );
    state.receive_update(
        Seq::<Relay>::new(1),
        make_update(doc, snap, Seq::<DeltaAuthor>::new(1), b"a", &key, &sk),
    );
    state.receive_update(
        Seq::<Relay>::new(2),
        make_update(doc, snap, Seq::<DeltaAuthor>::new(2), b"b", &key, &sk),
    );
    state.handle_send_update(doc, b"c".to_vec());
    assert_eq!(
        sent_updates(&ws_rx, &[&key]),
        vec![(3, key.id(), b"c".to_vec())]
    );
}

/// Holds `SYNC-085`: an open sends a history request and no update, with
/// or without a snapshot to read.
#[test]
fn an_open_sends_no_update() {
    for with_snapshot in [false, true] {
        let (mut state, _rx, _doc, _key, sk, _snap) = setup();
        state.signing_key = Some(sk.clone());
        let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
        state.set_mock_ws(ws_tx);
        let doc = Id::<Document>::mint();
        let key = DocumentKey::generate();
        let snapshot_id = Id::<Snapshot>::mint();
        let blob = with_snapshot.then(|| {
            snapshot_blob(
                doc,
                served(snapshot_id, u64::from(with_snapshot)),
                b"s",
                &key,
                &sk,
            )
        });
        state.handle_sync_event(SyncEvent::OpenDocumentReady {
            document_id: doc,
            doc_key: crate::vouched::Vouched::assumed(key),
            snapshot_payload: blob.map(|blob| started(blob, &sk)),
            snapshot_id: if with_snapshot {
                snapshot_id
            } else {
                Id::<Snapshot>::genesis(doc)
            },
            covered_seq: Seq::<Relay>::new(u64::from(with_snapshot)),
            answer: crate::document::SnapshotAnswer::Unproven,
            held_snapshot: None,
            fallback: None,
            doc_type: DocType::Trame,
            existence: crate::Existence::OnRelay,
            signing_keys: Vec::new(),
            role: Role::Owner,
            rotation_owed: ambre_core::RotationDebt::Settled,
            links: Vec::new(),
            writers: Default::default(),
            departed: None,
        });
        let sent = drain_ws(&ws_rx);
        assert!(
            sent.iter()
                .any(|m| matches!(m, WsClientMsg::RequestMissing { .. })),
            "the open asks for the history"
        );
        assert!(
            !sent.iter().any(|m| matches!(m, WsClientMsg::Update(_))),
            "the open sent an update: {sent:?}"
        );
    }
}

/// `SYNC-087`: the record of applied numbers keeps the latest
/// `APPLIED_WINDOW` of them. The oldest leaves once the window is full,
/// and every number inside it still counts as applied.
#[test]
fn the_applied_window_keeps_the_latest_numbers() {
    let mut doc = SyncDocumentState::new(
        Id::<Document>::mint(),
        DocumentKey::generate(),
        DocType::Prose,
        crate::Existence::LocalOnly,
    );
    let window = u64::from(crate::APPLIED_WINDOW.get());
    for seq in 1..=window + 1 {
        assert!(doc.first_arrival(Seq::<Relay>::new(seq)));
    }
    assert_eq!(doc.ingested.len(), crate::APPLIED_WINDOW.get() as usize);
    assert!(
        !doc.first_arrival(Seq::<Relay>::new(2)),
        "inside the window"
    );
    assert!(doc.first_arrival(Seq::<Relay>::new(1)), "left the window");
}

/// Holds `SYNC-087`: a reconnect replay that overlaps a broadcast already
/// received delivers the overlap once. A copy held in quarantine is not
/// held a second time either.
#[test]
fn a_reconnect_replay_applies_nothing_twice() {
    let (mut state, rx, doc, key, sk, snap) = setup();
    let update = |seq: u64, parent| SeqUpdate {
        seq: Seq::<Relay>::new(seq),
        update: make_update(
            doc,
            parent,
            Seq::<DeltaAuthor>::new(seq),
            &[seq as u8],
            &key,
            &sk,
        ),
    };
    state.handle_ws_message(WsServerMsg::Update {
        seq: Seq::<Relay>::new(3),
        update: update(3, snap).update,
    });
    state.handle_ws_message(WsServerMsg::MissingUpdates {
        document_id: doc,
        updates: vec![update(2, snap), update(3, snap)],
    });
    let delivered: Vec<Vec<u8>> = drain(&rx)
        .into_iter()
        .flat_map(|e| match e {
            LogicEvent::RemoteUpdate { delta, .. } => vec![delta.payload.into_bytes()],
            LogicEvent::RemoteUpdateBatch { deltas, .. } => {
                deltas.into_iter().map(|d| d.payload.into_bytes()).collect()
            }
            _ => Vec::new(),
        })
        .collect();
    assert_eq!(delivered, [vec![3], vec![2]]);

    let parent = Id::<Snapshot>::mint();
    state.receive_update(Seq::<Relay>::new(9), update(9, parent).update);
    state.receive_update(Seq::<Relay>::new(9), update(9, parent).update);
    assert_eq!(state.documents[&doc].quarantine_len().get(), 1);
}

/// `SYNC-203`: a replay the relay files under another document delivers
/// nothing of an update sealed for this one, under either document.
#[test]
fn a_replay_filed_under_another_document_delivers_nothing() {
    let (mut state, rx, doc, key, sk, snap) = setup();
    let other = Id::<Document>::mint();
    state.handle_ws_message(WsServerMsg::MissingUpdates {
        document_id: other,
        updates: vec![SeqUpdate {
            seq: Seq::<Relay>::new(1),
            update: make_update(doc, snap, Seq::<DeltaAuthor>::new(1), b"A", &key, &sk),
        }],
    });
    let delivered = drain(&rx)
        .into_iter()
        .filter(|e| {
            matches!(
                e,
                LogicEvent::RemoteUpdate { .. } | LogicEvent::RemoteUpdateBatch { .. }
            )
        })
        .count();
    assert_eq!(delivered, 0);
    // The same update, filed under its own document, still delivers.
    state.handle_ws_message(WsServerMsg::MissingUpdates {
        document_id: doc,
        updates: vec![SeqUpdate {
            seq: Seq::<Relay>::new(1),
            update: make_update(doc, snap, Seq::<DeltaAuthor>::new(1), b"A", &key, &sk),
        }],
    });
    assert!(drain(&rx).into_iter().any(|e| matches!(
        e,
        LogicEvent::RemoteUpdateBatch { document_id, .. } if document_id == doc
    )));
}

/// `SYNC-027`: a replay of several deltas reaches the Logic thread as one
/// batch, in the order of their numbers, and as no single event.
#[test]
fn a_history_replay_reaches_logic_as_one_batch() {
    let (mut state, rx, doc, key, sk, snap) = setup();
    let updates = (1..=5)
        .map(|seq| SeqUpdate {
            seq: Seq::<Relay>::new(seq),
            update: make_update(
                doc,
                snap,
                Seq::<DeltaAuthor>::new(seq),
                &[seq as u8],
                &key,
                &sk,
            ),
        })
        .collect();
    state.handle_ws_message(WsServerMsg::MissingUpdates {
        document_id: doc,
        updates,
    });
    let deltas: Vec<Vec<Vec<u8>>> = drain(&rx)
        .into_iter()
        .filter_map(|e| match e {
            LogicEvent::RemoteUpdate { .. } => Some(Vec::new()),
            LogicEvent::RemoteUpdateBatch { deltas, .. } => {
                Some(deltas.into_iter().map(|d| d.payload.into_bytes()).collect())
            }
            _ => None,
        })
        .collect();
    assert_eq!(deltas, [vec![vec![1], vec![2], vec![3], vec![4], vec![5]]]);
}

/// `SYNC-025`: after a reload, the relay's echo of this client's own
/// update carries its clock forward. The next frame takes the clock after
/// it. A peer's higher clock moves nothing.
#[test]
fn a_reload_takes_its_clock_from_the_echo_of_its_own_update() {
    let (mut state, _rx, doc, key, sk, snap) = setup();
    state.signing_key = Some(sk.clone());
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    let peer = MasterSeed::generate().derive_signing_key();
    state.receive_update(
        Seq::<Relay>::new(1),
        make_update(doc, snap, Seq::<DeltaAuthor>::new(41), b"mine", &key, &sk),
    );
    state.receive_update(
        Seq::<Relay>::new(2),
        make_update(doc, snap, Seq::<DeltaAuthor>::new(99), b"peer", &key, &peer),
    );
    assert_eq!(
        state.documents[&doc].local_clock,
        Seq::<DeltaAuthor>::new(41)
    );

    state.handle_command(SyncCommand::SendUpdate {
        document_id: doc,
        payload: b"next".to_vec().into(),
        summary: None,
    });
    let clocks: Vec<u64> = drain_ws(&ws_rx)
        .into_iter()
        .filter_map(|m| match m {
            WsClientMsg::Update(u) => Some(u.public_data.clock.get()),
            _ => None,
        })
        .collect();
    assert_eq!(clocks, [42]);
}

/// Holds `SYNC-032`: an update held in quarantine is not opened on arrival.
/// One sealed under a key this client lacks would fail to open, and its
/// arrival raises no failure.
#[test]
fn a_quarantined_update_is_not_opened_on_arrival() {
    let (mut state, rx, doc, _key, sk, _snap) = setup();
    let stranger = DocumentKey::generate();
    let update = make_update(
        doc,
        Id::<Snapshot>::mint(),
        Seq::<DeltaAuthor>::new(1),
        b"x",
        &stranger,
        &sk,
    );
    state.receive_update(past_a_hole(1), update);
    assert_eq!(state.documents[&doc].quarantine_len().get(), 1);
    assert!(drain(&rx).is_empty(), "the arrival opened the update");
}

/// Holds `SYNC-079`: a revoke swaps the key and changes no content. The
/// worker sends no delta or snapshot for it, tells the document nothing
/// new, and what was written before still opens to the same bytes.
#[test]
fn a_revoke_changes_no_content() {
    let (mut state, rx, doc, k1, sk, snap) = setup();
    state.signing_key = Some(sk.clone());
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    let before = make_update(doc, snap, Seq::<DeltaAuthor>::new(1), b"hello", &k1, &sk);
    state.receive_update(Seq::<Relay>::new(1), before.clone());
    let _ = drain(&rx);

    let k2 = DocumentKey::generate();
    let link = pipeline::seal_link(doc, &k1, &k2, ambre_protocol::LogHead::EMPTY, &sk).unwrap();
    state.handle_sync_event(SyncEvent::RevocationComplete {
        id: ambre_bus::next_request(),
        document_id: doc,
        new_doc_key: crate::vouched::Vouched::assumed(k2.clone()),
        link,
    });

    assert!(drain_ws(&ws_rx).is_empty(), "the revoke sent a frame");
    let content = drain(&rx).into_iter().find(|e| {
        matches!(
            e,
            LogicEvent::RemoteUpdate { .. }
                | LogicEvent::RemoteUpdateBatch { .. }
                | LogicEvent::RemoteSnapshot { .. }
        )
    });
    assert!(
        content.is_none(),
        "the revoke changed the content: {content:?}"
    );
    let doc_state = &state.documents[&doc];
    assert_eq!(doc_state.doc_key.id(), k2.id());
    assert_eq!(
        doc_state
            .open_signed_update(&before, Seq::<Relay>::new(1))
            .unwrap()
            .payload,
        b"hello"
    );
}

/// `SYNC-168`: each rotation this client makes reaches Logic, a revoke
/// as well as an owed rotation it paid.
#[test]
fn each_rotation_this_client_makes_reaches_logic() {
    let (mut state, rx, doc, k1, sk, _snap) = setup();
    state.signing_key = Some(sk.clone());
    let rotated = |rx: &ambre_bus::conduit::Receiver<LogicEvent>| {
        drain(rx)
            .into_iter()
            .filter(|e| matches!(e, LogicEvent::KeyRotated { document_id } if *document_id == doc))
            .count()
    };

    let k2 = DocumentKey::generate();
    state.handle_sync_event(SyncEvent::RevocationComplete {
        id: ambre_bus::next_request(),
        document_id: doc,
        new_doc_key: crate::vouched::Vouched::assumed(k2.clone()),
        link: pipeline::seal_link(doc, &k1, &k2, ambre_protocol::LogHead::EMPTY, &sk).unwrap(),
    });
    assert_eq!(rotated(&rx), 1, "a revoke");

    let k3 = DocumentKey::generate();
    state.handle_sync_event(SyncEvent::DebtSettled {
        document_id: doc,
        new_doc_key: crate::vouched::Vouched::assumed(k3.clone()),
        link: pipeline::seal_link(doc, &k2, &k3, ambre_protocol::LogHead::EMPTY, &sk).unwrap(),
        departed: None,
    });
    assert_eq!(rotated(&rx), 1, "an owed rotation paid");
}

/// Holds `SYNC-048`: a revoke and an owed rotation paid each ask the
/// Logic thread for one snapshot. The snapshot it hands back seals under
/// the new key alone. A rotation that names a key the current one
/// replaced installs nothing and asks for nothing.
#[test]
fn a_rotation_this_client_makes_asks_for_a_snapshot_under_the_new_key() {
    let (mut state, rx, doc, k1, sk, snap) = setup();
    state.signing_key = Some(sk.clone());
    let asked = |rx: &ambre_bus::conduit::Receiver<LogicEvent>| {
        drain(rx)
            .into_iter()
            .filter(
                |e| matches!(e, LogicEvent::SnapshotNeeded { document_id } if *document_id == doc),
            )
            .count()
    };
    let sealed_under = |state: &SyncState| {
        let upload = state
            .snapshot_upload(doc, &b"state".to_vec().into(), Seq::<Relay>::new(0))
            .unwrap();
        let blob = upload.draft.seal(snap).unwrap();
        let snapshot: ambre_protocol::Snapshot = postcard::from_bytes(blob.as_bytes()).unwrap();
        snapshot.public_data.key_id
    };

    let k2 = DocumentKey::generate();
    state.handle_sync_event(SyncEvent::RevocationComplete {
        id: ambre_bus::next_request(),
        document_id: doc,
        new_doc_key: crate::vouched::Vouched::assumed(k2.clone()),
        link: pipeline::seal_link(doc, &k1, &k2, ambre_protocol::LogHead::EMPTY, &sk).unwrap(),
    });
    assert_eq!(asked(&rx), 1, "a revoke");
    assert_eq!(sealed_under(&state), k2.id());

    let k3 = DocumentKey::generate();
    state.handle_sync_event(SyncEvent::DebtSettled {
        document_id: doc,
        new_doc_key: crate::vouched::Vouched::assumed(k3.clone()),
        link: pipeline::seal_link(doc, &k2, &k3, ambre_protocol::LogHead::EMPTY, &sk).unwrap(),
        departed: None,
    });
    assert_eq!(asked(&rx), 1, "an owed rotation paid");
    assert_eq!(sealed_under(&state), k3.id());

    // The relay serves the rotation to `k2` again: the current key
    // replaced it, so nothing is installed and no snapshot is asked.
    state.handle_sync_event(SyncEvent::DebtSettled {
        document_id: doc,
        new_doc_key: crate::vouched::Vouched::assumed(k2.clone()),
        link: pipeline::seal_link(doc, &k1, &k2, ambre_protocol::LogHead::EMPTY, &sk).unwrap(),
        departed: None,
    });
    assert_eq!(asked(&rx), 0, "a refused rotation");
    assert_eq!(sealed_under(&state), k3.id());
}

/// Holds `SYNC-205` for the session: the pin a link hands over stays the
/// one a later open of the document reads, past a close.
#[test]
fn a_pinned_inviter_outlives_a_close() {
    let (mut state, _rx, doc, ..) = setup();
    let pin = ambre_crypto::inviter_pin(
        &FixedBytes::from_array([4; 32]),
        &FixedBytes::from_array([4; 32]),
    );
    state.handle_command(ambre_bus::SyncCommand::PinInviter {
        document_id: doc,
        inviter: pin,
    });
    state.handle_command(ambre_bus::SyncCommand::CloseDocument { document_id: doc });
    assert_eq!(state.pinned_inviters.get(&doc), Some(&pin));
}

/// Holds `SYNC-097`: what the start held is released in the order it
/// came. The opens subscribe in order, and the edits leave in order at
/// rising clocks once the replay has caught the clock up.
#[test]
fn held_commands_are_released_in_order() {
    let (mut state, _rx, doc, key, sk, _snap) = setup();
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);

    let opens: Vec<Id<Document>> = (0..3).map(|_| Id::<Document>::mint()).collect();
    state.pending_opens = opens.iter().map(|d| (*d, DocType::Trame)).collect();
    state.flush_pending_opens();
    let subscribed: Vec<Id<Document>> = drain_ws(&ws_rx)
        .into_iter()
        .filter_map(|m| match m {
            WsClientMsg::Subscribe { document_id } => Some(document_id),
            _ => None,
        })
        .collect();
    assert_eq!(subscribed, opens);

    // No session yet: the edits wait, interleaved with another document's.
    let other = opens[0];
    for payload in [b"a", b"b", b"c"] {
        state.handle_send_update(doc, payload.to_vec());
        state.handle_send_update(other, b"x".to_vec());
    }
    assert!(drain_ws(&ws_rx).is_empty());
    state.signing_key = Some(sk);
    state.handle_ws_message(WsServerMsg::MissingUpdates {
        document_id: doc,
        updates: Vec::new(),
    });
    assert_eq!(
        sent_updates(&ws_rx, &[&key]),
        vec![
            (1, key.id(), b"a".to_vec()),
            (2, key.id(), b"b".to_vec()),
            (3, key.id(), b"c".to_vec()),
        ]
    );
}

/// Each update sent, as the nonce and the delta its body carries.
pub(super) fn sent_bodies(
    rx: &ambre_bus::conduit::Receiver<Payload<ambre_protocol::WireFrame>>,
    key: &DocumentKey,
) -> Vec<(FixedBytes<SessionNonce>, Vec<u8>)> {
    drain_ws(rx)
        .into_iter()
        .filter_map(|msg| match msg {
            WsClientMsg::Update(u) => {
                let body = pipeline::open_update(&u, key).expect("opens");
                let body = pipeline::split_update_body(body).expect("splits");
                Some((body.nonce, body.delta.into_bytes()))
            }
            _ => None,
        })
        .collect()
}

/// `AUTHOR-028`: an earlier session's unsent delta is sealed with that
/// session's nonce, not the current one. A current edit beside it keeps
/// the current nonce, and a refusal sends both again with their own.
#[test]
fn an_unsent_delta_is_sealed_with_its_sessions_nonce() {
    let (mut state, _rx, doc, k1, sk, _snap) = setup();
    state.signing_key = Some(sk);
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    let earlier = FixedBytes::<SessionNonce>::from_array([7; 16]);

    state.handle_send_unsent(doc, b"old".to_vec().into(), earlier);
    state.handle_send_update(doc, b"new".to_vec());
    let sent = sent_bodies(&ws_rx, &k1);
    let [(old_nonce, old), (new_nonce, new)] = sent.as_slice() else {
        panic!("expected two updates, got {}", sent.len());
    };
    assert_eq!((*old_nonce, old.as_slice()), (earlier, b"old".as_slice()));
    assert_eq!(new.as_slice(), b"new");
    assert_ne!(*new_nonce, earlier, "a current edit took the earlier nonce");

    let k2 = DocumentKey::generate();
    state.handle_sync_event(SyncEvent::KeyRotated {
        document_id: doc,
        new_doc_key: crate::vouched::Vouched::assumed(k2.clone()),
        links: Vec::new(),
        departed: None,
    });
    let _ = drain_ws(&ws_rx);
    state.handle_ws_message(WsServerMsg::KeyRefused {
        document_id: doc,
        key_id: k1.id(),
        clock: Seq::<DeltaAuthor>::new(1),
    });
    assert_eq!(
        sent_bodies(&ws_rx, &k2),
        vec![(earlier, b"old".to_vec()), (*new_nonce, b"new".to_vec())],
        "the resend changed a nonce"
    );
}

/// `SYNC-065`: an edit made before the session is ready is held. It is
/// sent, in order, once the session is up and the document's replay
/// has landed.
#[test]
fn an_edit_before_the_session_is_held_then_sent() {
    let (mut state, _rx, doc, key, sk, _snap) = setup();
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);

    state.handle_send_update(doc, b"a".to_vec());
    state.handle_send_update(doc, b"b".to_vec());
    assert!(sent_bodies(&ws_rx, &key).is_empty(), "no session to sign");

    state.signing_key = Some(sk);
    state.handle_ws_message(WsServerMsg::MissingUpdates {
        document_id: doc,
        updates: Vec::new(),
    });
    let deltas: Vec<Vec<u8>> = sent_bodies(&ws_rx, &key)
        .into_iter()
        .map(|(_, delta)| delta)
        .collect();
    assert_eq!(deltas, [b"a".to_vec(), b"b".to_vec()]);
}

/// Holds `SYNC-023`: a frame that fails a check delivers none of its
/// payload, and its neighbours in the same replay arrive whole.
#[test]
fn a_refused_frame_is_applied_in_no_part() {
    let (mut state, rx, doc, key, sk, snap) = setup();
    let mut forged = make_update(doc, snap, Seq::<DeltaAuthor>::new(2), b"forged", &key, &sk);
    let mut bytes = forged.ciphertext.as_bytes().to_vec();
    bytes[0] ^= 1;
    forged.ciphertext = Payload::<ambre_core::Ciphertext>::new(bytes);
    let mut unsigned = make_update(
        doc,
        snap,
        Seq::<DeltaAuthor>::new(3),
        b"unsigned",
        &key,
        &sk,
    );
    unsigned.signature = FixedBytes::from_array([0; 64]);
    let updates = [
        (
            1,
            make_update(doc, snap, Seq::<DeltaAuthor>::new(1), b"one", &key, &sk),
        ),
        (2, forged),
        (3, unsigned),
        (
            4,
            make_update(doc, snap, Seq::<DeltaAuthor>::new(4), b"four", &key, &sk),
        ),
    ]
    .into_iter()
    .map(|(seq, update)| SeqUpdate {
        seq: Seq::<Relay>::new(seq),
        update,
    })
    .collect();
    state.handle_ws_message(WsServerMsg::MissingUpdates {
        document_id: doc,
        updates,
    });

    let mut payloads = Vec::new();
    let mut refused = 0;
    for event in drain(&rx) {
        match event {
            LogicEvent::RemoteUpdateBatch { deltas, .. } => {
                payloads.extend(deltas.into_iter().map(|d| d.payload));
            }
            LogicEvent::RemoteUpdate { delta, .. } => payloads.push(delta.payload),
            LogicEvent::SyncWarning { code, .. } => {
                assert!(matches!(
                    code,
                    SyncWarningCode::DecryptFailed | SyncWarningCode::SignatureRefused
                ));
                refused += 1;
            }
            _ => {}
        }
    }
    assert_eq!(payloads, [b"one".to_vec(), b"four".to_vec()]);
    assert_eq!(refused, 2);
}

/// `SYNC-069`: an update for a document with no open session cannot reach
/// the relay, so it is refused aloud rather than dropped in silence.
#[test]
fn an_update_for_a_document_with_no_session_is_refused_aloud() {
    let (mut state, rx, _doc, _key, sk, _snap) = setup();
    state.signing_key = Some(sk);
    let unknown = Id::<Document>::mint();

    state.handle_send_update(unknown, b"a channel message".to_vec());

    let events = drain(&rx);
    assert!(
        matches!(
            events.as_slice(),
            [LogicEvent::SyncWarning { document_id, code: SyncWarningCode::UpdateRefused, .. }]
                if *document_id == unknown
        ),
        "one refusal naming the document, got {events:?}"
    );
}

/// A read reaches the last update delivered to the Logic thread. It stops
/// short of an update held in quarantine: past it, the cursor would mark
/// read a message never shown (the Murmure unread spec).
#[test]
fn a_read_reaches_the_last_update_delivered_and_no_further() {
    let (mut state, _rx, doc, key, sk, snap) = setup();
    assert_eq!(state.read_up_to(doc), None, "nothing delivered yet");
    assert_eq!(state.read_up_to(Id::<Document>::mint()), None, "not open");

    state.receive_update(
        Seq::<Relay>::new(4),
        make_update(doc, snap, Seq::<DeltaAuthor>::new(1), b"shown", &key, &sk),
    );
    assert_eq!(state.read_up_to(doc), Some(Seq::<Relay>::new(4)));

    let held = make_update(
        doc,
        Id::<Snapshot>::mint(),
        Seq::<DeltaAuthor>::new(2),
        b"held",
        &key,
        &sk,
    );
    state.receive_update(Seq::<Relay>::new(5), held);
    assert_eq!(state.read_up_to(doc), None, "a held update stays unread");
}

/// The writers a log grants where Alice owns the document, Bob writes,
/// Carol reads and Dave wrote until Alice removed him (`SYNC-211`).
fn writers_of_a_shared_log() -> (
    crate::membership_log::Writers,
    [crate::membership_log::tests::Person; 4],
) {
    use crate::membership_log::tests::{Person, append, created};
    use ambre_protocol::MembershipAct;
    let people = [1, 2, 3, 4].map(Person::new);
    let [alice, bob, carol, dave] = &people;
    let mut log = created(alice, bob);
    append(&mut log, alice, carol, MembershipAct::Invite, Role::Viewer);
    append(&mut log, alice, dave, MembershipAct::Invite, Role::Editor);
    append(&mut log, alice, dave, MembershipAct::Revoke, Role::Editor);
    let walked = crate::membership_log::Log::walk(
        crate::membership_log::tests::DOC,
        log.first().and_then(crate::membership_log::digest),
        &log,
        crate::membership_log::no_self_join,
    );
    (crate::membership_log::Writers::of(&walked), people)
}

/// Holds `AUTHOR-048`. Bob left, Dave was removed, and Erin left the space
/// alone, which writes nothing in this log. The members answer names none of
/// the three. Each delta the log still admits names the member who signed
/// it, and one past the signed cap of its departure reaches no document. A
/// cursor of a past member resolves to nobody.
#[test]
fn a_past_member_is_named_for_what_the_log_admits_of_them() {
    use crate::membership_log::tests::{DOC, Person, append, created};
    use crate::membership_log::{Draft, digest, sign_capped};
    use ambre_protocol::MembershipAct;
    let [alice, bob, dave, erin] = [1, 2, 3, 4].map(Person::new);
    let mut entries = created(&alice, &bob);
    for invited in [&dave, &erin] {
        append(
            &mut entries,
            &alice,
            invited,
            MembershipAct::Invite,
            Role::Editor,
        );
    }
    let cap = Seq::<DeltaAuthor>::new(1);
    for (gone, by) in [(&bob, &bob), (&dave, &alice)] {
        let next = ambre_protocol::LogHead {
            position: ambre_protocol::place_after(entries.len()),
            previous: entries.last().and_then(digest),
        };
        let draft = Draft {
            document: DOC,
            member: gone.id,
            member_key: gone.public(),
            member_keys: crate::sharing::test_member_keys(&gone.exchange()),
            wrap: None,
            act: MembershipAct::Revoke,
            role: Role::Editor,
            key: None,
        };
        entries.push(sign_capped(draft, Some(cap), next, by.id, &by.key).unwrap());
    }
    let walked = crate::membership_log::Log::walk(
        DOC,
        entries.first().and_then(digest),
        &entries,
        crate::membership_log::no_self_join,
    );
    let (mut state, rx, doc, key, _sk, snapshot) = setup();
    let doc_state = state.documents.get_mut(&doc).unwrap();
    doc_state.set_signing_keys([(alice.public(), alice.id)]);
    doc_state.set_writers(crate::membership_log::Writers::of(&walked));
    let mut seq = Seq::<Relay>::ZERO;
    for who in [&alice, &bob, &dave, &erin] {
        for clock in [1, 2] {
            seq = seq.next();
            let clock = Seq::<DeltaAuthor>::new(clock);
            let update = make_update(doc, snapshot, clock, b"words", &key, &who.key);
            state.handle_ws_message(WsServerMsg::Update { seq, update });
        }
    }
    let named: Vec<Option<Id<User>>> = drain(&rx)
        .into_iter()
        .filter_map(|event| match event {
            LogicEvent::RemoteUpdate { delta, .. } => Some(delta.user),
            _ => None,
        })
        .collect();
    assert_eq!(
        named,
        [&alice, &alice, &bob, &dave, &erin, &erin].map(|who| Some(who.id))
    );
    for gone in [&bob, &dave, &erin] {
        assert_eq!(
            state.documents[&doc].resolve_ephemeral_author(&gone.public()),
            None
        );
    }
}

/// The members answer to the listing `asked`, carrying `writers` alone.
fn listing(doc: Id<Document>, asked: u64, writers: crate::membership_log::Writers) -> SyncEvent {
    rooted_listing(doc, asked, writers, crate::membership_log::Root::Free)
}

/// The members answer to the listing `asked`, carrying `writers` and the
/// `root` its walk found.
fn rooted_listing(
    doc: Id<Document>,
    asked: u64,
    writers: crate::membership_log::Writers,
    root: crate::membership_log::Root,
) -> SyncEvent {
    SyncEvent::DocumentMembersReady {
        id: None,
        asked: ambre_core::Seq::nth(asked),
        document_id: doc,
        word: Default::default(),
        rotation_owed: ambre_core::RotationDebt::Settled,
        members: Vec::new(),
        signing_keys: Vec::new(),
        heads: Default::default(),
        writers,
        departed: None,
        revoked: None,
        root,
    }
}

/// The payloads that reached the document, and the warnings raised.
fn applied_and_warned(events: &[LogicEvent]) -> (Vec<Vec<u8>>, Vec<SyncWarningCode>) {
    let applied = events
        .iter()
        .filter_map(|e| match e {
            LogicEvent::RemoteUpdate { delta, .. } => Some(delta.payload.as_bytes().to_vec()),
            _ => None,
        })
        .collect();
    let warned = events
        .iter()
        .filter_map(|e| match e {
            LogicEvent::SyncWarning { code, .. } => Some(*code),
            _ => None,
        })
        .collect();
    (applied, warned)
}

/// Holds `SYNC-211` against a relay that forwards what it is given. A
/// reader holds the current key and a retired one, and a removed reader
/// would hold the retired one. Each delta the reader seals, under either
/// key, reaches no document once the listing it waited for answers. A
/// writer's delta lands at once, and so does a removed writer's: the log
/// granted him a writing role.
#[test]
fn a_relay_forwarding_a_readers_delta_reaches_no_document() {
    let (mut state, rx, doc, retired, _sk, snap) = setup();
    let (writers, [alice, _bob, carol, dave]) = writers_of_a_shared_log();
    let current = DocumentKey::generate();
    let doc_state = state.documents.get_mut(&doc).unwrap();
    doc_state.writers = writers.clone();
    doc_state.rotate_key(crate::vouched::Vouched::assumed(current.clone()));

    let frame = |clock: u64, payload: &[u8], key: &DocumentKey, by: &SigningKey| {
        make_update(doc, snap, Seq::<DeltaAuthor>::new(clock), payload, key, by)
    };
    let forwarded = [
        frame(1, b"reader, current key", &current, &carol.key),
        frame(2, b"reader, retired key", &retired, &carol.key),
        frame(3, b"owner", &current, &alice.key),
        frame(4, b"removed writer, retired key", &retired, &dave.key),
    ];
    for (seq, update) in (1..).zip(forwarded) {
        state.handle_ws_message(WsServerMsg::Update {
            seq: Seq::<Relay>::new(seq),
            update,
        });
    }
    let (applied, warned) = applied_and_warned(&drain(&rx));
    assert_eq!(
        applied,
        vec![b"owner".to_vec(), b"removed writer, retired key".to_vec()]
    );
    assert!(warned.is_empty(), "the reader's deltas wait for a listing");
    assert_eq!(
        state.documents[&doc].directory_asked.latest(),
        ambre_core::Seq::nth(1),
        "one listing in flight"
    );

    // Each answer settles the deltas that arrived before its listing was
    // asked, and the first asks once more for the rest.
    for asked in [1, 2] {
        state.handle_sync_event(listing(doc, asked, writers.clone()));
        let (applied, warned) = applied_and_warned(&drain(&rx));
        assert!(applied.is_empty(), "no reader's delta reaches the document");
        assert_eq!(warned, vec![SyncWarningCode::WriterRefused]);
    }
    assert!(state.documents[&doc].unvouched.is_empty());
    assert_eq!(
        state.documents[&doc].directory_asked.latest(),
        ambre_core::Seq::nth(2)
    );
}

/// A reader's delta waits in the quarantine for its parent. When the
/// parent lands, the delta does not reach the document: it is held for
/// a listing, as on arrival. The owner's delta beside it lands.
#[test]
fn a_readers_delta_released_from_the_quarantine_is_held_for_a_listing() {
    let (mut state, rx, doc, key, _sk, _snap) = setup();
    let (writers, [alice, _bob, carol, _dave]) = writers_of_a_shared_log();
    state.documents.get_mut(&doc).unwrap().writers = writers;
    let parent = Id::<Snapshot>::mint();
    let waiting = [(b"reader".as_slice(), &carol.key), (b"owner", &alice.key)];
    for (clock, (payload, by)) in (1..).zip(waiting) {
        let update = make_update(
            doc,
            parent,
            Seq::<DeltaAuthor>::new(clock),
            payload,
            &key,
            by,
        );
        state.receive_update(past_a_hole(clock), update);
    }
    assert!(drain(&rx).is_empty(), "an unknown parent holds both");

    state.snapshot_known(doc, parent);
    let (applied, _) = applied_and_warned(&drain(&rx));
    assert_eq!(applied, vec![b"owner".to_vec()]);
    assert_eq!(state.documents[&doc].unvouched.len(), 1);
}

/// Past the bound of the held deltas, the oldest one is dropped and Logic
/// is warned once. Under the bound, nothing is dropped and no warning
/// goes.
#[test]
fn held_deltas_past_their_bound_drop_the_oldest_and_warn() {
    let (mut state, rx, doc, key, sk, snap) = setup();
    let held = |from: u64, to: u64| {
        (from..to)
            .map(|clock| {
                let update =
                    make_update(doc, snap, Seq::<DeltaAuthor>::new(clock), b"x", &key, &sk);
                (Seq::<Relay>::new(clock), update)
            })
            .collect::<Vec<_>>()
    };
    let limit = QUARANTINE_LIMIT as u64;
    state.hold_unvouched(doc, held(1, limit + 1));
    let (_, warned) = applied_and_warned(&drain(&rx));
    assert!(warned.is_empty(), "the bound itself drops nothing");
    assert_eq!(state.documents[&doc].unvouched.len(), QUARANTINE_LIMIT);

    state.hold_unvouched(doc, held(limit + 1, limit + 2));
    let (_, warned) = applied_and_warned(&drain(&rx));
    assert_eq!(warned, vec![SyncWarningCode::WriterRefused]);
    let unvouched = &state.documents[&doc].unvouched;
    assert_eq!(unvouched.len(), QUARANTINE_LIMIT);
    assert_eq!(
        unvouched.first().map(|held| held.seq),
        Some(Seq::<Relay>::new(2)),
        "the oldest held delta is the one dropped"
    );
}

/// Holds `SYNC-214`. A reader's delta waits for a listing. The relay
/// answers it with a walk that drops our row, so it walks unanchored, or
/// with a log of its own. Neither answer replaces the writers the open
/// walked, and the reader's delta reaches no document.
#[test]
fn a_listing_that_drops_a_writer_leaves_the_writers_of_the_open() {
    use crate::membership_log::tests::{Person, created};
    let (writers, [_alice, _bob, carol, _dave]) = writers_of_a_shared_log();
    let relays = created(&Person::new(9), &carol);
    let rerooted = crate::membership_log::Writers::of(&crate::membership_log::Log::walk(
        crate::membership_log::tests::DOC,
        relays.first().and_then(crate::membership_log::digest),
        &relays,
        crate::membership_log::no_self_join,
    ));
    assert!(rerooted.admits(&carol.public()));
    for answer in [crate::membership_log::Writers::Unchecked, rerooted] {
        let (mut state, rx, doc, key, _sk, snap) = setup();
        state.documents.get_mut(&doc).unwrap().writers = writers.clone();
        state.handle_ws_message(WsServerMsg::Update {
            seq: Seq::<Relay>::new(1),
            update: make_update(
                doc,
                snap,
                Seq::<DeltaAuthor>::new(1),
                b"reader",
                &key,
                &carol.key,
            ),
        });
        state.handle_sync_event(listing(doc, 1, answer));
        let (applied, _) = applied_and_warned(&drain(&rx));
        assert!(applied.is_empty(), "the reader's delta reaches no document");
        assert!(state.documents[&doc].writers == writers);
    }
}

/// Holds `SYNC-300` at the delta. Bob writes at clocks 1 and 2, and a
/// revoke caps him at 1. A document that applied his clock 2 before the
/// cap reached it is read again. Read again under the cap, his clock 1
/// lands and his clock 2 reaches no document, so both peers converge.
#[test]
fn a_revoked_writer_writes_nothing_past_the_cap_of_its_revoke() {
    use crate::membership_log::Writers;
    use crate::membership_log::tests::Person;
    let bob = Person::new(0x52);
    let keys = HashSet::from([bob.public()]);
    let capped = Writers::capped(
        keys.clone(),
        HashMap::from([(bob.public(), Seq::<DeltaAuthor>::new(1))]),
    );
    let send = |state: &mut SyncState, doc: Id<Document>, snap: Id<Snapshot>, key: &DocumentKey| {
        for (clock, body) in [(1, b"one"), (2, b"two")] {
            state.handle_ws_message(WsServerMsg::Update {
                seq: Seq::<Relay>::new(clock),
                update: make_update(
                    doc,
                    snap,
                    Seq::<DeltaAuthor>::new(clock),
                    body,
                    key,
                    &bob.key,
                ),
            });
        }
    };

    // Before the revoke reaches this peer, both deltas land.
    let (mut state, rx, doc, key, _sk, snap) = setup();
    state.documents.get_mut(&doc).unwrap().writers = Writers::granted(keys);
    send(&mut state, doc, snap, &key);
    let (applied, _) = applied_and_warned(&drain(&rx));
    assert_eq!(applied, [b"one".to_vec(), b"two".to_vec()]);
    assert_eq!(
        state.documents[&doc].applied_clock(&bob.public()),
        Seq::<DeltaAuthor>::new(2)
    );
    state.handle_sync_event(listing(doc, 1, capped.clone()));
    assert!(
        drain(&rx).iter().any(
            |e| matches!(e, LogicEvent::DocumentReread { document_id } if *document_id == doc)
        ),
        "a delta past the cap reads the document again"
    );

    // Read again, and on any peer that holds the revoke: the cap holds.
    let (mut fresh, rx, doc, key, _sk, snap) = setup();
    fresh.documents.get_mut(&doc).unwrap().writers = capped;
    send(&mut fresh, doc, snap, &key);
    let (applied, warned) = applied_and_warned(&drain(&rx));
    assert_eq!(applied, [b"one".to_vec()]);
    assert!(
        !warned.is_empty(),
        "the delta past the cap is refused aloud"
    );
    assert!(!fresh.documents[&doc].applied_past_cap(&fresh.documents[&doc].writers));
}

/// Holds `SYNC-301` at the delta. Alice revokes Bob at cap 1, and
/// invites him back. Bob signed his clock 2 under a head of the
/// exclusion, and his clock 3 under the head after the invite. A peer
/// that applied his clock 2 before the log reached it is read again.
/// Read again, his clocks 1 and 3 land and his clock 2 reaches no
/// document.
#[test]
fn a_re_invite_admits_no_write_of_the_exclusion() {
    use crate::membership_log::Writers;
    use crate::membership_log::tests::{Person, append, created, revoke_capped, walk as walk_log};
    use ambre_protocol::MembershipAct;
    let (alice, bob) = (Person::new(0x61), Person::new(0x62));
    let mut log = created(&alice, &bob);
    let before = Writers::of(&walk_log(&log));
    revoke_capped(&mut log, &alice, &bob, 1);
    let excluded = walk_log(&log).walked_head();
    append(&mut log, &alice, &bob, MembershipAct::Invite, Role::Editor);
    let back = walk_log(&log).walked_head();
    let after = Writers::of(&walk_log(&log));
    let deltas = [
        (1, ambre_protocol::LogHead::EMPTY, b"one".as_slice()),
        (2, excluded, b"excluded".as_slice()),
        (3, back, b"back".as_slice()),
    ];
    let send = |state: &mut SyncState,
                doc: Id<Document>,
                snap: Id<Snapshot>,
                key: &DocumentKey,
                upto: usize| {
        for &(clock, head, body) in deltas.iter().take(upto) {
            state.handle_ws_message(WsServerMsg::Update {
                seq: Seq::<Relay>::new(clock),
                update: make_update_under(
                    (doc, snap),
                    (Seq::<DeltaAuthor>::new(clock), head),
                    body,
                    key,
                    &bob.key,
                ),
            });
        }
    };

    // Before the revoke reaches this peer, the write of the exclusion
    // lands. The walk of the revoke and the invite reads it again.
    let (mut state, rx, doc, key, _sk, snap) = setup();
    state.documents.get_mut(&doc).unwrap().writers = before;
    send(&mut state, doc, snap, &key, 2);
    let (applied, _) = applied_and_warned(&drain(&rx));
    assert_eq!(applied, [b"one".to_vec(), b"excluded".to_vec()]);
    state.handle_sync_event(listing(doc, 1, after.clone()));
    assert!(
        drain(&rx).iter().any(
            |e| matches!(e, LogicEvent::DocumentReread { document_id } if *document_id == doc)
        ),
        "a write of the exclusion reads the document again"
    );

    // Read again, and on any peer that holds the log.
    let (mut fresh, rx, doc, key, _sk, snap) = setup();
    fresh.documents.get_mut(&doc).unwrap().writers = after;
    send(&mut fresh, doc, snap, &key, 3);
    let (applied, warned) = applied_and_warned(&drain(&rx));
    assert_eq!(applied, [b"one".to_vec(), b"back".to_vec()]);
    assert_eq!(warned, [SyncWarningCode::WriterRefused]);
    assert!(!fresh.documents[&doc].applied_past_cap(&fresh.documents[&doc].writers));
}

/// Holds `SYNC-304` at the open. A revoke caps Bob at clock 1, and the
/// owner's snapshot folds his clock 2. That snapshot holds a write the log
/// refuses, so the open refuses it whole and replays from the first delta. The
/// replay lands his clock 1 and refuses his clock 2. A snapshot that
/// folds his clock 1 alone opens.
#[test]
fn an_open_refuses_a_delta_past_the_cap_of_its_writer() {
    use crate::membership_log::Writers;
    use crate::membership_log::tests::Person;
    let (alice, bob) = (Person::new(0x51), Person::new(0x52));
    let capped = Writers::capped(
        HashSet::from([alice.public(), bob.public()]),
        HashMap::from([(bob.public(), Seq::<DeltaAuthor>::new(1))]),
    );
    for (folded, opens) in [(2, false), (1, true)] {
        let (mut state, rx, _doc, _key, _sk, _snap) = setup();
        let doc = Id::<Document>::mint();
        let key = DocumentKey::generate();
        let snapshot_id = Id::<Snapshot>::mint();
        let blob = snapshot_blob_folding(
            doc,
            served(snapshot_id, 3),
            b"snap",
            (&key, &alice.key),
            vec![(bob.public(), Seq::<DeltaAuthor>::new(folded))],
        );
        state.handle_sync_event(SyncEvent::OpenDocumentReady {
            document_id: doc,
            doc_key: crate::vouched::Vouched::assumed(key.clone()),
            snapshot_payload: Some(started(blob, &alice.key)),
            snapshot_id,
            covered_seq: Seq::<Relay>::new(3),
            answer: crate::document::SnapshotAnswer::Unproven,
            held_snapshot: None,
            fallback: None,
            doc_type: DocType::Trame,
            existence: crate::Existence::OnRelay,
            signing_keys: Vec::new(),
            role: Role::Owner,
            rotation_owed: ambre_core::RotationDebt::Settled,
            links: Vec::new(),
            writers: capped.clone(),
            departed: None,
        });
        let events = drain(&rx);
        let opened = events
            .iter()
            .any(|e| matches!(e, LogicEvent::RemoteSnapshot { .. }));
        assert_eq!(opened, opens, "folded clock {folded}");
        if opens {
            assert_eq!(state.documents[&doc].last_seq, Seq::<Relay>::new(3));
            continue;
        }
        assert_eq!(
            state.documents[&doc].last_seq,
            Seq::<Relay>::ZERO,
            "the open replays from the first delta"
        );
        assert!(events.iter().any(|e| matches!(
            e,
            LogicEvent::SyncWarning {
                code: SyncWarningCode::WriterRefused,
                ..
            }
        )));
        assert!(!state.documents[&doc].applied_past_cap(&capped));
        // The replay: a delta past the refused snapshot still opens alone.
        for (clock, body) in [(1, b"one"), (2, b"two")] {
            state.handle_ws_message(WsServerMsg::Update {
                seq: Seq::<Relay>::new(clock),
                update: make_update(
                    doc,
                    snapshot_id,
                    Seq::<DeltaAuthor>::new(clock),
                    body,
                    &key,
                    &bob.key,
                ),
            });
        }
        let (applied, warned) = applied_and_warned(&drain(&rx));
        assert_eq!(applied, [b"one".to_vec()]);
        assert_eq!(warned, [SyncWarningCode::WriterRefused]);
        assert!(!state.documents[&doc].applied_past_cap(&capped));
    }
}

/// Holds `SYNC-316` at the open. Alice revokes Bob at cap 1, and invites
/// him back. Alice's snapshot folds Bob's clocks with no head, so a clock
/// past the lifted cap may be a write of his exclusion. A start that
/// folds his clock 2 or 3 opens nothing and replays from the first
/// delta. A start that folds his clock 1 alone opens.
#[test]
fn a_start_past_a_lifted_cap_opens_nothing() {
    use crate::membership_log::Writers;
    use crate::membership_log::tests::{Person, append, created, revoke_capped, walk as walk_log};
    use ambre_protocol::MembershipAct;
    let (alice, bob) = (Person::new(0x55), Person::new(0x56));
    let mut log = created(&alice, &bob);
    revoke_capped(&mut log, &alice, &bob, 1);
    append(&mut log, &alice, &bob, MembershipAct::Invite, Role::Editor);
    let readmitted = Writers::of(&walk_log(&log));
    assert_eq!(
        readmitted.cap(&bob.public()),
        None,
        "the invite lifts the cap"
    );
    for (folded, opens) in [(2, false), (3, false), (1, true)] {
        let (mut state, rx, _doc, _key, _sk, _snap) = setup();
        let doc = Id::<Document>::mint();
        let key = DocumentKey::generate();
        let snapshot_id = Id::<Snapshot>::mint();
        let blob = snapshot_blob_folding(
            doc,
            served(snapshot_id, 3),
            b"snap",
            (&key, &alice.key),
            vec![(bob.public(), Seq::<DeltaAuthor>::new(folded))],
        );
        state.handle_sync_event(SyncEvent::OpenDocumentReady {
            document_id: doc,
            doc_key: crate::vouched::Vouched::assumed(key.clone()),
            snapshot_payload: Some(started(blob, &alice.key)),
            snapshot_id,
            covered_seq: Seq::<Relay>::new(3),
            answer: crate::document::SnapshotAnswer::Unproven,
            held_snapshot: None,
            fallback: None,
            doc_type: DocType::Trame,
            existence: crate::Existence::OnRelay,
            signing_keys: Vec::new(),
            role: Role::Owner,
            rotation_owed: ambre_core::RotationDebt::Settled,
            links: Vec::new(),
            writers: readmitted.clone(),
            departed: None,
        });
        let events = drain(&rx);
        let opened = events
            .iter()
            .any(|e| matches!(e, LogicEvent::RemoteSnapshot { .. }));
        assert_eq!(opened, opens, "folded clock {folded}");
        let doc_state = &state.documents[&doc];
        if opens {
            assert_eq!(doc_state.last_seq, Seq::<Relay>::new(3));
            assert!(!doc_state.applied_past_cap(&readmitted));
            continue;
        }
        assert_eq!(
            doc_state.last_seq,
            Seq::<Relay>::ZERO,
            "the open replays from the first delta"
        );
        assert!(events.iter().any(|e| matches!(
            e,
            LogicEvent::SyncWarning {
                code: SyncWarningCode::WriterRefused,
                ..
            }
        )));
        assert!(!doc_state.applied_past_cap(&readmitted));
    }

    // A copy that folded a clock past the lifted cap is read again.
    let (mut state, _rx, doc, _key, _sk, _snap) = setup();
    state.documents.get_mut(&doc).unwrap().writers = readmitted.clone();
    state.documents[&doc].note_applied(&bob.public(), Seq::<DeltaAuthor>::new(1));
    assert!(!state.documents[&doc].applied_past_cap(&readmitted));
    state.documents[&doc].note_applied(&bob.public(), Seq::<DeltaAuthor>::new(2));
    assert!(state.documents[&doc].applied_past_cap(&readmitted));
}

/// Seals what `state` holds of `doc` through the path of a real upload, and
/// returns the blob the relay stores for it under `given`.
fn sealed_by(
    state: &SyncState,
    doc: Id<Document>,
    given: Id<Snapshot>,
    covered_seq: u64,
) -> Payload<pipeline::FetchedBlob> {
    let payload = ambre_core::Payload::new(b"state".to_vec());
    let upload = state
        .snapshot_upload(doc, &payload, Seq::<Relay>::new(covered_seq))
        .expect("an upload");
    let sealed = upload.draft.seal(given).expect("a seal");
    Payload::new(sealed.as_bytes().to_vec())
}

/// Holds `SYNC-398`. Ada applied three deltas of Bob and wrote two of her
/// own, which the relay has not echoed. Her sealed snapshot names both
/// clocks. A member who opens from it then caps Bob at 3 in a revoke, and Bob
/// himself caps his departure at 3. With no clock named, both caps read 0,
/// and every peer would refuse the words Bob wrote.
#[test]
fn a_sealed_snapshot_names_the_clocks_it_folds() {
    let (mut ada, _rx, doc, key, _sk, snap) = setup();
    let (ada_key, bob_key) = (
        MasterSeed::generate().derive_signing_key(),
        MasterSeed::generate().derive_signing_key(),
    );
    let public =
        |key: &SigningKey| FixedBytes::<PublicKey>::from_array(key.verifying_key().to_bytes());
    let (ada_pub, bob_pub) = (public(&ada_key), public(&bob_key));
    ada.signing_key = Some(ada_key.clone());
    let at = Seq::<DeltaAuthor>::new;
    for clock in 1..=3 {
        let update = make_update(doc, snap, at(clock), b"x", &key, &bob_key);
        ada.receive_update(Seq::<Relay>::new(clock), update);
    }
    let (ws_tx, _ws_rx) = ambre_bus::conduit::unbounded();
    ada.set_mock_ws(ws_tx);
    ada.handle_send_update(doc, b"a".to_vec());
    ada.handle_send_update(doc, b"b".to_vec());
    let given = Id::<Snapshot>::mint();
    let blob = sealed_by(&ada, doc, given, 3);

    let opened =
        SyncDocumentState::new(doc, key.clone(), DocType::Trame, crate::Existence::OnRelay);
    opened
        .open_start_blob(&started(blob, &ada_key), served(given, 3))
        .expect("a start");
    let caps = opened.applied_clocks();
    assert_eq!(caps.get(&bob_pub), Some(&at(3)), "the cap of a revoke");
    assert_eq!(caps.get(&ada_pub), Some(&at(2)), "her own, not echoed yet");
    assert_eq!(opened.own_last_clock(&bob_pub), at(3), "a departure");
}

/// Holds `SYNC-399`. Bob left at clock 1 and came back, then wrote clocks 2
/// and 3 under the head of his return. Ada applied each one and seals. A
/// member who holds the same deltas opens her snapshot to check it, though it
/// names no head for Bob's clocks. The clock it claims for Bob counts for
/// nothing there, and hers alone counts once the check adopts it.
#[test]
fn a_checked_snapshot_is_not_refused_on_the_clocks_of_others() {
    use crate::membership_log::Writers;
    use crate::membership_log::tests::{Person, append, created, revoke_capped, walk as walk_log};
    use ambre_protocol::MembershipAct;
    let (ada, bob) = (Person::new(0x59), Person::new(0x5a));
    let at = Seq::<DeltaAuthor>::new;
    let mut log = created(&ada, &bob);
    revoke_capped(&mut log, &ada, &bob, 1);
    append(&mut log, &ada, &bob, MembershipAct::Invite, Role::Editor);
    let walked = walk_log(&log);
    let head = walked.walked_head();
    let (mut state, _rx, doc, key, _sk, snap) = setup();
    state.signing_key = Some(ada.key.clone());
    state.documents.get_mut(&doc).expect("open").writers = Writers::of(&walked);
    for clock in 1..=3 {
        let update = make_update_under((doc, snap), (at(clock), head), b"x", &key, &bob.key);
        state.receive_update(Seq::<Relay>::new(clock), update);
    }
    let (ws_tx, _ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    state.handle_send_update(doc, b"a".to_vec());
    let given = Id::<Snapshot>::mint();
    let blob = sealed_by(&state, doc, given, 3);

    let (mut reader, rx, ..) = setup();
    let mut held = SyncDocumentState::new(doc, key, DocType::Trame, crate::Existence::OnRelay);
    held.writers = Writers::of(&walked);
    held.held_snapshot = Some(HeldSnapshot {
        snapshot_id: given,
        covered_seq: Seq::<Relay>::new(3),
        blob,
    });
    reader.documents.insert(doc, held);
    assert!(reader.check_held_snapshot(doc), "the check runs");
    let clocks = |state: &SyncState| state.documents[&doc].applied_clocks();
    assert!(clocks(&reader).is_empty(), "nothing counts before it ends");
    let verdict = SnapshotVerdict::Match { extras: Vec::new() };
    reader.handle_snapshot_verdict(doc, given, SnapshotPurpose::Open, verdict);
    assert!(
        drain(&rx)
            .iter()
            .any(|event| matches!(event, LogicEvent::RemoteSnapshot { .. })),
        "adopted"
    );
    assert_eq!(clocks(&reader), HashMap::from([(ada.public(), at(1))]));
    let doc_state = &reader.documents[&doc];
    assert!(!doc_state.applied_past_cap(&doc_state.writers), "kept");
}

/// Holds `SYNC-401` at the open. Bob sealed a snapshot, and his removal caps
/// him at clock 2. The snapshot opens when the removal names its digest, as a
/// start and as a snapshot to check. Another digest opens nothing, nor does a
/// snapshot that names no clock at all. One that folds a clock of Bob past
/// his cap opens nothing either, though named. That word is lost to a cold
/// reader, the limit section 3 states.
#[test]
fn a_standing_snapshot_of_a_past_member_opens_and_no_other() {
    use crate::membership_log::tests::{Person, created, revoke_marked, walk as walk_log};
    use crate::membership_log::{Marks, Writers};
    let (alice, bob) = (Person::new(0x5d), Person::new(0x5e));
    let at = Seq::<DeltaAuthor>::new;
    let base = created(&alice, &bob);
    let doc = base.first().expect("a creation").document;
    let key = DocumentKey::generate();
    let given = Id::<Snapshot>::mint();
    let sealed = |clocks: &[(&Person, u64)]| {
        snapshot_blob_folding(
            doc,
            served(given, 3),
            b"snap",
            (&key, &bob.key),
            clocks
                .iter()
                .map(|(person, clock)| (person.public(), at(*clock)))
                .collect(),
        )
    };
    let opens = |blob: &Payload<pipeline::FetchedBlob>, named: Option<FixedBytes<_>>| {
        let marks = Marks {
            cap: Some(at(2)),
            standing: named
                .map(|blob| ambre_protocol::StandingSnapshot {
                    document: doc,
                    blob,
                })
                .into_iter()
                .collect(),
            ..Marks::default()
        };
        let mut log = base.clone();
        log.extend(revoke_marked(&base, &bob, &bob, marks));
        let walked = walk_log(&log);
        assert_eq!(
            walked.walked_head().position,
            ambre_protocol::place_after(log.len())
        );
        let mut reader =
            SyncDocumentState::new(doc, key.clone(), DocType::Trame, crate::Existence::OnRelay);
        reader.writers = Writers::of(&walked);
        let start = reader
            .open_start_blob(&started(blob.clone(), &bob.key), served(given, 3))
            .is_ok();
        let checked = reader.open_signed_snapshot(blob, served(given, 3)).is_ok();
        assert_eq!(start, checked, "both paths agree");
        start
    };
    let kept = sealed(&[(&alice, 9), (&bob, 2)]);
    let digest_of = |blob: &Payload<pipeline::FetchedBlob>| Some(pipeline::blob_digest(blob));
    assert!(!opens(&kept, None), "no name");
    assert!(opens(&kept, digest_of(&kept)), "its name");
    assert!(
        !opens(&kept, Some(FixedBytes::from_array([1; 32]))),
        "another name"
    );
    let silent = sealed(&[]);
    assert!(!opens(&silent, digest_of(&silent)), "no clock");
    let past = sealed(&[(&alice, 9), (&bob, 3)]);
    assert!(!opens(&past, digest_of(&past)), "past the cap");
}

/// Holds `SYNC-400` at the open. This user's own snapshot folds a clock past
/// a cap a later grant lifted, and no confirmation proves it. The open does
/// not adopt it, and keeps it to check after the replay. The same snapshot of
/// another member is dropped as before.
#[test]
fn an_own_snapshot_past_a_lifted_cap_is_checked_after_the_replay() {
    use crate::membership_log::Writers;
    use crate::membership_log::tests::{Person, append, created, revoke_capped, walk as walk_log};
    use ambre_protocol::MembershipAct;
    let (alice, bob) = (Person::new(0x5b), Person::new(0x5c));
    let mut log = created(&alice, &bob);
    revoke_capped(&mut log, &alice, &bob, 1);
    append(&mut log, &alice, &bob, MembershipAct::Invite, Role::Editor);
    let readmitted = Writers::of(&walk_log(&log));
    for own in [true, false] {
        let (mut state, rx, _doc, _key, sk, _snap) = setup();
        state.signing_key = Some(if own { alice.key.clone() } else { sk });
        let doc = Id::<Document>::mint();
        let key = DocumentKey::generate();
        let snapshot_id = Id::<Snapshot>::mint();
        let blob = snapshot_blob_folding(
            doc,
            served(snapshot_id, 3),
            b"snap",
            (&key, &alice.key),
            vec![(bob.public(), Seq::<DeltaAuthor>::new(2))],
        );
        state.handle_sync_event(SyncEvent::OpenDocumentReady {
            document_id: doc,
            doc_key: crate::vouched::Vouched::assumed(key.clone()),
            snapshot_payload: Some(started(blob, &alice.key)),
            snapshot_id,
            covered_seq: Seq::<Relay>::new(3),
            answer: crate::document::SnapshotAnswer::Unproven,
            held_snapshot: None,
            fallback: None,
            doc_type: DocType::Trame,
            existence: crate::Existence::OnRelay,
            signing_keys: Vec::new(),
            role: Role::Owner,
            rotation_owed: ambre_core::RotationDebt::Settled,
            links: Vec::new(),
            writers: readmitted.clone(),
            departed: None,
        });
        let checked = drain(&rx).iter().any(|event| {
            matches!(
                event,
                LogicEvent::PendingSnapshot {
                    purpose: SnapshotPurpose::Open,
                    ..
                }
            )
        });
        let waits = state.documents[&doc].held_snapshot.is_some();
        assert_eq!(checked || waits, own, "own {own}");
        assert_eq!(state.documents[&doc].last_seq, Seq::<Relay>::ZERO);
    }
}

/// Holds `SYNC-317`. A revoke caps Bob at clock 1 and an invite lets
/// him back. He then writes clocks 2 and 3. The relay trims every delta
/// under the reference that folds them. Another member confirmed that
/// reference at the head after the invite. The open starts from it and
/// replays past its horizon alone.
///
/// A confirmation at the head of the exclusion, or with no head, opens
/// nothing.
#[test]
fn a_start_past_a_lifted_cap_opens_under_a_head_past_the_grant() {
    use crate::membership_log::Writers;
    use crate::membership_log::tests::{Person, append, created, revoke_capped, walk as walk_log};
    use ambre_protocol::MembershipAct;
    let (alice, bob) = (Person::new(0x57), Person::new(0x58));
    let mut log = created(&alice, &bob);
    revoke_capped(&mut log, &alice, &bob, 1);
    let excluded = walk_log(&log).walked_head();
    append(&mut log, &alice, &bob, MembershipAct::Invite, Role::Editor);
    let walked = walk_log(&log);
    let readmitted = Writers::of(&walked);
    let granted = walked.walked_head();
    for (proof, opens) in [
        (Some(granted), true),
        (Some(excluded), false),
        (None, false),
    ] {
        let (mut state, rx, _doc, _key, _sk, _snap) = setup();
        let doc = Id::<Document>::mint();
        let key = DocumentKey::generate();
        let snapshot_id = Id::<Snapshot>::mint();
        let blob = snapshot_blob_folding(
            doc,
            served(snapshot_id, 9),
            b"snap",
            (&key, &alice.key),
            vec![(bob.public(), Seq::<DeltaAuthor>::new(3))],
        );
        let mut start = started(blob, &alice.key);
        start.proof = proof;
        state.handle_sync_event(SyncEvent::OpenDocumentReady {
            document_id: doc,
            doc_key: crate::vouched::Vouched::assumed(key.clone()),
            snapshot_payload: Some(start),
            snapshot_id,
            covered_seq: Seq::<Relay>::new(9),
            answer: crate::document::SnapshotAnswer::Unproven,
            held_snapshot: None,
            fallback: None,
            doc_type: DocType::Trame,
            existence: crate::Existence::OnRelay,
            signing_keys: Vec::new(),
            role: Role::Owner,
            rotation_owed: ambre_core::RotationDebt::Settled,
            links: Vec::new(),
            writers: readmitted.clone(),
            departed: None,
        });
        let events = drain(&rx);
        let opened = events
            .iter()
            .any(|e| matches!(e, LogicEvent::RemoteSnapshot { .. }));
        assert_eq!(opened, opens, "proof {proof:?}");
        let doc_state = &state.documents[&doc];
        let horizon = if opens { 9 } else { 0 };
        assert_eq!(doc_state.last_seq, Seq::<Relay>::new(horizon), "{proof:?}");
        // The fold stands under the head, so the open is never read again.
        assert!(!doc_state.applied_past_cap(&readmitted), "{proof:?}");
        assert_eq!(
            doc_state.applied_clock(&bob.public()),
            Seq::<DeltaAuthor>::new(if opens { 3 } else { 0 })
        );
    }
}

/// Holds `SYNC-317` under the floor of `SYNC-315`. A revoke on the log
/// of a channel's `meta` names no cap for a thread, so the floor caps Bob
/// there at zero. An invite lifts the floor. A start that folds Bob's
/// clock 1 in the thread opens under the head after the invite. Under the
/// head of the exclusion, or with no head, it opens nothing.
#[test]
fn a_start_past_a_lifted_floor_opens_under_a_head_past_the_grant() {
    use crate::membership_log::tests::{DOC, Person, append, created, walk as walk_log};
    use crate::membership_log::{Draft, LogHead, Writers, digest, sign_channel_capped};
    use ambre_protocol::MembershipAct;
    let (alice, bob) = (Person::new(0x5c), Person::new(0x5d));
    let mut log = created(&alice, &bob);
    let head = LogHead {
        position: ambre_protocol::membership::place_after(log.len()),
        previous: log.last().and_then(digest),
    };
    let revoke = Draft {
        document: DOC,
        member: bob.id,
        member_key: bob.public(),
        member_keys: crate::sharing::test_member_keys(&bob.exchange()),
        wrap: None,
        act: MembershipAct::Revoke,
        role: Role::Editor,
        key: Some(FixedBytes::from_array([9; 16])),
    };
    log.extend(
        sign_channel_capped(
            revoke,
            membership_log::Marks::caps(
                Some(Seq::<DeltaAuthor>::new(1)),
                ambre_protocol::Elsewhere::Zero,
                Vec::new(),
            ),
            head,
            alice.id,
            &alice.key,
        )
        .unwrap(),
    );
    let excluded = walk_log(&log).walked_head();
    append(&mut log, &alice, &bob, MembershipAct::Invite, Role::Editor);
    let walked = walk_log(&log);
    let thread = Id::<Document>::from_bytes([0x5e; 16]);
    let readmitted = Writers::of_in(&walked, thread);
    let granted = walked.walked_head();
    for (proof, opens) in [
        (Some(granted), true),
        (Some(excluded), false),
        (None, false),
    ] {
        let (mut state, rx, _doc, _key, _sk, _snap) = setup();
        let key = DocumentKey::generate();
        let snapshot_id = Id::<Snapshot>::mint();
        let blob = snapshot_blob_folding(
            thread,
            served(snapshot_id, 9),
            b"snap",
            (&key, &alice.key),
            vec![(bob.public(), Seq::<DeltaAuthor>::new(1))],
        );
        let mut start = started(blob, &alice.key);
        start.proof = proof;
        state.handle_sync_event(SyncEvent::OpenDocumentReady {
            document_id: thread,
            doc_key: crate::vouched::Vouched::assumed(key.clone()),
            snapshot_payload: Some(start),
            snapshot_id,
            covered_seq: Seq::<Relay>::new(9),
            answer: crate::document::SnapshotAnswer::Unproven,
            held_snapshot: None,
            fallback: None,
            doc_type: DocType::Murmure,
            existence: crate::Existence::OnRelay,
            signing_keys: Vec::new(),
            role: Role::Owner,
            rotation_owed: ambre_core::RotationDebt::Settled,
            links: Vec::new(),
            writers: readmitted.clone(),
            departed: None,
        });
        let opened = drain(&rx)
            .iter()
            .any(|e| matches!(e, LogicEvent::RemoteSnapshot { .. }));
        assert_eq!(opened, opens, "proof {proof:?}");
    }
}

/// Holds `AUTHOR-038`. A member whose walk readmits Bob confirms Alice's
/// snapshot under the head of that walk, and the signature covers it. A
/// state that holds a write of Bob past his lifted cap under the head of
/// his exclusion confirms nothing.
#[test]
fn a_confirmation_signs_the_head_of_a_walk_that_readmits() {
    use crate::membership_log::Writers;
    use crate::membership_log::tests::{Person, append, created, revoke_capped, walk as walk_log};
    use ambre_protocol::MembershipAct;
    let (alice, bob) = (Person::new(0x59), Person::new(0x5a));
    let mut log = created(&alice, &bob);
    revoke_capped(&mut log, &alice, &bob, 1);
    let excluded = walk_log(&log).walked_head();
    append(&mut log, &alice, &bob, MembershipAct::Invite, Role::Editor);
    let walked = walk_log(&log);
    let readmitted = Writers::of(&walked);
    let snapshot_id = Id::<Snapshot>::mint();
    let blob = FixedBytes::from_array([4; 32]);
    let check = |past_cap: bool| {
        let (mut state, _rx, doc, _key, _sk, _snap) = setup();
        let doc_state = state.documents.get_mut(&doc).unwrap();
        doc_state.writers = readmitted.clone();
        if past_cap {
            doc_state.applied.borrow_mut().note_signed(
                &bob.public(),
                excluded,
                Seq::<DeltaAuthor>::new(2),
            );
        }
        doc_state.checks.insert(
            snapshot_id,
            PendingCheck {
                author: alice.public(),
                covered_seq: Seq::<Relay>::new(5),
                blob,
                payload: None,
                own_clock: None,
            },
        );
        let confirmer = SigningKey::from_bytes(&[0x5b; 32]);
        state.signing_key = Some(confirmer.clone());
        let vouch = state.handle_snapshot_verdict(
            doc,
            snapshot_id,
            SnapshotPurpose::Confirm,
            SnapshotVerdict::Match { extras: Vec::new() },
        );
        (doc, confirmer, vouch)
    };
    let (doc, confirmer, vouch) = check(false);
    let Some(Vouch::Confirm(confirmation)) = vouch else {
        panic!("a match is confirmed: {vouch:?}");
    };
    assert_eq!(confirmation.head, Some(walked.walked_head()));
    let transcript = ambre_protocol::snapshot_confirm::confirm_transcript(
        ambre_protocol::snapshot_confirm::Confirmed {
            document_id: doc,
            snapshot_id,
            covered_seq: Seq::<Relay>::new(5),
            author: &alice.public(),
            blob: &blob,
            head: confirmation.head,
        },
    );
    assert!(
        ambre_crypto::signature::verify_message(
            &FixedBytes::from_array(confirmer.verifying_key().to_bytes()),
            &transcript,
            &confirmation.signature,
        )
        .is_ok()
    );
    assert_eq!(check(true).2, None, "a state past a cap confirms nothing");
}

/// Holds `SYNC-309`. A fresh open with no snapshot replays the whole log
/// in one batch. A revoke caps Bob at clock 1, and the relay replays his
/// clocks 1 to 3 beside Alice's clock 1. The batch hands Logic his clock
/// 1 and Alice's alone, and warns once per refused delta. The open is
/// then ready with no write past the cap applied.
#[test]
fn an_open_replay_refuses_a_delta_past_the_cap_of_its_writer() {
    use crate::membership_log::Writers;
    use crate::membership_log::tests::Person;
    use ambre_protocol::SeqUpdate;
    let (alice, bob) = (Person::new(0x71), Person::new(0x72));
    let at = Seq::<DeltaAuthor>::new;
    let capped = Writers::capped(
        HashSet::from([alice.public(), bob.public()]),
        HashMap::from([(bob.public(), at(1))]),
    );
    let (mut state, rx, _doc, _key, _sk, _snap) = setup();
    let (ws_tx, _ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    let doc = Id::<Document>::mint();
    let key = DocumentKey::generate();
    let genesis = Id::<Snapshot>::genesis(doc);
    state.handle_sync_event(SyncEvent::OpenDocumentReady {
        document_id: doc,
        doc_key: crate::vouched::Vouched::assumed(key.clone()),
        snapshot_payload: None,
        snapshot_id: genesis,
        covered_seq: Seq::<Relay>::ZERO,
        answer: crate::document::SnapshotAnswer::Unproven,
        held_snapshot: None,
        fallback: None,
        doc_type: DocType::Trame,
        existence: crate::Existence::OnRelay,
        signing_keys: Vec::new(),
        role: Role::Owner,
        rotation_owed: ambre_core::RotationDebt::Settled,
        links: Vec::new(),
        writers: capped.clone(),
        departed: None,
    });
    assert_eq!(
        ready_count(&drain(&rx), doc),
        0,
        "the open waits on the replay"
    );

    let log: [(u64, &[u8], &Person, u64); 4] = [
        (1, b"one", &bob, 1),
        (2, b"two", &bob, 2),
        (3, b"three", &bob, 3),
        (4, b"a", &alice, 1),
    ];
    let updates = log
        .iter()
        .map(|(seq, body, by, clock)| SeqUpdate {
            seq: Seq::<Relay>::new(*seq),
            update: make_update(doc, genesis, at(*clock), body, &key, &by.key),
        })
        .collect();
    state.handle_ws_message(WsServerMsg::MissingUpdates {
        document_id: doc,
        updates,
    });
    let events = drain(&rx);
    let batched: Vec<Vec<u8>> = events
        .iter()
        .filter_map(|e| match e {
            LogicEvent::RemoteUpdateBatch { deltas, .. } => Some(deltas),
            _ => None,
        })
        .flatten()
        .map(|delta| delta.payload.as_bytes().to_vec())
        .collect();
    assert_eq!(batched, [b"one".to_vec(), b"a".to_vec()]);
    let (single, warned) = applied_and_warned(&events);
    assert!(single.is_empty(), "the replay lands as one batch");
    assert_eq!(
        warned,
        [
            SyncWarningCode::WriterRefused,
            SyncWarningCode::WriterRefused
        ],
        "each delta past the cap is refused aloud"
    );
    assert_eq!(ready_count(&events, doc), 1, "the open is ready once");
    let doc_state = &state.documents[&doc];
    assert_eq!(doc_state.applied_clock(&bob.public()), at(1));
    assert!(!doc_state.applied_past_cap(&capped));
}

/// `SYNC-083`: a writer parents its deltas on its own snapshot, which the relay keeps
/// pending and serves to no open. A newcomer replays every delta the relay
/// holds, so nothing is missing below them: it reads them all, and the live
/// ones after them.
#[test]
fn an_open_reads_the_deltas_parented_on_a_snapshot_it_is_never_served() {
    use ambre_protocol::SeqUpdate;
    let (mut state, rx, doc, key, sk, genesis) = setup();
    let (ws_tx, _ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    let pending = Id::<Snapshot>::mint();
    let update = |at: u64, parent, body: &[u8]| {
        make_update(doc, parent, Seq::<DeltaAuthor>::new(at), body, &key, &sk)
    };
    let replayed = [(1, genesis, b"one"), (2, pending, b"two")]
        .into_iter()
        .map(|(at, parent, body)| SeqUpdate {
            seq: Seq::<Relay>::new(at),
            update: update(at, parent, body),
        })
        .collect();
    state.handle_ws_message(WsServerMsg::MissingUpdates {
        document_id: doc,
        updates: replayed,
    });
    let never_seen = Id::<Snapshot>::mint();
    state.receive_update(Seq::<Relay>::new(3), update(3, pending, b"three"));
    state.receive_update(Seq::<Relay>::new(4), update(4, never_seen, b"four"));
    let read: Vec<Vec<u8>> = drain(&rx)
        .into_iter()
        .flat_map(|event| match event {
            LogicEvent::RemoteUpdateBatch { deltas, .. } => deltas,
            LogicEvent::RemoteUpdate { delta, .. } => vec![delta],
            _ => Vec::new(),
        })
        .map(|delta| delta.payload.into_bytes())
        .collect();
    assert_eq!(
        read,
        [
            b"one".to_vec(),
            b"two".to_vec(),
            b"three".to_vec(),
            b"four".to_vec()
        ]
    );
}

/// `SYNC-304`: the open fetches the reference only for a start whose
/// snapshot folds a delta past a cap. A start at the cap is no start past
/// it, and neither is a blob that does not decode.
#[test]
fn a_start_past_a_cap_is_one_whose_snapshot_folds_a_delta_past_it() {
    use crate::membership_log::Writers;
    use crate::membership_log::tests::Person;
    let (alice, bob) = (Person::new(0x61), Person::new(0x62));
    let at = Seq::<DeltaAuthor>::new;
    let capped = Writers::capped(
        HashSet::from([alice.public(), bob.public()]),
        HashMap::from([(bob.public(), at(2))]),
    );
    let doc = Id::<Document>::mint();
    let key = DocumentKey::generate();
    let latest = served(Id::<Snapshot>::mint(), 4);
    let start = |folded: u64| {
        started(
            snapshot_blob_folding(
                doc,
                latest,
                b"latest",
                (&key, &alice.key),
                vec![(bob.public(), at(folded))],
            ),
            &alice.key,
        )
    };
    assert!(start_past_cap(&start(3), doc, latest, &capped));
    assert!(!start_past_cap(&start(2), doc, latest, &capped));
    let garbled = started(
        Payload::<pipeline::FetchedBlob>::new(vec![0xff; 8]),
        &alice.key,
    );
    assert!(!start_past_cap(&garbled, doc, latest, &capped));
}

/// Holds `SYNC-307`. Bob is capped at clock 2. The latest snapshot
/// folds his clock 3, so it opens nothing. The trusted reference folds
/// his clocks up to 2, at horizon 2. The open starts from it and asks
/// for the deltas past seq 2 alone.
///
/// A full replay of the same log from
/// the first delta reaches the same clocks, and applies the same deltas
/// past the horizon. A reference past the cap too opens nothing, and the
/// open replays from the first delta.
#[test]
fn a_snapshot_past_a_cap_starts_from_the_reference_as_a_full_replay_does() {
    use crate::membership_log::Writers;
    use crate::membership_log::tests::Person;
    let (alice, bob) = (Person::new(0x61), Person::new(0x62));
    let at = Seq::<DeltaAuthor>::new;
    let capped = Writers::capped(
        HashSet::from([alice.public(), bob.public()]),
        HashMap::from([(bob.public(), at(2))]),
    );
    let doc = Id::<Document>::mint();
    let key = DocumentKey::generate();
    let genesis = Id::<Snapshot>::genesis(doc);
    // The log: Bob's clocks 1 to 3, then Alice's clock 1.
    let log: [(u64, &[u8], &Person, u64); 4] = [
        (1, b"one", &bob, 1),
        (2, b"two", &bob, 2),
        (3, b"three", &bob, 3),
        (4, b"a", &alice, 1),
    ];
    let (latest, reference) = (Id::<Snapshot>::mint(), Id::<Snapshot>::mint());
    let latest_blob = snapshot_blob_folding(
        doc,
        served(latest, 4),
        b"latest",
        (&key, &alice.key),
        vec![(bob.public(), at(3)), (alice.public(), at(1))],
    );
    let fallback = |folded: u64| FallbackStart {
        start: started(
            snapshot_blob_folding(
                doc,
                served(reference, 2),
                b"reference",
                (&key, &alice.key),
                vec![(bob.public(), at(folded))],
            ),
            &alice.key,
        ),
        served: served(reference, 2),
    };
    let open = |start: Option<StartBlob>, covered: u64, fallback: Option<FallbackStart>| {
        let (mut state, rx, _doc, _key, _sk, _snap) = setup();
        state.handle_sync_event(SyncEvent::OpenDocumentReady {
            document_id: doc,
            doc_key: crate::vouched::Vouched::assumed(key.clone()),
            snapshot_payload: start,
            snapshot_id: if covered == 0 { genesis } else { latest },
            covered_seq: Seq::<Relay>::new(covered),
            answer: crate::document::SnapshotAnswer::Unproven,
            held_snapshot: None,
            fallback,
            doc_type: DocType::Trame,
            existence: crate::Existence::OnRelay,
            signing_keys: Vec::new(),
            role: Role::Owner,
            rotation_owed: ambre_core::RotationDebt::Settled,
            links: Vec::new(),
            writers: capped.clone(),
            departed: None,
        });
        (state, rx)
    };
    // Replays the deltas of the log past `from`, and answers what
    // reached the document.
    let replay = |state: &mut SyncState, from: u64| {
        for (seq, body, by, clock) in log.iter().filter(|entry| entry.0 > from) {
            state.handle_ws_message(WsServerMsg::Update {
                seq: Seq::<Relay>::new(*seq),
                update: make_update(doc, genesis, at(*clock), body, &key, &by.key),
            });
        }
    };

    // From the reference.
    let (mut state, rx) = open(
        Some(started(latest_blob.clone(), &alice.key)),
        4,
        Some(fallback(2)),
    );
    let events = drain(&rx);
    let snapshots: Vec<_> = events
        .iter()
        .filter_map(|e| match e {
            LogicEvent::RemoteSnapshot {
                payload,
                covered_seq,
                ..
            } => Some((payload.as_bytes().to_vec(), *covered_seq)),
            _ => None,
        })
        .collect();
    assert_eq!(snapshots, [(b"reference".to_vec(), Seq::<Relay>::new(2))]);
    assert_eq!(
        state.documents[&doc].last_seq,
        Seq::<Relay>::new(2),
        "the replay asks past the horizon of the reference"
    );
    replay(&mut state, 2);
    let (from_reference, warned) = applied_and_warned(&drain(&rx));
    assert_eq!(from_reference, [b"a".to_vec()]);
    assert_eq!(warned, [SyncWarningCode::WriterRefused]);

    // A full replay of the same log.
    let (mut full, full_rx) = open(None, 0, None);
    drain(&full_rx);
    replay(&mut full, 0);
    let (whole, _) = applied_and_warned(&drain(&full_rx));
    assert_eq!(whole, [b"one".to_vec(), b"two".to_vec(), b"a".to_vec()]);
    assert_eq!(&whole[2..], from_reference.as_slice(), "the same tail");
    assert_eq!(
        state.documents[&doc].applied_clocks(),
        full.documents[&doc].applied_clocks(),
        "the same clocks"
    );
    assert!(!state.documents[&doc].applied_past_cap(&capped));

    // A reference past the cap too: the replay starts at the first delta.
    let (state, rx) = open(Some(started(latest_blob, &alice.key)), 4, Some(fallback(3)));
    assert!(
        !drain(&rx)
            .iter()
            .any(|e| matches!(e, LogicEvent::RemoteSnapshot { .. }))
    );
    assert_eq!(state.documents[&doc].last_seq, Seq::<Relay>::ZERO);
}

/// Holds `SYNC-306` at the worker. A departure names the last clock this
/// user wrote: the clock sealed last, or a higher one a snapshot or an
/// echo held. A document that is not open names no cap, and its leave
/// fails closed before any request.
#[test]
fn a_departure_caps_the_leaver_at_the_last_clock_it_wrote() {
    let (mut state, rx, doc, _key, sk, _snap) = setup();
    let author = crate::sharing::Author {
        user_id: Id::<User>::mint(),
        signing_key: sk.clone(),
        member_keys: crate::sharing::test_member_keys(&ambre_core::FixedBytes::from_array([0; 32])),
    };
    let own = author.public();
    let at = Seq::<DeltaAuthor>::new;
    state.documents.get_mut(&doc).unwrap().local_clock = at(4);
    assert_eq!(state.leaving_cap(doc, &author), Some(at(4)), "sealed last");
    state.documents[&doc].note_applied(&own, at(2));
    assert_eq!(
        state.leaving_cap(doc, &author),
        Some(at(4)),
        "an older echo"
    );
    state.documents[&doc].note_applied(&own, at(6));
    assert_eq!(
        state.leaving_cap(doc, &author),
        Some(at(6)),
        "a later snapshot"
    );
    let other = Id::<Document>::mint();
    assert_eq!(state.leaving_cap(other, &author), None, "not open");

    state.user_id = Some(author.user_id);
    state.signing_key = Some(sk);
    state.exchange_key = Some(x25519_dalek::StaticSecret::from([7; 32]));
    state.member_keys = state
        .exchange_key
        .as_ref()
        .map(|xk| crate::sharing::test_member_keys(&crate::sharing::own_exchange_key(xk)));
    state.set_event_tx(ambre_bus::conduit::unbounded().0);
    let id = Seq::<Request>::new(1);
    // The census opens a document not open first (`SYNC-314`). The
    // departure itself still refuses to read a cap from nothing.
    state.leave_now(id, other);
    assert!(drain(&rx).iter().any(|e| matches!(
        e,
        LogicEvent::ApiError {
            request: ApiRequest::LeaveDocument,
            failure: ApiFailure::Local(ambre_core::LocalFailure::DocumentNotOpen),
            ..
        }
    )));
}

/// Holds `SYNC-403`: a departure and a revoke read the clocks of every open
/// document. A document whose replay still runs is left out, for its clocks
/// are short of what the relay holds.
#[test]
fn an_exit_from_a_space_reads_the_open_documents_whose_replay_is_done() {
    let (mut state, _rx, doc, key, sk, _snap) = setup();
    let author = || crate::sharing::Author {
        user_id: Id::<User>::from_bytes([1; 16]),
        signing_key: sk.clone(),
        member_keys: crate::sharing::test_member_keys(&ambre_core::FixedBytes::from_array([0; 32])),
    };
    let own = author().public();
    let at = Seq::<DeltaAuthor>::new;
    let member = ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array([9; 32]);
    let meta = Id::<Meta>::mint();
    state.channel_metas.insert(doc, meta);
    state.documents[&doc].note_applied(&member, at(6));
    state.documents.get_mut(&doc).unwrap().local_clock = at(4);
    let space = Id::<Document>::mint();
    let request = Seq::<Request>::new(1);
    let xk = x25519_dalek::StaticSecret::from([7; 32]);
    let read = |state: &SyncState| {
        let leave = state.leave_params((request, space), at(1), author(), xk.clone());
        let entry =
            crate::sharing::creation(space, &key, &crate::sharing::OwnKeys::test(&xk), &author())
                .unwrap()
                .entry;
        let footing = crate::key_vouch::Footing::created(space, &entry, &own).unwrap();
        let revoke = state.revoke_params(
            (request, space, Id::<User>::mint()),
            (key.clone(), author(), footing),
        );
        (leave.open.documents, revoke.open.documents)
    };
    let (left, removed) = read(&state);
    let log = meta.document_id();
    assert_eq!(left, [(doc, log, HashMap::from([(own, at(4))]))]);
    assert_eq!(removed.len(), 1);
    assert_eq!((removed[0].0, removed[0].1), (doc, log));
    assert_eq!(removed[0].2.get(&member), Some(&at(6)));

    state
        .documents
        .get_mut(&doc)
        .unwrap()
        .awaiting_initial_hydration = InitialReplay::Awaiting;
    let (left, removed) = read(&state);
    assert!(left.is_empty() && removed.is_empty(), "the replay runs");
}

/// Holds `SYNC-356`: a departure starts from the footing of the log it signs
/// at the end of. A segment stands on the log of its `meta`, so that footing
/// says nothing of a log of its own.
#[test]
fn a_departure_takes_the_footing_of_its_own_log_alone() {
    let (mut state, _rx, doc, key, sk, _snap) = setup();
    let author = || crate::sharing::Author {
        user_id: Id::<User>::from_bytes([1; 16]),
        signing_key: sk.clone(),
        member_keys: crate::sharing::test_member_keys(&ambre_core::FixedBytes::from_array([0; 32])),
    };
    let xk = x25519_dalek::StaticSecret::from([7; 32]);
    for (log, taken) in [(doc, true), (Id::<Document>::mint(), false)] {
        let own = crate::sharing::OwnKeys::test(&xk);
        let entry = crate::sharing::creation(log, &key, &own, &author())
            .unwrap()
            .entry;
        let footing = crate::key_vouch::Footing::created(log, &entry, &author().public());
        state.documents.get_mut(&doc).unwrap().footing = footing;
        let request = Seq::<Request>::new(1);
        let clock = Seq::<DeltaAuthor>::new(1);
        let leave = state.leave_params((request, doc), clock, author(), xk.clone());
        assert_eq!(leave.footing.is_some(), taken);
    }
}

/// A snapshot names no clock for a session that wrote
/// nothing. A clock of zero would claim a delta that does not exist.
#[test]
fn a_snapshot_names_no_clock_for_a_writer_of_nothing() {
    let (mut state, _rx, doc, _key, sk, _snap) = setup();
    let own =
        ambre_core::FixedBytes::<ambre_core::PublicKey>::from_array(sk.verifying_key().to_bytes());
    assert_eq!(state.documents[&doc].folded_clocks(&own), []);
    let at = Seq::<DeltaAuthor>::new(3);
    state.documents.get_mut(&doc).unwrap().local_clock = at;
    assert_eq!(state.documents[&doc].folded_clocks(&own), [(own, at)]);
}

/// Audit `N16`, at the delta. A space document checks its writers
/// against its own log, as any document does. A viewer of the space who
/// writes a catalogue entry, forwarded by the relay, reaches no document;
/// the owner's entry lands.
#[test]
fn a_viewers_catalogue_entry_reaches_no_space_document() {
    let (mut state, rx, _doc, _key, _sk, _snap) = setup();
    let (writers, [alice, _bob, carol, _dave]) = writers_of_a_shared_log();
    let space = Id::<Space>::mint().document_id();
    let key = DocumentKey::generate();
    let snapshot_id = Id::<Snapshot>::genesis(space);
    state.handle_command(ambre_bus::SyncCommand::OpenDocument {
        document_id: space,
        doc_type: DocType::Murmure,
        meta: None,
    });
    state.handle_sync_event(SyncEvent::OpenDocumentReady {
        document_id: space,
        doc_key: crate::vouched::Vouched::assumed(key.clone()),
        snapshot_payload: None,
        snapshot_id,
        covered_seq: Seq::<Relay>::ZERO,
        answer: crate::document::SnapshotAnswer::Unproven,
        held_snapshot: None,
        fallback: None,
        doc_type: DocType::Murmure,
        existence: crate::Existence::OnRelay,
        signing_keys: Vec::new(),
        role: Role::Owner,
        rotation_owed: ambre_core::RotationDebt::Settled,
        links: Vec::new(),
        writers: writers.clone(),
        departed: None,
    });
    drain(&rx);
    let entries = [
        (b"viewer's catalogue entry".as_slice(), &carol.key),
        (b"owner's catalogue entry".as_slice(), &alice.key),
    ];
    for (clock, (payload, by)) in (1..).zip(entries) {
        let update = make_update(
            space,
            snapshot_id,
            Seq::<DeltaAuthor>::new(clock),
            payload,
            &key,
            by,
        );
        state.handle_ws_message(WsServerMsg::Update {
            seq: Seq::<Relay>::new(clock),
            update,
        });
    }
    let (applied, _) = applied_and_warned(&drain(&rx));
    assert_eq!(applied, vec![b"owner's catalogue entry".to_vec()]);
    state.handle_sync_event(listing(space, 1, writers));
    let (applied, warned) = applied_and_warned(&drain(&rx));
    assert!(applied.is_empty(), "the viewer's entry reaches no document");
    assert_eq!(warned, vec![SyncWarningCode::WriterRefused]);
}

/// Holds `SYNC-211` for a snapshot: one the reader sealed opens nothing,
/// and the open falls back to the full replay. The owner's snapshot opens.
#[test]
fn a_snapshot_no_writer_signed_opens_nothing() {
    let (writers, [alice, _bob, carol, _dave]) = writers_of_a_shared_log();
    for (author, opens) in [(&carol, false), (&alice, true)] {
        let (mut state, rx, _doc, _key, _sk, _snap) = setup();
        let doc = Id::<Document>::mint();
        let key = DocumentKey::generate();
        let snapshot_id = Id::<Snapshot>::mint();
        state.handle_sync_event(SyncEvent::OpenDocumentReady {
            document_id: doc,
            doc_key: crate::vouched::Vouched::assumed(key.clone()),
            snapshot_payload: Some(started(
                snapshot_blob(doc, served(snapshot_id, 3), b"snap", &key, &author.key),
                &author.key,
            )),
            snapshot_id,
            covered_seq: Seq::<Relay>::new(3),
            answer: crate::document::SnapshotAnswer::Unproven,
            held_snapshot: None,
            fallback: None,
            doc_type: DocType::Trame,
            existence: crate::Existence::OnRelay,
            signing_keys: Vec::new(),
            role: Role::Owner,
            rotation_owed: ambre_core::RotationDebt::Settled,
            links: Vec::new(),
            writers: writers.clone(),
            departed: None,
        });
        let events = drain(&rx);
        let opened = events
            .iter()
            .any(|e| matches!(e, LogicEvent::RemoteSnapshot { .. }));
        assert_eq!(opened, opens);
        let expected_seq = if opens { 3 } else { 0 };
        assert_eq!(
            state.documents[&doc].last_seq,
            Seq::<Relay>::new(expected_seq)
        );
        if !opens {
            assert!(
                events
                    .iter()
                    .any(|e| matches!(e, LogicEvent::SyncWarning { .. }))
            );
        }
    }
    let doc_state = SyncDocumentState::new(
        Id::<Document>::mint(),
        DocumentKey::generate(),
        DocType::Trame,
        crate::Existence::OnRelay,
    );
    assert!(
        doc_state.writers == crate::membership_log::Writers::Unchecked,
        "a document with no anchored log checks no signer"
    );
}

/// Holds `SYNC-211`: a newcomer's delta can outrun the word that adds
/// them. It waits for a listing asked after it arrived, and only that
/// listing decides it. An answer to an earlier listing leaves it waiting.
#[test]
fn a_newcomers_delta_waits_for_the_listing_asked_after_it() {
    use crate::membership_log::tests::{Person, append, created};
    use ambre_protocol::MembershipAct;
    let (mut state, rx, doc, key, _sk, snap) = setup();
    let (alice, bob, erin) = (Person::new(1), Person::new(2), Person::new(5));
    let walk = |log: &[ambre_protocol::MembershipEntry]| {
        crate::membership_log::Writers::of(&crate::membership_log::Log::walk(
            crate::membership_log::tests::DOC,
            log.first().and_then(crate::membership_log::digest),
            log,
            crate::membership_log::no_self_join,
        ))
    };
    let mut log = created(&alice, &bob);
    let before = walk(&log);
    append(&mut log, &alice, &erin, MembershipAct::Invite, Role::Editor);
    let after = walk(&log);
    state.documents.get_mut(&doc).unwrap().writers = before.clone();

    let erins = |clock: u64, payload: &[u8]| {
        make_update(
            doc,
            snap,
            Seq::<DeltaAuthor>::new(clock),
            payload,
            &key,
            &erin.key,
        )
    };
    state.receive_update(Seq::<Relay>::new(1), erins(1, b"first"));
    state.receive_update(Seq::<Relay>::new(2), erins(2, b"second"));
    // The first asked listing 1. The second arrived after it was asked,
    // and waits for its answer before it asks again.
    assert_eq!(
        state.documents[&doc].directory_asked.latest(),
        ambre_core::Seq::nth(1)
    );
    assert_eq!(applied_and_warned(&drain(&rx)), (Vec::new(), Vec::new()));

    state.handle_sync_event(listing(doc, 1, before));
    assert_eq!(
        applied_and_warned(&drain(&rx)),
        (Vec::new(), vec![SyncWarningCode::WriterRefused]),
        "listing 1 settles the first delta alone"
    );
    assert_eq!(
        state.documents[&doc].directory_asked.latest(),
        ambre_core::Seq::nth(2),
        "and asks once more for the second"
    );
    state.handle_sync_event(listing(doc, 2, after));
    assert_eq!(
        applied_and_warned(&drain(&rx)),
        (vec![b"second".to_vec()], Vec::new()),
        "listing 2 names Erin, and her second delta lands"
    );
    assert!(state.documents[&doc].unvouched.is_empty());
}

/// Holds `SYNC-230`. A channel opens before the space whose catalogue
/// lists it. Its log walks under the rule of a document, so Erin, who
/// joined alone, is no writer and her delta is refused. The space opens
/// and the Logic thread marks the channel. The log walks again under the
/// space's rule, and the refused delta lands. A word of the space that
/// names no writer of the channel's creation grants nobody.
#[test]
fn a_channel_opened_before_its_space_walks_its_log_again_under_the_spaces_rule() {
    use crate::membership_log::tests::{DOC, Person, append};
    use crate::membership_log::{Log, SpaceWord, Writers, digest};
    use ambre_protocol::MembershipAct;
    let (mut state, rx, doc, key, _sk, snap) = setup();
    let (alice, erin, mallory) = (Person::new(1), Person::new(5), Person::new(9));
    let mut log = Vec::new();
    append(&mut log, &alice, &alice, MembershipAct::Create, Role::Owner);
    append(
        &mut log,
        &erin,
        &erin,
        MembershipAct::SelfJoin,
        Role::Editor,
    );
    let walk = |state: &SyncState| {
        let rule = state.log_rule(doc);
        let walked = Log::walk_under(DOC, log.first().and_then(digest), &log, &rule);
        Writers::under(&walked, &rule)
    };
    // The segment opens naming its meta, and the channel lists with no
    // space: the space is not open yet.
    let (channel_id, space_id) = (Id::<Channel>::mint(), Id::<Space>::mint());
    let meta = Id::<Meta>::mint();
    state.channel_metas.insert(doc, meta);
    let documents = vec![ambre_bus::ChannelDocument {
        document_id: meta.document_id(),
        kind: ambre_bus::ChannelDocumentKind::Meta,
    }];
    state.handle_command(ambre_bus::SyncCommand::OpenChannel {
        channel_id,
        listed_in: None,
        catalogue_key: None,
    });
    state.channel_listed(channel_id, None, Ok(documents));
    drain(&rx);
    let before = walk(&state);
    assert!(
        !before.admits(&erin.public()),
        "the self-join counts nowhere"
    );
    state.documents.get_mut(&doc).unwrap().writers = before.clone();

    let erins = make_update(
        doc,
        snap,
        Seq::<DeltaAuthor>::new(1),
        b"erin's message",
        &key,
        &erin.key,
    );
    state.receive_update(Seq::<Relay>::new(1), erins);
    state.handle_sync_event(listing(doc, 1, before));
    assert_eq!(
        applied_and_warned(&drain(&rx)),
        (Vec::new(), vec![SyncWarningCode::WriterRefused])
    );

    // The space opens: Logic marks the channel, and the log walks again.
    // Erin is a present member of the space, under the keys her
    // self-join names (`SYNC-227`).
    let word = SpaceWord {
        writers: HashSet::from([alice.public()]),
        present: std::collections::HashMap::from([(
            erin.id,
            crate::membership_log::MemberKeys {
                key: erin.public(),
                keys: crate::sharing::test_member_keys(&erin.exchange()),
            },
        )]),
        ..SpaceWord::default()
    };
    state.documents.insert(
        space_id.document_id(),
        SyncDocumentState::new(
            space_id.document_id(),
            DocumentKey::generate(),
            DocType::Murmure,
            crate::Existence::OnRelay,
        ),
    );
    state.handle_sync_event(SyncEvent::LogWalked {
        document_id: space_id.document_id(),
        word: word.clone(),
        heads: Default::default(),
    });
    assert_eq!(
        state.documents[&doc].directory_asked.latest(),
        ambre_core::Seq::nth(1),
        "no catalogue lists the channel yet: its log heeds no space"
    );
    state.handle_command(ambre_bus::SyncCommand::MarkChannelListed {
        channel_id,
        space_id,
        catalogue_key: ambre_bus::SealedChannelKey::from_bytes(Vec::new()),
    });
    assert_eq!(
        state.documents[&doc].directory_asked.latest(),
        ambre_core::Seq::nth(2),
        "the mark lists the members again"
    );
    let after = walk(&state);
    assert!(after.admits(&erin.public()) && after.admits(&alice.public()));
    state.handle_sync_event(listing(doc, 2, after));
    assert_eq!(
        applied_and_warned(&drain(&rx)),
        (vec![b"erin's message".to_vec()], Vec::new()),
        "the second walk lands the refused delta"
    );
    assert!(state.documents[&doc].refused.is_empty());

    // The same mark again walks nothing. A new word of the space walks
    // the channel again, and one no creator of the channel wrote in
    // grants nobody.
    state.handle_command(ambre_bus::SyncCommand::MarkChannelListed {
        channel_id,
        space_id,
        catalogue_key: ambre_bus::SealedChannelKey::from_bytes(Vec::new()),
    });
    assert_eq!(
        state.documents[&doc].directory_asked.latest(),
        ambre_core::Seq::nth(2)
    );
    state.handle_sync_event(SyncEvent::LogWalked {
        document_id: space_id.document_id(),
        word: SpaceWord {
            writers: HashSet::from([mallory.public()]),
            ..SpaceWord::default()
        },
        heads: Default::default(),
    });
    assert_eq!(
        state.documents[&doc].directory_asked.latest(),
        ambre_core::Seq::nth(3)
    );
    assert_eq!(walk(&state), Writers::granted(HashSet::new()));
}

/// Holds `SYNC-231`, fail closed. Mallory forges the log of a channel
/// that Alice's space lists. The channel opens before the space, so the
/// first walk runs under the rule of a document: it grants Mallory, and
/// her delta lands. Once the space opens, the second walk finds the
/// creation signed by no writer of the space. The open fails as
/// `RootOutsideSpace`, and her later deltas land nowhere.
#[test]
fn a_channel_log_rooted_outside_its_space_fails_the_open_at_the_second_walk() {
    use crate::membership_log::tests::{DOC, Person, append};
    use crate::membership_log::{Log, Root, SpaceWord, Writers, digest};
    use ambre_protocol::MembershipAct;
    let (mut state, rx, doc, key, _sk, snap) = setup();
    let (alice, mallory) = (Person::new(1), Person::new(9));
    let mut log = Vec::new();
    append(
        &mut log,
        &mallory,
        &mallory,
        MembershipAct::Create,
        Role::Owner,
    );
    let walk = |state: &SyncState| {
        let rule = state.log_rule(doc);
        let walked = Log::walk_under(DOC, log.first().and_then(digest), &log, &rule);
        (Writers::under(&walked, &rule), rule.root_of(&walked))
    };
    let answer =
        |asked: u64, (writers, root): (Writers, Root)| rooted_listing(doc, asked, writers, root);
    let (channel_id, space_id, meta) = (
        Id::<Channel>::mint(),
        Id::<Space>::mint(),
        Id::<Meta>::mint(),
    );
    state.channel_metas.insert(doc, meta);
    state.handle_command(ambre_bus::SyncCommand::OpenChannel {
        channel_id,
        listed_in: None,
        catalogue_key: None,
    });
    state.channel_listed(
        channel_id,
        None,
        Ok(vec![ambre_bus::ChannelDocument {
            document_id: meta.document_id(),
            kind: ambre_bus::ChannelDocumentKind::Meta,
        }]),
    );
    drain(&rx);
    let first = walk(&state);
    assert_eq!(
        first.1,
        Root::Free,
        "no space word: the first walk roots freely"
    );
    state.handle_sync_event(answer(1, first));
    let mallorys = |clock: u64, payload: &[u8]| {
        make_update(
            doc,
            snap,
            Seq::<DeltaAuthor>::new(clock),
            payload,
            &key,
            &mallory.key,
        )
    };
    state.receive_update(Seq::<Relay>::new(1), mallorys(1, b"forged"));
    assert_eq!(
        applied_and_warned(&drain(&rx)).0,
        vec![b"forged".to_vec()],
        "the first walk lets the forged delta land"
    );

    // The space opens with Alice its writer, and the channel walks again.
    state.documents.insert(
        space_id.document_id(),
        SyncDocumentState::new(
            space_id.document_id(),
            DocumentKey::generate(),
            DocType::Murmure,
            crate::Existence::OnRelay,
        ),
    );
    state.handle_sync_event(SyncEvent::LogWalked {
        document_id: space_id.document_id(),
        word: SpaceWord {
            writers: HashSet::from([alice.public()]),
            ..SpaceWord::default()
        },
        heads: Default::default(),
    });
    state.handle_command(ambre_bus::SyncCommand::MarkChannelListed {
        channel_id,
        space_id,
        catalogue_key: ambre_bus::SealedChannelKey::from_bytes(Vec::new()),
    });
    let second = walk(&state);
    assert_eq!(second.1, Root::Stranger);
    state.handle_sync_event(answer(2, second));
    let events = drain(&rx);
    assert!(
        events.iter().any(|e| matches!(
            e,
            LogicEvent::DocumentOpenFailed {
                document_id,
                cause: ambre_bus::OpenFailure::RootOutsideSpace,
            } if *document_id == doc
        )),
        "the second walk fails the open"
    );
    assert!(state.documents[&doc].unvouched.is_empty());
    assert!(state.documents[&doc].refused.is_empty());
    state.receive_update(Seq::<Relay>::new(2), mallorys(2, b"later"));
    assert!(
        applied_and_warned(&drain(&rx)).0.is_empty(),
        "nor does a later one"
    );
}

/// A channel that `creator` created, and `joiner` joined alone, opened
/// before its space, as `SYNC-231` sets it up. The first walk runs under
/// the rule of a document. The space opens with Alice its writer, and
/// the Logic thread marks the channel listed, so the log walks again.
fn walking_channel(
    creator: &crate::membership_log::tests::Person,
    joiner: Option<&crate::membership_log::tests::Person>,
) -> WalkingChannel {
    use crate::membership_log::tests::{Person, append};
    use crate::membership_log::{Log, SpaceWord, Writers, digest};
    use ambre_protocol::MembershipAct;
    let (mut state, rx, doc, key, sk, snap) = setup();
    state.signing_key = Some(sk);
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    let alice = Person::new(1);
    let mut log = Vec::new();
    append(
        &mut log,
        creator,
        creator,
        MembershipAct::Create,
        Role::Owner,
    );
    if let Some(joiner) = joiner {
        append(
            &mut log,
            joiner,
            joiner,
            MembershipAct::SelfJoin,
            Role::Editor,
        );
    }
    let (channel_id, space_id, meta) = (
        Id::<Channel>::mint(),
        Id::<Space>::mint(),
        Id::<Meta>::mint(),
    );
    state.channel_metas.insert(doc, meta);
    state.handle_command(ambre_bus::SyncCommand::OpenChannel {
        channel_id,
        listed_in: None,
        catalogue_key: None,
    });
    state.channel_listed(
        channel_id,
        None,
        Ok(vec![ambre_bus::ChannelDocument {
            document_id: meta.document_id(),
            kind: ambre_bus::ChannelDocumentKind::Meta,
        }]),
    );
    // The open lists the members, as the first listing.
    state.handle_list_document_members(None, doc);
    let rule = state.log_rule(doc);
    let walked = Log::walk_under(
        crate::membership_log::tests::DOC,
        log.first().and_then(digest),
        &log,
        &rule,
    );
    state.handle_sync_event(rooted_listing(
        doc,
        1,
        Writers::under(&walked, &rule),
        rule.root_of(&walked),
    ));
    state.documents.insert(
        space_id.document_id(),
        SyncDocumentState::new(
            space_id.document_id(),
            DocumentKey::generate(),
            DocType::Murmure,
            crate::Existence::OnRelay,
        ),
    );
    state.handle_sync_event(SyncEvent::LogWalked {
        document_id: space_id.document_id(),
        word: SpaceWord {
            writers: HashSet::from([alice.public()]),
            ..SpaceWord::default()
        },
        heads: Default::default(),
    });
    state.handle_command(ambre_bus::SyncCommand::MarkChannelListed {
        channel_id,
        space_id,
        catalogue_key: ambre_bus::SealedChannelKey::from_bytes(Vec::new()),
    });
    drain(&rx);
    drain_ws(&ws_rx);
    WalkingChannel {
        state,
        rx,
        ws_rx,
        doc,
        key,
        snap,
        log,
    }
}

/// What [`walking_channel`] hands a test.
struct WalkingChannel {
    state: SyncState,
    rx: ambre_bus::conduit::Receiver<LogicEvent>,
    ws_rx: ambre_bus::conduit::Receiver<Payload<ambre_protocol::WireFrame>>,
    doc: Id<Document>,
    key: DocumentKey,
    snap: Id<Snapshot>,
    log: Vec<ambre_protocol::MembershipEntry>,
}

/// The updates `ws_rx` carried to the relay, by their sealed bytes.
fn sealed_updates(
    ws_rx: &ambre_bus::conduit::Receiver<Payload<ambre_protocol::WireFrame>>,
) -> Vec<Update> {
    drain_ws(ws_rx)
        .into_iter()
        .filter_map(|m| match m {
            WsClientMsg::Update(u) => Some(u),
            _ => None,
        })
        .collect()
}

/// Holds `SYNC-232`, fail closed. Between the mark and the answer of the
/// walk, Mallory's delta lands nowhere, and the user's edit, snapshot
/// and presence seal nothing under her key. The walk finds the log
/// rooted outside the space: the held delta and the held edit are gone,
/// and a later edit seals nothing either.
#[test]
fn a_channel_log_walking_again_lands_and_seals_nothing_until_its_answer() {
    use crate::membership_log::tests::Person;
    use crate::membership_log::{Log, Writers, digest};
    let mallory = Person::new(9);
    let WalkingChannel {
        mut state,
        rx,
        ws_rx,
        doc,
        key,
        snap,
        log,
    } = walking_channel(&mallory, None);
    assert_eq!(
        state.documents[&doc].directory_asked.latest(),
        ambre_core::Seq::nth(2),
        "the mark walks the log again"
    );
    state.receive_update(
        Seq::<Relay>::new(1),
        make_update(
            doc,
            snap,
            Seq::<DeltaAuthor>::new(1),
            b"forged",
            &key,
            &mallory.key,
        ),
    );
    assert!(
        applied_and_warned(&drain(&rx)).0.is_empty(),
        "a writer of the first walk lands nothing while the log walks"
    );
    state.handle_command(SyncCommand::SendUpdate {
        document_id: doc,
        payload: b"secret".to_vec().into(),
        summary: None,
    });
    state.handle_command(SyncCommand::SendEphemeral {
        document_id: doc,
        payload: b"cursor".to_vec().into(),
    });
    assert!(
        drain_ws(&ws_rx).is_empty(),
        "no frame is sealed under the key the walk may disown"
    );
    assert!(matches!(
        state.snapshot_upload(doc, &b"fold".to_vec().into(), Seq::<Relay>::new(1)),
        Err(crate::error::SyncError::LogUnsettled)
    ));

    // An answer to the first listing, late, decides nothing.
    state.handle_sync_event(listing(doc, 1, Writers::granted(HashSet::new())));
    assert!(applied_and_warned(&drain(&rx)).0.is_empty());

    let rule = state.log_rule(doc);
    let walked = Log::walk_under(
        crate::membership_log::tests::DOC,
        log.first().and_then(digest),
        &log,
        &rule,
    );
    state.handle_sync_event(rooted_listing(
        doc,
        2,
        Writers::under(&walked, &rule),
        rule.root_of(&walked),
    ));
    let events = drain(&rx);
    assert!(events.iter().any(|e| matches!(
        e,
        LogicEvent::DocumentOpenFailed {
            cause: ambre_bus::OpenFailure::RootOutsideSpace,
            ..
        }
    )));
    assert!(applied_and_warned(&events).0.is_empty());
    assert!(drain_ws(&ws_rx).is_empty(), "the held edit is wiped");
    state.handle_command(SyncCommand::SendUpdate {
        document_id: doc,
        payload: b"later".to_vec().into(),
        summary: None,
    });
    assert!(drain_ws(&ws_rx).is_empty(), "nor is a later edit sealed");
}

/// Holds `SYNC-232` when the walk confirms the log. Alice created the
/// channel and Erin joined alone. The delta Alice sends and the edit of
/// this user wait for the walk. Its answer roots the log in the space:
/// the delta lands and the edit leaves, sealed, in the order written.
#[test]
fn a_channel_log_walked_again_and_confirmed_lands_and_seals_what_it_held() {
    use crate::membership_log::tests::Person;
    use crate::membership_log::{Log, Root, Writers, digest};
    let (alice, erin) = (Person::new(1), Person::new(5));
    let WalkingChannel {
        mut state,
        rx,
        ws_rx,
        doc,
        key,
        snap,
        log,
    } = walking_channel(&alice, Some(&erin));
    state.receive_update(
        Seq::<Relay>::new(1),
        make_update(
            doc,
            snap,
            Seq::<DeltaAuthor>::new(1),
            b"alice's",
            &key,
            &alice.key,
        ),
    );
    for payload in [b"first".to_vec(), b"second".to_vec()] {
        state.handle_command(SyncCommand::SendUpdate {
            document_id: doc,
            payload: payload.into(),
            summary: None,
        });
    }
    assert!(applied_and_warned(&drain(&rx)).0.is_empty());
    assert!(sealed_updates(&ws_rx).is_empty());

    let rule = state.log_rule(doc);
    let walked = Log::walk_under(
        crate::membership_log::tests::DOC,
        log.first().and_then(digest),
        &log,
        &rule,
    );
    assert_eq!(rule.root_of(&walked), Root::SpaceWriter);
    state.handle_sync_event(rooted_listing(
        doc,
        2,
        Writers::under(&walked, &rule),
        Root::SpaceWriter,
    ));
    assert_eq!(
        applied_and_warned(&drain(&rx)),
        (vec![b"alice's".to_vec()], Vec::new()),
        "the held delta lands"
    );
    let sent = sealed_updates(&ws_rx);
    let opened: Vec<Vec<u8>> = sent
        .iter()
        .map(|u| {
            let body = pipeline::open_update(u, &key).unwrap();
            pipeline::split_update_body(body)
                .unwrap()
                .delta
                .into_bytes()
        })
        .collect();
    assert_eq!(opened, [b"first".to_vec(), b"second".to_vec()]);
    assert!(matches!(
        state.documents[&doc].gate,
        crate::channels::LogGate::Open
    ));
}

/// The walk of the log of `doc` under the rule of its space, answered as
/// the listing `2`.
fn answer_walk(state: &mut SyncState, doc: Id<Document>, log: &[ambre_protocol::MembershipEntry]) {
    use crate::membership_log::{Log, Writers, digest};
    let rule = state.log_rule(doc);
    let walked = Log::walk_under(
        crate::membership_log::tests::DOC,
        log.first().and_then(digest),
        log,
        &rule,
    );
    state.handle_sync_event(rooted_listing(
        doc,
        2,
        Writers::under(&walked, &rule),
        rule.root_of(&walked),
    ));
}

/// A refused frame, as the sent log hands it back to seal again.
fn refused_frame(payload: &[u8]) -> UpdateFrame {
    pipeline::update_body(&TEST_NONCE, None, &payload.to_vec().into()).unwrap()
}

/// Holds `SYNC-234` on the resend path, fail closed. A frame the relay
/// refused, handed back to seal again while the log walks, seals
/// nothing. A walk that roots the log in the space seals it at its own
/// clock. One that finds the log rooted outside never seals it.
#[test]
fn a_refused_frame_waits_for_the_walk_and_leaves_at_its_own_clock() {
    use crate::membership_log::tests::Person;
    let (alice, erin, mallory) = (Person::new(1), Person::new(5), Person::new(9));
    let clock = Seq::<DeltaAuthor>::new(7);

    let WalkingChannel {
        mut state,
        ws_rx,
        doc,
        key,
        log,
        ..
    } = walking_channel(&alice, Some(&erin));
    state.resend_refused(doc, vec![(clock, refused_frame(b"refused"))], Vec::new());
    assert!(
        sealed_updates(&ws_rx).is_empty(),
        "no frame is sealed while the log walks"
    );
    answer_walk(&mut state, doc, &log);
    let sent = sealed_updates(&ws_rx);
    let [update] = sent.as_slice() else {
        panic!("one frame leaves, got {}", sent.len());
    };
    assert_eq!(update.public_data.clock, clock, "at its own clock");
    let body = pipeline::open_update(update, &key).unwrap();
    assert_eq!(
        pipeline::split_update_body(body)
            .unwrap()
            .delta
            .into_bytes(),
        b"refused"
    );

    let WalkingChannel {
        mut state,
        ws_rx,
        doc,
        log,
        ..
    } = walking_channel(&mallory, None);
    state.resend_refused(doc, vec![(clock, refused_frame(b"refused"))], Vec::new());
    answer_walk(&mut state, doc, &log);
    state.resend_refused(doc, vec![(clock, refused_frame(b"again"))], Vec::new());
    assert!(
        sealed_updates(&ws_rx).is_empty(),
        "a log rooted outside seals nothing"
    );
}

/// Holds `SYNC-234` on the bound of the walk, fail closed. Past
/// [`QUARANTINE_LIMIT`] held edits, the walk drops every edit it held,
/// the user learns it, and no edit leaves even once the walk answers.
#[test]
fn a_walk_past_its_bound_drops_its_edits_aloud_and_sends_none() {
    use crate::membership_log::tests::Person;
    let (alice, erin) = (Person::new(1), Person::new(5));
    let WalkingChannel {
        mut state,
        rx,
        ws_rx,
        doc,
        log,
        ..
    } = walking_channel(&alice, Some(&erin));
    let edit = |state: &mut SyncState| {
        state.handle_command(SyncCommand::SendUpdate {
            document_id: doc,
            payload: b"edit".to_vec().into(),
            summary: None,
        });
    };
    for _ in 0..QUARANTINE_LIMIT {
        edit(&mut state);
    }
    assert!(
        sendings(&drain(&rx)).is_empty(),
        "the bound holds every edit"
    );
    edit(&mut state);
    assert_eq!(
        sendings(&drain(&rx)),
        [Sending::Stopped],
        "the drop is said aloud"
    );
    answer_walk(&mut state, doc, &log);
    edit(&mut state);
    assert!(
        sealed_updates(&ws_rx).is_empty(),
        "no edit builds on one the relay lacks"
    );
}

/// Holds `SYNC-234` on the adoption path, fail closed. A writer of the
/// first walk signed a snapshot, fetched while the log walks. It reaches
/// no check of the Logic thread and is no known parent. A walk that finds
/// the log rooted outside adopts it never.
#[test]
fn a_snapshot_fetched_while_the_log_walks_is_not_adopted() {
    use crate::membership_log::tests::Person;
    let mallory = Person::new(9);
    let WalkingChannel {
        mut state,
        rx,
        doc,
        key,
        log,
        ..
    } = walking_channel(&mallory, None);
    let forged = Id::<Snapshot>::mint();
    let blob = snapshot_blob(doc, served(forged, 3), b"forged", &key, &mallory.key);
    state.adopt_fetched_snapshot(doc, forged, Seq::<Relay>::new(3), Some(blob.clone()));
    let events = drain(&rx);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, LogicEvent::PendingSnapshot { .. })),
        "the snapshot reaches no check"
    );
    assert!(
        applied_and_warned(&events).1.is_empty(),
        "nor is it reported broken"
    );
    assert!(!state.documents[&doc].known_snapshots.contains(&forged));

    answer_walk(&mut state, doc, &log);
    drain(&rx);
    state.adopt_fetched_snapshot(doc, forged, Seq::<Relay>::new(3), Some(blob));
    assert!(
        !drain(&rx)
            .iter()
            .any(|e| matches!(e, LogicEvent::PendingSnapshot { .. }))
    );
    assert!(!state.documents[&doc].known_snapshots.contains(&forged));
}

/// `SYNC-362`, audit `W630`: one fetch of an announced snapshot runs per
/// document. The announces that come meanwhile start none, and the latest of
/// them runs once the fetch ends.
#[test]
fn one_snapshot_fetch_runs_per_document() {
    use crate::snapshot_fetch::SnapshotFetch;
    let mut fetch = SnapshotFetch::Idle;
    let (a, b, c) = (
        Id::<Snapshot>::mint(),
        Id::<Snapshot>::mint(),
        Id::<Snapshot>::mint(),
    );
    let at = |n| Seq::<Relay>::new(n);
    assert_eq!(fetch.announce(a, at(1)), Some((a, at(1))), "the first runs");
    assert_eq!(fetch.announce(b, at(2)), None, "a second waits");
    assert_eq!(fetch.announce(c, at(3)), None, "a third replaces it");
    assert_eq!(fetch.ended(), Some((c, at(3))), "the latest runs next");
    assert_eq!(fetch.ended(), None, "nothing waits after it");
    assert_eq!(fetch.announce(b, at(4)), Some((b, at(4))), "idle again");
}

/// Holds `SYNC-377`: a listing whose walked log names another role for this
/// client reaches the open document. A row the log removed reads as a
/// viewer. A row the log does not reach changes nothing, and a role the
/// document already holds says nothing.
#[test]
fn a_role_a_walk_names_during_the_session_reaches_the_document() {
    let (mut state, rx, doc, _, _, _) = setup();
    let me = Id::<User>::mint();
    state.user_id = Some(me);
    let row = |role, standing| MemberInfo {
        user_id: me,
        display_name: ambre_core::Validated::<ambre_core::DisplayName>::parse("Me")
            .expect("a name"),
        email: ambre_core::Email::new("me@example.org".to_owned()),
        role,
        standing,
        consent: ambre_bus::Consent::Accepted,
        avatar: None,
    };
    let list = |state: &mut SyncState, members: Vec<MemberInfo>| {
        let asked = state
            .documents
            .get_mut(&doc)
            .expect("open")
            .directory_asked
            .issue();
        state.handle_sync_event(crate::SyncEvent::DocumentMembersReady {
            id: None,
            asked,
            document_id: doc,
            word: crate::membership_log::SpaceWord::default(),
            rotation_owed: ambre_core::RotationDebt::Settled,
            members,
            signing_keys: Vec::new(),
            heads: Default::default(),
            writers: Default::default(),
            departed: None,
            revoked: None,
            root: Default::default(),
        });
        drain(&rx)
            .into_iter()
            .filter_map(|event| match event {
                LogicEvent::DocumentRole { document_id, role } if document_id == doc => Some(role),
                _ => None,
            })
            .collect::<Vec<Role>>()
    };
    let held = |state: &SyncState| state.documents.get(&doc).expect("open").role;
    assert_eq!(
        list(
            &mut state,
            vec![row(Role::Owner, ambre_bus::MemberStanding::Unverified)]
        ),
        [],
        "a row the log does not reach"
    );
    assert_eq!(held(&state), Role::Owner);
    assert_eq!(
        list(
            &mut state,
            vec![row(Role::Viewer, ambre_bus::MemberStanding::Verified)]
        ),
        [Role::Viewer]
    );
    assert_eq!(held(&state), Role::Viewer);
    assert_eq!(
        list(
            &mut state,
            vec![row(Role::Viewer, ambre_bus::MemberStanding::Verified)]
        ),
        [],
        "the role held already"
    );
    assert_eq!(
        list(
            &mut state,
            vec![row(Role::Editor, ambre_bus::MemberStanding::Verified)]
        ),
        [Role::Editor]
    );
    assert_eq!(
        list(
            &mut state,
            vec![row(Role::Editor, ambre_bus::MemberStanding::Revoked)]
        ),
        [Role::Viewer],
        "a row the log removed"
    );
}

/// Holds `SETTINGS-067`: an open reports its document as its user's alone
/// only while the log bound that user and no one else. So a settings
/// document another member joined is refused.
#[test]
fn an_open_is_alone_only_while_the_log_binds_its_user_alone() {
    use crate::membership_log::tests::Person;
    use crate::membership_log::{Draft, LogHead, digest, sign};
    let document_id = Id::<Document>::mint();
    let (alice, bob) = (Person::new(0x41), Person::new(0x42));
    let alice_xk = ambre_crypto::MasterSeed::from_array([0x41; 32]).derive_exchange_key();
    let bob_xk = ambre_crypto::MasterSeed::from_array([0x42; 32]).derive_exchange_key();
    let k0 = DocumentKey::generate();
    let draft = |member: &Person, xk: &x25519_dalek::StaticSecret, act, role| Draft {
        document: document_id,
        member: member.id,
        member_key: member.public(),
        member_keys: crate::sharing::test_member_keys(&(crate::sharing::own_exchange_key(xk))),
        wrap: None,
        act,
        role,
        key: Some(k0.id()),
    };
    let create = sign(
        draft(
            &alice,
            &alice_xk,
            ambre_protocol::MembershipAct::Create,
            Role::Owner,
        ),
        LogHead::EMPTY,
        alice.id,
        &alice.key,
    )
    .unwrap();
    let anchor = digest(&create).unwrap();
    let alice_copy = crate::sharing::wrap_anchored_b64(
        &alice_xk,
        &crate::sharing::own_exchange_key(&alice_xk),
        document_id,
        &k0,
        Some(anchor),
    )
    .unwrap();
    // The creator commits to its own copy, as a settings claim does
    // (`SYNC-376`).
    let seal = sign(
        Draft {
            wrap: Some(ambre_crypto::kem_wrap::wrap_digest(&alice_copy)),
            ..draft(
                &alice,
                &alice_xk,
                ambre_protocol::MembershipAct::Seal,
                Role::Owner,
            )
        },
        LogHead::EMPTY.after(anchor),
        alice.id,
        &alice.key,
    )
    .unwrap();
    let invite = sign(
        draft(
            &bob,
            &bob_xk,
            ambre_protocol::MembershipAct::Invite,
            Role::Editor,
        ),
        LogHead::EMPTY.after(anchor).after(digest(&seal).unwrap()),
        alice.id,
        &alice.key,
    )
    .unwrap();
    let alice_row = || http::MemberEntry {
        user_id: alice.id,
        signing_pub_key: http::ServedKey::of(alice.public()),
        exchange_pub_key: http::ServedKey::of(crate::sharing::own_exchange_key(&alice_xk)),
        doc_key_enc: alice_copy.clone(),
        role: Role::Owner,
        wrapper_exchange_pub_key: http::ServedKey::of(crate::sharing::own_exchange_key(&alice_xk)),
        wrapper_signing_pub_key: http::ServedKey::of(crate::sharing::test_signing(
            &crate::sharing::own_exchange_key(&alice_xk),
        )),
    };
    let alone = |log: &[&ambre_protocol::MembershipEntry]| {
        let resp = http::MembersResponse {
            members: vec![alice_row()],
            rotation_owed: ambre_core::RotationDebt::Settled,
            log: log
                .iter()
                .map(|e| membership_log::encode(e).unwrap())
                .collect(),
        };
        SyncState::opened_from_members(
            &resp,
            (document_id, document_id),
            &crate::sharing::OwnKeys::test(&alice_xk),
            Some(alice.id),
            &membership_log::LogRule::document(),
            &crate::key_vouch::Roots::default(),
            None,
        )
        .map(|opened| opened.alone)
        .map_err(|(cause, _)| cause)
    };
    assert_eq!(
        alone(&[&create, &seal]),
        Ok(crate::updates::members_answer::BoundAlone::Alone)
    );
    assert_eq!(
        alone(&[&create, &seal, &invite]),
        Ok(crate::updates::members_answer::BoundAlone::Shared)
    );
    // A log that does not walk from its anchor binds no one alone.
    assert_eq!(
        alone(&[]),
        Ok(crate::updates::members_answer::BoundAlone::Shared)
    );
}

/// The pin of the link `person` sends (`SYNC-359`). Its member keys are those
/// of the exchange key the Master Seed of its seed byte derives, as the
/// entries of these tests name them.
fn link_pin(person: &crate::membership_log::tests::Person) -> FixedBytes<ambre_core::InviterPin> {
    let xk =
        ambre_crypto::MasterSeed::from_array([person.id.as_bytes()[0]; 32]).derive_exchange_key();
    ambre_crypto::inviter_pin(
        &person.public(),
        &crate::sharing::test_member_keys(&crate::sharing::own_exchange_key(&xk)),
    )
}

// The runner skips a unit test binary that names no browser.
#[cfg(target_arch = "wasm32")]
wasm_bindgen_test::wasm_bindgen_test_configure!(run_in_browser);

/// `SYNC-341`: the relay answers a snapshot upload with 507. The upload runs
/// over the `fetch` of the browser, which the test answers. The worker keeps
/// the snapshot, and a read of the limits with room sends it again.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen_test::wasm_bindgen_test]
async fn a_snapshot_the_cap_refused_leaves_again_on_room() {
    use crate::http::scripted::{answer_fetch, fetched};
    answer_fetch(507, &serde_json::json!({ "error": "STORAGE_FULL" }));
    let (mut state, _rx, doc, _key, sk, _snap) = setup();
    state.signing_key = Some(sk);
    state.api_base = crate::http::Url::<crate::RelayHost>::new("relay.test".to_owned());
    state.tokens = session("access-1", "refresh-1").tokens;
    let (event_tx, events) = ambre_bus::conduit::unbounded();
    state.event_tx = Some(event_tx);

    let covered_seq = Seq::<Relay>::new(3);
    state.handle_send_snapshot(doc, b"snap".to_vec().into(), covered_seq);
    let refused = events.recv().await.expect("the upload answers");
    assert!(matches!(
        &refused,
        SyncEvent::UploadCapped {
            document_id,
            upload: crate::CappedUpload::Snapshot { payload, covered_seq: covered },
        } if *document_id == doc && payload.as_bytes() == b"snap" && *covered == covered_seq
    ));
    assert_eq!(fetched().len(), 1);

    state.handle_sync_event(refused);
    assert_eq!(state.documents[&doc].capped_uploads.len(), 1);
    state.handle_sync_event(SyncEvent::DocumentList {
        id: ambre_core::Seq::<ambre_bus::Request>::new(1),
        asked: ambre_core::Seq::ZERO,
        documents: Vec::new(),
        limits: ambre_bus::InstanceLimits {
            cap: Some(ambre_bus::StorageUse {
                cap: ambre_core::Count::new(1000),
                stored: ambre_core::Count::new(10),
            }),
            retention: None,
        },
    });
    assert!(state.documents[&doc].capped_uploads.is_empty());
    let again = events.recv().await.expect("the second upload answers");
    assert!(matches!(again, SyncEvent::UploadCapped { document_id, .. } if document_id == doc));
    let urls = fetched();
    assert_eq!(urls.len(), 2, "the snapshot left again: {urls:?}");
    assert!(
        urls.iter()
            .all(|url| url.ends_with(&format!("/documents/{doc}/snapshot/upload-id")))
    );
}

/// `SYNC-438`: a document made while the relay is out of reach keeps its edits.
/// Its creation is asked again with no edit of the user. The page hears of
/// a fault that lasts, then that the edits leave. A refusal by name asks
/// nothing again.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_creation_the_relay_failed_is_asked_again() {
    let local = tokio::task::LocalSet::new();
    let _spawns = local.enter();
    let (mut state, rx, doc, key, sk, _snap) = setup();
    let exchange = x25519_dalek::StaticSecret::from([7; 32]);
    state.member_keys = Some(crate::sharing::test_member_keys(
        &crate::sharing::own_exchange_key(&exchange),
    ));
    state.exchange_key = Some(exchange);
    state.signing_key = Some(sk);
    state.user_id = Some(Id::<User>::mint());
    let (event_tx, _events) = ambre_bus::conduit::unbounded();
    state.event_tx = Some(event_tx);
    let (ws_tx, ws_rx) = ambre_bus::conduit::unbounded();
    state.set_mock_ws(ws_tx);
    state.documents.get_mut(&doc).expect("open").existence = crate::Existence::LocalOnly;
    let fail = |state: &mut SyncState, failure| {
        state.handle_sync_event(SyncEvent::DocumentCreateFailed {
            document_id: doc,
            failure: crate::http::Failed { failure },
        });
        state.documents[&doc].creating
    };

    state.handle_send_update(doc, b"a".to_vec());
    for _ in 0..=RESEND_RETRY_LIMIT.get() {
        assert!(state.documents[&doc].creating == LazyCreate::InFlight);
        assert!(fail(&mut state, ambre_core::ApiFailure::NoAnswer) == LazyCreate::Waits);
        state.handle_send_update(doc, b"b".to_vec());
        assert!(state.documents[&doc].creating == LazyCreate::Waits);
        state.handle_sync_event(SyncEvent::CreateRetry { document_id: doc });
    }
    assert_eq!(sendings(&drain(&rx)), [Sending::Retries], "told once");
    state.handle_sync_event(SyncEvent::DocumentMaterialized { document_id: doc });
    assert_eq!(sendings(&drain(&rx)), [Sending::Flows]);
    let left = opened_updates(drain_ws(&ws_rx), &[&key]);
    assert_eq!(left.len(), 7, "each edit left once");
    assert_eq!(left[0].2, b"a".to_vec());

    let state_of = state.documents.get_mut(&doc).expect("open");
    state_of.existence = crate::Existence::LocalOnly;
    state.handle_send_update(doc, b"c".to_vec());
    let refused = ambre_core::ApiFailure::Relay {
        status: ambre_core::HttpStatus::new(403),
        code: Some(ambre_core::RefusalCode::Forbidden),
    };
    assert!(fail(&mut state, refused) == LazyCreate::Idle);
}

/// `trigger_lazy_create` sends one creation however many updates ask for it.
/// Each task it spawns holds the tokens of the session, so their count is the
/// count of tasks. The set is never run: no request leaves.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_document_is_created_once_while_its_creation_is_in_flight() {
    let local = tokio::task::LocalSet::new();
    let _spawns = local.enter();
    let (mut state, _rx, doc, _key, sk, _snap) = setup();
    let exchange = x25519_dalek::StaticSecret::from([7; 32]);
    state.member_keys = Some(crate::sharing::test_member_keys(
        &crate::sharing::own_exchange_key(&exchange),
    ));
    state.exchange_key = Some(exchange);
    state.signing_key = Some(sk);
    state.user_id = Some(Id::<User>::mint());
    let (event_tx, _events) = ambre_bus::conduit::unbounded();
    state.event_tx = Some(event_tx);

    let idle = Rc::strong_count(&state.tokens);
    state.trigger_lazy_create(doc);
    assert!(state.documents[&doc].creating == LazyCreate::InFlight);
    assert_eq!(Rc::strong_count(&state.tokens), idle + 1);
    state.trigger_lazy_create(doc);
    assert_eq!(Rc::strong_count(&state.tokens), idle + 1, "one creation");
}
