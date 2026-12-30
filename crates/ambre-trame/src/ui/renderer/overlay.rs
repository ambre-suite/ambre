// ambre-trame/src/ui/renderer/overlay.rs
// Overlay rendering: headers, selection, marching ants, badges, autofilter buttons.

use super::covered::Covers;
use super::*;
use crate::{CellPos, CellRect};
use ambre_core::Flag as _;

/// Marching-ants dash geometry (logical px): 6px dash + 4px gap. The animation
/// crawls the dashes by advancing a phase across this period each frame.
const MARCHING_DASH: Px<Surface> = Px::<Surface>::new(6.0);

const MARCHING_GAP: Px<Surface> = Px::<Surface>::new(4.0);

const MARCHING_PERIOD: Px<Surface> = Px::<Surface>::new(MARCHING_DASH.get() + MARCHING_GAP.get());

/// Radius of the inline insert pill (`trame-headers`).
const BADGE_RADIUS: Px<Surface> = Px::<Surface>::new(7.5);

/// Fill a disc of radius `radius` centred on `center` with solid `color`. It
/// is painted as 1px-tall horizontal `fill_rect` spans, since the GPU surface
/// only fills axis-aligned quads, so the circle is reproduced scanline by
/// scanline. The half-pixel span height keeps the rim from looking ragged at
/// small radii.
pub(crate) fn fill_disc<S: DrawSurface>(
    s: &mut S,
    center: kurbo::Point,
    radius: Px<Surface>,
    color: Color,
) {
    // The surface draws in bare f64: the lengths unwrap once, here.
    let (cx, cy, r) = (center.x, center.y, radius.get());
    if r <= 0.0 {
        return;
    }
    let mut y = (cy - r).floor() + 0.5;
    while y < cy + r {
        let dy = y - cy;
        let half = (r * r - dy * dy).max(0.0).sqrt();
        if half > 0.0 {
            s.fill_rect(Rect::new(cx - half, y - 0.5, cx + half, y + 0.5), color);
        }
        y += 1.0;
    }
}

/// The comment mark of `cell`: a right triangle of side `side` in its
/// top-right corner. Painted as 1px-tall `fill_rect` spans, as
/// [`fill_disc`] is, since the GPU surface fills axis-aligned quads alone.
pub(crate) fn fill_corner_mark<S: DrawSurface>(s: &mut S, cell: Rect, side: f64, color: Color) {
    if side <= 0.0 {
        return;
    }
    let mut dy = 0.0;
    while dy < side {
        // Each span runs from the hypotenuse to the right edge of the cell.
        let width = side - dy;
        s.fill_rect(
            Rect::new(cell.x1 - width, cell.y0 + dy, cell.x1, cell.y0 + dy + 1.0),
            color,
        );
        dy += 1.0;
    }
}

/// Inline insert badge: an Excel-style filled pill floating on the hovered header
/// boundary (`trame-headers`). A solid `fill` disc with a 1px contrasting `ring` halo
/// (so it reads on both header and content backgrounds) and a centred `glyph`-
/// coloured "+". Sized to sit comfortably on a header border without overlapping
/// the neighbouring labels.
pub(crate) fn draw_insert_badge<S: DrawSurface>(
    s: &mut S,
    center: kurbo::Point,
    fill: Color,
    glyph: Color,
) {
    let r = BADGE_RADIUS;
    // Halo: a slightly larger disc in the glyph colour gives the pill a crisp
    // outline against the header. The pill then floats rather than smearing
    // into it.
    fill_disc(s, center, r + Px::<Surface>::new(1.0), glyph);
    fill_disc(s, center, r, fill);
    // The "+" sign, in the contrasting glyph colour.
    let (cx, cy) = (center.x, center.y);
    let arm = 4.0;
    let t = 1.0;
    s.fill_rect(Rect::new(cx - arm, cy - t, cx + arm, cy + t), glyph);
    s.fill_rect(Rect::new(cx - t, cy - arm, cx + t, cy + arm), glyph);
}

