//! The number pattern a user types, tried on the active cell before it is
//! written (`features/ambre-spec-trame-number-formats.md` section 3).

pub use ambre_client_core::number_pattern::PatternRefusal;
use ambre_core::Redacted;

use super::CellPos;

/// The answer to [`TryPattern`](super::TrameCommand::TryPattern).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatternTry {
    /// The pattern tried, which tells a late answer from the last one.
    pub pattern: Redacted<String>,
    /// The cell it was tried on.
    pub at: CellPos,
    pub shown: PatternShown,
}

/// What a cell shows under a pattern.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PatternShown {
    /// Its number, through the pattern.
    Number(Redacted<String>),
    /// Its word, which no pattern changes (`TRAME-103`).
    Word(Redacted<String>),
    /// Nothing: the cell is empty.
    Nothing,
    /// The pattern does not read.
    Refused(PatternRefusal),
}
