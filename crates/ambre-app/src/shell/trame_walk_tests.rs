//! The walk over every control of a sheet, for each state of the user and
//! each kind of selection.

use super::kept::{Again, Stir};
use super::trame_page::{Page, cell, col_header, corner, follows, row_header};
use super::walk::{Gap, Styled, Visit, Walked, Width, chords, settle, walk};
use ambre_bus::Role;
use ambre_chrome::commands::ModifierKeys;
use ambre_core::index::Pos;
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

    async fn stir(&mut self, how: Stir) {
        match how {
            Stir::Move => self.press_key("ArrowDown", ModifierKeys::NONE).await,
            Stir::Widen => self.press_key("ArrowDown", ModifierKeys::SHIFT).await,
            Stir::Member => self.member(|peer| write(peer, 8, 3)),
            Stir::MemberHere => self.member(|peer| write(peer, 1, 1)),
        }
    }
}

/// Write a figure in the cell at `row` and `col`.
fn write(peer: &mut ambre_trame::TrameState, row: u32, col: u32) {
    let _ = peer.enter_text(
        Pos::<ambre_trame::Row>::new(row),
        Pos::<ambre_trame::Col>::new(col),
        "7",
    );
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
    /// A chart over the cells.
    Chart,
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
        Kind::Range | Kind::Chart => {
            page.select_range((1, 0), (2, 1)).await;
            "A2:B3"
        }
        Kind::Column => {
            page.press_point(col_header(1)).await;
            "B:B"
        }
        Kind::Row => {
            page.press_point(row_header(1)).await;
            "2:2"
        }
        Kind::Sheet => {
            page.press_point(corner()).await;
            "A:ALL"
        }
        Kind::Merged => {
            page.select_range((5, 0), (6, 1)).await;
            page.choose_in_palette("Merge cells").await;
            page.press_point(cell(5, 0)).await;
            "A6"
        }
    };
    if kind == Kind::Chart {
        page.choose_in_palette("Insert a chart").await;
    }
    let named = page.trame.selection_ref.get_untracked().reference;
    assert_eq!(named.as_str(), range, "{kind:?}");
    if state == State::Reader {
        page.give_role(Role::Viewer).await;
    }
    if kind == Kind::Edit {
        page.press_key("F2", ModifierKeys::NONE).await;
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
const STANDS: &[Known] = &[
    Gap {
        cause: "a menu left with no row does not open for a reader (`CHROME-697`)",
        at: |at| at == (State::Reader, Kind::Row),
        controls: &["chord Menu"],
    },
    Gap {
        cause: "nothing is undone yet, so a chord finds nothing to redo",
        at: |(state, _)| state != State::Reader,
        controls: &["chord Ctrl+Y", "chord Ctrl+Shift+Z"],
    },
    Gap {
        cause: "the key moves the caret of the open cell, which `drawn` leaves out since it blinks",
        at: |(_, kind)| kind == Kind::Edit,
        controls: &[
            "chord Ctrl+Left",
            "chord Ctrl+Right",
            "chord Ctrl+Shift+Left",
            "chord Ctrl+Shift+Right",
        ],
    },
];

/// The places a change builds again by right. The list only shrinks.
const AGAIN: &[Again<(State, Kind)>] = &[
    Again {
        cause: "the form of a pivot leaves, and the settings of the table it made come",
        // A source of a row, of the sheet or of merged cells makes no table.
        at: |(state, kind)| {
            state != State::Reader && !matches!(kind, Kind::Merged | Kind::Row | Kind::Sheet)
        },
        places: &["section trame.pivot > ambre-ctx-section"],
    },
    Again {
        cause: "the panel showed the chart before the pivot, so the sections of the cell are new",
        at: |(state, kind)| state != State::Reader && kind == Kind::Chart,
        places: &[
            "section trame.add > ambre-ctx-bare",
            "section trame.cell > ambre-ctx-section",
            "section trame.number > ambre-ctx-section",
            "section trame.print > ambre-ctx-section",
            "section trame.rows_cols > ambre-ctx-section",
            "section trame.sheet > ambre-ctx-section",
            "section trame.sort_filter > ambre-ctx-section",
        ],
    },
];

/// Walk the page of `state` with `kind` selected.
async fn walk_trame(state: State, kind: Kind) {
    let width = match state {
        State::Editor | State::Reader => Width::Desktop,
        State::Phone => Width::Phone,
    };
    let _styled = Styled::whole(width).await;
    let visit = Visit {
        width,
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
    settle(
        ("trame", width),
        &report,
        (state, kind),
        &[GAPS, STANDS],
        AGAIN,
    );
}

/// The writes of another member reach the view, so a walk compares the page
/// after them and not before. A page left alone draws nothing new. A figure
/// draws only once the page has its letters.
#[wasm_bindgen_test]
async fn the_page_a_walk_holds_draws_the_write_of_a_member() {
    let mut page = Box::pin(open(Kind::Range, State::Editor)).await;
    page.load_letters().await;
    page.settle().await;
    let mut before = page.drawn().to_owned();
    page.settle().await;
    assert_eq!(page.drawn(), before);
    for how in [Stir::MemberHere, Stir::Member] {
        page.stir(how).await;
        page.settle().await;
        assert_ne!(page.drawn(), before, "{}", how.name());
        page.drawn().clone_into(&mut before);
    }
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
        editor_with_a_chart: Editor, Chart;
        reader_with_a_cell: Reader, Cell;
        reader_with_a_range: Reader, Range;
        reader_with_a_column: Reader, Column;
        reader_with_a_row: Reader, Row;
        reader_with_the_sheet: Reader, Sheet;
        reader_with_a_merged_cell: Reader, Merged;
        reader_with_a_chart: Reader, Chart;
        phone_with_a_cell: Phone, Cell;
        phone_with_a_range: Phone, Range;
        phone_with_a_column: Phone, Column;
        phone_with_a_row: Phone, Row;
        phone_with_the_sheet: Phone, Sheet;
        phone_with_a_merged_cell: Phone, Merged;
        phone_with_an_open_cell: Phone, Edit;
        phone_with_a_chart: Phone, Chart;
    }
}
