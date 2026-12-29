//! Pagination: the document laid out on measured pages
//! (`features/ambre-spec-prose-pagination.md`).
//!
//! Everything here runs in the Logic thread (`PROSE-010`) and only reads the
//! document (`PROSE-079`). Nothing it computes is written back, so a page
//! number, a break position and a measured height exist here alone
//! (`PROSE-033`, `PROSE-065`).

/// Every family label resolved to a face the shaper holds.
pub mod fonts;
/// The space between two blocks that follow each other.
pub mod gap;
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
/// The text beside a picture.
pub mod beside;
/// The number a footnote call is drawn as, and its room in the line.
pub(crate) mod calls;
/// Measured blocks laid down one continuous column, cut into slices.
mod column;
/// The text the shaper reads for a paragraph that holds a cross reference.
mod drawn_refs;
/// The drop cap of a paragraph.
pub mod drop_cap;
/// The window of lines an edit shapes again, between the lines that stand.
mod edit_window;
/// The effective style one block is measured in.
pub(crate) mod effective;
/// The inline marks of a block's text, as byte ranges the shaper reads.
pub(crate) mod marked;
/// The markers of list items: the bullet or the number, and the indent.
pub(crate) mod markers;
/// The footnotes each page carries, planned before the body is placed.
mod note_plan;
/// The shaping of one paragraph, and the line breaks of a justified one.
mod paragraph_build;
/// The parts of a layout, one per section break that opens one.
pub mod part;
/// What a picture costs, and the room it opens.
mod picture;
/// What each cross reference of a layout is drawn as, kept between two.
pub(crate) mod ref_texts;
/// The hit test, the caret boxes and the caret motion over a shaped run.
mod run_navigation;
pub(crate) use run_navigation::word_stop;
/// The build of a shaped run from the layouts the shaper returned.
mod run_shaping;
/// The shaped layout the view draws, and the shape of each table and picture.
mod shaped;
/// The measure of a table: its columns, its cells and the blocks they hold.
mod table;
/// The advance of each tab of a paragraph, out to the stop it reaches.
mod tabs;
/// The pages of a layout the view or a print asks for, and the runs held.
mod window;
