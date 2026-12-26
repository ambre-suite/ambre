//! The pins of a channel against their contract rows
//! (`features/ambre-spec-murmure-pins.md`).

use crate::logic::channel::{PIN_CAP, push_segment_entry};
use crate::logic::document::schema::{
    Root, SegmentKey, SegmentState, fields_of, root_list, root_map,
};
use crate::message::{MessageDraft, Pin};
use crate::{ChannelState, ChannelType, MurmureError, Signer};
use ambre_bus::{Authored, Instant};
use ambre_core::id::{Channel, Id, Message, Segment, User};
use ambre_core::{DeltaBytes, Payload, Relay, Seq};
use std::collections::HashMap;

fn at(ms: u64) -> Instant<Authored> {
    Instant::<Authored>::new(1_700_000_000_000 + ms)
}

/// One member of the channel: its state, and the user it writes for.
struct Member {
    state: ChannelState,
    user: Id<User>,
}

impl Member {
    /// Append a message, and answer its identifier.
    fn say(&mut self, text: &str) -> Id<Message> {
        let draft = MessageDraft {
            text: text.to_owned(),
            mentions: Vec::new(),
            styles: Vec::new(),
        };
        self.state.send(&draft, self.user, at(0)).expect("send");
        let segment = self.state.active_id();
        let messages = self.state.messages(segment).expect("held");
        messages.last().expect("the message sent").id
    }

    fn pin(&mut self, message: Id<Message>, ms: u64) -> Payload<DeltaBytes> {
        self.state
            .pin(self.state.active_id(), message, at(ms))
            .expect("a pin")
            .expect("a new pin writes")
    }

    fn pinned(&mut self) -> Vec<Id<Message>> {
        self.state.pins().iter().map(|pin| pin.message).collect()
    }

    /// Take a delta `from` wrote on `meta`, through the check every client
    /// runs on it.
    fn receive(&mut self, from: &Member, delta: &Payload<DeltaBytes>, seq: u64) {
        let meta = self.state.meta_id().document_id();
        let signer = Signer {
            nonce: crate::logic::delta::TEST_NONCE,
            peer: from.state.peer(meta).expect("a session"),
            user: Some(from.user),
        };
        self.state
            .apply_signed(meta, Seq::<Relay>::new(seq), delta, signer)
            .expect("a delta the check passes");
    }
}

/// Alice's channel.
fn alice() -> Member {
    Member {
        state: ChannelState::create(Id::<Channel>::mint(), ChannelType::Public, None, at(0))
            .expect("create")
            .identify(),
        user: Id::<User>::mint(),
    }
}

/// Another member, who opens the channel of `from` from its snapshots.
fn joined(from: &Member) -> Member {
    let state = &from.state;
    let (meta, active) = (state.meta_id(), state.active_id());
    let segments: HashMap<_, _> = [(
        active,
        state.snapshot(active.document_id()).expect("a segment"),
    )]
    .into();
    let bytes = state.snapshot(meta.document_id()).expect("a meta");
    Member {
        state: ChannelState::open(state.channel_id(), meta, &bytes, &segments)
            .expect("open")
            .identify(),
        user: Id::<User>::mint(),
    }
}

/// A pin names its message, its segment and its instant, for
/// the member who pins and for one who receives it.
#[test]
fn a_pin_names_its_message_and_segment_for_every_member() {
    let mut alice = alice();
    let message = alice.say("the decision");
    let mut bob = joined(&alice);
    let delta = alice.pin(message, 5);
    bob.receive(&alice, &delta, 1);
    let pin = Pin {
        segment: alice.state.active_id(),
        message,
        pinned_at: at(5),
    };
    assert_eq!(alice.state.pins(), [pin]);
    assert_eq!(bob.state.pins(), [pin]);
}

