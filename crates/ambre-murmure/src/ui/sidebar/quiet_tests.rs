use super::super::{
    Activity, Folding, Folds, HiddenMark, Kept, LiveCalls, Narrowing, Sidebar, SidebarGroup,
    SidebarSection, SpaceActivity, fold,
};
use ambre_bus::{ChannelActivity, ChannelPlace, MemberChannel, Mentions, Unread};
use ambre_client_core::{ChannelPrefs, ChannelVisibility, Muting, NotifyLevel};
use ambre_core::StepDirection;
use ambre_core::id::{Channel, Id, Space};

/// A space with two public channels and a private one, each with three
/// unread messages; `busy` also mentions the user once.
struct Busy {
    space: Id<Space>,
    busy: Id<Channel>,
    calm: Id<Channel>,
    board: Id<Channel>,
    sidebar: Sidebar,
}

impl Busy {
    fn new() -> Self {
        let space = Id::<Space>::mint();
        let (busy, calm, board) = (
            Id::<Channel>::mint(),
            Id::<Channel>::mint(),
            Id::<Channel>::mint(),
        );
        let mut sidebar = Sidebar::default();
        let public = |channel_id| MemberChannel {
            channel_id,
            place: ChannelPlace::Public(space),
            members: None,
        };
        sidebar.set_member_channels(
            vec![
                public(busy),
                public(calm),
                MemberChannel {
                    channel_id: board,
                    place: ChannelPlace::Private(space),
                    members: None,
                },
            ],
            &[space],
        );
        let answer = |channel_id, mentions| ChannelActivity {
            channel_id,
            active: ambre_bus::Activity::Active,
            unread: Some(ambre_core::Count::<Unread>::new(3)),
            mentions: Some(ambre_core::Count::<Mentions>::new(mentions)),
        };
        sidebar.set_activity(&[answer(busy, 1), answer(calm, 0), answer(board, 0)]);
        Self {
            space,
            busy,
            calm,
            board,
            sidebar,
        }
    }

    fn sections(&self) -> Vec<SidebarSection> {
        self.sidebar.sections_in(Some(self.space))
    }

    /// The entry of `channel` the sidebar draws, if it lists it.
    fn drawn(&self, channel: Id<Channel>) -> Option<super::super::SidebarEntry> {
        self.sections()
            .into_iter()
            .flat_map(|s| s.entries)
            .find(|e| e.channel == channel)
    }
}

/// `MURMURE-275`, `MURMURE-298`, `MURMURE-917`: a muted channel shows
/// dimmed, counts no message and keeps its mentions. A muted channel with no
/// mention shows no activity: no count, no space dot, no jump.
#[test]
fn a_muted_channel_counts_nothing_but_its_mentions() {
    let mut busy = Busy::new();
    let mut prefs = ChannelPrefs::default();
    prefs.set_level(busy.busy, NotifyLevel::Mentions);
    prefs.set_level(busy.calm, NotifyLevel::Mentions);
    prefs.set_level(busy.board, NotifyLevel::Mentions);
    busy.sidebar.set_prefs(prefs);
    let shown = busy.drawn(busy.busy).expect("a muted channel stays listed");
    assert_eq!(shown.muting, Muting::Muted);
    assert_eq!(
        shown.activity,
        Activity::Count {
            messages: ambre_core::Count::<Unread>::ZERO,
            mentions: ambre_core::Count::<Mentions>::new(1),
        }
    );
    let calm = busy.drawn(busy.calm).expect("listed");
    assert_eq!(calm.activity, Activity::None);
    assert_eq!(
        busy.sidebar
            .next_with_activity(Some(busy.busy), StepDirection::Forward),
        None,
        "a jump skips a muted channel with no mention"
    );
    let mut quiet = busy.sidebar.prefs().clone();
    quiet.set_level(busy.busy, NotifyLevel::All);
    busy.sidebar.set_prefs(quiet);
    let heard = busy.drawn(busy.busy).expect("listed");
    assert_eq!(heard.muting, Muting::Heard);
    assert!(
        matches!(heard.activity, Activity::Count { messages, .. } if messages == ambre_core::Count::<Unread>::new(3))
    );
    assert_eq!(
        busy.sidebar.space_heads()[0].activity,
        SpaceActivity::Active
    );
}

