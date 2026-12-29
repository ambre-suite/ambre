//! The block lifecycle, the nesting guard and the two style registers
//! (`ambre-spec-prose-schema.md sections 3 and 4`).
//!
//! Every insert and every move passes the nesting table before it writes
//! (`PROSE-040`, `PROSE-095`). A converged document therefore holds only the
//! parentages section 4 declares, because no peer ever wrote another one.

use ambre_core::Validated;
use loro::{TreeID, TreeParentId};

use crate::message::CodeLang;

use crate::logic::document;
use crate::logic::document::StoredLevel;
use crate::logic::outcome::{ProseOutcome, tree_id};
use crate::message::{
    BlockId, BlockInit, BlockType, HeadingLevel, ListStyle, ParagraphStyle, StyleId, TodoMark,
};

use super::ProseState;

/// The parent a placement actually lands under.
///
/// `mov_after` addresses a sibling position, so it reparents the block under
/// that sibling's own parent. A nesting check made against the parent the
/// command named would then guard a parentage the write never uses
/// (`PROSE-040`, `PROSE-095`). This resolves the landing parent before the
/// check. A named parent the sibling contradicts is refused rather than
/// silently overridden: the caller meant one of the two.
///
/// # Errors
/// `Err(())` when the sibling is not a live block, or when the two disagree.
pub(super) fn landing_parent(
    tree: &loro::LoroTree,
    parent_id: Option<TreeID>,
    after_id: Option<TreeID>,
) -> Result<Option<TreeID>, ()> {
    let Some(after) = after_id else {
        return Ok(parent_id);
    };
    let landing = match tree.parent(after) {
        Some(TreeParentId::Node(parent)) => Some(parent),
        Some(TreeParentId::Root) => None,
        _ => return Err(()),
    };
    if parent_id.is_some() && parent_id != landing {
        return Err(());
    }
    Ok(landing)
}

impl ProseState {
    /// The type a live block carries, for a test and for the view's own reads.
    #[must_use]
    pub fn block_type_of(&self, id: &BlockId) -> Option<BlockType> {
        document::block_type_of(&document::blocks(&self.doc), &tree_id(*id))
    }

    /// The style id a live block carries, or `None` for the type's built-in.
    #[must_use]
    pub fn style_of(&self, id: &BlockId) -> Option<StyleId> {
        document::style_of(&document::blocks(&self.doc), &tree_id(*id))
    }

    /// The paragraph style a live block carries.
    #[must_use]
    pub fn paragraph_style_of(&self, id: &BlockId) -> ParagraphStyle {
        document::read_paragraph_style(&document::blocks(&self.doc), &tree_id(*id))
    }

    /// The tab stops a block carries, by position (`PROSE-150`).
    #[must_use]
    pub fn tab_stops_of(&self, id: &BlockId) -> Vec<crate::message::TabStop> {
        document::read_tab_stops(&document::blocks(&self.doc), &tree_id(*id))
    }

    /// The drop cap a block carries, `None` for none (`PROSE-172`).
    #[must_use]
    pub fn drop_cap_of(&self, id: &BlockId) -> Option<crate::message::DropCap> {
        document::read_drop_cap(&document::blocks(&self.doc), &tree_id(*id))
    }

    /// The level a live heading carries, as the document holds it.
    #[must_use]
    pub fn heading_level_of(&self, id: &BlockId) -> Option<StoredLevel> {
        let attrs = self.attrs_of(&tree_id(*id))?;
        match attrs.get(document::AttrKey::Level)?.into_value() {
            Ok(loro::LoroValue::I64(n)) => u8::try_from(n).ok().map(StoredLevel::from_stored),
            _ => None,
        }
    }

    /// The language a live code block carries.
    #[must_use]
    pub fn code_lang_of(&self, id: &BlockId) -> Option<Validated<CodeLang>> {
        Validated::<CodeLang>::parse(self.stored_lang(&tree_id(*id))?.to_string()).ok()
    }