/// The Lucide `funnel` path (`viewBox 0 0 24 24`), the exact `d` of
/// `icondata::LuFunnel`, the glyph the DOM chrome draws for a filter. The grid
/// strokes the same outline, so the grid and the chrome share one glyph.
/// Embedded as a const because `icondata` is a wasm-only dependency, whereas the
/// renderer also compiles on the host for tests.
const LU_FUNNEL_PATH: &str = "M10 20a1 1 0 0 0 .553.895l2 1A1 1 0 0 0 14 21v-7a2 2 0 0 1 .517-1.341L21.74 4.67A1 1 0 0 0 21 3H3a1 1 0 0 0-.742 1.67l7.225 7.989A2 2 0 0 1 10 14z";

/// The side of the Lucide box, and the width Lucide strokes in it.
const LUCIDE_BOX: f64 = 24.0;
const LUCIDE_STROKE: f64 = 2.0;

/// The `LuFunnel` outline, flattened to polylines in the unit box `[0,1]^2`
/// (the 24 px box of Lucide scaled to 1), computed once. Each inner `Vec` is
/// one contour; a closed contour repeats its first point at its end. The GPU
/// surface has no `stroke_path`, so the glyph is stroked segment by segment
/// (`trame-shared-filter`).
pub(crate) fn lu_funnel_polyline() -> &'static Vec<Vec<kurbo::Point>> {
    static POLY: std::sync::OnceLock<Vec<Vec<kurbo::Point>>> = std::sync::OnceLock::new();
    POLY.get_or_init(|| {
        // The path is a constant a host test parses; a failure paints no glyph.
        let Ok(path) = kurbo::BezPath::from_svg(LU_FUNNEL_PATH) else {
            return Vec::new();
        };
        let unit = |p: kurbo::Point| kurbo::Point::new(p.x / LUCIDE_BOX, p.y / LUCIDE_BOX);
        let mut contours: Vec<Vec<kurbo::Point>> = Vec::new();
        kurbo::flatten(path.iter(), 0.05, |el| match el {
            kurbo::PathEl::MoveTo(p) => contours.push(vec![unit(p)]),
            kurbo::PathEl::LineTo(p) => {
                if let Some(c) = contours.last_mut() {
                    c.push(unit(p));
                }
            }
            kurbo::PathEl::ClosePath => {
                if let Some(c) = contours.last_mut()
                    && let Some(&first) = c.first()
                {
                    c.push(first);
                }
            }
            // `flatten` emits lines only; curves never reach this arm.
            _ => {}
        });
        contours
    })
}

/// Stroke the unit-box `contours` into the square `bounds` with `color`, at
/// the width Lucide strokes, one `stroke_line` per segment.
fn stroke_unit_polyline<S: DrawSurface>(
    s: &mut S,
    contours: &[Vec<kurbo::Point>],
    bounds: Rect,
    color: Color,
) {
    let (bx, by, side) = (bounds.x0, bounds.y0, bounds.width());
    if side <= 0.0 {
        return;
    }
    // Never thinner than one device pixel, so a small badge still reads.
    let width =
        ambre_core::Px::<ambre_core::Surface>::new((side * LUCIDE_STROKE / LUCIDE_BOX).max(1.0));
    let at = |p: &kurbo::Point| (bx + p.x * side, by + p.y * side);
    for contour in contours {
        for (a, b) in contour.iter().zip(contour.iter().skip(1)) {
            s.stroke_line(ambre_draw::Line::new(at(a), at(b)), color, width);
        }
    }
}

/// Paint the Lucide funnel glyph (stroked) inside the box `bounds`: the
/// "filter active" cue (`trame-shared-filter`). The glyph fits a centred square
/// so its proportions hold whatever the aspect of the box.
pub(crate) fn draw_funnel<S: DrawSurface>(s: &mut S, bounds: Rect, c: Color) {
    let (bx, by, w, h) = (bounds.x0, bounds.y0, bounds.width(), bounds.height());
    let side = w.min(h);
    let ox = bx + (w - side) / 2.0;
    let oy = by + (h - side) / 2.0;
    let square = Rect::new(ox, oy, ox + side, oy + side);
    stroke_unit_polyline(s, lu_funnel_polyline(), square, c);
}

