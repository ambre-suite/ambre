//! The viewport's state machine: the request window, the eviction, the
//! version guard and the metric adoption, driven without a view.

use super::super::{COL_WIDTH, PADDING_COLS, PADDING_ROWS, ROW_HEIGHT};
use super::*;
use crate::TrameCommand;
use ambre_client_core::cover::Clearance;
use ambre_core::Flag as _;
use ambre_core::index::{Delta, Len, Pos};
use ambre_core::{Css, Doc, Px, Surface};

/// A cell at `(row, col)`, hidden by the filter when `filtered`.
fn cell(row: u32, col: u32, filtered: crate::message::RowFilter) -> DisplayCell {
    DisplayCell {
        row: Pos::<Row>::new(row),
        col: Pos::<Col>::new(col),
        text: format!("{row}"),
        is_filtered: filtered,
        ..Default::default()
    }
}

/// An answer carrying these cells, with no size of its own.
fn answer(version: u64, cells: Vec<DisplayCell>) -> TrameEvent {
    TrameEvent::ViewportData {
        version: ambre_core::Seq::nth(version),
        row_start: Pos::<Row>::new(0),
        col_start: Pos::<Col>::new(0),
        col_widths: vec![],
        row_heights: vec![],
        frozen: crate::message::FrozenView::default(),
        filtered: None,
        cells,
    }
}

/// The window one request names, as `(row_start, row_end, col_start, col_end)`.
fn window(cmd: TrameCommand) -> (u32, u32, u32, u32) {
    match cmd {
        TrameCommand::ScrollViewport {
            row_start,
            row_end,
            col_start,
            col_end,
            ..
        } => (
            row_start.get(),
            row_end.get(),
            col_start.get(),
            col_end.get(),
        ),
        other => panic!("not a viewport request: {other:?}"),
    }
}

/// `TRAME-UI-004`: the request is the screen plus a bounded padding. A
/// hidden row far above the screen stretches nothing.
#[test]
fn a_scroll_requests_the_screen_and_a_bounded_padding() {
    let mut state = TrameUiState::new(Px::<Surface>::new(800.0), Px::<Surface>::new(600.0));
    state.on_viewport_data(answer(
        0,
        (0..300)
            .map(|row| cell(row, 0, crate::message::RowFilter::Filtered))
            .collect(),
    ));
    assert!(state.scroll_by(Delta::<Row>::new(1_000), Delta::<Col>::new(0)));
    let (row_start, row_end, col_start, col_end) = window(state.scroll_viewport_cmd());
    let pad = state.viewport_rows.max(PADDING_ROWS);
    // A screen holds one partial row past `viewport_rows`.
    let rows_on_screen = (state.viewport_rows + Len::<Row>::new(1)).get();
    assert_eq!(row_start, (state.top_row - pad).get());
    let pad = pad.get();
    assert!(
        row_end - row_start <= 2 * pad + rows_on_screen,
        "{row_start}..={row_end} for a screen of {rows_on_screen} rows"
    );
    assert!(
        row_end >= (state.top_row + state.viewport_rows).get(),
        "the screen is covered"
    );
    let cols_on_screen = (state.viewport_cols + Len::<Col>::new(1)).get();
    assert_eq!(col_start, 0);
    assert!(col_end - col_start <= 2 * PADDING_COLS.get() + cols_on_screen);
}

/// `TRAME-UI-024`: after a request the cache holds no cell outside its window.
#[test]
fn a_scroll_evicts_every_cell_outside_the_window() {
    let mut state = TrameUiState::new(Px::<Surface>::new(800.0), Px::<Surface>::new(600.0));
    state.on_viewport_data(answer(
        0,
        vec![
            cell(0, 0, crate::message::RowFilter::Shown),
            cell(0, 200, crate::message::RowFilter::Shown),
        ],
    ));
    state.on_viewport_data(answer(
        1,
        vec![cell(5_000, 0, crate::message::RowFilter::Shown)],
    ));
    assert!(state.scroll_by(Delta::<Row>::new(5_000), Delta::<Col>::new(0)));
    let (row_start, row_end, col_start, col_end) = window(state.scroll_viewport_cmd());
    assert!(
        state.cell_cache.contains_key(&at(5_000, 0)),
        "the screen stays"
    );
    for &CellPos { row, col } in state.cell_cache.keys() {
        let (row, col) = (row.get(), col.get());
        assert!(
            (row_start..=row_end).contains(&row) && (col_start..=col_end).contains(&col),
            "({row}, {col}) outside {row_start}..={row_end} x {col_start}..={col_end}"
        );
    }
}

