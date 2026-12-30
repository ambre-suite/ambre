use super::*;
use crate::CellPos;
use crate::render::TextPass;
use ambre_core::index::{Delta, Pos};

fn pointer(x: f64, y: f64) -> ambre_core::Point<ambre_core::Px<ambre_core::View>> {
    ambre_core::Point::new(
        ambre_core::Px::<ambre_core::View>::new(x as f32),
        ambre_core::Px::<ambre_core::View>::new(y as f32),
    )
}
// Header strip metrics: only the tests still reference the raw constants
// (production code goes through `state.header_w()` / `header_h()`).
use super::grid::{HEADER_HEIGHT, HEADER_WIDTH};
use ambre_canvas::{TextCache, Theme};
use ambre_draw::FontContext;
use ambre_draw::testing::{DrawOp, FixedClock, RecordingSurface};

use super::super::grid::CellData;
use crate::logic::test_support::{at, rect, span};
use crate::{Col, Row};

/// A view state large enough to expose several rows/cols, with the given
/// cells pre-populated in the cache.
fn fixture(cells: &[(u32, u32, &str)]) -> TrameUiState {
    let mut state = TrameUiState::new(Px::<Surface>::new(800.0), Px::<Surface>::new(600.0));
    for &(row, col, text) in cells {
        state.cell_cache.insert(
            CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(col)),
            CellData {
                text: text.to_owned(),
                raw: crate::logic::formula::text::CellText::<
                    crate::logic::formula::text::DisplayForm,
                >::new(text.to_owned()),
                ..Default::default()
            },
        );
    }
    state
}

/// `TRAME-UI-143`: the rect the renderer lays a cell in is the rect hit
/// testing walks, under zoom, resized axes, hidden rows and a scroll. Its
/// centre hit-tests back to the same cell.
#[test]
fn the_drawn_cell_is_the_hit_tested_cell() {
    let mut state = fixture(&[]);
    assert!(state.set_zoom(ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::positive(1.25)));
    state.col_widths.insert(
        Pos::<Col>::new(4),
        ambre_core::Px::<ambre_core::Doc>::new(150.0),
    );
    state.col_widths.insert(
        Pos::<Col>::new(6),
        ambre_core::Px::<ambre_core::Doc>::new(30.0),
    );
    state.row_heights.insert(
        Pos::<Row>::new(13),
        ambre_core::Px::<ambre_core::Doc>::new(44.0),
    );
    state.hidden_rows = vec![Pos::<Row>::new(12), Pos::<Row>::new(15)];
    assert!(state.scroll_by(Delta::<Row>::new(10), Delta::<Col>::new(3)));
    let layout = screen_layout(&state);
    let mut checked = 0;
    for row in 10..22 {
        for col in 3..9 {
            let Some((x, y, w, h)) = state
                .cell_pixel_rect(CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(col)))
                .map(|r| (r.x0, r.y0, r.width(), r.height()))
            else {
                assert!(
                    layout.is_hidden(Pos::<Row>::new(row)),
                    "({row}, {col}) is drawn and not hit"
                );
                continue;
            };
            let drawn = layout.cell_rect(CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(col)));
            for (a, b) in [
                (x, drawn.x0),
                (y, drawn.y0),
                (w, drawn.width()),
                (h, drawn.height()),
            ] {
                assert!((a - b).abs() < 1e-9, "({row}, {col}): hit {a} drawn {b}");
            }
            let centre = drawn.center();
            assert_eq!(
                state.cell_at(pointer(centre.x, centre.y)),
                Some(at(row, col))
            );
            checked += 1;
        }
    }
    assert!(checked > 40, "{checked} cells compared");
}

/// `TRAME-UI-192`: under a frozen pane, a scroll leaves each frozen cell
/// where it was drawn and hit-tested. A scrolled cell is drawn where hit
/// testing finds it, past the frozen band.
#[test]
fn a_frozen_band_stays_drawn_and_hit_under_a_scroll() {
    let mut state = fixture(&[]);
    state.col_widths.insert(
        Pos::<Col>::new(0),
        ambre_core::Px::<ambre_core::Doc>::new(130.0),
    );
    state.frozen = crate::message::FrozenPane {
        rows: ambre_core::index::Len::<Row>::new(2),
        cols: ambre_core::index::Len::<Col>::new(1),
    };
    let frozen = [at(0, 0), at(1, 0), at(0, 5), at(1, 7), at(9, 0)];
    let before: Vec<_> = frozen
        .iter()
        .map(|&cell| state.cell_pixel_rect(cell))
        .collect();
    assert!(state.scroll_by(Delta::<Row>::new(10), Delta::<Col>::new(4)));
    let layout = screen_layout(&state);
    for (cell, was) in frozen.iter().zip(&before) {
        let now = state.cell_pixel_rect(*cell);
        if cell.row.get() < 2 && cell.col.get() < 1 {
            assert_eq!(now, *was, "{cell:?} moved under the scroll");
        }
        if cell.row.get() >= 2 || cell.col.get() >= 1 {
            // A band cell scrolls along its free axis only.
            continue;
        }
        let drawn = layout.cell_rect(*cell);
        assert_eq!(now, Some(drawn));
        let centre = drawn.center();
        assert_eq!(state.cell_at(pointer(centre.x, centre.y)), Some(*cell));
    }
    // A frozen row keeps its height on screen, over a scrolled column.
    let top = state
        .cell_pixel_rect(at(1, 7))
        .expect("a frozen row is on screen");
    assert_eq!(
        top.y0,
        state.cell_pixel_rect(at(1, 0)).map_or(f64::NAN, |r| r.y0)
    );
    // The first scrolled row and column start past the bands.
    let first = state
        .cell_pixel_rect(at(10, 4))
        .expect("the scroll origin is drawn");
    assert_eq!(first.y0, (state.header_h() + state.frozen_h()).get());
    assert_eq!(first.x0, (state.header_w() + state.frozen_w()).get());
    assert_eq!(layout.cell_rect(at(10, 4)), first);
    let centre = first.center();
    assert_eq!(state.cell_at(pointer(centre.x, centre.y)), Some(at(10, 4)));
    // A row scrolled under the band is neither drawn nor hit.
    assert_eq!(state.cell_pixel_rect(at(5, 5)), None);
}