/// Stroke a downward chevron inside the box `bounds`: the "filter available,
/// none active" cue on an autofilter button (`trame-shared-filter`).
pub(crate) fn draw_chevron<S: DrawSurface>(s: &mut S, bounds: Rect, c: Color) {
    let (bx, by, w, h) = (bounds.x0, bounds.y0, bounds.width(), bounds.height());
    let cx = bx + w / 2.0;
    s.stroke_line(
        ambre_draw::Line::new((bx, by), (cx, by + h)),
        c,
        ambre_core::Px::<ambre_core::Surface>::new(1.0),
    );
    s.stroke_line(
        ambre_draw::Line::new((bx + w, by), (cx, by + h)),
        c,
        ambre_core::Px::<ambre_core::Surface>::new(1.0),
    );
}

/// Stroke the horizontal `line` dashed, left to right, the dashes offset left
/// by `phase` (the marching-ants crawl, `trame-clipboard`).
pub(crate) fn dashed_h<S: DrawSurface>(
    s: &mut S,
    line: ambre_draw::Line,
    c: Color,
    phase: Px<Surface>,
) {
    let (x0, x1, y) = (line.p0.x, line.p1.x, line.p0.y);
    let mut t = x0 - phase.get();
    while t < x1 {
        let a = t.max(x0);
        let b = (t + MARCHING_DASH.get()).min(x1);
        if b > a {
            s.stroke_line(
                ambre_draw::Line::new((a, y), (b, y)),
                c,
                ambre_core::Px::<ambre_core::Surface>::new(1.0),
            );
        }
        t += MARCHING_PERIOD.get();
    }
}

/// Stroke the vertical `line` dashed, top to bottom (see [`dashed_h`]).
pub(crate) fn dashed_v<S: DrawSurface>(
    s: &mut S,
    line: ambre_draw::Line,
    c: Color,
    phase: Px<Surface>,
) {
    let (y0, y1, x) = (line.p0.y, line.p1.y, line.p0.x);
    let mut t = y0 - phase.get();
    while t < y1 {
        let a = t.max(y0);
        let b = (t + MARCHING_DASH.get()).min(y1);
        if b > a {
            s.stroke_line(
                ambre_draw::Line::new((x, a), (x, b)),
                c,
                ambre_core::Px::<ambre_core::Surface>::new(1.0),
            );
        }
        t += MARCHING_PERIOD.get();
    }
}

/// The ground of the header strips: grey while this reader has a filter
/// view open on the sheet (`TRAME-UI-245`).
pub(crate) fn header_ground(view: crate::ui::data_tools::ViewOpen) -> render::HeaderGround {
    match view {
        crate::ui::data_tools::ViewOpen::Closed => render::HeaderGround::Plain,
        crate::ui::data_tools::ViewOpen::Open => render::HeaderGround::View,
    }
}

/// The outline of the active cell and of a selected range (`TRAME-UI-212`).
const OUTLINE: Px<Surface> = Px::<Surface>::new(2.0);

/// How far a dashed frame reaches past the cells it frames.
const DASHED_REACH: Px<Surface> = Px::<Surface>::new(2.0);

/// A dashed frame around `range`, its dashes moved by `phase`.
fn dashed_frame<S: DrawSurface>(surface: &mut S, range: Rect, color: Color, phase: Px<Surface>) {
    let Rect { x0, y0, x1, y1 } = range;
    let line = |from: (f64, f64), to: (f64, f64)| ambre_draw::Line::new(from, to);
    dashed_h(surface, line((x0, y0), (x1, y0)), color, phase);
    dashed_h(surface, line((x0, y1), (x1, y1)), color, phase);
    dashed_v(surface, line((x0, y0), (x0, y1)), color, phase);
    dashed_v(surface, line((x1, y0), (x1, y1)), color, phase);
}

