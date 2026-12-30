//! The duplicate rows and the split of a text (`TRAME-456` to `TRAME-469`).

use super::*;
use crate::logic::gestures::select;
use crate::logic::test_support::rect;
use crate::message::{
    Compared, DuplicatesView, PartOver, Separator, SplitView, Tidied, TidyAsk, TidyView,
    TrameRefusal, ValidationKind, ValidationOnInvalid,
};
use ambre_core::index::Len;

const PEOPLE: [[&str; 3]; 6] = [
    ["Name", "Town", "Mail"],
    ["Lea", "Paris", "lea@a.fr"],
    ["Noe", "Lyon", "noe@a.fr"],
    ["LEA", "paris", "lea@a.fr"],
    ["Lea ", "Paris", "lea@a.fr"],
    ["noe", "Lyon", "noe@b.fr"],
];

fn book(rows: &[[&str; 3]]) -> TrameState {
    let mut state = TrameState::new();
    for (row, cells) in (0..).zip(rows) {
        for (col, text) in (0..).zip(cells) {
            write(&mut state, row, col, text);
        }
    }
    state
}

fn write(state: &mut TrameState, row: u32, col: u32, text: &str) {
    state.enter_text(Pos::new(row), Pos::new(col), text.to_owned());
}

fn answer(outcome: &TrameOutcome) -> Option<TidyView> {
    let told = |event: &TrameEvent| match event {
        TrameEvent::Tidy(view) => Some(view.as_deref().cloned()),
        _ => None,
    };
    outcome.display.iter().rev().find_map(told).flatten()
}

/// Ask for the duplicate rows of the selection, `left_out` not compared.
fn duplicates(state: &mut TrameState, header: HeaderRow, left_out: &[u32]) -> DuplicatesView {
    let ask = TidyAsk::Duplicates {
        range: None,
        header,
        left_out: left_out.iter().map(|n| Len::new(*n)).collect(),
    };
    let outcome = state.handle_command(TrameCommand::TryTidy(ask));
    assert!(outcome.update.is_none(), "an answer writes nothing");
    match answer(&outcome) {
        Some(TidyView::Duplicates(view)) => view,
        other => panic!("no duplicate rows: {other:?}"),
    }
}

fn split(state: &mut TrameState, separator: Option<Separator>) -> SplitView {
    let ask = TidyAsk::Split {
        range: None,
        separator,
    };
    let outcome = state.handle_command(TrameCommand::TryTidy(ask));
    assert!(outcome.update.is_none(), "an answer writes nothing");
    match answer(&outcome) {
        Some(TidyView::Split(view)) => view,
        other => panic!("no split: {other:?}"),
    }
}

fn press(state: &mut TrameState, seen: TidyView) -> TrameOutcome {
    let seen = Box::new(seen);
    state.handle_command(TrameCommand::Tidy { seen })
}

fn done(outcome: &TrameOutcome) -> Option<Tidied> {
    outcome.display.iter().find_map(|event| match event {
        TrameEvent::Tidied(done) => Some(*done),
        _ => None,
    })
}

fn refusal(outcome: &TrameOutcome) -> Option<TrameRefusal> {
    outcome.display.iter().find_map(|event| match event {
        TrameEvent::Error { refusal } => Some(refusal.clone()),
        _ => None,
    })
}

fn gone(view: &DuplicatesView) -> Vec<u32> {
    view.gone.iter().map(|row| row.get()).collect()
}

fn raw(state: &TrameState, row: u32, col: u32) -> String {
    state.cell_raw(at(row, col)).into_string()
}

/// What the document stores. A read names a root container, so an empty one
/// counts for none.
fn stored(state: &TrameState) -> std::collections::BTreeMap<String, loro::LoroValue> {
    let loro::LoroValue::Map(roots) = state.doc.get_deep_value() else {
        panic!("a document is a map of its roots");
    };
    let held = |value: &loro::LoroValue| match value {
        loro::LoroValue::Map(map) => !map.is_empty(),
        loro::LoroValue::List(list) => !list.is_empty(),
        _ => true,
    };
    let roots = roots.iter().filter(|(_, value)| held(value));
    roots.map(|(k, v)| (k.to_string(), v.clone())).collect()
}