/// `TRAME-UI-192`: the cells layer draws the sheet in four panes. It
/// clips each pane to its part of the cell area, and strokes the edge of
/// each band.
#[test]
fn a_frozen_pane_draws_four_clipped_panes() {
    let mut state = fixture(&[(0, 0, "corner"), (0, 6, "top"), (14, 0, "left")]);
    state.frozen = crate::message::FrozenPane {
        rows: ambre_core::index::Len::<Row>::new(1),
        cols: ambre_core::index::Len::<Col>::new(1),
    };
    assert!(state.scroll_by(Delta::<Row>::new(12), Delta::<Col>::new(4)));
    let palette = Theme::Light.palette();
    let (mut screen, clock, mut font_cx, mut cache, mut stats) = harness();
    draw_cells(
        &mut screen,
        &state,
        palette,
        TextPen {
            font_cx: &mut font_cx,
            cache: &mut cache,
            pass: TextPass::WithText,
        },
        None,
        &clock,
        &mut stats,
    );
    let (hw, hh) = (state.header_w().get(), state.header_h().get());
    let (fx, fy) = (hw + state.frozen_w().get(), hh + state.frozen_h().get());
    let (w, h) = (state.canvas_width.get(), state.grid_bottom().get());
    let clips = screen.clip_rects();
    for pane in [
        Rect::new(fx, fy, w, h),
        Rect::new(fx, hh, w, fy),
        Rect::new(hw, fy, fx, h),
        Rect::new(hw, hh, fx, fy),
    ] {
        assert!(clips.contains(&pane), "{pane:?} is clipped and drawn");
    }
    let edges = screen
            .ops()
            .iter()
            .filter(|op| matches!(op, DrawOp::StrokeLine { line, .. } if line.p0.y == fy && line.p1.y == fy || line.p0.x == fx && line.p1.x == fx))
            .count();
    assert!(edges >= 2, "{edges} band edges stroked");
}

/// Shared harness: a recording surface, a fixed clock, a real (empty) font
/// context and text cache. Text shaping may yield zero glyphs on a host with
/// no fonts. Tests therefore never assert glyph *counts*, only structural
/// ops and the renderer's own `cells_drawn` count, which is
/// font-independent.
fn harness() -> (
    RecordingSurface,
    FixedClock,
    FontContext,
    TextCache,
    DrawStats,
) {
    (
        RecordingSurface::new(),
        FixedClock::default(),
        FontContext::new(),
        TextCache::new(),
        DrawStats::default(),
    )
}

// `proptest` is a host-only dev-dependency (see `Cargo.toml`).
#[cfg(not(target_arch = "wasm32"))]
proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(32))]

    /// Whatever the zoom, the scroll and the canvas size, the cells layer
    /// draws the sheet's walk for the region it shows, call for call
    /// (`CANVAS-074`). The dirty veil and the error marker are drawn
    /// apart. The surface exposes no density, so the walk cannot read one.
    #[test]
    fn the_screen_draws_the_walk_at_any_camera(
        zoom in 0.5f64..2.0,
        left_col in 0u32..6,
        top_row in 0u32..6,
        width in 300.0f64..1600.0,
        height in 300.0f64..1200.0,
    ) {
        use crate::render::{SheetView, SheetWalk};
        use ambre_draw::DocumentWalk;

        let mut state = fixture(&[
            (2, 2, "wide text that overflows"),
            (3, 4, "12"),
            (4, 3, "merged"),
            (6, 6, "x"),
            (9, 1, "hidden"),
        ]);
        state.cell_cache.get_mut(&at(4, 3)).unwrap().merge_span = Some(span(2, 2));
        state.col_widths.insert(Pos::<Col>::new(3), ambre_core::Px::<ambre_core::Doc>::new(150.0));
        state.row_heights.insert(Pos::<Row>::new(5), ambre_core::Px::<ambre_core::Doc>::new(44.0));
        state.hidden_rows = vec![Pos::<Row>::new(9)];
        state.dirty_cells.insert(CellPos::new(Pos::<Row>::new(2), Pos::<Col>::new(2)));
        state.resize(Px::<Surface>::new(width), Px::<Surface>::new(height));
        state.set_zoom(ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::positive(zoom));
        state.left_col = Pos::<Col>::new(left_col);
        state.top_row = Pos::<Row>::new(top_row);
        let palette = Theme::Light.palette();
        let (mut screen, clock, mut font_cx, mut cache, mut stats) = harness();
        draw_cells(
            &mut screen,
            &state,
            palette,
            TextPen { font_cx: &mut font_cx, cache: &mut cache, pass: TextPass::WithText },
            None,
            &clock,
            &mut stats,
        );

        let cell_area = Rect::new(
            state.header_w().get(),
            state.header_h().get(),
            state.canvas_width.get(),
            state.grid_bottom().get(),
        );
        let region = cells::sheet_camera(&state)
            .inverse()
            .transform_rect_bbox(cell_area);
        let cells = cells::CacheCells::new(&state, palette);
        let view = SheetView {
            cells: &cells,
            axes: cells::sheet_axes(&state),
            palette,
            text_pass: TextPass::WithText,
            gridlines: crate::render::Gridlines::Shown,
        };
        let mut walked = RecordingSurface::new();
        SheetWalk {
            font_cx: &mut font_cx,
            text_cache: &mut cache,
            cells_drawn: ambre_core::Count::<ambre_canvas::CellsDrawn>::ZERO,
        }
        .walk(&view, region, &mut walked);
        proptest::prop_assert!(screen.holds_walk(&walked));
    }
}

