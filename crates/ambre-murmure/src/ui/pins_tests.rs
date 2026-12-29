//! The pins the page knows, and who pins.

use super::*;
use crate::message::Pin;
use crate::ui::commands::Writer;
use ambre_core::id::{Message, Segment, Space, User};
use ambre_core::{Authored, Instant};

fn target(channel: Id<Channel>, message: Id<Message>) -> MessageTarget {
    MessageTarget {
        channel,
        at: MessageAt::Segment(Id::<Segment>::mint()),
        message,
        author: Id::<User>::mint(),
        text: "the decision".to_owned(),
        mentions: Vec::new(),
        styles: Vec::new(),
        writer: Writer::Member,
        deleted: crate::message::Deletion::Live,
        pressed: None,
        canvas: crate::ui::view::CHANNEL_CANVAS,
        from_thread: None,
        call: None,
    }
}

/// Owners and editors pin. A viewer does not, nor a user whose role is not
/// known. The owner of a space says nothing in a private channel.
#[test]
fn an_owner_or_an_editor_pins_and_a_viewer_does_not() {
    let space = Id::<Space>::mint();
    let (public, private) = (ChannelPlace::Public(space), ChannelPlace::Private(space));
    for (role, right) in [
        (Role::Owner, PinRight::Granted),
        (Role::Editor, PinRight::Granted),
        (Role::Viewer, PinRight::Denied),
    ] {
        assert_eq!(PinRight::at(public, Some(role), None), right, "{role:?}");
        assert_eq!(PinRight::at(private, None, Some(role)), right, "{role:?}");
    }
    assert_eq!(PinRight::at(public, None, None), PinRight::Denied);
    let owner_outside = PinRight::at(private, Some(Role::Owner), None);
    assert_eq!(owner_outside, PinRight::Denied);
    assert_eq!(
        PinRight::at(ChannelPlace::Direct, None, None),
        PinRight::Granted
    );
}

/// A message offers its pin, and its unpin once pinned. A reply, a notice and
/// a deleted message offer neither.
#[test]
fn the_menu_offers_the_pin_or_the_unpin_of_a_live_message() {
    let (channel, message) = (Id::<Channel>::mint(), Id::<Message>::mint());
    let mut board = PinBoard::default();
    let target = target(channel, message);
    assert_eq!(board.offered(&target, PinRight::Granted), Pinning::Pin);
    assert_eq!(board.offered(&target, PinRight::Denied), Pinning::Closed);
    for other in [
        MessageTarget {
            at: MessageAt::Thread(Id::<Message>::mint()),
            ..target.clone()
        },
        MessageTarget {
            writer: Writer::Channel,
            ..target.clone()
        },
        MessageTarget {
            deleted: crate::message::Deletion::Deleted,
            ..target.clone()
        },
    ] {
        assert_eq!(board.offered(&other, PinRight::Granted), Pinning::Closed);
    }
    let pin = Pin {
        segment: Id::<Segment>::mint(),
        message,
        pinned_at: Instant::<Authored>::new(1),
    };
    let shown = PinShown::Loading;
    board.set(channel, vec![PinView { pin, shown }]);
    assert_eq!(board.offered(&target, PinRight::Granted), Pinning::Unpin);
    board.forget(&[channel]);
    assert!(board.count(channel).is_zero());
}