/// `MURMURE-275`: the dot of a space stays off while every channel with
/// activity in it is muted with no mention.
#[test]
fn a_muted_channel_lights_no_space_dot() {
    let mut busy = Busy::new();
    let mut prefs = ChannelPrefs::default();
    for channel in [busy.calm, busy.board] {
        prefs.set_level(channel, NotifyLevel::Nothing);
    }
    prefs.set_visibility(busy.busy, ChannelVisibility::Hidden);
    prefs.set_level(busy.busy, NotifyLevel::Mentions);
    busy.sidebar.set_prefs(prefs.clone());
    assert_eq!(
        busy.sidebar.space_heads()[0].activity,
        SpaceActivity::Active,
        "the mention of busy lights it"
    );
    busy.sidebar.set_activity(&[ChannelActivity {
        channel_id: busy.busy,
        active: ambre_bus::Activity::Quiet,
        unread: Some(ambre_core::Count::<Unread>::new(2)),
        mentions: Some(ambre_core::Count::<Mentions>::ZERO),
    }]);
    assert_eq!(busy.sidebar.space_heads()[0].activity, SpaceActivity::Quiet);
}

/// `MURMURE-276`, `MURMURE-280`, `MURMURE-281`, `MURMURE-919`: a hidden
/// channel leaves the sidebar and stays a channel of the user. A mention
/// shows it again, and showing it puts it back for good.
#[test]
fn a_hidden_channel_leaves_the_sidebar_and_stays_a_member() {
    let mut busy = Busy::new();
    let mut prefs = ChannelPrefs::default();
    prefs.set_visibility(busy.calm, ChannelVisibility::Hidden);
    prefs.set_visibility(busy.board, ChannelVisibility::Hidden);
    prefs.set_visibility(busy.busy, ChannelVisibility::Hidden);
    busy.sidebar.set_prefs(prefs.clone());
    assert!(busy.drawn(busy.calm).is_none(), "a hidden channel leaves");
    assert!(busy.drawn(busy.board).is_none(), "a private one too");
    assert!(busy.sidebar.is_member(busy.calm), "and stays a member");
    assert!(busy.sidebar.is_member(busy.board));
    assert!(
        busy.drawn(busy.busy).is_some(),
        "a hidden channel that mentions the user shows"
    );
    busy.sidebar.set_activity(&[ChannelActivity {
        channel_id: busy.busy,
        active: ambre_bus::Activity::Quiet,
        unread: Some(ambre_core::Count::<Unread>::ZERO),
        mentions: Some(ambre_core::Count::<Mentions>::ZERO),
    }]);
    assert!(busy.drawn(busy.busy).is_none(), "read, it leaves again");
    prefs.set_visibility(busy.calm, ChannelVisibility::Shown);
    busy.sidebar.set_prefs(prefs);
    assert!(busy.drawn(busy.calm).is_some(), "shown, it is back");
}

/// `MURMURE-982`: the channels the user hid come last, in a group of their
/// own that starts folded. It counts them, marks nothing, and leaves with the
/// last of them. The space still holds them, so it is not empty.
#[test]
fn the_hidden_channels_come_last_in_a_folded_group() {
    let mut busy = Busy::new();
    let group = |busy: &Busy| {
        let mut sections = busy.sidebar.sections_to_draw(Some(busy.space));
        sections.retain(|s| s.group == SidebarGroup::Hidden || !s.entries.is_empty());
        sections.pop().filter(|s| s.group == SidebarGroup::Hidden)
    };
    assert_eq!(group(&busy), None, "nothing is hidden");
    let mut prefs = ChannelPrefs::default();
    for channel in [busy.calm, busy.board, busy.busy] {
        prefs.set_visibility(channel, ChannelVisibility::Hidden);
    }
    busy.sidebar.set_prefs(prefs.clone());
    let hidden = group(&busy).expect("a group");
    let held = |section: &SidebarSection| {
        let mut held: Vec<Id<Channel>> = section.entries.iter().map(|e| e.channel).collect();
        held.sort_by_key(|c| *c.as_bytes());
        held
    };
    let mut both = vec![busy.calm, busy.board];
    both.sort_by_key(|c| *c.as_bytes());
    assert_eq!(held(&hidden), both, "a mention keeps its channel in place");
    assert!(!busy.sidebar.space_is_empty(busy.space));

    let calls = LiveCalls::default();
    let drawn = |folds: &Folds, shown| {
        fold(
            vec![hidden.clone()],
            folds,
            Kept {
                shown,
                calls: &calls,
            },
        )
        .remove(0)
    };
    let mut folds = Folds::default();
    let folded = drawn(&folds, None);
    assert_eq!(folded.folding, Folding::Folded);
    assert_eq!((folded.hidden.get(), folded.mark), (2, HiddenMark::Quiet));
    assert!(folded.section.entries.is_empty());
    let on_screen = drawn(&folds, Some(busy.calm));
    assert_eq!(
        held(&on_screen.section),
        [busy.calm],
        "the one on screen shows"
    );
    folds.toggle(SidebarGroup::Hidden);
    assert_eq!(held(&drawn(&folds, None).section), both, "a press opens it");
    assert!(
        Narrowing::Unread
            .narrow(vec![hidden.clone()], None)
            .is_empty(),
        "a hidden channel is no unread one"
    );
}