/// `TRAME-UI-145`: a scroll moves the origin and nothing the user selected.
#[test]
fn a_scroll_keeps_the_active_cell_and_the_selection() {
    let mut state = TrameUiState::new(Px::<Surface>::new(800.0), Px::<Surface>::new(600.0));
    state.selection = Selection {
        anchor: CellPos::new(Pos::<Row>::new(2), Pos::<Col>::new(1)),
        corner: CellPos::new(Pos::<Row>::new(4), Pos::<Col>::new(3)),
        extra: Vec::new(),
        kind: SelKind::Cells,
        ..Selection::default()
    };
    let before = state.selection.clone();
    assert!(state.scroll_by(Delta::<Row>::new(500), Delta::<Col>::new(40)));
    state.scroll_viewport_cmd();
    assert!(state.scroll_by(Delta::<Row>::new(-200), Delta::<Col>::new(-10)));
    assert_eq!(state.selection, before);
    assert_eq!(
        (state.active_row(), state.active_col()),
        (Pos::<Row>::new(2), Pos::<Col>::new(1))
    );
}

/// `TRAME-UI-148`: a size an answer reports at the default reads as the
/// default, not as the size the axis held before.
#[test]
fn a_default_size_in_an_answer_clears_the_stored_one() {
    let mut state = TrameUiState::new(Px::<Surface>::new(800.0), Px::<Surface>::new(600.0));
    let sized = |version, width: f64, height: f64| TrameEvent::ViewportData {
        version,
        row_start: Pos::<Row>::new(3),
        col_start: Pos::<Col>::new(2),
        col_widths: vec![ambre_core::Px::<ambre_core::Doc>::new(width as f32)],
        row_heights: vec![ambre_core::Px::<ambre_core::Doc>::new(height as f32)],
        frozen: crate::message::FrozenView::default(),
        filtered: None,
        cells: vec![],
    };
    state.on_viewport_data(sized(ambre_core::Seq::ZERO, 200.0, 45.0));
    assert_eq!(state.col_width_of(Pos::<Col>::new(2)).get(), 200.0);
    assert_eq!(state.row_height_of(Pos::<Row>::new(3)).get(), 45.0);
    let (width, height) = (f64::from(COL_WIDTH.get()), f64::from(ROW_HEIGHT.get()));
    state.on_viewport_data(sized(ambre_core::Seq::nth(1), width, height));
    assert_eq!(state.col_width_of(Pos::<Col>::new(2)).get(), width);
    assert_eq!(state.row_height_of(Pos::<Row>::new(3)).get(), height);
    assert!(
        !state.col_widths.contains_key(&Pos::<Col>::new(2))
            && !state.row_heights.contains_key(&Pos::<Row>::new(3))
    );
}

/// `TRAME-UI-149`: an answer writes the caches and leaves the origin where
/// the user put it.
#[test]
fn an_answer_does_not_move_the_scroll_origin() {
    let mut state = TrameUiState::new(Px::<Surface>::new(800.0), Px::<Surface>::new(600.0));
    assert!(state.scroll_by(Delta::<Row>::new(120), Delta::<Col>::new(7)));
    let origin = (state.top_row, state.left_col);
    state.on_viewport_data(answer(
        0,
        (0..400)
            .map(|row| cell(row, 0, crate::message::RowFilter::from_bool(row % 2 == 0)))
            .collect(),
    ));
    assert_eq!((state.top_row, state.left_col), origin);
}

