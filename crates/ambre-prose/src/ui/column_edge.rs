//! The drag of a column edge (`features/ambre-spec-prose-tables.md
//! section 4`).
//!
//! A press on the edge between two columns takes that edge. The drag draws the
//! place of the edge and writes nothing. The release sends one
//! `ResizeTableCol`: one column takes the width, and its neighbour gives it.
//! The edge at the right end of a table has no neighbour, so the table itself
//! grows or shrinks.
//!
//! The geometry is the column's: document pixels from the page's left edge
//! and from the top of the column, as the painter draws in.

use ambre_bus::app::grid::Col;
use ambre_core::index::Pos;
use ambre_core::{Doc, Mm, Point, PrintLength, Pt, Px, View};
use ambre_draw::{Consumed, DrawSurface, Rect};

use crate::logic::layout::run::TableShape;
use crate::logic::outcome::{block_id, tree_id};
use crate::message::{BlockId, ProseCommand, TablePlace};
use crate::ui::band::ReadsOnly;
use crate::ui::picture_handles::PictureResize;
use crate::ui::state::{ProseUiState, SendResult};
use crate::ui::walk::PagePalette;

/// How far from an edge a press still takes it, in screen pixels.
const EDGE_REACH: Px<View> = Px::<View>::new(4.0);

/// The width of the line a drag draws, in screen pixels.
const EDGE_LINE: Px<View> = Px::<View>::new(2.0);

/// The highest the width of a drag stands on the canvas, in screen pixels: a
/// table that starts above the window keeps it in sight.
const TIP_TOP: Px<View> = Px::<View>::new(40.0);

/// The narrowest a drag leaves a column (`PROSE-UI-671`). A column narrower
/// than that already may stay as it is.
const NARROWEST_DRAG: PrintLength<Mm> = PrintLength::<Mm>::new(10.0);

/// What a drag may do to the column on the left of an edge.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bounds {
    /// The width of the column, and the least and the most a drag gives it.
    width: Px<Doc>,
    least: Px<Doc>,
    most: Px<Doc>,
    /// How much of the width the edge shows: half of it at the end of a
    /// centred table, which grows on both sides at once.
    shown: f32,
}

/// The edge of a column under the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ColumnEdge {
    table: BlockId,
    /// The column on the left of the edge, which takes the width.
    col: Pos<Col>,
    /// Where the edge stands across the page.
    x: Px<Doc>,
    /// The top and the bottom of the table on this page.
    top: Px<Doc>,
    bottom: Px<Doc>,
    bounds: Bounds,
}

/// A drag of a column edge in flight. It writes nothing until the release
/// (`PROSE-UI-669`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ColumnDrag {
    edge: ColumnEdge,
    /// Where the press landed across the page, and where the pointer is now.
    grab: Px<Doc>,
    to: Px<Doc>,
}

impl ColumnDrag {
    /// The width the release asks for.
    fn width(&self) -> Px<Doc> {
        let bounds = self.edge.bounds;
        let asked = bounds.width + (self.to - self.grab) / bounds.shown;
        asked.max(bounds.least).min(bounds.most)
    }

    /// Where the edge stands while the pointer is here.
    fn x(&self) -> Px<Doc> {
        self.edge.x + (self.width() - self.edge.bounds.width) * self.edge.bounds.shown
    }
}

/// What a drag pulls. One pointer drags one thing at a time.
#[derive(Clone, Default)]
pub(crate) struct Pulled {
    /// The side or the corner of a picture.
    pub(crate) picture: Option<PictureResize>,
    /// The edge of a column.
    pub(crate) column: Option<ColumnDrag>,
    /// The caret of a block a key moved, until a layout shows it.
    pub(crate) followed: Option<crate::ui::block_moves::Followed>,
    /// A block, by its handle.
    pub(crate) block: Option<crate::ui::block_handle::BlockDrag>,
}

/// The width of the column a drag moves, over its edge (`PROSE-UI-670`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColumnTip {
    /// The top of the edge on the canvas.
    pub at: Point<Px<View>>,
    pub width: PrintLength<Pt>,
}

/// The bounds of a drag of the edge on the right of `col`, in a column of text
/// `text` wide. `None` where no drag moves the edge.
fn bounds(shape: &TableShape, col: Pos<Col>, text: Px<Doc>) -> Option<Bounds> {
    let edge = |col: Pos<Col>| shape.col_x.get(col).copied();
    let floor = NARROWEST_DRAG.to_doc_px();
    let right = edge(col.next())?;
    let width = right - edge(col)?;
    let least = floor.min(width);
    if let Some(next) = edge(col.next().next()) {
        let next = next - right;
        return Some(Bounds {
            width,
            least,
            most: width + next - floor.min(next),
            shown: 1.0,
        });
    }
    let shown = match shape.place {
        TablePlace::Left => 1.0,
        TablePlace::Centre => 0.5,
        // The right end of the table holds to the margin.
        TablePlace::Right => return None,
    };
    let spare = text - (right - edge(Pos::<Col>::ZERO)?);
    Some(Bounds {
        width,
        least,
        most: width + spare.max(Px::<Doc>::ZERO),
        shown,
    })
}