/// A border the user did not colour follows the active theme (`TRAME-101`):
/// its stroke is the palette's `cell_border`, and the two themes differ.
#[test]
fn uncoloured_border_follows_the_theme() {
    let mut state = fixture(&[(0, 0, "x")]);
    if let Some(cell) = state.cell_cache.get_mut(&at(0, 0)) {
        cell.borders.top = Some(crate::message::BorderPen {
            line: crate::message::BorderLine::Solid,
            colour: None,
        });
    }
    let stroked = |theme: Theme| {
        let palette = theme.palette();
        let (mut surface, clock, mut font_cx, mut cache, mut stats) = harness();
        draw_cells(
            &mut surface,
            &state,
            palette,
            TextPen {
                font_cx: &mut font_cx,
                cache: &mut cache,
                pass: TextPass::WithText,
            },
            None,
            &clock,
            &mut stats,
        );
        surface.count(|op| {
            matches!(
                op, DrawOp::StrokeLine { color, .. } if *color == palette.cell_border
            )
        })
    };
    assert_ne!(
        Theme::Light.palette().cell_border,
        Theme::Dark.palette().cell_border
    );
    assert_eq!(stroked(Theme::Light).get(), 1);
    assert_eq!(stroked(Theme::Dark).get(), 1);
}

#[test]
fn draw_cells_full_repaint_paints_pending_then_grid() {
    let state = fixture(&[]);
    let palette = Theme::Light.palette();
    let (mut surface, clock, mut font_cx, mut cache, mut stats) = harness();

    draw_cells(
        &mut surface,
        &state,
        palette,
        TextPen {
            font_cx: &mut font_cx,
            cache: &mut cache,
            pass: TextPass::WithText,
        },
        None,
        &clock,
        &mut stats,
    );

    // First op is the full-area pending-grey fill.
    assert_eq!(
        surface.ops().first(),
        Some(&DrawOp::FillRect {
            rect: Rect::new(
                HEADER_WIDTH.get(),
                HEADER_HEIGHT.get(),
                800.0,
                state.grid_bottom().get(),
            ),
            color: palette.content_pending,
        }),
    );
    // Grid lines are stroked with the palette grid colour.
    assert!(
        surface
            .count(|op| matches!(
                op, DrawOp::StrokeLine { color, .. } if *color == palette.grid_line
            ))
            .get()
            > 0
    );
    // The clip stack is balanced and no cell bg was painted (empty cache).
    assert!(surface.clips_balanced());
    assert_eq!(
        stats.cells_drawn,
        ambre_core::Count::<ambre_canvas::CellsDrawn>::ZERO
    );
}

#[test]
fn hidden_gridlines_and_headers_draw_no_separator_and_no_strip() {
    // `CHROME-276`: a reader who hid the gridlines sees no separator, and
    // one who hid the headers sees no strip, the cells from the corner.
    let mut state = fixture(&[]);
    assert!(state.set_look(crate::ui::grid::GridLook {
        gridlines: crate::render::Gridlines::Hidden,
        headers: grid::HeaderStrips::Hidden,
    }));
    let palette = Theme::Light.palette();
    let (mut surface, clock, mut font_cx, mut cache, mut stats) = harness();
    draw_cells(
        &mut surface,
        &state,
        palette,
        TextPen {
            font_cx: &mut font_cx,
            cache: &mut cache,
            pass: TextPass::WithText,
        },
        None,
        &clock,
        &mut stats,
    );
    assert_eq!(
        surface
            .count(|op| matches!(
                op, DrawOp::StrokeLine { color, .. } if *color == palette.grid_line
            ))
            .get(),
        0,
        "a separator under hidden gridlines"
    );
    assert_eq!(
        surface.ops().first(),
        Some(&DrawOp::FillRect {
            rect: Rect::new(0.0, 0.0, 800.0, state.grid_bottom().get()),
            color: palette.content_pending,
        }),
        "the cells start at the corner"
    );
    let (mut surface, clock, mut font_cx, mut cache, mut stats) = harness();
    draw_overlay(
        &mut surface,
        &state,
        palette,
        TextPen {
            font_cx: &mut font_cx,
            cache: &mut cache,
            pass: TextPass::WithText,
        },
        &clock,
        &mut stats,
    );
    assert_eq!(
        surface
            .count(|op| matches!(
                op, DrawOp::FillRect { color, .. } if *color == palette.header_bg
            ))
            .get(),
        0,
        "a header strip under hidden headers"
    );
}

#[test]
fn draw_cells_scroll_strip_base_is_blank_not_pending_grey() {
    // A scroll strip repaints a band entering the viewport on top of the
    // shifted pixels. Its base fill must be the blank content background, not
    // the grey "pending" veil. A cell scrolled in faster than the Logic
    // round-trip should read as empty until its data lands, never flash grey.
    // That grey flash is the Arrow/Page Up/wheel scroll flicker.
    let state = fixture(&[]);
    let palette = Theme::Light.palette();
    let (mut surface, clock, mut font_cx, mut cache, mut stats) = harness();

    // One row entering at the top: [HEADER_HEIGHT, HEADER_HEIGHT + ROW_HEIGHT].
    let strip = Rect::new(
        HEADER_WIDTH.get(),
        HEADER_HEIGHT.get(),
        800.0,
        HEADER_HEIGHT.get() + f64::from(ROW_HEIGHT.get()),
    );
    draw_cells(
        &mut surface,
        &state,
        palette,
        TextPen {
            font_cx: &mut font_cx,
            cache: &mut cache,
            pass: TextPass::WithText,
        },
        Some(strip),
        &clock,
        &mut stats,
    );

    // The strip base fill is content_bg, and the grey pending veil never
    // appears during a scroll repaint.
    assert_eq!(
        surface.ops().first(),
        Some(&DrawOp::FillRect {
            rect: strip,
            color: palette.content_bg,
        }),
    );
    assert_eq!(
        surface
            .count(|op| matches!(
                op, DrawOp::FillRect { color, .. } if *color == palette.content_pending
            ))
            .get(),
        0,
    );
}

