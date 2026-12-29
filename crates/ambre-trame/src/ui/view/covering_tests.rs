//! What a chart hides of the cells under it, and where a new one stands so
//! that it hides none of its own.

use super::*;
use crate::ui::commands as cmd;
use crate::ui::renderer::Pane;
use ambre_draw::testing::DrawOp;

/// The content layer and the overlay of one frame.
fn painted(wired: &mut Wired) -> (RecordingSurface, RecordingSurface) {
    let rig = &mut wired.rig;
    let (mut content, mut overlay) = (RecordingSurface::new(), RecordingSurface::new());
    rig.view
        .paint_content(&mut content, &mut rig.font_cx, &mut rig.cache, None);
    rig.view.paint_overlay(
        &mut overlay,
        &mut rig.font_cx,
        &mut rig.cache,
        &FrameStats::default(),
    );
    (content, overlay)
}

/// The boxes of the charts on the canvas.
fn boxes(wired: &Wired) -> Vec<Rect> {
    let state = &wired.rig.view.state;
    let camera = Pane::SCROLLED.camera(state);
    state
        .floating
        .all()
        .map(|view| camera.transform_rect_bbox(state.floating_rect(view)))
        .collect()
}

/// The marks of the cells the overlay leaves at `at`: each fill and each
/// outline that reaches it under its clip.
fn marks_at(overlay: &RecordingSurface, at: kurbo::Point) -> usize {
    let mut clips: Vec<Rect> = Vec::new();
    let mut marks = 0;
    for op in overlay.ops() {
        let reaches = match op {
            DrawOp::PushClip { rect } => {
                clips.push(*rect);
                false
            }
            DrawOp::PopClip => {
                clips.pop();
                false
            }
            DrawOp::FillRect { rect, .. } => rect.contains(at),
            DrawOp::StrokeRect { rect, width, .. } => {
                let half = width.get() / 2.0;
                rect.inflate(half, half).contains(at) && !rect.inflate(-half, -half).contains(at)
            }
            _ => false,
        };
        marks += usize::from(reaches && clips.iter().all(|clip| clip.contains(at)));
    }
    marks
}

/// `TRAME-UI-390`: the letters of the cells come before the raise, and each
/// chart draws after a raise of its own. A cell under a chart, and a chart
/// under another, then show no letter through it.
#[test]
fn a_chart_hides_the_text_under_it() {
    let mut wired = Wired::filled();
    wired.run(cmd::INSERT_CHART);
    wired.run(cmd::DUPLICATE_CHART);
    let (content, _) = painted(&mut wired);
    let ops = content.ops();
    let raised: Vec<_> = (0..ops.len())
        .filter(|&at| ops[at] == DrawOp::Raise)
        .collect();
    assert_eq!(raised.len(), 2, "one raise for each chart");
    let letters = |ops: &[DrawOp]| {
        ops.iter()
            .filter(|op| matches!(op, DrawOp::Glyphs { .. }))
            .count()
    };
    let cells = &ops[..raised[0]];
    assert!(letters(cells) > 0, "the cells hold text");
    let first = &ops[raised[0]..raised[1]];
    let second = &ops[raised[1]..];
    assert!(letters(first) > 0 && letters(second) > 0);
    assert!(
        matches!(
            first[1],
            DrawOp::PushTransform { .. }
                | DrawOp::FillRect { .. }
                | DrawOp::PushClip { .. }
                | DrawOp::FillPath { .. }
        ),
        "a chart starts right after its raise: {:?}",
        first[1]
    );
}

