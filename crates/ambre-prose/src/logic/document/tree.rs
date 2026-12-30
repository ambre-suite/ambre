//! The block tree: the reads of one block, and the order and the nesting of
//! the blocks. It also builds a fresh document and each new block.

use super::band::is_aside;
use super::containers::{
    BodyKey, annots, blocks, get_block_text, map_at, map_read, meta, root_map,
};
use super::error::WriteError;
use super::keys::{AttrKey, DefaultsKey, MetaKey, NodeKey, PageKey, Root};
use super::page::{
    A4_HEIGHT, A4_WIDTH, DEFAULT_MARGIN, DocDefaults, Orientation, write_page_format,
};
use super::values::{read_bool, read_i64, read_string};
use super::{Fields, StoredLevel};
use crate::message::{BlockType, HeadingLevel, ListStyle, OrderedStyle, StyleId, TocNumbering};
use ambre_core::crdt::CrdtName;
use loro::{LoroDoc, LoroTree, TreeID, TreeParentId};

// -----------------------------------------------------------------------------
// Block reads
// -----------------------------------------------------------------------------

/// A live block's node map, or `None` when the id names no live block.
///
/// A tombstoned block answers `None`. It is gone as far as every command is
/// concerned, and no path of this module reaches one.
#[must_use]
pub(crate) fn node_of(tree: &LoroTree, id: &TreeID) -> Option<Fields<NodeKey>> {
    if tree.is_node_deleted(id).unwrap_or(true) || is_hidden(tree, id) {
        return None;
    }
    tree.get_meta(*id).ok().map(Fields::new)
}

/// Whether the block, or a block on its parent chain, carries the hiding
/// marker (`PROSE-119`).
///
/// A peer chooses the depth of the tree, and a command reads blocks by a bare
/// id many times. So an index keeps the answers of one state of the document.
/// A climb stops at the first block it knew, and records each block it
/// passed. Each block is climbed once per state (`PROSE-158`, audit `W455`).
#[must_use]
pub(crate) fn is_hidden(tree: &LoroTree, id: &TreeID) -> bool {
    use loro::ContainerTrait;
    let Some(doc) = tree.doc() else {
        return HiddenIndex::default().resolve(tree, id);
    };
    let state = IndexState {
        tree: tree.id(),
        peer: doc.peer_id(),
        frontiers: doc.state_frontiers(),
        pending: doc.get_pending_txn_len(),
    };
    HIDDEN.with(|index| {
        let mut index = index.borrow_mut();
        if index.state.as_ref() != Some(&state) {
            *index = HiddenIndex {
                state: Some(state),
                hidden: ambre_core::hash::HashMap::default(),
            };
        }
        index.resolve(tree, id)
    })
}

/// The state of a document an index holds the answers of. Each write moves
/// the frontiers or grows the pending transaction, so an index of an older
/// state is never read.
#[derive(Debug, PartialEq, Eq)]
struct IndexState {
    /// The tree the answers are of.
    tree: loro::ContainerID,
    /// The session that holds the document.
    peer: loro::PeerID,
    /// The committed state.
    frontiers: loro::Frontiers,
    /// The operations written since the last commit.
    pending: usize,
}

/// Whether each block climbed so far is hidden, for one state of a document.
#[derive(Debug, Default)]
struct HiddenIndex {
    /// The state the answers are of.
    state: Option<IndexState>,
    /// The answer of each block climbed.
    hidden: ambre_core::hash::HashMap<TreeID, bool>,
}

impl HiddenIndex {
    /// Climbs from `id` until a block of a known answer, a block that carries
    /// the marker, or a root. Records each block it passed.
    fn resolve(&mut self, tree: &LoroTree, id: &TreeID) -> bool {
        let mut passed = Vec::new();
        let mut current = *id;
        let answer = loop {
            if let Some(&known) = self.hidden.get(&current) {
                break known;
            }
            passed.push(current);
            if carries_hiding(tree, &current) {
                break true;
            }
            match tree.parent(current) {
                Some(TreeParentId::Node(parent)) => current = parent,
                _ => break false,
            }
        };
        self.hidden
            .extend(passed.into_iter().map(|block| (block, answer)));
        answer
    }
}

thread_local! {
    /// The index of the last state of a document read on this thread.
    static HIDDEN: std::cell::RefCell<HiddenIndex> = std::cell::RefCell::default();
}

