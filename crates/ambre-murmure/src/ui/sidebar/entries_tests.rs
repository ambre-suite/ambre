use super::super::calls::LiveCall;
use super::super::calls::LiveCalls;
use super::super::calls::Seated;
use super::super::folds::Folding;
use super::super::folds::Folds;
use super::super::folds::Hidden;
use super::super::folds::HiddenMark;
use super::super::folds::Kept;
use super::super::folds::Narrowing;
use super::super::folds::UnreadChannels;
use super::super::folds::fold;
use super::super::folds::unread_channels;
use super::*;
use crate::ShownMark;
use crate::message::{CatalogueEntry, CategoryView};
use ambre_bus::{
    ChannelActivity, ChannelName, ChannelPlace, DirectPeers, MemberChannel, Mentions, Unread,
};
use ambre_core::StepDirection;
use ambre_core::id::{Category, Channel, Id, Space, User};

/// `SETTINGS-053`: a word of the Murmure chrome shows in the interface
/// language of the page: the tabs of the phone bar and the notices.
#[test]
fn the_phone_tabs_and_the_notices_read_the_interface_language() {
    ambre_commands::show_locale(ambre_commands::Locale::Fr);
    let tabs: Vec<&str> = PhoneTab::ALL.iter().map(|t| t.label()).collect();
    let notice = ambre_commands::shown(&crate::ui::notices::CHANNEL_NOT_OPENED);
    ambre_commands::show_locale(ambre_commands::Locale::En);
    assert_eq!(tabs, ["Canaux", "Messages directs", "Rechercher"]);
    assert!(notice.starts_with("Ce canal"), "{notice}");
    assert_eq!(PhoneTab::Channels.label(), "Channels");
}

/// The debug form of the sidebar counts the peers of a direct message,
/// and names none of them.
#[test]
fn the_sidebar_debugs_its_peer_count_alone() {
    let mut sidebar = Sidebar::default();
    let names = vec![
        ambre_core::Validated::<ambre_core::DisplayName>::parse("Secretary").expect("a name"),
        ambre_core::Validated::<ambre_core::DisplayName>::parse("Treasurer").expect("a name"),
    ];
    let channel_id = Id::<Channel>::mint();
    sidebar.set_peers(&[DirectPeers {
        channel_id,
        names,
        left: Vec::new(),
    }]);
    let shown = format!("{sidebar:?}");
    assert!(
        !shown.contains("Secretary") && !shown.contains("Treasurer"),
        "{shown}"
    );
    assert!(shown.contains(&format!("{channel_id:?}: 2")), "{shown}");
}

fn public(space: Id<Space>) -> (Id<Channel>, MemberChannel) {
    let channel_id = Id::<Channel>::mint();
    let place = ChannelPlace::Public(space);
    (
        channel_id,
        MemberChannel {
            channel_id,
            place,
            members: None,
        },
    )
}

fn listed(
    channel_id: Id<Channel>,
    name: &str,
    category: Option<Id<Category>>,
    position: u32,
) -> CatalogueEntry {
    CatalogueEntry {
        channel_id,
        name: ambre_core::Validated::<ambre_core::Name>::parse(name).unwrap(),
        topic: None,
        category,
        position: ambre_bus::Rank::new(position),
        deleted_at: None,
    }
}

fn names(section: &SidebarSection) -> Vec<&str> {
    section
        .entries
        .iter()
        .map(|e| {
            e.name
                .as_ref()
                .map(ambre_core::Validated::as_str)
                .unwrap_or("?")
        })
        .collect()
}

/// A joined public channel shows the members of the space of its place,
/// one to join those of the space that lists it. A private channel and a
/// direct message show none.
#[test]
fn a_public_channel_shows_the_members_of_its_space_and_no_other_channel_does() {
    let space = Id::<Space>::mint();
    let (general, general_m) = public(space);
    let private = Id::<Channel>::mint();
    let direct = Id::<Channel>::mint();
    let to_join = Id::<Channel>::mint();
    let mut sidebar = Sidebar::default();
    sidebar.set_member_channels(
        vec![
            general_m,
            MemberChannel {
                channel_id: private,
                place: ChannelPlace::Private(space),
                members: None,
            },
            MemberChannel {
                channel_id: direct,
                place: ChannelPlace::Direct,
                members: None,
            },
        ],
        &[],
    );
    sidebar.set_catalogue(
        space,
        None,
        vec![],
        vec![listed(to_join, "random", None, 0)],
    );
    assert_eq!(sidebar.public_space_of(general), Some(space));
    assert_eq!(sidebar.public_space_of(to_join), Some(space));
    assert_eq!(sidebar.public_space_of(private), None);
    assert_eq!(sidebar.public_space_of(direct), None);
    assert_eq!(sidebar.public_space_of(Id::<Channel>::mint()), None);
    assert_eq!(sidebar.spaces(), [space]);
}

