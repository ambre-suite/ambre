use super::*;
use crate::settings::catalogue::ALL;

/// `SYNC-424`: each pin takes a key of its own under a frozen prefix, which
/// no static key starts with, and reads back.
#[test]
fn a_pin_takes_its_own_key_under_a_frozen_prefix() {
    assert_eq!(
        (INVITER_SECTION.word(), INVITER_PREFIX.as_str()),
        ("shell", "inviter.")
    );
    for entry in ALL {
        assert!(
            entry.section.word() != INVITER_SECTION.word()
                || !entry.key.as_str().starts_with(INVITER_PREFIX.as_str()),
            "{entry:?}"
        );
    }
    let (one, two) = (Id::<Document>::mint(), Id::<Document>::mint());
    assert_ne!(key_of(one), key_of(two));
    assert_eq!(document_of(&key_of(one)), Some(one));
    assert_eq!(document_of("theme"), None);
    let pin = FixedBytes::<InviterPin>::from_array([7; 32]);
    assert_eq!(pin_of(&word_of(&pin)), Some(pin));
    assert_eq!(pin_of(&SettingWord::new("no pin")), None);
}
