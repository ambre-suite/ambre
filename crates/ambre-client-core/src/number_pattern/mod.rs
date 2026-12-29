//! The pattern language a number is shown through, in a cell and on the axis of
//! a chart.

/// The date parts of a day serial.
mod date;
/// The marks a pattern is typed and read with.
mod marks;
/// A number shown through a pattern, as a date or as a time.
mod render;

pub use date::{DateParts, DayOfMonth};
pub use marks::PatternMarks;
pub use render::{PatternRefusal, ShownAs, check_pattern, format_custom, format_date, format_time};