/// The joined public channels of a space are grouped by category, in
/// the rank of the catalogue. The private channels and the direct
/// messages follow.
#[test]
fn the_sidebar_groups_public_channels_by_category_then_private_then_direct() {
    let space = Id::<Space>::mint();
    let (general, general_m) = public(space);
    let (sales, sales_m) = public(space);
    let (leads, leads_m) = public(space);
    let private = Id::<Channel>::mint();
    let direct = Id::<Channel>::mint();
    let mut sidebar = Sidebar::default();
    let fresh = sidebar.set_member_channels(
        vec![
            leads_m,
            MemberChannel {
                channel_id: direct,
                place: ChannelPlace::Direct,
                members: None,
            },
            sales_m,
            MemberChannel {
                channel_id: private,
                place: ChannelPlace::Private(space),
                members: None,
            },
            general_m,
        ],
        &[space],
    );
    assert_eq!(fresh, vec![space], "the space is opened once");
    let team = Id::<Category>::mint();
    sidebar.set_catalogue(
        space,
        Some(ambre_core::Validated::<ambre_core::Name>::parse("Acme").unwrap()),
        vec![CategoryView {
            id: team,
            name: ambre_core::Validated::<ambre_core::Name>::parse("Team").unwrap(),
            position: ambre_bus::Rank::new(0),
        }],
        vec![
            listed(leads, "leads", Some(team), 2),
            listed(sales, "sales", Some(team), 1),
            listed(general, "general", None, 0),
        ],
    );
    sidebar.set_name(
        private,
        Some(ambre_core::Validated::<ambre_core::Name>::parse("board").unwrap()),
    );

    let sections = sidebar.sections();
    let groups: Vec<SidebarGroup> = sections.iter().map(|s| s.group).collect();
    assert_eq!(
        groups,
        vec![
            SidebarGroup::Category {
                space,
                category: None
            },
            SidebarGroup::Category {
                space,
                category: Some(team)
            },
            SidebarGroup::Private,
            SidebarGroup::Direct,
        ]
    );
    assert_eq!(
        sections[0]
            .title
            .as_ref()
            .map(ambre_core::Validated::as_str),
        Some("Acme")
    );
    assert_eq!(names(&sections[0]), ["general"]);
    assert_eq!(
        sections[1]
            .title
            .as_ref()
            .map(ambre_core::Validated::as_str),
        Some("Team")
    );
    assert_eq!(names(&sections[1]), ["sales", "leads"]);
    assert_eq!(names(&sections[2]), ["board"]);
    assert_eq!(sections[3].entries[0].channel, direct);
    assert_eq!(
        sections[3].entries[0].name, None,
        "a closed direct message has no name yet"
    );
    assert!(
        sidebar
            .set_member_channels(sidebar.members.clone(), &[space])
            .is_empty()
    );
}

/// A channel the catalogue does not list yet comes after every listed
/// one, even one at the last rank a position holds.
#[test]
fn an_unlisted_channel_comes_after_one_listed_at_the_last_rank() {
    let space = Id::<Space>::mint();
    let last = Id::<Channel>::from_bytes([0xff; 16]);
    let unlisted = Id::<Channel>::from_bytes([0; 16]);
    let place = ChannelPlace::Public(space);
    let mut sidebar = Sidebar::default();
    sidebar.set_member_channels(
        vec![
            MemberChannel {
                channel_id: unlisted,
                place,
                members: None,
            },
            MemberChannel {
                channel_id: last,
                place,
                members: None,
            },
        ],
        &[space],
    );
    sidebar.set_catalogue(
        space,
        None,
        Vec::new(),
        vec![listed(last, "last", None, u32::MAX)],
    );
    let order: Vec<Id<Channel>> = sidebar.sections()[0]
        .entries
        .iter()
        .map(|e| e.channel)
        .collect();
    assert_eq!(order, [last, unlisted]);
}

