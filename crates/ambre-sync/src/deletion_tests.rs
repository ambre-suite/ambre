use super::*;
use crate::http::scripted::{Scripted, session};
use ambre_core::id::{Channel, Document, Id, User};
use ambre_core::{Confidential, Encoded, EncodedLogEntry, Passphrase};
use ambre_crypto::keys::MasterSeed;
use serde_json::{Value, json};

const PASSPHRASE: &str = "violet-harbor-quietly-folds-ninety-kites";

fn passphrase(text: &str) -> Confidential<Passphrase> {
    Confidential::<Passphrase>::new(text.to_owned())
}

fn root() -> Url<ApiRoot> {
    Url::<ApiRoot>::of(
        http::UrlScheme::Https,
        &Url::<http::RelayHost>::new("relay.test".to_owned()),
    )
}

fn seed() -> MasterSeed {
    MasterSeed::from_array([7; 32])
}

fn author() -> Author {
    Author {
        user_id: Id::<User>::mint(),
        signing_key: seed().derive_signing_key(),
        member_keys: crate::sharing::test_member_keys(&FixedBytes::from_array([0; 32])),
    }
}

/// The answer of `GET /keys/master`, sealed under [`PASSPHRASE`].
fn stored() -> Value {
    let chosen = ambre_crypto::strength::ChosenPassphrase::check(passphrase(PASSPHRASE)).unwrap();
    let sealed = crate::auth::seal_seed(&seed(), &chosen).unwrap();
    let key = FixedBytes::<ambre_core::PublicKey>::from_array(
        seed().derive_signing_key().verifying_key().to_bytes(),
    );
    json!({
        "master_key_enc": sealed.master_key_enc,
        "master_key_salt": sealed.master_key_salt,
        "signing_pubkey": key,
    })
}

fn holding(id: Id<Document>, standing: DeletionStanding) -> Holding {
    Holding {
        id,
        doc_type: ambre_core::DocType::Prose,
        standing,
        channel: None,
    }
}

/// The plan of an account that holds `documents`, as the relay answers it.
fn plan(documents: Vec<Holding>) -> Vec<u8> {
    postcard::to_allocvec(&DeletionPlan {
        documents,
        organizations: Vec::new(),
    })
    .unwrap()
}

/// The end of the log of `document`, one entry long.
fn head(document: Id<Document>) -> Value {
    let owner = seed().derive_signing_key();
    let entry = crate::membership_log::sign(
        crate::membership_log::Draft {
            document,
            member: Id::<User>::mint(),
            member_key: FixedBytes::from_array(owner.verifying_key().to_bytes()),
            member_keys: crate::sharing::test_member_keys(&FixedBytes::from_array([6; 32])),
            wrap: None,
            act: ambre_protocol::MembershipAct::Create,
            role: ambre_bus::Role::Owner,
            key: Some(ambre_crypto::DocumentKey::generate().id()),
        },
        crate::membership_log::LogHead::EMPTY,
        Id::<User>::mint(),
        &owner,
    )
    .unwrap();
    let last: Encoded<EncodedLogEntry> = crate::membership_log::encode(&entry).unwrap();
    json!({"meta_id": document.to_string(), "role": "editor", "length": 1, "last": last})
}

/// The members answer of `document`, which serves the same log.
fn members(document: Id<Document>) -> Value {
    json!({"members": [], "log": [head(document)["last"].clone()]})
}

/// Runs a deletion under `typed` against `relay`, with each step it told.
async fn run(
    relay: &Scripted,
    author: &Author,
    typed: &str,
) -> (
    Result<Option<DeletionPlan>, KeyWriteFailure>,
    Vec<DeletionStep>,
) {
    let told = std::cell::RefCell::new(Vec::new());
    let ended = Account {
        transport: relay,
        auth: &session("a", "r"),
        api: &root(),
        author,
        own: &OwnKeys::test(&x25519_dalek::StaticSecret::from([9; 32])),
    }
    .answer(DeletionAsk::Run(passphrase(typed)), |step| {
        told.borrow_mut().push(step)
    })
    .await;
    (ended, told.into_inner())
}

/// The body of the request at `place`.
fn body(relay: &Scripted, place: usize) -> Value {
    let sent = relay.sent.borrow();
    let (_, body) = sent[place].body.as_ref().expect("a body");
    serde_json::from_slice(body.as_bytes()).unwrap()
}

/// How the run ended, for a run no step of which failed.
fn ended_well(ended: Result<Option<DeletionPlan>, KeyWriteFailure>) -> Option<DeletionPlan> {
    match ended {
        Ok(plan) => plan,
        Err(KeyWriteFailure::Auth(cause)) => panic!("{cause:?}"),
        Err(KeyWriteFailure::Http(e)) => panic!("{e}"),
    }
}