#[test]
fn draw_cells_fills_cached_cell_and_counts_text() {
    // Two cells in view: one with text, one empty (pending stays, but its bg
    // is filled because it is "received").
    let state = fixture(&[(0, 0, "hello"), (1, 1, "")]);
    let palette = Theme::Light.palette();
    let (mut surface, clock, mut font_cx, mut cache, mut stats) = harness();

    draw_cells(
        &mut surface,
        &state,
        palette,
        TextPen {
            font_cx: &mut font_cx,
            cache: &mut cache,
            pass: TextPass::WithText,
        },
        None,
        &clock,
        &mut stats,
    );

    // Both received cells get a content_bg fill...
    assert_eq!(
        surface
            .count(|op| matches!(
                op, DrawOp::FillRect { color, .. } if *color == palette.content_bg
            ))
            .get(),
        2,
    );
    // ...but only the non-empty one is counted as drawn text.
    assert_eq!(
        stats.cells_drawn,
        ambre_core::Count::<ambre_canvas::CellsDrawn>::new(1)
    );
    assert!(surface.clips_balanced());
}

#[test]
fn draw_cells_renders_merge_master_over_its_span() {
    // A 2x2 merge master at (0,0) plus its three blank covered cells.
    let mut state = fixture(&[(0, 0, "merged"), (0, 1, ""), (1, 0, ""), (1, 1, "")]);
    state.cell_cache.get_mut(&at(0, 0)).unwrap().merge_span = Some(span(2, 2));
    let palette = Theme::Light.palette();
    let (mut surface, clock, mut font_cx, mut cache, mut stats) = harness();

    draw_cells(
        &mut surface,
        &state,
        palette,
        TextPen {
            font_cx: &mut font_cx,
            cache: &mut cache,
            pass: TextPass::WithText,
        },
        None,
        &clock,
        &mut stats,
    );

    // The merge pass strokes the span's outer border with the grid colour as
    // a rect (the per-cell separators are only ever stroked as lines). The
    // walk draws in sheet coordinates: the camera maps the span onto the
    // screen layout's rect.
    let span_rect = Rect::new(
        0.0,
        0.0,
        2.0 * f64::from(COL_WIDTH.get()),
        2.0 * f64::from(ROW_HEIGHT.get()),
    );
    assert_eq!(
        cells::sheet_camera(&state).transform_rect_bbox(span_rect),
        screen_layout(&state).merge_rect(at(0, 0), span(2, 2)),
    );
    assert!(
        surface
            .count(|op| matches!(
                op, DrawOp::StrokeRect { rect, color, .. }
                    if *color == palette.grid_line && *rect == span_rect
            ))
            .get()
            == 1
    );
    // The span gets an opaque content_bg fill covering its full rectangle.
    assert!(
        surface
            .count(|op| matches!(
                op, DrawOp::FillRect { rect, color }
                    if *color == palette.content_bg && *rect == span_rect
            ))
            .get()
            == 1
    );
    assert!(surface.clips_balanced());
}

/// A border a user asked for is drawn after every grid line and after the
/// merge repaint, so neither can paint over it (`TRAME-100`).
#[test]
fn a_border_is_drawn_after_the_grid_and_the_merges() {
    let edge = Some(crate::message::BorderPen {
        line: crate::message::BorderLine::Solid,
        colour: None,
    });
    let mut state = fixture(&[(0, 0, "m"), (0, 1, ""), (1, 0, ""), (1, 1, ""), (3, 3, "x")]);
    let master = state.cell_cache.get_mut(&at(0, 0)).unwrap();
    master.merge_span = Some(span(2, 2));
    master.borders = crate::message::Borders {
        top: edge,
        right: edge,
        bottom: edge,
        left: edge,
    };
    state.cell_cache.get_mut(&at(3, 3)).unwrap().borders.top = edge;
    let palette = Theme::Light.palette();
    let (mut surface, clock, mut font_cx, mut cache, mut stats) = harness();
    draw_cells(
        &mut surface,
        &state,
        palette,
        TextPen {
            font_cx: &mut font_cx,
            cache: &mut cache,
            pass: TextPass::WithText,
        },
        None,
        &clock,
        &mut stats,
    );
    let span_rect = screen_layout(&state).merge_rect(at(0, 0), span(2, 2));
    let ops = surface.ops();
    let is_border = |op: &DrawOp| matches!(op, DrawOp::StrokeLine { color, .. } if *color == palette.cell_border);
    let first_border = ops.iter().position(is_border).expect("a border");
    let last_grid = ops
        .iter()
        .rposition(|op| match op {
            DrawOp::StrokeLine { color, .. } | DrawOp::StrokeRect { color, .. } => {
                *color == palette.grid_line
            }
            DrawOp::FillRect { rect, .. } => *rect == span_rect,
            _ => false,
        })
        .expect("a grid line");
    assert!(last_grid < first_border, "{last_grid} >= {first_border}");
    // Four edges round the span, one on the plain cell.
    assert_eq!(surface.count(is_border).get(), 5);
}

#[test]
fn draw_cells_strip_skips_when_outside_grid() {
    // A strip entirely inside the header corner produces no cell drawing.
    let state = fixture(&[]);
    let palette = Theme::Light.palette();
    let (mut surface, clock, mut font_cx, mut cache, mut stats) = harness();

    let header_corner = Rect::new(0.0, 0.0, HEADER_WIDTH.get(), HEADER_HEIGHT.get());
    draw_cells(
        &mut surface,
        &state,
        palette,
        TextPen {
            font_cx: &mut font_cx,
            cache: &mut cache,
            pass: TextPass::WithText,
        },
        Some(header_corner),
        &clock,
        &mut stats,
    );

    assert!(surface.ops().is_empty());
    assert_eq!(
        stats.cells_drawn,
        ambre_core::Count::<ambre_canvas::CellsDrawn>::ZERO
    );
}

#[test]
fn draw_overlay_draws_headers_and_active_border() {
    let state = fixture(&[]);
    let palette = Theme::Light.palette();
    let (mut surface, clock, mut font_cx, mut cache, mut stats) = harness();

    draw_overlay(
        &mut surface,
        &state,
        palette,
        TextPen {
            font_cx: &mut font_cx,
            cache: &mut cache,
            pass: TextPass::WithText,
        },
        &clock,
        &mut stats,
    );

    // Header backgrounds use the palette header colour.
    assert!(
        surface
            .count(|op| matches!(
                op, DrawOp::FillRect { color, .. } if *color == palette.header_bg
            ))
            .get()
            >= 2
    );
    // The active cell (0,0) border is stroked with the selection colour.
    assert_eq!(
            surface
                .count(|op| matches!(
                    op, DrawOp::StrokeRect { color, width, .. }
                        if *color == palette.selection && *width == ambre_core::Px::<ambre_core::Surface>::new(2.0)
                ))
                .get(),
            1,
        );
    assert!(surface.clips_balanced());
}

