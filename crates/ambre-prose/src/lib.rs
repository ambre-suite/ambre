//! Word processing application for Ambre (`specs/4-Prose/`).
//!
//! The engine is [`logic::ProseState`], alone in the Logic thread. Every Prose
//! feature reaches the document through it, so the state, the two planes and
//! the seam are one document and not three
//! (`features/ambre-spec-prose-engine.md`).
//!
//! This crate contacts no network and depends on neither `ambre-crypto` nor
//! `ambre-sync` (`PROSE-025`, `PROSE-043`). What must reach another thread
//! leaves as a return value (`PROSE-024`).

#![forbid(unsafe_code)]
// The unit tests are host-only: they shape with the shipped faces and run
// proptest, neither of which exists on wasm. A wasm `cargo test` that names no
// target still builds the lib test target, so on wasm that target is empty.
// The browser tests in `tests/` link the library as it ships.
#![cfg(not(all(test, target_arch = "wasm32")))]

/// The text a header or a footer shows on one page, its fields resolved.
pub mod band;
/// The DOM chrome beside the page, in wasm-only Leptos the host tests never build.
#[cfg(target_arch = "wasm32")]
pub mod chrome;
/// The command registry: one command per affordance of the shell.
pub mod commands;
/// The comment threads as the view lists them.
pub mod comment;
/// The four text counts of the word count.
pub mod count;
/// The persisted containers, their keys, and the reads the engine takes.
pub mod doc;
/// The IPC contract, re-exported from `message`, plus the outcome of one command.
pub mod events;
/// The key, press and typed-text handlers of the view.
pub mod input;
/// Import and export through the intermediate form.
pub mod interop;
/// Pagination: the page box, family resolution, and the measure and place passes.
pub mod layout;
/// The links of the document as the view lists them.
pub mod link;
/// The engine: the command entry point, the remote and snapshot paths, presence.
pub mod logic;
/// The inline mark registry: the expansion policy and the canonical value.
pub mod mark;
/// The IPC message types: the command and event families and their values.
pub mod message;
/// The footnotes as the view lists them, each one numbered or orphaned.
pub mod note;
/// The number in front of a heading, read from the document order.
pub mod numbering;
/// The pure rules of a picture: bounds, size, decode and cache.
pub mod picture;
/// The keystroke latency probes: echo, confirmation and draw.
pub mod probe;
/// The rewrite of two concurrent edits of one text.
pub(crate) mod rebase;
/// The test oracle of the `Debug` form of document content.
#[cfg(test)]
pub(crate) mod redact;
/// The persisted version register and the migration registry.
pub mod schema;
/// The cascade that resolves the final look of one run of text.
pub mod style;
/// The pending suggestions, read off their marks and entries.
pub mod suggest;
/// The entries of a table of contents, read off the headings and a layout.
pub mod toc;
/// The UI thread state and its send path, with no document data.
pub mod ui;
/// The pages on the canvas and the state the view keeps to paint them.
pub mod view;
/// The stored record of a cross reference and the value it shows.
pub mod xref;

pub use events::{ProseCommand, ProseEvent, ProseOutcome};
pub use logic::ProseState;

/// The input handler tests, driven through the view state.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod input_tests;
