//! The panel over a selected chart (`ambre-spec-charts.md` section 5). A sheet
//! and a board show the same controls, and each one turns an act of the user
//! into its own command.

/// What the panel reads of a chart, and what a user does to it.
mod facts;
pub use facts::{ChartAct, ChartFacts, ChartParts, DayLabels, written};

/// The names of the choices a list of the panel offers.
mod names;
pub use names::{AxisFormat, Named, kind_name};

/// The words of what a file conversion loses of a chart.
mod file_words;
pub use file_words::{foreign_words, part_words};

/// The ids of the controls, given by the application.
mod ids;
pub use ids::ChartIds;

/// What a screen reader says of a chart.
mod spoken;
pub use spoken::built;

/// The ends and the step of one axis, as the user types them.
pub mod axis_form_state;

/// The controls.
#[cfg(target_arch = "wasm32")]
pub mod view;
