//! The selection of the grid: its rectangles, its band shape, and a cursor
//! move.

use super::follow::LinesMoved;
use crate::message::{LineMoves, Selected, SpanNow};
use crate::{CellPos, CellRect, Col, LAST_COL, LAST_ROW, Row, SelectionKind, TrameCommand};
use ambre_commands::SelectionMode;
use ambre_core::index::{Axis, Pos};

/// The grid selection (`trame-selection`). A single-cell selection has `anchor ==
/// corner` and no extra ranges. A contiguous range keeps `anchor` fixed and
/// moves `corner` (drag, Shift+click, Shift+arrows). Disjoint ranges
/// (Ctrl+click) push the live rectangle into `extra` and start a fresh one.
///
/// `anchor` is the active cell: the cell the inline editor, the formula bar
/// and the formatting commands target (`TRAME-UI-030`). `corner` is the
/// opposite corner of the live rectangle, the one an extension moves.
/// Selection is local view state -- never synced (`trame-selection`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Selection {
    /// The active cell, and the fixed corner of the live rectangle (where
    /// this range started).
    pub anchor: CellPos,
    /// The moving corner of the live rectangle: drag, Shift+click and
    /// Shift+arrows move it, and the viewport follows it.
    pub corner: CellPos,
    /// Committed disjoint rectangles (Ctrl+click), each normalized. The live
    /// rectangle (`anchor..=corner`) is *not* in here; the full selection is
    /// `extra` plus that rectangle (see [`rects`](Self::rects)).
    pub extra: Vec<CellRect>,
    /// Whether the live selection spans whole cells, columns, or rows
    /// (`trame-selection`). For `Cols`/`Rows` the perpendicular coordinate of
    /// `anchor`/`corner` is ignored (the band runs the full axis); the Logic
    /// thread resolves the band to the used-range rectangle. UI-only view state.
    pub kind: SelKind,
    /// The column a run of `Tab` began in, which `Enter` goes back to
    /// (`TRAME-UI-384`). Any other move makes a new selection, with no run.
    pub(super) tab_run: Option<Pos<Col>>,
}

/// Shape of the live selection (`trame-selection`). `Cells` is the ordinary
/// rectangle; `Cols`/`Rows` are virtual whole-axis bands selected from a header.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SelKind {
    #[default]
    Cells,
    Cols,
    Rows,
}

/// A whole column or a whole row, named from a header.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AxisPos {
    /// A column.
    Col(Pos<Col>),
    /// A row.
    Row(Pos<Row>),
}

impl AxisPos {
    /// The band shape a selection of this line takes.
    pub const fn kind(self) -> SelKind {
        match self {
            Self::Col(_) => SelKind::Cols,
            Self::Row(_) => SelKind::Rows,
        }
    }

    /// The line's cell on the first row or the first column.
    pub const fn cell(self) -> CellPos {
        match self {
            Self::Col(col) => CellPos::new(Pos::<Row>::ZERO, col),
            Self::Row(row) => CellPos::new(row, Pos::<Col>::ZERO),
        }
    }
}

impl From<SelKind> for SelectionKind {
    fn from(kind: SelKind) -> Self {
        match kind {
            SelKind::Cells => SelectionKind::Cells,
            SelKind::Cols => SelectionKind::Cols,
            SelKind::Rows => SelectionKind::Rows,
        }
    }
}

/// Where the live rectangle stands on one axis, after a peer moved the lines.
enum LiveNow<L: Axis> {
    /// Its anchor and its far corner.
    At(Pos<L>, Pos<L>),
    /// No line of it is left.
    Gone,
    /// Its lines are apart, or its active cell is no longer at a corner.
    Broken,
}

/// Where the live rectangle from `anchor` to `corner` stands on the axis that
/// ends at `end`.
fn live_now<L: Axis>(
    moves: &LineMoves<L>,
    anchor: Pos<L>,
    corner: Pos<L>,
    end: Pos<L>,
) -> LiveNow<L> {
    let (first, last) = (anchor.min(corner), anchor.max(corner));
    if first == Pos::ZERO && last >= end {
        return LiveNow::At(anchor, corner);
    }
    let (first, last) = match moves.span(first, last) {
        SpanNow::At(first, last) => (first, last.min(end)),
        SpanNow::Untold => return LiveNow::At(anchor, corner),
        SpanNow::Gone => return LiveNow::Gone,
        SpanNow::Scattered => return LiveNow::Broken,
    };
    let (at, far) = if anchor <= corner {
        (first, last)
    } else {
        (last, first)
    };
    match moves.kept(anchor) {
        Some(own) if own != at => LiveNow::Broken,
        _ => LiveNow::At(at, far),
    }
}