/// A public channel the user has not joined sits apart, after every
/// joined one, and leaves that section once joined (`MURMURE-164`).
#[test]
fn a_channel_to_join_sits_apart_from_the_joined_ones() {
    let space = Id::<Space>::mint();
    let (general, general_m) = public(space);
    let random = Id::<Channel>::mint();
    let mut sidebar = Sidebar::default();
    sidebar.set_member_channels(vec![general_m], &[space]);
    sidebar.set_catalogue(
        space,
        None,
        Vec::new(),
        vec![
            listed(random, "random", None, 1),
            listed(general, "general", None, 0),
        ],
    );
    let sections = sidebar.sections();
    assert_eq!(sections.len(), 2);
    assert_eq!(names(&sections[0]), ["general"]);
    assert_eq!(sections[1].group, SidebarGroup::ToJoin);
    assert_eq!(names(&sections[1]), ["random"]);
    assert_eq!(
        sidebar.listed_in(random),
        Some(space),
        "joined in its space"
    );
    assert_eq!(sidebar.listed_in(Id::<Channel>::mint()), None);

    sidebar.set_member_channels(
        vec![
            general_m,
            MemberChannel {
                channel_id: random,
                place: ChannelPlace::Public(space),
                members: None,
            },
        ],
        &[space],
    );
    let sections = sidebar.sections();
    assert_eq!(sections.len(), 1, "nothing is left to join");
    assert_eq!(names(&sections[0]), ["general", "random"]);
}

/// A space with no channel of the user still opens, and its public
/// channels show to join. A space named twice opens once
/// (`MURMURE-486`).
#[test]
fn a_space_with_no_channel_of_the_user_shows_its_channels_to_join() {
    let (space, other) = (Id::<Space>::mint(), Id::<Space>::mint());
    let (general, general_m) = public(other);
    let random = Id::<Channel>::mint();
    let mut sidebar = Sidebar::default();
    let fresh = sidebar.set_member_channels(vec![general_m], &[space, other]);
    assert_eq!(fresh, vec![other, space], "each space opens once");
    sidebar.set_catalogue(
        space,
        None,
        Vec::new(),
        vec![listed(random, "random", None, 0)],
    );
    sidebar.set_catalogue(
        other,
        None,
        Vec::new(),
        vec![listed(general, "general", None, 0)],
    );
    let sections = sidebar.sections();
    assert_eq!(names(&sections[0]), ["general"]);
    assert_eq!(sections[1].group, SidebarGroup::ToJoin);
    assert_eq!(names(&sections[1]), ["random"]);
    assert_eq!(sidebar.listed_in(random), Some(space));
    assert!(
        sidebar
            .set_member_channels(vec![general_m], &[space, other])
            .is_empty()
    );
}

/// A space that could not open keeps its joined channels drawn, and the
/// next listing naming it opens it once more. A space never listed, or
/// failed twice, is asked no more than once (`MURMURE-550`).
#[test]
fn a_space_that_failed_opens_anew_on_the_next_listing() {
    let space = Id::<Space>::mint();
    let (general, general_m) = public(space);
    let mut sidebar = Sidebar::default();
    assert_eq!(
        sidebar.set_member_channels(vec![general_m], &[space]),
        [space]
    );
    sidebar.space_failed(space);
    sidebar.space_failed(space);
    sidebar.space_failed(Id::<Space>::mint());
    let drawn = sidebar.sections();
    assert_eq!(drawn[0].entries[0].channel, general, "still drawn");
    assert_eq!(
        sidebar.set_member_channels(vec![general_m], &[space]),
        [space],
        "opened anew, once"
    );
    assert!(
        sidebar
            .set_member_channels(vec![general_m], &[space])
            .is_empty()
    );
    assert_eq!(sidebar.spaces(), [space]);
}

/// A space the user lost leaves the sidebar with its catalogue, its
/// joined channels, public and private, and those to join. Another space
/// and the direct messages stay (`MURMURE-488`).
#[test]
fn a_space_lost_leaves_the_sidebar_with_every_channel_of_it() {
    let (space, other) = (Id::<Space>::mint(), Id::<Space>::mint());
    let (general, general_m) = public(space);
    let (kept, kept_m) = public(other);
    let (random, private, direct) = (
        Id::<Channel>::mint(),
        Id::<Channel>::mint(),
        Id::<Channel>::mint(),
    );
    let mut sidebar = Sidebar::default();
    let place = |channel_id, place| MemberChannel {
        channel_id,
        place,
        members: None,
    };
    sidebar.set_member_channels(
        vec![
            general_m,
            kept_m,
            place(private, ChannelPlace::Private(space)),
            place(direct, ChannelPlace::Direct),
        ],
        &[space, other],
    );
    sidebar.set_catalogue(
        space,
        Some(ambre_core::Validated::<ambre_core::Name>::parse("Acme").unwrap()),
        Vec::new(),
        vec![
            listed(general, "general", None, 0),
            listed(random, "random", None, 1),
        ],
    );
    sidebar.set_name(
        private,
        Some(ambre_core::Validated::<ambre_core::Name>::parse("board").unwrap()),
    );

    let mut dropped = sidebar.forget_space(space);
    dropped.sort_unstable_by_key(|c| *c.as_bytes());
    let mut expected = vec![general, random, private];
    expected.sort_unstable_by_key(|c| *c.as_bytes());
    assert_eq!(dropped, expected);
    let shown: Vec<Id<Channel>> = sidebar
        .sections()
        .iter()
        .flat_map(|s| s.entries.iter().map(|e| e.channel))
        .collect();
    assert_eq!(shown, vec![kept, direct]);
    assert_eq!(sidebar.listed_in(random), None);
    assert_eq!(sidebar.name_of(private), None);
    assert!(sidebar.forget_space(space).is_empty(), "already gone");
}