/// `TRAME-458`, `TRAME-472`: capitals make no difference and a space does. A column left
/// out tells no two rows apart.
#[test]
fn capitals_make_no_difference_and_a_space_does() {
    let mut state = book(&PEOPLE);
    let view = duplicates(&mut state, HeaderRow::Present, &[]);
    assert_eq!(view.range, rect(0, 0, 5, 2), "the filled block");
    assert_eq!(gone(&view), [3], "the space keeps row 5");
    let titles: Vec<_> = view.columns.iter().map(|c| c.title.as_str()).collect();
    assert_eq!(titles, ["Name", "Town", "Mail"]);
    let view = duplicates(&mut state, HeaderRow::Present, &[2]);
    assert_eq!(gone(&view), [3, 5]);
    assert_eq!(view.columns[2].compared, Compared::No);
    let view = duplicates(&mut state, HeaderRow::Present, &[0, 1, 2]);
    assert!(view.gone.is_empty(), "no column, no duplicate");
}

/// `TRAME-470`: the comments of a row that goes stand on the row it repeats.
#[test]
fn the_comments_of_a_row_gone_join_the_row_it_repeats() {
    let mut state = book(&PEOPLE);
    let me = ambre_core::Id::from_uuid(ambre_core::Uuid::from_bytes([1; 16]));
    state.set_user_id(me);
    for (cell, text) in [(at(3, 1), "gone"), (at(4, 1), "stays")] {
        state.handle_command(select(rect(cell.row.get(), 1, cell.row.get(), 1)));
        state.handle_command(TrameCommand::AddComment {
            text: text.to_owned(),
            now: ambre_core::Instant::new(0),
        });
    }
    state.handle_command(select(rect(0, 0, 5, 2)));
    let view = duplicates(&mut state, HeaderRow::Present, &[]);
    assert_eq!(gone(&view), [3]);
    press(&mut state, TidyView::Duplicates(view));
    let threads = state
        .whole_state()
        .into_iter()
        .find_map(|event| match event {
            TrameEvent::SheetComments(threads) => Some(threads),
            _ => None,
        });
    let mut places: Vec<_> = threads
        .expect("the comments")
        .into_iter()
        .filter_map(|thread| thread.at)
        .map(|cell| (cell.row.get(), cell.col.get()))
        .collect();
    places.sort_unstable();
    assert_eq!(places, [(1, 1), (3, 1)]);
}

/// `TRAME-456`: a data rule stands on the cells it stood on, once they moved.
#[test]
fn a_data_rule_moves_with_its_rows() {
    let mut state = book(&PEOPLE);
    state.validate(
        rect(4, 0, 5, 0),
        ValidationKind::List(vec!["x".to_owned()]),
        ValidationOnInvalid::Warn,
        String::new(),
    );
    state.handle_command(select(rect(0, 0, 5, 2)));
    let view = duplicates(&mut state, HeaderRow::Present, &[]);
    press(&mut state, TidyView::Duplicates(view));
    let ranges: Vec<_> = state.validations().into_iter().map(|v| v.rect).collect();
    assert_eq!(ranges, [rect(3, 0, 4, 0)]);
}

/// `TRAME-458`: a number and the text of its digits are two values, and a
/// formula counts for its result.
#[test]
fn a_row_is_compared_on_what_its_cells_hold() {
    let mut state = TrameState::new();
    for (row, text) in (0..).zip(["3", "=1+2", "'3", "0.3", "=0.1+0.2"]) {
        write(&mut state, row, 0, text);
    }
    let view = duplicates(&mut state, HeaderRow::Absent, &[]);
    assert_eq!(gone(&view), [1, 4]);
}

/// `TRAME-459`, `TRAME-461`: a blank row and the title row never go.
#[test]
fn a_blank_row_and_the_title_stay() {
    let mut state = TrameState::new();
    for row in [0, 1, 4, 5] {
        write(&mut state, row, 0, "a");
    }
    write(&mut state, 2, 1, "x");
    write(&mut state, 3, 1, "x");
    state.handle_command(select(rect(0, 0, 5, 1)));
    let view = duplicates(&mut state, HeaderRow::Present, &[]);
    assert_eq!(gone(&view), [3, 4, 5], "row 2 is the first under the title");
    let view = duplicates(&mut state, HeaderRow::Absent, &[1]);
    assert_eq!(
        gone(&view),
        [1, 4, 5],
        "rows 3 and 4 hold no compared value"
    );
}