/// `TRAME-UI-390`: the frame of the active cell, the tint of a selected range
/// and the handle that fills stop at the edge of a chart.
#[test]
fn a_chart_hides_the_marks_of_the_cells() {
    let mut wired = Wired::filled();
    wired.run(cmd::INSERT_CHART);
    wired.rig.key(Key::Escape);
    let chart = boxes(&wired)[0];
    let state = &wired.rig.view.state;
    let sheet = Pane::SCROLLED.camera(state).inverse() * chart.center();
    let axes = crate::ui::renderer::sheet_axes(state);
    let under = CellPos::new(
        axes.row_at(ambre_core::Px::<ambre_core::Surface>::new(sheet.y)),
        axes.col_at(ambre_core::Px::<ambre_core::Surface>::new(sheet.x)),
    );
    wired
        .rig
        .view
        .state
        .select_rect(CellRect::spanning(under, under));
    let frame = wired.rig.view.state.cell_pixel_rect(under).expect("shown");
    let handle = wired.rig.view.state.fill_handle_rect().expect("a handle");
    let (_, overlay) = painted(&mut wired);
    for at in [frame.origin(), frame.center(), handle.center()] {
        assert!(chart.contains(at), "the cell lies under the chart");
        assert_eq!(marks_at(&overlay, at), 0, "{at}");
    }
    // A range that starts in the open cells keeps its tint there.
    wired
        .rig
        .view
        .state
        .select_rect(CellRect::spanning(at(1, 1), under));
    let (_, overlay) = painted(&mut wired);
    let open = wired
        .rig
        .view
        .state
        .cell_pixel_rect(at(1, 1))
        .expect("shown");
    assert_eq!(marks_at(&overlay, open.center()), 1);
    assert_eq!(marks_at(&overlay, frame.center()), 0);
}

/// `TRAME-UI-390`: a cell under a chart opens its editor over it, so the user
/// reads what they type.
#[test]
fn an_open_editor_stands_over_a_chart() {
    let mut wired = Wired::filled();
    wired.run(cmd::INSERT_CHART);
    wired.rig.key(Key::Escape);
    let chart = boxes(&wired)[0];
    let state = &wired.rig.view.state;
    let sheet = Pane::SCROLLED.camera(state).inverse() * chart.center();
    let axes = crate::ui::renderer::sheet_axes(state);
    let under = CellPos::new(
        axes.row_at(ambre_core::Px::<ambre_core::Surface>::new(sheet.y)),
        axes.col_at(ambre_core::Px::<ambre_core::Surface>::new(sheet.x)),
    );
    wired
        .rig
        .view
        .state
        .select_rect(CellRect::spanning(under, under));
    wired.rig.frame();
    assert!(wired.rig.type_text("9"));
    wired.rig.frame();
    let (_, overlay) = painted(&mut wired);
    let field = wired.rig.view.state.cell_pixel_rect(under).expect("shown");
    assert!(chart.contains(field.center()));
    assert!(marks_at(&overlay, field.center()) > 0, "the field shows");
}

/// `TRAME-UI-390`: a chart scrolled under a frozen band hides none of its
/// marks.
#[test]
fn a_chart_passes_under_a_frozen_band() {
    let mut wired = Wired::filled();
    wired.run(cmd::INSERT_CHART);
    wired.rig.key(Key::Escape);
    let x = boxes(&wired)[0].center().x;
    let state = &mut wired.rig.view.state;
    state.frozen.rows = ambre_core::index::Len::<Row>::new(2);
    state.top_row = Pos::<Row>::new(4);
    let sheet = Pane::SCROLLED.camera(state).inverse() * kurbo::Point::new(x, 0.0);
    let col = crate::ui::renderer::sheet_axes(state)
        .col_at(ambre_core::Px::<ambre_core::Surface>::new(sheet.x));
    let held = CellPos::new(ROW_1, col);
    state.select_rect(CellRect::spanning(held, held));
    let frame = state.cell_pixel_rect(held).expect("the band shows it");
    let foot = kurbo::Point::new(x.clamp(frame.x0, frame.x1), frame.y1 - 0.5);
    assert!(
        boxes(&wired)[0].contains(foot),
        "the chart reaches the band"
    );
    let (_, overlay) = painted(&mut wired);
    assert!(marks_at(&overlay, foot) > 0);
}