/// The rectangle from `(r0, c0)` to `(r1, c1)`.
fn rect(r0: u32, c0: u32, r1: u32, c1: u32) -> crate::CellRect {
    crate::CellRect::spanning(
        crate::CellPos::new(Pos::<Row>::new(r0), Pos::<Col>::new(c0)),
        crate::CellPos::new(Pos::<Row>::new(r1), Pos::<Col>::new(c1)),
    )
}

/// `TRAME-UI-184`: a ranged change re-fetches the cells of its range the
/// window shows, and evicts nothing. A change outside the window re-fetches
/// nothing.
#[test]
fn a_ranged_change_refetches_only_its_part_of_the_window() {
    let mut state = TrameUiState::new(Px::<Surface>::new(800.0), Px::<Surface>::new(600.0));
    let full = state.scroll_viewport_cmd();
    let TrameCommand::ScrollViewport { version: asked, .. } = full else {
        panic!("a viewport request");
    };
    let (_, row_end, _, col_end) = window(full);
    state.on_viewport_data(answer(
        asked.get(),
        vec![cell(0, 0, crate::message::RowFilter::Shown)],
    ));
    let cmd = state
        .range_viewport_cmd(rect(2, 1, row_end + 50, 1), asked)
        .expect("the window shows part of the range");
    assert_eq!(window(cmd), (2, row_end, 1, 1), "the part the window shows");
    assert!(
        state.cell_cache.contains_key(&crate::CellPos::ORIGIN),
        "a ranged request evicts nothing"
    );
    assert!(
        state
            .range_viewport_cmd(rect(row_end + 1, 0, row_end + 9, col_end), asked)
            .is_none(),
        "a change below the window re-fetches nothing"
    );
}

/// `TRAME-UI-184`: a request for the whole window sent after the change
/// reaches the Logic thread after it. Its answer shows the change, and no
/// ranged request goes out.
#[test]
fn a_later_window_request_carries_a_ranged_change() {
    let mut state = TrameUiState::new(Px::<Surface>::new(800.0), Px::<Surface>::new(600.0));
    let TrameCommand::ScrollViewport {
        version: served, ..
    } = state.scroll_viewport_cmd()
    else {
        panic!("a viewport request");
    };
    let _later = state.scroll_viewport_cmd();
    assert!(state.range_viewport_cmd(rect(0, 0, 3, 3), served).is_none());
}

/// An answer of version `version` that carries `cells` and freezes `rows`
/// rows and `cols` columns.
fn frozen_answer(version: u64, cells: Vec<DisplayCell>, rows: u32, cols: u32) -> TrameEvent {
    TrameEvent::ViewportData {
        version: ambre_core::Seq::nth(version),
        row_start: Pos::<Row>::new(0),
        col_start: Pos::<Col>::new(0),
        col_widths: vec![],
        row_heights: vec![],
        frozen: crate::message::FrozenView {
            pane: crate::message::FrozenPane {
                rows: Len::<Row>::new(rows),
                cols: Len::<Col>::new(cols),
            },
            ..crate::message::FrozenView::default()
        },
        filtered: None,
        cells,
    }
}

/// `TRAME-UI-193`: an adopted pane moves the scroll origin out of its
/// bands, and no scroll, however far back, brings it in again.
#[test]
fn the_scroll_origin_never_enters_a_frozen_band() {
    let mut state = TrameUiState::new(Px::<Surface>::new(800.0), Px::<Surface>::new(600.0));
    state.on_viewport_data(frozen_answer(0, vec![], 3, 2));
    assert_eq!(
        (state.top_row.get(), state.left_col.get()),
        (3, 2),
        "the origin leaves the bands it sat in"
    );
    assert!(state.scroll_by(Delta::<Row>::new(40), Delta::<Col>::new(9)));
    assert!(state.scroll_by(Delta::<Row>::new(-1_000), Delta::<Col>::new(-1_000)));
    assert_eq!((state.top_row.get(), state.left_col.get()), (3, 2));
    assert!(!state.scroll_by(Delta::<Row>::new(-1), Delta::<Col>::new(-1)));
}

