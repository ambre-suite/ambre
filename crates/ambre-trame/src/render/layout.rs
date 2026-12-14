// ambre-trame/src/render/layout.rs.rs
//
// Part of the Trame software renderer, split out of render.rs by concern.
// Submodule of `render`; reaches sibling helpers, constants and imports through
// the `use super::*` glob (the parent re-exports every renderer item).

use crate::logic::hash::HashMap;
use ambre_core::index::{Delta, Len, Pos, Span};

use ambre_core::{Doc, Px, Surface};

use super::*;

// -----------------------------------------------------------------------------
// GridLayout -- index <-> pixel mapping
// -----------------------------------------------------------------------------

/// Maps absolute grid indices to pixel rectangles on a target surface.
///
/// `origin_row` / `origin_col` are the absolute grid indices pinned to the
/// top-left corner of the content area: the scroll position, cell-aligned for
/// the MVP. For PDF export the origin is `(0, 0)`.
///
/// MVP: uniform `col_width` / `row_height`. The fields are deliberately shaped
/// so a future variable-size layout can add per-index offset slices without
/// breaking callers.
#[derive(Clone, Copy, Debug)]
pub struct GridLayout<'a> {
    /// Absolute grid rows hidden by the shared filter (`trame-shared-filter`),
    /// sorted
    /// ascending. Such rows occupy no vertical space: the row axis collapses over
    /// them, so a hidden row's successors slide up by one `row_height`. Empty
    /// (the common case and PDF export) means a plain uniform layout. The slice
    /// only needs to cover the visible window -- rows beyond it are treated as
    /// visible.
    pub hidden_rows: &'a [Pos<Row>],
    /// Width of the fixed row-number strip on the left.
    pub header_width: Px<Surface>,
    /// Height of the fixed column-letter strip on the top.
    pub header_height: Px<Surface>,
    /// Vertical offset (logical px) of the whole grid from the surface top.
    /// This is the height of any band reserved above the column-header
    /// strip: the formula bar on screen, `0.0` for PDF export.
    pub top: Px<Surface>,
    /// Default column width (content area), used for any column without an
    /// explicit entry in [`col_widths`](Self::col_widths).
    pub col_width: Px<Doc>,
    /// Default row height (content area), used for any row without an explicit
    /// entry in [`row_heights`](Self::row_heights).
    pub row_height: Px<Doc>,
    /// Per-column widths (logical px) keyed by absolute grid column. A column
    /// with no entry (the common case, and PDF export with an empty map) falls
    /// back to the uniform [`col_width`](Self::col_width). Fed by the Logic
    /// thread's `col_widths_{sheet}` map (`trame-resize`).
    pub col_widths: &'a HashMap<Pos<Col>, Px<Doc>>,
    /// Per-row heights keyed by absolute grid row. Row analogue of
    /// [`col_widths`](Self::col_widths).
    pub row_heights: &'a HashMap<Pos<Row>, Px<Doc>>,
    /// Absolute grid column at the content area's left edge.
    pub origin_col: Pos<Col>,
    /// Absolute grid row at the content area's top edge.
    pub origin_row: Pos<Row>,
    /// The frozen pane. Its rows are laid out from the first row under the
    /// column strip. Its columns are laid out from the first column right of
    /// the row strip. The origin lays out the rest, past the band. The walk
    /// and a PDF export freeze nothing.
    pub frozen_rows: Len<Row>,
    /// The frozen columns, counted from the first column.
    pub frozen_cols: Len<Col>,
    /// Full surface width in device pixels (header strip included).
    pub width: Px<Surface>,
    /// Full surface height in device pixels (header strip included).
    pub height: Px<Surface>,
    /// Total columns in the grid (iteration bound).
    pub total_cols: Len<Col>,
    /// Total rows in the grid (iteration bound).
    pub total_rows: Len<Row>,
    /// Application zoom factor (1.0 = 100%). Scales the content-area metrics
    /// (`col_width`/`row_height` and the per-axis maps, which store BASE px). The
    /// header strip sizes (`header_width`/`header_height`) are passed already
    /// scaled by the caller, so they are not re-multiplied here.
    pub zoom: ambre_core::Scale<ambre_core::Doc, ambre_core::View>,
}

