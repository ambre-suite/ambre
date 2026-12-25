//! Where the lines of the sheet on screen went, when a peer moved them.
//!
//! The Logic thread tells the view in one event, before it answers anything
//! else about the change. The view carries its cells and its selection along,
//! so what it shows and what it sends name one layout (`TRAME-UI-282`).

use ambre_bus::{CellPos, Col, Row};
use ambre_core::index::{Axis, Len, Pos, Span};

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

/// Where a range of lines went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpanNow<L: Axis> {
    /// Its first and its last line. A line inserted between two of its own
    /// joins it, and a deleted one leaves it.
    At(Pos<L>, Pos<L>),
    /// A peer deleted every one of its lines.
    Gone,
    /// Its lines are no longer side by side: one that was outside it now sits
    /// between two of them.
    Scattered,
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
    /// The last line this run held before the change.
    fn last(&self) -> Option<Pos<L>> {
        (self.from + self.len).prev()
    }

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

    /// Where the lines from `first` to `last` stand now.
    #[must_use]
    pub fn span(&self, first: Pos<L>, last: Pos<L>) -> SpanNow<L> {
        let mut now: Option<(Pos<L>, Pos<L>)> = None;
        let mut kept = Len::<L>::ZERO;
        for run in &self.runs {
            let from = run.from.max(first);
            let (Some(to), Some(end)) = (run.place(from), run.last()) else {
                continue;
            };
            let end = end.min(last);
            if from > end {
                continue;
            }
            let len = end.len_from(from);
            kept += len + Len::ONE;
            now = Some(now.map_or((to, to + len), |(a, b)| (a.min(to), b.max(to + len))));
        }
        let wide = last.len_from(first) + Len::ONE;
        match (now, self.told) {
            (None, Told::Every) => SpanNow::Gone,
            (None, Told::Some) => SpanNow::Untold,
            (Some((a, b)), Told::Some) if b.len_from(a) + Len::ONE != wide || kept != wide => {
                // A line in between may come from anywhere.
                SpanNow::Scattered
            }
            (Some((a, b)), _) if self.takes_in(first, last, a, b) => SpanNow::Scattered,
            (Some((a, b)), _) => SpanNow::At(a, b),
        }
    }

    /// The first and the last of `lines` now, on the axis that ends at `end`.
    /// `None` when they are gone, or no longer side by side. The whole axis
    /// stays the whole axis, and lines the event does not tell stay in place.
    #[must_use]
    pub fn block(&self, lines: Span<L>, end: Pos<L>) -> Option<(Pos<L>, Pos<L>)> {
        let last = lines.last()?;
        if lines.start == Pos::ZERO && last >= end {
            return Some((lines.start, last));
        }
        match self.span(lines.start, last) {
            SpanNow::At(first, last) => Some((first, last.min(end))),
            SpanNow::Untold => Some((lines.start, last)),
            SpanNow::Gone | SpanNow::Scattered => None,
        }
    }

    /// Whether a line outside `first` to `last` now stands from `a` to `b`.
    fn takes_in(&self, first: Pos<L>, last: Pos<L>, a: Pos<L>, b: Pos<L>) -> bool {
        self.runs.iter().any(|run| {
            let Some(end) = run.last() else {
                return false;
            };
            let below = (run.from < first)
                .then(|| first.prev().map(|p| (run.from, p.min(end))))
                .flatten();
            let above = (end > last).then(|| (last.next().max(run.from), end));
            [below, above].into_iter().flatten().any(|(from, end)| {
                let to = run.to + from.len_from(run.from);
                to <= b && to + end.len_from(from) >= a
            })
        })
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
