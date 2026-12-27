//! The walk over every control of a sheet, for each state of the user and
//! each kind of selection.

use super::trame_page::{Page, cell, col_header, corner, follows, row_header};
use super::walk::{Gap, Styled, Visit, Walked, Width, chords, settle, walk};
use ambre_bus::Role;
use ambre_trame::ui::commands::COMMANDS;
use leptos::prelude::*;
use wasm_bindgen_test::wasm_bindgen_test;

/// A sheet of two columns under a header.
const CELLS: &[(u32, u32, &str)] = &[
    (0, 0, "Town"),
    (0, 1, "Visits"),
    (1, 0, "Lyon"),
    (1, 1, "3"),
    (2, 0, "Brest"),
    (2, 1, "1"),
    (3, 0, "Nice"),
    (3, 1, "2"),
];

impl Walked for Page {
    async fn settle(&mut self) {
        Page::settle(self).await;
    }

    fn sent(&self) -> usize {
        let acts = self.sent.iter().filter(|command| !follows(command));
        acts.count() + self.asked.len() + self.others - self.idle
    }

    fn writes(&self) -> usize {
        self.sent.iter().filter(|c| c.is_mutating()).count()
    }

    fn canvas(&self) -> String {
        format!(
            "{} {} {:?} {}",
            self.range(),
            self.trame.formula_text.get_untracked(),
            self.trame.active_sheet.get_untracked(),
            self.drawn()
        )
    }
}

/// What is selected when a walk starts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Cell,
    Range,
    Column,
    Row,
    Sheet,
    Merged,
    /// A cell open under the caret.
    Edit,
}

/// Who walks the page, and on what.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    Editor,
    Reader,
    Phone,
}

/// A page of [`CELLS`], with `kind` selected.
async fn open(kind: Kind, state: State) -> Page {
    super::walk::forget();
    let mut page = Page::with(CELLS).await;
    let range = match kind {
        Kind::Cell | Kind::Edit => {
            page.press_point(cell(1, 1)).await;
            "B2"
        }
        Kind::Range => {
            page.select_range((1, 0), (2, 1)).await;
            "A2:B3"
        }
        Kind::Column => {
            page.press_point(col_header(1)).await;
            "B1"
        }
        Kind::Row => {
            page.press_point(row_header(1)).await;
            "A2"
        }
        Kind::Sheet => {
            page.press_point(corner()).await;
            "A1:ALL1"
        }
        Kind::Merged => {
            page.select_range((5, 0), (6, 1)).await;
            page.choose_in_palette("Merge cells").await;
            page.press_point(cell(5, 0)).await;
            "A6"
        }
    };
    let named = page.trame.selection_ref.get_untracked().reference;
    assert_eq!(named.as_str(), range, "{kind:?}");
    if state == State::Reader {
        page.give_role(Role::Viewer).await;
    }
    if kind == Kind::Edit {
        page.press_key("F2", ambre_chrome::commands::ModifierKeys::NONE)
            .await;
    }
    page.settle().await;
    let _ = super::page::el(".ambre-input").focus();
    page
}

type Known = Gap<(State, Kind)>;

/// The controls that do nothing and must not. The list only shrinks.
const GAPS: &[Known] = &[];

/// The controls whose press rightly changes nothing: the page already stands
/// where they lead, or a rule says so.
const STANDS: &[Known] = &[];

/// Walk the page of `state` with `kind` selected.
async fn walk_trame(state: State, kind: Kind) {
    let _styled = Styled::of(match state {
        State::Editor | State::Reader => Width::Desktop,
        State::Phone => Width::Phone,
    });
    let visit = Visit {
        reads: state == State::Reader,
        common: kind == Kind::Cell,
        head: None,
    };
    let report = Box::pin(walk(
        async || Box::pin(open(kind, state)).await,
        &chords(COMMANDS),
        visit,
    ))
    .await;
    settle(&report, (state, kind), &[GAPS, STANDS]);
}

/// Declare the walks of the night, each a test of its own.
macro_rules! walks {
    ($($name:ident: $state:ident, $kind:ident;)+) => { $(
        #[wasm_bindgen_test]
        #[ignore = "a walk of 20 to 120 s, run by `just walk`"]
        async fn $name() {
            Box::pin(super::walk_trame(super::State::$state, super::Kind::$kind)).await;
        }
    )+ };
}

/// The walks that run each night.
mod each_night {
    use super::wasm_bindgen_test;

    walks! {
        editor_with_a_cell: Editor, Cell;
        editor_with_a_range: Editor, Range;
        editor_with_a_column: Editor, Column;
        editor_with_a_row: Editor, Row;
        editor_with_the_sheet: Editor, Sheet;
        editor_with_a_merged_cell: Editor, Merged;
        editor_with_an_open_cell: Editor, Edit;
        reader_with_a_cell: Reader, Cell;
        reader_with_a_range: Reader, Range;
        reader_with_a_column: Reader, Column;
        reader_with_a_row: Reader, Row;
        reader_with_the_sheet: Reader, Sheet;
        reader_with_a_merged_cell: Reader, Merged;
        phone_with_a_cell: Phone, Cell;
        phone_with_a_range: Phone, Range;
        phone_with_a_column: Phone, Column;
        phone_with_a_row: Phone, Row;
        phone_with_the_sheet: Phone, Sheet;
        phone_with_a_merged_cell: Phone, Merged;
        phone_with_an_open_cell: Phone, Edit;
    }
}
