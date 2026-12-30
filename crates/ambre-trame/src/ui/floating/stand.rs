//! Where the objects stand on the grid, and what a pointer meets.

use ambre_canvas::TextCache;
use ambre_core::id::{Floating, Id};
use ambre_core::index::Len;
use ambre_core::{ContentHash, Doc, Point, Px, Size, Surface, Validated, View};
use ambre_draw::{FontContext, Rect};

use super::Grip;
#[cfg(any(target_arch = "wasm32", test))]
use crate::message::PictureSpot;
use crate::message::{CellPos, CellRect, Col, FloatingBody, FloatingPlace, FloatingView, Row};
use crate::render::object_rect;
use crate::ui::grid::TrameUiState;
use crate::ui::renderer::{Pane, sheet_axes};

/// How far from a handle a pointer still takes it, on the screen.
const HANDLE_REACH: Px<Surface> = Px::<Surface>::new(7.0);

/// The size of a new chart.
const NEW_CHART: Size<Px<Doc>> = Size::new(Px::<Doc>::new(480.0), Px::<Doc>::new(290.0));

/// The least width of a new chart: its legend and a few bars still read.
const NEW_CHART_LEAST_WIDTH: Px<Doc> = Px::<Doc>::new(240.0);

/// The space between a new chart and the cells it reads, and the edges of the
/// view: its handles stay under the pointer.
const NEW_CHART_GAP: f64 = 16.0;

/// `length` of the surface at zoom 1, as the document holds it.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a length inside one cell, or a side of an object"
)]
fn doc(length: f64) -> Px<Doc> {
    Px::<Doc>::new(length as f32)
}

impl TrameUiState {
    /// The box of `view` on the sheet, at zoom 1. An object under the pointer
    /// stands where the pointer holds it.
    #[must_use]
    pub fn floating_rect(&self, view: &FloatingView) -> Rect {
        let held = self.floating.drag().filter(|drag| *drag.id() == view.id);
        if let Some(now) = held.and_then(super::FloatingDrag::now) {
            return now;
        }
        let place = self.floating.place(view);
        object_rect(&sheet_axes(self), place)
    }

    /// The cells the box of `view` stands on.
    pub(crate) fn floating_cells(&self, view: &FloatingView) -> CellRect {
        let rect = self.floating_rect(view);
        let axes = sheet_axes(self);
        // The far edge is a line between two cells, so the last pixel names one.
        let cell = |x: f64, y: f64| {
            CellPos::new(
                axes.row_at(Px::<Surface>::new(y)),
                axes.col_at(Px::<Surface>::new(x)),
            )
        };
        CellRect::spanning(
            cell(rect.x0, rect.y0),
            cell((rect.x1 - 1.0).max(rect.x0), (rect.y1 - 1.0).max(rect.y0)),
        )
    }

    /// The place of an object whose box is `rect`. A corner that
    /// does not move stays as `before` wrote it. A peer who moves the object
    /// while this user resizes it then keeps the move.
    #[must_use]
    pub(crate) fn floating_place_of(&self, rect: Rect, before: &FloatingPlace) -> FloatingPlace {
        let size = Size::new(doc(rect.width()), doc(rect.height()));
        let axes = sheet_axes(self);
        let old = ambre_draw::Point::new(
            axes.col_x(before.cell.col).get() + f64::from(before.inset.x.get()),
            axes.row_y(before.cell.row).get() + f64::from(before.inset.y.get()),
        );
        if (rect.origin() - old).hypot() < 1e-3 {
            return FloatingPlace { size, ..*before };
        }
        let col = axes.col_at(Px::<Surface>::new(rect.x0));
        let row = axes.row_at(Px::<Surface>::new(rect.y0));
        FloatingPlace {
            cell: CellPos::new(row, col),
            inset: Point::new(
                doc(rect.x0 - axes.col_x(col).get()),
                doc(rect.y0 - axes.row_y(row).get()),
            ),
            size,
        }
    }

    /// The pane under `at`, and the point of the sheet it shows there.
    #[must_use]
    pub(crate) fn sheet_point(&self, at: Point<Px<View>>) -> Option<(Pane, ambre_draw::Point)> {
        let at = ambre_draw::Point::new(f64::from(at.x.get()), f64::from(at.y.get()));
        let pane = Pane::under(self, at)?;
        Some((pane, pane.camera(self).inverse() * at))
    }

    /// The object under `at`, and what a press there takes. The handles of
    /// the selected object come first, then the objects from the front.
    #[must_use]
    pub(crate) fn floating_at(&self, at: Point<Px<View>>) -> Option<(&FloatingView, Grip, Pane)> {
        let (pane, point) = self.sheet_point(at)?;
        let reach = HANDLE_REACH.get() / self.zoom.get();
        if let Some(view) = self.floating.selected() {
            let rect = self.floating_rect(view);
            let near = |grip: &Grip| {
                let away = grip.on(rect) - point;
                away.x.abs() <= reach && away.y.abs() <= reach
            };
            if let Some(&grip) = Grip::handles_of(&view.body).iter().find(|grip| near(grip)) {
                return Some((view, grip, pane));
            }
        }
        let mut front = self.floating.all().rev();
        front
            .find(|view| self.floating_rect(view).contains(point))
            .map(|view| (view, Grip::BODY, pane))
    }