/// A block that a walk reached from a root through live blocks that carry no
/// hiding marker. So the block is live and not hidden, and a read of its fields
/// needs no climb of its parents (`PROSE-140`, audit `W455`).
///
/// Only [`live_roots`], [`live_children`] and [`live_flow`] make one. A walk
/// that only reads holds the proof for its whole length. A write to the tree
/// can hide or remove the block, so a `Live` is never kept past the read that
/// made it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Live(TreeID);

impl Live {
    /// The id of the block.
    #[must_use]
    pub(crate) fn id(self) -> TreeID {
        self.0
    }
}

/// A reference to a block that a read accepts. A bare [`TreeID`] is checked
/// against the tree. A `Live` block was checked by its walk.
pub trait BlockRef: sealed::Sealed {}

impl BlockRef for TreeID {}
impl BlockRef for Live {}
impl<B: BlockRef> BlockRef for &B {}

/// The methods of [`BlockRef`], closed to the crate.
mod sealed {
    use loro::TreeID;

    use super::Live;

    /// What a reference proves of its block.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Proof {
        /// Nothing: a read checks the block against the tree.
        Unchecked,
        /// A walk of live blocks reached it, so it is live and not hidden.
        Walked,
    }

    /// The id a reference names, and what it proves of it.
    pub trait Sealed {
        /// The id of the block.
        fn block_id(&self) -> TreeID;
        /// What the reference proves of the block.
        fn proof(&self) -> Proof;
    }

    impl Sealed for TreeID {
        fn block_id(&self) -> TreeID {
            *self
        }
        fn proof(&self) -> Proof {
            Proof::Unchecked
        }
    }

    impl Sealed for Live {
        fn block_id(&self) -> TreeID {
            self.id()
        }
        fn proof(&self) -> Proof {
            Proof::Walked
        }
    }

    impl<B: Sealed> Sealed for &B {
        fn block_id(&self) -> TreeID {
            (**self).block_id()
        }
        fn proof(&self) -> Proof {
            (**self).proof()
        }
    }
}

/// The id of the block a reference names.
#[must_use]
pub(crate) fn block_id(block: &impl BlockRef) -> TreeID {
    sealed::Sealed::block_id(block)
}

/// The block `id` as a [`Live`] block, or `None` when it is deleted or
/// hidden. The check climbs the parents once, and a walk from the block then
/// reads each block below it in one lookup.
#[must_use]
pub(crate) fn live(tree: &LoroTree, id: &TreeID) -> Option<Live> {
    node_of(tree, id).map(|_| Live(*id))
}

/// The fields of a block, read as its reference allows. A bare id takes the
/// full check of [`node_of`], as long as the nesting is deep. A [`Live`]
/// block takes one lookup: the walk that made it already checked it.
pub(super) fn block_fields(tree: &LoroTree, id: &impl BlockRef) -> Option<Fields<NodeKey>> {
    let block = block_id(id);
    match sealed::Sealed::proof(id) {
        sealed::Proof::Unchecked => node_of(tree, &block),
        sealed::Proof::Walked => tree.get_meta(block).ok().map(Fields::new),
    }
}

/// Whether the block itself carries the hiding marker.
pub(crate) fn carries_hiding(tree: &LoroTree, id: &TreeID) -> bool {
    #[cfg(test)]
    CHECKS.with(|checks| checks.set(checks.get() + 1));
    tree.get_meta(*id)
        .is_ok_and(|node| Fields::new(node).contains(NodeKey::Hidden))
}

/// Hide a block and the subtree under it, in place of removing it
/// (`PROSE-118`). The marker names the session that hid it, the one peer whose
/// undo can bring it back.
///
/// # Errors
/// The CRDT engine's refusal.
pub(crate) fn hide_block(doc: &LoroDoc, tree: &LoroTree, id: &TreeID) -> Result<(), WriteError> {
    let node = Fields::new(tree.get_meta(*id)?);
    node.insert(NodeKey::Hidden, doc.peer_id().to_string())?;
    Ok(())
}

/// The identity `block` was written in the place of (`PROSE-201`).
#[must_use]
pub(crate) fn replaced(tree: &LoroTree, block: TreeID) -> Option<TreeID> {
    ambre_crdt::rewind::replaced(tree, block, NodeKey::Replaces.as_str())
}

