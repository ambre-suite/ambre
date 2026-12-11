//! The metrics of the relay and of the SFU, in the Prometheus text format
//! (`SRV-257`, `CALL-101`).
//!
//! The crate is a few atomics and a text writer. The official client and the
//! `metrics` facade each accept a label value as a runtime text, which is the
//! leak this crate makes unwritable.

/// The text format: the header of a metric, its samples and the escapes.
mod exposition;
/// The cumulative histogram of durations.
mod histogram;
/// The closed label sets and the unit of a count.
mod label;
/// The access rule of a scrape.
mod scrape;
/// The counter and the gauge.
mod series;

pub use exposition::Exposition;
#[cfg(test)]
use exposition::{Quote, escaped};
pub use histogram::{Bound, Histogram};
pub use label::{Events, Label, Whole};
pub use scrape::{Scrape, ScrapeAccess, ScrapeRefusal};
pub use series::{Counter, Gauge};

/// The unit tests of the metrics and of the scrape access.
#[cfg(test)]
mod tests;
