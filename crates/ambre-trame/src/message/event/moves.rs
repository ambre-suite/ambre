//! Where the lines of the sheet on screen went, when a peer moved them.
//!
//! The Logic thread tells the view in one event, before it answers anything
//! else about the change. The view carries its cells and its selection along,
//! so what it shows and what it sends name one layout (`TRAME-UI-282`).

use ambre_bus::{CellPos, Col, Row};
use ambre_core::index::{Axis, Len, Pos};

/// The layouts of the lines of the sheet on screen, one per change a peer made
/// to them.
pub enum LineLayout {}

impl ambre_core::SeqKind for LineLayout {
    type IssueRight = ();
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> =
        ambre_core::StaticKey::new("LineLayout");
}

/// `len` lines in a row that kept their order, from `from` on before the
/// change and from `to` on after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineRun<L: Axis> {
    pub from: Pos<L>,
    pub to: Pos<L>,
    pub len: Len<L>,
}

/// Whether the runs name every line that is still there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Told {
    /// A line no run holds is gone.
    Every,
    /// The change cut the axis into more runs than one event carries. A line
    /// no run holds may be anywhere.
    Some,
}

/// Where one line went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineNow<L: Axis> {
    At(Pos<L>),
    /// A peer deleted it.
    Gone,
    /// The event does not say.
    Untold,
}

/// What a change did to one axis. The runs are sorted by `from`, and the last
/// one reaches past the used range.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineMoves<L: Axis> {
    pub runs: Vec<LineRun<L>>,
    pub told: Told,
}

impl<L: Axis> LineRun<L> {
    /// Where the line that stood at `pos` stands now, if this run holds it.
    fn place(&self, pos: Pos<L>) -> Option<Pos<L>> {
        (pos >= self.from && pos.len_from(self.from) < self.len)
            .then(|| self.to + pos.len_from(self.from))
    }
}

impl<L: Axis> LineMoves<L> {
    /// Moves that say nothing: the receiver keeps no line it held.
    #[must_use]
    pub fn untold() -> Self {
        Self {
            runs: Vec::new(),
            told: Told::Some,
        }
    }

    /// Where the line that stood at `pos` stands now.
    #[must_use]
    pub fn line(&self, pos: Pos<L>) -> LineNow<L> {
        let after = self.runs.partition_point(|run| run.from <= pos);
        let held = after
            .checked_sub(1)
            .and_then(|i| self.runs.get(i))
            .and_then(|run| run.place(pos));
        match (held, self.told) {
            (Some(at), _) => LineNow::At(at),
            (None, Told::Every) => LineNow::Gone,
            (None, Told::Some) => LineNow::Untold,
        }
    }

    /// Where the line at `pos` stands now, or `None` when it is gone or untold.
    #[must_use]
    pub fn kept(&self, pos: Pos<L>) -> Option<Pos<L>> {
        match self.line(pos) {
            LineNow::At(at) => Some(at),
            LineNow::Gone | LineNow::Untold => None,
        }
    }

    /// The line to stand on for a reader who stood at `pos`: its own line, or
    /// the one after the last line kept above it. An untold line leaves the
    /// reader where they were.
    #[must_use]
    pub fn near(&self, pos: Pos<L>) -> Pos<L> {
        match self.line(pos) {
            LineNow::At(at) => at,
            LineNow::Untold => pos,
            LineNow::Gone => self
                .runs
                .iter()
                .take_while(|run| run.from <= pos)
                .last()
                .map_or(Pos::ZERO, |run| run.to + run.len),
        }
    }
}

/// Where `at` stands now, or `None` when its row or its column is not kept.
#[must_use]
pub fn kept_cell(rows: &LineMoves<Row>, cols: &LineMoves<Col>, at: CellPos) -> Option<CellPos> {
    Some(CellPos::new(rows.kept(at.row)?, cols.kept(at.col)?))
}