/// A hidden channel to join stays in the list of channels to join. A hide
/// names a channel of the user, and the list to join holds none.
#[test]
fn a_hide_leaves_the_channels_to_join_alone() {
    let space = Id::<Space>::mint();
    let open = Id::<Channel>::mint();
    let mut sidebar = Sidebar::default();
    sidebar.set_member_channels(Vec::new(), &[space]);
    sidebar.set_catalogue(
        space,
        None,
        Vec::new(),
        vec![crate::message::CatalogueEntry {
            channel_id: open,
            name: ambre_core::Validated::<ambre_core::Name>::parse("open").expect("a name"),
            topic: None,
            category: None,
            position: ambre_bus::Rank::new(0),
            deleted_at: None,
        }],
    );
    let mut prefs = ChannelPrefs::default();
    prefs.set_visibility(open, ChannelVisibility::Hidden);
    sidebar.set_prefs(prefs);
    let to_join: Vec<Id<Channel>> = sidebar
        .sections_in(Some(space))
        .into_iter()
        .flat_map(|s| s.entries)
        .map(|e| e.channel)
        .collect();
    assert_eq!(to_join, [open]);
}

/// `MURMURE-493`. A channel the user set to the all level
/// notifies any other message. A channel at another level, or at none set,
/// notifies a mention alone.
#[test]
fn a_channel_at_the_all_level_notifies_any_other_message() {
    use super::NoticeReason;
    use ambre_bus::MentionState;
    let mut busy = Busy::new();
    let mut prefs = ChannelPrefs::default();
    prefs.set_level(busy.busy, NotifyLevel::All);
    prefs.set_level(busy.calm, NotifyLevel::Mentions);
    busy.sidebar.set_prefs(prefs);
    let reason = |channel, mention| busy.sidebar.notice_reason(channel, mention);
    assert_eq!(
        reason(busy.busy, MentionState::Unmentioned),
        Some(NoticeReason::Level)
    );
    assert_eq!(
        reason(busy.busy, MentionState::Mentioned),
        Some(NoticeReason::Mention)
    );
    for channel in [busy.calm, busy.board] {
        assert_eq!(reason(channel, MentionState::Unmentioned), None);
        assert_eq!(
            reason(channel, MentionState::Mentioned),
            Some(NoticeReason::Mention)
        );
    }
}

/// `MURMURE-925`: a channel with no level set notifies at the default its
/// member count gives it. A small channel notifies any message, and one past the
/// threshold a mention alone. A level the user set wins, and a relay that
/// counts no member leaves a mention alone.
#[test]
fn a_channel_with_no_level_notifies_at_the_default_its_members_give() {
    use super::NoticeReason;
    use ambre_bus::MentionState;
    use ambre_core::{Count, MENTIONS_DEFAULT_MEMBERS, Members};
    let space = Id::<Space>::mint();
    let [small, large, set, uncounted] = [(); 4].map(|()| Id::<Channel>::mint());
    let past = Count::<Members>::new(MENTIONS_DEFAULT_MEMBERS.get() + 1);
    let channel = |channel_id, members| MemberChannel {
        channel_id,
        place: ChannelPlace::Public(space),
        members,
    };
    let mut sidebar = Sidebar::default();
    sidebar.set_member_channels(
        vec![
            channel(small, Some(MENTIONS_DEFAULT_MEMBERS)),
            channel(large, Some(past)),
            channel(set, Some(Count::<Members>::new(3))),
            channel(uncounted, None),
        ],
        &[space],
    );
    let mut prefs = ChannelPrefs::default();
    prefs.set_level(set, NotifyLevel::Mentions);
    sidebar.set_prefs(prefs);
    let plain = |channel| sidebar.notice_reason(channel, MentionState::Unmentioned);
    assert_eq!(plain(small), Some(NoticeReason::Level), "at the threshold");
    assert_eq!(plain(large), None, "past the threshold");
    assert_eq!(plain(set), None, "the level the user set");
    assert_eq!(plain(uncounted), None, "no count, no default");
    assert_eq!(
        sidebar.notice_reason(large, MentionState::Mentioned),
        Some(NoticeReason::Mention)
    );
}

