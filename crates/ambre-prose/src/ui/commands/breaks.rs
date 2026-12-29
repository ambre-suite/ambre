//! The two breaks a user sets at the caret: their ids, their words and their
//! menu (`features/ambre-spec-prose-sections.md section 4`).

use ambre_commands::{Command, Home, KeyBinding};
use ambre_core::{Commands, Icons, StaticKey};

use super::ids::INSERT;

/// Set a page break at the caret, the text after it on a new page
/// (`PROSE-UI-770`).
pub const INSERT_PAGE_BREAK: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.insert.page_break");
/// Set a section break at the caret, the text after it in a new section
/// (`PROSE-UI-770`).
pub const INSERT_SECTION_BREAK: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.insert.section_break");
/// The members of the break menu of the creation bar, in its order.
pub const BREAK_MENU: [StaticKey<Commands>; 2] = [INSERT_PAGE_BREAK, INSERT_SECTION_BREAK];

/// The break a command sets at the caret, or `None` for any other id.
#[must_use]
pub fn break_kind(id: StaticKey<Commands>) -> Option<crate::message::BreakKind> {
    match id {
        INSERT_PAGE_BREAK => Some(crate::message::BreakKind::Page),
        INSERT_SECTION_BREAK => Some(crate::message::BreakKind::Section),
        _ => None,
    }
}

/// The label of the page break, in the slash menu and in the break menu.
pub const PAGE_BREAK_ITEM: ambre_commands::TitleWords = ambre_commands::words!("Page break");

/// The label of the section break, in the slash menu and in the break menu.
pub const SECTION_BREAK_ITEM: ambre_commands::TitleWords = ambre_commands::words!("Section break");

/// The page break, which answers the chord other editors give it.
pub(super) const PAGE_BREAK_ENTRY: Command = Command {
    id: INSERT_PAGE_BREAK,
    title: PAGE_BREAK_ITEM,
    icon: Some(StaticKey::<Icons>::new("page-break")),
    trigger: ambre_commands::Trigger::Chords,
    keybindings: &[KeyBinding::new(
        ambre_commands::ModifierKeys::PRIMARY,
        ambre_commands::Key::Enter,
    )],
    category: INSERT,
    home: Home::CreationBar,
    description: None,
};

/// The section break.
pub(super) const SECTION_BREAK_ENTRY: Command = Command {
    id: INSERT_SECTION_BREAK,
    title: SECTION_BREAK_ITEM,
    icon: Some(StaticKey::<Icons>::new("section-break")),
    trigger: ambre_commands::Trigger::Slash(SECTION_BREAK_ITEM),
    keybindings: &[],
    category: INSERT,
    home: Home::CreationBar,
    description: None,
};