/// How a chart of `range` stands in a view `width` wide, at 100 %. The box of
/// the chart, the one of its cells, and what the view shows.
fn stood(width: u32, range: CellRect, top: u32) -> (Rect, Rect, Rect) {
    let mut wired = Wired::filled();
    let whole = ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::positive(1.0);
    let _ = wired.rig.view.set_zoom(whole);
    let side = ambre_core::Px::<ambre_core::CanvasCss>::new;
    wired
        .rig
        .view
        .resize(ambre_core::Size::new(side(width), side(600)));
    wired.rig.view.state.top_row = Pos::<Row>::new(top);
    let state = &wired.rig.view.state;
    let axes = crate::ui::renderer::sheet_axes(state);
    let place = state.new_chart_place(range);
    let (first, last) = (range.top_left, range.bottom_right);
    let cells = Rect::new(
        axes.col_x(first.col).get(),
        axes.row_y(first.row).get(),
        axes.col_x(last.col).get() + 1.0,
        axes.row_y(last.row).get() + 1.0,
    );
    (
        crate::render::object_rect(&axes, &place),
        cells,
        Pane::SCROLLED.region(state),
    )
}

/// `TRAME-UI-334`: a new chart covers none of its cells. It stands beside them
/// where the view has the room, else under their last row.
#[test]
fn a_new_chart_never_covers_its_cells() {
    let last_col = CellPos::new(Pos::<Row>::new(9), crate::LAST_COL);
    let to_the_end = CellPos::new(crate::LAST_ROW, COL_1);
    let cases = [
        ("room on the right", 1200, rect(0, 0, 2, 2), 0),
        ("no room on the right", 700, rect(0, 0, 2, 5), 0),
        ("a phone", 390, rect(3, 0, 5, 2), 0),
        ("taller than the view", 390, rect(0, 0, 90, 2), 0),
        ("scrolled past the first row", 1200, rect(0, 0, 90, 2), 40),
        (
            "the last column",
            1200,
            CellRect::spanning(CellPos::ORIGIN, last_col),
            0,
        ),
        (
            "whole columns on a phone",
            390,
            CellRect::spanning(CellPos::ORIGIN, to_the_end),
            0,
        ),
    ];
    for (name, width, range, top) in cases {
        let (chart, cells, shown) = stood(width, range, top);
        assert!(
            chart.intersect(cells).is_zero_area(),
            "{name}: {chart} over {cells}"
        );
        let beside = chart.x0 > cells.x1 && chart.y0 < cells.y1;
        let right = matches!(
            name,
            "room on the right" | "scrolled past the first row" | "whole columns on a phone"
        );
        assert_eq!(beside, right, "{name}: {chart}, {cells}");
        if name != "whole columns on a phone" {
            assert!(chart.x0 >= shown.x0 && chart.x1 <= shown.x1, "{name}");
        }
    }
}

/// `TRAME-UI-334`: a chart under its cells comes into view whole, and its
/// first cells stay in view when both fit.
#[test]
fn a_new_chart_on_a_phone_comes_into_view() {
    let mut wired = Wired::filled();
    let whole = ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::positive(1.0);
    let _ = wired.rig.view.set_zoom(whole);
    let side = ambre_core::Px::<ambre_core::CanvasCss>::new;
    wired
        .rig
        .view
        .resize(ambre_core::Size::new(side(390), side(420)));
    wired.pump();
    wired.run(cmd::INSERT_CHART);
    let state = &wired.rig.view.state;
    let shown = Pane::SCROLLED.region(state);
    let chart = state.floating_rect(
        state
            .floating
            .selected()
            .expect("the new chart is selected"),
    );
    assert!(
        chart.y0 >= shown.y0 && chart.y1 <= shown.y1,
        "{chart} {shown}"
    );
    assert!(state.top_row <= ROW_1, "its cells still show");
    assert!(
        chart.x0 > shown.x0 && chart.x1 < shown.x1,
        "its handles show"
    );
}