/// `TRAME-UI-192`, the view half: a scroll far from the first line keeps
/// the cells of the frozen bands it shows, and evicts the rest.
#[test]
fn a_scroll_keeps_the_frozen_bands_in_the_cache() {
    use crate::message::RowFilter::Shown as Unfiltered;
    let mut state = TrameUiState::new(Px::<Surface>::new(800.0), Px::<Surface>::new(600.0));
    state.on_viewport_data(frozen_answer(
        0,
        vec![
            cell(0, 0, Unfiltered),
            cell(0, 3, Unfiltered),
            cell(5, 0, Unfiltered),
            cell(5, 3, Unfiltered),
        ],
        1,
        1,
    ));
    assert!(state.scroll_by(Delta::<Row>::new(2_000), Delta::<Col>::new(0)));
    let _ = state.scroll_viewport_cmd();
    let at = |row, col| CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(col));
    assert!(state.cell_cache.contains_key(&at(0, 0)), "the corner stays");
    assert!(
        state.cell_cache.contains_key(&at(0, 3)),
        "the top band stays"
    );
    assert!(
        !state.cell_cache.contains_key(&at(5, 0)),
        "a left band row off screen goes"
    );
    assert!(
        !state.cell_cache.contains_key(&at(5, 3)),
        "a scrolled cell goes"
    );
}

/// `TRAME-UI-192`: a change a peer made in a frozen band the window does not
/// hold re-fetches the window, whose answer carries the band.
#[test]
fn a_change_in_a_frozen_band_re_fetches_the_window() {
    let mut state = TrameUiState::new(Px::<Surface>::new(800.0), Px::<Surface>::new(600.0));
    state.on_viewport_data(frozen_answer(0, vec![], 1, 0));
    assert!(state.scroll_by(Delta::<Row>::new(2_000), Delta::<Col>::new(0)));
    let full = window(state.scroll_viewport_cmd());
    let at = |row, col| CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(col));
    let served = ambre_core::Seq::nth(100);
    let header = CellRect::spanning(at(0, 2), at(0, 2));
    let cmd = state.range_viewport_cmd(header, served);
    assert_eq!(cmd.map(window), Some(full));
    let unseen = CellRect::spanning(at(40, 2), at(40, 2));
    assert!(state.range_viewport_cmd(unseen, served).is_none());
}

/// The grid of a laptop screen, at a hundred per cent.
fn laptop() -> TrameUiState {
    TrameUiState::new(Px::<Surface>::new(1200.0), Px::<Surface>::new(700.0))
}

fn at(row: u32, col: u32) -> CellPos {
    CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(col))
}

/// `ZOOM-007`, `ZOOM-010`: a zoom to the selection shows every cell of it
/// whole, inside the grid's range, its top-left cell first. The selection
/// stays as it was.
#[test]
fn a_zoom_to_the_selection_shows_it_whole_and_keeps_it() {
    for (from, to) in [
        ((40, 3), (44, 5)),
        ((100, 20), (102, 21)),
        ((7, 0), (30, 12)),
    ] {
        let mut grid = laptop();
        grid.select(at(from.0, from.1));
        grid.select_extend(at(to.0, to.1));
        let selection = grid.selection.clone();
        grid.zoom_to_selection(Clearance::default());
        assert_eq!(grid.selection, selection, "the selection stays");
        let range = TrameUiState::ZOOM_RANGE;
        assert!(grid.zoom >= range.floor() && grid.zoom <= range.ceiling());
        assert_eq!((grid.top_row.get(), grid.left_col.get()), (from.0, from.1));
        for corner in [at(from.0, from.1), at(to.0, to.1)] {
            let shown = grid.cell_pixel_rect(corner).expect("on screen");
            let whole = shown.width() >= grid.col_width_of(corner.col).get() - 1e-6
                && shown.height() >= grid.row_height_of(corner.row).get() - 1e-6
                && shown.x1 <= 1200.0 + 1e-6
                && shown.y1 <= grid.grid_bottom().get() + 1e-6;
            assert!(
                whole || grid.zoom == range.floor(),
                "{corner:?} shows whole: {shown:?} at {:?}",
                grid.zoom
            );
        }
    }
}