    /// Draw each object the grid shows, unless it is drawn already.
    pub(crate) fn lay_floating(&mut self, font_cx: &mut FontContext, text_cache: &mut TextCache) {
        let shown: Vec<(Id<Floating>, Size<Px<Doc>>)> = self
            .floating
            .all()
            .map(|view| (view, self.floating_rect(view)))
            .filter(|(view, _)| !matches!(view.body, FloatingBody::Picture(_)))
            .filter(|(_, rect)| Pane::all().any(|pane| pane.shows(self, *rect)))
            .map(|(view, rect)| {
                let size = Size::new(doc(rect.width()), doc(rect.height()));
                (view.id.clone(), size)
            })
            .collect();
        for (id, size) in shown {
            self.floating.lay(&id, size, font_cx, text_cache);
        }
    }

    /// Where the corner of a picture dropped at `at` stands. `None` on a
    /// header, and past the last line.
    #[cfg(any(target_arch = "wasm32", test))]
    pub(crate) fn picture_spot(&self, at: Point<Px<View>>) -> Option<PictureSpot> {
        let (_, point) = self.sheet_point(at)?;
        let axes = sheet_axes(self);
        let col = axes.col_at(Px::<Surface>::new(point.x));
        let row = axes.row_at(Px::<Surface>::new(point.y));
        Some(PictureSpot {
            cell: CellPos::new(row, col),
            inset: Point::new(
                doc(point.x - axes.col_x(col).get()),
                doc(point.y - axes.row_y(row).get()),
            ),
        })
    }

    /// The files of the pictures the grid shows, each once.
    pub(crate) fn pictures_in_view(&self) -> Vec<Validated<ContentHash>> {
        let mut seen: Vec<Validated<ContentHash>> = Vec::new();
        for view in self.floating.all() {
            if let FloatingBody::Picture(Some(address)) = &view.body
                && !seen.contains(address)
                && Pane::all().any(|pane| pane.shows(self, self.floating_rect(view)))
            {
                seen.push(address.clone());
            }
        }
        seen
    }

    /// The cells a new chart reads: the selection, or the block around a lone
    /// cell. A blank cell beside the block, such as the one Tab lands on,
    /// widens the block by a blank line, which the chart leaves out.
    #[must_use]
    pub(crate) fn chart_range(&self) -> CellRect {
        let taken = self.selection.selected().every_cell();
        if self.selection.is_multi() {
            return taken;
        }
        let Some(mut block) = self.current_region() else {
            return taken;
        };
        let blank = |line: CellRect| {
            let mut cells = line.rows().into_iter().flat_map(|row| {
                let cols = line.cols().into_iter();
                cols.map(move |col| CellPos::new(row, col))
            });
            !cells.any(|at| self.cell_cache.get(&at).is_some_and(|d| !d.text.is_empty()))
        };
        let (start, end) = (block.top_left, block.bottom_right);
        if start.col < end.col {
            if blank(CellRect::spanning(start, CellPos::new(end.row, start.col))) {
                block.top_left.col = start.col + Len::<Col>::ONE;
            } else if blank(CellRect::spanning(CellPos::new(start.row, end.col), end))
                && let Some(col) = end.col.prev()
            {
                block.bottom_right.col = col;
            }
        }
        if start.row < end.row {
            if blank(CellRect::spanning(start, CellPos::new(start.row, end.col))) {
                block.top_left.row = start.row + Len::<Row>::ONE;
            } else if blank(CellRect::spanning(CellPos::new(end.row, start.col), end))
                && let Some(row) = end.row.prev()
            {
                block.bottom_right.row = row;
            }
        }
        block
    }

    /// Where a new chart of `range` stands. It never covers its cells
    /// (`TRAME-UI-334`): beside them when the view has the room, else under
    /// their last row. Cells that reach the last row of the sheet leave the
    /// right side alone, out of the view, and the caller scrolls there.
    #[must_use]
    pub(crate) fn new_chart_place(&self, range: CellRect) -> FloatingPlace {
        let axes = sheet_axes(self);
        let shown = Pane::SCROLLED.region(self);
        // A view narrower than a chart, as on a phone, gets a narrower one.
        let widest = f64::from(NEW_CHART.width.get());
        let least = f64::from(NEW_CHART_LEAST_WIDTH.get());
        let width = (shown.width() - 2.0 * NEW_CHART_GAP).clamp(least, widest);
        let height = f64::from(NEW_CHART.height.get());
        let within = |at: f64, start: f64, end: f64, length: f64| {
            at.min(end - NEW_CHART_GAP - length).max(start)
        };
        let last = range.bottom_right;
        let past = |edge: f64| edge + NEW_CHART_GAP;
        let beside = (last.col < crate::LAST_COL).then(|| {
            let edge = axes.col_x(last.col + Len::<Col>::ONE).get();
            let top = axes.row_y(range.top_left.row).get();
            ambre_draw::Point::new(
                past(edge).max(shown.x0),
                within(top, shown.y0, shown.y1, height),
            )
        });
        let under = (last.row < crate::LAST_ROW).then(|| {
            let edge = axes.row_y(last.row + Len::<Row>::ONE).get();
            let left = axes.col_x(range.top_left.col).get();
            ambre_draw::Point::new(
                // Its left handles stand clear of the headers.
                within(left, shown.x0 + NEW_CHART_GAP, shown.x1, width),
                past(edge).max(shown.y0),
            )
        });
        let fits = beside.filter(|at| at.x + width + NEW_CHART_GAP <= shown.x1);
        // Cells that fill the sheet leave no place free of them.
        let at = fits.or(under).or(beside).unwrap_or(shown.origin());
        let first = FloatingPlace {
            cell: CellPos::ORIGIN,
            inset: Point::new(Px::<Doc>::ZERO, Px::<Doc>::ZERO),
            size: NEW_CHART,
        };
        self.floating_place_of(Rect::from_origin_size(at, (width, height)), &first)
    }
}