/// What the button in a cell shows.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ButtonIcon {
    /// It opens a list, or the filter of a column that filters nothing.
    Chevron,
    /// The column filters its rows.
    Funnel,
}

/// The button of a cell, its glyph inset so it reads inside. The button scales
/// with the zoom, and so does the inset.
fn draw_cell_button<S: DrawSurface>(
    surface: &mut S,
    state: &TrameUiState,
    palette: &Palette,
    button: Rect,
    icon: ButtonIcon,
) {
    surface.fill_rect(button, palette.header_bg);
    surface.stroke_rect(button, palette.grid_line, Px::<Surface>::new(1.0));
    let pad = 3.0 * state.zoom.get();
    let (x, y) = (button.x0 + pad, button.y0 + pad);
    let width = (button.width() - 2.0 * pad).max(0.0);
    let height = (button.height() - 2.0 * pad).max(0.0);
    match icon {
        ButtonIcon::Funnel => {
            draw_funnel(
                surface,
                Rect::new(x, y, x + width, y + height),
                palette.selection,
            );
        }
        ButtonIcon::Chevron => {
            let chevron = Rect::new(x, y, x + width, y + height * 0.7);
            draw_chevron(surface, chevron, palette.header_text);
        }
    }
}

/// Draw the overlay layer (headers + active border + header labels + HUD).
/// This is re-rendered every dirty frame onto the swapchain after the cells
/// layer has been blitted from its persistent offscreen.
pub fn draw_overlay<S: DrawSurface>(
    surface: &mut S,
    state: &TrameUiState,
    palette: &Palette,
    pen: TextPen<'_>,
    clock: &dyn Clock,
    stats: &mut DrawStats,
) {
    let TextPen {
        font_cx,
        cache: text_cache,
        pass: text_pass,
    } = pen;
    let t0 = clock.now();

    let layout = screen_layout(state);
    // Where a chart stands, the marks of the cells under it do not show.
    let covers = Covers::of(state);

    // -- 1. Fixed header strips (bg + active tint + separator + labels), via
    //       the shared primitives. The primitives clip the active tint to the
    //       visible range, so passing the raw active index is safe. -----------
    let hover_col = match state.hover_header {
        Some(grid::HeaderHit::ColBody(c)) => Some(c),
        _ => None,
    };
    let hover_row = match state.hover_header {
        Some(grid::HeaderHit::RowBody(r)) => Some(r),
        _ => None,
    };
    let hover_corner =
        render::CornerHover::from_bool(matches!(state.hover_header, Some(grid::HeaderHit::Corner)));
    // A user who hid the strips sees none of them (`CHROME-276`).
    let ground = header_ground(state.view_open);
    // A selected chart takes the selection: the cells keep theirs for when the
    // user comes back, and show none (`TRAME-UI-335`).
    let of_cells = state.floating.selected().is_none();
    let sel = &state.selection;
    let selected: Vec<CellRect> = sel.rects().filter(|_| of_cells).collect();
    if state.headers == grid::HeaderStrips::Shown {
        render::draw_col_headers_on(
            surface,
            &layout,
            palette,
            ground,
            render::StripMarks {
                active: Some(state.active_col()),
                hover: hover_col,
                selected: &selected.iter().map(|rect| rect.cols()).collect::<Vec<_>>(),
            },
            TextPen {
                font_cx,
                cache: text_cache,
                pass: text_pass,
            },
        );
        render::draw_row_headers_on(
            surface,
            &layout,
            palette,
            ground,
            render::StripMarks {
                active: Some(state.active_row()),
                hover: hover_row,
                selected: &selected.iter().map(|rect| rect.rows()).collect::<Vec<_>>(),
            },
            hover_corner,
            TextPen {
                font_cx,
                cache: text_cache,
                pass: text_pass,
            },
        );
    }

    // -- 1b. Funnel badge on the filtered column's letter header (`trame-shared-filter`), kept
    //        as a secondary cue alongside the first-row autofilter buttons below.
    //        Drawn only when the column is within the visible span.
    if let Some(fcol) = state.filtered_col
        && state.headers == grid::HeaderStrips::Shown
        && fcol >= layout.origin_col
        && fcol <= layout.origin_col + state.viewport_cols
    {
        let cell = layout.cell_rect(CellPos::new(layout.origin_row, fcol));
        // Anchor the badge to the header strip, right-aligned in the cell. The
        // glyph scales with the grid zoom so it tracks the zoomed header letters.
        let z = state.zoom.get();
        let w = 8.0 * z;
        let h = 7.0 * z;
        let bx = (cell.x1 - w - 3.0 * z).max(cell.x0 + 2.0);
        let by = layout.top.get() + (layout.header_height.get() - h) / 2.0;
        draw_funnel(
            surface,
            Rect::new(bx, by, bx + w, by + h),
            palette.selection,
        );
    }

    // -- 1b'. Autofilter buttons on the header row of the filtered block
    //         (`TRAME-FEAT-027`): while the sheet holds a filter, each column of
    //         the data block around the active cell draws a small button at the
    //         right edge of its first-row cell -- a chevron when the column is
    //         unfiltered, a funnel when the filter targets it. A sheet with no
    //         filter draws none: the menu and the panel reach the popover.
    if let Some(region) = state.filter_band() {
        let band_row = region.top_left.row;
        for col in region.cols() {
            let Some(r) = state.filter_button_rect(CellPos::new(band_row, col)) else {
                continue;
            };
            let icon = if state.filtered_col == Some(col) {
                ButtonIcon::Funnel
            } else {
                ButtonIcon::Chevron
            };
            covers.show(surface, r.inflate(1.0, 1.0), |surface| {
                draw_cell_button(surface, state, palette, r, icon);
            });
        }
    }

    // -- 1b''. The arrow of a list cell (`TRAME-UI-246`): while a list rule
    //          covers the active cell, a chevron button at its right edge opens
    //          the values. The press, or Alt+Down, raises the dropdown.
    if let Some(r) = state.list_button_rect() {
        covers.show(surface, r.inflate(1.0, 1.0), |surface| {
            draw_cell_button(surface, state, palette, r, ButtonIcon::Chevron);
        });
    }

    // -- 1c. Find matches (`trame-find-replace`): a translucent highlight behind each matched
    //        cell so every hit is visible at a glance; the focused match is the
    //        active cell, so it also carries the active border drawn below.
    if !state.find_matches.is_empty() {
        for &at in &state.find_matches {
            if let Some(cell) = state.cell_pixel_rect(at) {
                covers.show(surface, cell, |surface| {
                    surface.fill_rect(cell, palette.selection.with_alpha(0.28));
                });
            }
        }
    }

    // -- 1c'. Comment marks (`TRAME-UI-221`): a triangle in the top-right
    //         corner of each cell that holds an open thread. Its side scales
    //         with the zoom, and never exceeds half the cell.
    for &at in &state.comment_marks {
        if let Some(cell) = state.cell_pixel_rect(at) {
            let side = (6.0 * state.zoom.get())
                .min(cell.width() / 2.0)
                .min(cell.height() / 2.0);
            covers.show(surface, cell, |surface| {
                fill_corner_mark(surface, cell, side, palette.selection);
            });
        }
    }

    // -- 1d. The cells of the collaborators, under the user's own marks.
    super::colleagues::draw_colleagues(
        surface,
        state,
        &covers,
        TextPen {
            font_cx,
            cache: text_cache,
            pass: text_pass,
        },
    );

    // -- 1e. Whole-axis selection band (`trame-selection`). A virtual column/row
    //        selection has no on-screen rectangle bounding it, so fill the whole
    //        band over the grid area. The strips marked its headers.
    if of_cells && sel.kind != grid::SelKind::Cells {
        let (band_x0, band_x1, band_y0, band_y1) = match sel.kind {
            grid::SelKind::Cols => {
                let (c1, c2) = (
                    sel.anchor.col.min(sel.corner.col),
                    sel.anchor.col.max(sel.corner.col),
                );
                let x0 = state.col_x(c1).max(state.header_w());
                let x1 = (state.col_x(c2) + state.col_width_of(c2)).min(state.canvas_width);
                (
                    x0.get(),
                    x1.get(),
                    state.header_h().get(),
                    state.grid_bottom().get(),
                )
            }
            _ => {
                let (r1, r2) = (
                    sel.anchor.row.min(sel.corner.row),
                    sel.anchor.row.max(sel.corner.row),
                );
                let y0 = state.row_y(r1).max(state.header_h());
                let y1 = (state.row_y(r2) + state.row_height_of(r2)).min(state.grid_bottom());
                (
                    state.header_w().get(),
                    state.canvas_width.get(),
                    y0.get(),
                    y1.get(),
                )
            }
        };
        if band_x1 > band_x0 && band_y1 > band_y0 {
            let band = Rect::new(band_x0, band_y0, band_x1, band_y1);
            covers.show(surface, band, |surface| {
                surface.fill_rect(band, palette.selection.with_alpha(0.16));
            });
        }
    }

    // -- 2. Selection (range fills + outlines) and active-cell border. --------
    // Lives in the overlay so it tracks the selection on every frame regardless
    // of scroll shifts in the persistent layer. A lone single cell shows only
    // the active border (no fill); any multi-cell or disjoint selection fills
    // each rectangle with a translucent tint and outlines it. Skipped for a
    // whole-axis band (drawn above): its `bounds()` collapses to row/col 0.
    if of_cells && sel.kind == grid::SelKind::Cells && sel.is_multi() {
        for rect in state.selection_rects() {
            if let Some(rect) = state.range_pixel_rect(rect) {
                covers.show(surface, rect.inflate(1.0, 1.0), |surface| {
                    surface.fill_rect(rect, palette.selection.with_alpha(0.16));
                    // The 2px outline of the mockup's range (`TRAME-UI-212`).
                    surface.stroke_rect(rect, palette.selection, OUTLINE);
                });
            }
        }
    }
    // The active-cell 2px border is drawn only for a lone single-cell selection
    // (Excel behaviour). In a multi-cell / disjoint selection the range fill +
    // outline already mark the selection as one block. A separate border on the
    // active cell would then read as a spurious second selection following the
    // cursor. When the active cell sits in a merged block the border wraps the
    // whole block, so the merge reads as one selected cell.
    if of_cells
        && sel.kind == grid::SelKind::Cells
        && !sel.is_multi()
        && let Some(cell) = state
            .active_merge_rect()
            .or_else(|| state.cell_pixel_rect(state.active_cell()))
    {
        covers.show(surface, cell.inflate(1.0, 1.0), |surface| {
            surface.stroke_rect(cell, palette.selection, OUTLINE);
        });
    }

    // -- 2b. Clipboard marching-ants marquee (`trame-clipboard`). A dashed rectangle around
    //        the copied/cut range, its dashes crawling so the marquee animates.
    if let Some(rect) = state.clipboard_anchor
        && let Some(range) = state.range_pixel_rect(rect)
    {
        let phase = Px::<Surface>::new((clock.now().get() / 40.0) % MARCHING_PERIOD.get());
        covers.show(
            surface,
            range.inflate(DASHED_REACH.get(), DASHED_REACH.get()),
            |surface| {
                dashed_frame(surface, range, palette.selection, phase);
            },
        );
    }

    // -- 2c. Autofill (`trame-autofill`): a dashed preview outline of the destination
    //        rectangle while the handle is dragged, then the small blue handle
    //        square at the selection's bottom-right corner.
    if let Some(rect) = state.fill_preview
        && let Some(range) = state.range_pixel_rect(rect)
    {
        covers.show(
            surface,
            range.inflate(DASHED_REACH.get(), DASHED_REACH.get()),
            |surface| {
                dashed_frame(surface, range, palette.selection, Px::<Surface>::ZERO);
            },
        );
    }
    super::floating::draw_floating_selection(surface, state, palette, &covers);

    // -- 2d. Header resize guide (`trame-resize`): a full-height/width line at the
    //        prospective boundary while a header border is dragged.
    match state.resize_preview {
        Some(grid::ResizePreview::Col(x)) => {
            let (x, bottom) = (x.get(), state.grid_bottom().get());
            surface.stroke_line(
                ambre_draw::Line::new((x, layout.top.get()), (x, bottom)),
                palette.selection,
                ambre_core::Px::<ambre_core::Surface>::new(1.0),
            );
        }
        Some(grid::ResizePreview::Row(y)) => {
            let (y, right) = (y.get(), state.canvas_width.get());
            surface.stroke_line(
                ambre_draw::Line::new((0.0, y), (right, y)),
                palette.selection,
                ambre_core::Px::<ambre_core::Surface>::new(1.0),
            );
        }
        None => {}
    }

    // -- 2d bis. Header reorder guide: a bold full-height/width line at the
    //            prospective insertion boundary while a selected column/row is
    //            dragged to a new position (Excel-style reorder preview).
    match state.reorder_preview {
        Some(grid::AxisPos::Col(i)) => {
            let (x, bottom) = (state.col_x(i).get(), state.grid_bottom().get());
            surface.stroke_line(
                ambre_draw::Line::new((x, layout.top.get()), (x, bottom)),
                palette.selection,
                ambre_core::Px::<ambre_core::Surface>::new(2.5),
            );
        }
        Some(grid::AxisPos::Row(i)) => {
            let (y, right) = (state.row_y(i).get(), state.canvas_width.get());
            surface.stroke_line(
                ambre_draw::Line::new((0.0, y), (right, y)),
                palette.selection,
                ambre_core::Px::<ambre_core::Surface>::new(2.5),
            );
        }
        None => {}
    }

    // -- 2e. Inline insert "+" badge on the hovered header boundary (`trame-headers`).
    match state.insert_hint {
        // ColInsert(i) inserts left of column i, that is, at column i's left edge.
        Some(grid::HeaderHit::ColInsert(i)) => {
            let bx = state.col_x(i).get();
            // At the top of the column separator: the pill hugs the header's top
            // edge rather than floating in its centre.
            let cy = layout.top.get() + BADGE_RADIUS.get() + 1.0;
            let center = kurbo::Point::new(bx, cy);
            draw_insert_badge(surface, center, palette.selection, palette.content_bg);
        }
        Some(grid::HeaderHit::RowInsert(i)) => {
            let by = state.row_y(i).get();
            // At the left of the row separator: the pill hugs the row header's
            // left edge.
            let cx = BADGE_RADIUS.get() + 1.0;
            let center = kurbo::Point::new(cx, by);
            draw_insert_badge(surface, center, palette.selection, palette.content_bg);
        }
        _ => {}
    }
    let t_after_hdrs = clock.now();

    // The perf HUD no longer paints here. Fps and frame timings are published
    // to the DOM status bar (`ambre_canvas::PerfPublisher`) and rendered as
    // plain text. We never shape debug glyphs on the GPU. Only the timing the
    // view feeds the snapshot is recorded.
    stats.headers = t_after_hdrs - t0;
}

/// Draw the handle that fills the cells beside the selection, once the overlay
/// is drawn. The caller leaves it out while a cell is edited: a drag there
/// writes a reference or selects text.
pub(crate) fn draw_fill_handle<S: DrawSurface>(
    surface: &mut S,
    state: &TrameUiState,
    palette: &Palette,
) {
    if state.floating.selected().is_none()
        && let Some(r) = state.fill_handle_rect()
    {
        Covers::of(state).show(surface, r.inflate(1.0, 1.0), |surface| {
            surface.fill_rect(r, palette.selection);
            surface.stroke_rect(r, palette.content_bg, Px::<Surface>::new(1.0));
        });
    }
}