/// The marker an undo of a block's creation hides the block under: the same
/// one a deletion writes, naming the session that hid it (`PROSE-134`). The
/// node keeps its identity, so the redo shows the same block, its body still
/// keyed by it.
#[must_use]
pub(crate) fn hiding() -> ambre_crdt::history::Hide {
    ambre_crdt::history::Hide {
        key: loro::InternalString::from(NodeKey::Hidden.as_str()),
        value: |doc| loro::LoroValue::from(doc.peer_id().to_string()),
        body: |id| {
            Some(loro::ContainerID::new_root(
                BodyKey::of(&id).as_str(),
                loro::ContainerType::Text,
            ))
        },
    }
}

/// The type a live block carries, or `None` when the id names no live block or
/// the discriminant is one this build does not know.
#[must_use]
pub fn block_type_of(tree: &LoroTree, id: &impl BlockRef) -> Option<BlockType> {
    let node = block_fields(tree, id)?;
    let code = u8::try_from(read_i64(&node, NodeKey::Type)?).ok()?;
    BlockType::from_code(code)
}

/// The level a live heading carries, exactly as the document holds it
/// ([`StoredLevel`]). `None` for a block that is not a live heading, or whose
/// level is missing or does not fit a byte.
#[must_use]
pub(crate) fn heading_level_of(tree: &LoroTree, id: &impl BlockRef) -> Option<StoredLevel> {
    if block_type_of(tree, id) != Some(BlockType::Heading) {
        return None;
    }
    let attrs = attrs_read(tree, id)?;
    u8::try_from(read_i64(&attrs, AttrKey::Level)?)
        .ok()
        .map(StoredLevel::from_stored)
}

/// The language a live code block carries. `None` for any other block, and for
/// a plain one.
#[must_use]
pub(crate) fn code_lang_of(
    tree: &LoroTree,
    id: &impl BlockRef,
) -> Option<ambre_core::Validated<crate::message::CodeLang>> {
    if block_type_of(tree, id) != Some(BlockType::CodeBlock) {
        return None;
    }
    match attrs_read(tree, id)?.get(AttrKey::Lang)?.into_value() {
        Ok(loro::LoroValue::String(tag)) => ambre_core::Validated::parse(tag.to_string()).ok(),
        _ => None,
    }
}

/// The marker a live list item carries.
///
/// A block that is no live list item answers `None`. So does one whose marker
/// is missing or unreadable.
///
/// A block this build reads no marker on breaks a numbering run, the way a
/// paragraph does (`PROSE-FEAT-026`). An unknown marker is not a run to join.
#[must_use]
pub(crate) fn list_style_of(tree: &LoroTree, id: &TreeID) -> Option<ListStyle> {
    if block_type_of(tree, id) != Some(BlockType::ListItem) {
        return None;
    }
    let attrs = attrs_read(tree, id)?;
    match u8::try_from(read_i64(&attrs, AttrKey::Marker)?).ok()? {
        0 => Some(ListStyle::Bullet),
        1 => {
            let code = u8::try_from(read_i64(&attrs, AttrKey::Spelling)?).ok()?;
            OrderedStyle::from_code(code).map(ListStyle::Ordered)
        }
        2 => Some(ListStyle::Todo(crate::message::TodoMark::done_if(
            read_bool(&attrs, AttrKey::Ticked)?,
        ))),
        _ => None,
    }
}

/// A live block's attribute map, or `None` when it carries none. Read-only: it
/// never mints the map it looked for (`PROSE-079`).
#[must_use]
pub(crate) fn attrs_read(tree: &LoroTree, id: &impl BlockRef) -> Option<Fields<AttrKey>> {
    map_read(&block_fields(tree, id)?, NodeKey::Attrs).map(Fields::new)
}

/// A block's attribute map, minted when the node holds none, for the same
/// reason as [`map_at`].
pub(crate) fn attrs_at(node: &Fields<NodeKey>) -> Option<Fields<AttrKey>> {
    map_at(node, NodeKey::Attrs).map(Fields::new)
}

/// The two settings a live table of contents carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TocSettings {
    /// The deepest level it lists.
    pub max_level: HeadingLevel,
    /// Whether it numbers its entries.
    pub numbered: TocNumbering,
}

/// The settings of a live table of contents.
///
/// A missing or unreadable depth reads as six and a missing switch as off, so
/// a block an older client wrote still lists something. A stored depth
/// outside one to six reads as the nearer end: it would list nothing or
/// everything (`PROSE-FEAT-292`).
#[must_use]
pub(crate) fn toc_settings(tree: &LoroTree, id: &TreeID) -> Option<TocSettings> {
    if block_type_of(tree, id) != Some(BlockType::Toc) {
        return None;
    }
    let attrs = attrs_read(tree, id);
    let max_level = attrs
        .as_ref()
        .and_then(|a| read_i64(a, AttrKey::MaxLevel))
        .and_then(|n| u8::try_from(n).ok())
        .map_or(HeadingLevel::MAX, HeadingLevel::clamp);
    let numbered = TocNumbering::numbered_if(
        attrs
            .as_ref()
            .and_then(|a| read_bool(a, AttrKey::Numbered))
            .unwrap_or(false),
    );
    Some(TocSettings {
        max_level,
        numbered,
    })
}