impl GridLayout<'_> {
    /// The scrollable content area (everything below + right of the headers).
    pub fn content_area(&self) -> Rect {
        Rect::new(
            self.header_width.get(),
            self.cells_top().get(),
            self.width.get(),
            self.height.get(),
        )
    }

    /// The top of the cells: the reserved band, then the column-letter strip.
    pub fn cells_top(&self) -> Px<Surface> {
        self.top + self.header_height
    }

    /// True if `row` is collapsed by the shared filter (binary search over the
    /// sorted [`hidden_rows`](Self::hidden_rows) slice).
    pub fn is_hidden(&self, row: Pos<Row>) -> bool {
        self.hidden_rows.binary_search(&row).is_ok()
    }

    /// The padding between a cell's side and its text, at the zoom.
    pub fn pad_x(&self) -> ambre_core::Px<ambre_core::Surface> {
        super::CELL_PAD_X.zoomed_on_surface(self.zoom)
    }

    /// Width (logical px) of column `col`: its per-column entry, else the
    /// uniform [`col_width`](Self::col_width).
    pub fn col_w(&self, col: Pos<Col>) -> Px<Surface> {
        let width = self.col_widths.get(&col).copied().unwrap_or(self.col_width);
        width.zoomed_on_surface(self.zoom)
    }

    /// Height (logical px) of row `row`: its per-row entry, else the uniform
    /// [`row_height`](Self::row_height). A hidden row still reports its natural
    /// height (callers skip it explicitly).
    pub fn row_h(&self, row: Pos<Row>) -> Px<Surface> {
        let height = self
            .row_heights
            .get(&row)
            .copied()
            .unwrap_or(self.row_height);
        height.zoomed_on_surface(self.zoom)
    }

    /// X of column `col`'s left edge relative to the surface, summing the
    /// variable widths from [`origin_col`](Self::origin_col). Columns left of the
    /// origin yield a coordinate smaller than [`header_width`](Self::header_width)
    /// (callers clip).
    pub fn col_left(&self, col: Pos<Col>) -> Px<Surface> {
        if col < self.frozen_cols.as_end() {
            return Span::<Col>::new(Pos::<Col>::ZERO, col)
                .into_iter()
                .fold(self.header_width, |x, c| x + self.col_w(c));
        }
        let mut x = self.header_width + self.frozen_width();
        if col >= self.origin_col {
            for c in Span::<Col>::new(self.origin_col, col) {
                x += self.col_w(c);
            }
        } else {
            for c in Span::<Col>::new(col, self.origin_col) {
                x -= self.col_w(c);
            }
        }
        x
    }

    /// Width of the frozen columns.
    pub fn frozen_width(&self) -> Px<Surface> {
        self.frozen_cols
            .span()
            .into_iter()
            .map(|c| self.col_w(c))
            .sum()
    }

    /// Height of the frozen rows the filter leaves shown.
    pub fn frozen_height(&self) -> Px<Surface> {
        self.frozen_rows
            .span()
            .into_iter()
            .filter(|&r| !self.is_hidden(r))
            .map(|r| self.row_h(r))
            .sum()
    }

    /// Y of row `row`'s top edge relative to the surface, summing the variable
    /// heights of the *visible* rows from [`origin_row`](Self::origin_row). The
    /// row axis collapses over filtered rows (`trame-shared-filter`).
    pub fn row_top(&self, row: Pos<Row>) -> Px<Surface> {
        if row < self.frozen_rows.as_end() {
            return Span::<Row>::new(Pos::<Row>::ZERO, row)
                .into_iter()
                .filter(|&r| !self.is_hidden(r))
                .fold(self.cells_top(), |y, r| y + self.row_h(r));
        }
        let mut y = self.cells_top() + self.frozen_height();
        if row >= self.origin_row {
            for r in Span::<Row>::new(self.origin_row, row) {
                if !self.is_hidden(r) {
                    y += self.row_h(r);
                }
            }
        } else {
            for r in Span::<Row>::new(row, self.origin_row) {
                if !self.is_hidden(r) {
                    y -= self.row_h(r);
                }
            }
        }
        y
    }

    /// Absolute grid column whose band contains surface x `px` (in the content
    /// area), walking the variable widths from the origin. `None` left of the
    /// header strip or past the grid's last column, and for a coordinate that
    /// is not finite, which no band holds.
    pub fn col_at(&self, px: Px<Surface>) -> Option<Pos<Col>> {
        if !px.is_finite() || px < self.header_width {
            return None;
        }
        let mut x = self.header_width;
        let scrolled = Span::<Col>::new(self.origin_col, self.total_cols.as_end());
        for col in self.frozen_cols.span().into_iter().chain(scrolled) {
            let w = self.col_w(col);
            if px < x + w {
                return Some(col);
            }
            x += w;
        }
        None
    }

    /// Absolute grid row whose band contains surface y `py` (in the content
    /// area), walking the *visible* variable heights from the origin. `None`
    /// above the header strip or past the grid's last row, and for a
    /// coordinate that is not finite, which no band holds.
    pub fn row_at(&self, py: Px<Surface>) -> Option<Pos<Row>> {
        let cells_top = self.cells_top();
        if !py.is_finite() || py < cells_top {
            return None;
        }
        let mut y = cells_top;
        let scrolled = Span::<Row>::new(self.origin_row, self.total_rows.as_end());
        for row in self.frozen_rows.span().into_iter().chain(scrolled) {
            if !self.is_hidden(row) {
                let h = self.row_h(row);
                if py < y + h {
                    return Some(row);
                }
                y += h;
            }
        }
        None
    }

    /// Signed number of *visible* row slots between [`origin_row`](Self::origin_row)
    /// and `row`. This is the vertical offset (in `row_height` units) at which `row`
    /// is drawn, with the collapsed rows removed. Equals `row - origin_row` when no
    /// row in between is hidden.
    pub fn visible_offset(&self, row: Pos<Row>) -> Delta<Row> {
        let between = Span::<Row>::new(row.min(self.origin_row), row.max(self.origin_row));
        let hidden = self
            .hidden_rows
            .iter()
            .filter(|&&r| between.contains(r))
            .count() as i64;
        let slots = Delta::<Row>::new((row - self.origin_row).get().abs() - hidden);
        if row >= self.origin_row {
            slots
        } else {
            slots.reversed()
        }
    }

    /// The absolute grid row drawn at visible slot `slot`: the frozen rows
    /// first, then the rows from `origin_row`, skipping hidden rows. `None`
    /// once the grid is exhausted.
    pub fn row_at_slot(&self, slot: Len<Row>) -> Option<Pos<Row>> {
        self.shown_rows().nth(slot.to_usize())
    }

    /// The rows the content area shows, top to bottom: the frozen rows, then
    /// the rows from [`origin_row`](Self::origin_row). A hidden row is left
    /// out.
    pub fn shown_rows(&self) -> impl Iterator<Item = Pos<Row>> + '_ {
        let scrolled = Span::<Row>::new(self.origin_row, self.total_rows.as_end());
        self.frozen_rows
            .span()
            .into_iter()
            .chain(scrolled)
            .filter(|&r| !self.is_hidden(r))
    }

    /// The columns the content area shows, left to right: the frozen
    /// columns, then the columns from [`origin_col`](Self::origin_col).
    pub fn shown_cols(&self) -> impl Iterator<Item = Pos<Col>> + '_ {
        let scrolled = Span::<Col>::new(self.origin_col, self.total_cols.as_end());
        self.frozen_cols.span().into_iter().chain(scrolled)
    }

    /// Whether `row` lies in the frozen band or past the scroll origin, so a
    /// header can draw it.
    pub fn shows_row(&self, row: Pos<Row>) -> bool {
        row < self.frozen_rows.as_end() || row >= self.origin_row
    }

    /// Whether `col` lies in the frozen band or past the scroll origin.
    pub fn shows_col(&self, col: Pos<Col>) -> bool {
        col < self.frozen_cols.as_end() || col >= self.origin_col
    }

    /// Pixel rect of cell `at` relative to the surface top-left.
    ///
    /// The result is unclipped: a cell scrolled left of / above the origin has
    /// a negative-offset (smaller-than-header) coordinate. Callers clip against
    /// `content_area()` or push their own clip. The vertical position accounts
    /// for collapsed (filtered) rows via [`visible_offset`](Self::visible_offset).
    pub fn cell_rect(&self, at: CellPos) -> Rect {
        let x = self.col_left(at.col);
        let y = self.row_top(at.row);
        Rect::new(
            x.get(),
            y.get(),
            (x + self.col_w(at.col)).get(),
            (y + self.row_h(at.row)).get(),
        )
    }

    /// Pixel rect of a merge master `master` spanning `span` (at least one row
    /// and one column). Like [`cell_rect`](Self::cell_rect) the
    /// result is unclipped. The height counts only the *visible* rows in the span
    /// (a merge across a filtered row shrinks accordingly).
    pub fn merge_rect(&self, master: CellPos, span: MergeSpan) -> Rect {
        let base = self.cell_rect(master);
        // Variable-metric span: sum the covered columns' widths and the visible
        // covered rows' heights (a merge across a filtered row shrinks).
        let width: Px<Surface> = Span::<Col>::from_len(master.col, span.cols.max(Len::<Col>::ONE))
            .into_iter()
            .map(|c| self.col_w(c))
            .sum();
        let height: Px<Surface> = Span::<Row>::from_len(master.row, span.rows.max(Len::<Row>::ONE))
            .into_iter()
            .filter(|&r| !self.is_hidden(r))
            .map(|r| self.row_h(r))
            .sum::<Px<Surface>>()
            .max(self.row_h(master.row));
        Rect::new(
            base.x0,
            base.y0,
            base.x0 + width.get(),
            base.y0 + height.get(),
        )
    }
}