/// `TRAME-UI-245`: an open filter view draws both header strips on the
/// grey ground, and the headers of the active cell keep their accent tint.
#[test]
fn an_open_view_greys_the_headers_and_keeps_the_active_tint() {
    let palette = Theme::Light.palette();
    let fills = |view: crate::ui::data_tools::ViewOpen| {
        let mut state = fixture(&[]);
        state.view_open = view;
        let (mut surface, clock, mut font_cx, mut cache, mut stats) = harness();
        draw_overlay(
            &mut surface,
            &state,
            palette,
            TextPen {
                font_cx: &mut font_cx,
                cache: &mut cache,
                pass: TextPass::WithText,
            },
            &clock,
            &mut stats,
        );
        let count = |c: ambre_draw::Color| {
            surface
                .count(|op| matches!(op, DrawOp::FillRect { color, .. } if *color == c))
                .get()
        };
        (
            count(palette.header_bg),
            count(palette.grid_line),
            count(palette.header_active),
        )
    };
    let (plain, grey, active) = fills(crate::ui::data_tools::ViewOpen::Closed);
    assert!(plain >= 2 && grey == 0 && active >= 2);
    let (plain, grey, active) = fills(crate::ui::data_tools::ViewOpen::Open);
    assert!(plain == 0 && grey >= 2 && active >= 2);
}

/// `TRAME-UI-246`: a list rule over the active cell draws a chevron button at
/// the right edge of the cell. A cell no list rule covers draws none.
#[test]
fn a_list_cell_draws_its_arrow() {
    let palette = Theme::Light.palette();
    let ops = |list: crate::message::ListArrow| {
        let mut state = fixture(&[]);
        state.select(CellPos::new(Pos::<Row>::new(2), Pos::<Col>::new(1)));
        state.list_arrow = list;
        let (mut surface, clock, mut font_cx, mut cache, mut stats) = harness();
        draw_overlay(
            &mut surface,
            &state,
            palette,
            TextPen {
                font_cx: &mut font_cx,
                cache: &mut cache,
                pass: TextPass::WithText,
            },
            &clock,
            &mut stats,
        );
        (state.list_button_rect(), surface)
    };
    let (none, _) = ops(crate::message::ListArrow::Hidden);
    assert!(none.is_none());
    let (arrow, surface) = ops(crate::message::ListArrow::Shown);
    let arrow = arrow.expect("the arrow of the active cell");
    let button = surface.count(|op| {
        matches!(op, DrawOp::FillRect { rect, color } if *rect == arrow && *color == palette.header_bg)
    });
    let strokes = surface.count(|op| {
        matches!(op, DrawOp::StrokeLine { line, color, .. }
            if *color == palette.header_text
                && line.p0.x >= arrow.x0 && line.p0.x <= arrow.x1
                && line.p0.y >= arrow.y0 && line.p0.y <= arrow.y1)
    });
    assert_eq!(button.get(), 1, "one button");
    assert_eq!(strokes.get(), 2, "the two strokes of the chevron");
}

/// A lone selected cell shows its border and no range fill
/// (`TRAME-UI-131`). The tint is the one a range takes.
#[test]
fn a_lone_selected_cell_shows_no_range_fill() {
    let mut state = fixture(&[]);
    state.select(CellPos::new(Pos::<Row>::new(2), Pos::<Col>::new(3)));
    assert!(!state.selection.is_multi());
    let palette = Theme::Light.palette();
    let (mut surface, clock, mut font_cx, mut cache, mut stats) = harness();
    draw_overlay(
        &mut surface,
        &state,
        palette,
        TextPen {
            font_cx: &mut font_cx,
            cache: &mut cache,
            pass: TextPass::WithText,
        },
        &clock,
        &mut stats,
    );
    let tint = palette.selection.with_alpha(0.16);
    assert_eq!(
        surface
            .count(|op| matches!(op, DrawOp::FillRect { color, .. } if *color == tint))
            .get(),
        0,
    );
    assert_eq!(
            surface
                .count(|op| matches!(
                    op, DrawOp::StrokeRect { color, width, .. }
                        if *color == palette.selection && *width == ambre_core::Px::<ambre_core::Surface>::new(2.0)
                ))
                .get(),
            1,
        );
}

/// The grid-colour bordered rects the overlay draws: the autofilter
/// buttons, since cell grid lines are `stroke_line`.
fn filter_buttons_drawn(state: &crate::ui::grid::TrameUiState) -> u32 {
    let palette = Theme::Light.palette();
    let (mut surface, clock, mut font_cx, mut cache, mut stats) = harness();
    draw_overlay(
        &mut surface,
        state,
        palette,
        TextPen {
            font_cx: &mut font_cx,
            cache: &mut cache,
            pass: TextPass::WithText,
        },
        &clock,
        &mut stats,
    );
    surface
        .count(|op| {
            matches!(
                op, DrawOp::StrokeRect { color, .. } if *color == palette.grid_line
            )
        })
        .get()
}

/// `TRAME-FEAT-027`: a header row of text with no filter on the sheet
/// draws no filter button. A filter on one of its columns draws one per
/// column of the block.
#[test]
fn no_filter_button_shows_until_the_sheet_holds_a_filter() {
    let mut state = fixture(&[(0, 0, "Name"), (0, 1, "City"), (1, 0, "a"), (1, 1, "b")]);
    assert_eq!(filter_buttons_drawn(&state), 0, "no filter, no button");
    state.filtered_col = Some(Pos::<Col>::new(1));
    assert_eq!(filter_buttons_drawn(&state), 2);
}

