//! The points a line keeps: the lowest and the highest of each pixel column,
//! each at its place (`CHART-036`).

use super::drawing::Mark;
use super::places::PixelColumn;
use ambre_client_core::CellFloat;
use ambre_core::Bounded;
use ambre_core::index::Pos;

/// The lowest and the highest mark of one column, as the walk meets them.
#[derive(Clone, Copy)]
struct Column {
    at: Pos<PixelColumn>,
    low: Mark,
    high: Mark,
}

impl Column {
    fn of(at: Pos<PixelColumn>, mark: Mark) -> Self {
        Self {
            at,
            low: mark,
            high: mark,
        }
    }

    fn holding(self, mark: Mark, read: impl Fn(&Mark) -> Bounded<CellFloat>) -> Self {
        let value = read(&mark).get();
        Self {
            low: if value < read(&self.low).get() {
                mark
            } else {
                self.low
            },
            high: if value > read(&self.high).get() {
                mark
            } else {
                self.high
            },
            ..self
        }
    }

    /// The marks of the column, in their order from left to right.
    fn marks(self) -> impl Iterator<Item = Mark> {
        let (low, high) = (self.low, self.high);
        let low_first = (low.across.get(), low.place) <= (high.across.get(), high.place);
        let (first, then) = if low_first { (low, high) } else { (high, low) };
        std::iter::once(first).chain((then.place != first.place).then_some(then))
    }
}

/// Thin `runs`, whose marks fall in the pixel column `column` answers. `read`
/// says which edge the line follows.
///
/// No two runs are joined (`CHART-041`). The runs that hold in one column
/// together keep the lowest and the highest point of that column, each alone.
pub(super) fn thin(
    runs: &[Vec<Mark>],
    column: impl Fn(&Mark) -> Pos<PixelColumn>,
    read: impl Fn(&Mark) -> Bounded<CellFloat>,
) -> Vec<Vec<Mark>> {
    let mut kept: Vec<Vec<Mark>> = Vec::new();
    // The runs met so far that stand in one column.
    let mut short: Option<Column> = None;
    for run in runs {
        let columns = columns_of(run, &column, &read);
        match columns.as_slice() {
            // Two points a pixel apart at most need no thinning.
            [only] if run.len() > 2 || short.is_some_and(|short| short.at == only.at) => {
                if short.is_some_and(|short| short.at != only.at) {
                    close(&mut short, &mut kept);
                }
                short = Some(match short {
                    Some(held) => held.holding(only.low, &read).holding(only.high, &read),
                    None => *only,
                });
            }
            [only] if run.len() == 1 => {
                close(&mut short, &mut kept);
                short = Some(*only);
            }
            _ => {
                close(&mut short, &mut kept);
                kept.push(columns.into_iter().flat_map(Column::marks).collect());
            }
        }
    }
    close(&mut short, &mut kept);
    kept
}

/// Keep the ends of the runs held in one column, each as a run of its own.
fn close(short: &mut Option<Column>, kept: &mut Vec<Vec<Mark>>) {
    if let Some(column) = short.take() {
        kept.extend(column.marks().map(|mark| vec![mark]));
    }
}

/// The columns `run` crosses, in order.
fn columns_of(
    run: &[Mark],
    column: impl Fn(&Mark) -> Pos<PixelColumn>,
    read: impl Fn(&Mark) -> Bounded<CellFloat>,
) -> Vec<Column> {
    let mut columns: Vec<Column> = Vec::new();
    for mark in run {
        let at = column(mark);
        match columns.last_mut() {
            Some(last) if last.at == at => *last = last.holding(*mark, &read),
            _ => columns.push(Column::of(at, *mark)),
        }
    }
    columns
}
