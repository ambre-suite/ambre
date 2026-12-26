//! The persisted shape of a Murmure document: container names, keys, the
//! values they hold, and the version gate (`ambre-spec-murmure-schema.md`).
//!
//! Every name the engine writes is declared here, one closed set per
//! container. The shape belt walks each set and demands a line for each name
//! (`MURMURE-437`). A map is read and written through [`Fields`], typed by its
//! set, so a key of one map does not compile against another.
//!
//! **Where the version lives.** In the foundation's root `meta` map, under
//! `ambre_core::schema::MetaKey::SchemaVersion`, as in Trame and Prose
//! (`SCHEMA-004`). The `header` names the kind and the channel only
//! (`MURMURE-001`). The root map and the `meta` *document* share a name and
//! nothing else: one is a container, the other a kind. Absent reads as 0,
//! and the verdict and the walk are `ambre_core::schema`'s own.

pub use admission::read_version;
pub(crate) use admission::{
    FreshKey, admit, admit_space, admit_space_with, admit_with, fresh_receipts, import_bytes,
};
#[cfg(test)]
pub(crate) use admission::{MIGRATIONS, import_through};
pub use ambre_core::SegmentState;
pub(crate) use ambre_crdt::Fields;

/// The version gate: the read, the migrations and the admitting import.
mod admission;
/// The container names, the keys, the values and the version gate.
mod containers;
/// The identifier of a message, derived from the operation that creates its map.
mod identity;

pub use containers::HeaderKey;
pub(crate) use containers::{
    AmendmentKey, AttachmentKey, CategoryKey, ChannelKey, EntryKey, Mark, MessageKey, PinKey, Root,
    SegmentKey, SpaceKey,
};
pub use containers::{ChannelType, DocumentKind, SCHEMA_VERSION};
pub(crate) use containers::{
    DeletedBy, NoticeKind, channel, fields_of, flag, header, held_root_list, held_root_map, name,
    root_list, root_map, space, string, string_value, ts_value, unsigned, value, write_header,
    write_space_header,
};
pub(crate) use identity::message_id;
