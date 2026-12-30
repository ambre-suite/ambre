//! The Prose engine on the Logic thread
//! (`features/ambre-spec-prose-engine.md`).
//!
//! [`ProseState`] is the one engine. Its `impl` splits across the sibling
//! modules, and each of them reaches the fields and the shared helpers of the
//! state through `super::`.

/// The text a peer's part or join carried to another block.
mod carried;

/// The headers, the footers and their fields.
mod bands;
/// The blocks of a selection moved by one place.
mod block_moves;
/// The block lifecycle, the nesting guard and the style registers.
mod blocks;
/// A page break and a section break set at the caret.
mod breaks;
/// The commands of the view caught up with the changes it had not seen.
mod catchup;
/// Copy and paste, where the document lives.
pub mod clipboard;
/// The comment commands.
mod comments;
/// The commands that wait on a converter module.
pub(crate) mod conversion;
pub use ambre_convert::FileWork;
pub use roots::Roots;
/// The tables of contents and the word count, read and never stored.
mod derived;
/// The native container, Prose side.
mod docfile;
/// The persisted document: its containers, its keys, its schema, and the reads and pure rules over it.
pub mod document;
/// The drop cap command over a selection.
mod drop_caps;
/// The pictures of a drop.
mod dropped;
/// The document as a copy of it carries it.
mod duplicate;
/// The search session and its two replacements.
mod find;
/// The format of a selection taken, and laid on another.
mod format_copy;
/// The format source of the text at the caret, and the clear of a row.
mod format_source;
/// The import of an arbitrary form, as the fuzz target drives it.
#[cfg(any(test, feature = "fuzz"))]
pub mod fuzz;
/// Where the caret lands after an undo or a redo.
mod history;
/// The source of the ids the engine mints.
mod ids;
/// Import and export through the intermediate form, and the halves that see the document.
pub mod interop;
/// The review a `.ambre` file brings into a new document.
mod landed;
/// Pagination: the page box, family resolution, and the measure and place passes.
pub mod layout;
/// The command that changes the case of the letters.
mod letter_cases;
/// The list-item gestures: the marker and the two nesting directions.
mod lists;
/// The write path of the inline mark registry.
mod marks;
/// The footnote commands.
pub(crate) mod notes;
/// The outcome of one command, and the renames between a block id and a CRDT id.
pub mod outcome;
/// The text beside a picture, set by a command, a file or a copy.
mod picture_wrap;
/// The picture commands and the answers of the media flow.
mod pictures;
/// The presence sample of the cursor, outbound and inbound.
mod presence;
/// The walk of the PDF export over the pages.
mod print;
/// The test oracle of the `Debug` form of document content.
#[cfg(test)]
pub(crate) mod redact;
/// The root containers a document holds, known without opening them.
mod roots;
/// The settings of the part a section break opens.
mod sections;
/// The commands that write one value over every block a selection covers.
mod selection;
/// What a run shows, and the weight written against it.
mod shown;
/// A conversion applied one slice per pass of the Logic thread.
mod sliced;
/// The space after the paragraphs of a new document.
mod spacing;
/// Spell checking over the document text.
mod spelling;
/// The engine state: the document, its history and the caches beside it.
mod state;
/// What the style list reads of the sheet.
mod style_list;
/// The style commands: create, edit, update to match, rename and delete.
mod styles;
/// Track changes: the intercepted edits and the accept and reject commands.
mod suggestions;
/// The removal for good of a hidden block whose session has ended.
mod sweep;
/// The borders of a selection of cells, drawn with one pen.
mod table_borders;
/// The merged regions, the look and the steps of the cells of a table.
mod table_cells;
/// The formats and the sizes of a selection of cells.
mod table_format;
/// The width, the place and the header rows of a table.
mod table_frame;
/// The inserts and the deletes of lines, the delete of a table, the clear of cells.
mod table_lines;
/// The insert of a table the size picker hands.
mod table_pick;
/// A selection of cells, cut into the cells and the regions it holds.
mod table_selection;
/// The grid, its column widths and its merged regions.
pub(crate) mod tables;
/// Typing, deleting, the cross-paragraph join and the split.
mod text;
/// The blocks an edit touched, whoever made it.
mod touched;
/// The typographic form that takes the place of characters just typed.
mod typeset;
/// The form a typed character takes, by the language of the document.
pub(crate) mod typography;
/// The letters a peer hid without seeing them.
mod unseen;
/// The versions a document keeps: how one opens, and how one comes back.
mod versions;
/// The cross-reference commands.
mod xrefs;
use state::Greeting;
#[cfg(any(test, feature = "fixtures"))]
use state::scaffold_identity;
pub use state::{Faces, ProseState, WINDOW_MARGIN, WINDOW_PAGES};
/// The undo and redo steps, the root repair and the commit of each command.
mod commit;
/// The command entry points and the dispatch of each command.
mod dispatch;
/// The layout the engine hands the view, and the faces it shapes on.
mod pagination;
/// The remote updates, the snapshots and the schema version.
mod remote;

/// The fixture half of the shape and dump reads, behind the `fixtures` feature.
#[cfg(feature = "fixtures")]
pub mod fixtures;
/// The edits of one block, one line or one cell, as the page sends them.
#[cfg(any(test, feature = "testing"))]
pub mod gestures;

/// The convergence belt: two peers, one document.
#[cfg(test)]
mod convergence_tests;
/// Each office input fixture, imported, exported and imported again.
#[cfg(test)]
mod office_fixture_tests;
/// A picture through an import and an export.
#[cfg(test)]
mod picture_interop_tests;
/// The schema reading belt: what each stored value means.
#[cfg(test)]
#[path = "schema_reading_tests.rs"]
mod schema_reading;
/// The schema shape belt: the key set and the value types a build writes.
#[cfg(test)]
#[path = "schema_shape_tests.rs"]
mod schema_shape;
/// The engine tests: commands in, outcomes and document state out.
#[cfg(test)]
pub(crate) mod tests;
/// An undo that puts a deleted block back, against a page rebuilt by hand.
#[cfg(test)]
mod undo_identity_tests;
