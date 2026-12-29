//! The block of the last cut, held by its lines until a paste moves it.

use ambre_bus::CopyTicket;
use ambre_core::index::Span;
use loro::LoroValue;

use super::super::*;
use crate::message::SelectionKind;

/// The block of the last cut, until a paste takes it.
#[derive(Debug, Clone)]
pub(in crate::logic) struct HeldCut {
    ticket: CopyTicket,
    sheet: Id<Sheet>,
    /// The band the user cut: `Cols` holds every row, `Rows` every column.
    kind: SelectionKind,
    /// Where the block stood.
    rect: CellRect,
    /// Its used lines. The ones past the used range hold nothing and have no
    /// uid.
    rows: Vec<Uid>,
    cols: Vec<Uid>,
    /// What each cell of the block stored, by its two lines.
    texts: Vec<(Option<(Uid, Uid)>, LoroValue)>,
}

impl HeldCut {
    /// Whether this is the block of the cut `ticket`.
    pub(super) fn answers(&self, ticket: CopyTicket) -> bool {
        self.ticket == ticket
    }
}

/// A cut placed in today's layout.
pub(super) struct Placed {
    pub(super) sheet: Id<Sheet>,
    /// The block, its whole axes as far as the used range.
    pub(super) used: CellRect,
    pub(super) kind: SelectionKind,
}

/// The uids of the lines of `at`, among the `lines` of a sheet.
fn held_lines<L: Line>(lines: &[Uid], at: Span<L>) -> Vec<Uid> {
    let run = at.to_usize_range();
    let run = lines.get(run.start..run.end.min(lines.len()));
    run.unwrap_or_default().to_vec()
}

/// Where a run of lines that opened on `was` opens today, in a sheet that
/// holds `lines`. `None` once one of `held` went, or once another line came
/// between two of them.
fn opens_at<L: Line>(lines: &[Uid], held: &[Uid], was: Pos<L>) -> Option<Pos<L>> {
    let first = match held.first() {
        Some(uid) => Pos::from_usize(lines.iter().position(|line| line == uid)?),
        // Past the used range a line is its position, while it is still past
        // it.
        None => return (was.to_usize() >= lines.len()).then_some(was),
    };
    lines
        .get(first.to_usize()..)?
        .starts_with(held)
        .then_some(first)
}

impl TrameState {
    /// Answer a cut as a copy, and remember its block for the paste
    /// (`TRAME-391`). A cut of several blocks is not one block to move: its
    /// paste is a copy.
    pub(in crate::logic) fn cut_range(&mut self, ticket: CopyTicket) -> TrameOutcome {
        self.cut = self.selection.extra.is_empty().then(|| {
            let rect = self.selection_bounds();
            HeldCut {
                ticket,
                sheet: self.active_sheet.clone(),
                kind: self.selection.kind,
                rect,
                rows: held_lines(self.index.rows().lines().as_slice(), rect.rows()),
                cols: held_lines(self.index.cols().lines().as_slice(), rect.cols()),
                texts: self.texts_by_line(&self.active_sheet, &self.index, rect),
            }
        });
        self.copy_range(ticket)
    }

    /// What each cell of `rect` stores, by the uids of its two lines.
    #[inline(never)]
    fn texts_by_line(
        &self,
        sheet: &Id<Sheet>,
        index: &SheetIndex,
        rect: CellRect,
    ) -> Vec<(Option<(Uid, Uid)>, LoroValue)> {
        let mut texts = Vec::new();
        for (at, value) in self.held_in(SheetRoot::Cells, sheet, index, rect) {
            texts.push((index.resolve(at), value));
        }
        texts
    }

    /// Where the block of the cut `ticket` stands today, and on which sheet.
    pub(in crate::logic) fn cut_block(
        &self,
        ticket: CopyTicket,
    ) -> Option<(Pos<EngineSheet>, CellRect)> {
        let cut = self.cut.as_ref().filter(|cut| cut.answers(ticket))?;
        let placed = self.place_cut(cut)?;
        Some((*self.engine_sheet_by_id.get(&placed.sheet)?, placed.used))
    }

    /// Where the block of `cut` stands today. `None` once its sheet or one of
    /// its lines went, or once a cell of it holds another text.
    pub(super) fn place_cut(&self, cut: &HeldCut) -> Option<Placed> {
        let lines = self.sheet_lines();
        let index = lines.of(&cut.sheet, None)?;
        let was = cut.rect;
        // A whole axis reaches as far as the used range does today.
        let used = index.used_range().map(|used| used.bottom_right);
        let (first_row, last_row) = if cut.kind == SelectionKind::Cols {
            (Pos::<Row>::ZERO, used?.row)
        } else {
            let first = opens_at(index.rows().lines().as_slice(), &cut.rows, was.top_left.row)?;
            (first, first + (was.bottom_right.row - was.top_left.row))
        };
        let (first_col, last_col) = if cut.kind == SelectionKind::Rows {
            (Pos::<Col>::ZERO, used?.col)
        } else {
            let first = opens_at(index.cols().lines().as_slice(), &cut.cols, was.top_left.col)?;
            (first, first + (was.bottom_right.col - was.top_left.col))
        };
        let block = CellRect::spanning(
            CellPos::new(first_row, first_col),
            CellPos::new(last_row, last_col),
        );
        (self.texts_by_line(&cut.sheet, index, block) == cut.texts).then(|| Placed {
            sheet: cut.sheet.clone(),
            used: block,
            kind: cut.kind,
        })
    }
}