/// `CHROME-278`, `ZOOM-010`: Fit to window shows the used range whole from
/// the first cell, inside the grid's range. A selection elsewhere stays as
/// it was, and the view starts at the first cell whatever it showed before.
#[test]
fn fit_to_window_shows_the_used_range_from_the_first_cell() {
    for last in [(4, 2), (60, 9), (12, 40)] {
        let mut grid = laptop();
        grid.select(at(500, 30));
        grid.top_row = Pos::<Row>::new(480);
        grid.left_col = Pos::<Col>::new(25);
        let selection = grid.selection.clone();
        let used = CellRect::spanning(at(2, 1), at(last.0, last.1));
        grid.fit_to_window(used, Clearance::default());
        assert_eq!(grid.selection, selection, "the selection stays");
        let range = TrameUiState::ZOOM_RANGE;
        assert!(grid.zoom >= range.floor() && grid.zoom <= range.ceiling());
        assert_eq!((grid.top_row.get(), grid.left_col.get()), (0, 0));
        // At the floor, a range too large for the screen runs past it, and
        // its last cell can lie off screen.
        let corner = at(last.0, last.1);
        let shown = grid.cell_pixel_rect(corner);
        let whole = shown.is_some_and(|shown| {
            shown.x1 <= 1200.0 + 1e-6 && shown.y1 <= grid.grid_bottom().get() + 1e-6
        });
        assert!(
            whole || grid.zoom == range.floor(),
            "{corner:?} shows whole: {shown:?} at {:?}",
            grid.zoom
        );
    }
}

/// `ZOOM-011`: a zoom to the selection lands it whole inside the part of
/// the canvas that the floating surfaces leave clear. The phone sheet takes
/// the bottom strip, and the call bubble may take any edge.
#[test]
fn a_fit_lands_clear_of_the_floating_surfaces() {
    let strips = |left: f32, top: f32, right: f32, bottom: f32| Clearance {
        left: Px::<Css>::new(left),
        top: Px::<Css>::new(top),
        right: Px::<Css>::new(right),
        bottom: Px::<Css>::new(bottom),
    };
    let phone = (390.0, 700.0);
    let laptop_size = (1200.0, 700.0);
    let mut checked = 0;
    for (size, clear) in [
        (phone, strips(0.0, 0.0, 0.0, 320.0)),
        (laptop_size, strips(0.0, 0.0, 0.0, 0.0)),
        (laptop_size, strips(0.0, 0.0, 0.0, 280.0)),
        (laptop_size, strips(0.0, 0.0, 300.0, 0.0)),
        (laptop_size, strips(260.0, 0.0, 0.0, 0.0)),
        (laptop_size, strips(0.0, 180.0, 0.0, 0.0)),
        (laptop_size, strips(230.0, 150.0, 0.0, 0.0)),
    ] {
        for (from, to) in [
            ((40, 9), (44, 11)),
            ((100, 20), (102, 21)),
            ((60, 6), (90, 14)),
        ] {
            let mut grid =
                TrameUiState::new(Px::<Surface>::new(size.0), Px::<Surface>::new(size.1));
            grid.select(at(from.0, from.1));
            grid.select_extend(at(to.0, to.1));
            let selection = grid.selection.clone();
            grid.zoom_to_selection(clear);
            assert_eq!(grid.selection, selection, "the selection stays");
            if grid.zoom == TrameUiState::ZOOM_RANGE.floor() {
                continue;
            }
            let first = grid.cell_pixel_rect(at(from.0, from.1)).expect("on screen");
            let last = grid.cell_pixel_rect(at(to.0, to.1)).expect("on screen");
            let eps = 1e-6;
            let room = (
                f64::from(clear.left.get()),
                f64::from(clear.top.get()),
                size.0 - f64::from(clear.right.get()),
                size.1 - f64::from(clear.bottom.get()),
            );
            assert!(
                first.x0 >= room.0 - eps
                    && first.y0 >= room.1 - eps
                    && last.x1 <= room.2 + eps
                    && last.y1 <= room.3 + eps,
                "{from:?}..{to:?} lands in {room:?}: {first:?} {last:?} at {:?}",
                grid.zoom
            );
            checked += 1;
        }
    }
    // The floor exempts a case, so the cases checked must cover most.
    assert!(checked >= 18, "{checked} cases checked");
}

