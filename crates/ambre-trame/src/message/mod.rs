//! Trame (spreadsheet) data plane: the whole typed content vocabulary of a Trame
//! document, both directions. It lives in the application's crate, beside the
//! view and the engine that use it, and the Sync worker never builds against it
//! (`BUS-032`, `ARCH-070`).
//!
//! - `command` -- the `TrameCommand` family (UI -> Logic), carried by
//!   `AppCommand::Trame` of the Logic runtime.
//! - `event` -- the `TrameEvent` family + `DisplayCell` (Logic -> UI), carried by
//!   `AppEvent::Trame` of the Logic runtime.
//! - `grid` -- the row, column and cell coordinates both directions carry,
//!   shared with Prose and re-exported from `ambre-bus`.
//! - `calendar` -- the spreadsheet calendar, the serials a date travels as.
//! - `style` / `clipboard` / `features` / `find` -- the shared value types both
//!   directions reference (cell styles, filters, clipboard payloads, deferred
//!   feature payloads, find options).
//! - `text` -- the three forms a cell's text takes: source, stored, display.
//!
//! Re-globbed so every `crate::message::*` path (and the crate-root
//! re-export) resolves flat, and so a submodule's `super::CellStyle` reaches its
//! sibling value types.

/// The spreadsheet calendar, and the serials a date travels as.
mod calendar;
/// The payloads of a copied or cut range.
mod clipboard;
/// The commands the UI sends to the Logic thread.
mod command;
/// The events the Logic thread sends to the UI.
mod event;
/// The payloads of the deferred commands: fill, sort, conditional formats.
mod features;
/// The options of a find or a replace.
mod find;
/// The cell styles, the filters and the number formats.
mod style;
/// The source, stored and display forms of a cell text.
mod text;

pub use ambre_bus::app::grid::*;
pub use calendar::*;
pub use clipboard::*;
pub use command::*;
pub use event::*;
pub use features::*;
pub use find::*;
pub use style::*;
pub use text::*;
