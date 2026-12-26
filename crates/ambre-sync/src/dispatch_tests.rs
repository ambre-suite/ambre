use super::*;
use ambre_bus::{LinkReceipt, LogicEvent, SyncCommand};
use ambre_core::FixedBytes;
use ambre_core::id::{Channel, Document, Id, Message};

/// The receipt the key of the public dev seed signs over `thread` in
/// `channel`, as a development relay does.
fn dev_receipt(channel: Id<Channel>, thread: Id<Document>) -> LinkReceipt {
    let transcript = ambre_protocol::thread_erasure::link_transcript(channel, thread);
    let relay = ed25519_dalek::SigningKey::from_bytes(&[0x4c; 32]);
    LinkReceipt {
        thread,
        signature: FixedBytes::from_array(
            ed25519_dalek::Signer::sign(&relay, transcript.as_bytes()).to_bytes(),
        ),
    }
}

/// `SYNC-372`: a check vouches for a thread under a receipt the link key
/// signed over that channel and that thread. It answers nothing under a
/// receipt of another thread, of another channel, or none.
#[test]
fn a_check_vouches_for_a_thread_only_under_a_receipt_that_counts() {
    let (sink, rx) = crate::LogicSink::channel();
    let mut state = SyncState::new(
        sink,
        crate::http::Url::<crate::RelayHost>::new(String::new()),
    );
    let (channel_id, thread, root) = (
        Id::<Channel>::mint(),
        Id::<Document>::mint(),
        Id::<Message>::mint(),
    );
    let check = |receipts: Vec<LinkReceipt>| SyncCommand::CheckThread {
        channel_id,
        root,
        thread,
        receipts,
    };
    for receipts in [
        Vec::new(),
        vec![dev_receipt(Id::<Channel>::mint(), thread)],
        vec![LinkReceipt {
            thread,
            ..dev_receipt(channel_id, Id::<Document>::mint())
        }],
    ] {
        state.handle_command(check(receipts));
    }
    assert!(rx.try_iter().next().is_none(), "no receipt counts");
    state.handle_command(check(vec![dev_receipt(channel_id, thread)]));
    let answered: Vec<LogicEvent> = rx.try_iter().collect();
    assert!(
        matches!(answered.as_slice(), [LogicEvent::ThreadVouched { channel_id: c, root: r, thread: t }]
            if *c == channel_id && *r == root && *t == thread),
        "{answered:?}"
    );
}

/// `SYNC-334`, from the command: a thread under no receipt that counts sends
/// one ask, and a thread under one sends none. The task holds the tokens of
/// the session, so their count tells whether one left. No task ever runs.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_thread_asks_a_receipt_only_when_none_counts() {
    let local = tokio::task::LocalSet::new();
    let _spawns = local.enter();
    let (sink, _rx) = crate::LogicSink::channel();
    let mut state = SyncState::new(
        sink,
        crate::http::Url::<crate::RelayHost>::new(String::new()),
    );
    let (event_tx, _events) = ambre_bus::conduit::unbounded();
    state.event_tx = Some(event_tx);
    let (channel_id, thread) = (Id::<Channel>::mint(), Id::<Document>::mint());
    let mut ask = |receipts: Vec<LinkReceipt>| {
        let before = std::rc::Rc::strong_count(&state.tokens);
        state.handle_command(SyncCommand::FreshenReceipt {
            channel_id,
            segment: Id::<ambre_core::id::Segment>::mint(),
            root: Id::<Message>::mint(),
            thread,
            receipts,
        });
        std::rc::Rc::strong_count(&state.tokens) - before
    };
    assert_eq!(ask(vec![dev_receipt(channel_id, thread)]), 0);
    assert_eq!(ask(vec![dev_receipt(Id::<Channel>::mint(), thread)]), 1);
}

/// `AUTHOR-043`: a check vouches for a registry entry only when one key the
/// directory binds to the user it names signed it. An entry Mallory signs
/// naming Alice, one naming a stranger, and any entry of a document that is
/// not open answer nothing (audit `W700`).
#[test]
fn a_check_vouches_for_a_registry_entry_only_under_its_users_key() {
    use ambre_core::id::User;
    let (sink, rx) = crate::LogicSink::channel();
    let mut state = SyncState::new(
        sink,
        crate::http::Url::<crate::RelayHost>::new(String::new()),
    );
    let document_id = Id::<Document>::mint();
    let mut doc_state = crate::SyncDocumentState::new(
        document_id,
        ambre_crypto::DocumentKey::generate(),
        ambre_core::DocType::Prose,
        crate::Existence::OnRelay,
    );
    let alice_key = ambre_crypto::MasterSeed::from_array([0x41; 32]).derive_signing_key();
    let mallory_key = ambre_crypto::MasterSeed::from_array([0x4d; 32]).derive_signing_key();
    let (alice, mallory) = (Id::<User>::mint(), Id::<User>::mint());
    let public = |key: &ed25519_dalek::SigningKey| {
        FixedBytes::<ambre_core::PublicKey>::from_array(key.verifying_key().to_bytes())
    };
    doc_state.set_signing_keys([(public(&alice_key), alice), (public(&mallory_key), mallory)]);
    state.documents.insert(document_id, doc_state);
    let identity = |key, user, fill| {
        ambre_crypto::peer::session_identity(
            key,
            user,
            document_id,
            FixedBytes::from_array([fill; 16]),
        )
    };
    let honest = identity(&alice_key, alice, 1);
    let forged = identity(&mallory_key, alice, 2);
    let stranger = identity(&mallory_key, Id::<User>::mint(), 3);
    state.handle_command(SyncCommand::CheckPeers {
        document_id: Id::<Document>::mint(),
        entries: vec![honest.clone()],
    });
    assert!(
        rx.try_iter().next().is_none(),
        "a closed document answers nothing"
    );
    state.handle_command(SyncCommand::CheckPeers {
        document_id,
        entries: vec![forged, honest.clone(), stranger],
    });
    let answered: Vec<LogicEvent> = rx.try_iter().collect();
    assert!(
        matches!(answered.as_slice(), [LogicEvent::PeersVouched { document_id: d, entries }]
            if *d == document_id && *entries == vec![honest.clone()]),
        "{answered:?}"
    );
}

