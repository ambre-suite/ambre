//! The cut and its paste: one command that moves a block (`TRAME-391`).
//!
//! `CutRange` answers as a copy does and remembers the block by its lines
//! ([`HeldCut`]). `PasteCut` moves it. In one commit it writes the cells at
//! the target and clears the source. The same commit rewrites every reference
//! of the workbook that reads either place ([`relocate`](super::formula::relocate)).
//! So one undo puts everything back.
//!
//! A paste that can no longer move the block pastes a copy and leaves the
//! source (`TRAME-386`). A second paste of one cut does so, and a source that
//! changed since.

/// The move itself: its checks, its one commit and its tail.
mod block;
/// The cells of a move, and the formulas that read either place.
mod cells;
/// The block of the last cut, and where it stands today.
mod held;
/// The merges, the rules and the names of a move.
mod marks;
/// What a move writes, read before the first write.
mod writes;

pub(super) use cells::used_part;
pub(super) use held::HeldCut;
pub(super) use marks::Mark;
pub(super) use writes::{Step, Writes};

/// The unit tests of the move of a block.
#[cfg(test)]
#[path = "tests.rs"]
mod tests;
