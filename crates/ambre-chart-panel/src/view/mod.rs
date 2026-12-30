//! The controls of the panel, wasm-only. Each one reads the last facts the view
//! published, and its press becomes a [`ChartAct`](crate::ChartAct).

/// The chart on show, and the controls every section shares.
mod wires;
pub use wires::{Wires, text_field};

/// The sections of the panel, in their order.
mod sections;
pub use sections::{ChartBodies, chart_sections, empty_cells, kind_picker, notes};

/// One line per series.
mod series;
pub use series::series_lines;

/// The title, the legend, the labels, the gap and the lines.
mod look;

/// The axes.
mod axes;
