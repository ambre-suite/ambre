//! Where the objects stand on the grid, and what a pointer meets.

use ambre_core::id::{Floating, Id};
use ambre_core::index::{Len, Pos};
use ambre_core::{Doc, Point, Px, Size, Surface, View};
use ambre_draw::{FontContext, Rect};

use super::Grip;
use crate::message::{CellPos, CellRect, Col, FloatingPlace, FloatingView, Row};
use crate::ui::grid::{SelKind, TrameUiState};
use crate::ui::renderer::{Pane, sheet_axes};

/// How far from a handle a pointer still takes it, on the screen.
const HANDLE_REACH: Px<Surface> = Px::<Surface>::new(7.0);

/// The size of a new chart.
const NEW_CHART: Size<Px<Doc>> = Size::new(Px::<Doc>::new(480.0), Px::<Doc>::new(290.0));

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
        let axes = sheet_axes(self);
        let at = ambre_draw::Point::new(
            axes.col_x(place.cell.col).get() + f64::from(place.inset.x.get()),
            axes.row_y(place.cell.row).get() + f64::from(place.inset.y.get()),
        );
        let size = (
            f64::from(place.size.width.get()),
            f64::from(place.size.height.get()),
        );
        Rect::from_origin_size(at, size)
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
            if let Some(grip) = Grip::HANDLES.into_iter().find(near) {
                return Some((view, grip, pane));
            }
        }
        let mut front = self.floating.all().rev();
        front
            .find(|view| self.floating_rect(view).contains(point))
            .map(|view| (view, Grip::BODY, pane))
    }

    /// Draw each object the grid shows, unless it is drawn already.
    pub(crate) fn lay_floating(&mut self, font_cx: &mut FontContext) {
        let shown: Vec<(Id<Floating>, Size<Px<Doc>>)> = self
            .floating
            .all()
            .map(|view| (view, self.floating_rect(view)))
            .filter(|(_, rect)| Pane::all().any(|pane| pane.shows(self, *rect)))
            .map(|(view, rect)| {
                let size = Size::new(doc(rect.width()), doc(rect.height()));
                (view.id.clone(), size)
            })
            .collect();
        for (id, size) in shown {
            self.floating.lay(&id, size, font_cx);
        }
    }

    /// The cells a new chart reads: the selection, or the block around a lone
    /// cell.
    #[must_use]
    pub(crate) fn chart_range(&self) -> CellRect {
        let bounds = self.selection.bounds();
        match self.selection.kind {
            SelKind::Cells if self.selection.is_multi() => bounds,
            SelKind::Cells => self.current_region().unwrap_or(bounds),
            SelKind::Cols => CellRect::spanning(
                CellPos::new(Pos::<Row>::ZERO, bounds.top_left.col),
                CellPos::new(crate::LAST_ROW, bounds.bottom_right.col),
            ),
            SelKind::Rows => CellRect::spanning(
                CellPos::new(bounds.top_left.row, Pos::<Col>::ZERO),
                CellPos::new(bounds.bottom_right.row, crate::LAST_COL),
            ),
        }
    }

    /// Where a new chart of `range` stands: on the right of its cells, and
    /// always in the view (`TRAME-UI-320`).
    #[must_use]
    pub(crate) fn new_chart_place(&self, range: CellRect) -> FloatingPlace {
        let axes = sheet_axes(self);
        let shown = Pane::SCROLLED.region(self);
        let (width, height) = (
            f64::from(NEW_CHART.width.get()),
            f64::from(NEW_CHART.height.get()),
        );
        let past = (range.bottom_right.col + Len::<Col>::ONE).min(crate::LAST_COL);
        let within = |at: f64, start: f64, end: f64, length: f64| {
            at.min(end - NEW_CHART_GAP - length).max(start)
        };
        let x = axes.col_x(past).get() + NEW_CHART_GAP;
        let y = axes.row_y(range.top_left.row).get();
        let at = ambre_draw::Point::new(
            within(x, shown.x0, shown.x1, width),
            within(y, shown.y0, shown.y1, height),
        );
        let first = FloatingPlace {
            cell: CellPos::ORIGIN,
            inset: Point::new(Px::<Doc>::ZERO, Px::<Doc>::ZERO),
            size: NEW_CHART,
        };
        self.floating_place_of(Rect::from_origin_size(at, (width, height)), &first)
    }
}