#[test]
fn autofilter_buttons_drawn_on_region_header_row() {
    // A two-column data block around the active cell (0,0), filtered on
    // column 0. Each column draws one autofilter button on the band row,
    // bordered with the grid colour.
    let mut state = fixture(&[(0, 0, "a"), (0, 1, "b")]);
    state.filtered_col = Some(Pos::<Col>::new(0));
    assert_eq!(state.current_region(), Some(rect(0, 0, 0, 1)));
    let palette = Theme::Light.palette();
    let (mut surface, clock, mut font_cx, mut cache, mut stats) = harness();

    draw_overlay(
        &mut surface,
        &state,
        palette,
        TextPen {
            font_cx: &mut font_cx,
            cache: &mut cache,
            pass: TextPass::WithText,
        },
        &clock,
        &mut stats,
    );

    // One bordered button per region column (cell grid lines are stroke_line,
    // so a grid-colour StrokeRect is unambiguously an autofilter button).
    assert_eq!(
        surface
            .count(|op| matches!(
                op, DrawOp::StrokeRect { color, .. } if *color == palette.grid_line
            ))
            .get(),
        2,
    );
    assert!(surface.clips_balanced());
}

#[test]
fn autofilter_button_shows_funnel_on_filtered_column() {
    // With a filter active on column 0, that button strokes the Lucide
    // funnel as selection-coloured line segments (the GPU surface has no
    // stroke_path). The secondary letter-header badge strokes it too. An
    // unfiltered fixture draws no selection-coloured strokes here.
    let mut state = fixture(&[(0, 0, "a"), (0, 1, "b")]);
    state.filtered_col = Some(Pos::<Col>::new(0));
    let palette = Theme::Light.palette();
    let (mut surface, clock, mut font_cx, mut cache, mut stats) = harness();

    draw_overlay(
        &mut surface,
        &state,
        palette,
        TextPen {
            font_cx: &mut font_cx,
            cache: &mut cache,
            pass: TextPass::WithText,
        },
        &clock,
        &mut stats,
    );

    // Several selection-coloured segments make up the funnel outline.
    assert!(
        surface
            .count(|op| matches!(
                op, DrawOp::StrokeLine { color, .. } if *color == palette.selection
            ))
            .get()
            > 2
    );
    assert!(surface.clips_balanced());
}

#[test]
fn lu_funnel_polyline_parses_into_unit_box() {
    // The embedded LuFunnel path flattens to at least one non-empty contour,
    // normalized inside the unit box so the stroke maps cleanly.
    let contours = super::lu_funnel_polyline();
    assert!(contours.iter().any(|c| c.len() >= 3));
    for c in contours {
        for &kurbo::Point { x, y } in c {
            assert!((-1e-6..=1.0 + 1e-6).contains(&x), "x out of unit box: {x}");
            assert!((-1e-6..=1.0 + 1e-6).contains(&y), "y out of unit box: {y}");
        }
    }
}

#[test]
fn multi_cell_selection_fills_and_outlines_each_range() {
    // A live range (0,0)..=(1,1) plus a disjoint single cell (3,3). Both get
    // a translucent selection fill, and no 2px active-cell border is drawn;
    // the range outline alone marks the selection, as in Excel.
    let mut state = fixture(&[]);
    state.select(CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(0)));
    state.select_extend(CellPos::new(Pos::<Row>::new(1), Pos::<Col>::new(1)));
    state.select_disjoint(CellPos::new(Pos::<Row>::new(3), Pos::<Col>::new(3)));
    let palette = Theme::Light.palette();
    let (mut surface, clock, mut font_cx, mut cache, mut stats) = harness();

    draw_overlay(
        &mut surface,
        &state,
        palette,
        TextPen {
            font_cx: &mut font_cx,
            cache: &mut cache,
            pass: TextPass::WithText,
        },
        &clock,
        &mut stats,
    );

    // One translucent fill per selected rectangle (2 rects).
    let tint = palette.selection.with_alpha(0.16);
    assert_eq!(
        surface
            .count(|op| matches!(
                op, DrawOp::FillRect { color, .. } if *color == tint
            ))
            .get(),
        2,
    );
    // One 2px outline per rectangle (`TRAME-UI-212`), and no active-cell
    // border beside them in a multi-cell selection.
    assert_eq!(
        surface
            .count(|op| matches!(
                op, DrawOp::StrokeRect { color, width, .. }
                    if *color == palette.selection && *width == ambre_core::Px::<ambre_core::Surface>::new(2.0)
            ))
            .get(),
        2,
    );
}

/// A whole-axis selection tints its band in the strip (`TRAME-UI-047`):
/// columns tint the column strip, rows the row strip.
#[test]
fn a_whole_axis_selection_tints_its_strip() {
    use super::super::grid::{AxisPos, SelKind, Selection};
    let palette = Theme::Light.palette();
    for kind in [SelKind::Cols, SelKind::Rows] {
        let mut state = fixture(&[]);
        let (from, to) = match kind {
            SelKind::Cols => (
                AxisPos::Col(Pos::<Col>::new(1)),
                AxisPos::Col(Pos::<Col>::new(2)),
            ),
            _ => (
                AxisPos::Row(Pos::<Row>::new(1)),
                AxisPos::Row(Pos::<Row>::new(2)),
            ),
        };
        state.selection = Selection::axis(from, to);
        let (mut surface, clock, mut font_cx, mut cache, mut stats) = harness();
        draw_overlay(
            &mut surface,
            &state,
            palette,
            TextPen {
                font_cx: &mut font_cx,
                cache: &mut cache,
                pass: TextPass::WithText,
            },
            &clock,
            &mut stats,
        );
        let (x0, x1, y0, y1) = match kind {
            SelKind::Cols => (
                state.col_x(Pos::<Col>::new(1)).get(),
                state.col_x(Pos::<Col>::new(2)).get()
                    + state.col_width_of(Pos::<Col>::new(2)).get(),
                0.0,
                state.header_h().get(),
            ),
            _ => (
                0.0,
                state.header_w().get(),
                state.row_y(Pos::<Row>::new(1)).get(),
                state.row_y(Pos::<Row>::new(2)).get()
                    + state.row_height_of(Pos::<Row>::new(2)).get(),
            ),
        };
        assert_eq!(
            surface
                .count(|op| matches!(
                    op, DrawOp::FillRect { color, rect }
                        if *color == palette.header_active
                            && *rect == Rect::new(x0, y0, x1, y1)
                ))
                .get(),
            1,
            "{kind:?}",
        );
    }
}

