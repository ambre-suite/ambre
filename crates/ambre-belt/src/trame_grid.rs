//! A Trame spreadsheet edited end to end in the browser: typing, the keyboard,
//! the history, the clipboard, and two peers in two browsers.
//!
//! The grid draws on a canvas, so a test reads what the page exposes to the
//! user. The live region says the active cell and its raw text (`CHROME-023`).
//! The name box of the formula bar names the active cell. The status bar
//! totals carry a computed value. No test reads an internal state.

/// The unit tests of this module.
#[cfg(test)]
#[path = "trame_grid_tests.rs"]
mod tests;
