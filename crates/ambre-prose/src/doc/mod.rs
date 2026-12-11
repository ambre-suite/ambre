//! The Prose document format: the containers, the keys, and the three reads
//! the engine reaches them through (`ambre-spec-prose-schema.md`).
//!
//! Nothing here holds state. Every function takes a `LoroDoc` or one of its
//! containers and answers a value. The engine of [`crate::logic`] is therefore
//! the one place a document is mutated (`PROSE-FEAT-005`).

/// The anchors in a body: a footnote call and a cross reference.
mod anchors;
/// The header and footer configuration.
mod bands;
/// The containers a read or a write opens, and the body key of a block.
mod containers;
/// The write errors and the refusal cause each one reads as.
mod error;
/// The container names and the keys of every register.
mod keys;
/// The page format and the document defaults.
mod page;
/// The built-in styles and the paragraph style, one key per property.
mod styles;
/// The column widths and the merged regions of a table.
mod table;
/// The block reads, the nesting rules and the construction of blocks.
mod tree;
/// The typed reads of a field, and the reads of the document register.
mod values;

// The stored heading level lives with the intermediate form, which names it.
pub(crate) use ambre_crdt::{FieldValues, Fields};
pub use ambre_prose_form::StoredLevel;

pub use anchors::CARRIER;
pub(crate) use anchors::{Anchor, anchors, flow, live_flow};
pub use bands::{Band, Bands, read_bands};
pub(crate) use bands::{BandAlign, is_aside, is_band, is_note};
#[cfg(any(test, feature = "fixtures"))]
pub(crate) use containers::root_map_read;
pub use containers::{BodyKey, get_block_text, parse_body_key};
pub(crate) use containers::{
    annots, annots_read, blocks, blocks_read, map_at, meta, movable_list_at,
};
#[cfg(test)]
pub(crate) use containers::{map_read, meta_read, root_map};
pub(crate) use error::{RefusalCause, WriteError};
#[cfg(test)]
pub(crate) use keys::UNWRITTEN_ATTRS;
pub(crate) use keys::{
    AnnotKey, AnnotKind, AttrKey, BandKey, MetaKey, NodeKey, RegionKey, ReplyKey, Root, kind_of,
};
#[cfg(test)]
pub(crate) use keys::{DefaultsKey, LineHeightKey, PageKey};
pub use page::{DocDefaults, DocFonts, Orientation, PageFormat, read_defaults, read_page_format};
pub(crate) use page::{
    read_orientation, write_default_font, write_heading_font, write_whole_page_format,
};
pub use styles::{BuiltInStyle, QUOTE_INDENT, is_built_in_style, read_paragraph_style};
pub(crate) use styles::{changed_paragraph_style, write_paragraph_style};
pub use table::DEFAULT_COLUMN_WIDTH;
#[cfg(test)]
pub(crate) use table::merged_read;
pub(crate) use table::{Region, col_widths, col_widths_read, regions};
#[cfg(test)]
pub(crate) use tree::is_hidden;
pub use tree::{BlockRef, block_type_of, style_of};
pub(crate) use tree::{Live, block_id, live, live_children, live_roots};
pub(crate) use tree::{
    TocSettings, attrs_at, attrs_read, children_of, create_block, grow_root, grown_empty_roots,
    heading_level_of, hide_block, hiding, is_ancestor_of, list_style_of, nesting_allows, node_of,
    roots, seed, toc_settings,
};
pub(crate) use values::{read_bool, read_i64, read_string};
pub use values::{read_locale, read_title, read_updated_at};

/// The format tests: keys, reads and writes over a live document.
#[cfg(test)]
mod tests;
