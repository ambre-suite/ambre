//! The containers a read or a write opens: the roots, the sub-maps, and the
//! body text of a block under its key (`PROSE-088`).
//!
//! **Why a root text container per block.** Loro opens a text container from
//! the document by name, not from a map entry. A body nested in the node map
//! would be one more container on the merge path, for an address the code never
//! needs. The name joins the tag `t` and the tree id with `:`. A `TreeID`
//! renders as two decimal numbers joined by `@`, so neither half carries the
//! separator (`PROSE-088`).

use super::Fields;
use super::keys::{MetaKey, Root};
use crate::logic::Roots;
use ambre_core::crdt::{CrdtName, FieldKey};
use loro::{LoroDoc, LoroMap, LoroMovableList, LoroText, LoroTree, TreeID};

/// The tag a body key joins to a tree id.
const BODY_TAG: &str = "t";
/// The separator of a body key. Neither half can carry it (`PROSE-088`).
pub(super) const BODY_SEPARATOR: char = ':';

/// A root container of the document, which the document opens by name.
#[must_use]
pub(crate) fn root_map(doc: &LoroDoc, root: Root) -> LoroMap {
    doc.get_map(root.as_str())
}

/// The `meta` register, attached when the document has none. A reader takes
/// [`meta_read`] instead.
#[must_use]
pub(crate) fn meta(doc: &LoroDoc) -> Fields<MetaKey> {
    Fields::new(root_map(doc, Root::Meta))
}

/// The `annots` dictionary, keyed by the annotation's id. Each entry is a map
/// keyed by [`AnnotKey`]. Attached when the document has none, so a writer
/// alone takes it. A reader takes [`annots_read`] instead.
#[must_use]
pub(crate) fn annots(doc: &LoroDoc) -> LoroMap {
    root_map(doc, Root::Annots)
}

/// The map root `root`, or `None` while no operation of the document reached
/// it. A reader of `meta`, `styles` or `annots` takes it, so a document
/// without the root reads as empty and gets nothing attached (`PROSE-142`).
/// The tree is no map, so `root` naming it reads `None`: its reader is
/// [`blocks_read`].
#[must_use]
pub(crate) fn root_map_read(doc: &LoroDoc, roots: &Roots, root: Root) -> Option<LoroMap> {
    (root.kind() == loro::ContainerType::Map && roots.holds(root)).then(|| root_map(doc, root))
}

/// The `annots` dictionary, or `None` while no operation of the document
/// reached it (`PROSE-142`).
#[must_use]
pub(crate) fn annots_read(doc: &LoroDoc, roots: &Roots) -> Option<LoroMap> {
    root_map_read(doc, roots, Root::Annots)
}

/// The map a stored entry holds, read as a map of the schema `K`, or `None`
/// for a value or a container of another kind.
#[must_use]
pub(crate) fn fields_of<K: ambre_core::crdt::FieldKey>(
    found: loro::ValueOrContainer,
) -> Option<Fields<K>> {
    found
        .into_container()
        .ok()
        .and_then(|container| container.into_map().ok())
        .map(Fields::new)
}

// -----------------------------------------------------------------------------
// The body key (`PROSE-088`)
// -----------------------------------------------------------------------------

/// The name of a block's body text container: the tag `t` and the tree id,
/// joined by `:`. Built from a tree id alone, so no call site spells one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BodyKey(String);

impl BodyKey {
    /// The body name of block `id`.
    #[must_use]
    pub fn of(id: &TreeID) -> Self {
        Self(format!("{BODY_TAG}{BODY_SEPARATOR}{id}"))
    }

