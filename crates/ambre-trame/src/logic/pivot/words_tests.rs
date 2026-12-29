use ambre_core::index::Pos;

use super::*;
use crate::TrameCommand;
use crate::logic::formula::ACTIVE_SHEET;
use crate::logic::pivot::live::tests::{
    by_region, column, orders, read_in_french, select, view, write,
};
use crate::logic::test_support::at;
use crate::message::{
    CellFormat, PivotArea, PivotField, PivotFigure, PivotPart, PivotShare, PivotWrite, StylePatch,
};

/// What each cell of `cells` shows on the screen.
fn seen<const N: usize>(state: &TrameState, cells: [(u32, u32); N]) -> [String; N] {
    let forms = state.shown_forms();
    cells.map(|(row, col)| state.displayed_text(at(row, col), &forms))
}

fn face(state: &TrameState, at: CellPos) -> Face {
    let own = CellStyle::default();
    let face = state.pivot_face(ACTIVE_SHEET, at, &own, state.language);
    face.expect("a table stands there")
}

fn style(state: &mut TrameState, at: CellPos, patch: StylePatch) {
    select(state, crate::message::CellRect::cell(at));
    state.handle_command(TrameCommand::SetCellStyle { patch });
}

#[test]
fn a_table_reads_in_the_language_of_its_reader() {
    let mut state = orders(1);
    by_region(&mut state, at(0, 4));
    let titles = [(0, 4), (0, 5), (3, 4)];
    assert_eq!(seen(&state, titles), ["Region", "Sum of Amount", "Total"]);
    state.handle_command(TrameCommand::SetLanguage {
        language: Locale::Fr,
    });
    assert_eq!(seen(&state, titles), ["Region", "Somme de Amount", "Total"]);
}

#[test]
fn a_group_of_dates_shows_the_name_of_its_month_and_its_quarter() {
    let mut state = orders(1);
    read_in_french(&mut state);
    state.enter_text(Pos::ZERO, Pos::ZERO, "Date");
    for (row, day) in ["01/02/2026", "02/05/2026", "09/02/2026", ""]
        .into_iter()
        .enumerate()
    {
        state.enter_text(Pos::from_usize(row + 1), Pos::ZERO, day);
    }
    let id = by_region(&mut state, at(0, 4));
    let date = column(&state, 0);
    let part_of = |state: &mut TrameState, from: PivotPart, part: PivotPart| {
        let field = PivotField {
            column: date.clone(),
            part: from,
        };
        write(
            state,
            PivotWrite::PartOf {
                id: id.clone(),
                field,
                part,
            },
        );
    };
    let held = view(&state).rows[0].field.part;
    part_of(&mut state, held, PivotPart::Month);
    let rows = [(0, 4), (1, 4), (2, 4), (3, 4)];
    assert_eq!(
        seen(&state, rows),
        ["Date by month", "February", "May", "(empty)"]
    );
    state.handle_command(TrameCommand::SetLanguage {
        language: Locale::Fr,
    });
    assert_eq!(
        seen(&state, rows),
        ["Date par mois", "février", "mai", "(vide)"]
    );
    part_of(&mut state, PivotPart::Month, PivotPart::Quarter);
    assert_eq!(
        seen(&state, rows),
        ["Date par trimestre", "T1", "T2", "(vide)"]
    );
}

#[test]
fn a_figure_takes_the_format_of_its_column_unless_its_cell_has_one() {
    let mut state = orders(1);
    by_region(&mut state, at(0, 4));
    let two = Bounded::<Decimals>::new(2);
    let decimals = StylePatch {
        format: Some(CellFormat::Number),
        decimals: Some(two),
        ..StylePatch::default()
    };
    style(&mut state, at(1, 2), decimals);
    assert_eq!(seen(&state, [(1, 5), (3, 5)]), ["15.00", "36.00"]);
    let percent = StylePatch {
        format: Some(CellFormat::Percent),
        ..StylePatch::default()
    };
    style(&mut state, at(1, 5), percent);
    assert_eq!(seen(&state, [(1, 5), (3, 5)]), ["1500%", "36.00"]);
}

#[test]
fn a_share_reads_as_a_part_of_the_whole() {
    let mut state = orders(1);
    let id = by_region(&mut state, at(0, 4));
    let value = view(&state).values[0].id.clone();
    write(
        &mut state,
        PivotWrite::SetValue {
            id,
            value,
            figure: PivotFigure::Sum,
            share: PivotShare::OfTotal,
        },
    );
    assert_eq!(
        seen(&state, [(0, 5), (1, 5), (3, 5)]),
        ["Sum of Amount, share", "41.7%", "100.0%"]
    );
}

#[test]
fn the_titles_and_the_totals_stand_out() {
    let mut state = orders(1);
    let id = by_region(&mut state, at(0, 4));
    let product = column(&state, 1);
    write(
        &mut state,
        PivotWrite::AddField {
            id,
            column: product,
            area: PivotArea::Rows,
        },
    );
    let title = face(&state, at(0, 6));
    assert_eq!(title.ground, CellGround::Header);
    assert_eq!(title.weight, Weight::Bold);
    assert_eq!(title.style.h_align, CellHAlign::Right);
    // The line of a region with its subtotal, then one of its products.
    assert_eq!(face(&state, at(1, 4)).weight, Weight::Bold);
    assert_eq!(face(&state, at(2, 5)).weight, Weight::Regular);
    let total = face(&state, at(7, 6));
    assert_eq!(total.weight, Weight::Bold);
    assert!(total.style.borders.top.is_some());
    assert_eq!(total.ground, CellGround::Sheet);
}

// The faces come from the disk, which the browser has not.
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn a_title_longer_than_its_column_takes_two_lines() {
    let mut state = orders(1);
    state.load_faces(&crate::logic::auto_height::tests::faces());
    by_region(&mut state, at(8, 4));
    let mut height = |row: u32| {
        let row = Pos::new(row);
        let asked = state.asked_heights(ambre_core::index::Span::new(row, row.next()));
        asked.rows[0].1
    };
    assert!(height(8).is_some(), "the line of the titles is taller");
    assert_eq!(height(9), None, "a line of figures keeps its height");
}
