//! Copy and paste, where the document lives
//! (`features/ambre-spec-prose-clipboard.md`).
//!
//! A copy walks the whole selection in the document (`PROSE-UI-040`). It
//! answers with the plain text every application reads (`PROSE-UI-108`), and
//! with this application's own bytes, which keep the marks and the blocks.
//! A rich paste writes those bytes back in one commit, so one undo takes it
//! back (`PROSE-UI-107`). A copy also writes HTML, and a paste reads the HTML
//! another editor wrote, both through the blocks this module defines.

/// A clipboard block read from and written to the runs of the document.
mod blocks;
/// The copy and paste commands of the engine.
mod commands;
/// The HTML half of a paste, read through the markup engine.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod html_paste;
/// The HTML half of a copy.
mod html_write;
/// The own bytes of the application, and the mark values a paste checks.
mod payload;
/// A copied picture, and its paste.
mod picture;
pub(in crate::logic) use picture::PendingPaste;
pub use picture::PictureCopy;
/// A paste of HTML that holds a table.
mod table_paste;

pub(in crate::logic) use payload::{is_own, pasted};

use ambre_prose_form::clip::{ClipBlock, ClipKind, ClipRun, ClipValue, safe_family, safe_link};
use blocks::{init, len_of, marked};

/// The copy and paste tests, through the engine.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod tests;