/// `ZOOM-007`: a range larger than the floor can show stops at the floor,
/// and one cell stops at the ceiling.
#[test]
fn a_zoom_to_the_selection_clamps_to_the_grid_range() {
    let mut grid = laptop();
    grid.select(at(0, 0));
    grid.select_extend(at(5000, 200));
    grid.zoom_to_selection(Clearance::default());
    assert_eq!(grid.zoom, TrameUiState::ZOOM_RANGE.floor());
    let mut grid = laptop();
    grid.select(at(3, 3));
    grid.zoom_to_selection(Clearance::default());
    assert_eq!(grid.zoom, TrameUiState::ZOOM_RANGE.ceiling());
}

/// `TRAME-UI-196` to `TRAME-UI-199`: the grid of the shared chrome mockup.
/// At zoom 1, a column never resized takes 92 px and a row 26 px. The row
/// strip takes 40 px and the column strip 26 px. B2 starts one strip and one
/// cell in.
#[test]
fn the_grid_lays_the_cells_and_strips_of_the_mockup() {
    let state = TrameUiState::new(Px::<Surface>::new(800.0), Px::<Surface>::new(600.0));
    assert_eq!((COL_WIDTH.get(), ROW_HEIGHT.get()), (92.0, 26.0));
    assert_eq!(
        (state.header_w().get(), state.header_h().get()),
        (40.0, 26.0)
    );
    let b2 = state
        .cell_pixel_rect(crate::CellPos::new(Pos::new(1), Pos::new(1)))
        .expect("B2 is on screen");
    assert_eq!((b2.x0, b2.y0), (40.0 + 92.0, 26.0 + 26.0));
    assert_eq!((b2.width(), b2.height()), (92.0, 26.0));
}

/// The row strip fits the number of its lowest shown row, and keeps its floor
/// of 40 px while five digits fit it (`TRAME-UI-198`).
#[test]
fn the_row_strip_fits_its_lowest_number_and_keeps_its_floor() {
    let mut state = TrameUiState::new(Px::<Surface>::new(800.0), Px::<Surface>::new(600.0));
    assert_eq!(state.header_w().get(), 40.0, "row 23 fits the floor");
    state.top_row = Pos::<Row>::new(99_970);
    assert_eq!(state.header_w().get(), 40.0, "row 99 993 fits the floor");
    state.top_row = crate::LAST_ROW;
    let six = f64::from(crate::HEADER_DIGIT.get()) * 6.0 + 8.0;
    assert_eq!(state.header_w().get(), six, "row 100 000 widens the strip");
    assert!(six > 40.0);
    assert!(state.set_zoom(ambre_core::Scale::positive(2.0)));
    assert!(
        (state.header_w().get() - six * 2.0).abs() < 1e-9,
        "the strip zooms"
    );
    let b = state
        .cell_pixel_rect(crate::CellPos::new(crate::LAST_ROW, Pos::new(0)))
        .expect("A100000 is on screen");
    assert!(
        (b.x0 - six * 2.0).abs() < 1e-9,
        "the cells start past the strip"
    );
}

