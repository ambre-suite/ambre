//! The address of a message: what it carries, and what it refuses to read.

use super::MessageLink;
use crate::MessageRef;
use ambre_core::id::{Channel, Id, Message, Segment};

fn link() -> MessageLink {
    MessageLink {
        channel: Id::<Channel>::from_bytes([1; 16]),
        at: MessageRef {
            segment: Id::<Segment>::from_bytes([2; 16]),
            message: Id::<Message>::from_bytes([3; 16]),
        },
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