/// The relay's hint names a channel not open, and a later listing
/// replaces the hints whole. What meta reads once open wins, even no
/// name. A forgotten channel keeps no hint (`MURMURE-490`).
#[test]
fn a_hint_names_a_channel_until_its_meta_reads_one() {
    let space = Id::<Space>::mint();
    let (board, other) = (Id::<Channel>::mint(), Id::<Channel>::mint());
    let hint = |channel_id, name: &str| ChannelName {
        channel_id,
        name: ambre_core::Validated::<ambre_core::Name>::parse(name).unwrap(),
        category: None,
    };
    let mut sidebar = Sidebar::default();
    let place = |channel_id, place| MemberChannel {
        channel_id,
        place,
        members: None,
    };
    sidebar.set_member_channels(
        vec![
            place(board, ChannelPlace::Private(space)),
            place(other, ChannelPlace::Direct),
        ],
        &[space],
    );
    sidebar.set_hints(&[hint(board, "board"), hint(other, "trip")]);
    assert_eq!(
        sidebar
            .name_of(board)
            .as_ref()
            .map(ambre_core::Validated::as_str),
        Some("board")
    );
    sidebar.set_hints(&[hint(board, "plans")]);
    assert_eq!(
        sidebar
            .name_of(board)
            .as_ref()
            .map(ambre_core::Validated::as_str),
        Some("plans")
    );
    assert_eq!(sidebar.name_of(other), None, "replaced whole");

    sidebar.set_name(
        board,
        Some(ambre_core::Validated::<ambre_core::Name>::parse("roadmap").unwrap()),
    );
    assert_eq!(
        sidebar
            .name_of(board)
            .as_ref()
            .map(ambre_core::Validated::as_str),
        Some("roadmap")
    );
    sidebar.set_name(board, None);
    assert_eq!(sidebar.name_of(board), None, "meta reads no name");

    sidebar.set_hints(&[hint(other, "trip")]);
    sidebar.forget(other);
    assert_eq!(sidebar.name_of(other), None);
}

/// A direct message nobody named shows its other members, in the
/// relay's order. A name, hinted or read, wins over them, and meta
/// reading no name brings them back. A forgotten one keeps none
/// (`MURMURE-492`).
#[test]
fn an_unnamed_direct_message_shows_its_other_members() {
    let (direct, lonely) = (Id::<Channel>::mint(), Id::<Channel>::mint());
    let mut sidebar = Sidebar::default();
    let place = |channel_id| MemberChannel {
        channel_id,
        place: ChannelPlace::Direct,
        members: None,
    };
    sidebar.set_member_channels(vec![place(direct), place(lonely)], &[]);
    let peers = |channel_id, names: &[&str]| DirectPeers {
        channel_id,
        names: names
            .iter()
            .map(|n| ambre_core::Validated::<ambre_core::DisplayName>::parse(*n).unwrap())
            .collect(),
        left: Vec::new(),
    };
    sidebar.set_peers(&[peers(direct, &["Bob", "Carol"]), peers(lonely, &[])]);
    assert_eq!(
        sidebar
            .name_of(direct)
            .as_ref()
            .map(ambre_core::Validated::as_str),
        Some("Bob, Carol")
    );
    assert_eq!(sidebar.name_of(lonely), None, "no other member");

    sidebar.set_hints(&[ChannelName {
        channel_id: direct,
        name: ambre_core::Validated::<ambre_core::Name>::parse("trip").unwrap(),
        category: None,
    }]);
    assert_eq!(
        sidebar
            .name_of(direct)
            .as_ref()
            .map(ambre_core::Validated::as_str),
        Some("trip")
    );
    sidebar.set_name(direct, None);
    assert_eq!(
        sidebar
            .name_of(direct)
            .as_ref()
            .map(ambre_core::Validated::as_str),
        Some("Bob, Carol")
    );
    sidebar.set_name(
        direct,
        Some(ambre_core::Validated::<ambre_core::Name>::parse("plans").unwrap()),
    );
    assert_eq!(
        sidebar
            .name_of(direct)
            .as_ref()
            .map(ambre_core::Validated::as_str),
        Some("plans")
    );

    sidebar.forget(direct);
    assert_eq!(sidebar.name_of(direct), None);
}

