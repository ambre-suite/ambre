use super::*;

/// A chord of Shift, another modifier and a digit reads the digit from the key: `Digit1`
/// gives `1` whatever the layout types. With Shift alone, or with no digit key, the
/// character decides.
#[test]
fn a_shifted_digit_chord_reads_the_key_and_not_the_character() {
    let one = Some(Key::Char(ambre_commands::KeyChar::new('1')));
    assert_eq!(digit_of_code("Digit1", KeyState::Held), one);
    assert_eq!(digit_of_code("Digit1", KeyState::Released), None);
    assert_eq!(digit_of_code("KeyA", KeyState::Held), None);
    assert_eq!(digit_of_code("Digit", KeyState::Held), None);
    assert_eq!(digit_of_code("Digit12", KeyState::Held), None);
}

/// `CHROME-387`: Shift alone reads the key, so `Shift+1` answers on a US keyboard, where the
/// character is `!`. Ctrl and Alt read the key too, so `Ctrl+Alt+0` answers under Option.
/// AltGr reads the character, so the `@` a French keyboard types there stays text. Ctrl and
/// Shift read the key, so `Ctrl+Shift+0` answers on that keyboard. A bare digit, or one
/// under Ctrl alone, reads the character as before.
#[test]
fn shift_or_ctrl_alt_reads_the_key_and_altgr_reads_the_character() {
    let up = KeyState::Released;
    assert_eq!(digit_by_key(ModifierKeys::SHIFT, up), KeyState::Held);
    assert_eq!(
        digit_by_key(ModifierKeys::PRIMARY.with(ModifierKeys::SHIFT), up),
        KeyState::Held
    );
    assert_eq!(digit_by_key(ModifierKeys::ALT_SHIFT, up), KeyState::Held);
    assert_eq!(digit_by_key(ModifierKeys::PRIMARY_ALT, up), KeyState::Held);
    assert_eq!(
        digit_by_key(ModifierKeys::PRIMARY_ALT, KeyState::Held),
        KeyState::Released
    );
    assert_eq!(
        digit_by_key(ModifierKeys::SHIFT, KeyState::Held),
        KeyState::Released
    );
    assert_eq!(digit_by_key(ModifierKeys::NONE, up), KeyState::Released);
    assert_eq!(digit_by_key(ModifierKeys::PRIMARY, up), KeyState::Released);
    assert_eq!(digit_by_key(ModifierKeys::ALT, up), KeyState::Released);
}
