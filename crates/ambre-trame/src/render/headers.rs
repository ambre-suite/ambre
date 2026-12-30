// ambre-trame/src/render/headers.rs.rs
//
// Part of the Trame software renderer, split out of render.rs by concern.
// Submodule of `render`; reaches sibling helpers, constants and imports through
// the `use super::*` glob (the parent re-exports every renderer item).

use super::*;
use ambre_core::index::{Axis, Len, Pos, Span};

// -----------------------------------------------------------------------------
// draw_col_headers_on / draw_row_headers_on -- fixed header strips
// -----------------------------------------------------------------------------

/// The ground of the header strips. A reader with a filter view open sees a
/// warm grey, a neutral token. The headers of the active cell then stay the
/// only accent ones (`TRAME-UI-245`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HeaderGround {
    /// The plain strip of every sheet.
    #[default]
    Plain,
    /// The strip while this reader has a filter view open.
    View,
}

impl HeaderGround {
    /// The colour the strip fills with under `palette`.
    pub fn color(self, palette: &Palette) -> Color {
        match self {
            Self::Plain => palette.header_bg,
            Self::View => palette.grid_line,
        }
    }
}

/// What a header strip marks of one axis. The PDF export marks nothing.
#[derive(Debug, Clone, Copy)]
pub struct StripMarks<'a, L: Axis> {
    /// The line of the active cell, whose label reads in the selection colour.
    pub active: Option<Pos<L>>,
    /// The line under the pointer.
    pub hover: Option<Pos<L>>,
    /// The lines each rectangle of the selection covers (`TRAME-UI-187`).
    pub selected: &'a [Span<L>],
}

impl<L: Axis> Default for StripMarks<'_, L> {
    fn default() -> Self {
        Self {
            active: None,
            hover: None,
            selected: &[],
        }
    }
}

impl<L: Axis> StripMarks<'_, L> {
    /// Whether the selection or the active cell marks `line`.
    fn marks(&self, line: Pos<L>) -> bool {
        self.active == Some(line) || self.selected.iter().any(|lines| lines.contains(line))
    }

    /// The hovered line, unless it carries the stronger mark already.
    fn hovered(&self) -> Option<Pos<L>> {
        self.hover.filter(|line| !self.marks(*line))
    }
}

/// The stretches of a strip its marked lines take. `lines` gives each line on
/// screen with its two edges, in order. Neighbours join, so a tint shows no
/// seam between them.
fn marked_stretches<L: Axis>(
    marks: &StripMarks<'_, L>,
    lines: impl Iterator<Item = (Pos<L>, f64, f64)>,
) -> Vec<(f64, f64)> {
    let mut stretches: Vec<(f64, f64)> = Vec::new();
    for (_, start, end) in lines.filter(|(line, ..)| marks.marks(*line)) {
        match stretches.last_mut() {
            Some(last) if last.1 == start => last.1 = end,
            _ => stretches.push((start, end)),
        }
    }
    stretches
}