/// A channel absent from a later listing leaves the sidebar, never
/// opened or not: the listing is whole (`MURMURE-489`).
#[test]
fn a_channel_absent_from_a_listing_leaves_the_sidebar() {
    let space = Id::<Space>::mint();
    let (general, general_m) = public(space);
    let board = MemberChannel {
        channel_id: Id::<Channel>::mint(),
        place: ChannelPlace::Private(space),
        members: None,
    };
    let mut sidebar = Sidebar::default();
    sidebar.set_member_channels(vec![general_m, board], &[space]);
    assert!(sidebar.is_member(board.channel_id));
    sidebar.set_member_channels(vec![general_m], &[space]);
    assert!(!sidebar.is_member(board.channel_id));
    assert!(sidebar.is_member(general));
    let shown: Vec<SidebarGroup> = sidebar.sections().iter().map(|s| s.group).collect();
    assert!(!shown.contains(&SidebarGroup::Private), "{shown:?}");
}

/// The relay's mark shows before any count, and a count replaces it once
/// known (`MURMURE-119`, `MURMURE-165`). A channel absent from a later
/// answer keeps its own.
#[test]
fn a_mark_shows_before_the_count_and_the_count_replaces_it() {
    let space = Id::<Space>::mint();
    let (a, a_m) = public(space);
    let (b, b_m) = public(space);
    let mut sidebar = Sidebar::default();
    sidebar.set_member_channels(vec![a_m, b_m], &[space]);
    let answer = |channel_id, active, unread: Option<u32>, mentions: Option<u32>| ChannelActivity {
        channel_id,
        active,
        unread: unread.map(ambre_core::Count::<Unread>::new),
        mentions: mentions.map(ambre_core::Count::<Mentions>::new),
    };
    let of = |sidebar: &Sidebar, id| sidebar.entry(id).activity;
    assert_eq!(of(&sidebar, a), Activity::None);

    sidebar.set_activity(&[
        answer(a, ambre_bus::Activity::Active, None, None),
        answer(b, ambre_bus::Activity::Quiet, None, None),
    ]);
    assert_eq!(of(&sidebar, a), Activity::Some);
    assert_eq!(of(&sidebar, b), Activity::None);

    sidebar.set_activity(&[answer(a, ambre_bus::Activity::Active, Some(3), Some(1))]);
    assert_eq!(
        of(&sidebar, a),
        Activity::Count {
            messages: ambre_core::Count::<Unread>::new(3),
            mentions: ambre_core::Count::<Mentions>::new(1)
        }
    );
    sidebar.set_activity(&[answer(b, ambre_bus::Activity::Active, None, None)]);
    assert!(
        matches!(of(&sidebar, a), Activity::Count { .. }),
        "a keeps its count"
    );
    sidebar.set_activity(&[answer(a, ambre_bus::Activity::Quiet, Some(0), Some(0))]);
    assert_eq!(
        of(&sidebar, a),
        Activity::None,
        "a read channel shows nothing"
    );

    sidebar.forget(b);
    assert!(!sidebar.is_member(b));
    assert_eq!(of(&sidebar, b), Activity::None);
}

/// A jump opens the next channel with activity in sidebar order, or the
/// previous one, wrapping round. It skips the quiet ones, the one it
/// starts from and the channels to join (`MURMURE-176`).
#[test]
fn a_jump_opens_the_next_channel_with_activity_in_sidebar_order() {
    let space = Id::<Space>::mint();
    let (a, a_m) = public(space);
    let (b, b_m) = public(space);
    let (c, c_m) = public(space);
    let open = Id::<Channel>::mint();
    let mut sidebar = Sidebar::default();
    sidebar.set_member_channels(vec![c_m, a_m, b_m], &[space]);
    sidebar.set_catalogue(
        space,
        None,
        Vec::new(),
        vec![
            listed(a, "a", None, 0),
            listed(b, "b", None, 1),
            listed(c, "c", None, 2),
            listed(open, "open", None, 3),
        ],
    );
    let active = |channel_id| ChannelActivity {
        channel_id,
        active: ambre_bus::Activity::Active,
        unread: None,
        mentions: None,
    };
    assert_eq!(
        sidebar.next_with_activity(None, StepDirection::Forward),
        None
    );

    sidebar.set_activity(&[active(a), active(c), active(open)]);
    assert_eq!(
        sidebar.next_with_activity(None, StepDirection::Forward),
        Some(a)
    );
    assert_eq!(
        sidebar.next_with_activity(Some(a), StepDirection::Forward),
        Some(c)
    );
    assert_eq!(
        sidebar.next_with_activity(Some(b), StepDirection::Forward),
        Some(c)
    );
    assert_eq!(
        sidebar.next_with_activity(Some(c), StepDirection::Forward),
        Some(a),
        "it wraps"
    );
    assert_eq!(
        sidebar.next_with_activity(Some(a), StepDirection::Backward),
        Some(c)
    );
    assert_eq!(
        sidebar.next_with_activity(Some(c), StepDirection::Backward),
        Some(a)
    );
    assert_eq!(
        sidebar.next_with_activity(None, StepDirection::Backward),
        Some(c)
    );

    sidebar.set_activity(&[ChannelActivity {
        active: ambre_bus::Activity::Quiet,
        ..active(c)
    }]);
    assert_eq!(
        sidebar.next_with_activity(Some(a), StepDirection::Forward),
        None,
        "the channel it starts from is not a jump"
    );
}