/// The overlay of `state`, drawn on the light page.
fn overlay_of(state: &TrameUiState) -> RecordingSurface {
    let (mut surface, clock, mut font_cx, mut cache, mut stats) = harness();
    draw_overlay(
        &mut surface,
        state,
        Theme::Light.palette(),
        TextPen {
            font_cx: &mut font_cx,
            cache: &mut cache,
            pass: TextPass::WithText,
        },
        &clock,
        &mut stats,
    );
    assert!(surface.clips_balanced());
    surface
}

/// `TRAME-UI-187`: each rectangle of the selection marks the heads of its rows
/// and of its columns, and no other head. Neighbours share one tint.
#[test]
fn a_selection_marks_the_heads_of_its_rows_and_columns() {
    use super::super::grid::Selection;
    let cell = |row: u32, col: u32| CellPos::new(Pos::<Row>::new(row), Pos::<Col>::new(col));
    let mut state = fixture(&[]);
    let mut selection = Selection::single(cell(1, 1));
    selection.extend_to(cell(3, 2));
    selection.add_disjoint(cell(6, 4));
    state.selection = selection;
    let surface = overlay_of(&state);
    let tinted = |rect: Rect| {
        let accent = Theme::Light.palette().header_active;
        surface
            .count(|op| {
                matches!(op, DrawOp::FillRect { color, rect: at }
                    if *color == accent && *at == rect)
            })
            .get()
    };
    let (w, h) = (state.header_w().get(), state.header_h().get());
    let col = |c: u32| state.col_x(Pos::<Col>::new(c)).get();
    let row = |r: u32| state.row_y(Pos::<Row>::new(r)).get();
    for head in [
        Rect::new(col(1), 0.0, col(3), h),
        Rect::new(col(4), 0.0, col(5), h),
        Rect::new(0.0, row(1), w, row(4)),
        Rect::new(0.0, row(6), w, row(7)),
    ] {
        assert_eq!(tinted(head), 1, "{head:?}");
    }
    let accent = Theme::Light.palette().header_active;
    let all = surface
        .count(|op| matches!(op, DrawOp::FillRect { color, .. } if *color == accent))
        .get();
    assert_eq!(all, 4, "no other head is marked");
}