/// `SYNC-389`: a wrong passphrase leaves no document of a settled plan.
#[tokio::test]
async fn a_wrong_passphrase_leaves_nothing() {
    let plan = plan(vec![holding(Id::mint(), DeletionStanding::Leave)]);
    let relay = Scripted::new([])
        .then_bytes(plan)
        .then([Ok((200, stored()))]);
    let (ended, told) = run(&relay, &author(), "another-passphrase").await;
    assert!(matches!(
        ended,
        Err(KeyWriteFailure::Auth(AuthFailure::BadPassphrase))
    ));
    assert!(told.is_empty());
    assert_eq!(relay.calls().len(), 2, "the plan, then the sealed seed");
}

/// `SYNC-389`: with one document left to settle, the run leaves none of the
/// others and hands the plan back.
#[tokio::test]
async fn a_deletion_leaves_nothing_before_everything_is_settled() {
    let plan = plan(vec![
        holding(Id::mint(), DeletionStanding::Leave),
        holding(Id::mint(), DeletionStanding::Settle),
    ]);
    let relay = Scripted::new([]).then_bytes(plan);
    let (ended, told) = run(&relay, &author(), PASSPHRASE).await;
    assert!(ended_well(ended).is_some_and(|plan| !plan.is_settled()));
    assert!(told.is_empty());
    assert_eq!(relay.calls().len(), 1, "the plan alone");
}

/// `SYNC-389`, `SYNC-390`: the run leaves each shared document, declines the
/// direct message nobody answered, then deletes the account under the key of
/// the seed. A departure caps nothing, so what the user wrote still counts.
#[tokio::test]
async fn a_deletion_leaves_each_document_then_deletes_the_account() {
    let author = author();
    let (shared, asked, channel) = (Id::mint(), Id::mint(), Id::<Channel>::mint());
    let plan = plan(vec![
        holding(shared, DeletionStanding::Leave),
        Holding {
            channel: Some(channel),
            ..holding(asked, DeletionStanding::Decline)
        },
        holding(Id::mint(), DeletionStanding::Goes),
    ]);
    let done = || Ok((200, json!({"status": "ok"})));
    let relay = Scripted::new([]).then_bytes(plan).then([
        Ok((200, stored())),
        Ok((200, members(shared))),
        // Another entry took the place: the log is read again.
        Ok((409, json!({"error": "LOG_MOVED"}))),
        Ok((200, members(shared))),
        done(),
        Ok((200, head(asked))),
        done(),
        done(),
    ]);
    let (ended, told) = run(&relay, &author, PASSPHRASE).await;
    assert!(ended_well(ended).is_none());
    let at = |left| DeletionStep::Leaving {
        left: Count::new(left),
        total: Count::new(2),
    };
    assert_eq!(told, [at(0), at(1), at(2)]);

    let api = "https://relay.test/api";
    let read = (
        Method::Get,
        format!(
            "{api}/documents/{shared}/members?standing={}",
            author.user_id
        ),
    );
    let leave = (
        Method::Delete,
        format!("{api}/documents/{shared}/share/{}", author.user_id),
    );
    let decline = format!("{api}/channels/{channel}/decline");
    assert_eq!(
        relay.calls(),
        [
            (Method::Get, format!("{api}/account/deletion")),
            (Method::Get, format!("{api}/keys/master")),
            read.clone(),
            leave.clone(),
            read,
            leave,
            (Method::Get, decline.clone()),
            (Method::Post, decline),
            (Method::Post, format!("{api}/account/deletion")),
        ]
    );

    let entry = |place| {
        let text = body(&relay, place)["entry"].clone();
        let text: Encoded<EncodedLogEntry> = serde_json::from_value(text).unwrap();
        crate::membership_log::decode(&[text]).remove(0)
    };
    let departure = entry(5);
    assert_eq!(departure.member, author.user_id);
    assert_eq!(departure.act, ambre_protocol::MembershipAct::Revoke);
    assert_eq!(
        (departure.cap, departure.elsewhere),
        (None, Elsewhere::Uncapped)
    );
    assert!(departure.document_caps.is_empty());
    assert_eq!(entry(7).elsewhere, Elsewhere::Zero);

    let proof: AccountDeletion = serde_json::from_value(body(&relay, 8)).unwrap();
    let signed = deletion_transcript(&author.user_id, &proof.sealed_under);
    author
        .signing_key
        .verifying_key()
        .verify_strict(
            signed.as_bytes(),
            &ed25519_dalek::Signature::from_bytes(proof.signature.as_array()),
        )
        .expect("the key of the seed signs the account and the salt of its seal");
}

/// `SYNC-390`: the trash refuses the member list, so the departure of a
/// document there signs at the end the relay names, with no snapshot named.
#[tokio::test]
async fn a_deletion_leaves_a_document_in_the_trash() {
    let author = author();
    let trashed = Id::mint();
    let done = || Ok((200, json!({"status": "ok"})));
    let relay = Scripted::new([])
        .then_bytes(plan(vec![holding(trashed, DeletionStanding::Leave)]))
        .then([
            Ok((200, stored())),
            Ok((423, json!({"error": "IN_TRASH"}))),
            Ok((200, head(trashed))),
            done(),
            done(),
        ]);
    let (ended, _) = run(&relay, &author, PASSPHRASE).await;
    assert!(ended_well(ended).is_none());
    let calls = relay.calls();
    let api = "https://relay.test/api/documents";
    let end = (Method::Get, format!("{api}/{trashed}/departure"));
    assert_eq!(calls[3], end);
    let me = author.user_id;
    assert_eq!(
        calls[4],
        (Method::Delete, format!("{api}/{trashed}/share/{me}"))
    );
}

