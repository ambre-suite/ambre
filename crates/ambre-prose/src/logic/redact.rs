//! The test oracle of the `Debug` form of document content.
//!
//! A type that holds text a user typed, pasted or imported prints the text
//! by its length. So a log line or a panic message carries no content
//! (`ambre-spec-zero-knowledge.md`). Each such type writes its `Debug` by
//! hand and hands its text to [`ambre_core::Redacted`]. This module holds
//! the check that each such `Debug` leaves the text out.

/// The unit tests of the `redact` module.
#[cfg(test)]
#[path = "redact_tests.rs"]
pub(crate) mod tests;