/// `PRESENCE-016`: the cell of each collaborator is framed in their colour,
/// with their name on it. Two of them on one cell read as two frames and two
/// names side by side.
#[test]
fn each_colleague_frames_their_cell_under_their_name() {
    use crate::message::RemoteCursor;
    use ambre_core::id::{Id, User};
    let at = CellPos::new(Pos::<Row>::new(3), Pos::<Col>::new(2));
    let users = [
        Id::<User>::from_bytes([1; 16]),
        Id::<User>::from_bytes([2; 16]),
    ];
    let mut state = fixture(&[]);
    let cursors = users.map(|user_id| RemoteCursor {
        user_id,
        label: ambre_core::attributed_label(&user_id, None),
        at,
        step: ambre_core::Seq::ZERO,
    });
    let start = ambre_core::Instant::<ambre_core::PageLoad>::new(0.0);
    state.colleagues.adopt(cursors.to_vec(), start);
    let cell = state.cell_pixel_rect(at).expect("on screen");
    let badges = |surface: &RecordingSurface| -> Vec<Rect> {
        users
            .iter()
            .flat_map(|user| {
                let color = ambre_draw::peer_color(user);
                surface
                    .ops()
                    .iter()
                    .filter_map(move |op| match op {
                        DrawOp::FillRect { color: c, rect } if *c == color => Some(*rect),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            })
            .collect()
    };
    let surface = overlay_of(&state);
    for (user, frame) in users.iter().zip([cell, cell.inset(-2.0)]) {
        let color = ambre_draw::peer_color(user);
        assert_eq!(
            surface
                .count(|op| matches!(op, DrawOp::StrokeRect { rect, color: c, .. }
                    if *rect == frame && *c == color))
                .get(),
            1
        );
    }
    let names = badges(&surface);
    assert_eq!(names.len(), 2);
    assert!(
        names[0].y1 <= cell.y0,
        "over the cell, which stays readable"
    );
    assert!(names[0].x1 <= names[1].x0, "side by side");
    // Three seconds later the frames stand alone.
    assert!(
        state
            .colleagues
            .names_ended(ambre_core::Instant::<ambre_core::PageLoad>::new(3_000.0))
    );
    assert!(badges(&overlay_of(&state)).is_empty());
}

#[test]
fn dirty_cell_gets_a_translucent_veil() {
    // An optimistic edit marks (0,0) dirty -> a content_bg veil at reduced
    // alpha is painted over it, on top of the opaque cell fill.
    let mut state = fixture(&[(0, 0, "x")]);
    state.set_cell_text(
        CellPos::new(Pos::<Row>::new(0), Pos::<Col>::new(0)),
        "5".to_owned(),
    );
    let palette = Theme::Light.palette();
    let (mut surface, clock, mut font_cx, mut cache, mut stats) = harness();

    draw_cells(
        &mut surface,
        &state,
        palette,
        TextPen {
            font_cx: &mut font_cx,
            cache: &mut cache,
            pass: TextPass::WithText,
        },
        None,
        &clock,
        &mut stats,
    );

    let veil = palette.content_bg.with_alpha(super::DIRTY_VEIL_ALPHA);
    assert_eq!(
        surface
            .count(|op| matches!(
                op, DrawOp::FillRect { color, .. } if *color == veil
            ))
            .get(),
        1,
    );
    assert_ne!(
        veil, palette.content_bg,
        "veil must differ from the opaque fill"
    );
}

#[test]
fn errored_cell_gets_a_corner_marker() {
    // A formula error on (1,1) draws the corner marker with the error colour;
    // a clean cell draws none.
    let mut state = fixture(&[(1, 1, "")]);
    state.set_formula_error(CellPos::new(Pos::<Row>::new(1), Pos::<Col>::new(1)));
    let palette = Theme::Light.palette();
    let (mut surface, clock, mut font_cx, mut cache, mut stats) = harness();

    draw_cells(
        &mut surface,
        &state,
        palette,
        TextPen {
            font_cx: &mut font_cx,
            cache: &mut cache,
            pass: TextPass::WithText,
        },
        None,
        &clock,
        &mut stats,
    );

    assert!(
        surface
            .count(|op| matches!(
                op, DrawOp::StrokeLine { color, .. } if *color == palette.cell_error
            ))
            .get()
            > 0
    );
}

#[test]
fn renderer_uses_only_palette_colors_for_fills() {
    // Guards the "no hardcoded product colour" invariant on the cells layer.
    // Every fill colour must come from the active palette; the HUD, which
    // does use literals, lives only in the overlay.
    let state = fixture(&[(0, 0, "x")]);
    let palette = Theme::Light.palette();
    let allowed = [palette.content_pending, palette.content_bg];
    let (mut surface, clock, mut font_cx, mut cache, mut stats) = harness();

    draw_cells(
        &mut surface,
        &state,
        palette,
        TextPen {
            font_cx: &mut font_cx,
            cache: &mut cache,
            pass: TextPass::WithText,
        },
        None,
        &clock,
        &mut stats,
    );

    for color in surface.fill_colors() {
        assert!(allowed.contains(&color), "unexpected fill colour {color:?}");
    }
}

/// `TRAME-UI-221`: a cell that holds an open thread carries a mark in its
/// top-right corner. A resolved thread and a thread without a cell mark
/// nothing.
#[test]
fn an_open_thread_marks_the_corner_of_its_cell() {
    use crate::message::CellThread;
    use ambre_core::id::Thread;
    let thread = |at: Option<CellPos>, state: ambre_core::ThreadState, n: u32| CellThread {
        id: ambre_core::id::Id::<Thread>::mint_from(
            ambre_core::PeerId::new(9),
            ambre_core::IdCounter::new(n),
        ),
        at,
        state,
        replies: Vec::new(),
    };
    let open_at = CellPos::new(Pos::<Row>::new(2), Pos::<Col>::new(3));
    let resolved_at = CellPos::new(Pos::<Row>::new(4), Pos::<Col>::new(4));
    let mut state = fixture(&[]);
    state.on_sheet_comments(&[
        thread(Some(open_at), ambre_core::ThreadState::Open, 1),
        thread(Some(resolved_at), ambre_core::ThreadState::Resolved, 2),
        thread(None, ambre_core::ThreadState::Open, 3),
    ]);
    assert_eq!(state.comment_marks, [open_at]);
    let palette = Theme::Light.palette();
    let (mut surface, clock, mut font_cx, mut cache, mut stats) = harness();
    draw_overlay(
        &mut surface,
        &state,
        palette,
        TextPen {
            font_cx: &mut font_cx,
            cache: &mut cache,
            pass: TextPass::WithText,
        },
        &clock,
        &mut stats,
    );
    let marked = |at: CellPos| {
        let cell = state.cell_pixel_rect(at).expect("on screen");
        surface
            .count(|op| {
                matches!(op, DrawOp::FillRect { rect, color }
                    if *color == palette.selection
                        && rect.x1 == cell.x1
                        && rect.y0 >= cell.y0
                        && rect.y1 <= cell.y0 + cell.height() / 2.0)
            })
            .get()
    };
    assert_eq!(marked(open_at), 6, "one span per pixel of the side");
    assert_eq!(marked(resolved_at), 0);
}

/// `TRAME-UI-416`, `TRAME-UI-417`: an open tool shows its result in the frame.
/// A cell that goes is struck through on the ground of the headers. A part
/// takes its own ground, over an empty cell too, and another one over a
/// filled cell.
#[test]
fn an_open_tool_shows_its_result_over_the_cells() {
    use crate::message::{DuplicatesView, HeaderRow, PartOver, Separator, SplitPart, SplitView};
    use crate::ui::tidy_preview::Preview;
    let sheet = || ambre_core::Id::from_text("s0".to_owned());
    let goes = crate::message::TidyView::Duplicates(DuplicatesView {
        sheet: sheet(),
        range: crate::logic::test_support::rect(0, 0, 1, 1),
        header: HeaderRow::Absent,
        columns: Vec::new(),
        gone: vec![Pos::new(1)],
    });
    let part = |col, over| SplitPart {
        at: at(0, col),
        text: "part".to_owned(),
        over,
    };
    let parts = crate::message::TidyView::Split(SplitView {
        sheet: sheet(),
        range: crate::logic::test_support::rect(0, 0, 0, 0),
        separator: Separator::Comma,
        parts: vec![part(0, PartOver::Free), part(1, PartOver::Filled)],
    });
    for theme in [Theme::Light, Theme::Dark] {
        let palette = theme.palette();
        let looks = |view: &crate::message::TidyView| {
            let mut state = fixture(&[(0, 0, "a"), (1, 0, "a"), (0, 1, "b")]);
            state.preview = Preview::of(Some(view));
            let cells = cells::CacheCells::new(&state, palette);
            let look = |row, col| {
                let cell = crate::render::SheetCells::cell(&cells, at(row, col))?;
                let content = cell.content;
                Some((content.text.to_owned(), content.strikethrough, content.bg))
            };
            [look(0, 0), look(1, 0), look(0, 1)]
        };
        let [stays, gone, _] = looks(&goes);
        let struck =
            |of: &Option<(String, crate::render::Strikethrough, _)>| of.as_ref().map(|cell| cell.1);
        assert_eq!(struck(&stays), Some(crate::render::Strikethrough::Plain));
        assert_eq!(struck(&gone), Some(crate::render::Strikethrough::Struck));
        let [free, _, filled] = looks(&parts);
        let (free, filled) = (free.expect("a cell"), filled.expect("a cell"));
        assert_eq!((free.0.as_str(), filled.0.as_str()), ("part", "part"));
        assert_ne!(free.2, filled.2, "the cell in the way stands out");
    }
}
