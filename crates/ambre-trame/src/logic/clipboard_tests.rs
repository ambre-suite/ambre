//! The paste of one part of the copied cells.

use super::*;
use crate::StylePatch;
use ambre_core::Rgb;

fn at(row: u32, col: u32) -> CellPos {
    CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(col))
}

fn block(first: (u32, u32), last: (u32, u32)) -> CellRect {
    CellRect::spanning(at(first.0, first.1), at(last.0, last.1))
}

/// Select `rect` on the sheet of `st`.
fn select(st: &mut TrameState, rect: CellRect) {
    st.handle_command(TrameCommand::SetActiveCell {
        row: rect.top_left.row,
        col: rect.top_left.col,
        corner_row: rect.bottom_right.row,
        corner_col: rect.bottom_right.col,
        extra: vec![],
        kind: crate::SelectionKind::Cells,
    });
}

/// A sheet that holds `cells`.
fn sheet(cells: &[(u32, u32, &str)]) -> TrameState {
    let mut st = TrameState::new();
    for (row, col, text) in cells {
        st.enter_text(Pos::<Row>::new(*row), Pos::<Col>::new(*col), *text);
    }
    st
}

/// Copy `rect` and paste its `part` on `target`.
fn paste(st: &mut TrameState, rect: CellRect, part: CellsPart, target: CellPos) -> TrameOutcome {
    select(st, rect);
    let out = st.handle_command(TrameCommand::CopyRange(ambre_bus::CopyTicket::FIRST));
    let [TrameEvent::Clipboard(_, payload)] = out.display.as_slice() else {
        panic!("a copy answers its payload");
    };
    st.handle_command(TrameCommand::PastePart {
        part,
        target,
        payload: payload.clone(),
    })
}

fn source(st: &TrameState, row: u32, col: u32) -> String {
    st.cell_source(at(row, col)).into_string()
}

fn fill(st: &mut TrameState, rect: CellRect, bg: Rgb) {
    select(st, rect);
    st.handle_command(TrameCommand::SetCellStyle {
        patch: StylePatch {
            bg: Some(Some(bg)),
            bold: Some(Weight::Bold),
            ..StylePatch::default()
        },
    });
}

/// `TRAME-UI-390`: the values come without their formulas. A number keeps
/// every digit, and a text, a truth value and an error stay what they are.
#[test]
fn the_values_are_what_the_formulas_show() {
    let mut st = sheet(&[
        (0, 0, "=1/3"),
        (1, 0, "=\"12\""),
        (2, 0, "=1=1"),
        (3, 0, "=1/0"),
        (4, 0, "plain"),
    ]);
    paste(&mut st, block((0, 0), (4, 0)), CellsPart::Values, at(0, 2));
    assert_eq!(source(&st, 0, 2), (1.0_f64 / 3.0).to_string());
    assert_eq!(source(&st, 1, 2), "'12");
    assert_eq!(source(&st, 2, 2), "=TRUE");
    assert_eq!(source(&st, 3, 2), "=#DIV/0!");
    assert_eq!(source(&st, 4, 2), "plain");
    for row in 0..5 {
        assert_eq!(
            st.cell_text(at(row, 2)),
            st.cell_text(at(row, 0)),
            "row {row}"
        );
    }
}

/// `TRAME-UI-391` and `TRAME-UI-394`: the values and the formulas keep the
/// format of the place. A formula moves to its place.
#[test]
fn the_values_and_the_formulas_keep_the_format_of_the_place() {
    let green = Rgb::from_bits(0x00_BF_E3_C8);
    for part in [CellsPart::Values, CellsPart::Formulas] {
        let mut st = sheet(&[(0, 0, "2"), (0, 1, "=A1*2")]);
        fill(&mut st, block((0, 1), (0, 1)), green);
        paste(&mut st, block((0, 1), (0, 1)), part, at(3, 1));
        let want = if part == CellsPart::Values {
            "4"
        } else {
            "=A4*2"
        };
        assert_eq!(source(&st, 3, 1), want);
        assert!(!st.holds_format(at(3, 1)), "{part:?} brings no format");
    }
}

/// `TRAME-UI-392` and `TRAME-UI-395`: the formats reach a blank cell and
/// change no text. They take away the format a plain cell of the source does
/// not have. One undo takes them back.
#[test]
fn the_formats_come_alone() {
    let green = Rgb::from_bits(0x00_BF_E3_C8);
    let mut st = sheet(&[(0, 0, "a"), (1, 0, "b"), (0, 3, "x"), (1, 3, "y")]);
    // A1 and the blank A3 are green, A2 is plain, and D2 was green before.
    fill(&mut st, block((0, 0), (0, 0)), green);
    fill(&mut st, block((2, 0), (2, 0)), green);
    fill(&mut st, block((1, 3), (1, 3)), green);
    paste(&mut st, block((0, 0), (2, 0)), CellsPart::Formats, at(0, 3));
    assert_eq!(
        (source(&st, 0, 3), source(&st, 1, 3)),
        ("x".into(), "y".into())
    );
    let shown = |st: &TrameState| [0, 1, 2].map(|row| st.holds_format(at(row, 3)));
    assert_eq!(shown(&st), [true, false, true]);
    assert_eq!(st.styles.get(&at(0, 3)).and_then(|s| s.bg), Some(green));
    st.handle_command(TrameCommand::Undo);
    assert_eq!(shown(&st), [false, true, false]);
}

/// `TRAME-UI-396`: with no copied cell, the paste of the formats says so.
#[test]
fn the_formats_of_no_cell_are_refused() {
    let mut st = sheet(&[]);
    let out = st.handle_command(TrameCommand::PastePart {
        part: CellsPart::Formats,
        target: at(0, 0),
        payload: ClipboardPayload::default(),
    });
    assert!(matches!(
        out.display.as_slice(),
        [TrameEvent::Error {
            refusal: crate::message::TrameRefusal::NoCellsCopied
        }]
    ));
}

/// `TRAME-UI-393`: the rows become columns with their formats and their
/// borders, and a total goes on reading its cells.
#[test]
fn the_rows_become_columns() {
    let mut st = sheet(&[
        (0, 0, "Paper"),
        (0, 1, "12"),
        (1, 0, "Ink"),
        (1, 1, "30"),
        (2, 1, "=SUM(B1:B2)"),
    ]);
    fill(
        &mut st,
        block((2, 1), (2, 1)),
        Rgb::from_bits(0x00_BF_E3_C8),
    );
    paste(&mut st, block((0, 0), (2, 1)), CellsPart::Turned, at(5, 0));
    let row = |st: &TrameState, r| [0, 1, 2].map(|c| source(st, r, c));
    assert_eq!(row(&st, 5), ["Paper", "Ink", ""]);
    assert_eq!(row(&st, 6), ["12", "30", "=SUM(A7:B7)"]);
    assert_eq!(st.cell_text(at(6, 2)), "42");
    assert!(st.holds_format(at(6, 2)));
}

/// `TRAME-UI-393`: a border stays on the side its cell turns to.
#[test]
fn a_border_turns_with_its_cell() {
    let pen = crate::BorderPen::default();
    let mut cell = ClipboardCell::default();
    cell.style.borders.top = Some(pen);
    cell.style.borders.right = Some(pen);
    let turned = ClipboardPayload {
        cells: vec![cell],
        ..ClipboardPayload::default()
    }
    .turned();
    let borders = turned.cells[0].style.borders;
    assert_eq!((borders.left, borders.bottom), (Some(pen), Some(pen)));
    assert_eq!((borders.top, borders.right), (None, None));
}
