//! Pagination: the document laid out on measured pages
//! (`features/ambre-spec-prose-pagination.md`).
//!
//! Everything here runs in the Logic thread (`PROSE-010`) and only reads the
//! document (`PROSE-079`). Nothing it computes is written back, so a page
//! number, a break position and a measured height exist here alone
//! (`PROSE-033`, `PROSE-065`).

/// Every family label resolved to a face the shaper holds.
pub mod fonts;
/// The page box and the two bands cut out of it.
pub mod geometry;
/// The effective style of one block, and the height its shaped lines take.
pub mod measure;
/// The walk that measures the whole document, and the layout it assembles.
pub mod pass;
/// Measured blocks laid onto pages, under the constraint order.
pub mod place;
/// The layout held between edits, and the reflow that updates it in place.
pub mod reflow;
/// The shaped run of one block and the axes that index it.
pub mod run;

/// The footnote placement tests, over laid-out pages.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod footnote_pages;

/// The height the header and the footer take on each page.
mod band_heights;
/// The source bans no single call site can hold.
#[cfg(test)]
mod belts;
/// The effective style one block is measured in.
pub(crate) mod effective;
/// The continuous flow a reflow view shows, cut into slices for its window.
mod flow;
/// Shaping one paragraph, and breaking a justified one as Word does.
mod justify;
/// The inline marks of a block's text, as byte ranges the shaper reads.
pub(crate) mod marked;
/// The markers of list items: the bullet or the number, and the indent.
pub(crate) mod markers;
/// The footnotes each page carries, planned before the body is placed.
mod note_plan;
/// What a print asks of the paginator: the runs it dropped and their window.
mod reflow_print;
/// The hit test, the caret boxes and the caret motion over a shaped run.
mod run_navigation;
/// The build of a shaped run from the layouts the shaper returned.
mod run_shaping;
/// The shaped layout the view draws, and the shape of each table and picture.
mod shaped;
/// The measure of a table: its columns, its cells and the blocks they hold.
mod table;
/// The advance of each tab of a paragraph, out to the stop it reaches.
mod tabs;