impl Default for Selection {
    fn default() -> Self {
        Self::single(CellPos::ORIGIN)
    }
}

impl Selection {
    /// A selection collapsed to a single cell (`anchor == corner`, no extras).
    pub fn single(at: CellPos) -> Self {
        Self {
            anchor: at,
            corner: at,
            extra: Vec::new(),
            kind: SelKind::Cells,
            tab_run: None,
        }
    }

    /// A whole-axis band selection from a header (`trame-selection`): the band
    /// spans the lines from `anchor` to `corner`, which name the same axis.
    /// The perpendicular coordinate is irrelevant (set to 0). The active cell
    /// sits on the first line clicked, so arrow keys still resolve one, and
    /// `corner` carries the line that Shift extends.
    pub fn axis(anchor: AxisPos, corner: AxisPos) -> Self {
        debug_assert_eq!(anchor.kind(), corner.kind(), "a band runs on one axis");
        Self {
            anchor: anchor.cell(),
            corner: corner.cell(),
            extra: Vec::new(),
            kind: anchor.kind(),
            tab_run: None,
        }
    }

    /// Move the far corner of the live rectangle, keeping the anchor and so
    /// the active cell (range extension: drag, Shift+click, Shift+arrows;
    /// `TRAME-UI-030`).
    pub fn extend_to(&mut self, at: CellPos) {
        self.corner = at;
        self.tab_run = None;
    }

    /// Extend a whole-axis band to the line `to`, keeping the anchor
    /// (`trame-selection`). The caller checks that the band runs on its axis.
    pub fn extend_axis(&mut self, to: AxisPos) {
        self.corner = to.cell();
    }

    /// Commit the live rectangle and start a fresh single-cell one at `at`
    /// (Ctrl+click: disjoint selection).
    pub fn add_disjoint(&mut self, at: CellPos) {
        self.extra.push(self.selected().every_cell());
        self.anchor = at;
        self.corner = at;
        self.kind = SelKind::Cells;
        self.tab_run = None;
    }

    /// Note that a `Tab` left the column `from`. The run keeps its first
    /// column, on the left of every cell `Tab` reached.
    pub(crate) fn go_on_tabbing(&mut self, run: Option<Pos<Col>>, from: Pos<Col>) {
        let first = run.unwrap_or(from);
        self.tab_run = Some(first.min(self.anchor.col));
    }

    /// The column the run of `Tab` began in, while one goes on.
    pub(crate) fn tab_run(&self) -> Option<Pos<Col>> {
        self.tab_run
    }

    /// The active cell: the anchor of the live rectangle (`TRAME-UI-030`).
    pub fn active(&self) -> CellPos {
        self.anchor
    }

    /// This selection on the lines a peer moved (`TRAME-UI-286`).
    ///
    /// A rectangle keeps its lines: one inserted inside joins it, and a deleted
    /// one leaves it. A rectangle whose lines a sort scattered covers cells
    /// nobody selected, so it collapses to the active cell. One whose lines are
    /// all gone gives way to the last other rectangle, or to the nearest cell.
    pub(super) fn followed(&self, moved: &LinesMoved) -> Self {
        let mut extra: Vec<CellRect> = self
            .extra
            .iter()
            .filter_map(|rect| moved.rect(*rect))
            .collect();
        let rows = match self.kind {
            SelKind::Cols => LiveNow::At(self.anchor.row, self.corner.row),
            _ => live_now(&moved.rows, self.anchor.row, self.corner.row, LAST_ROW),
        };
        let cols = match self.kind {
            SelKind::Rows => LiveNow::At(self.anchor.col, self.corner.col),
            _ => live_now(&moved.cols, self.anchor.col, self.corner.col, LAST_COL),
        };
        let (anchor, corner) = match (rows, cols) {
            (LiveNow::At(row, last_row), LiveNow::At(col, last_col)) => {
                (CellPos::new(row, col), CellPos::new(last_row, last_col))
            }
            (LiveNow::Gone, _) | (_, LiveNow::Gone) => match extra.pop() {
                Some(rect) => {
                    return Self {
                        anchor: rect.top_left,
                        corner: rect.bottom_right,
                        extra,
                        kind: SelKind::Cells,
                        tab_run: None,
                    };
                }
                None => {
                    let at = self.near(moved);
                    (at, at)
                }
            },
            _ => {
                let at = self.near(moved);
                (at, at)
            }
        };
        Self {
            anchor,
            corner,
            extra,
            kind: self.kind,
            tab_run: self
                .tab_run
                .map(|col| moved.near(CellPos::new(self.anchor.row, col)).col),
        }
    }

