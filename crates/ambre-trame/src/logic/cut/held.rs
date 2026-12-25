//! The block of the last cut, held by its lines until a paste moves it.

use ambre_bus::CopyTicket;
use ambre_core::index::{Len, Span};
use loro::LoroValue;

use super::super::*;
use crate::message::SelectionKind;

/// The block of the last cut, until a paste takes it.
#[derive(Debug, Clone)]
pub(in crate::logic) struct HeldCut {
    ticket: CopyTicket,
    sheet: Id<Sheet>,
    rows: HeldLines<Row>,
    cols: HeldLines<Col>,
    /// What each cell of the block stored, by its two lines.
    texts: Vec<(Uid, Uid, LoroValue)>,
}

impl HeldCut {
    /// Whether this is the block of the cut `ticket`.
    pub(super) fn answers(&self, ticket: CopyTicket) -> bool {
        self.ticket == ticket
    }
}

/// The lines of a cut on one axis.
#[derive(Debug, Clone)]
enum HeldLines<L: Line> {
    /// The whole axis: the rows of a cut of whole columns.
    Whole,
    /// A run of `len` lines from `first` on. The ones past the used range
    /// hold nothing and have no uid.
    Run {
        first: Pos<L>,
        uids: Vec<Uid>,
        len: Len<L>,
    },
}

/// A cut placed in today's layout.
pub(super) struct Placed {
    pub(super) sheet: Id<Sheet>,
    /// The block, its whole axes as far as the used range.
    pub(super) used: CellRect,
    /// The band the user cut: `Cols` holds every row, `Rows` every column.
    pub(super) kind: SelectionKind,
}

impl<L: Line> HeldLines<L> {
    /// The run of `at`, each line under the uid `id_of` gives it.
    fn run(at: Span<L>, id_of: impl Fn(Pos<L>) -> Option<Uid>) -> Self {
        Self::Run {
            first: at.start,
            uids: at.into_iter().map_while(id_of).collect(),
            len: at.len(),
        }
    }

    /// The first and the last line today, of an axis whose used lines are
    /// `used` and that holds `count` lines. `None` once a line went, or once
    /// another came between two of them.
    fn place(
        &self,
        used: Option<(Pos<L>, Pos<L>)>,
        count: Len<L>,
        pos_of: impl Fn(&Uid) -> Option<Pos<L>>,
    ) -> Option<(Pos<L>, Pos<L>)> {
        let Self::Run { first, uids, len } = self else {
            return used;
        };
        let first = match uids.first() {
            Some(uid) => pos_of(uid)?,
            // Past the used range a line is its position, while it is still
            // past it.
            None if *first >= count.as_end() => *first,
            None => return None,
        };
        uids.iter()
            .enumerate()
            .all(|(n, uid)| pos_of(uid) == Some(first + Len::of(n)))
            .then(|| (first, first + len.saturating_sub(Len::ONE)))
    }
}

impl TrameState {
    /// Answer a cut as a copy, and remember its block for the paste
    /// (`TRAME-391`). A cut of several blocks is not one block to move: its
    /// paste is a copy.
    pub(in crate::logic) fn cut_range(&mut self, ticket: CopyTicket) -> TrameOutcome {
        self.cut = self.hold_cut(ticket);
        self.copy_range(ticket)
    }

    fn hold_cut(&self, ticket: CopyTicket) -> Option<HeldCut> {
        if !self.selection.extra.is_empty() {
            return None;
        }
        let rect = self.selection_bounds();
        let kind = self.selection.kind;
        Some(HeldCut {
            ticket,
            sheet: self.active_sheet.clone(),
            rows: if kind == SelectionKind::Cols {
                HeldLines::Whole
            } else {
                HeldLines::run(rect.rows(), |row| self.index.row_id(row))
            },
            cols: if kind == SelectionKind::Rows {
                HeldLines::Whole
            } else {
                HeldLines::run(rect.cols(), |col| self.index.col_id(col))
            },
            texts: self.texts_by_line(&self.active_sheet, &self.index, rect),
        })
    }

    /// Where the block of `cut` stands today. `None` once its sheet or one of
    /// its lines went, or once a cell of it holds another text.
    pub(super) fn place_cut(&self, cut: &HeldCut) -> Option<Placed> {
        if !self.engine_sheet_by_id.contains_key(&cut.sheet) {
            return None;
        }
        let lines = self.sheet_lines();
        let index = lines.of(&cut.sheet, None)?;
        let used = index.used_range();
        let rows = used.map(|used| (used.top_left.row, used.bottom_right.row));
        let cols = used.map(|used| (used.top_left.col, used.bottom_right.col));
        let (first_row, last_row) = cut
            .rows
            .place(rows, index.row_len(), |uid| index.row_pos(uid))?;
        let (first_col, last_col) = cut
            .cols
            .place(cols, index.col_len(), |uid| index.col_pos(uid))?;
        let block = CellRect::spanning(
            CellPos::new(first_row, first_col),
            CellPos::new(last_row, last_col),
        );
        let kind = match (&cut.rows, &cut.cols) {
            (HeldLines::Whole, _) => SelectionKind::Cols,
            (_, HeldLines::Whole) => SelectionKind::Rows,
            _ => SelectionKind::Cells,
        };
        (self.texts_by_line(&cut.sheet, index, block) == cut.texts).then(|| Placed {
            sheet: cut.sheet.clone(),
            used: block,
            kind,
        })
    }
}
