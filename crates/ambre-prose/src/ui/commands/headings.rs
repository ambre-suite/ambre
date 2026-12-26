//! The commands of the six heading levels, and the chord of each
//! (`PROSE-UI-587`).

use super::ids::PARAGRAPH;
use crate::message::{HeadingLevel, ParagraphKind};
use ambre_commands::{Command, Home, Key, KeyBinding, KeyChar, ModifierKeys, TitleWords, words};
use ambre_core::{Commands, Icons, StaticKey};

/// The six heading levels, the Google Docs family of chords: `Ctrl+Alt+1` to
/// `Ctrl+Alt+6` (`PROSE-UI-587`). Each makes every paragraph the selection
/// touches a heading of its level, or a body paragraph when all are one.
pub const HEADING_LEVELS: [(StaticKey<Commands>, HeadingLevel); 6] = {
    use HeadingLevel::{H1, H2, H3, H4, H5, H6};
    [
        (StaticKey::<Commands>::new("prose.paragraph.heading_1"), H1),
        (StaticKey::<Commands>::new("prose.paragraph.heading_2"), H2),
        (StaticKey::<Commands>::new("prose.paragraph.heading_3"), H3),
        (StaticKey::<Commands>::new("prose.paragraph.heading_4"), H4),
        (StaticKey::<Commands>::new("prose.paragraph.heading_5"), H5),
        (StaticKey::<Commands>::new("prose.paragraph.heading_6"), H6),
    ]
};

/// The level a heading command sets, or `None` for any other id.
#[must_use]
pub fn heading_level(id: StaticKey<Commands>) -> Option<HeadingLevel> {
    let row = HEADING_LEVELS.iter().find(|(command, _)| *command == id);
    row.map(|(_, level)| *level)
}

/// The chord that gives a paragraph the kind `kind`, as a row of a style list
/// shows it. `None` for a kind no chord sets.
#[must_use]
pub fn kind_chord(kind: ParagraphKind) -> Option<KeyBinding> {
    let ParagraphKind::Heading(level) = kind else {
        return None;
    };
    let (command, _) = HEADING_LEVELS.iter().find(|(_, set)| *set == level)?;
    ambre_commands::find(super::COMMANDS, *command)?.chord()
}

/// `Ctrl+Alt` with the digit of a level.
const fn chord(digit: KeyChar) -> KeyBinding {
    KeyBinding::new(ModifierKeys::PRIMARY_ALT, Key::Char(digit))
}

/// The row of one level in the command table.
const fn entry(
    (id, _): (StaticKey<Commands>, HeadingLevel),
    title: TitleWords,
    keybindings: &'static [KeyBinding],
) -> Command {
    Command {
        id,
        title,
        icon: Some(StaticKey::<Icons>::new("headings")),
        trigger: ambre_commands::Trigger::Chords,
        keybindings,
        category: PARAGRAPH,
        home: Home::ContextPanel,
        description: None,
    }
}

pub(super) const HEADING_1_ENTRY: Command = entry(
    HEADING_LEVELS[0],
    words!("Heading 1"),
    &[chord(KeyChar::new('1'))],
);
pub(super) const HEADING_2_ENTRY: Command = entry(
    HEADING_LEVELS[1],
    words!("Heading 2"),
    &[chord(KeyChar::new('2'))],
);
pub(super) const HEADING_3_ENTRY: Command = entry(
    HEADING_LEVELS[2],
    words!("Heading 3"),
    &[chord(KeyChar::new('3'))],
);
pub(super) const HEADING_4_ENTRY: Command = entry(
    HEADING_LEVELS[3],
    words!("Heading 4"),
    &[chord(KeyChar::new('4'))],
);
pub(super) const HEADING_5_ENTRY: Command = entry(
    HEADING_LEVELS[4],
    words!("Heading 5"),
    &[chord(KeyChar::new('5'))],
);
pub(super) const HEADING_6_ENTRY: Command = entry(
    HEADING_LEVELS[5],
    words!("Heading 6"),
    &[chord(KeyChar::new('6'))],
);
