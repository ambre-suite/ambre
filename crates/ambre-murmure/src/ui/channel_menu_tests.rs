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

/// A direct message is left from its own row, which comes with its name.
#[test]
fn a_direct_message_offers_neither_leave_nor_delete() {
    let acts = ChannelAct::offered(ChannelPlace::Direct, None, Some(Role::Owner));
    assert_eq!(
        acts,
        [ChannelAct::Members, ChannelAct::Mute, ChannelAct::Hide]
    );
}
