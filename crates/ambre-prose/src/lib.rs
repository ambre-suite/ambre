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

/// The DOM chrome beside the page, in wasm-only Leptos the host tests never build.
#[cfg(target_arch = "wasm32")]
pub mod chrome;
/// Import and export through the intermediate form.
pub mod interop;
/// Pagination: the page box, family resolution, and the measure and place passes.
pub mod layout;
/// The engine: the command entry point, the remote and snapshot paths, presence.
pub mod logic;
/// The IPC message types: the command and event families and their values.
pub mod message;
/// The test oracle of the `Debug` form of document content.
#[cfg(test)]
pub(crate) mod redact;
/// The UI thread: the view state, the input handlers, the commands and the canvas.
pub mod ui;

pub use logic::ProseState;
pub use logic::outcome::ProseOutcome;
pub use message::{ProseCommand, ProseEvent};
