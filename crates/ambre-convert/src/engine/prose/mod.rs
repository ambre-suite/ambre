//! Prose's mappings in the markup module. The Markdown reader and writer
//! work over the intermediate form. The walk reads the HTML half of a paste
//! into the blocks a copy writes. They run here so the Main instance
//! links none of them (`ambre-spec-budgets.md section 5`). Each reads and
//! answers the types of `ambre_prose_form`, a leaf crate that links no CRDT
//! and no document (`ambre-spec-architecture.md section 2`).

/// The HTML half of a paste into a text of a board.
pub mod body_read;
/// The import of an HTML file.
pub mod html_doc;
/// The HTML half of a paste.
pub mod html_read;
/// The export of an HTML file.
pub mod html_write;
/// The import of a Markdown file.
pub mod md_read;
/// The export of a Markdown file.
pub mod md_write;
