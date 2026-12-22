use super::*;

fn user(n: u8) -> Id<User> {
    Id::from_bytes([n; 16])
}

// --- PUSH-001 ---

/// A channel past the threshold starts at mentions, and one at it or below
/// starts at all (`PUSH-001`).
#[test]
fn a_channel_past_the_threshold_defaults_to_mentions_and_a_smaller_one_to_all() {
    assert_eq!(
        NotifyLevel::default_for(Count::new(31)),
        NotifyLevel::Mentions
    );
    assert_eq!(NotifyLevel::default_for(Count::new(30)), NotifyLevel::All);
    assert_eq!(NotifyLevel::default_for(Count::new(2)), NotifyLevel::All);
}

// --- PUSH-014 ---

/// All wakes on every message, mentions on a route that names the member or
/// the channel, and off on none (`PUSH-014`).
#[test]
fn each_level_wakes_a_member_on_the_routes_it_admits() {
    let bob = user(2);
    let named = PushRoute::Members(vec![bob]);
    let other = PushRoute::Members(vec![user(3)]);
    assert!(NotifyLevel::All.wakes(&bob, None));
    assert!(!NotifyLevel::Mentions.wakes(&bob, None));
    assert!(NotifyLevel::Mentions.wakes(&bob, Some(&named)));
    assert!(!NotifyLevel::Mentions.wakes(&bob, Some(&other)));
    assert!(NotifyLevel::Mentions.wakes(&bob, Some(&PushRoute::Channel)));
    assert!(!NotifyLevel::Nothing.wakes(&bob, Some(&PushRoute::Channel)));
}

// --- PUSH-002 ---

/// A route names each member once, keeps the cap, and an `@channel` names
/// the channel alone (`PUSH-002`).
#[test]
fn a_route_names_each_member_once_up_to_the_cap_and_the_channel_alone() {
    assert_eq!(PushRoute::of([], ChannelMention::Unnamed), None);
    assert_eq!(
        PushRoute::of([user(1), user(1), user(2)], ChannelMention::Unnamed),
        Some(PushRoute::Members(vec![user(1), user(2)]))
    );
    assert_eq!(
        PushRoute::of([user(1)], ChannelMention::Named),
        Some(PushRoute::Channel)
    );
    let many = (0..=u8::try_from(ROUTE_NAMED_MAX).unwrap_or(u8::MAX)).map(user);
    let Some(PushRoute::Members(named)) = PushRoute::of(many, ChannelMention::Unnamed) else {
        panic!("a route of many members names members");
    };
    assert_eq!(named.len(), ROUTE_NAMED_MAX);
    let long = PushRoute::Members((0..70).map(user).collect()).bounded();
    assert_eq!(long, PushRoute::Members((0..64).map(user).collect()));
}

/// Each level reads back the word it stores.
#[test]
fn a_level_reads_back_its_stored_word() {
    for level in [
        NotifyLevel::All,
        NotifyLevel::Mentions,
        NotifyLevel::Nothing,
    ] {
        assert_eq!(NotifyLevel::parse(level.as_str()), Some(level));
    }
    assert_eq!(NotifyLevel::parse("loud"), None);
}
