//! The commands of the case of the letters
//! (`features/ambre-spec-prose-letter-case.md section 4`).

use super::ids::FORMAT;
use crate::message::{CaseStep, LetterCase};
use ambre_commands::{
    Command, FunctionKey, Home, Key, KeyBinding, ModifierKeys, TitleWords, Trigger, words,
};
use ambre_core::{Commands, Icons, StaticKey};

/// The four cases of the letters selected, or of the word around the caret
/// (`PROSE-UI-727`).
pub const SENTENCE_CASE: StaticKey<Commands> = StaticKey::<Commands>::new("prose.case.sentence");
pub const LOWER_CASE: StaticKey<Commands> = StaticKey::<Commands>::new("prose.case.lower");
pub const UPPER_CASE: StaticKey<Commands> = StaticKey::<Commands>::new("prose.case.upper");
pub const CAPITAL_PER_WORD: StaticKey<Commands> = StaticKey::<Commands>::new("prose.case.words");
/// From one case to the next (`PROSE-UI-728`).
pub const CHANGE_CASE: StaticKey<Commands> = StaticKey::<Commands>::new("prose.case.next");

/// The entries of the case menu, in the mockup's order.
pub const CASE_MENU: [StaticKey<Commands>; 4] =
    [SENTENCE_CASE, LOWER_CASE, UPPER_CASE, CAPITAL_PER_WORD];

/// The case a command gives the letters. `None` for any other command.
#[must_use]
pub fn case_step(id: StaticKey<Commands>) -> Option<CaseStep> {
    if id == CHANGE_CASE {
        return Some(CaseStep::Next);
    }
    let mut cases = CASE_MENU.into_iter().zip(LetterCase::ALL);
    cases.find_map(|(command, case)| (command == id).then_some(CaseStep::To(case)))
}

/// The row of a case in the command table.
const fn entry(
    id: StaticKey<Commands>,
    title: TitleWords,
    icon: Option<StaticKey<Icons>>,
    keybindings: &'static [KeyBinding],
) -> Command {
    Command {
        id,
        title,
        icon,
        trigger: Trigger::Chords,
        keybindings,
        category: FORMAT,
        home: Home::ContextPanel,
        description: None,
    }
}

pub(super) const SENTENCE_CASE_ENTRY: Command =
    entry(SENTENCE_CASE, words!("Sentence case"), None, &[]);
pub(super) const LOWER_CASE_ENTRY: Command = entry(LOWER_CASE, words!("lower case"), None, &[]);
pub(super) const UPPER_CASE_ENTRY: Command = entry(UPPER_CASE, words!("UPPER CASE"), None, &[]);
pub(super) const CAPITAL_PER_WORD_ENTRY: Command =
    entry(CAPITAL_PER_WORD, words!("Capital Per Word"), None, &[]);
pub(super) const CHANGE_CASE_ENTRY: Command = entry(
    CHANGE_CASE,
    words!("Change case"),
    Some(StaticKey::<Icons>::new("letter-case")),
    &[KeyBinding::new(
        ModifierKeys::SHIFT,
        Key::F(FunctionKey::F3),
    )],
);
