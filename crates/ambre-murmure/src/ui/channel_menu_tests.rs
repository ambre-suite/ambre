use super::*;

/// `MURMURE-979`: each member finds Leave, and Delete shows to whom the relay
/// grants it alone. That is an owner of the space for a public channel, an owner of
/// the channel for a private one.
#[test]
fn the_menu_offers_delete_to_whom_the_relay_grants_it() {
    let space = Id::<Space>::from_bytes([9; 16]);
    let (public, private) = (ChannelPlace::Public(space), ChannelPlace::Private(space));
    let deletes = |place, on_space, own| {
        let acts = ChannelAct::offered(place, on_space, own);
        assert!(acts.contains(&ChannelAct::Leave));
        acts.last() == Some(&ChannelAct::Delete)
    };
    let (owner, editor) = (Some(Role::Owner), Some(Role::Editor));
    assert!(deletes(public, owner, editor));
    assert!(!deletes(public, editor, owner));
    assert!(deletes(private, editor, owner));
    assert!(!deletes(private, owner, editor));
    assert!(!deletes(private, owner, None), "unknown yet");
}

/// A direct message has no owner, so its menu offers a name and a leave, and no
/// delete (`MURMURE-054`, `MURMURE-989`).
#[test]
fn a_direct_message_offers_a_name_and_a_leave() {
    let acts = ChannelAct::offered(ChannelPlace::Direct, None, Some(Role::Owner));
    assert_eq!(
        acts,
        [
            ChannelAct::Members,
            ChannelAct::Name,
            ChannelAct::Notify,
            ChannelAct::Hide,
            ChannelAct::Leave,
        ]
    );
}

/// `MURMURE-995`: an owner or an editor of the space places its public
/// channels, and one of the channel a private one. A viewer has no entry, and
/// neither has a direct message.
#[test]
fn a_writer_alone_sets_the_topic_and_the_category() {
    let space = Id::<Space>::from_bytes([9; 16]);
    let (public, private) = (ChannelPlace::Public(space), ChannelPlace::Private(space));
    let places = |place, on_space, own| {
        ChannelAct::offered(place, on_space, own).contains(&ChannelAct::Place)
    };
    let (owner, editor, viewer) = (Some(Role::Owner), Some(Role::Editor), Some(Role::Viewer));
    for writer in [owner, editor] {
        assert!(places(public, writer, viewer));
        assert!(places(private, viewer, writer));
        assert!(!places(ChannelPlace::Direct, writer, writer));
    }
    assert!(!places(public, viewer, owner));
    assert!(!places(private, owner, viewer));
    assert!(!places(private, owner, None), "unknown yet");
}
