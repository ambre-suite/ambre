//! The UI thread of Prose. It holds the view state, the input handlers, the
//! command registry and the pages on the canvas
//! (`features/ambre-spec-prose-page-rendering.md`,
//! `features/ambre-spec-prose-viewport.md`).
//!
//! Everything here runs on the UI thread and reads what the Logic thread
//! handed over. A layout arrives shaped (`PROSE-UI-006`). Only the paragraphs an
//! edit in flight changes are shaped here (`provisional`). Nothing here reads
//! the document, and a mutation leaves through the send path of `state` alone.

/// What a screen reader hears of the page.
pub mod a11y;
/// Where the annotations sit on the canvas, for the chrome beside them.
pub mod annotate;
/// The misspelled word the page menu acts on, and the keys that name it.
mod annotate_spelling;
/// The scroll of a drag held near an edge.
mod autoscroll;
/// The caret in a header or a footer, the way in and the way back.
pub mod band;
/// The handle beside a block, its drag and its menu.
pub mod block_handle;
/// The block a menu press falls on.
mod block_menu;
/// The blocks a key moves, and the caret that goes with them.
mod block_moves;
/// What the view builds from a shaped run to draw it, kept between frames.
pub mod cache;
/// The caret and the selection, and what a press or a drag makes of them.
pub mod caret;
/// The caret's walk through a table: the reading order and the cell under a column.
pub(crate) mod caret_table;
/// The selection of cells: a rectangle of one table's grid.
pub mod cell_selection;
/// The box of a checklist item, and the press that ticks it.
mod checkbox;
/// The name each code block shows, and Enter in one.
mod code_block;
/// The page column and the camera over it.
pub mod column;
/// The drag of a column edge.
pub mod column_edge;
/// The command registry: one command per affordance of the shell.
pub mod commands;
/// The draft the view draws before the document carries it.
pub(crate) mod draft;
/// A file dragged over the page, and where its picture lands.
pub mod file_drag;
/// The finger drag and the fling that scroll the column.
pub mod fling;
/// The flow a narrow canvas reads, its lines broken to its width.
pub mod flow;
/// The copy of a format: its mode, its two commands and the pointer.
pub mod format_copy;
/// The words of the rows of the Format source section.
pub mod format_source;
/// The headings of the navigation list, and the one the reader is in.
pub mod headings;
/// The marks pressed at a caret, held for the letters typed next.
mod held;
/// The inline highlights a block paint carries.
mod highlight;
/// From a point on the canvas to a place in the text.
pub mod hit;
/// The key, press and typed-text handlers of the view.
pub mod input;
/// The shaped marker of a list item.
pub(crate) mod marker_shape;
/// The caret in a footnote, and the ways between a note and its call.
pub mod note;
/// The picture, the rule or the page break a key selects, and removes.
pub(crate) mod object;
/// The page in view, and the label at the bottom right of the canvas.
pub mod page_label;
/// The paint of the pages.
pub mod paint;
/// What the page paints while a header or a footer is written.
mod paint_band;
/// What the context panel of the page shows, and what its controls write.
pub mod panel;
/// The table of contents that holds the caret, and the writes of its section.
mod panel_contents;
/// The choices of the drop cap control, and the write each one makes.
mod panel_drop_cap;
/// The settings of a paragraph the panel folds, and a fixed line height.
pub mod panel_more;
/// The papers and the orientations of the page section.
mod panel_paper;
/// The selected picture, and the writes of its section.
mod panel_picture;
/// The properties the context panel of the page edits, each with its title.
pub mod panel_properties;
/// What the context panel shows of a table: its sections and its head.
pub mod panel_table;
/// The handles of a selected picture and the resize a drag sends.
pub mod picture_handles;
/// The presence sample the view sends as its caret moves.
mod presence;
/// A page as a print draws it.
pub mod print;
/// The keystroke latency probes: echo, confirmation and draw.
pub mod probe;
/// The paragraphs the view draws before the document answers.
pub mod provisional;
/// When the view asks for a count: of the document, and of the selection.
pub mod recount;
/// The picker of a cross reference, and the line under each one.
pub mod references;
/// What the Review view of the context panel holds, and what each act does.
pub mod review;
/// The state of the ruler, published to the chrome.
pub mod ruler;
/// The scroll bar of the canvas, published to the chrome.
pub mod scroll_bar;
/// The section the user works in, for the panel and the page.
pub mod section;
/// The form state of the picker of a special character.
pub mod sign_form_state;
/// Where that picker hangs, and what a press of it writes.
pub mod sign_picker;
/// The special characters the picker lists, and their names.
pub mod signs;
/// The state of the slash menu, published to the chrome.
pub mod slash;
/// The UI thread state and its send path, with no document data.
pub mod state;
/// The figures the status bar shows.
pub(crate) mod status;
/// The rows of the style list and of the Styles section.
pub mod style_list;
/// The handle at the top left corner of the table that holds the caret.
pub(crate) mod table_handle;
/// What a control of the table sections writes, and the command it asks for.
pub mod table_picker;
/// What a control of the table sections writes.
pub mod table_write;
/// What the view does with a change of the text.
mod text_change;
/// The state of the format bar, published to the chrome.
pub mod toolbar;
/// The document walk of the pages.
pub mod walk;
/// The glyphs of one run, as the walk draws them.
pub(crate) mod walk_run;
/// Why a command cannot run where the caret is.
pub mod why_off;
/// The page zoom, through the one zoom engine.
pub mod zoom;
pub(crate) use highlight::answered_span;
pub use highlight::{Highlight, HighlightKind};
/// The local caret, the peers' carets and the selections a frame paints.
mod paint_caret;
/// The ground of the code blocks.
mod paint_code;
/// The dashed outline of the margins of a sheet, while the ruler shows.
mod paint_margins;
/// The formatting marks over the text, while their user shows them.
pub(crate) mod paint_marks;
/// The sheets of the pages and the line around them.
mod paint_sheet;
/// The layout the view holds and the scroll over its pages.
mod scroll;
/// The place of each page on the canvas, and the part it belongs to.
mod sheet;
pub use scroll::WINDOW_SLACK;

/// A picture with text beside it, under a press and while the user types.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod beside_tests;
/// The input handler tests, driven through the view state.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod input_tests;
/// The pairs of opposite actions of a document, each taken back.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod opposites_tests;
/// The view tests, and the helpers other test modules build pages with.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod tests;
