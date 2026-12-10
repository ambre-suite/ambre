use super::*;
use ambre_commands::{Home, KeyChar};
use ambre_core::{Categories, Commands, StaticKey};

const HAND_TITLE: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Hand",
    fr: "Hand",
};

const HAND_DESCRIPTION: ambre_commands::TitleWords = ambre_commands::TitleWords {
    en: "Drag to move the view",
    fr: "Drag to move the view",
};

const HAND: Command = Command {
    id: StaticKey::<Commands>::new("t.tool.hand"),
    title: HAND_TITLE,
    icon: None,
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[KeyBinding::primary(KeyChar::H)],
    category: StaticKey::<Categories>::new("tool"),
    home: Home::CreationBar,
    description: Some(HAND_DESCRIPTION),
};

#[test]
fn a_tip_reads_the_name_the_chord_and_the_description_of_its_command() {
    let tip = CommandTip::of(&HAND);
    assert_eq!(tip.title().as_str(), "Hand");
    assert_eq!(tip.chord(), HAND.chord());
    assert_eq!(
        tip.description().map(Validated::as_str),
        Some("Drag to move the view")
    );
    assert_eq!(tip.reach(), Reach::Command(HAND.id));
    let plain = Command {
        description: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        ..HAND
    };
    let tip = CommandTip::of(&plain);
    assert_eq!(tip.chord(), None);
    assert_eq!(tip.description(), None);
}

/// `CHROME-574`: a tooltip shows a two-step chord and a slash word as
/// its chip, and gives neither to `aria-keyshortcuts`.
#[test]
fn a_tip_shows_a_two_step_chord_and_a_slash_word_and_names_neither_as_a_chord() {
    let link = ambre_commands::TwoStepChord {
        first: KeyBinding::primary(KeyChar::K),
        then: KeyBinding::new(
            ambre_commands::ModifierKeys::NONE,
            ambre_commands::Key::Char(KeyChar::K),
        ),
    };
    let two_step = Command {
        trigger: ambre_commands::Trigger::TwoStep(link),
        keybindings: &[],
        ..HAND
    };
    let tip = CommandTip::of(&two_step);
    assert_eq!(tip.chord(), None, "no aria-keyshortcuts");
    assert_eq!(
        tip.chip().map(|c| c.to_string()).as_deref(),
        Some("Ctrl+K K")
    );
    let slash = Command {
        trigger: ambre_commands::Trigger::Slash(ambre_commands::words!("Table", "Tableau")),
        keybindings: &[],
        ..HAND
    };
    let tip = CommandTip::of(&slash);
    assert_eq!(tip.chord(), None, "no aria-keyshortcuts");
    assert_eq!(tip.chip().map(|c| c.to_string()).as_deref(), Some("/table"));
    assert_eq!(CommandTip::of(&HAND).chip(), HAND.chord().map(Chip::Chord));
}

#[test]
fn a_touch_held_past_the_wait_shows_the_tip_and_runs_nothing() {
    let press = Press::down(PointerKind::Touch).waited();
    assert_eq!(press, Press::Held);
    assert_eq!(press.lifted(), Press::Held);
    assert_eq!(press.lifted().click(), PressEnd::KeepTip);
}

#[test]
fn a_short_tap_runs_the_command() {
    let press = Press::down(PointerKind::Touch);
    assert_eq!(press.click(), PressEnd::Run);
    assert_eq!(press.lifted(), Press::Idle);
    assert_eq!(press.lifted().waited(), Press::Idle);
    assert_eq!(press.lifted().click(), PressEnd::Run);
}

#[test]
fn a_mouse_press_never_holds() {
    let press = Press::down(PointerKind::Hover).waited();
    assert_eq!(press, Press::Idle);
    assert_eq!(press.click(), PressEnd::Run);
}

#[test]
fn two_tips_never_share_a_number() {
    assert_ne!(next_tip(), next_tip());
}
