use super::*;
use ambre_commands::{FunctionKey, KeyChar};
use ambre_core::Flag as _;

const ITEMS: [char; 4] = ['c', 'p', 'c', 'd'];

/// The arrows and Tab move and wrap at both ends.
#[test]
fn the_arrows_and_tab_move_and_wrap() {
    assert_eq!(
        menu_key(Key::ArrowDown, ModifierKeys::NONE, Pos::new(0), &ITEMS),
        MenuKey::Focus(Pos::new(1))
    );
    assert_eq!(
        menu_key(Key::ArrowDown, ModifierKeys::NONE, Pos::new(3), &ITEMS),
        MenuKey::Focus(Pos::new(0))
    );
    assert_eq!(
        menu_key(Key::ArrowUp, ModifierKeys::NONE, Pos::new(0), &ITEMS),
        MenuKey::Focus(Pos::new(3))
    );
    assert_eq!(
        menu_key(Key::Tab, ModifierKeys::NONE, Pos::new(1), &ITEMS),
        MenuKey::Focus(Pos::new(2))
    );
    assert_eq!(
        menu_key(Key::Tab, ModifierKeys::SHIFT, Pos::new(0), &ITEMS),
        MenuKey::Focus(Pos::new(3))
    );
}

/// A toggle flips a closed control open and an open one closed.
#[test]
fn a_toggle_flips_the_openness() {
    assert_eq!(Openness::Closed.toggled(), Openness::Open);
    assert_eq!(Openness::Open.toggled(), Openness::Closed);
}

/// Home and End jump to an end.
#[test]
fn home_and_end_jump_to_an_end() {
    assert_eq!(
        menu_key(Key::Home, ModifierKeys::NONE, Pos::new(2), &ITEMS),
        MenuKey::Focus(Pos::new(0))
    );
    assert_eq!(
        menu_key(Key::End, ModifierKeys::NONE, Pos::new(0), &ITEMS),
        MenuKey::Focus(Pos::new(3))
    );
}

/// A letter jumps to the next item it starts, wrapping, and in either case.
#[test]
fn a_letter_jumps_to_the_next_item_it_starts() {
    assert_eq!(
        menu_key(
            Key::Char(KeyChar::C),
            ModifierKeys::NONE,
            Pos::new(0),
            &ITEMS
        ),
        MenuKey::Focus(Pos::new(2))
    );
    assert_eq!(
        menu_key(
            Key::Char(KeyChar::new('C')),
            ModifierKeys::NONE,
            Pos::new(2),
            &ITEMS
        ),
        MenuKey::Focus(Pos::new(0))
    );
    assert_eq!(
        menu_key(
            Key::Char(KeyChar::D),
            ModifierKeys::NONE,
            Pos::new(0),
            &ITEMS
        ),
        MenuKey::Focus(Pos::new(3))
    );
    assert_eq!(
        menu_key(
            Key::Char(KeyChar::Z),
            ModifierKeys::NONE,
            Pos::new(0),
            &ITEMS
        ),
        MenuKey::Pass
    );
}

/// Enter and Space choose the focused item, and Escape dismisses.
#[test]
fn enter_and_space_choose_and_escape_dismisses() {
    assert_eq!(
        menu_key(Key::Enter, ModifierKeys::NONE, Pos::new(1), &ITEMS),
        MenuKey::Choose(Pos::new(1))
    );
    assert_eq!(
        menu_key(Key::Space, ModifierKeys::NONE, Pos::new(2), &ITEMS),
        MenuKey::Choose(Pos::new(2))
    );
    assert_eq!(
        menu_key(Key::Escape, ModifierKeys::NONE, Pos::new(1), &ITEMS),
        MenuKey::Dismiss
    );
    assert_eq!(
        menu_key(
            Key::F(FunctionKey::F1),
            ModifierKeys::NONE,
            Pos::new(1),
            &ITEMS
        ),
        MenuKey::Pass
    );
}

/// An empty menu can still be dismissed, and moves nowhere.
#[test]
fn an_empty_menu_can_only_be_dismissed() {
    assert_eq!(
        menu_key(Key::Escape, ModifierKeys::NONE, Pos::ZERO, &[]),
        MenuKey::Dismiss
    );
    assert_eq!(
        menu_key(Key::ArrowDown, ModifierKeys::NONE, Pos::ZERO, &[]),
        MenuKey::Pass
    );
}

/// A two-state attribute says false rather than vanishing.
#[test]
fn a_two_state_attribute_always_has_a_value() {
    assert_eq!(Openness::Open.aria(), "true");
    assert_eq!(Openness::Closed.aria(), "false");
    assert_eq!(Selected::On.aria(), "true");
    assert_eq!(Selected::Off.aria(), "false");
    assert_eq!(Checked::On.aria(), "true");
    assert_eq!(Checked::Off.aria(), "false");
    assert_eq!(crate::Pressed::On.aria(), "true");
    assert_eq!(crate::Pressed::Off.aria(), "false");
    // Each flag reads back as itself through its stored `bool`, and a
    // toggle's `bool` reads as the pressed state of the same name.
    for flag in [Openness::Open, Openness::Closed] {
        assert_eq!(Openness::from_bool(flag.as_bool()), flag);
    }
    for flag in [Selected::On, Selected::Off] {
        assert_eq!(Selected::from_bool(flag.as_bool()), flag);
    }
    for flag in [Checked::On, Checked::Off] {
        assert_eq!(Checked::from_bool(flag.as_bool()), flag);
    }
    assert_eq!(
        crate::Pressed::from_bool(Checked::On.as_bool()),
        crate::Pressed::On
    );
    assert_eq!(
        crate::Pressed::from_bool(Checked::Off.as_bool()),
        crate::Pressed::Off
    );
}
