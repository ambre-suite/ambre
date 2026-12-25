//! What a change did to one axis: the runs a peer's change cut it into.

use crate::logic::document::Line;
use crate::logic::document::Uid;

use crate::logic::SheetIndex;
use crate::message::{LineMoves, LineRun, Told};
use ambre_core::index::{IdxVec, Len, Pos, Span};

/// How many runs one event carries for an axis. An insert or a delete makes
/// two or three. A sort makes one per row, and then the event tells the lines
/// the selection covers alone.
const TOLD_RUNS: Len<Run> = Len::<Run>::new(1024);

/// The axis of the runs of an event.
#[derive(PartialEq, Eq)]
enum Run {}

impl ambre_core::index::Axis for Run {
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Run");
}

/// Where each line of `before` stands on `index`. When that takes too many
/// runs, the lines of `near` alone are told.
pub(super) fn moves<L: Line>(
    before: &IdxVec<L, Uid>,
    index: &SheetIndex,
    near: &[Span<L>],
) -> LineMoves<L> {
    let mut runs = Runs::default();
    let same = before
        .iter_enumerated()
        .take_while(|(pos, uid)| L::uid(index, *pos).as_ref() == Some(*uid))
        .count();
    let same = Len::<L>::of(same);
    runs.add(Pos::ZERO, Pos::ZERO, same);
    let lines = Span::new(same.as_end(), before.len().as_end());
    let told = runs.add_lines(before, index, lines);
    if told == Told::Some {
        runs = Runs::default();
        let end = before.len().as_end();
        let mut lines: Vec<Pos<L>> = near
            .iter()
            .flat_map(|span| Span::new(span.start.min(end), span.end.min(end)))
            .take(TOLD_RUNS.to_usize())
            .collect();
        lines.sort_unstable();
        lines.dedup();
        for pos in lines {
            runs.add_lines(before, index, Span::from_len(pos, Len::ONE));
        }
    }
    // The lines past the used range follow the last one, as an edit session
    // pins them.
    let end = before.len().as_end();
    if let Some(to) = crate::logic::edit_anchor::Pin::of(before, end).locate(index) {
        runs.add(end, to, Len::new(u32::MAX));
    }
    LineMoves { runs: runs.0, told }
}

/// Whether `moves` leaves each line where it was.
pub(super) fn holds_still<L: Line>(moves: &LineMoves<L>) -> bool {
    moves.told == Told::Every
        && matches!(moves.runs.as_slice(), [run] if run.from == Pos::ZERO && run.to == Pos::ZERO)
}

/// The runs built so far, each merged into the one before when it goes on.
struct Runs<L: Line>(Vec<LineRun<L>>);

impl<L: Line> Default for Runs<L> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<L: Line> Runs<L> {
    fn add(&mut self, from: Pos<L>, to: Pos<L>, len: Len<L>) {
        if len.is_zero() {
            return;
        }
        match self.0.last_mut() {
            Some(run) if run.from + run.len == from && run.to + run.len == to => run.len += len,
            _ => self.0.push(LineRun { from, to, len }),
        }
    }

    /// Add each of `lines` that is still there. Stops past the bound.
    fn add_lines(&mut self, before: &IdxVec<L, Uid>, index: &SheetIndex, lines: Span<L>) -> Told {
        for pos in lines {
            let now = before.get(pos).and_then(|uid| L::pos(index, uid));
            if let Some(to) = now {
                self.add(pos, to, Len::ONE);
            }
            if Len::<Run>::of(self.0.len()) > TOLD_RUNS {
                return Told::Some;
            }
        }
        Told::Every
    }
}

/// Whether `after` is `before` with lines added past its end alone.
pub(super) fn grown_at_end<L: Line>(before: &IdxVec<L, Uid>, after: &IdxVec<L, Uid>) -> bool {
    after.as_slice().starts_with(before.as_slice())
}
