use super::*;
use proptest::prelude::*;

fn opened(offer: Offer, reach: Reach) -> (State, Id<Space>) {
    let space = Id::mint();
    let mut state = State::default();
    let ask = state.update(Msg::Opened {
        space,
        offer,
        reach,
    });
    assert_eq!(ask, None);
    (state, space)
}

/// `MURMURE-969`: the `+` pressed picks who reads the channel, and the user
/// may change it. A viewer of the space creates a private channel alone.
#[test]
fn the_dialog_creates_the_channel_the_user_picked() {
    let (mut state, space) = opened(Offer::Both, Reach::Private);
    let channel = Id::mint();
    assert!(!state.can_submit());
    assert_eq!(state.update(Msg::Submitted { channel }), None, "no name");
    state.update(Msg::NameTyped("  budget ".to_owned()));
    state.update(Msg::ReachPicked(Reach::Public));
    state.update(Msg::ReachPicked(Reach::Private));
    let name = Validated::<Name>::parse("budget").expect("a name");
    assert_eq!(
        state.update(Msg::Submitted { channel }),
        Some(Ask::Create {
            space,
            channel,
            reach: Reach::Private,
            name
        })
    );

    let (mut viewer, _) = opened(Offer::PrivateAlone, Reach::Public);
    assert_eq!(viewer.reach(), Reach::Private);
    viewer.update(Msg::ReachPicked(Reach::Public));
    assert_eq!(viewer.reach(), Reach::Private);
}

/// `MURMURE-970`: the dialog stays until the relay holds its channel. A refusal
/// keeps the name, and says so until the next change. The answer about another
/// channel changes nothing.
#[test]
fn a_refused_creation_keeps_the_dialog_and_the_name() {
    let (mut state, space) = opened(Offer::Both, Reach::Public);
    state.update(Msg::NameTyped("launch".to_owned()));
    let (channel, other) = (Id::mint(), Id::mint());
    assert!(state.update(Msg::Submitted { channel }).is_some());
    assert!(!state.can_submit());
    assert_eq!(state.update(Msg::Submitted { channel: other }), None);
    let waiting = state.clone();
    state.update(Msg::Failed(other));
    state.update(Msg::Created(other));
    assert_eq!(state, waiting);

    state.update(Msg::Failed(channel));
    assert_eq!((state.space(), state.name()), (Some(space), "launch"));
    assert!(state.is_refused() && state.can_submit());
    state.update(Msg::NameTyped("launches".to_owned()));
    assert!(!state.is_refused());

    assert!(state.update(Msg::Submitted { channel: other }).is_some());
    state.update(Msg::Created(other));
    assert_eq!(state, State::default());
}

fn any_msg(ids: [Id<Channel>; 2], space: Id<Space>) -> impl Strategy<Value = Msg> {
    let offer = prop_oneof![Just(Offer::Both), Just(Offer::PrivateAlone)];
    let reach = prop_oneof![Just(Reach::Public), Just(Reach::Private)];
    let id = prop::sample::select(ids.to_vec());
    prop_oneof![
        (offer, reach.clone()).prop_map(move |(offer, reach)| Msg::Opened {
            space,
            offer,
            reach
        }),
        prop_oneof![Just(" "), Just("a"), Just("b c")].prop_map(|s| Msg::NameTyped(s.to_owned())),
        reach.prop_map(Msg::ReachPicked),
        id.clone().prop_map(|channel| Msg::Submitted { channel }),
        id.clone().prop_map(Msg::Created),
        id.prop_map(Msg::Failed),
        Just(Msg::Dismissed),
    ]
}

proptest! {
    /// Whatever happens, a closed dialog sends nothing, a viewer creates no
    /// public channel, and one creation waits at a time.
    #[test]
    fn no_sequence_creates_what_the_role_refuses(
        msgs in {
            let (ids, space) = ([Id::mint(), Id::mint()], Id::mint());
            prop::collection::vec(any_msg(ids, space), 0..24)
        }
    ) {
        let mut state = State::default();
        for msg in msgs {
            let before = state.clone();
            if let Some(Ask::Create { space, reach, .. }) = state.update(msg) {
                prop_assert_eq!(before.space(), Some(space));
                prop_assert!(before.can_submit());
                prop_assert!(!state.can_submit());
                prop_assert!(before.offer() == Offer::Both || reach == Reach::Private);
            }
        }
    }
}