/// Draw the top column-header strip. First the opaque background, the hover tint
/// and the tint of the lines the selection covers. Then the bottom separator,
/// and the A/B/C labels.
pub fn draw_col_headers_on<S: DrawSurface>(
    surface: &mut S,
    layout: &GridLayout<'_>,
    palette: &Palette,
    ground: HeaderGround,
    marks: StripMarks<'_, Col>,
    pen: TextPen<'_>,
) {
    let TextPen {
        font_cx,
        cache: text_cache,
        pass: text_pass,
    } = pen;
    // The surface draws in bare f64: the lengths unwrap once, here.
    let w = layout.width.get();
    let hh = layout.header_height.get();
    let top = layout.top.get();

    // Opaque background over the full top strip (corner included).
    surface.fill_rect(Rect::new(0.0, top, w, top + hh), ground.color(palette));

    // Hover tint, on a column that carries no stronger mark.
    if let Some(col) = marks.hovered()
        && layout.shows_col(col)
    {
        let x = layout.col_left(col).get();
        if x < w {
            surface.fill_rect(
                Rect::new(x, top, x + layout.col_w(col).get(), top + hh),
                palette.header_hover,
            );
        }
    }

    // The columns of the selection, over the ground and under the labels.
    let mut edge = layout.header_width.get();
    let shown = layout.shown_cols().map_while(|col| {
        let start = edge;
        edge += layout.col_w(col).get();
        (start < w).then_some((col, start, edge))
    });
    for (x0, x1) in marked_stretches(&marks, shown) {
        surface.fill_rect(Rect::new(x0, top, x1, top + hh), palette.header_active);
    }

    // Bottom separator.
    surface.stroke_line(
        ambre_draw::Line::new((0.0, top + hh), (w, top + hh)),
        palette.header_border,
        ambre_core::Px::<ambre_core::Surface>::new(1.0),
    );

    // Per-column separators: a vertical hairline at each column's right edge, so
    // the letter cells read as discrete buttons (`trame-headers`). Walks the same
    // visible columns as the label loop below, independent of `text_pass`.
    {
        let mut col_x = layout.header_width.get();
        for col in layout.shown_cols() {
            if col_x >= w {
                break;
            }
            let edge = col_x + layout.col_w(col).get();
            surface.stroke_line(
                ambre_draw::Line::new((edge, top), (edge, top + hh)),
                palette.header_border,
                ambre_core::Px::<ambre_core::Surface>::new(1.0),
            );
            col_x = edge;
        }
    }

    if text_pass == TextPass::Shapes {
        return;
    }
    // The head of the active column reads in the accent, as the mockup's
    // `hd-on` (`TRAME-UI-213`).
    let brush = Brush::Solid(palette.header_text);
    let active = Brush::Solid(palette.selection);
    let mut col_x = layout.header_width.get();
    for col in layout.shown_cols() {
        if col_x >= w {
            break;
        }
        let cw = layout.col_w(col).get();
        let label = col_label(col);
        let lyt: &Layout<ParleyBrush> = text_cache.get_or_build(
            font_cx,
            &label,
            ambre_canvas::Look {
                align: Alignment::Center,
                ..ambre_canvas::Look::body(
                    HEADER_SIZE.zoomed(layout.zoom),
                    Px::<View>::new(cw as f32),
                )
            },
        );
        let text_h = lyt.height() as f64;
        let y_off = ((hh - text_h) / 2.0).max(0.0);
        let needs_clip = text_h > hh;
        if needs_clip {
            surface.push_clip(Rect::new(col_x, top, col_x + cw, top + hh));
        }
        let pen = if Some(col) == marks.active {
            &active
        } else {
            &brush
        };
        draw_layout_runs(surface, lyt, &label, Point::new(col_x, top + y_off), pen);
        if needs_clip {
            surface.pop_clip();
        }
        col_x += cw;
    }
}

ambre_core::define_flag! {
    /// Whether the pointer rests on the top-left select-all corner.
    pub enum CornerHover {
        /// The pointer is elsewhere: the corner draws plain.
        Plain,
        /// The pointer rests on the corner: it draws the hover tint.
        Hovered,
    }
}

