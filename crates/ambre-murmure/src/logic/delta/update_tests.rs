use super::super::authorship::author_in;
use super::super::thread_field::ThreadField;
use super::super::thread_field::thread_in;
use super::*;
use crate::logic::document::schema::{Fields, MessageKey, Root};
use ambre_core::id::{Document, Message};
use loro::LoroDoc;

/// An absent thread field takes any thread, a set one the same again,
/// and one no reader takes for a document takes none.
#[test]
fn a_thread_field_takes_a_thread_only_when_absent_or_the_same() {
    let (thread, other) = (Id::<Document>::mint(), Id::<Document>::mint());
    assert!(ThreadField::read(None).takes(thread));
    let set = ThreadField::read(Some(thread.to_string()));
    assert_eq!(set, ThreadField::Names(thread));
    assert!(set.takes(thread));
    assert!(!set.takes(other));
    let unreadable = ThreadField::read(Some("not a document".to_owned()));
    assert_eq!(unreadable, ThreadField::Unreadable);
    assert!(!unreadable.takes(thread));
}

/// A segment that holds one message under an identifier names its
/// author. A segment that holds the identifier twice names none, so an
/// amendment of it is refused rather than bound to the wrong message
/// (`MURMURE-678`).
#[test]
fn an_identifier_held_twice_names_no_author() {
    let (message, alice, mallory) = (
        Id::<Message>::mint(),
        Id::<User>::mint(),
        Id::<User>::mint(),
    );
    let segment = LoroDoc::new();
    let push = |author: Id<User>| {
        let map = Fields::<MessageKey>::new(
            crate::logic::document::schema::root_list(&segment, Root::Messages)
                .push_container(loro::LoroMap::new())
                .expect("push"),
        );
        map.insert(MessageKey::Id, message.to_string()).expect("id");
        map.insert(MessageKey::Author, author.to_string())
            .expect("author");
        map.insert(MessageKey::Thread, Id::<Document>::mint().to_string())
            .expect("thread");
    };
    push(alice);
    assert_eq!(author_in(&segment, message), Some(alice));
    assert!(matches!(
        thread_in(&segment, message),
        ThreadField::Names(_)
    ));
    push(mallory);
    assert_eq!(author_in(&segment, message), None);
    assert_eq!(thread_in(&segment, message), ThreadField::Unset);
}

/// A registry entry travels as a list of bytes, whatever form Loro gives
/// bytes in JSON, and reads back as the bytes the registry holds. A client on
/// a Loro older than 1.19 refuses any other form (`MURMURE-227`).
#[test]
fn a_registry_entry_travels_as_a_list_of_bytes() {
    let doc = LoroDoc::new();
    doc.get_map(ambre_core::crdt::CrdtName::as_str(FoundationRoot::Peers))
        .insert("0000000000000007", vec![0_u8, 127, 255])
        .expect("a write");
    doc.commit();
    let update = doc
        .export_json_updates_without_peer_compression(
            &loro::VersionVector::default(),
            &doc.oplog_vv(),
        )
        .expect("export");
    let sent = encode(&update).expect("encode");
    let json: serde_json::Value = serde_json::from_slice(sent.as_bytes()).expect("JSON");
    assert_eq!(
        json["changes"][0]["ops"][0]["content"]["value"],
        serde_json::json!([0, 127, 255])
    );
    let mut read = read(&sent).expect("read");
    assert_eq!(
        registry_values(&mut read).next(),
        Some(&mut LoroValue::Binary(vec![0_u8, 127, 255].into()))
    );
}
