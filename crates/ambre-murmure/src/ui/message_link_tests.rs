//! The address of a message: what it carries, and what it refuses to read.

use super::{LinkAnswer, Linked, LinkedRow, Marking, MessageLink};
use crate::{MessageRef, MurmurePane, Region, Sidebar};
use ambre_bus::{ChannelPlace, MemberChannel};
use ambre_core::id::{Channel, Id, Message, Segment};

fn link() -> MessageLink {
    MessageLink {
        channel: Id::<Channel>::from_bytes([1; 16]),
        at: MessageRef {
            segment: Id::<Segment>::from_bytes([2; 16]),
            message: Id::<Message>::from_bytes([3; 16]),
        },
        reply: None,
    }
}

/// `MURMURE-348`: an address spells the three identifiers and nothing else,
/// and reads back as the link that wrote it.
#[test]
fn an_address_carries_its_three_identifiers_and_nothing_else() {
    let link = link();
    let address = link.address();
    let (_, fragment) = address.split_once('#').expect("a fragment");
    assert_eq!(MessageLink::read(fragment), Some(link));
    assert_eq!(MessageLink::read(&format!("#{fragment}")), Some(link));
    let mut left = fragment.to_owned();
    for part in [
        format!("channel={}", link.channel),
        format!("segment={}", link.at.segment),
        format!("message={}", link.at.message),
    ] {
        assert!(left.contains(&part), "{part} in {left}");
        left = left.replacen(&part, "", 1);
    }
    assert_eq!(left, "&&", "nothing beside the three fields");
}

/// `ZK-074`: every identifier sits after the `#`, which no request carries.
/// What the browser asks the relay for is one page, the same for every link.
#[test]
fn the_page_of_a_link_names_no_identifier() {
    let mut other = link();
    other.channel = Id::<Channel>::from_bytes([9; 16]);
    for link in [link(), other] {
        let address = link.address();
        assert_eq!(address.split('#').next(), Some("/murmure"));
    }
}

/// `MURMURE-348`: a fragment that lacks a field, or cuts an identifier, names
/// no message. So does the fragment of an invitation.
#[test]
fn a_fragment_with_a_field_missing_or_cut_reads_as_no_link() {
    let address = link().address();
    let fragment = address.split('#').nth(1).expect("a fragment");
    assert_eq!(MessageLink::read(&fragment[..fragment.len() - 4]), None);
    for missing in ["channel=", "segment=", "message="] {
        let kept: Vec<&str> = fragment
            .split('&')
            .filter(|field| !field.starts_with(missing))
            .collect();
        assert_eq!(MessageLink::read(&kept.join("&")), None, "no {missing}");
    }
    assert_eq!(MessageLink::read(""), None);
    assert_eq!(MessageLink::read("#inviter=7a7a"), None);
}

/// `MURMURE-984`: the link of a reply names the root of its thread, and the
/// reply. A cut reply names no message.
#[test]
fn the_link_of_a_reply_names_its_root_and_itself() {
    let reply = Id::<Message>::from_bytes([4; 16]);
    let link = MessageLink {
        reply: Some(reply),
        ..link()
    };
    let address = link.address();
    let (_, fragment) = address.split_once('#').expect("a fragment");
    assert_eq!(MessageLink::read(fragment), Some(link));
    assert!(address.ends_with(&format!("&reply={reply}")), "{address}");
    assert_eq!(MessageLink::read(&fragment[..fragment.len() - 4]), None);
}

/// `MURMURE-351`: a link pasted in a message opens in the page when it lies on
/// the origin of the page. Any other address is no such link.
#[test]
fn a_whole_address_is_a_link_on_the_origin_of_the_page_alone() {
    let link = link();
    let address = format!("https://ambre.example{}", link.address());
    let read = |origin| MessageLink::read_address(&address, origin);
    assert_eq!(read("https://ambre.example"), Some(link));
    assert_eq!(read("https://other.example"), None);
    assert_eq!(read("https://ambre.ex"), None);
    let elsewhere = address.replace("/murmure#", "/prose#");
    assert_eq!(
        MessageLink::read_address(&elsewhere, "https://ambre.example"),
        None
    );
}

/// `MURMURE-352`: a channel the page cannot find is refused once every space
/// answered, and never before. A channel of the user opens. A public one they
/// have not joined is offered.
#[test]
fn a_link_is_refused_once_the_page_knows_every_channel() {
    let (mine, open, unknown) = (
        Id::<Channel>::mint(),
        Id::<Channel>::mint(),
        Id::<Channel>::mint(),
    );
    let (space, broken) = (
        Id::<ambre_core::id::Space>::mint(),
        Id::<ambre_core::id::Space>::mint(),
    );
    let mut sidebar = Sidebar::default();
    assert_eq!(sidebar.answer_link(unknown), LinkAnswer::Waiting);
    let member = MemberChannel {
        channel_id: mine,
        place: ChannelPlace::Private(space),
        members: None,
    };
    sidebar.set_member_channels(vec![member], &[space, broken]);
    assert_eq!(sidebar.answer_link(mine), LinkAnswer::Open);
    assert_eq!(sidebar.answer_link(unknown), LinkAnswer::Waiting);
    let name = ambre_core::Validated::<ambre_core::Name>::parse("hiring").ok();
    let entry = crate::message::CatalogueEntry {
        channel_id: open,
        name: name.clone().expect("a name"),
        category: None,
        topic: None,
        position: ambre_bus::Rank::new(0),
        deleted_at: None,
    };
    sidebar.set_catalogue(space, None, Vec::new(), vec![entry]);
    assert_eq!(sidebar.answer_link(open), LinkAnswer::Join { name });
    assert_eq!(
        sidebar.answer_link(unknown),
        LinkAnswer::Waiting,
        "one space has not answered"
    );
    sidebar.space_failed(broken);
    assert_eq!(sidebar.answer_link(unknown), LinkAnswer::Refused);
}

/// `MURMURE-984`: the channel rests on the root and the thread marks the
/// reply. Neither holds once the page shows another list.
#[test]
fn a_link_to_a_reply_marks_it_in_its_thread() {
    let reply = Id::<Message>::from_bytes([4; 16]);
    let link = MessageLink {
        reply: Some(reply),
        ..link()
    };
    let asked = ambre_bus::next_request();
    let linked = Linked {
        link,
        marking: Marking::Marked,
        asked,
    };
    let channel = MurmurePane::channel(link.channel);
    let thread = MurmurePane::Thread {
        channel: link.channel,
        root: link.at,
    };
    let root = LinkedRow {
        message: link.at.message,
        marking: Marking::Plain,
        asked,
    };
    assert_eq!(linked.row(Region::Channel, channel), Some(root));
    assert_eq!(linked.row(Region::Thread, channel), None);
    let marked = LinkedRow {
        message: reply,
        marking: Marking::Marked,
        asked,
    };
    assert_eq!(linked.row(Region::Thread, thread), Some(marked));
    let elsewhere = MurmurePane::channel(Id::<Channel>::mint());
    assert_eq!(linked.row(Region::Channel, elsewhere), None);
}