/// `TRAME-460`: a row a filter hides is not compared, and it stays.
#[test]
fn a_hidden_row_is_not_compared() {
    let mut state = book(&[
        ["n", "", ""],
        ["a", "1", ""],
        ["a", "2", ""],
        ["a", "1", ""],
        ["b", "1", ""],
    ]);
    let only_one = FilterKind::Values(vec!["1".to_owned()]);
    state.filter_column(Pos::new(1), only_one);
    state.handle_command(select(rect(0, 0, 4, 1)));
    let view = duplicates(&mut state, HeaderRow::Present, &[1]);
    assert_eq!(gone(&view), [3], "row 3 is hidden");
    press(&mut state, TidyView::Duplicates(view));
    let kept: Vec<_> = (1..5).map(|row| raw(&state, row, 1)).collect();
    assert_eq!(kept, ["1", "2", "1", ""]);
}

/// `TRAME-457`, `TRAME-463`, `TRAME-474`: the rows go inside the range, the others move
/// up, and one undo puts them back. The cells beside the range stay.
#[test]
fn the_rows_go_inside_the_range_in_one_undo() {
    let mut state = book(&PEOPLE);
    for row in 0..7 {
        write(&mut state, row, 4, &format!("beside {row}"));
    }
    write(&mut state, 6, 0, "under");
    state.handle_command(select(rect(0, 0, 5, 2)));
    let before = stored(&state);
    let view = duplicates(&mut state, HeaderRow::Present, &[2]);
    let outcome = press(&mut state, TidyView::Duplicates(view));
    let (two, three) = (Len::new(2), Len::new(3));
    let told = Tidied::Duplicates {
        gone: two,
        left: three,
    };
    assert_eq!(done(&outcome), Some(told));
    assert_eq!(
        read_col(&mut state, 0, 6, 1),
        ["Name", "Lea", "Noe", "Lea ", "", "", "under"]
    );
    let beside: Vec<_> = (0..7).map(|row| format!("beside {row}")).collect();
    assert_eq!(read_col(&mut state, 4, 6, 2), beside);
    match answer(&outcome) {
        Some(TidyView::Duplicates(view)) => assert!(view.gone.is_empty()),
        other => panic!("the tool stays open: {other:?}"),
    }
    state.handle_command(TrameCommand::Undo);
    assert_eq!(stored(&state), before);
}

/// `TRAME-456`: a formula, a name and a rule read the rows they read, once
/// those moved up. One that read a row gone reads `#REF!`.
#[test]
fn what_reads_the_rows_follows_them() {
    let mut state = book(&[
        ["n", "v", ""],
        ["a", "1", "=B2*10"],
        ["a", "1", "=B3*10"],
        ["b", "2", "=B4*10"],
        ["b", "2", "=B5*10"],
        ["c", "3", "=SUM(A6:B6)"],
    ]);
    write(&mut state, 0, 5, "=SUM(B2:B6)");
    write(&mut state, 1, 5, "=B6");
    write(&mut state, 2, 5, "=B3");
    write(&mut state, 3, 5, "=SUM(B:B)");
    state.handle_command(select(rect(0, 0, 5, 2)));
    let view = duplicates(&mut state, HeaderRow::Present, &[2]);
    assert_eq!(gone(&view), [2, 4]);
    press(&mut state, TidyView::Duplicates(view));
    let shown: Vec<_> = (0..4).map(|row| read_raw(&mut state, row, 5)).collect();
    assert_eq!(shown, ["=SUM(B2:B4)", "=B4", "=#REF!", "=SUM(B:B)"]);
    assert_eq!(read_cell(&mut state, 0, 5), "6");
    let own: Vec<_> = (1..5).map(|row| read_raw(&mut state, row, 2)).collect();
    assert_eq!(own, ["=B2*10", "=B3*10", "=SUM(A4:B4)", ""]);
    assert_eq!(read_col(&mut state, 2, 4, 3), ["", "10", "20", "3", ""]);
}

