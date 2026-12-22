//! The rows of the spelling group the page menu shows over a misspelled word
//! (`4-Prose/features/ambre-spec-prose-spell-check.md`, `PROSE-UI-464`).
//!
//! They live in a table of their own, apart from `COMMANDS`. Each acts on
//! the word under the pointer, so the palette, which has no pointer, lists
//! none of them.

use ambre_commands::{Command, Home, TitleWords};
use ambre_core::{Categories, Commands, StaticKey};

/// Correcting the spelling of the word under the pointer.
const SPELLING: StaticKey<Categories> = StaticKey::<Categories>::new("spelling");

/// The five rows of the suggestions, best first (`PROSE-FEAT-105`).
pub const SPELL_PICKS: [StaticKey<Commands>; 5] = [
    StaticKey::<Commands>::new("prose.spelling.pick.1"),
    StaticKey::<Commands>::new("prose.spelling.pick.2"),
    StaticKey::<Commands>::new("prose.spelling.pick.3"),
    StaticKey::<Commands>::new("prose.spelling.pick.4"),
    StaticKey::<Commands>::new("prose.spelling.pick.5"),
];
/// The disabled row that stands for the suggestions until they answer
/// (`PROSE-UI-465`).
pub const SPELL_WAITING: StaticKey<Commands> = StaticKey::<Commands>::new("prose.spelling.waiting");
/// The disabled row of a word the dictionary has no suggestion for.
pub const SPELL_NONE: StaticKey<Commands> = StaticKey::<Commands>::new("prose.spelling.none");
/// Stop underlining the word in this document, for the session
/// (`PROSE-FEAT-334`).
pub const SPELL_IGNORE_ALL: StaticKey<Commands> =
    StaticKey::<Commands>::new("prose.spelling.ignore_all");
/// Add the word to the reader's personal dictionary (`PROSE-FEAT-043`).
pub const SPELL_ADD: StaticKey<Commands> = StaticKey::<Commands>::new("prose.spelling.add");

/// One row of the spelling table, homed in the context menu.
const fn row(id: StaticKey<Commands>, title: TitleWords) -> Command {
    Command {
        id,
        title,
        icon: None,
        trigger: ambre_commands::Trigger::Chords,
        keybindings: &[],
        category: SPELLING,
        home: Home::ContextMenu,
        description: None,
    }
}

/// The title of a suggestion row, which the menu replaces by the word.
const PICK_TITLE: TitleWords = TitleWords {
    en: "Suggestion",
    fr: "Suggestion",
};

/// The spelling rows the page menu draws.
pub const SPELLING_COMMANDS: &[Command] = &[
    row(SPELL_PICKS[0], PICK_TITLE),
    row(SPELL_PICKS[1], PICK_TITLE),
    row(SPELL_PICKS[2], PICK_TITLE),
    row(SPELL_PICKS[3], PICK_TITLE),
    row(SPELL_PICKS[4], PICK_TITLE),
    row(
        SPELL_WAITING,
        TitleWords {
            en: "Looking for suggestions...",
            fr: "Recherche de suggestions...",
        },
    ),
    row(
        SPELL_NONE,
        TitleWords {
            en: "No suggestions",
            fr: "Aucune suggestion",
        },
    ),
    row(
        SPELL_IGNORE_ALL,
        TitleWords {
            en: "Ignore all",
            fr: "Tout ignorer",
        },
    ),
    row(
        SPELL_ADD,
        TitleWords {
            en: "Add to dictionary",
            fr: "Ajouter au dictionnaire",
        },
    ),
];

/// The place of a suggestion in the list the module answered, best first.
#[derive(Debug, PartialEq, Eq)]
pub enum SuggestionRow {}

impl ambre_core::index::Axis for SuggestionRow {
    const NAME: StaticKey<ambre_core::DebugNames> = StaticKey::new("SuggestionRow");
}

/// What a row of the spelling group asks of the view (`PROSE-UI-466`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpellingPick {
    /// The suggestion at this place in the list, best first.
    Suggestion(ambre_core::index::Pos<SuggestionRow>),
    /// Ignore all.
    IgnoreAll,
    /// Add to dictionary.
    AddToDictionary,
}

impl SpellingPick {
    /// The pick a row's command names, `None` for any other command and for
    /// the two disabled rows.
    #[must_use]
    pub fn of(id: StaticKey<Commands>) -> Option<Self> {
        if id == SPELL_IGNORE_ALL {
            return Some(Self::IgnoreAll);
        }
        if id == SPELL_ADD {
            return Some(Self::AddToDictionary);
        }
        SPELL_PICKS
            .iter()
            .position(|pick| *pick == id)
            .map(|at| Self::Suggestion(ambre_core::index::Pos::from_usize(at)))
    }
}

/// One row of the spelling group, before the chrome draws it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpellingRow {
    /// A suggestion: the row runs `0` and reads the word, in bold.
    Suggestion(
        StaticKey<Commands>,
        ambre_core::Validated<ambre_convert::spelling::SpellWord>,
    ),
    /// A row that shows and runs nothing: the wait, or no suggestion.
    Disabled(StaticKey<Commands>),
    /// Ignore all or Add to dictionary.
    Verb(StaticKey<Commands>),
    /// The divider before the clipboard.
    Separator,
}

/// The rows of the spelling group of the word `menu` names. The
/// suggestions come first, or one disabled row while they load or when there
/// is none. Ignore all and Add to dictionary follow, then a separator
/// (`PROSE-UI-464`, `PROSE-UI-465`). The wait row stands where the first
/// suggestion lands.
#[must_use]
pub fn spelling_rows(menu: &crate::ui::annotate::SpellingMenu) -> Vec<SpellingRow> {
    use crate::ui::annotate::Offered;
    let mut rows: Vec<SpellingRow> = match &menu.suggestions {
        Offered::Waiting => vec![SpellingRow::Disabled(SPELL_WAITING)],
        Offered::Ready(found) if found.is_empty() => vec![SpellingRow::Disabled(SPELL_NONE)],
        Offered::Ready(found) => SPELL_PICKS
            .iter()
            .zip(found)
            .map(|(id, word)| SpellingRow::Suggestion(*id, word.clone()))
            .collect(),
    };
    rows.extend([
        SpellingRow::Verb(SPELL_IGNORE_ALL),
        SpellingRow::Verb(SPELL_ADD),
        SpellingRow::Separator,
    ]);
    rows
}

/// The unit tests of the spelling rows.
#[cfg(test)]
#[path = "spelling_tests.rs"]
mod tests;
