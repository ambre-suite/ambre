use super::*;
use crate::message::DocChar;
use crate::ui::annotate::{Offered, SpellingMenu};
use ambre_core::Validated;
use ambre_core::index::{Pos, Span};

fn menu(suggestions: Offered) -> SpellingMenu {
    SpellingMenu {
        block_id: crate::logic::outcome::block_id(loro::TreeID::new(1, 0)),
        range: Span::<DocChar>::new(Pos::<DocChar>::new(0), Pos::<DocChar>::new(5)),
        suggestions,
    }
}

fn word(text: &str) -> Validated<ambre_convert::spelling::SpellWord> {
    Validated::parse(text).expect("a word")
}

const TAIL: [SpellingRow; 3] = [
    SpellingRow::Verb(SPELL_IGNORE_ALL),
    SpellingRow::Verb(SPELL_ADD),
    SpellingRow::Separator,
];

/// `PROSE-UI-449`, `CHROME-651`: over a misspelled word the group lists its
/// suggestions, best first and five at most. Ignore all and Add to
/// dictionary follow, then the separator before the clipboard.
#[test]
fn the_spelling_group_heads_the_menu_over_a_misspelled_word() {
    let found: Vec<_> = ["a", "b", "c", "d", "e"].into_iter().map(word).collect();
    let rows = spelling_rows(&menu(Offered::Ready(found.clone())));
    let mut expected: Vec<SpellingRow> = SPELL_PICKS
        .iter()
        .zip(found)
        .map(|(id, word)| SpellingRow::Suggestion(*id, word))
        .collect();
    expected.extend(TAIL);
    assert_eq!(rows, expected);
    // Each row of the group is described, homed in the context menu, and
    // out of the palette's table.
    for id in SPELL_PICKS
        .iter()
        .chain(&[SPELL_WAITING, SPELL_NONE, SPELL_IGNORE_ALL, SPELL_ADD])
    {
        let command = ambre_commands::find(SPELLING_COMMANDS, *id).expect("described");
        assert_eq!(command.home, Home::ContextMenu);
        assert!(ambre_commands::find(crate::ui::commands::COMMANDS, *id).is_none());
    }
    assert!(ambre_commands::table_defects(SPELLING_COMMANDS).is_empty());
}

/// `PROSE-UI-450`: until the answer, one disabled row stands where the first
/// suggestion lands, so the rows from the first down keep their place. With
/// no suggestion, one disabled row says so.
#[test]
fn the_spelling_group_shows_its_wait_then_its_answer_in_place() {
    let waiting = spelling_rows(&menu(Offered::Waiting));
    assert_eq!(waiting[0], SpellingRow::Disabled(SPELL_WAITING));
    assert_eq!(waiting[1..], TAIL);
    let answered = spelling_rows(&menu(Offered::Ready(vec![word("maison")])));
    assert_eq!(
        answered[0],
        SpellingRow::Suggestion(SPELL_PICKS[0], word("maison"))
    );
    assert_eq!(answered[1..], TAIL);
    let none = spelling_rows(&menu(Offered::Ready(Vec::new())));
    assert_eq!(none[0], SpellingRow::Disabled(SPELL_NONE));
    assert_eq!(none[1..], TAIL);
}

/// `PROSE-UI-451`: each row names its pick, and the disabled rows none.
#[test]
fn each_row_names_its_pick() {
    assert_eq!(
        SpellingPick::of(SPELL_IGNORE_ALL),
        Some(SpellingPick::IgnoreAll)
    );
    assert_eq!(
        SpellingPick::of(SPELL_ADD),
        Some(SpellingPick::AddToDictionary)
    );
    for (at, id) in SPELL_PICKS.iter().enumerate() {
        assert_eq!(
            SpellingPick::of(*id),
            Some(SpellingPick::Suggestion(Pos::from_usize(at)))
        );
    }
    assert_eq!(SpellingPick::of(SPELL_WAITING), None);
    assert_eq!(SpellingPick::of(SPELL_NONE), None);
    assert_eq!(SpellingPick::of(crate::ui::commands::COPY), None);
}
