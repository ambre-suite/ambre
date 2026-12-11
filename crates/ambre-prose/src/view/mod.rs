//! The pages on the canvas: the column, the layout in force, and what the view
//! keeps to paint it (`features/ambre-spec-prose-page-rendering.md`,
//! `features/ambre-spec-prose-viewport.md`).
//!
//! Everything here runs on the UI thread and reads what the Logic thread
//! handed over. A layout arrives shaped (`PROSE-UI-006`). Only the paragraphs an
//! edit in flight changes are shaped here (`provisional`), and nothing reads the
//! document or sends a command.

/// What a screen reader hears of the page.
pub mod a11y;
/// Where the annotations sit on the canvas, for the chrome beside them.
pub mod annotate;
/// What the view builds from a shaped run to draw it, kept between frames.
pub mod cache;
/// The caret and the selection, and what a press or a drag makes of them.
pub mod caret;
/// The page column and the camera over it.
pub mod column;
/// The draft the view draws before the document carries it.
pub(crate) mod draft;
/// The finger drag and the fling that scroll the column.
pub mod fling;
/// The flow a narrow canvas reads, its lines broken to its width.
pub mod flow;
/// The inline highlights a block paint carries.
mod highlight;
/// From a point on the canvas to a place in the text.
pub mod hit;
/// The paint of the pages.
pub mod paint;
/// What the context panel of the page shows, and what its controls write.
pub mod panel;
/// The handles of a selected picture and the resize a drag sends.
pub mod picture_handles;
/// A page as a print draws it.
pub mod print;
/// The paragraphs the view draws before the document answers.
pub mod provisional;
/// The state of the ruler, published to the chrome.
pub mod ruler;
/// The state of the slash menu, published to the chrome.
pub mod slash;
/// The figures the status bar shows.
pub(crate) mod status;
/// The state of the format bar, published to the chrome.
pub mod toolbar;
/// The document walk of the pages.
pub mod walk;
/// The page zoom, through the one zoom engine.
pub mod zoom;
pub(crate) use highlight::answered_span;
pub use highlight::{Highlight, HighlightKind};
/// The local caret, the peers' carets and the selections a frame paints.
mod paint_caret;
/// The layout the view holds and the scroll over its pages.
mod scroll;
pub use scroll::WINDOW_SLACK;

/// The view tests, and the helpers other test modules build pages with.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod tests;