/// The style id a block carries, or `None` when it carries none. An absent key
/// means the block type's own built-in style (`PROSE-096`).
#[must_use]
pub fn style_of(tree: &LoroTree, id: &impl BlockRef) -> Option<StyleId> {
    let node = block_fields(tree, id)?;
    read_string(&node, NodeKey::Style).map(StyleId::new)
}

/// The live children of a parent, or of the root when `parent` is `None`.
#[must_use]
pub(crate) fn children_of(tree: &LoroTree, parent: Option<TreeID>) -> Vec<TreeID> {
    let parent: TreeParentId = parent.into();
    let mut children = tree.children(parent).unwrap_or_default();
    // A hidden block reads as gone (`PROSE-119`).
    children.retain(|id| !carries_hiding(tree, id));
    children
}

/// The live children of a live parent, or of the root when `parent` is
/// `None`. The children of a live block are live, so a child that carries no
/// hiding marker is a [`Live`] block.
#[must_use]
pub(crate) fn live_children(tree: &LoroTree, parent: Option<Live>) -> Vec<Live> {
    children_of(tree, parent.map(Live::id))
        .into_iter()
        .map(Live)
        .collect()
}

/// The roots of [`roots`], each as a [`Live`] block.
#[must_use]
pub(crate) fn live_roots(tree: &LoroTree) -> Vec<Live> {
    roots(tree).into_iter().map(Live).collect()
}

/// The roots of the body of `doc`, none for a document that holds no block.
/// The walk reads every root block, so a layout takes it once.
#[must_use]
pub(crate) fn live_body(doc: &LoroDoc, roots: &crate::logic::Roots) -> Vec<Live> {
    super::blocks_read(doc, roots)
        .map(|tree| live_roots(&tree))
        .unwrap_or_default()
}

/// The live root blocks of the body tree.
#[must_use]
pub(crate) fn roots(tree: &LoroTree) -> Vec<TreeID> {
    let mut roots = children_of(tree, None);
    // A band or a note is a root and no part of the flow (`PROSE-006`,
    // `PROSE-FEAT-305`).
    roots.retain(|id| !is_aside(tree, id));
    roots
}

/// The block of the body that holds `id`, itself included.
pub(crate) fn body_root(tree: &LoroTree, mut id: TreeID) -> Option<TreeID> {
    loop {
        match tree.parent(id)? {
            TreeParentId::Root => return Some(id),
            TreeParentId::Node(parent) => id = parent,
            _ => return None,
        }
    }
}

/// The root blocks a peer grew for want of any, still empty and still childless,
/// sorted by `TreeID` (`PROSE-094`).
///
/// The merge keeps the first of them and drops the rest. Every peer reads that
/// alike, because the marker and the order are both in the document.
#[must_use]
pub(crate) fn grown_empty_roots(doc: &LoroDoc, tree: &LoroTree) -> Vec<TreeID> {
    grown_empty(doc, tree, roots(tree))
}

/// Out of `blocks`, those a peer grew for want of any, still empty and still
/// childless, sorted by `TreeID`.
#[must_use]
pub(crate) fn grown_empty(doc: &LoroDoc, tree: &LoroTree, blocks: Vec<TreeID>) -> Vec<TreeID> {
    let mut ids: Vec<TreeID> = blocks
        .into_iter()
        .filter(|id| {
            node_of(tree, id).is_some_and(|node| read_bool(&node, NodeKey::Regrown) == Some(true))
        })
        .filter(|id| get_block_text(doc, id).is_empty())
        .filter(|id| children_of(tree, Some(*id)).is_empty())
        .collect();
    ids.sort_unstable();
    ids
}

/// Whether `ancestor` sits on the parent chain of `id`, or is `id` itself.
///
/// A move reads it to refuse a block moved under its own descendant. Such a
/// move takes the subtree out of the tree and into a cycle.
#[must_use]
pub(crate) fn is_ancestor_of(tree: &LoroTree, ancestor: &TreeID, id: &TreeID) -> bool {
    let mut current = *id;
    loop {
        if current == *ancestor {
            return true;
        }
        match tree.parent(current) {
            Some(TreeParentId::Node(parent)) => current = parent,
            _ => return false,
        }
    }
}