/// Two spaces of the user, with a public and a private channel in each. One direct message,
/// and one channel to join in the second space.
fn two_spaces() -> (Sidebar, [Id<Space>; 2], [Id<Channel>; 6]) {
    let (north, south) = (Id::<Space>::mint(), Id::<Space>::mint());
    let (n_pub, n_pub_m) = public(north);
    let (s_pub, s_pub_m) = public(south);
    let (n_priv, s_priv, direct) = (
        Id::<Channel>::mint(),
        Id::<Channel>::mint(),
        Id::<Channel>::mint(),
    );
    let join = Id::<Channel>::mint();
    let mut sidebar = Sidebar::default();
    sidebar.set_member_channels(
        vec![
            n_pub_m,
            s_pub_m,
            MemberChannel {
                channel_id: n_priv,
                place: ChannelPlace::Private(north),
                members: None,
            },
            MemberChannel {
                channel_id: s_priv,
                place: ChannelPlace::Private(south),
                members: None,
            },
            MemberChannel {
                channel_id: direct,
                place: ChannelPlace::Direct,
                members: None,
            },
        ],
        &[north, south],
    );
    sidebar.set_catalogue(
        north,
        None,
        Vec::new(),
        vec![listed(n_pub, "north", None, 0)],
    );
    sidebar.set_catalogue(
        south,
        None,
        Vec::new(),
        vec![
            listed(s_pub, "south", None, 0),
            listed(join, "hiring", None, 1),
        ],
    );
    (
        sidebar,
        [north, south],
        [n_pub, s_pub, n_priv, s_priv, direct, join],
    )
}

/// The channels of `sections`, in the order they are drawn.
fn channels_of(sections: &[SidebarSection]) -> Vec<Id<Channel>> {
    sections
        .iter()
        .flat_map(|s| s.entries.iter().map(|e| e.channel))
        .collect()
}

/// `MURMURE-163`, `MURMURE-711`: the sidebar shows the categories, the private channels and
/// the channels to join of the space shown alone, and every direct message. A space the user
/// chose shows while it is theirs, else the first.
#[test]
fn the_sidebar_shows_one_space_and_every_direct_message() {
    let (sidebar, [north, south], [n_pub, s_pub, n_priv, s_priv, direct, join]) = two_spaces();
    assert_eq!(sidebar.shown_space(None), Some(north));
    assert_eq!(sidebar.shown_space(Some(south)), Some(south));
    assert_eq!(sidebar.shown_space(Some(Id::<Space>::mint())), Some(north));
    assert_eq!(
        channels_of(&sidebar.sections_in(Some(north))),
        vec![n_pub, n_priv, direct]
    );
    assert_eq!(
        channels_of(&sidebar.sections_in(Some(south))),
        vec![s_pub, s_priv, direct, join]
    );
}

/// `MURMURE-720`: a press on the head of a group folds it, and a second press unfolds it.
/// Each group folds apart.
#[test]
fn a_press_on_the_head_folds_the_group_and_a_second_unfolds_it() {
    let mut folds = Folds::default();
    assert_eq!(folds.of(SidebarGroup::Direct), Folding::Open);
    folds.toggle(SidebarGroup::Direct);
    assert_eq!(folds.of(SidebarGroup::Direct), Folding::Folded);
    assert_eq!(folds.of(SidebarGroup::Private), Folding::Open);
    folds.toggle(SidebarGroup::Direct);
    assert_eq!(folds.of(SidebarGroup::Direct), Folding::Open);
    assert_eq!(Folding::Folded.expanded(), "false");
    assert_eq!(Folding::Open.expanded(), "true");
}

