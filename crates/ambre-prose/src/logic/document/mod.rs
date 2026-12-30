//! The Prose document format: the containers, the keys, the schema version,
//! and the reads and pure rules derived from the document
//! (`ambre-spec-prose-schema.md`).
//!
//! Nothing here holds state. Every function takes a `LoroDoc`, one of its
//! containers or a value read off them, and answers a value. The engine of [`crate::logic`] is therefore
//! the one place a document is mutated (`PROSE-FEAT-005`).

/// The anchors in a body: a footnote call and a cross reference.
mod anchors;
/// The header and footer configuration, and the text a band shows on one page.
pub mod band;
/// The four edges of a table cell, one stored value each.
mod cell_edge;
/// The comment threads as the view lists them.
pub mod comment;
/// The containers a read or a write opens, and the body key of a block.
mod containers;
/// The four text counts of the word count.
pub mod count;
/// The drop cap of a block, one key per field.
mod drop_cap;
/// The write errors and the refusal cause each one reads as.
mod error;
/// The headings of the document, as the navigation list shows them.
pub mod headings;
/// The container names and the keys of every register.
mod keys;
/// The case of the letters of a text, by its language.
pub(crate) mod letter_case;
/// The links of the document as the view lists them.
pub mod link;
/// The inline mark registry: the expansion policy and the canonical value.
pub mod mark;
/// The footnotes as the view lists them, each one numbered or orphaned.
pub mod note;
/// The number in front of a heading, read from the document order.
pub mod numbering;
/// The page format and the document defaults.
mod page;
/// The pure rules of a picture: bounds, size, decode and cache.
pub mod picture;
/// The rewrite of two concurrent edits of one text.
pub(crate) mod rebase;
/// The persisted version register and the migration registry.
pub mod schema;
/// The parts of a document, one per section break.
pub mod section;
/// The named styles of a document: the `styles` store and the walk up a style's parents.
pub mod sheet;
/// The built-in and paragraph styles, and the cascade that resolves the look of a run.
pub mod style;
/// The pending suggestions, read off their marks and entries.
pub mod suggest;
/// The column widths and the merged regions of a table.
mod table;
/// The tab stops of a block, one entry per stop.
mod tabs;
/// The entries of a table of contents, read off the headings and a layout.
pub mod toc;
/// The block reads, the nesting rules and the construction of blocks.
mod tree;
/// The typed reads of a field, and the reads of the document register.
mod values;
/// The metadata a WebP file loses before a message carries it.
pub mod webp;
/// The stored record of a cross reference and the value it shows.
pub mod xref;

// The stored heading level lives with the intermediate form, which names it.
pub(crate) use ambre_crdt::{FieldValues, Fields};
pub use ambre_prose_form::StoredLevel;

pub(crate) use anchors::{Anchor, anchors, flow, live_flow};
#[cfg(test)]
pub(crate) use anchors::{Anchors, MAX_ANCHORS};
pub use anchors::{CARRIER, body_keeps};
pub use band::{Band, Bands, read_bands};
pub(crate) use band::{BandAlign, is_aside, is_band, is_note};
pub(crate) use cell_edge::{Side, cell_edges, encode as encode_edge};
#[cfg(any(test, feature = "fixtures"))]
pub(crate) use containers::root_map_read;
pub use containers::{BodyKey, get_block_text, parse_body_key};
pub(crate) use containers::{
    annots, annots_read, blocks, blocks_read, map_at, meta, movable_list_at,
};
#[cfg(test)]
pub(crate) use containers::{map_read, meta_read, root_map};
pub(crate) use drop_cap::write_drop_cap;
pub use drop_cap::{edit_of as drop_cap_edit_of, read_drop_cap};
pub(crate) use error::{RefusalCause, WriteError};
#[cfg(test)]
pub(crate) use keys::UNWRITTEN_ATTRS;
pub(crate) use keys::{
    AnnotKey, AnnotKind, AttrKey, BandKey, MetaKey, NodeKey, RegionKey, ReplyKey, Root, StyleKey,
    kind_of,
};
#[cfg(test)]
pub(crate) use keys::{DefaultsKey, LineHeightKey, PageKey};
pub use page::{DocDefaults, DocFonts, Orientation, PageFormat, read_defaults, read_page_format};
pub(crate) use page::{
    HeldDefaults, hold_defaults, read_orientation, restore_defaults, write_default_font,
    write_default_line, write_default_size, write_heading_font, write_whole_page_format,
};
pub use style::{BuiltInStyle, QUOTE_INDENT, is_built_in_style, read_paragraph_style};
pub(crate) use style::{
    changed_paragraph_style, read_mark_look, write_mark_look, write_paragraph_style,
};
pub use table::DEFAULT_COLUMN_WIDTH;
#[cfg(test)]
pub(crate) use table::merged_read;
pub(crate) use table::{Region, col_widths, col_widths_read, header_rows, regions, table_place};
pub(crate) use tabs::write_tab_stop;
pub use tabs::{MAX_TAB_POSITION, read_tab_stops};
#[cfg(test)]
pub(crate) use tree::is_hidden;
pub use tree::{BlockRef, block_type_of, style_of};
pub(crate) use tree::{Live, block_id, live, live_body, live_children};
pub(crate) use tree::{
    TocSettings, attrs_at, attrs_read, body_root, carries_hiding, children_of, code_lang_of,
    create_block, grow, grow_root, grown_empty, grown_empty_roots, heading_level_of, hide_block,
    hiding, is_ancestor_of, list_style_of, nesting_allows, node_of, replaced, roots, seed,
    toc_settings,
};
pub(crate) use values::{read_bool, read_i64, read_string};
pub use values::{read_locale, read_updated_at};

/// The format tests: keys, reads and writes over a live document.
#[cfg(test)]
mod tests;
