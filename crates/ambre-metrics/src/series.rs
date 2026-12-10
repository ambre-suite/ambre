//! The counter and the gauge, each one cell per value of its label.
//!
//! Each metric holds one cell per variant from its start. So the count of
//! series is fixed when the process starts, and a series reads zero before
//! its first event.

use std::marker::PhantomData;
use std::sync::atomic::{AtomicU64, Ordering};

use ambre_core::{Count, MetricNames, StaticKey};

use crate::exposition::{Exposition, Kind, Suffix};
use crate::label::{Events, Label};

/// One cell per value of `L`, each at zero.
fn cells<L: Label>() -> Vec<AtomicU64> {
    L::ALL.iter().map(|_| AtomicU64::new(0)).collect()
}

/// The cell of `label`. Every value of `L` has one, so `None` never comes
/// from a value of [`Label::ALL`].
fn cell<L: Label>(cells: &[AtomicU64], label: L) -> Option<&AtomicU64> {
    L::ALL
        .iter()
        .position(|l| *l == label)
        .and_then(|at| cells.get(at))
}

/// A count that only goes up, one series per value of `L`.
pub struct Counter<L: Label> {
    name: StaticKey<MetricNames>,
    help: StaticKey<MetricNames>,
    cells: Vec<AtomicU64>,
    label: PhantomData<fn() -> L>,
}

impl<L: Label> Counter<L> {
    /// A counter at zero in each series.
    #[must_use]
    pub fn new(name: StaticKey<MetricNames>, help: StaticKey<MetricNames>) -> Self {
        Self {
            name,
            help,
            cells: cells::<L>(),
            label: PhantomData,
        }
    }

    /// Counts one event of `label`.
    pub fn inc(&self, label: L) {
        self.add(label, Count::new(1));
    }

    /// Counts `n` events of `label`.
    pub fn add(&self, label: L, n: Count<Events>) {
        if let Some(cell) = cell(&self.cells, label) {
            cell.fetch_add(n.get(), Ordering::Relaxed);
        }
    }

    /// The events of `label` counted so far.
    #[must_use]
    pub fn read(&self, label: L) -> Count<Events> {
        Count::new(cell(&self.cells, label).map_or(0, |c| c.load(Ordering::Relaxed)))
    }

    /// Writes the metric into `out`.
    pub fn write(&self, out: &mut Exposition) {
        out.header(self.name, self.help, Kind::Counter);
        for (label, cell) in L::ALL.iter().zip(&self.cells) {
            out.sample(
                self.name,
                Suffix::None,
                *label,
                &cell.load(Ordering::Relaxed),
            );
        }
    }
}

/// A level that goes up and down, one series per value of `L`.
pub struct Gauge<L: Label> {
    name: StaticKey<MetricNames>,
    help: StaticKey<MetricNames>,
    cells: Vec<AtomicU64>,
    label: PhantomData<fn() -> L>,
}

impl<L: Label> Gauge<L> {
    /// A gauge at zero in each series.
    #[must_use]
    pub fn new(name: StaticKey<MetricNames>, help: StaticKey<MetricNames>) -> Self {
        Self {
            name,
            help,
            cells: cells::<L>(),
            label: PhantomData,
        }
    }

    /// Sets the level of `label`.
    pub fn set(&self, label: L, level: Count<Events>) {
        if let Some(cell) = cell(&self.cells, label) {
            cell.store(level.get(), Ordering::Relaxed);
        }
    }

    /// Raises the level of `label` by one.
    pub fn inc(&self, label: L) {
        if let Some(cell) = cell(&self.cells, label) {
            let _ = cell.try_update(Ordering::Relaxed, Ordering::Relaxed, |v| {
                Some(v.saturating_add(1))
            });
        }
    }

    /// Lowers the level of `label` by one, held at zero.
    pub fn dec(&self, label: L) {
        if let Some(cell) = cell(&self.cells, label) {
            let _ = cell.try_update(Ordering::Relaxed, Ordering::Relaxed, |v| {
                Some(v.saturating_sub(1))
            });
        }
    }

    /// The level of `label`.
    #[must_use]
    pub fn read(&self, label: L) -> Count<Events> {
        Count::new(cell(&self.cells, label).map_or(0, |c| c.load(Ordering::Relaxed)))
    }

    /// Writes the metric into `out`.
    pub fn write(&self, out: &mut Exposition) {
        out.header(self.name, self.help, Kind::Gauge);
        for (label, cell) in L::ALL.iter().zip(&self.cells) {
            out.sample(
                self.name,
                Suffix::None,
                *label,
                &cell.load(Ordering::Relaxed),
            );
        }
    }
}