/// Whether a block of `child` type may sit under `parent`, per the nesting
/// table of `ambre-spec-prose-schema.md section 4` (`PROSE-095`).
///
/// A parent that names no live block refuses every child, and so does one whose
/// discriminant this build does not know. An unknown shape is not one to write
/// into.
#[must_use]
pub(crate) fn nesting_allows(tree: &LoroTree, parent: Option<TreeID>, child: BlockType) -> bool {
    match parent {
        None => child.accepted_at_root(),
        Some(parent) => block_type_of(tree, &parent).is_some_and(|p| p.accepts(child)),
    }
}

// -----------------------------------------------------------------------------
// Construction
// -----------------------------------------------------------------------------

/// Seed a fresh document: the registers every reader expects, and the one root
/// paragraph the tree is never without (`PROSE-027`).
///
/// The caller commits. Everything written here is scaffolding, so it rides the
/// commit that precedes any user edit and no document ever persists without it.
///
/// Returns the root paragraph, or `None` when the CRDT engine refused the
/// scaffolding. A caller that meets `None` holds a document it must not open.
pub(crate) fn seed(doc: &LoroDoc) -> Option<TreeID> {
    let meta = meta(doc);
    meta.insert(MetaKey::Pageless, false).ok()?;
    if !write_page_format(doc, Orientation::Portrait, A4_WIDTH, A4_HEIGHT) {
        return None;
    }
    let page = Fields::new(map_at(&meta, MetaKey::Page)?);
    for key in [
        PageKey::MarginTopMm,
        PageKey::MarginBottomMm,
        PageKey::MarginLeftMm,
        PageKey::MarginRightMm,
    ] {
        page.insert(key, f64::from(DEFAULT_MARGIN.get())).ok()?;
    }
    let defaults = Fields::new(map_at(&meta, MetaKey::Defaults)?);
    let text = DocDefaults::default();
    defaults
        .insert(DefaultsKey::FontFamily, text.font_family.label())
        .ok()?;
    defaults
        .insert(DefaultsKey::FontSizePt, f64::from(text.font_size.points()))
        .ok()?;
    defaults
        .insert(DefaultsKey::LineHeight, f64::from(text.line_height.get()))
        .ok()?;
    // The two registers no seeded key belongs to are opened all the same, so
    // every peer addresses one container rather than minting a rival one.
    let _ = root_map(doc, Root::Styles);
    let _ = annots(doc);
    grow_root(doc)
}

/// Grow one root paragraph, marked as grown (`PROSE-094`).
///
/// Called when the tree holds no root at all: at construction, and after a
/// deletion that emptied it.
pub(crate) fn grow_root(doc: &LoroDoc) -> Option<TreeID> {
    grow(doc, None)
}

/// Grow one paragraph in `parent`, marked as grown: the root, or a cell that
/// holds none (`PROSE-FEAT-490`).
pub(crate) fn grow(doc: &LoroDoc, parent: Option<TreeID>) -> Option<TreeID> {
    let id = create_block(doc, parent, BlockType::Paragraph)?;
    let tree = blocks(doc);
    node_of(&tree, &id)?.insert(NodeKey::Regrown, true).ok()?;
    Some(id)
}

/// Mint one block of `block_type` under `parent`, and write the two keys every
/// block carries.
///
/// The caller has already checked the nesting rule; this writes. A block with a
/// body opens its text container here, so the body exists before the first
/// keystroke reaches it.
pub(crate) fn create_block(
    doc: &LoroDoc,
    parent: Option<TreeID>,
    block_type: BlockType,
) -> Option<TreeID> {
    let tree = blocks(doc);
    let parent: TreeParentId = parent.into();
    let id = tree
        .create(parent)
        .map_err(|e| tracing::warn!("Prose: the tree refused a block: {e}"))
        .ok()?;
    let node = Fields::new(tree.get_meta(id).ok()?);
    node.insert(NodeKey::Type, i64::from(block_type.code()))
        .ok()?;
    if block_type.has_body() {
        // Opening the body attaches the container to the document, so a peer
        // that receives the block receives an empty body with it.
        let _ = get_block_text(doc, &id);
    }
    Some(id)
}

#[cfg(test)]
thread_local! {
    /// The markers checked on this thread, for the test of the index.
    static CHECKS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "tree_tests.rs"]
mod tests;