/// `TRAME-462`, `TRAME-473`, `TRAME-475`: a press writes what the user saw. After a change by a
/// colleague, it shows the new answer and writes nothing.
#[test]
fn a_press_writes_what_the_user_saw() {
    let mut state = book(&PEOPLE);
    let mut peer = TrameState::with_peer(ambre_core::PeerId::new(9));
    peer.apply_remote_snapshot(&state.export_snapshot());
    let seen = duplicates(&mut state, HeaderRow::Present, &[]);
    let edit = peer.enter_text(Pos::new(3), Pos::new(0), "Max".to_owned());
    let told = state.apply_remote(&edit.update.expect("a delta"));
    let now = told.iter().find_map(|event| match event {
        TrameEvent::Tidy(Some(view)) => Some((**view).clone()),
        _ => None,
    });
    let Some(TidyView::Duplicates(now)) = now else {
        panic!("the answer follows the colleague: {told:?}");
    };
    assert!(now.gone.is_empty());
    let outcome = press(&mut state, TidyView::Duplicates(seen));
    assert!(outcome.update.is_none());
    assert_eq!(refusal(&outcome), Some(TrameRefusal::TidyChanged));
    assert_eq!(answer(&outcome), Some(TidyView::Duplicates(now)));
}

/// `TRAME-473`: the range follows the rows a colleague inserts above it, and
/// the tool closes with its sheet.
#[test]
fn an_open_tool_follows_its_rows() {
    let mut state = book(&PEOPLE);
    duplicates(&mut state, HeaderRow::Present, &[]);
    let outcome = state.insert_line(Pos::<Row>::ZERO);
    let Some(TidyView::Duplicates(view)) = answer(&outcome) else {
        panic!("the tool stays open");
    };
    assert_eq!(view.range, rect(1, 0, 6, 2));
    assert_eq!(gone(&view), [4]);
    state.handle_command(TrameCommand::CreateSheet {
        name: crate::logic::test_support::sheet("Second"),
    });
    let sheet_id = second_sheet_id(&state);
    let outcome = state.handle_command(TrameCommand::ActivateSheet { sheet_id });
    assert_eq!(answer(&outcome), None);
    let closed = |event: &TrameEvent| matches!(event, TrameEvent::Tidy(None));
    assert!(outcome.display.iter().any(closed));
}

/// `TRAME-468`: a merged block among the rows that move refuses the press.
#[test]
fn a_merged_block_refuses_the_press() {
    let mut state = book(&PEOPLE);
    write(&mut state, 4, 2, "");
    state.merge_rect(rect(4, 1, 4, 2));
    state.handle_command(select(rect(0, 0, 5, 2)));
    let view = duplicates(&mut state, HeaderRow::Present, &[]);
    let outcome = press(&mut state, TidyView::Duplicates(view));
    assert!(outcome.update.is_none());
    assert_eq!(refusal(&outcome), Some(TrameRefusal::TidyMeetsMerge));
}

fn column(texts: &[&str]) -> TrameState {
    let mut state = TrameState::new();
    for (row, text) in (0..).zip(texts) {
        write(&mut state, row, 0, text);
    }
    let last = u32::try_from(texts.len()).unwrap_or(1) - 1;
    state.handle_command(select(rect(0, 0, last, 0)));
    state
}

/// `TRAME-465`: the separator the texts hold most often comes first. The
/// space after a comma belongs to the comma.
#[test]
fn the_most_frequent_separator_comes_first() {
    let likely = |texts: &[&str]| split(&mut column(texts), None).separator;
    assert_eq!(likely(&["Lea, Paris", "Noe, Lyon"]), Separator::Comma);
    assert_eq!(likely(&["a;b;c", "d, e"]), Separator::Semicolon);
    assert_eq!(likely(&["Lea Martin", "Noe Petit"]), Separator::Space);
    assert_eq!(likely(&["a\tb"]), Separator::Tab);
    assert_eq!(likely(&["alone"]), Separator::Comma);
}

