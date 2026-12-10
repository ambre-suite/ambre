use super::*;

/// Back from a thread shows its channel at the root message, and back
/// from a channel shows the channel list, which stays (`MURMURE-168`).
#[test]
fn back_from_a_thread_shows_its_channel_at_the_root_then_the_list() {
    let channel = Id::<Channel>::mint();
    let root = MessageRef {
        segment: Id::<Segment>::mint(),
        message: Id::<Message>::mint(),
    };
    let thread = MurmurePane::Thread { channel, root };
    assert_eq!(
        thread.back(),
        MurmurePane::Channel {
            channel,
            at: Some(root)
        }
    );
    assert_eq!(thread.back().shown_channel(), Some(channel));
    assert_eq!(thread.back().back(), MurmurePane::ChannelList);
    assert_eq!(
        MurmurePane::channel(channel).back(),
        MurmurePane::ChannelList
    );
    assert_eq!(MurmurePane::ChannelList.back(), MurmurePane::ChannelList);
    assert_eq!(MurmurePane::default().shown_channel(), None);
}

/// The member list shows beside its channel, and back from it shows that
/// channel at its latest message.
#[test]
fn back_from_the_member_list_shows_its_channel() {
    let channel = Id::<Channel>::mint();
    let members = MurmurePane::Members { channel };
    assert_eq!(members.shown_channel(), Some(channel));
    assert_eq!(members.back(), MurmurePane::channel(channel));
}