/// `MURMURE-338`: two members pin one message at once, and the channel holds
/// one pin, the same on both sides. A pin again writes nothing.
#[test]
fn two_members_pinning_one_message_hold_one_pin() {
    let mut alice = alice();
    let message = alice.say("the decision");
    let mut bob = joined(&alice);
    let (hers, his) = (alice.pin(message, 5), bob.pin(message, 9));
    alice.receive(&bob, &his, 1);
    bob.receive(&alice, &hers, 1);
    assert_eq!(alice.pinned(), [message]);
    assert_eq!(alice.state.pins(), bob.state.pins());
    let segment = alice.state.active_id();
    assert_eq!(alice.state.pin(segment, message, at(12)), Ok(None));
}

/// A pin may land before the message it names, since the relay orders one
/// document alone. It shows once the message is there.
#[test]
fn a_pin_shows_once_its_message_arrives() {
    let mut alice = alice();
    let mut bob = joined(&alice);
    let draft = MessageDraft {
        text: "the decision".to_owned(),
        mentions: Vec::new(),
        styles: Vec::new(),
    };
    let sent = alice.state.send(&draft, alice.user, at(0)).expect("send");
    let segment = alice.state.active_id();
    let message = alice.state.messages(segment).expect("held")[0].id;
    let pinned = alice.pin(message, 5);
    bob.receive(&alice, &pinned, 1);
    assert_eq!(bob.pinned(), []);
    let signer = Signer {
        nonce: crate::logic::delta::TEST_NONCE,
        peer: alice.state.peer(sent.document).expect("a session"),
        user: Some(alice.user),
    };
    bob.state
        .apply_signed(sent.document, Seq::<Relay>::new(1), &sent.delta, signer)
        .expect("a message");
    assert_eq!(bob.pinned(), [message]);
}

/// A pin leaves every segment as it was, and moves the `meta`
/// alone.
#[test]
fn a_pin_leaves_the_message_as_it_was() {
    let mut alice = alice();
    let message = alice.say("the decision");
    let segment = alice.state.active_id();
    let version = |state: &ChannelState| {
        let doc = state.doc(segment.document_id()).expect("held");
        doc.oplog_vv()
    };
    let (messages, before) = (alice.state.messages(segment), version(&alice.state));
    let _ = alice.pin(message, 5);
    assert_eq!(alice.state.messages(segment), messages);
    assert_eq!(version(&alice.state), before);
}

/// An unpin removes its own entry, on both
/// sides, and leaves the other pins. A second one writes nothing.
#[test]
fn an_unpin_removes_its_own_pin_alone() {
    let mut alice = alice();
    let (first, second) = (alice.say("one"), alice.say("two"));
    let _ = (alice.pin(first, 1), alice.pin(second, 2));
    let mut bob = joined(&alice);
    let delta = bob.state.unpin(first).expect("an unpin").expect("a write");
    alice.receive(&bob, &delta, 1);
    assert_eq!(alice.pinned(), [second]);
    assert_eq!(bob.pinned(), [second]);
    assert_eq!(bob.state.unpin(first), Ok(None));
}

/// The newest pin reads first. A channel at the cap refuses one more and
/// writes nothing. An unpin gives the room back.
#[test]
fn a_channel_at_its_cap_refuses_a_pin() {
    let mut alice = alice();
    let messages: Vec<_> = (0..=PIN_CAP.get())
        .map(|i| alice.say(&format!("message {i}")))
        .collect();
    let (last, pinned) = messages.split_last().expect("one past the cap");
    for (ms, message) in (1_u64..).zip(pinned) {
        let _ = alice.pin(*message, ms);
    }
    let newest_first: Vec<_> = pinned.iter().rev().copied().collect();
    assert_eq!(alice.pinned(), newest_first);
    let segment = alice.state.active_id();
    assert_eq!(
        alice.state.pin(segment, *last, at(99)),
        Err(MurmureError::PinsFull(alice.state.channel_id()))
    );
    assert_eq!(alice.pinned(), newest_first);
    alice.state.unpin(pinned[0]).expect("an unpin");
    let _ = alice.pin(*last, 99);
    assert_eq!(alice.pinned()[0], *last);
}

