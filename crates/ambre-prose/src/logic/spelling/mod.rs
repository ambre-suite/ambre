//! Spell checking (`features/ambre-spec-prose-spell-check.md`).
//!
//! The state here is the reader's session alone and never enters the
//! document (`PROSE-FEAT-106`). The Logic thread cuts the text into words
//! and keeps where each one sits. The converter thread looks the words up in
//! the spelling module of the document's language. So the Logic thread never
//! waits for a dictionary (`PROSE-FEAT-041`, `PROSE-FEAT-103`).
//!
//! One check is in flight per document at a time. The blocks edited while it
//! runs wait for the next one, so a fast typist sends one check per answer,
//! never one per keystroke.

/// The spell check of a document: its words, its checks in flight and its marks.
mod check;

pub(super) use check::Spelling;