    /// The name as the document stores it, for the call that opens the body.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The pair a body key joins, or `None` for a name that is not one.
///
/// The inverse of [`BodyKey::of`], and what makes the key a pair rather than an
/// opaque string (`PROSE-088`). A tree id renders as two decimal numbers joined
/// by `@`, so the split takes the first separator and the rest is the id.
#[must_use]
pub fn parse_body_key(key: &str) -> Option<TreeID> {
    let (tag, id) = key.split_once(BODY_SEPARATOR)?;
    if tag != BODY_TAG {
        return None;
    }
    TreeID::try_from(id).ok()
}

/// A leaf block's body text container.
///
/// One of the three functions the engine reaches the format through
/// (`features/ambre-spec-prose-engine.md section 3`). It opens the container
/// whether or not the block holds text yet. Loro mints an empty one on first
/// read, and an empty body is the state a fresh paragraph is in.
#[must_use]
pub fn get_block_text(doc: &LoroDoc, id: &TreeID) -> LoroText {
    doc.get_text(BodyKey::of(id).as_str())
}

/// The block tree.
#[must_use]
pub(crate) fn blocks(doc: &LoroDoc) -> LoroTree {
    doc.get_tree(Root::Blocks.as_str())
}

/// The sub-map a key holds, opened once and never replaced.
///
/// `LoroMap::insert_container` mints a fresh container and drops the one the key
/// held, taking every other key with it. Every nested register here is written
/// by more than one path: the page format beside the margins, one block
/// attribute beside another. So a write reaches the map that is already there,
/// and mints one only when the key is empty (`PROSE-092`).
pub(crate) fn map_at<K: FieldKey>(parent: &Fields<K>, key: K) -> Option<LoroMap> {
    let existing = parent
        .get(key)
        .and_then(|value| value.into_container().ok())
        .and_then(|container| container.into_map().ok());
    match existing {
        Some(map) => Some(map),
        None => parent
            .insert_container(key, LoroMap::new())
            .map_err(|e| {
                tracing::warn!(
                    "Prose: the register {} refused a container: {e}",
                    key.as_str()
                );
            })
            .ok(),
    }
}

/// The movable list a key holds, opened once and never replaced, for the same
/// reason as [`map_at`].
pub(crate) fn movable_list_at<K: FieldKey>(parent: &Fields<K>, key: K) -> Option<LoroMovableList> {
    let existing = parent
        .get(key)
        .and_then(|value| value.into_container().ok())
        .and_then(|container| container.into_movable_list().ok());
    match existing {
        Some(list) => Some(list),
        None => parent
            .insert_container(key, LoroMovableList::new())
            .map_err(|e| {
                tracing::warn!("Prose: the list {} refused a container: {e}", key.as_str())
            })
            .ok(),
    }
}

/// The `meta` register, or `None` while no operation of the document reached
/// it.
///
/// A reader never takes [`meta`] on a document without the register: Loro
/// would attach the root it did not find. Laying the document out writes
/// nothing to it (`PROSE-079`). `roots` answers the presence without opening
/// the root (`PROSE-142`).
///
/// The root is taken by its typed identifier, never looked up by name. Before
/// Loro picks a root by name, it builds the value of each root of that name.
/// A tree a peer nested ten thousand deep under the name `meta` overflowed the
/// stack of the Logic thread (`PROSE-143`).
#[must_use]
pub(crate) fn meta_read(doc: &LoroDoc, roots: &Roots) -> Option<Fields<MetaKey>> {
    roots.holds(Root::Meta).then(|| meta(doc))
}

/// The block tree, or `None` while no operation of the document reached it.
///
/// A reader never takes [`blocks`] on a document without the tree: Loro would
/// attach the root it did not find. Laying the document out writes nothing to
/// it (`PROSE-079`). Past the first operation, every Prose document holds its
/// tree (`PROSE-027`). A state that breaks that rule reads as no block. Its
/// frontiers, its pending operations and its encoded bytes stay as they were
/// (`PROSE-141`, `PROSE-142`). `roots` answers the presence without
/// opening the root, since Loro 1.13 reads it only by attaching the root or
/// by building its value.
///
/// The lookup by path [`meta_read`] once took is closed to the tree. Before
/// Loro picks a root by name, it builds the value of each candidate. The value
/// of a tree nests one call per level. A chain of nested blocks a peer wrote
/// thus overflowed the stack of the Logic thread. The lookup also cost the
/// size of the whole tree on every read (`PROSE-140`).
#[must_use]
pub(crate) fn blocks_read(doc: &LoroDoc, roots: &Roots) -> Option<LoroTree> {
    roots.holds(Root::Blocks).then(|| blocks(doc))
}

/// The map a key already holds, or `None` when the key is empty.
///
/// The read-only half of [`map_at`]. A reader must never mint the container it
/// went looking for: laying the document out writes nothing to it
/// (`PROSE-079`).
#[must_use]
pub(crate) fn map_read<K: FieldKey>(parent: &Fields<K>, key: K) -> Option<LoroMap> {
    parent
        .get(key)
        .and_then(|value| value.into_container().ok())
        .and_then(|container| container.into_map().ok())
}