/// `MURMURE-1014`: a channel at the level Nothing notifies of no message, even one that names
/// the user. A direct message at that level notifies of none either. `MURMURE-298`: the mention
/// still counts in the sidebar.
#[test]
fn a_channel_at_nothing_notifies_of_no_message_and_still_counts_a_mention() {
    use ambre_bus::MentionState;
    let mut busy = Busy::new();
    let direct = Id::<Channel>::mint();
    let member = |channel_id, place| MemberChannel {
        channel_id,
        place,
        members: None,
    };
    busy.sidebar.set_member_channels(
        vec![
            member(busy.busy, ChannelPlace::Public(busy.space)),
            member(direct, ChannelPlace::Direct),
        ],
        &[busy.space],
    );
    let mut prefs = ChannelPrefs::default();
    prefs.set_level(busy.busy, NotifyLevel::Nothing);
    prefs.set_level(direct, NotifyLevel::Nothing);
    busy.sidebar.set_prefs(prefs);
    for channel in [busy.busy, direct] {
        for mention in [MentionState::Mentioned, MentionState::Unmentioned] {
            assert_eq!(busy.sidebar.notice_reason(channel, mention), None);
        }
        assert_eq!(busy.sidebar.muting(channel), Muting::Muted);
    }
    let entry = busy.drawn(busy.busy).expect("the channel stays listed");
    assert!(
        matches!(entry.activity, Activity::Count { mentions, .. } if mentions.get() == 1),
        "{:?}",
        entry.activity
    );
}

/// `MURMURE-1016`: each message of a direct message is written to the user, so it offers two
/// levels, and a quiet one still counts its messages. A direct message an earlier build muted at
/// the mentions level reads as every message, and it is not dimmed.
#[test]
fn a_direct_message_offers_two_levels_and_counts_while_quiet() {
    let mut sidebar = Sidebar::default();
    let [direct, channel] = [(); 2].map(|()| Id::<Channel>::mint());
    let space = Id::<Space>::mint();
    let member = |channel_id, place| MemberChannel {
        channel_id,
        place,
        members: None,
    };
    sidebar.set_member_channels(
        vec![
            member(direct, ChannelPlace::Direct),
            member(channel, ChannelPlace::Private(space)),
        ],
        &[space],
    );
    sidebar.set_activity(&[ChannelActivity {
        channel_id: direct,
        active: ambre_bus::Activity::Active,
        unread: Some(ambre_core::Count::<Unread>::new(3)),
        mentions: Some(ambre_core::Count::<Mentions>::ZERO),
    }]);
    let (all, mentions, nothing) = (
        NotifyLevel::All,
        NotifyLevel::Mentions,
        NotifyLevel::Nothing,
    );
    assert_eq!(sidebar.levels_offered(direct), [all, nothing]);
    assert_eq!(sidebar.levels_offered(channel), [all, mentions, nothing]);
    for (level, read, muting) in [
        (mentions, all, Muting::Heard),
        (nothing, nothing, Muting::Muted),
        (all, all, Muting::Heard),
    ] {
        let mut prefs = ChannelPrefs::default();
        prefs.set_level(direct, level);
        sidebar.set_prefs(prefs);
        assert_eq!(sidebar.level_read(direct), Some(read), "{level:?}");
        assert_eq!(sidebar.muting(direct), muting, "{level:?}");
        assert!(
            matches!(
                sidebar.activity_of(direct),
                Activity::Count { messages, .. } if messages.get() == 3
            ),
            "{level:?} still counts"
        );
    }
}
