//! What a pointer hits on the grid: a header, a resize band, and the scope of
//! the context menu it opens.

use crate::{Col, Row};
use ambre_core::index::Pos;
use ambre_core::{Px, Surface};

/// Which surface a right-click landed on, choosing the context-menu layout
/// (`trame-context-menu`). Each header scope drops the cell-only entries (clipboard /
/// merge). It keeps only the structural + sort/filter ops relevant to the axis the
/// click already selected. A column header offers column insert/delete, a row header
/// row insert/delete, and the corner the whole-sheet ops. Lives here (always
/// compiled) so the host-tested input handler can set it; the chrome layer re-exports
/// it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum CtxScope {
    /// Right-click on a grid cell: the full menu.
    #[default]
    Cell,
    /// Right-click on a column header: column-scoped structural + sort/filter.
    Column,
    /// Right-click on a row header: row-scoped structural + sort/filter.
    Row,
    /// Right-click on the top-left corner: whole-sheet ops only.
    Corner,
}

/// What the shell opens the context menu with: the scope, and the point a
/// key named for it (`TRAME-UI-188`). A pointer leaves `keyed` at `None`,
/// since its own event names its point. The shell clears `keyed` once the
/// menu closes.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct MenuScope {
    /// The surface the menu acts on.
    pub scope: CtxScope,
    /// Where a key opened the menu, on the canvas.
    pub keyed: Option<ambre_core::Point<ambre_core::Px<ambre_core::View>>>,
}

/// A resolved pointer hit inside a header strip (`trame-headers`). The body
/// zones select a whole column/row; the border zones (a +/- [`RESIZE_BAND`](super::RESIZE_BAND)
/// band around a boundary) arm a resize. The insert zones host the inline "+"; the
/// top-left corner selects the whole sheet.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HeaderHit {
    /// Column header body -> select / drag-extend the whole column.
    ColBody(Pos<Col>),
    /// Row header body -> select the whole row.
    RowBody(Pos<Row>),
    /// Band around column `i`'s right border -> resize column `i`.
    ColBorder(Pos<Col>),
    /// Band around row `i`'s bottom border -> resize row `i`.
    RowBorder(Pos<Row>),
    /// Inline "+" affordance at a column boundary -> insert a column left of `i`.
    ColInsert(Pos<Col>),
    /// Inline "+" affordance at a row boundary -> insert a row above `i`.
    RowInsert(Pos<Row>),
    /// Top-left corner -> select the whole sheet.
    Corner,
}

/// Live guide line shown while dragging a header boundary (`trame-resize`). A
/// vertical guide at logical x for a column resize, a horizontal guide at y
/// for a row resize.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ResizePreview {
    Col(Px<Surface>),
    Row(Px<Surface>),
}
