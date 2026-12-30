use super::*;
use crate::logic::test_support::{at, rect};
use crate::message::{ComparedColumn, PartOver, SplitPart};
use ambre_core::Id;
use ambre_core::index::Pos;

fn sheet() -> Id<ambre_core::id::Sheet> {
    Id::from_text("s0".to_owned())
}

/// A1:B4, where the rows `gone` go.
fn duplicates(gone: &[u32], compared: [Compared; 2]) -> TidyView {
    TidyView::Duplicates(DuplicatesView {
        sheet: sheet(),
        range: rect(0, 0, 3, 1),
        header: HeaderRow::Present,
        columns: compared
            .into_iter()
            .map(|compared| ComparedColumn {
                title: "Name".to_owned(),
                compared,
            })
            .collect(),
        gone: gone.iter().map(|row| Pos::new(*row)).collect(),
    })
}

/// A1 split in two parts, the second one over `over`.
fn split(over: PartOver) -> TidyView {
    let part = |col, over| SplitPart {
        at: at(0, col),
        text: "a".to_owned(),
        over,
    };
    TidyView::Split(SplitView {
        sheet: sheet(),
        range: rect(0, 0, 0, 0),
        separator: Separator::Comma,
        parts: vec![part(0, PartOver::Free), part(1, over)],
    })
}

fn told(view: &TidyView) -> State {
    let mut state = State::default();
    assert_eq!(state.update(Msg::Told(Some(view.clone()))), None);
    state
}

const BOTH: [Compared; 2] = [Compared::Yes, Compared::Yes];

/// `TRAME-UI-418`: the line and the button name the rows a press removes. The
/// press sends the answer the user saw, and nothing when no row goes.
#[test]
fn the_button_names_the_rows_that_go() {
    let view = duplicates(&[2, 3], BOTH);
    let mut state = told(&view);
    assert_eq!(state.status(), Status::Goes(Len::new(2)));
    assert_eq!(state.cells(), "A1:B4");
    let words = press_words(TidyTool::Duplicates, &state.status());
    assert_eq!(words, "Remove 2 rows");
    let seen = Box::new(view);
    assert_eq!(state.update(Msg::Pressed), Some(Ask::Write(seen)));

    let mut none = told(&duplicates(&[], BOTH));
    assert_eq!(status_words(&none.status()), "No row repeats.");
    assert_eq!(none.update(Msg::Pressed), None);
    let none = told(&duplicates(&[], [Compared::No, Compared::No]));
    assert_eq!(status_words(&none.status()), "Pick one column at least.");
}

/// `TRAME-UI-418`: the button of a split names the filled cells in the way.
#[test]
fn the_button_names_the_cells_in_the_way() {
    let free = told(&split(PartOver::Free)).status();
    assert_eq!(press_words(TidyTool::Split, &free), "Split");
    let filled = told(&split(PartOver::Filled)).status();
    assert_eq!(press_words(TidyTool::Split, &filled), "Replace 1 cell");
}

/// `TRAME-UI-415`: each choice asks for the same cells again.
#[test]
fn a_choice_asks_again_over_the_same_cells() {
    let asks = |msg| told(&duplicates(&[2], [Compared::Yes, Compared::No])).update(msg);
    let ask = |header, left_out: &[u32]| {
        Some(Ask::Try(TidyAsk::Duplicates {
            range: Some(rect(0, 0, 3, 1)),
            header,
            left_out: left_out.iter().map(|n| Len::new(*n)).collect(),
        }))
    };
    assert_eq!(asks(Msg::TitleToggled), ask(HeaderRow::Absent, &[1]));
    let column = |n| Msg::ColumnToggled(Len::new(n));
    assert_eq!(asks(column(1)), ask(HeaderRow::Present, &[]));
    assert_eq!(asks(column(0)), ask(HeaderRow::Present, &[1, 0]));
    let mut state = told(&split(PartOver::Free));
    assert_eq!(
        state.update(Msg::SeparatorPicked(Separator::Tab)),
        Some(Ask::Try(TidyAsk::Split {
            range: Some(rect(0, 0, 0, 0)),
            separator: Some(Separator::Tab),
        }))
    );
}

/// `TRAME-UI-418`: what a press did stays written until the next choice.
#[test]
fn what_a_press_did_stays_written() {
    let mut state = told(&duplicates(&[2], BOTH));
    let done = Tidied::Duplicates {
        gone: Len::new(1),
        left: Len::new(2),
    };
    state.update(Msg::Done(done));
    state.update(Msg::Told(Some(duplicates(&[], BOTH))));
    assert_eq!(status_words(&state.status()), "1 row removed, 2 left.");
    state.update(Msg::TitleToggled);
    assert_eq!(state.status(), Status::NoneRepeats);
}