/// Two members each pin a last message at the cap, at once. The channel holds
/// one entry too many, and both read the same newest pins.
#[test]
fn pins_past_the_cap_leave_the_newest() {
    let mut alice = alice();
    let messages: Vec<_> = (0..=PIN_CAP.get())
        .map(|i| alice.say(&format!("message {i}")))
        .collect();
    let held = messages.len() - 2;
    for (ms, message) in (1_u64..).zip(&messages[..held]) {
        let _ = alice.pin(*message, ms);
    }
    let mut bob = joined(&alice);
    let hers = alice.pin(messages[held], 90);
    let his = bob.pin(messages[held + 1], 91);
    alice.receive(&bob, &his, 1);
    bob.receive(&alice, &hers, 1);
    let newest: Vec<_> = messages[1..].iter().rev().copied().collect();
    assert_eq!(alice.pinned(), newest);
    assert_eq!(bob.pinned(), newest);
}

/// A pin of a deleted message leaves the list, and gives its room back. So
/// does a pin whose segment the channel lists no more, and one that names a
/// message its segment does not hold.
#[test]
fn a_pin_with_no_message_left_is_not_listed() {
    let mut alice = alice();
    let (kept, gone) = (alice.say("kept"), alice.say("gone"));
    let _ = (alice.pin(kept, 1), alice.pin(gone, 2));
    let segment = alice.state.active_id();
    alice
        .state
        .delete(segment, gone, alice.user)
        .expect("delete");
    assert_eq!(alice.pinned(), [kept]);
    let meta = alice
        .state
        .doc(alice.state.meta_id().document_id())
        .expect("held");
    let foreign = |segment: Id<Segment>| {
        let value: HashMap<String, loro::LoroValue> = [
            ("segment".to_owned(), segment.to_string().into()),
            ("pinned_at".to_owned(), 1_700_000_000_009_i64.into()),
        ]
        .into();
        root_map(meta, Root::Pinned)
            .insert(&Id::<Message>::mint().to_string(), value)
            .expect("a write");
    };
    foreign(segment);
    foreign(Id::<Segment>::mint());
    meta.commit();
    assert_eq!(alice.pinned(), [kept]);
}

/// A pin of a segment that is not loaded stays listed: its message is not
/// known gone.
#[test]
fn a_pin_of_a_segment_not_loaded_stays_listed() {
    let mut alice = alice();
    let message = alice.say("old");
    let _ = alice.pin(message, 1);
    let (older, newer) = (alice.state.active_id(), Id::<Segment>::mint());
    let meta = alice.state.meta_id();
    let doc = alice.state.doc(meta.document_id()).expect("held");
    root_list(doc, Root::Segments)
        .get(0)
        .and_then(fields_of)
        .expect("an entry")
        .insert(SegmentKey::State, SegmentState::Final.as_str())
        .expect("a write");
    push_segment_entry(doc, newer, at(9), SegmentState::Active).expect("an entry");
    doc.commit();
    // The bytes of the newer segment: those of an empty one.
    let empty = ChannelState::create(alice.state.channel_id(), ChannelType::Public, None, at(9))
        .expect("create");
    let bytes = empty.snapshot(empty.active_id().document_id());
    let segments: HashMap<_, _> = [(newer, bytes.expect("a segment"))].into();
    let snapshot = alice.state.snapshot(meta.document_id()).expect("a meta");
    let mut opened = ChannelState::open(alice.state.channel_id(), meta, &snapshot, &segments)
        .expect("the channel opens on its live segment alone");
    let pin = Pin {
        segment: older,
        message,
        pinned_at: at(1),
    };
    assert_eq!(opened.pins(), [pin]);
}

/// A pin of a message the segment does not hold, or of a deleted one, is
/// refused, and writes nothing.
#[test]
fn a_pin_of_no_live_message_is_refused() {
    let mut alice = alice();
    let gone = alice.say("gone");
    let segment = alice.state.active_id();
    alice
        .state
        .delete(segment, gone, alice.user)
        .expect("delete");
    assert_eq!(
        alice.state.pin(segment, gone, at(1)),
        Err(MurmureError::Deleted(gone))
    );
    let unknown = Id::<Message>::mint();
    assert_eq!(
        alice.state.pin(segment, unknown, at(1)),
        Err(MurmureError::NoMessage(unknown))
    );
    assert_eq!(alice.pinned(), []);
}