impl ProseUiState {
    /// The edge a press at `at` takes. A reader takes none
    /// (`PROSE-UI-672`).
    fn column_edge_at(&self, at: Point<Px<View>>) -> Option<ColumnEdge> {
        if self.band.access == ReadsOnly::Reads || self.shaped.tables.is_empty() {
            return None;
        }
        let page = self.page_under(at)?;
        let layout = &self.shaped.layout;
        let reach = Px::<Doc>::new(EDGE_REACH.get() / self.viewport.scale());
        let body = self.column.page_top_y(page) + layout.body_top();
        let at = self.column_point(at);
        let x = at.x - layout.margin_left;
        self.pieces(page).0.into_iter().find_map(|piece| {
            let shape = piece.table.as_ref()?;
            let fragment = piece.fragment;
            let into = at.y - body - fragment.top;
            if into < Px::<Doc>::ZERO || into >= fragment.height {
                return None;
            }
            // The header rows a page draws again are the first ones.
            let y = if into < fragment.head {
                into
            } else {
                into + fragment.run_top
            };
            // A cell that spans several columns hides the edges inside it.
            let cell = shape.cells.iter().find(|cell| {
                let above = shape.row_top(cell.rows.start).is_some_and(|top| top <= y);
                let below = shape.row_top(cell.rows.end).is_some_and(|top| y < top);
                above && below && (cell.x + cell.width - x).abs() <= reach
            })?;
            let col = cell.cols.end.prev()?;
            let bounds = bounds(shape, col, layout.content_width)?;
            Some(ColumnEdge {
                table: block_id(self.shaped.block(piece.index)?.block_id),
                col,
                x: layout.margin_left + cell.x + cell.width,
                top: body + fragment.top,
                bottom: body + fragment.top + fragment.height,
                bounds,
            })
        })
    }

    /// Whether the pointer drags the edge of a column, or stands where a press
    /// takes one (`PROSE-UI-675`). A drag of a selection crosses the edges.
    pub(crate) fn on_column_edge(&self, at: Point<Px<View>>) -> bool {
        self.pulled.column.is_some()
            || (self.dragging.is_none() && self.column_edge_at(at).is_some())
    }

    /// A press on the edge of a column takes it, and moves no caret.
    pub(crate) fn press_column_edge(&mut self, at: Point<Px<View>>) -> Consumed {
        let grab = self.column_point(at).x;
        self.pulled.column = self.column_edge_at(at).map(|edge| ColumnDrag {
            edge,
            grab,
            to: grab,
        });
        Consumed::yes_if(self.pulled.column.is_some())
    }

    /// The pointer of a drag moved: the edge follows, and nothing is sent.
    pub(crate) fn drag_column_edge(&mut self, at: Point<Px<View>>) -> Consumed {
        let to = self.column_point(at).x;
        let Some(drag) = self.pulled.column.as_mut() else {
            return Consumed::No;
        };
        drag.to = to;
        Consumed::Yes
    }

    /// The release sends the width once, unless it did not change
    /// (`PROSE-UI-580`).
    pub(crate) fn release_column_edge(
        &mut self,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) -> Consumed {
        let Some(drag) = self.pulled.column.take() else {
            return Consumed::No;
        };
        if drag.width() != drag.edge.bounds.width {
            let _ = send(ProseCommand::ResizeTableCol {
                table_id: drag.edge.table,
                col_index: drag.edge.col,
                width: drag.width().to_pt(),
            });
        }
        Consumed::Yes
    }

    /// Escape ends the drag, and the column keeps its width
    /// (`PROSE-UI-673`).
    pub(crate) fn leave_column_edge(&mut self) -> Consumed {
        Consumed::yes_if(self.pulled.column.take().is_some())
    }

    /// A layout was taken. A drag ends when its column is gone, or when a
    /// peer gave it another width: its bounds no longer hold.
    pub(crate) fn settle_column_edge(&mut self) {
        let text = self.shaped.layout.content_width;
        let tables = &self.shaped.tables;
        self.pulled.column = self.pulled.column.filter(|ColumnDrag { edge, .. }| {
            let shape = tables.get(&tree_id(edge.table));
            shape.and_then(|shape| bounds(shape, edge.col, text)) == Some(edge.bounds)
        });
    }

    /// The width a drag shows (`PROSE-UI-670`).
    #[must_use]
    pub fn column_tip(&self) -> Option<ColumnTip> {
        let drag = self.pulled.column?;
        let scale = self.viewport.scale();
        let top = Px::<View>::new((drag.edge.top - self.viewport.scroll_y).get() * scale);
        Some(ColumnTip {
            at: Point::new(
                self.column.left(&self.viewport) + Px::<View>::new(drag.x().get() * scale),
                top.max(TIP_TOP),
            ),
            width: drag.width().to_pt(),
        })
    }

    /// Draw the edge a drag moves, over the pages, in the column's space.
    pub(crate) fn paint_column_edge<S: DrawSurface>(&self, surface: &mut S, palette: &PagePalette) {
        let Some(drag) = self.pulled.column else {
            return;
        };
        let half = f64::from(EDGE_LINE.get()) / f64::from(self.viewport.scale()) / 2.0;
        let x = f64::from(drag.x().get());
        let (top, bottom) = (drag.edge.top.get(), drag.edge.bottom.get());
        surface.fill_rect(
            Rect::new(x - half, f64::from(top), x + half, f64::from(bottom)),
            palette.accent,
        );
    }
}

/// The unit tests of the `column_edge` module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "column_edge_tests.rs"]
mod tests;
