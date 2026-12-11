//! The shared chrome screenshots beside the mockup. The seed writes the
//! content of the shared chrome mockup under `research/mockups`. It goes
//! through the belt relay and the commands of the app, as three people write
//! it. The shots then put each state of the app beside the render of the same
//! state in the mockup. A pair then differs by the app alone, never by data.
//!
//! The user, whose avatar reads `AM`, imports the letter, the workbook and
//! the board of the mockup, and names each document from the home screen.
//! The user invites Bruno and Chloe into each document, and both stay in the
//! document the shots take.
//!
//! The mockup draws its desktop frame at 1280 by 660 pixels and its phone
//! screen at 370 by 726 under the system bar. The app takes the same
//! viewport, so a pair compares the two at one scale: no side is resized.
//!
//! A state the app cannot reach keeps its render. The app shot beside it
//! shows the closest state the app reaches, and its file name says so.

/// The unit tests of this module.
#[cfg(test)]
#[path = "chrome_shots_tests.rs"]
pub(crate) mod tests;