/// `AUTHOR-048`: a check vouches for the registry entry of a member who left,
/// under the key the signed log bound to them. An entry that names them under
/// another key is refused.
#[test]
fn a_check_vouches_for_the_entry_of_a_member_who_left() {
    use crate::membership_log::tests::{DOC, Person, append, created};
    use ambre_protocol::MembershipAct;
    let (alice, bob) = (Person::new(1), Person::new(2));
    let mut entries = created(&alice, &bob);
    append(
        &mut entries,
        &bob,
        &bob,
        MembershipAct::Revoke,
        ambre_core::Role::Editor,
    );
    let walked = crate::membership_log::Log::walk(
        DOC,
        entries.first().and_then(crate::membership_log::digest),
        &entries,
        crate::membership_log::no_self_join,
    );
    let (sink, rx) = crate::LogicSink::channel();
    let mut state = SyncState::new(
        sink,
        crate::http::Url::<crate::RelayHost>::new(String::new()),
    );
    let document_id = Id::<Document>::mint();
    let mut doc_state = crate::SyncDocumentState::new(
        document_id,
        ambre_crypto::DocumentKey::generate(),
        ambre_core::DocType::Murmure,
        crate::Existence::OnRelay,
    );
    doc_state.set_signing_keys([(alice.public(), alice.id)]);
    doc_state.set_writers(crate::membership_log::Writers::of(&walked));
    state.documents.insert(document_id, doc_state);
    let identity = |key, fill| {
        ambre_crypto::peer::session_identity(
            key,
            bob.id,
            document_id,
            FixedBytes::from_array([fill; 16]),
        )
    };
    let (own, forged) = (identity(&bob.key, 1), identity(&alice.key, 2));
    state.handle_command(SyncCommand::CheckPeers {
        document_id,
        entries: vec![forged, own.clone()],
    });
    let answered: Vec<LogicEvent> = rx.try_iter().collect();
    assert!(
        matches!(answered.as_slice(), [LogicEvent::PeersVouched { entries, .. }]
            if *entries == vec![own]),
        "{answered:?}"
    );
}

/// `AUTHOR-044`: a document the relay does not hold has no directory, and its
/// one member is the signed-in user. A check there vouches for the entries
/// that user's own key signed, so what an earlier session wrote keeps its
/// author. An entry another key signed under that name is refused, and so is
/// any entry of a document the relay holds, whose directory alone answers.
#[test]
fn a_check_vouches_for_the_users_own_entries_in_a_document_the_relay_lacks() {
    let own_key = || ambre_crypto::MasterSeed::from_array([0x41; 32]).derive_signing_key();
    let other_key = ambre_crypto::MasterSeed::from_array([0x4d; 32]).derive_signing_key();
    let own = Id::<ambre_core::id::User>::mint();
    let answered = |existence| {
        let (sink, rx) = crate::LogicSink::channel();
        let mut state = SyncState::new(
            sink,
            crate::http::Url::<crate::RelayHost>::new(String::new()),
        );
        state.user_id = Some(own);
        state.signing_key = Some(own_key());
        let document_id = Id::<Document>::mint();
        state.documents.insert(
            document_id,
            crate::SyncDocumentState::new(
                document_id,
                ambre_crypto::DocumentKey::generate(),
                ambre_core::DocType::Prose,
                existence,
            ),
        );
        let identity = |key: &ed25519_dalek::SigningKey, fill| {
            ambre_crypto::peer::session_identity(
                key,
                own,
                document_id,
                FixedBytes::from_array([fill; 16]),
            )
        };
        let honest = identity(&own_key(), 1);
        state.handle_command(SyncCommand::CheckPeers {
            document_id,
            entries: vec![identity(&other_key, 2), honest.clone()],
        });
        let passed: Vec<_> = rx
            .try_iter()
            .filter_map(|event| match event {
                LogicEvent::PeersVouched { entries, .. } => Some(entries),
                _ => None,
            })
            .flatten()
            .collect();
        (passed, honest)
    };
    let (passed, honest) = answered(crate::Existence::LocalOnly);
    assert_eq!(passed, vec![honest]);
    assert!(answered(crate::Existence::OnRelay).0.is_empty());
}
