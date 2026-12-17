use super::*;

const START: Instant<Authored> = Instant::new(1_000_000);

fn at(ms: u64) -> Instant<Authored> {
    START.plus(TimeSpan::new(ms))
}

fn cue(call: Id<Call>, kind: CueKind) -> CallCue {
    CallCue {
        call,
        kind,
        at: START,
    }
}

fn incoming(call: Id<Call>, channel: Id<Channel>) -> Ring {
    Ring::Quiet
        .heard(
            channel,
            cue(call, CueKind::Ring),
            Conversation::Direct,
            Line::Free,
            None,
            at(10),
        )
        .0
}

/// `MURMURE-641`: a ring cue of a direct message rings a free page until its timeout. A
/// cue of a channel, a page on the line and a cue older than the timeout ring nothing.
#[test]
fn a_ring_cue_of_a_direct_message_rings_a_free_page_until_its_timeout() {
    let (call, channel) = (Id::<Call>::mint(), Id::<Channel>::mint());
    let ring = incoming(call, channel);
    assert_eq!(
        ring,
        Ring::Incoming(Incoming {
            call,
            channel,
            caller: None,
            until: START.plus(RING_TIMEOUT),
        })
    );
    assert!(ring.rings_here());
    let quiet = |conversation, line, now| {
        Ring::Quiet
            .heard(
                channel,
                cue(call, CueKind::Ring),
                conversation,
                line,
                None,
                now,
            )
            .0
    };
    assert_eq!(
        quiet(Conversation::Channel, Line::Free, at(10)),
        Ring::Quiet
    );
    assert_eq!(quiet(Conversation::Direct, Line::Busy, at(10)), Ring::Quiet);
    assert_eq!(
        quiet(Conversation::Direct, Line::Free, at(RING_TIMEOUT.get())),
        Ring::Quiet,
        "a replayed cue rings nothing"
    );
    assert_eq!(ring.tick(at(RING_TIMEOUT.get() - 1)), (ring.clone(), None));
    assert_eq!(ring.tick(at(RING_TIMEOUT.get())), (Ring::Quiet, None));
}

/// `MURMURE-912`: the author dates a ring cue, so the clock of the reader bounds it (audit
/// `W733`). A cue a little ahead rings for one timeout from now, no longer. A cue dated past one
/// timeout ahead rings nothing, so a replay of it rings nothing either.
#[test]
fn a_ring_cue_dated_ahead_rings_one_timeout_at_most() {
    let (call, channel) = (Id::<Call>::mint(), Id::<Channel>::mint());
    let ahead = |by: u64, now| {
        Ring::Quiet
            .heard(
                channel,
                CallCue {
                    call,
                    kind: CueKind::Ring,
                    at: now_plus(now, by),
                },
                Conversation::Direct,
                Line::Free,
                None,
                now,
            )
            .0
    };
    let now = at(10);
    let ring = ahead(1_000, now);
    assert_eq!(
        ring,
        Ring::Incoming(Incoming {
            call,
            channel,
            caller: None,
            until: now.plus(RING_TIMEOUT),
        }),
        "a cue a little ahead rings one timeout from now"
    );
    assert_eq!(ring.tick(now.plus(RING_TIMEOUT)), (Ring::Quiet, None));
    assert_eq!(
        ahead(RING_TIMEOUT.get() + 1, now),
        Ring::Quiet,
        "a cue dated past one timeout ahead rings nothing"
    );
}

fn now_plus(now: Instant<Authored>, ms: u64) -> Instant<Authored> {
    now.plus(TimeSpan::new(ms))
}

/// `MURMURE-642`: accept joins the call, and decline writes the decline. Each ends the
/// ring.
#[test]
fn accept_joins_the_call_and_decline_writes_the_decline() {
    let (call, channel) = (Id::<Call>::mint(), Id::<Channel>::mint());
    let ring = incoming(call, channel);
    assert_eq!(
        ring.accept(),
        (Ring::Quiet, Some(RingAct::Join { call, channel }))
    );
    assert_eq!(
        ring.decline(),
        (Ring::Quiet, Some(RingAct::Decline { call, channel }))
    );
    assert_eq!(Ring::Quiet.accept(), (Ring::Quiet, None));
}

/// A decline or an end of the call that rings stops the ring, and a cue of another call
/// leaves it.
#[test]
fn a_decline_or_an_end_of_the_call_stops_its_ring() {
    let (call, channel) = (Id::<Call>::mint(), Id::<Channel>::mint());
    let ring = incoming(call, channel);
    for kind in [CueKind::Decline, CueKind::End] {
        let step = ring.heard(
            channel,
            cue(call, kind),
            Conversation::Direct,
            Line::Free,
            None,
            at(20),
        );
        assert_eq!(step, (Ring::Quiet, None));
    }
    let other = ring.heard(
        channel,
        cue(Id::<Call>::mint(), CueKind::End),
        Conversation::Direct,
        Line::Free,
        None,
        at(20),
    );
    assert_eq!(other, (ring.clone(), None));
}

/// `MURMURE-644`: the call this page started in a direct message waits. A decline hangs it
/// up as declined, and the timeout as unanswered. The other member admitted ends the wait.
#[test]
fn a_decline_or_the_timeout_ends_the_ring_of_the_caller() {
    let (call, channel) = (Id::<Call>::mint(), Id::<Channel>::mint());
    let (me, other) = (Id::<User>::mint(), Id::<User>::mint());
    let waiting = Ring::Quiet.started(call, channel, Conversation::Direct, START);
    assert!(!waiting.rings_here());
    assert_eq!(waiting.deadline(), Some(START.plus(RING_TIMEOUT)));
    let declined = waiting.heard(
        channel,
        cue(call, CueKind::Decline),
        Conversation::Direct,
        Line::Busy,
        None,
        at(50),
    );
    assert_eq!(
        declined,
        (Ring::Quiet, Some(RingAct::HangUp(Unanswered::Declined)))
    );
    assert_eq!(
        waiting.tick(at(RING_TIMEOUT.get())),
        (Ring::Quiet, Some(RingAct::HangUp(Unanswered::NoAnswer)))
    );
    assert_eq!(
        waiting.admitted(me, Some(me)),
        waiting,
        "the page is no answer"
    );
    assert_eq!(waiting.admitted(other, Some(me)), Ring::Quiet);
    assert_eq!(waiting.hung_up(), Ring::Quiet);
    assert_eq!(
        Ring::Quiet.started(call, channel, Conversation::Channel, START),
        Ring::Quiet,
        "a call of a channel waits for nobody"
    );
}

/// `MURMURE-645`: the header tells a decline from no answer.
#[test]
fn the_header_says_why_a_ring_ended_with_no_answer() {
    assert_eq!(Unanswered::Declined.notice(), "Call declined");
    assert_eq!(Unanswered::NoAnswer.notice(), "No answer: the call ended");
}

/// The alert names the caller when the sidebar knows the name.
#[test]
fn the_alert_names_the_caller() {
    let name = Validated::<Name>::parse("Ada").expect("a name");
    assert_eq!(ring_title(Some(&name)), "Ada is calling");
    assert_eq!(ring_title(None), "Incoming call");
}
