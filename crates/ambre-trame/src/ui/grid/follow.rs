//! TrameUiState: what the grid holds, carried along when a peer moves the
//! lines of the sheet (`TRAME-UI-282`).

use super::*;
use crate::message::{LineLayout, LineMoves, kept_cell};
use ambre_core::Seq;
use ambre_core::index::{Axis, Pos};

/// What a peer did to the lines of the sheet on screen, as the event says it.
pub(crate) struct LinesMoved {
    pub(crate) from: Seq<LineLayout>,
    pub(crate) to: Seq<LineLayout>,
    pub(crate) rows: LineMoves<Row>,
    pub(crate) cols: LineMoves<Col>,
}

impl LinesMoved {
    /// The cell to stand on for a reader who stood at `at`.
    pub(crate) fn near(&self, at: CellPos) -> CellPos {
        CellPos::new(self.rows.near(at.row), self.cols.near(at.col))
    }
}

/// `sizes`, each on the line it belongs to now.
fn kept_sizes<L: Axis>(
    sizes: &mut HashMap<Pos<L>, Px<Doc>>,
    moves: &LineMoves<L>,
) -> HashMap<Pos<L>, Px<Doc>> {
    sizes
        .drain()
        .filter_map(|(pos, size)| Some((moves.kept(pos)?, size)))
        .collect()
}

impl TrameUiState {
    /// Move each cell the grid holds with its lines. A new line shows no cell
    /// until the Logic thread answers, and the cell of a line that is gone
    /// goes with it.
    pub(crate) fn follow_lines(&mut self, rows: &LineMoves<Row>, cols: &LineMoves<Col>) {
        let kept = |at: CellPos| kept_cell(rows, cols, at);
        self.cell_cache = self
            .cell_cache
            .drain()
            .filter_map(|(at, cell)| Some((kept(at)?, cell)))
            .collect();
        self.drop_unasked_cells();
        self.dirty_cells = self.dirty_cells.drain().filter_map(kept).collect();
        self.formula_errors = self.formula_errors.drain().filter_map(kept).collect();
        self.comment_marks = self.comment_marks.drain(..).filter_map(kept).collect();
        self.find_matches = self.find_matches.drain(..).filter_map(kept).collect();
        self.revealed = self.revealed.and_then(kept);
        self.row_heights = kept_sizes(&mut self.row_heights, rows);
        self.col_widths = kept_sizes(&mut self.col_widths, cols);
        self.filtered_col = self.filtered_col.and_then(|col| cols.kept(col));
        self.rebuild_hidden_rows();
    }

    /// Hold no cell: which line each one stands on is not known.
    pub(crate) fn forget_cells(&mut self) {
        self.cell_cache.clear();
        self.dirty_cells.clear();
        self.formula_errors.clear();
        self.row_heights.clear();
        self.col_widths.clear();
        self.rebuild_hidden_rows();
    }
}
