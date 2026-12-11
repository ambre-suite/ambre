//! The histogram of durations, in cumulative buckets fixed at the start.

use std::fmt::Write as _;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use ambre_core::{Count, LabelValues, MetricNames, StaticKey};

use crate::exposition::{Exposition, Kind, Suffix};
use crate::label::{Events, Whole};

/// The upper bound of a bucket of a histogram, inclusive.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Bound {
    /// A bucket that holds every duration up to this one.
    Upto(Duration),
    /// The last bucket, which holds every duration.
    Infinite,
}

/// The spread of durations, in buckets fixed at the start.
///
/// The buckets are cumulative, as the text format reads them. A duration
/// above the last finite bound counts in the infinite bucket alone.
pub struct Histogram {
    name: StaticKey<MetricNames>,
    help: StaticKey<MetricNames>,
    bounds: &'static [(Duration, StaticKey<LabelValues>)],
    /// One cell per bound, then the infinite bucket.
    cells: Vec<AtomicU64>,
    /// The sum of every duration observed, in nanoseconds.
    sum: AtomicU64,
}

impl Histogram {
    /// A histogram over `bounds`, each a duration and its spelling in
    /// seconds, in increasing order.
    #[must_use]
    pub fn new(
        name: StaticKey<MetricNames>,
        help: StaticKey<MetricNames>,
        bounds: &'static [(Duration, StaticKey<LabelValues>)],
    ) -> Self {
        Self {
            name,
            help,
            bounds,
            cells: bounds
                .iter()
                .map(|_| AtomicU64::new(0))
                .chain(std::iter::once(AtomicU64::new(0)))
                .collect(),
            sum: AtomicU64::new(0),
        }
    }

    /// Counts one duration.
    pub fn observe(&self, took: Duration) {
        let at = self
            .bounds
            .iter()
            .position(|(bound, _)| took <= *bound)
            .unwrap_or(self.bounds.len());
        if let Some(cell) = self.cells.get(at) {
            cell.fetch_add(1, Ordering::Relaxed);
        }
        let nanos = u64::try_from(took.as_nanos()).unwrap_or(u64::MAX);
        let _ = self
            .sum
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |v| {
                Some(v.saturating_add(nanos))
            });
    }

    /// How many durations fell at or under `bound`.
    #[must_use]
    pub fn read(&self, bound: Bound) -> Count<Events> {
        let upto = match bound {
            Bound::Upto(d) => self.bounds.iter().take_while(|(b, _)| *b <= d).count(),
            Bound::Infinite => self.cells.len(),
        };
        Count::new(
            self.cells
                .iter()
                .take(upto)
                .map(|c| c.load(Ordering::Relaxed))
                .fold(0, u64::saturating_add),
        )
    }

    /// Writes the metric into `out`: the cumulative buckets, the sum in
    /// seconds and the count.
    pub fn write(&self, out: &mut Exposition) {
        out.header(self.name, self.help, Kind::Histogram);
        let bucket = StaticKey::<MetricNames>::new("le");
        let mut total = 0_u64;
        // The text of each bound is a `const` table entry, never a runtime value.
        let labels = self
            .bounds
            .iter()
            .map(|(_, text)| *text)
            .chain(std::iter::once(StaticKey::<LabelValues>::new("+Inf")));
        for (label, cell) in labels.zip(&self.cells) {
            total = total.saturating_add(cell.load(Ordering::Relaxed));
            let _ = writeln!(
                out.text,
                "{}_bucket{{{}=\"{}\"}} {total}",
                self.name.as_str(),
                bucket.as_str(),
                label.as_str()
            );
        }
        let nanos = self.sum.load(Ordering::Relaxed);
        let seconds = Duration::from_nanos(nanos).as_secs_f64();
        out.sample(self.name, Suffix::Sum, Whole::All, &seconds);
        out.sample(self.name, Suffix::Count, Whole::All, &total);
    }
}