/// `TRAME-464`, `TRAME-469`, `TRAME-472`: each part takes its own column, trimmed, and
/// reads as typed. One that looks like a formula stays a text.
#[test]
fn each_part_takes_its_own_column() {
    let mut state = column(&["Lea , 12 , x", "alone", "Noe,,=1+1"]);
    let view = split(&mut state, None);
    let parts: Vec<_> = view.parts.iter().map(|p| (p.at, p.text.as_str())).collect();
    assert_eq!(
        parts,
        [
            (at(0, 0), "Lea"),
            (at(0, 1), "12"),
            (at(0, 2), "x"),
            (at(2, 0), "Noe"),
            (at(2, 1), ""),
            (at(2, 2), "=1+1"),
        ]
    );
    let outcome = press(&mut state, TidyView::Split(view));
    assert_eq!(done(&outcome), Some(Tidied::Split));
    assert_eq!(read_col(&mut state, 0, 2, 1), ["Lea", "alone", "Noe"]);
    assert_eq!(read_col(&mut state, 1, 2, 2), ["12", "", ""]);
    assert_eq!(read_col(&mut state, 2, 2, 3), ["x", "", "=1+1"]);
    let numeric = read_display(&mut state, 0, 1).numeric;
    assert_eq!(numeric, crate::message::CellValueKind::Number);
    // `TRAME-463`: one undo takes the split back.
    state.handle_command(TrameCommand::Undo);
    let texts = |state: &mut TrameState| read_col(state, 0, 2, 4);
    assert_eq!(texts(&mut state), ["Lea , 12 , x", "alone", "Noe,,=1+1"]);
}

/// `TRAME-466`: a formula, a number and a hidden row are not split. The
/// filled cells in the way are named.
#[test]
fn only_a_text_splits() {
    let mut state = column(&["a b", "=\"c d\"", "12", "e f"]);
    write(&mut state, 3, 1, "held");
    state.handle_command(select(rect(0, 0, 3, 1)));
    let view = split(&mut state, Some(Separator::Space));
    assert_eq!(view.range, rect(0, 0, 3, 0), "the first column alone");
    let cells: Vec<_> = view.parts.iter().map(|p| (p.at, p.over)).collect();
    assert_eq!(
        cells,
        [
            (at(0, 0), PartOver::Free),
            (at(0, 1), PartOver::Free),
            (at(3, 0), PartOver::Free),
            (at(3, 1), PartOver::Filled),
        ]
    );
    assert_eq!(view.in_the_way().get(), 1);
}

/// `TRAME-467`: one part a rule refuses keeps every text whole.
#[test]
fn a_refused_part_keeps_every_text_whole() {
    let mut state = column(&["a,1", "b,x"]);
    let end = |n| ambre_core::Bounded::try_new(n).expect("finite");
    let limits = crate::message::NumberBounds::new(end(0.0), end(9.0)).expect("limits");
    state.validate(
        rect(0, 1, 1, 1),
        ValidationKind::NumberRange {
            limits,
            bounds: crate::message::RangeBounds::Inclusive,
        },
        ValidationOnInvalid::Reject,
        String::new(),
    );
    state.handle_command(select(rect(0, 0, 1, 0)));
    let view = split(&mut state, None);
    let outcome = press(&mut state, TidyView::Split(view));
    assert!(outcome.update.is_none());
    let refused = |event: &TrameEvent| matches!(event, TrameEvent::ValidationError { .. });
    assert!(outcome.display.iter().any(refused));
    assert_eq!(read_col(&mut state, 0, 1, 1), ["a,1", "b,x"]);
}

/// `TRAME-468`: a split over a merged block writes nothing.
#[test]
fn a_split_over_a_merged_block_writes_nothing() {
    let mut state = column(&["a,1"]);
    state.merge_rect(rect(0, 1, 0, 2));
    state.handle_command(select(rect(0, 0, 0, 0)));
    let view = split(&mut state, None);
    let outcome = press(&mut state, TidyView::Split(view));
    assert!(outcome.update.is_none());
    assert_eq!(refusal(&outcome), Some(TrameRefusal::TidyMeetsMerge));
}