/// `SYNC-388`: a renewal refused because the account is deleted leaves no key
/// in the worker, and tells the page once.
#[tokio::test]
async fn a_deleted_account_leaves_no_key_and_tells_the_page() {
    let (tx, renewed) = ambre_bus::conduit::unbounded();
    let mut auth = session("a", "r");
    auth.renewed = Some(tx);
    let relay = Scripted::new([Ok((401, json!({"error": "ACCOUNT_DELETED"})))]);
    let stale = ambre_core::Credential::new("a".to_owned());
    auth.renew_via(&relay, &stale).await.unwrap_err();
    let event = renewed.try_iter().next().expect("the worker hears it");
    assert!(matches!(event, SyncEvent::AccountDeleted));

    let (sink, rx) = crate::sink::LogicSink::channel();
    let mut state = SyncState::new(sink, Url::<http::RelayHost>::new(String::new()));
    state.master_seed = Some(seed());
    tokio::task::LocalSet::new()
        .run_until(async {
            state.handle_sync_event(event);
            assert!(state.master_seed.is_none());
            tokio::task::yield_now().await;
        })
        .await;
    let told: Vec<LogicEvent> = rx.try_iter().collect();
    let deleted = |event: &LogicEvent| {
        matches!(
            event,
            LogicEvent::Rest {
                id: None,
                evt: RestEvent::AccountDeleted
            }
        )
    };
    assert_eq!(
        told.iter().filter(|event| deleted(event)).count(),
        1,
        "{told:?}"
    );
}

/// `SYNC-390`: a refusal other than the trash ends the run at once. The
/// document it could not leave is left for the next run, and the account
/// stays.
#[tokio::test]
async fn a_deletion_stops_at_a_document_it_cannot_read() {
    let held = Id::mint();
    let relay = Scripted::new([])
        .then_bytes(plan(vec![holding(held, DeletionStanding::Leave)]))
        .then([
            Ok((200, stored())),
            Ok((403, json!({"error": "FORBIDDEN"}))),
            Ok((200, head(held))),
        ]);
    let (ended, _) = run(&relay, &author(), PASSPHRASE).await;
    let Err(KeyWriteFailure::Http(refused)) = ended else {
        panic!("the run went on");
    };
    assert!(refused.is(ambre_core::RefusalCode::Forbidden));
    assert_eq!(relay.calls().len(), 3, "no departure and no deletion");
}

/// What the worker told the page of its request, in order.
fn told_page(rx: &ambre_bus::conduit::Receiver<LogicEvent>, asked: Seq<Request>) -> Vec<RestEvent> {
    rx.try_iter()
        .filter_map(|event| match event {
            LogicEvent::Rest { id: Some(id), evt } if id == asked => Some(evt),
            _ => None,
        })
        .collect()
}

/// The page always reads an answer to what it asked. With no
/// session the deletion stops and says why, and each step of a run arrives
/// under the request that started it.
#[test]
fn the_page_reads_an_answer_to_each_deletion_it_asks() {
    let (sink, rx) = crate::sink::LogicSink::channel();
    let state = SyncState::new(sink.clone(), Url::<http::RelayHost>::new(String::new()));
    let asked = Seq::<Request>::new(7);
    state.handle_deletion(asked, DeletionAsk::Plan);
    assert!(matches!(
        told_page(&rx, asked)[..],
        [RestEvent::Deletion(DeletionStep::Stopped(
            AuthFailure::SessionEnded
        ))]
    ));

    let document_id = Id::<Document>::mint();
    let channel_id = Id::<Channel>::mint();
    state.handle_deletion(
        asked,
        DeletionAsk::Channel {
            channel_id,
            document_id,
        },
    );
    assert!(matches!(
        told_page(&rx, asked)[..],
        [RestEvent::DocumentDeleted { document_id: gone }] if gone == document_id
    ));

    let left = Count::new(1);
    let total = Count::new(2);
    tell(&sink, asked, DeletionStep::Leaving { left, total });
    assert!(matches!(
        told_page(&rx, asked)[..],
        [RestEvent::Deletion(DeletionStep::Leaving { .. })]
    ));
}

/// Each verb of the transport of a departure hands on the refusal of the
/// relay, the one no departure sends today included.
#[tokio::test]
async fn a_patch_of_a_departure_reaches_the_relay_and_keeps_its_refusal() {
    let auth = session("a", "r");
    let relay = Scripted::new([Ok((409, json!({"error": "LOG_MOVED"})))]);
    let url = root().route("/documents".to_owned());
    let refused = Via(&relay, &auth).patch(&url, &json!({})).await;
    assert!(refused.is_err_and(|e| e.is(ambre_core::RefusalCode::LogMoved)));
    let sent = (Method::Patch, "https://relay.test/api/documents".to_owned());
    assert_eq!(relay.calls(), [sent]);
}