/// An answer that gives the rows from `first` these heights.
fn heights(version: u64, first: u32, row_heights: Vec<f32>) -> TrameEvent {
    TrameEvent::ViewportData {
        version: ambre_core::Seq::nth(version),
        row_start: Pos::<Row>::new(first),
        col_start: Pos::<Col>::new(0),
        col_widths: vec![],
        row_heights: row_heights.into_iter().map(Px::<Doc>::new).collect(),
        frozen: crate::message::FrozenView::default(),
        filtered: None,
        cells: vec![],
    }
}

/// Whether `row` shows whole between the header strip and the bottom edge.
fn shows_whole(state: &TrameUiState, row: Pos<Row>) -> bool {
    state.row_y(row) >= state.header_h()
        && state.row_y(row) + state.row_height_of(row) <= state.grid_bottom()
}

/// `TRAME-UI-274`: a step and a page keep the active cell on screen under
/// tall rows, and a page skips none of them.
#[test]
fn a_move_keeps_the_active_cell_on_screen_under_tall_rows() {
    let mut state = TrameUiState::new(Px::<Surface>::new(800.0), Px::<Surface>::new(600.0));
    state.on_viewport_data(heights(0, 0, vec![100.0; 120]));
    for _ in 0..12 {
        state.move_cursor(
            Delta::<Row>::new(1),
            Delta::<Col>::ZERO,
            ambre_commands::SelectionMode::Move,
        );
        assert!(shows_whole(&state, state.active_cell().row));
    }
    let from = state.active_cell().row;
    let page = state.page_from(from, ambre_core::StepDirection::Forward);
    assert_eq!(page.get(), 5, "six hundred pixels less the strip");
    assert_eq!(
        state.page_from(from, ambre_core::StepDirection::Backward),
        page
    );
    // A uniform grid keeps the page it had.
    let far = Pos::<Row>::new(500);
    assert_eq!(
        state.page_from(far, ambre_core::StepDirection::Forward),
        state.viewport_rows
    );
}

/// `TRAME-UI-274`: a jump lands on rows whose heights are not known yet.
/// Their answer follows the cell once. Later heights leave the scroll where
/// the reader has it, and so does an answer after a scroll by hand.
#[test]
fn a_late_height_follows_a_jump_and_nothing_else() {
    let mut state = TrameUiState::new(Px::<Surface>::new(800.0), Px::<Surface>::new(600.0));
    let target = CellPos::new(Pos::<Row>::new(500), Pos::<Col>::ZERO);
    let moved = state.move_to(target, ambre_commands::SelectionMode::Move);
    assert!(moved.is_some_and(|m| m.scroll.is_some()));
    let follow = state.on_viewport_data(heights(9, 440, vec![100.0; 100]));
    assert!(follow.is_some(), "the scroll follows the cell");
    assert!(shows_whole(&state, target.row));
    // The same heights again: the jump is over.
    assert!(
        state
            .on_viewport_data(heights(9, 440, vec![100.0; 100]))
            .is_none()
    );
    // A peer edits a row above the screen, then one on it: the top row stays
    // at the top edge.
    let (top, y) = (state.top_row, state.row_y(state.top_row));
    assert!(
        state
            .on_viewport_data(heights(10, 440, vec![300.0; 100]))
            .is_none()
    );
    assert_eq!((state.top_row, state.row_y(top)), (top, y));
}

/// `TRAME-UI-264`: the heights kept stay bounded over a long sheet of tall
/// rows, and those of the window stay among them.
#[test]
fn the_kept_heights_stay_bounded_over_a_long_scroll() {
    let mut state = TrameUiState::new(Px::<Surface>::new(800.0), Px::<Surface>::new(600.0));
    for screen in 0..100 {
        state.show_from(Pos::<Row>::new(screen * 60), Pos::<Col>::ZERO);
        state.scroll_viewport_cmd();
        let first = (screen * 60).saturating_sub(30);
        state.on_viewport_data(heights(u64::from(screen) + 1, first, vec![100.0; 90]));
    }
    assert!(state.row_heights.len() <= 2_048 + 90);
    assert!(state.row_heights.contains_key(&state.top_row));
}
