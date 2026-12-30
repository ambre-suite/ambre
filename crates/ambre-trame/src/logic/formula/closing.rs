//! The rows of a block that close over those that go (`TRAME-456`).
//!
//! Each row that stays moves up by the rows gone above it, inside the columns
//! of the block. A reference follows as it does over a deleted row. One to a
//! row that stays follows it, and a range gives up the rows that went. One to
//! the rows gone alone reads `#REF!`.

use ambre_bus::{CellRect, Row};
use ambre_core::index::{Len, Pos};

/// What becomes of one row of the block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fate {
    /// It lands here.
    Lands(Pos<Row>),
    /// It goes, and the row that lands here says the same.
    Joins(Pos<Row>),
}

/// Where each row of a block lands once some of them go.
#[derive(Debug, Clone)]
pub struct Closing {
    first: Pos<Row>,
    fates: Vec<Fate>,
}

/// One row that goes, and the row above it that says the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Repeat {
    pub row: Pos<Row>,
    pub of: Pos<Row>,
}

impl Closing {
    /// `block` without the rows of `gone`, which stand in order.
    pub fn over(block: CellRect, gone: &[Repeat]) -> Self {
        let first = block.top_left.row;
        let mut closing = Self {
            first,
            fates: Vec::with_capacity(block.row_count().to_usize()),
        };
        let mut gone = gone.iter().peekable();
        let mut lost = Len::<Row>::ZERO;
        for row in block.rows() {
            let fate = match gone.next_if(|repeat| repeat.row == row) {
                Some(repeat) => {
                    lost += Len::ONE;
                    Fate::Joins(closing.landing(repeat.of).unwrap_or(repeat.of))
                }
                None => Fate::Lands(row.saturating_sub(lost)),
            };
            closing.fates.push(fate);
        }
        closing
    }

    fn fate(&self, row: Pos<Row>) -> Option<Fate> {
        let inside = (row >= self.first).then(|| row.len_from(self.first))?;
        self.fates.get(inside.to_usize()).copied()
    }

    /// Where `row` of the block lands, `None` for one that goes.
    pub fn landing(&self, row: Pos<Row>) -> Option<Pos<Row>> {
        match self.fate(row)? {
            Fate::Lands(at) => Some(at),
            Fate::Joins(_) => None,
        }
    }

    /// Where a note on `row` of the block goes: along with the row, or to the
    /// one that says the same.
    pub fn joining(&self, row: Pos<Row>) -> Option<Pos<Row>> {
        match self.fate(row)? {
            Fate::Lands(at) | Fate::Joins(at) => Some(at),
        }
    }

    /// The rows left of a run from `first` to `last`, both included. An end
    /// outside the block stays. `None` when every row of the run goes.
    pub fn run(&self, first: Pos<Row>, last: Pos<Row>) -> Option<(Pos<Row>, Pos<Row>)> {
        let end = self.first + Len::of(self.fates.len());
        let kept = |row: &Pos<Row>| self.landing(*row);
        let inside = first.max(self.first).through(last.min(end.prev()?));
        let from = if first < self.first {
            Some(first)
        } else {
            inside
                .into_iter()
                .find_map(|row| kept(&row))
                .or((last >= end).then_some(first.max(end)))
        };
        let to = if last >= end {
            Some(last)
        } else {
            inside
                .into_iter()
                .rev()
                .find_map(|row| kept(&row))
                .or((first < self.first).then_some(self.first.prev()).flatten())
        };
        from.zip(to)
    }
}

/// The unit tests of the rows that close.
#[cfg(test)]
#[path = "closing_tests.rs"]
mod tests;
