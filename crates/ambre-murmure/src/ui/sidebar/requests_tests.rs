// ambre-murmure/src/ui/sidebar/requests_tests.rs
// The request rows of the sidebar, and the answers they send.

use super::*;
use ambre_core::id::User;

/// A display name.
fn name(text: &str) -> Validated<DisplayName> {
    Validated::<DisplayName>::parse(text).expect("a name")
}

/// A request from `from` for a fresh channel.
fn request(from: &str) -> DirectRequest {
    DirectRequest {
        channel_id: Id::<Channel>::mint(),
        from: Id::<User>::mint(),
        from_name: name(from),
        peers: Vec::new(),
    }
}

/// `MURMURE-900`: each listed request is a row, in the relay's order, that
/// names who asks and offers both answers.
#[test]
fn a_listed_request_is_a_row_that_names_who_asks() {
    let (alice, bob) = (request("Alice"), request("Bob"));
    let mut requests = DirectRequests::default();
    requests.listed(&[alice.clone(), bob.clone()]);
    let shown: Vec<_> = requests.rows().iter().map(|r| &r.request).collect();
    assert_eq!(shown, [&alice, &bob]);
    assert!(requests.rows().iter().all(|r| r.answering.is_none()));
    assert!(request_title(&alice.from_name).contains("Alice"));
}

/// `MURMURE-901`: an accept leaves once, and the row goes once the relay
/// took it. The channel comes through the share the relay sends.
#[test]
fn an_accept_leaves_once_and_its_row_goes() {
    let alice = request("Alice");
    let channel = alice.channel_id;
    let mut requests = DirectRequests::default();
    requests.listed(std::slice::from_ref(&alice));
    assert!(matches!(
        requests.answer(channel, DirectAnswer::Accept),
        Some(RestCommand::AnswerDirectRequest {
            channel_id,
            answer: DirectAnswer::Accept,
        }) if channel_id == channel
    ));
    assert!(requests.answer(channel, DirectAnswer::Decline).is_none());
    // A listing that overtook the answer sends no second one.
    requests.listed(std::slice::from_ref(&alice));
    assert!(requests.answer(channel, DirectAnswer::Accept).is_none());
    requests.answered(channel, AnswerOutcome::Done);
    assert!(requests.rows().is_empty());
}

/// `MURMURE-902`: a decline the relay took removes its row, and leaves the
/// others.
#[test]
fn a_decline_removes_its_row() {
    let (alice, bob) = (request("Alice"), request("Bob"));
    let mut requests = DirectRequests::default();
    requests.listed(&[alice.clone(), bob.clone()]);
    assert!(
        requests
            .answer(alice.channel_id, DirectAnswer::Decline)
            .is_some()
    );
    requests.answered(alice.channel_id, AnswerOutcome::Done);
    let shown: Vec<_> = requests.rows().iter().map(|r| &r.request).collect();
    assert_eq!(shown, [&bob]);
}

/// `MURMURE-903`: a request the relay no longer holds leaves the sidebar,
/// and one whose answer failed stays and may be answered again.
#[test]
fn a_request_gone_leaves_and_a_failed_answer_stays() {
    let (alice, bob) = (request("Alice"), request("Bob"));
    let mut requests = DirectRequests::default();
    requests.listed(&[alice.clone(), bob.clone()]);
    for channel in [alice.channel_id, bob.channel_id] {
        assert!(requests.answer(channel, DirectAnswer::Accept).is_some());
    }
    requests.answered(alice.channel_id, AnswerOutcome::Gone);
    requests.answered(bob.channel_id, AnswerOutcome::Failed);
    assert_eq!(
        requests.rows(),
        [RequestRow {
            request: bob.clone(),
            answering: None,
        }]
    );
    assert!(
        requests
            .answer(bob.channel_id, DirectAnswer::Accept)
            .is_some()
    );
    // An unknown channel sends nothing.
    assert!(
        requests
            .answer(Id::<Channel>::mint(), DirectAnswer::Accept)
            .is_none()
    );
}

/// `MURMURE-906`: a direct message names the members it waits for, and
/// nothing once every member answered.
#[test]
fn a_direct_message_names_whom_it_waits_for() {
    assert_eq!(awaiting_title(&[]), None);
    let shown = awaiting_title(&[name("Bob"), name("Carol")]).expect("a line");
    assert!(shown.contains("Bob, Carol"), "{shown}");
}
