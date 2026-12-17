use super::*;

/// `MURMURE-002`: one map of one document derives one identifier. Another
/// counter, another PeerID or another document derives another, and a
/// container that is no map derives none.
#[test]
fn a_message_identifier_follows_its_map_and_its_document() {
    let document = Id::<Document>::mint();
    let map = |peer, counter| ContainerID::Normal {
        peer,
        counter,
        container_type: ContainerType::Map,
    };
    let one = message_id(document, &map(7, 3)).expect("a map");
    assert_eq!(message_id(document, &map(7, 3)), Some(one));
    assert_ne!(message_id(document, &map(7, 4)), Some(one));
    assert_ne!(message_id(document, &map(8, 3)), Some(one));
    assert_ne!(message_id(Id::<Document>::mint(), &map(7, 3)), Some(one));
    let list = ContainerID::Normal {
        peer: 7,
        counter: 3,
        container_type: ContainerType::List,
    };
    assert_eq!(message_id(document, &list), None);
    assert_eq!(one.as_bytes()[6] >> 4, 8, "a version 8 UUID");
}