    /// The language text a block stores as written. The empty text of a
    /// plain code block is kept, for a copy or a reading that needs it.
    pub(super) fn stored_lang(&self, id: &TreeID) -> Option<loro::LoroStringValue> {
        let attrs = self.attrs_of(id)?;
        match attrs.get(document::AttrKey::Lang)?.into_value() {
            Ok(loro::LoroValue::String(lang)) => Some(lang),
            _ => None,
        }
    }

    /// The attribute map of a live block, or `None` when the type carries none.
    fn attrs_of(&self, id: &TreeID) -> Option<document::Fields<document::AttrKey>> {
        document::attrs_read(&document::blocks(&self.doc), id)
    }

    // -- the lifecycle -----------------------------------------------------

    /// Mint one block under a parent, after a sibling.
    ///
    /// The initializer carries the attributes the type needs at creation, so no
    /// follow-up command corrects a default this handler invented.
    pub(super) fn insert_block(
        &mut self,
        parent_id: Option<TreeID>,
        after_id: Option<TreeID>,
        init: &BlockInit,
        style_id: Option<&StyleId>,
    ) -> ProseOutcome {
        let id = match self.mint_placed(parent_id, after_id, init.block_type()) {
            Ok(id) => id,
            Err(refused) => return refused,
        };
        if let Err(e) = self.write_init(&id, init) {
            return Self::err_write(e);
        }
        let tree = document::blocks(&self.doc);
        if let Some(style_id) = style_id
            && let Some(node) = document::node_of(&tree, &id)
            && let Err(e) = node.insert(document::NodeKey::Style, style_id.as_str())
        {
            return Self::err_write(e);
        }
        if style_id.is_none()
            && let Err(e) = self.tighten_in_cell(&id)
        {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }

    /// Mint one block of `block_type` under a parent, after a sibling, once
    /// the nesting table has accepted it (`PROSE-040`).
    ///
    /// The shared front half of every insert. A paragraph, a table and a table
    /// of contents all land through it, so none of them can skip the guard.
    ///
    /// # Errors
    /// The refusal to answer with, before anything is written.
    pub(super) fn mint_placed(
        &self,
        parent_id: Option<TreeID>,
        after_id: Option<TreeID>,
        block_type: BlockType,
    ) -> Result<TreeID, ProseOutcome> {
        let tree = document::blocks(&self.doc);
        if Self::names_a_band(&tree, &[parent_id, after_id]) {
            return Err(Self::err_nesting());
        }
        if let Some(parent) = parent_id
            && document::node_of(&tree, &parent).is_none()
        {
            return Err(Self::err_no_block(&parent));
        }
        if let Some(after) = after_id
            && document::node_of(&tree, &after).is_none()
        {
            return Err(Self::err_no_block(&after));
        }
        let Ok(parent_id) = landing_parent(&tree, parent_id, after_id) else {
            return Err(Self::err_nesting());
        };
        if !document::nesting_allows(&tree, parent_id, block_type) {
            return Err(Self::err_nesting());
        }
        let Some(id) = document::create_block(&self.doc, parent_id, block_type) else {
            return Err(Self::err_write(document::WriteError::Refused(
                document::RefusalCause::TreeRefusedBlock,
            )));
        };
        if let Some(after) = after_id
            && let Err(e) = tree.mov_after(id, after)
        {
            return Err(Self::err_write(e));
        }
        Ok(id)
    }

    /// Write the attributes one initializer carries.
    pub(super) fn write_init(
        &self,
        id: &TreeID,
        init: &BlockInit,
    ) -> Result<(), document::WriteError> {
        let tree = document::blocks(&self.doc);
        let Some(node) = document::node_of(&tree, id) else {
            return Err(document::WriteError::Refused(
                document::RefusalCause::BlockVanished,
            ));
        };
        let attrs =
            |key: document::AttrKey, value: loro::LoroValue| -> Result<(), document::WriteError> {
                let map = document::attrs_at(&node).ok_or(document::WriteError::Refused(
                    document::RefusalCause::AttrMapRefused,
                ))?;
                map.insert(key, value).map_err(document::WriteError::from)
            };
        match init {
            BlockInit::Heading { level } => {
                attrs(document::AttrKey::Level, i64::from(level.get()).into())
            }
            BlockInit::CodeBlock { lang } => attrs(
                document::AttrKey::Lang,
                crate::message::stored_code_lang(lang.as_ref()).into(),
            ),
            BlockInit::ListItem { style } => {
                let map = document::attrs_at(&node).ok_or(document::WriteError::Refused(
                    document::RefusalCause::AttrMapRefused,
                ))?;
                Self::write_list_style(&map, *style)
            }
            BlockInit::SectionBreak => {
                // The break stands in the tree already, so it reads as a part
                // that stores nothing: its page is the one it splits.
                let sections = self.sections();
                let part = sections.iter().find(|part| part.opened_by == Some(*id));
                let page = part.map_or_else(|| self.page_format(), |part| part.page);
                document::section::open_section(&self.doc, &node, page, self.tight_space())
            }
            // The three remaining types carry no attribute, so they carry no
            // attribute map either (`PROSE-096`).
            BlockInit::Paragraph | BlockInit::HRule | BlockInit::PageBreak => Ok(()),
        }
    }

    /// Mint one block of a type no `BlockInit` carries yet, for a test that
    /// binds the format rather than a gesture.
    ///
    /// It passes the same nesting guard every command does, so a test cannot
    /// build a shape section 4 refuses. Test-only: the gestures that create a
    /// table and a list item land with their own Story
    /// (`ambre-roadmap.md` E5).
    #[cfg(test)]
    pub(crate) fn insert_for_test(
        &mut self,
        parent_id: Option<BlockId>,
        block_type: BlockType,
    ) -> Option<BlockId> {
        let parent = parent_id.map(tree_id);
        if !document::nesting_allows(&document::blocks(&self.doc), parent, block_type) {
            return None;
        }
        let id = document::create_block(&self.doc, parent, block_type)?;
        self.doc.commit();
        Some(crate::logic::outcome::block_id(id))
    }

    /// Delete one block, and the subtree under it.
    ///
    /// A deletion that empties the tree is re-grown by the commit path from the
    /// tombstone every peer picks alike (`PROSE-027`, `PROSE-094`).
    pub(super) fn delete_block(&mut self, id: &TreeID) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        if document::node_of(&tree, id).is_none() {
            return Self::err_no_block(id);
        }
        if Self::names_a_band(&tree, &[Some(*id)]) {
            return Self::err_nesting();
        }
        if let Err(e) = document::hide_block(&self.doc, &tree, id) {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }

    /// Move one block to another parent, after a sibling, or first when no
    /// sibling is named (`PROSE-178`). A block named as its own sibling stays
    /// where it is (`PROSE-179`).
    ///
    /// The block keeps its identity, so every reference to it still resolves:
    /// a comment anchor, a cross reference target, a band's block id
    /// (`PROSE-085`, `PROSE-086`).
    pub(super) fn move_block(
        &mut self,
        id: &TreeID,
        new_parent: Option<TreeID>,
        after_id: Option<TreeID>,
    ) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        let Some(block_type) = document::block_type_of(&tree, id) else {
            return Self::err_no_block(id);
        };
        if Self::names_a_band(&tree, &[Some(*id), new_parent, after_id]) {
            return Self::err_nesting();
        }
        if let Some(parent) = new_parent
            && document::node_of(&tree, &parent).is_none()
        {
            return Self::err_no_block(&parent);
        }
        if let Some(after) = after_id
            && document::node_of(&tree, &after).is_none()
        {
            return Self::err_no_block(&after);
        }
        // The sibling position decides the parent, so both guards below are
        // made against the parent the block actually lands under.
        let Ok(new_parent) = landing_parent(&tree, new_parent, after_id) else {
            return Self::err_nesting();
        };
        if let Some(parent) = new_parent {
            // A block moved under itself or under its own descendant leaves the
            // tree for a cycle, and no parentage of section 4 describes that.
            if parent == *id || document::is_ancestor_of(&tree, id, &parent) {
                return Self::err_nesting();
            }
        }
        if !document::nesting_allows(&tree, new_parent, block_type) {
            return Self::err_nesting();
        }
        let moved = match after_id {
            Some(after) if after == *id => Ok(()),
            Some(after) => tree.mov_after(*id, after),
            None => tree.mov_to(*id, TreeParentId::from(new_parent), 0),
        };
        if let Err(e) = moved {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }

    // -- the two style registers -------------------------------------------

    /// Set a heading's level, or take it away and leave a paragraph
    /// (`PROSE-FEAT-092`).
    ///
    /// The level is one of the six the format declares, so no command writes
    /// one outside them (`PROSE-FEAT-094`). An import is the other way
    /// in, and what it carries is left as it came (`PROSE-FEAT-091`). A
    /// paragraph and a heading are the two sides of this gesture. Any other
    /// block type is refused, as a code language on a paragraph is.
    pub(super) fn set_heading_level(
        &mut self,
        id: &TreeID,
        level: Option<HeadingLevel>,
    ) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        let was = document::block_type_of(&tree, id);
        if !matches!(was, Some(BlockType::Heading | BlockType::Paragraph)) {
            return Self::err_no_block(id);
        }
        let Some(level) = level else {
            return self.unmake_heading(id);
        };
        let sheet = self.sheet();
        let space = self.space_before_change(id, &sheet);
        if was == Some(BlockType::Paragraph) {
            let parent = match tree.parent(*id) {
                Some(TreeParentId::Node(parent)) => Some(parent),
                Some(TreeParentId::Root) => None,
                _ => return Self::err_no_block(id),
            };
            if !document::nesting_allows(&tree, parent, BlockType::Heading) {
                return Self::err_nesting();
            }
            if let Some(node) = document::node_of(&tree, id)
                && let Err(e) = node.insert(
                    document::NodeKey::Type,
                    i64::from(BlockType::Heading.code()),
                )
            {
                return Self::err_write(e);
            }
        }
        // The level decides the style of a heading, so it lands first.
        let level = i64::from(level.get()).into();
        if let Err(e) = self
            .write_attr_only(id, document::AttrKey::Level, level)
            .and_then(|()| self.settle_space(id, &sheet, space))
        {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }

    /// Turn a heading back into a paragraph, keeping its text and its place.
    ///
    /// The level attribute goes with the type. A paragraph carries no `a` map
    /// at all, and absence is the value (`PROSE-096`). A block that is already
    /// a paragraph is left as it is.
    fn unmake_heading(&mut self, id: &TreeID) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        let Some(node) = document::node_of(&tree, id) else {
            return Self::err_no_block(id);
        };
        if document::block_type_of(&tree, id) == Some(BlockType::Paragraph) {
            return self.commit_with(Vec::new());
        }
        let sheet = self.sheet();
        let space = self.space_before_change(id, &sheet);
        if let Err(e) = node.insert(
            document::NodeKey::Type,
            i64::from(BlockType::Paragraph.code()),
        ) {
            return Self::err_write(e);
        }
        if let Err(e) = node.delete(document::NodeKey::Attrs) {
            return Self::err_write(e);
        }
        // The space of a heading goes back to the space of a body paragraph
        // (`PROSE-UI-394`).
        if let Err(e) = self.settle_space(id, &sheet, space) {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }

    /// Set a code block's language. An empty value reads as plain.
    pub(super) fn set_code_lang(
        &mut self,
        id: &TreeID,
        lang: Option<&ambre_core::Validated<crate::message::CodeLang>>,
    ) -> ProseOutcome {
        if document::block_type_of(&document::blocks(&self.doc), id) != Some(BlockType::CodeBlock) {
            return Self::err_no_block(id);
        }
        let stored = crate::message::stored_code_lang(lang);
        self.write_attr(id, document::AttrKey::Lang, stored.into())
    }

    /// Write one attribute of a live block.
    fn write_attr(
        &mut self,
        id: &TreeID,
        key: document::AttrKey,
        value: loro::LoroValue,
    ) -> ProseOutcome {
        if document::node_of(&document::blocks(&self.doc), id).is_none() {
            return Self::err_no_block(id);
        }
        match self.write_attr_only(id, key, value) {
            Ok(()) => self.commit_with(Vec::new()),
            Err(e) => Self::err_write(e),
        }
    }

    /// The write of [`Self::write_attr`], for a caller that writes more in
    /// the same commit.
    fn write_attr_only(
        &self,
        id: &TreeID,
        key: document::AttrKey,
        value: loro::LoroValue,
    ) -> Result<(), document::WriteError> {
        let attrs = document::node_of(&document::blocks(&self.doc), id)
            .and_then(|node| document::attrs_at(&node))
            .ok_or(document::WriteError::Refused(
                document::RefusalCause::AttrMapRefused,
            ))?;
        attrs.insert(key, value).map_err(document::WriteError::from)
    }

    /// Write the paragraph properties the command named, and no other key.
    ///
    /// The command is coarse and the storage is one key per property, so two
    /// peers changing two properties lose neither (`PROSE-030`, `PROSE-092`).
    pub(super) fn set_paragraph_style(
        &mut self,
        id: &TreeID,
        style: &ParagraphStyle,
    ) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        let Some(node) = document::node_of(&tree, id) else {
            return Self::err_no_block(id);
        };
        // Only the properties whose value differs are written, so a write that
        // changes nothing exports no delta (`PROSE-FEAT-025`, `PROSE-047`).
        let stored = document::read_paragraph_style(&tree, id);
        let changed = document::changed_paragraph_style(&stored, style);
        if changed.is_empty() {
            return ProseOutcome::nothing();
        }
        if let Err(e) = document::write_paragraph_style(&node, &changed) {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }

    /// Remove the stop at `from` and set `to`, in one commit and one undo
    /// step (`PROSE-UI-373`). A write that changes nothing exports no delta.
    pub(super) fn set_tab_stop(
        &mut self,
        id: &TreeID,
        from: Option<ambre_core::PrintLength<ambre_core::Pt>>,
        to: Option<crate::message::TabStop>,
    ) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        let Some(node) = document::node_of(&tree, id) else {
            return Self::err_no_block(id);
        };
        let held = document::read_tab_stops(&tree, id);
        let holds = |at: ambre_core::PrintLength<ambre_core::Pt>| {
            held.iter()
                .any(|stop| stop.key() == crate::message::TabStop::key_of(at))
        };
        let removes = from.filter(|&at| holds(at));
        let places = to.filter(|stop| !held.contains(stop));
        if removes.is_none() && places.is_none() {
            return ProseOutcome::nothing();
        }
        if let Err(e) = document::write_tab_stop(&node, removes, places) {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }

    /// Copy a block's style id and its nine paragraph keys onto another block.
    ///
    /// The split reads it, because the new paragraph carries the source's type
    /// and paragraph style (`PROSE-038`). A heading carries its level too, or
    /// the copy would leave a heading with no level at all.
    /// Write the paragraph style of `source` on `target`, and nothing else:
    /// its spacing, its side indents, its alignment (`PROSE-UI-303`). The
    /// first-line indent stays the file's: a file that names none lands with
    /// none, whatever the empty paragraph held (`PROSE-UI-353`).
    pub(super) fn carry_paragraph_style(
        &self,
        source: &TreeID,
        target: &TreeID,
    ) -> Result<(), document::WriteError> {
        let tree = document::blocks(&self.doc);
        let Some(target_node) = document::node_of(&tree, target) else {
            return Err(document::WriteError::Refused(
                document::RefusalCause::NewBlockVanished,
            ));
        };
        let carried = ParagraphStyle {
            indent_first: None,
            ..document::read_paragraph_style(&tree, source)
        };
        document::write_paragraph_style(&target_node, &carried)
    }

    pub(super) fn carry_style(
        &self,
        source: &TreeID,
        target: &TreeID,
    ) -> Result<(), document::WriteError> {
        let tree = document::blocks(&self.doc);
        let Some(target_node) = document::node_of(&tree, target) else {
            return Err(document::WriteError::Refused(
                document::RefusalCause::NewBlockVanished,
            ));
        };
        if let Some(style_id) = document::style_of(&tree, source) {
            target_node.insert(document::NodeKey::Style, style_id.as_str())?;
        }
        document::write_paragraph_style(
            &target_node,
            &document::read_paragraph_style(&tree, source),
        )?;
        // The second half of a split keeps the stops of the first
        // (`PROSE-FEAT-355`).
        for stop in document::read_tab_stops(&tree, source) {
            document::write_tab_stop(&target_node, None, Some(stop))?;
        }
        // The attributes the split must carry: the level of a heading, the
        // language of a code block and the marker of a list item.
        let level = self.heading_level_of(&crate::logic::outcome::block_id(*source));
        let lang = self.stored_lang(source);
        // An item whose style numbers it stores no marker of its own. The
        // copy of the style above is then enough.
        let marker = document::sheet::has_own_list_kind(&tree, source)
            .then(|| document::list_style_of(&tree, source))
            .flatten();
        if level.is_some() || lang.is_some() || marker.is_some() {
            let attrs = document::attrs_at(&target_node).ok_or(document::WriteError::Refused(
                document::RefusalCause::AttrMapRefused,
            ))?;
            if let Some(level) = level {
                attrs.insert(document::AttrKey::Level, i64::from(level.get()))?;
            }
            if let Some(lang) = lang {
                attrs.insert(document::AttrKey::Lang, lang.as_str())?;
            }
            match marker {
                // What the new item names is still to do (`PROSE-FEAT-488`).
                Some(ListStyle::Todo(_)) => {
                    Self::write_list_style(&attrs, ListStyle::Todo(TodoMark::Open))?;
                }
                Some(style) => Self::write_list_style(&attrs, style)?,
                None => {}
            }
        }
        Ok(())
    }

    /// The parentage of a live block, for a test and for the view's outline.
    #[must_use]
    pub fn parent_of(&self, id: &BlockId) -> Option<BlockId> {
        match document::blocks(&self.doc).parent(tree_id(*id)) {
            Some(TreeParentId::Node(parent)) => Some(crate::logic::outcome::block_id(parent)),
            _ => None,
        }
    }

    /// The live children of a block, in document order, for a test and for the
    /// view's own reads.
    #[must_use]
    pub fn child_blocks(&self, parent: &BlockId) -> Vec<BlockId> {
        document::children_of(&document::blocks(&self.doc), Some(tree_id(*parent)))
            .into_iter()
            .map(crate::logic::outcome::block_id)
            .collect()
    }

    /// Whether every live parentage is one section 4 declares (`PROSE-095`).
    ///
    /// A read, not a guard: the guard is the check each write already made.
    /// A test quantifies over it after a merge, where no single write can.
    #[must_use]
    pub fn parentages_are_declared(&self) -> bool {
        let tree = document::blocks(&self.doc);
        self.document_order().into_iter().all(|id| {
            let Some(block_type) = document::block_type_of(&tree, &id) else {
                return false;
            };
            match tree.parent(id) {
                Some(TreeParentId::Node(parent)) => {
                    document::block_type_of(&tree, &parent).is_some_and(|p| p.accepts(block_type))
                }
                Some(TreeParentId::Root) => block_type.accepted_at_root(),
                _ => false,
            }
        })
    }
}

/// The unit tests of the `blocks` module.
#[cfg(test)]
#[path = "blocks_tests.rs"]
mod tests;
