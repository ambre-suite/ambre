use super::catalogue::{CHANNEL_LEVEL, CHANNEL_VISIBILITY};
use super::*;
use crate::settings::catalogue::ALL;

/// The frozen register of the channel families (`SETTINGS-020`). A prefix
/// renamed or moved fails here: a new meaning takes a new prefix.
const FROZEN: [(&str, &str); 2] = [("murmure", "notify."), ("murmure", "visibility.")];

#[test]
fn each_channel_entry_takes_its_own_key_under_a_frozen_prefix() {
    let live = [
        (
            CHANNEL_LEVEL.section().word(),
            CHANNEL_LEVEL.prefix().as_str(),
        ),
        (
            CHANNEL_VISIBILITY.section().word(),
            CHANNEL_VISIBILITY.prefix().as_str(),
        ),
    ];
    assert_eq!(live, FROZEN);
    // No static key of the section starts with a prefix. So an entry of a
    // family never reads as a static setting (`SETTINGS-003`).
    for entry in ALL {
        for (section, prefix) in FROZEN {
            assert!(
                entry.section.word() != section || !entry.key.as_str().starts_with(prefix),
                "{entry:?} falls under {prefix}"
            );
        }
    }
    let (one, two) = (Id::<Channel>::mint(), Id::<Channel>::mint());
    assert_ne!(CHANNEL_LEVEL.key(one), CHANNEL_LEVEL.key(two));
    assert_ne!(
        CHANNEL_LEVEL.key(one).as_str(),
        CHANNEL_VISIBILITY.key(one).as_str()
    );
    assert_eq!(
        CHANNEL_LEVEL.channel_of(CHANNEL_LEVEL.key(one).as_str()),
        Some(one)
    );
    assert_eq!(
        CHANNEL_LEVEL.channel_of(CHANNEL_VISIBILITY.key(one).as_str()),
        None
    );
    assert_eq!(CHANNEL_LEVEL.channel_of("notify.not-a-channel"), None);
}

#[test]
fn every_channel_value_round_trips_and_an_unknown_word_reads_as_unset() {
    for level in [
        NotifyLevel::All,
        NotifyLevel::Mentions,
        NotifyLevel::Nothing,
    ] {
        assert_eq!(NotifyLevel::from_word(&level.to_word()), Some(level));
    }
    for visibility in [ChannelVisibility::Shown, ChannelVisibility::Hidden] {
        assert_eq!(
            ChannelVisibility::from_word(&visibility.to_word()),
            Some(visibility)
        );
    }
    assert_eq!(NotifyLevel::from_word(&SettingWord::new("loud")), None);
    assert_eq!(
        ChannelVisibility::from_word(&SettingWord::new("faded")),
        None
    );
}

#[test]
fn a_mute_is_a_level_the_user_set_and_a_hide_is_a_visibility() {
    let (busy, quiet) = (Id::<Channel>::mint(), Id::<Channel>::mint());
    let mut prefs = ChannelPrefs::default();
    assert_eq!(prefs.level(busy), None, "unset until the user sets it");
    assert_eq!(prefs.muting(busy), Muting::Heard);
    assert_eq!(prefs.visibility(busy), ChannelVisibility::Shown);
    prefs.set_level(busy, NotifyLevel::Mentions);
    assert_eq!(prefs.muting(busy), Muting::Muted);
    assert_eq!(prefs.muting(quiet), Muting::Heard, "one channel alone");
    prefs.set_level(busy, NotifyLevel::Nothing);
    assert_eq!(prefs.muting(busy), Muting::Muted);
    prefs.set_level(busy, NotifyLevel::All);
    assert_eq!(prefs.muting(busy), Muting::Heard);
    prefs.set_visibility(quiet, ChannelVisibility::Hidden);
    assert_eq!(prefs.visibility(quiet), ChannelVisibility::Hidden);
    assert_eq!(prefs.visibility(busy), ChannelVisibility::Shown);
    prefs.set_visibility(quiet, ChannelVisibility::Shown);
    assert_eq!(prefs.visibility(quiet), ChannelVisibility::Shown);
}