    /// The active cell on the lines a peer moved. A band has no place on the
    /// other axis, so it keeps the one it has.
    fn near(&self, moved: &LinesMoved) -> CellPos {
        let at = moved.near(self.anchor);
        match self.kind {
            SelKind::Cells => at,
            SelKind::Cols => CellPos::new(self.anchor.row, at.col),
            SelKind::Rows => CellPos::new(at.row, self.anchor.col),
        }
    }

    /// The cell a move starts from. A plain move leaves the active cell, and
    /// an extension moves the far corner on from where it stands.
    pub fn lead(&self, mode: SelectionMode) -> CellPos {
        match mode {
            SelectionMode::Extend => self.corner,
            SelectionMode::Move => self.anchor,
        }
    }

    /// The two corners of the live rectangle, ordered. A band has no place on
    /// its other axis, so no reader outside this type takes it for a range.
    fn live_rect(&self) -> CellRect {
        CellRect::spanning(self.anchor, self.corner)
    }

    /// What the live selection takes: cells, or whole lines (`TRAME-UI-336`).
    pub fn selected(&self) -> Selected {
        Selected::new(self.live_rect(), self.kind.into())
    }

    /// Whether a part of the selection takes whole lines.
    pub fn is_endless(&self) -> bool {
        let of = |rect: &CellRect| Selected::new(*rect, SelectionKind::Cells);
        self.selected().is_endless() || self.extra.iter().any(|rect| of(rect).is_endless())
    }

    /// The whole selection as a [`TrameCommand::SetActiveCell`] report
    /// (`trame-selection`): the live rectangle's two corners, every committed
    /// disjoint rectangle, and the band kind. A whole-axis band carries no
    /// extent across the other axis. The Logic thread resolves that extent from
    /// the used range, never from the UI cache.
    pub fn report(&self) -> TrameCommand {
        let extra = self.extra.clone();
        TrameCommand::SetActiveCell {
            row: self.anchor.row,
            col: self.anchor.col,
            corner_row: self.corner.row,
            corner_col: self.corner.col,
            extra,
            kind: self.kind.into(),
        }
    }

    /// Iterator over every selected rectangle: the committed disjoint ones
    /// followed by the live one, a band over every cell of its lines.
    pub fn rects(&self) -> impl Iterator<Item = CellRect> + '_ {
        self.extra
            .iter()
            .copied()
            .chain(std::iter::once(self.selected().every_cell()))
    }

    /// True when the selection covers more than a single cell -- either a
    /// multi-cell live rectangle, a band, or any committed disjoint range. Drives the
    /// range-fill rendering (a lone single cell shows only the active border).
    pub fn is_multi(&self) -> bool {
        !self.extra.is_empty() || self.kind != SelKind::Cells || self.anchor != self.corner
    }

    /// Every distinct cell covered by the selection, across all rectangles,
    /// deduplicated (disjoint rectangles may overlap). Backs Ctrl+Enter "fill
    /// the selection with the entered value". `None` over whole lines: the
    /// Logic thread alone knows how far they are used (`TRAME-UI-033`).
    pub fn selected_cells(&self) -> Option<Vec<CellPos>> {
        if self.is_endless() {
            return None;
        }
        let mut cells: Vec<CellPos> = self.rects().flat_map(CellRect::cells).collect();
        cells.sort_unstable();
        cells.dedup();
        Some(cells)
    }

    /// True if `at` falls inside any selected rectangle.
    pub fn contains(&self, at: CellPos) -> bool {
        self.rects().any(|rect| rect.contains(at))
    }

    /// True if `col` is within the live rectangle's column span.
    pub fn contains_col(&self, col: Pos<Col>) -> bool {
        self.live_rect().cols().contains(col)
    }

    /// True if `row` is within the live rectangle's row span.
    pub fn contains_row(&self, row: Pos<Row>) -> bool {
        self.live_rect().rows().contains(row)
    }

    /// True if the live selection is a band on `line`'s axis that covers it.
    pub fn band_contains(&self, line: AxisPos) -> bool {
        self.kind == line.kind()
            && match line {
                AxisPos::Col(col) => self.contains_col(col),
                AxisPos::Row(row) => self.contains_row(row),
            }
    }
}

/// Outcome of a cursor move: the two commands the view forwards to Logic.
pub struct CursorMove {
    /// Always present -- the new active cell, so formatting toggles retarget.
    pub active: TrameCommand,
    /// Present only when the visible range changed and new cells must be fetched.
    pub scroll: Option<TrameCommand>,
}