/// Draw the left row-header strip. First the opaque background, the hover tint
/// and the tint of the lines the selection covers. Then the right separator, and
/// the 1/2/3 numbers. `hover_corner` tints the top-left select-all corner.
pub fn draw_row_headers_on<S: DrawSurface>(
    surface: &mut S,
    layout: &GridLayout<'_>,
    palette: &Palette,
    ground: HeaderGround,
    marks: StripMarks<'_, Row>,
    hover_corner: CornerHover,
    pen: TextPen<'_>,
) {
    let TextPen {
        font_cx,
        cache: text_cache,
        pass: text_pass,
    } = pen;
    // The surface draws in bare f64: the lengths unwrap once, here.
    let h = layout.height.get();
    let hw = layout.header_width.get();
    let top = layout.top.get();
    let cells_top = layout.cells_top().get();

    // Opaque background over the full left strip (below the formula bar band).
    surface.fill_rect(Rect::new(0.0, top, hw, h), ground.color(palette));

    // Hover tint on the top-left corner (select-all affordance). The corner is
    // the last bg drawn over this region, so the tint sits cleanly on top.
    if hover_corner == CornerHover::Hovered {
        surface.fill_rect(Rect::new(0.0, top, hw, cells_top), palette.header_hover);
    }

    // Hover tint, on a shown row that carries no stronger mark.
    if let Some(row) = marks.hovered()
        && layout.shows_row(row)
        && !layout.is_hidden(row)
    {
        let y = layout.row_top(row).get();
        if y < h {
            surface.fill_rect(
                Rect::new(0.0, y, hw, y + layout.row_h(row).get()),
                palette.header_hover,
            );
        }
    }

    // The rows of the selection, in collapsed (filtered) row space: a hidden
    // row takes no slot, so it is never met.
    let (mut slot, mut edge) = (Len::<Row>::ZERO, cells_top);
    let shown = std::iter::from_fn(|| {
        let row = layout.row_at_slot(slot).filter(|_| edge < h)?;
        let start = edge;
        edge += layout.row_h(row).get();
        slot += Len::<Row>::ONE;
        Some((row, start, edge))
    });
    for (y0, y1) in marked_stretches(&marks, shown) {
        surface.fill_rect(Rect::new(0.0, y0, hw, y1), palette.header_active);
    }

    // Right separator.
    surface.stroke_line(
        ambre_draw::Line::new((hw, top), (hw, h)),
        palette.header_border,
        ambre_core::Px::<ambre_core::Surface>::new(1.0),
    );

    // Per-row separators: a horizontal hairline at each visible row's bottom edge,
    // so the numbers read as discrete buttons (`trame-headers`). Walks the collapsed
    // (filtered) row space like the number loop, independent of `text_pass`.
    {
        let mut slot = Len::<Row>::ZERO;
        let mut row_y = cells_top;
        while let Some(row) = layout.row_at_slot(slot) {
            if row_y >= h {
                break;
            }
            let edge = row_y + layout.row_h(row).get();
            surface.stroke_line(
                ambre_draw::Line::new((0.0, edge), (hw, edge)),
                palette.header_border,
                ambre_core::Px::<ambre_core::Surface>::new(1.0),
            );
            row_y = edge;
            slot += Len::<Row>::ONE;
        }
    }

    if text_pass == TextPass::Shapes {
        return;
    }
    let brush = Brush::Solid(palette.header_text);
    let active = Brush::Solid(palette.selection);
    let max_width = (hw - 8.0) as f32;
    // Clip every row label to the strip. The last visible row is usually
    // partial. Its vertically centred number would otherwise spill below the
    // grid bottom and bleed through onto the sheet-tab strip
    // (`trame-sheets`).
    surface.push_clip(Rect::new(0.0, cells_top, hw, h));
    // Walk the visible rows, accumulating their variable heights. `slot` only
    // tracks how many visible rows we have drawn (for `row_at_slot`); `row_y` is
    // the running pixel top.
    let mut slot = Len::<Row>::ZERO;
    let mut row_y = cells_top;
    while let Some(row) = layout.row_at_slot(slot) {
        if row_y >= h {
            break;
        }
        let rh = layout.row_h(row).get();
        let label = row_label(row);
        let lyt: &Layout<ParleyBrush> = text_cache.get_or_build(
            font_cx,
            &label,
            ambre_canvas::Look {
                align: Alignment::Center,
                ..ambre_canvas::Look::body(
                    HEADER_SIZE.zoomed(layout.zoom),
                    Px::<View>::new(max_width),
                )
            },
        );
        let text_h = lyt.height() as f64;
        let y_off = ((rh - text_h) / 2.0).max(0.0);
        let needs_clip = text_h > rh;
        if needs_clip {
            surface.push_clip(Rect::new(0.0, row_y, hw, row_y + rh));
        }
        let pen = if Some(row) == marks.active {
            &active
        } else {
            &brush
        };
        draw_layout_runs(surface, lyt, &label, Point::new(4.0, row_y + y_off), pen);
        if needs_clip {
            surface.pop_clip();
        }
        row_y += rh;
        slot += Len::<Row>::ONE;
    }
    surface.pop_clip();
}
