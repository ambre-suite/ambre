//! The settings of a chart, each with the key and the value a document stores
//! for it (`CHART-004`).
//!
//! A sheet and a board store the same keys, so both read and write them here.
//! A setting equal to its default stores nothing. A value no build writes
//! reads as the default of its key.

/// The words a document stores for each choice.
mod words;

/// The settings of one series.
mod series;
pub use series::{SeriesKey, SeriesSetting};

/// The settings of the whole chart.
mod chart;
pub use chart::{AxisRole, AxisSetting, ChartChoices, ChartKey, ChartSetting};

/// What a document holds under a key.
mod stored;
pub use stored::Stored;

/// The tests of the keys and their values.
#[cfg(test)]
#[path = "setting_tests.rs"]
mod tests;
