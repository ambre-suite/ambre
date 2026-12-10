use super::*;
use ambre_commands::{KeyChar, ModifierKeys};

/// A key cap separates each modifier from the key by a space, and keeps a
/// key that is itself a sign (`CHROME-265`).
#[test]
fn a_key_cap_spaces_the_modifiers_from_the_key() {
    assert_eq!(
        spaced_chord(KeyBinding::primary(KeyChar::new('k'))),
        "Ctrl K"
    );
    let both = KeyBinding {
        mods: ModifierKeys::PRIMARY_SHIFT,
        key: ambre_commands::Key::Char(KeyChar::new('+')),
    };
    assert_eq!(spaced_chord(both), "Ctrl Shift +");
}