/// `MURMURE-721`, `MURMURE-722`: a folded group keeps the channel shown, a channel with a
/// live call and a channel that mentions the user. Its head counts the channels it hides,
/// and marks one with activity.
#[test]
fn a_folded_group_keeps_what_the_user_must_not_lose_and_counts_the_rest() {
    let space = Id::<Space>::mint();
    let ids: Vec<(Id<Channel>, MemberChannel)> = (0..5).map(|_| public(space)).collect();
    let mut sidebar = Sidebar::default();
    sidebar.set_member_channels(ids.iter().map(|(_, m)| *m).collect(), &[space]);
    let channels: Vec<Id<Channel>> = ids.iter().map(|(c, _)| *c).collect();
    sidebar.set_catalogue(
        space,
        None,
        Vec::new(),
        channels
            .iter()
            .enumerate()
            .map(|(i, c)| listed(*c, &format!("c{i}"), None, u32::try_from(i).unwrap()))
            .collect(),
    );
    let activity = |channel: Id<Channel>, unread: u32, mentions: u32| ChannelActivity {
        channel_id: channel,
        active: ambre_bus::Activity::Active,
        unread: Some(ambre_core::Count::<Unread>::new(unread)),
        mentions: Some(ambre_core::Count::<Mentions>::new(mentions)),
    };
    sidebar.set_activity(&[activity(channels[2], 3, 1), activity(channels[4], 5, 0)]);
    let mut calls = LiveCalls::default();
    calls.answer(
        channels[1],
        &ambre_bus::CallMembers::Live(vec![Id::<User>::mint()]),
    );
    let mut folds = Folds::default();
    let group = SidebarGroup::Category {
        space,
        category: None,
    };
    folds.toggle(group);
    let kept = Kept {
        shown: Some(channels[0]),
        calls: &calls,
    };
    let drawn = fold(sidebar.sections_in(Some(space)), &folds, kept);
    let section = &drawn[0];
    assert_eq!(section.folding, Folding::Folded);
    let shown: Vec<Id<Channel>> = section.section.entries.iter().map(|e| e.channel).collect();
    assert_eq!(
        shown,
        channels[..3],
        "the shown channel, the call and the mention"
    );
    assert_eq!(section.hidden, ambre_core::Count::<Hidden>::new(2));
    assert_eq!(
        section.mark,
        HiddenMark::Active,
        "a hidden channel has unread messages"
    );
    folds.toggle(group);
    let open = fold(sidebar.sections_in(Some(space)), &folds, kept);
    assert_eq!(open[0].section.entries.len(), 5);
    assert_eq!(open[0].hidden, ambre_core::Count::<Hidden>::ZERO);
}

/// `MURMURE-689`: a live call counts its participants, and a call with nobody seated, or
/// one the relay holds no state of, leaves the sidebar.
#[test]
fn a_live_call_shows_its_count_and_leaves_once_gone() {
    let channel = Id::<Channel>::mint();
    let mut calls = LiveCalls::default();
    let seated = vec![Id::<User>::mint(), Id::<User>::mint()];
    calls.answer(channel, &ambre_bus::CallMembers::Live(seated));
    assert_eq!(
        calls.of(channel).map(LiveCall::count),
        Some(ambre_core::Count::<Seated>::new(2))
    );
    calls.answer(channel, &ambre_bus::CallMembers::Live(Vec::new()));
    assert_eq!(calls.of(channel), None);
    calls.answer(
        channel,
        &ambre_bus::CallMembers::Live(vec![Id::<User>::mint()]),
    );
    calls.answer(channel, &ambre_bus::CallMembers::Gone);
    assert_eq!(calls.of(channel), None);
}

/// `MURMURE-717`: the tab of direct messages shows the direct messages alone, and the other
/// tabs every group. Each tab names itself.
#[test]
fn a_tab_shows_its_view_in_place_of_the_list() {
    assert!(PhoneTab::Direct.keeps(SidebarGroup::Direct));
    assert!(!PhoneTab::Direct.keeps(SidebarGroup::Private));
    assert!(PhoneTab::Channels.keeps(SidebarGroup::ToJoin));
    let labels: Vec<&str> = PhoneTab::ALL.iter().map(|t| t.label()).collect();
    assert_eq!(labels, ["Channels", "Direct messages", "Search"]);
}

