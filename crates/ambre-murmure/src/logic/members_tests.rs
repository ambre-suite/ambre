use super::*;

/// The debug form of a roster counts its members, and names none.
#[test]
fn a_roster_debugs_its_member_count_alone() {
    let mut roster = Roster::new(None);
    let name =
        ambre_core::Validated::<ambre_core::DisplayName>::parse("Secretary").expect("a name");
    roster.set_members([(Id::<User>::mint(), name)]);
    let shown = format!("{roster:?}");
    assert!(!shown.contains("Secretary"), "{shown}");
    assert!(shown.contains("members: 1"), "{shown}");
}

const T0: Instant<Authored> = Instant::<Authored>::new(1_700_000_000_000);

fn at(offset: u64) -> Instant<Authored> {
    Instant::<Authored>::new(T0.get() + offset)
}

fn names(view: &[MemberView]) -> Vec<&str> {
    view.iter().map(|m| m.display_name.as_str()).collect()
}

fn roster(members: &[(Id<User>, &str)]) -> Roster {
    let mut roster = Roster::new(None);
    roster.set_members(members.iter().map(|(id, name)| {
        (
            *id,
            ambre_core::Validated::<ambre_core::DisplayName>::parse(*name).unwrap(),
        )
    }));
    roster.tick(T0);
    roster
}

/// The list holds the relay's rows and no one else: a sample from a user
/// outside them adds no one (`MURMURE-440`).
#[test]
fn the_list_holds_the_member_rows_and_no_one_else() {
    let (alice, bob, mallory) = (Id::<User>::mint(), Id::<User>::mint(), Id::<User>::mint());
    let mut roster = roster(&[(alice, "Alice"), (bob, "Bob")]);
    roster.heard(mallory);
    let view = roster.view();
    assert_eq!(view.len(), 2);
    assert!(view.iter().all(|m| m.user_id != mallory));
}

/// A sample turns its member online, and the expiry passed with no sample
/// turns them offline again (`MURMURE-445`).
#[test]
fn a_member_turns_offline_once_no_sample_refreshes_them_within_the_expiry() {
    let bob = Id::<User>::mint();
    let mut roster = roster(&[(bob, "Bob")]);
    assert_eq!(roster.presence(bob), Presence::Offline);
    assert!(roster.heard(bob), "Bob was offline");
    assert_eq!(roster.presence(bob), Presence::Online);
    assert!(
        !roster.tick(at(PRESENCE_EXPIRY.get())),
        "still within the expiry"
    );
    assert_eq!(roster.presence(bob), Presence::Online);
    assert!(roster.tick(at(PRESENCE_EXPIRY.get() + 1)));
    assert_eq!(roster.presence(bob), Presence::Offline);
}

/// A sample refreshed each period keeps its member online across many
/// periods, even when every sample lands just before the next tick.
#[test]
fn a_member_refreshed_each_period_stays_online() {
    let bob = Id::<User>::mint();
    let mut roster = roster(&[(bob, "Bob")]);
    for period in 1..10 {
        roster.heard(bob);
        roster.tick(at(period * REFRESH_PERIOD.get()));
        assert_eq!(roster.presence(bob), Presence::Online, "period {period}");
    }
}

/// A sample heard before the first tick is dated by that tick, not by the
/// epoch, so it does not expire at once.
#[test]
fn a_sample_before_the_first_tick_is_dated_by_it() {
    let bob = Id::<User>::mint();
    let mut roster = Roster::new(None);
    roster.set_members([(
        bob,
        ambre_core::Validated::<ambre_core::DisplayName>::parse("Bob").unwrap(),
    )]);
    roster.heard(bob);
    assert!(!roster.tick(T0));
    assert_eq!(roster.presence(bob), Presence::Online);
}

/// The relay's word that a member left turns them offline at once. This
/// user stays online while the space is open.
#[test]
fn a_departure_turns_its_member_offline_and_this_user_stays_online() {
    let (me, bob) = (Id::<User>::mint(), Id::<User>::mint());
    let mut roster = roster(&[(me, "Me"), (bob, "Bob")]);
    roster.set_me(me);
    roster.heard(bob);
    assert!(roster.left(bob));
    assert_eq!(roster.presence(bob), Presence::Offline);
    assert!(!roster.left(me));
    assert_eq!(roster.presence(me), Presence::Online);
}

/// Only a new member answers true, so a client answers a newcomer once
/// and two clients never answer each other forever.
#[test]
fn only_the_first_sample_of_a_member_reads_as_new() {
    let bob = Id::<User>::mint();
    let mut roster = roster(&[(bob, "Bob")]);
    assert!(roster.heard(bob));
    assert!(!roster.heard(bob));
}

/// The online members come first, then the others, each group by display
/// name, whatever the case (`MURMURE-450`).
#[test]
fn the_list_shows_the_online_members_first_each_group_by_name() {
    let ids: Vec<Id<User>> = (0..4).map(|_| Id::<User>::mint()).collect();
    let mut roster = roster(&[
        (ids[0], "dora"),
        (ids[1], "Carl"),
        (ids[2], "bea"),
        (ids[3], "Abel"),
    ]);
    roster.heard(ids[0]);
    roster.heard(ids[1]);
    assert_eq!(names(&roster.view()), ["Carl", "dora", "Abel", "bea"]);
    let view = roster.view();
    assert!(view[..2].iter().all(|m| m.presence == Presence::Online));
    assert!(view[2..].iter().all(|m| m.presence == Presence::Offline));
}

/// The sample holds its tag and the state alone: no channel, no name, no
/// identifier (`MURMURE-446`). It decodes, and nothing else does.
#[test]
fn the_sample_holds_the_state_alone() {
    let sample = presence_sample();
    assert_eq!(
        sample.len(),
        ambre_core::Count::<ambre_core::Octets>::new(2)
    );
    assert!(is_presence_sample(&sample));
    let sample_of =
        |bytes: &[u8]| ambre_core::Payload::<ambre_core::EphemeralBytes>::new(bytes.to_vec());
    assert!(!is_presence_sample(&sample_of(&[])));
    let (tag, online) = (SampleTag::Presence.byte(), SampleState::Online.byte());
    assert!(!is_presence_sample(&sample_of(&[tag])));
    assert!(!is_presence_sample(&sample_of(&[tag, online, 0])));
    assert!(!is_presence_sample(&sample_of(&[0, online])));
}

/// The sample keeps the bytes every earlier build sent: the tag `0x50`,
/// then the state `1`. A peer on another build reads it so.
#[test]
fn the_sample_keeps_its_bytes() {
    assert_eq!(presence_sample(), [0x50, 1]);
    let earlier = ambre_core::Payload::<ambre_core::EphemeralBytes>::new(vec![0x50, 1]);
    assert!(is_presence_sample(&earlier));
}

/// The filter keeps the members whose name holds what the user types,
/// whatever the case, in the order of the list (`MURMURE-453`).
#[test]
fn the_filter_keeps_the_members_whose_name_matches() {
    let roster = roster(&[
        (Id::<User>::mint(), "Bob"),
        (Id::<User>::mint(), "Alice"),
        (Id::<User>::mint(), "Jacob"),
    ]);
    let view = roster.view();
    let found: Vec<&str> = find_members(&view, " OB ")
        .iter()
        .map(|m| m.display_name.as_str())
        .collect();
    assert_eq!(found, ["Bob", "Jacob"]);
    assert_eq!(find_members(&view, "").len(), 3);
    assert!(find_members(&view, "zed").is_empty());
}
