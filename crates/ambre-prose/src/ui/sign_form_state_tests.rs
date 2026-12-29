use ambre_client_core::{LastSigns, Sign};
use ambre_core::index::{Len, Pos};

use super::{Ask, Msg, SignColumn, SignStep, SignTab, State, cells};
use crate::ui::signs::SignGroup;

const EIGHT: Len<SignColumn> = Len::new(8);

fn sign(c: char) -> Sign {
    Sign::new(c).unwrap()
}

fn signs(text: &str) -> Vec<Sign> {
    text.chars().map(sign).collect()
}

fn opened(last: &str) -> State {
    State::new(signs(last).into_iter().collect::<LastSigns>())
}

fn typed(text: &str) -> Msg {
    Msg::Typed(text.to_owned())
}

/// `PROSE-UI-732`: the picker opens on the last signs used, and on the first
/// group for a user who has none.
#[test]
fn the_picker_opens_on_the_last_signs_used() {
    let state = opened("\u{b0}\u{2192}");
    assert_eq!(state.tab(), SignTab::LastUsed);
    assert_eq!(state.shown(), signs("\u{b0}\u{2192}"));
    let none = opened("");
    assert_eq!(none.tab(), SignTab::Group(SignGroup::Punctuation));
    assert_eq!(none.shown().len(), SignGroup::Punctuation.signs().len());
}

/// `PROSE-UI-731`: a press and Enter each ask for the sign, and the picker
/// stays as it was for the next one.
#[test]
fn each_press_asks_for_its_sign_and_the_list_keeps_its_order() {
    let mut state = opened("\u{b0}\u{2192}\u{d7}");
    assert_eq!(
        state.update(Msg::Pressed(Pos::new(2))),
        Some(Ask::Insert(sign('\u{d7}')))
    );
    assert_eq!(state.shown(), signs("\u{b0}\u{2192}\u{d7}"));
    assert_eq!(
        state.update(Msg::Confirmed),
        Some(Ask::Insert(sign('\u{d7}')))
    );
    assert_eq!(state.update(Msg::Dismissed), Some(Ask::Close));
}

/// `PROSE-UI-732`: the line names the sign reached, then says it was
/// inserted. A sign found by its code shows the code too.
#[test]
fn the_line_names_the_sign() {
    let mut state = opened("\u{b0}\u{d7}");
    assert_eq!(state.name().as_deref(), Some("Degree sign"));
    state.update(Msg::Confirmed);
    assert_eq!(state.name().as_deref(), Some("Degree sign, inserted"));
    // The pointer that rests on the sign says nothing new.
    state.update(Msg::Pointed(Pos::new(0)));
    assert_eq!(state.name().as_deref(), Some("Degree sign, inserted"));
    state.update(Msg::Pointed(Pos::new(1)));
    assert_eq!(state.name().as_deref(), Some("Multiplication sign"));
    state.update(typed("00d7"));
    assert_eq!(state.name().as_deref(), Some("Multiplication sign, U+00D7"));
    state.update(typed("1D11E"));
    assert_eq!(state.name().as_deref(), Some("U+1D11E"));
}

/// `PROSE-UI-735`: a query starts at its first sign, and one that finds
/// nothing leaves nothing to insert.
#[test]
fn a_query_starts_at_its_first_sign() {
    let mut state = opened("\u{b0}\u{2192}\u{d7}");
    state.update(Msg::Stepped(SignStep::After));
    state.update(typed("degree"));
    assert_eq!(state.at(), Pos::ZERO);
    assert_eq!(state.current(), Some(sign('\u{b0}')));
    state.update(typed("walrus"));
    assert_eq!((state.current(), state.name()), (None, None));
    assert_eq!(state.update(Msg::Confirmed), None);
    // An empty field shows the tab again.
    state.update(typed(" "));
    assert_eq!(state.shown().len(), 3);
}

/// `PROSE-UI-736`: Undo in an empty field undoes the document, and one over a
/// query is left to the field.
#[test]
fn undo_reaches_the_document_from_an_empty_field_alone() {
    let mut state = opened("");
    assert_eq!(state.update(Msg::UndoPressed), Some(Ask::Undo));
    state.update(typed("degree"));
    assert_eq!(state.update(Msg::UndoPressed), None);
}

/// `PROSE-UI-732`: Up and Down keep the column and stop at the first and the
/// last row. A space is half a row wide.
#[test]
fn the_arrows_follow_the_grid_as_drawn() {
    let grid = signs("abcdefghij\u{a0}\u{202f}\u{2009}k");
    assert_eq!(
        cells(&grid, EIGHT),
        [
            (0, 0),
            (0, 1),
            (0, 2),
            (0, 3),
            (0, 4),
            (0, 5),
            (0, 6),
            (0, 7),
            (1, 0),
            (1, 1),
            (1, 2),
            (2, 0),
            (2, 4),
            (3, 0),
        ]
    );
    let mut state = opened("abcdefghij\u{a0}\u{202f}\u{2009}k");
    let mut go = |step| {
        state.update(Msg::Stepped(step));
        state.at().to_usize()
    };
    assert_eq!(go(SignStep::Above(EIGHT)), 0);
    assert_eq!(go(SignStep::Before), 0);
    assert_eq!(go(SignStep::After), 1);
    assert_eq!(go(SignStep::Below(EIGHT)), 9);
    assert_eq!(go(SignStep::After), 10);
    assert_eq!(go(SignStep::Below(EIGHT)), 11);
    assert_eq!(go(SignStep::After), 12);
    assert_eq!(go(SignStep::Below(EIGHT)), 13);
    assert_eq!(go(SignStep::Below(EIGHT)), 13);
    assert_eq!(go(SignStep::After), 13);
    assert_eq!(go(SignStep::Above(EIGHT)), 11);
}