/// `MURMURE-819`, `MURMURE-820`: the count reads the channels with activity, and the
/// unread view keeps them and the channel shown. It leaves out a section it empties, and
/// the whole view keeps every channel.
#[test]
fn the_unread_view_keeps_the_channels_it_counts_and_the_one_shown() {
    let entry = |activity| SidebarEntry {
        channel: Id::<Channel>::mint(),
        name: None,
        activity,
        muting: ambre_client_core::Muting::Heard,
        level: None,
        company: Company::Kept,
    };
    let counted = Activity::Count {
        messages: ambre_core::Count::<Unread>::new(3),
        mentions: ambre_core::Count::<Mentions>::ZERO,
    };
    let (read, some, count, shown, quiet) = (
        entry(Activity::None),
        entry(Activity::Some),
        entry(counted),
        entry(Activity::None),
        entry(Activity::None),
    );
    let sections = vec![
        SidebarSection {
            group: SidebarGroup::Private,
            title: None,
            entries: vec![read.clone(), some.clone(), shown.clone()],
        },
        SidebarSection {
            group: SidebarGroup::Direct,
            title: None,
            entries: vec![count.clone()],
        },
        SidebarSection {
            group: SidebarGroup::ToJoin,
            title: None,
            entries: vec![quiet],
        },
    ];
    assert_eq!(
        unread_channels(&sections),
        ambre_core::Count::<UnreadChannels>::of(2)
    );
    let narrowed = Narrowing::Unread.narrow(sections.clone(), Some(shown.channel));
    let kept: Vec<(SidebarGroup, Vec<Id<Channel>>)> = narrowed
        .iter()
        .map(|s| (s.group, s.entries.iter().map(|e| e.channel).collect()))
        .collect();
    assert_eq!(
        kept,
        [
            (SidebarGroup::Private, vec![some.channel, shown.channel]),
            (SidebarGroup::Direct, vec![count.channel]),
        ]
    );
    assert_eq!(Narrowing::Whole.narrow(sections.clone(), None), sections);
    assert_eq!(Narrowing::Whole.toggled(), Narrowing::Unread);
    assert_eq!(Narrowing::Unread.toggled().pressed(), "false");
}

/// `MURMURE-754`, `MURMURE-755`: a head shows the mark its space document holds. Else it
/// shows the initials of its name, on the colour of its identifier. A space whose joined
/// channel has activity lights its dot; a direct message lights none.
#[test]
fn a_space_head_shows_its_mark_and_a_dot_while_a_channel_of_it_has_activity() {
    let (mut sidebar, [north, south], [n_pub, _, _, _, direct, _]) = two_spaces();
    sidebar.set_catalogue(
        north,
        Some(crate::logic::fit_name("North Studio")),
        Vec::new(),
        vec![listed(n_pub, "north", None, 0)],
    );
    let mark = ambre_bus::SpaceMark {
        initials: ambre_core::Validated::<ambre_bus::SpaceInitials>::parse("ns").expect("initials"),
        colour: ambre_bus::SpaceColour::Amber,
    };
    sidebar.set_mark(north, Some(mark));
    let head = |sidebar: &Sidebar, space| {
        sidebar
            .space_heads()
            .into_iter()
            .find(|h| h.space == space)
            .expect("a head")
    };
    assert_eq!(
        head(&sidebar, north).shown_mark(),
        ShownMark {
            initials: ambre_core::Validated::<ambre_bus::SpaceInitials>::parse("NS").ok(),
            colour: ambre_bus::SpaceColour::Amber
        }
    );
    assert_eq!(
        head(&sidebar, south).shown_mark(),
        ShownMark {
            initials: None,
            colour: ambre_bus::SpaceColour::of_space(south)
        },
        "a space with no name and no mark"
    );
    sidebar.set_catalogue(
        south,
        Some(crate::logic::fit_name("Family")),
        Vec::new(),
        Vec::new(),
    );
    assert_eq!(
        head(&sidebar, south)
            .shown_mark()
            .initials
            .map(|i| i.as_str().to_owned())
            .as_deref(),
        Some("FA")
    );
    let answer = |channel_id, active| ChannelActivity {
        channel_id,
        active,
        unread: None,
        mentions: None,
    };
    sidebar.set_activity(&[answer(direct, ambre_bus::Activity::Active)]);
    assert_eq!(head(&sidebar, north).activity, SpaceActivity::Quiet);
    assert_eq!(head(&sidebar, south).activity, SpaceActivity::Quiet);
    sidebar.set_activity(&[answer(n_pub, ambre_bus::Activity::Active)]);
    assert_eq!(head(&sidebar, north).activity, SpaceActivity::Active);
    assert_eq!(head(&sidebar, south).activity, SpaceActivity::Quiet);
    sidebar.set_catalogue(north, None, Vec::new(), Vec::new());
    assert_eq!(
        head(&sidebar, north).mark,
        sidebar.space_heads()[0].mark.clone(),
        "a new catalogue keeps the mark"
    );
    assert!(head(&sidebar, north).mark.is_some());
}
