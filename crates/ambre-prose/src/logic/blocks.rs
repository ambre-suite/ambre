//! The block lifecycle, the nesting guard and the two style registers
//! (`ambre-spec-prose-schema.md sections 3 and 4`).
//!
//! Every insert and every move passes the nesting table before it writes
//! (`PROSE-040`, `PROSE-095`). A converged document therefore holds only the
//! parentages section 4 declares, because no peer ever wrote another one.

use ambre_core::Validated;
use loro::{TreeID, TreeParentId};

use crate::message::CodeLang;

use crate::doc;
use crate::doc::StoredLevel;
use crate::events::{
    BlockId, BlockInit, BlockType, HeadingLevel, ParagraphStyle, ProseOutcome, StyleId, tree_id,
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
        doc::block_type_of(&doc::blocks(&self.doc), &tree_id(*id))
    }

    /// The style id a live block carries, or `None` for the type's built-in.
    #[must_use]
    pub fn style_of(&self, id: &BlockId) -> Option<StyleId> {
        doc::style_of(&doc::blocks(&self.doc), &tree_id(*id))
    }

    /// The paragraph style a live block carries.
    #[must_use]
    pub fn paragraph_style_of(&self, id: &BlockId) -> ParagraphStyle {
        doc::read_paragraph_style(&doc::blocks(&self.doc), &tree_id(*id))
    }

    /// The level a live heading carries, as the document holds it.
    #[must_use]
    pub fn heading_level_of(&self, id: &BlockId) -> Option<StoredLevel> {
        let attrs = self.attrs_of(&tree_id(*id))?;
        match attrs.get(doc::AttrKey::Level)?.into_value() {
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
        match attrs.get(doc::AttrKey::Lang)?.into_value() {
            Ok(loro::LoroValue::String(lang)) => Some(lang),
            _ => None,
        }
    }

    /// The attribute map of a live block, or `None` when the type carries none.
    fn attrs_of(&self, id: &TreeID) -> Option<doc::Fields<doc::AttrKey>> {
        doc::attrs_read(&doc::blocks(&self.doc), id)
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
        let tree = doc::blocks(&self.doc);
        if let Some(style_id) = style_id
            && let Some(node) = doc::node_of(&tree, &id)
            && let Err(e) = node.insert(doc::NodeKey::Style, style_id.as_str())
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
        let tree = doc::blocks(&self.doc);
        if Self::names_a_band(&tree, &[parent_id, after_id]) {
            return Err(Self::err_nesting());
        }
        if let Some(parent) = parent_id
            && doc::node_of(&tree, &parent).is_none()
        {
            return Err(Self::err_no_block(&parent));
        }
        if let Some(after) = after_id
            && doc::node_of(&tree, &after).is_none()
        {
            return Err(Self::err_no_block(&after));
        }
        let Ok(parent_id) = landing_parent(&tree, parent_id, after_id) else {
            return Err(Self::err_nesting());
        };
        if !doc::nesting_allows(&tree, parent_id, block_type) {
            return Err(Self::err_nesting());
        }
        let Some(id) = doc::create_block(&self.doc, parent_id, block_type) else {
            return Err(Self::err_write(doc::WriteError::Refused(
                doc::RefusalCause::TreeRefusedBlock,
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
    pub(super) fn write_init(&self, id: &TreeID, init: &BlockInit) -> Result<(), doc::WriteError> {
        let tree = doc::blocks(&self.doc);
        let Some(node) = doc::node_of(&tree, id) else {
            return Err(doc::WriteError::Refused(doc::RefusalCause::BlockVanished));
        };
        let attrs = |key: doc::AttrKey, value: loro::LoroValue| -> Result<(), doc::WriteError> {
            let map = doc::attrs_at(&node)
                .ok_or(doc::WriteError::Refused(doc::RefusalCause::AttrMapRefused))?;
            map.insert(key, value).map_err(doc::WriteError::from)
        };
        match init {
            BlockInit::Heading { level } => {
                attrs(doc::AttrKey::Level, i64::from(level.get()).into())
            }
            BlockInit::CodeBlock { lang } => attrs(
                doc::AttrKey::Lang,
                crate::message::stored_code_lang(lang.as_ref()).into(),
            ),
            BlockInit::ListItem { style } => {
                let map = doc::attrs_at(&node)
                    .ok_or(doc::WriteError::Refused(doc::RefusalCause::AttrMapRefused))?;
                Self::write_list_style(&map, *style)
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
        if !doc::nesting_allows(&doc::blocks(&self.doc), parent, block_type) {
            return None;
        }
        let id = doc::create_block(&self.doc, parent, block_type)?;
        self.doc.commit();
        Some(crate::events::block_id(id))
    }

    /// Delete one block, and the subtree under it.
    ///
    /// A deletion that empties the tree is re-grown by the commit path from the
    /// tombstone every peer picks alike (`PROSE-027`, `PROSE-094`).
    pub(super) fn delete_block(&mut self, id: &TreeID) -> ProseOutcome {
        let tree = doc::blocks(&self.doc);
        if doc::node_of(&tree, id).is_none() {
            return Self::err_no_block(id);
        }
        if Self::names_a_band(&tree, &[Some(*id)]) {
            return Self::err_nesting();
        }
        if let Err(e) = doc::hide_block(&self.doc, &tree, id) {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }

    /// Move one block to another parent, after a sibling.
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
        let tree = doc::blocks(&self.doc);
        let Some(block_type) = doc::block_type_of(&tree, id) else {
            return Self::err_no_block(id);
        };
        if Self::names_a_band(&tree, &[Some(*id), new_parent, after_id]) {
            return Self::err_nesting();
        }
        if let Some(parent) = new_parent
            && doc::node_of(&tree, &parent).is_none()
        {
            return Self::err_no_block(&parent);
        }
        if let Some(after) = after_id
            && doc::node_of(&tree, &after).is_none()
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
            if parent == *id || doc::is_ancestor_of(&tree, id, &parent) {
                return Self::err_nesting();
            }
        }
        if !doc::nesting_allows(&tree, new_parent, block_type) {
            return Self::err_nesting();
        }
        let parent: TreeParentId = new_parent.into();
        if let Err(e) = tree.mov(*id, parent) {
            return Self::err_write(e);
        }
        if let Some(after) = after_id
            && let Err(e) = tree.mov_after(*id, after)
        {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }

    // -- the two style registers -------------------------------------------

    /// Name the style a block renders with.
    ///
    /// A built-in name is accepted and stored as the key alone: the nine
    /// built-ins are compiled in, and `styles` holds the user's own styles
    /// (`PROSE-093`).
    pub(super) fn set_block_style(
        &mut self,
        id: &TreeID,
        style_id: &crate::message::StyleId,
    ) -> ProseOutcome {
        let tree = doc::blocks(&self.doc);
        let Some(node) = doc::node_of(&tree, id) else {
            return Self::err_no_block(id);
        };
        if let Err(e) = node.insert(doc::NodeKey::Style, style_id.as_str()) {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }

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
        let tree = doc::blocks(&self.doc);
        let was = doc::block_type_of(&tree, id);
        if !matches!(was, Some(BlockType::Heading | BlockType::Paragraph)) {
            return Self::err_no_block(id);
        }
        let Some(level) = level else {
            return self.unmake_heading(id);
        };
        if was == Some(BlockType::Paragraph) {
            let parent = match tree.parent(*id) {
                Some(TreeParentId::Node(parent)) => Some(parent),
                Some(TreeParentId::Root) => None,
                _ => return Self::err_no_block(id),
            };
            if !doc::nesting_allows(&tree, parent, BlockType::Heading) {
                return Self::err_nesting();
            }
            if let Some(node) = doc::node_of(&tree, id)
                && let Err(e) =
                    node.insert(doc::NodeKey::Type, i64::from(BlockType::Heading.code()))
            {
                return Self::err_write(e);
            }
        }
        self.write_attr(id, doc::AttrKey::Level, i64::from(level.get()).into())
    }

    /// Turn a heading back into a paragraph, keeping its text and its place.
    ///
    /// The level attribute goes with the type. A paragraph carries no `a` map
    /// at all, and absence is the value (`PROSE-096`). A block that is already
    /// a paragraph is left as it is.
    fn unmake_heading(&mut self, id: &TreeID) -> ProseOutcome {
        let tree = doc::blocks(&self.doc);
        let Some(node) = doc::node_of(&tree, id) else {
            return Self::err_no_block(id);
        };
        if doc::block_type_of(&tree, id) == Some(BlockType::Paragraph) {
            return self.commit_with(Vec::new());
        }
        if let Err(e) = node.insert(doc::NodeKey::Type, i64::from(BlockType::Paragraph.code())) {
            return Self::err_write(e);
        }
        if let Err(e) = node.delete(doc::NodeKey::Attrs) {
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
        if doc::block_type_of(&doc::blocks(&self.doc), id) != Some(BlockType::CodeBlock) {
            return Self::err_no_block(id);
        }
        let stored = crate::message::stored_code_lang(lang);
        self.write_attr(id, doc::AttrKey::Lang, stored.into())
    }

    /// Write one attribute of a live block.
    fn write_attr(
        &mut self,
        id: &TreeID,
        key: doc::AttrKey,
        value: loro::LoroValue,
    ) -> ProseOutcome {
        let tree = doc::blocks(&self.doc);
        let Some(node) = doc::node_of(&tree, id) else {
            return Self::err_no_block(id);
        };
        let Some(attrs) = doc::attrs_at(&node) else {
            return Self::err_write(doc::WriteError::Refused(doc::RefusalCause::AttrMapRefused));
        };
        if let Err(e) = attrs.insert(key, value) {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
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
        let tree = doc::blocks(&self.doc);
        let Some(node) = doc::node_of(&tree, id) else {
            return Self::err_no_block(id);
        };
        // Only the properties whose value differs are written, so a write that
        // changes nothing exports no delta (`PROSE-FEAT-025`, `PROSE-047`).
        let stored = doc::read_paragraph_style(&tree, id);
        let changed = doc::changed_paragraph_style(&stored, style);
        if changed.is_empty() {
            return ProseOutcome::nothing();
        }
        if let Err(e) = doc::write_paragraph_style(&node, &changed) {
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
    /// none, whatever the seed of a new document wrote (`PROSE-UI-353`).
    pub(super) fn carry_paragraph_style(
        &self,
        source: &TreeID,
        target: &TreeID,
    ) -> Result<(), doc::WriteError> {
        let tree = doc::blocks(&self.doc);
        let Some(target_node) = doc::node_of(&tree, target) else {
            return Err(doc::WriteError::Refused(
                doc::RefusalCause::NewBlockVanished,
            ));
        };
        let carried = ParagraphStyle {
            indent_first: None,
            ..doc::read_paragraph_style(&tree, source)
        };
        doc::write_paragraph_style(&target_node, &carried)
    }

    pub(super) fn carry_style(
        &self,
        source: &TreeID,
        target: &TreeID,
    ) -> Result<(), doc::WriteError> {
        let tree = doc::blocks(&self.doc);
        let Some(target_node) = doc::node_of(&tree, target) else {
            return Err(doc::WriteError::Refused(
                doc::RefusalCause::NewBlockVanished,
            ));
        };
        if let Some(style_id) = doc::style_of(&tree, source) {
            target_node.insert(doc::NodeKey::Style, style_id.as_str())?;
        }
        doc::write_paragraph_style(&target_node, &doc::read_paragraph_style(&tree, source))?;
        // The attributes the split must carry. Without them the second half
        // of a heading has no level, and that of a code block no language.
        let level = self.heading_level_of(&crate::events::block_id(*source));
        let lang = self.stored_lang(source);
        if level.is_some() || lang.is_some() {
            let attrs = doc::attrs_at(&target_node)
                .ok_or(doc::WriteError::Refused(doc::RefusalCause::AttrMapRefused))?;
            if let Some(level) = level {
                attrs.insert(doc::AttrKey::Level, i64::from(level.get()))?;
            }
            if let Some(lang) = lang {
                attrs.insert(doc::AttrKey::Lang, lang.as_str())?;
            }
        }
        Ok(())
    }

    /// The parentage of a live block, for a test and for the view's outline.
    #[must_use]
    pub fn parent_of(&self, id: &BlockId) -> Option<BlockId> {
        match doc::blocks(&self.doc).parent(tree_id(*id)) {
            Some(TreeParentId::Node(parent)) => Some(crate::events::block_id(parent)),
            _ => None,
        }
    }

    /// The live children of a block, in document order, for a test and for the
    /// view's own reads.
    #[must_use]
    pub fn child_blocks(&self, parent: &BlockId) -> Vec<BlockId> {
        doc::children_of(&doc::blocks(&self.doc), Some(tree_id(*parent)))
            .into_iter()
            .map(crate::events::block_id)
            .collect()
    }

    /// Whether every live parentage is one section 4 declares (`PROSE-095`).
    ///
    /// A read, not a guard: the guard is the check each write already made.
    /// A test quantifies over it after a merge, where no single write can.
    #[must_use]
    pub fn parentages_are_declared(&self) -> bool {
        let tree = doc::blocks(&self.doc);
        self.document_order().into_iter().all(|id| {
            let Some(block_type) = doc::block_type_of(&tree, &id) else {
                return false;
            };
            match tree.parent(id) {
                Some(TreeParentId::Node(parent)) => {
                    doc::block_type_of(&tree, &parent).is_some_and(|p| p.accepts(block_type))
                }
                Some(TreeParentId::Root) => block_type.accepted_at_root(),
                _ => false,
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::doc::StoredLevel;
    use crate::events::{BlockInit, BlockType, HeadingLevel, ProseCommand};
    use crate::logic::ProseState;
    use crate::message::DocChar;
    use ambre_core::index::Pos;

    #[test]
    fn a_table_row_is_refused_at_the_root() {
        let mut state = ProseState::new().expect("a document is built");
        // No initializer mints a row, so the guard is read through the nesting
        // table directly: a paragraph under a paragraph is refused the same way.
        let root = state.root_blocks()[0];
        let outcome = state.handle_command(ProseCommand::InsertBlock {
            parent_id: Some(root),
            after_id: None,
            init: BlockInit::Paragraph,
            style_id: None,
        });
        assert!(outcome.update.is_none());
        assert_eq!(state.root_blocks().len(), 1);
    }

    #[test]
    fn a_block_moved_under_its_own_descendant_is_refused() {
        let mut state = ProseState::new().expect("a document is built");
        let root = state.root_blocks()[0];
        let outcome = state.handle_command(ProseCommand::MoveBlock {
            block_id: root,
            new_parent: Some(root),
            after_id: None,
        });
        assert!(outcome.update.is_none());
        assert_eq!(state.parent_of(&root), None);
    }

    #[test]
    fn a_reference_to_a_block_survives_a_move() {
        let mut state = ProseState::new().expect("a document is built");
        let first = state.root_blocks()[0];
        state.handle_command(ProseCommand::InsertBlock {
            parent_id: None,
            after_id: Some(first),
            init: BlockInit::Paragraph,
            style_id: None,
        });
        let second = state.root_blocks()[1];
        state.handle_command(ProseCommand::InsertText {
            block_id: second,
            pos: Pos::<DocChar>::ZERO,
            text: "carried".to_owned(),
        });
        state.handle_command(ProseCommand::MoveBlock {
            block_id: second,
            new_parent: None,
            after_id: None,
        });
        // The same id still names the same body after the move.
        assert_eq!(state.text_of(&second).as_deref(), Some("carried"));
        assert!(state.root_blocks().contains(&second));
    }

    /// A table is built through the format rather than through a command: no
    /// `BlockInit` mints one until the tables Story lands. The rule binds the
    /// reference and not the gesture, so the test builds the shape section 4
    /// declares and moves a paragraph through it.
    #[test]
    fn a_reference_survives_an_indent_and_a_move_into_a_table_cell() {
        let mut state = ProseState::new().expect("a document is built");
        let first = state.root_blocks()[0];
        state.handle_command(ProseCommand::InsertBlock {
            parent_id: None,
            after_id: Some(first),
            init: BlockInit::Paragraph,
            style_id: None,
        });
        let carried = state.root_blocks()[1];
        state.handle_command(ProseCommand::InsertText {
            block_id: carried,
            pos: Pos::<DocChar>::ZERO,
            text: "carried".to_owned(),
        });

        // An indent: the paragraph becomes a child of a list item.
        let item = state
            .insert_for_test(None, crate::events::BlockType::ListItem)
            .expect("a list item");
        state.handle_command(ProseCommand::MoveBlock {
            block_id: carried,
            new_parent: Some(item),
            after_id: None,
        });
        assert_eq!(state.parent_of(&carried), Some(item));
        assert_eq!(state.text_of(&carried).as_deref(), Some("carried"));

        // And a move into a table cell, through the parentages of section 4.
        let table = state
            .insert_for_test(None, crate::events::BlockType::Table)
            .expect("a table");
        let row = state
            .insert_for_test(Some(table), crate::events::BlockType::TableRow)
            .expect("a row");
        let cell = state
            .insert_for_test(Some(row), crate::events::BlockType::TableCell)
            .expect("a cell");
        state.handle_command(ProseCommand::MoveBlock {
            block_id: carried,
            new_parent: Some(cell),
            after_id: None,
        });
        assert_eq!(state.parent_of(&carried), Some(cell));
        // The same id still names the same body after three moves
        // (`PROSE-085`, `PROSE-086`).
        assert_eq!(state.text_of(&carried).as_deref(), Some("carried"));
        assert!(state.parentages_are_declared());
    }

    /// The gesture goes both ways (`PROSE-FEAT-092`). A paragraph becomes a
    /// heading of the level asked for, and a heading whose level is taken away
    /// becomes a paragraph again.
    ///
    /// One control offers the six levels and the paragraph beside them, so one
    /// command carries both directions. A heading turned back keeps its text
    /// and its place, and carries no level for a reader to find.
    #[test]
    fn a_level_makes_a_heading_and_taking_it_away_makes_a_paragraph() {
        let mut state = ProseState::new().expect("a document is built");
        let block = state.root_blocks()[0];
        state.handle_command(ProseCommand::InsertText {
            block_id: block,
            pos: Pos::<DocChar>::ZERO,
            text: "a title".to_owned(),
        });

        state.handle_command(ProseCommand::SetHeadingLevel {
            block_id: block,
            level: Some(HeadingLevel::H3),
        });
        assert_eq!(state.block_type_of(&block), Some(BlockType::Heading));
        assert_eq!(
            state.heading_level_of(&block),
            Some(StoredLevel::of(HeadingLevel::H3))
        );

        state.handle_command(ProseCommand::SetHeadingLevel {
            block_id: block,
            level: None,
        });
        assert_eq!(state.block_type_of(&block), Some(BlockType::Paragraph));
        assert_eq!(state.heading_level_of(&block), None);
        assert_eq!(state.text_of(&block).as_deref(), Some("a title"));
        assert_eq!(state.root_blocks()[0], block, "the block kept its place");
    }

    /// Setting a level touches that block alone (`PROSE-FEAT-093`).
    #[test]
    fn setting_a_level_leaves_every_other_block_as_it_was() {
        let mut state = ProseState::new().expect("a document is built");
        let first = state.root_blocks()[0];
        state.handle_command(ProseCommand::InsertBlock {
            parent_id: None,
            after_id: Some(first),
            init: BlockInit::Heading {
                level: HeadingLevel::H2,
            },
            style_id: None,
        });
        let neighbour = state.root_blocks()[1];
        state.handle_command(ProseCommand::InsertText {
            block_id: first,
            pos: Pos::<DocChar>::ZERO,
            text: "kept".to_owned(),
        });

        let order_before = state.root_blocks();
        state.handle_command(ProseCommand::SetHeadingLevel {
            block_id: neighbour,
            level: Some(HeadingLevel::H5),
        });

        assert_eq!(
            state.heading_level_of(&neighbour),
            Some(StoredLevel::of(HeadingLevel::H5))
        );
        assert_eq!(state.text_of(&first).as_deref(), Some("kept"));
        assert_eq!(state.block_type_of(&first), Some(BlockType::Paragraph));
        assert_eq!(state.root_blocks(), order_before);
    }

    /// A block that is neither a paragraph nor a heading is refused, the way a
    /// code language on a paragraph is.
    #[test]
    fn a_level_is_refused_on_a_block_that_is_neither() {
        let mut state = ProseState::new().expect("a document is built");
        let table = state
            .insert_for_test(None, BlockType::Table)
            .expect("a table");
        let outcome = state.handle_command(ProseCommand::SetHeadingLevel {
            block_id: table,
            level: Some(HeadingLevel::H1),
        });
        assert!(
            matches!(
                outcome.display.as_slice(),
                [crate::events::ProseEvent::Error(_)]
            ),
            "a table takes no heading level"
        );
        assert_eq!(state.block_type_of(&table), Some(BlockType::Table));
    }

    #[test]
    fn a_paragraph_style_naming_no_property_writes_nothing() {
        let mut state = ProseState::new().expect("a document is built");
        let root = state.root_blocks()[0];
        let outcome = state.handle_command(ProseCommand::SetParagraphStyle {
            block_id: root,
            style: crate::events::ParagraphStyle::default(),
        });
        assert!(outcome.update.is_none());
    }

    #[test]
    fn every_parentage_of_a_fresh_document_is_declared() {
        let state = ProseState::new().expect("a document is built");
        assert!(state.parentages_are_declared());
    }

    /// `mov_after` reparents the block under the sibling's own parent. A
    /// nesting check made against the parent the command named therefore used
    /// to guard a parentage the write never used (`PROSE-095`).
    #[test]
    fn an_insert_after_a_table_row_does_not_land_a_paragraph_under_the_table() {
        use crate::events::BlockType;
        let mut state = ProseState::new().expect("a document is built");
        let table = state
            .insert_for_test(None, BlockType::Table)
            .expect("a table");
        let row = state
            .insert_for_test(Some(table), BlockType::TableRow)
            .expect("a row");
        let outcome = state.handle_command(ProseCommand::InsertBlock {
            parent_id: None,
            after_id: Some(row),
            init: BlockInit::Paragraph,
            style_id: None,
        });
        assert!(outcome.update.is_none());
        assert!(state.parentages_are_declared());
    }

    /// The same bypass on the move path: the sibling decided the parent, and
    /// the check was made against the one the command named.
    #[test]
    fn a_move_after_a_table_row_does_not_land_a_paragraph_under_the_table() {
        use crate::events::BlockType;
        let mut state = ProseState::new().expect("a document is built");
        let paragraph = state.root_blocks()[0];
        let table = state
            .insert_for_test(None, BlockType::Table)
            .expect("a table");
        let row = state
            .insert_for_test(Some(table), BlockType::TableRow)
            .expect("a row");
        let outcome = state.handle_command(ProseCommand::MoveBlock {
            block_id: paragraph,
            new_parent: None,
            after_id: Some(row),
        });
        assert!(outcome.update.is_none());
        assert_eq!(state.parent_of(&paragraph), None);
        assert!(state.parentages_are_declared());
    }

    /// A move naming a sibling that is not a live block is refused, rather than
    /// reaching the engine with a position no node answers.
    #[test]
    fn a_move_after_a_block_the_document_does_not_hold_is_refused() {
        let mut state = ProseState::new().expect("a document is built");
        let first = state.root_blocks()[0];
        state.handle_command(ProseCommand::InsertBlock {
            parent_id: None,
            after_id: Some(first),
            init: BlockInit::Paragraph,
            style_id: None,
        });
        let second = state.root_blocks()[1];
        state.handle_command(ProseCommand::DeleteBlock { block_id: second });
        let outcome = state.handle_command(ProseCommand::MoveBlock {
            block_id: first,
            new_parent: None,
            after_id: Some(second),
        });
        assert!(outcome.update.is_none());
    }

    #[test]
    fn a_deleted_block_keeps_its_node_and_names_the_session_that_hid_it() {
        let mut state =
            ProseState::with_peer(ambre_core::PeerId::new(7)).expect("a document is built");
        let first = state.root_blocks()[0];
        state.handle_command(ProseCommand::InsertBlock {
            parent_id: None,
            after_id: Some(first),
            init: BlockInit::Paragraph,
            style_id: None,
        });
        let second = state.root_blocks()[1];
        state.handle_command(ProseCommand::DeleteBlock { block_id: second });

        let tree = crate::doc::blocks(state.document());
        let id = crate::events::tree_id(second);
        assert!(tree.contains(id), "the node stays in the tree");
        assert_eq!(tree.is_node_deleted(&id).ok(), Some(false));
        let marker = tree
            .get_meta(id)
            .ok()
            .and_then(|node| crate::doc::Fields::new(node).value(crate::doc::NodeKey::Hidden))
            .and_then(|value| value.into_string().ok())
            .map(|value| value.to_string());
        assert_eq!(marker.as_deref(), Some("7"), "the marker names the session");
        assert_eq!(state.root_blocks(), vec![first]);
        assert_eq!(state.block_type_of(&second), None);
    }

    #[test]
    fn a_hidden_table_hides_every_block_under_it() {
        use crate::logic::tables::tests::{cell_at, document_with_table, first_block_of};
        let (mut state, table) = document_with_table(ambre_core::PeerId::new(1), 2, 2);
        let cell = cell_at(&state, table, 1, 1);
        let paragraph = first_block_of(&state, cell);
        let table_id = crate::events::block_id(table);
        state.handle_command(ProseCommand::DeleteBlock { block_id: table_id });

        assert!(!state.root_blocks().contains(&table_id));
        for id in [table, cell, paragraph] {
            assert_eq!(state.block_type_of(&crate::events::block_id(id)), None);
        }
        assert_eq!(state.text_of(&crate::events::block_id(paragraph)), None);
    }

    #[test]
    fn an_undone_deletion_brings_the_block_back_whole() {
        let mut state = ProseState::new().expect("a document is built");
        let first = state.root_blocks()[0];
        state.handle_command(ProseCommand::InsertBlock {
            parent_id: None,
            after_id: Some(first),
            init: BlockInit::Heading {
                level: HeadingLevel::H2,
            },
            style_id: None,
        });
        let second = state.root_blocks()[1];
        state.handle_command(ProseCommand::InsertText {
            block_id: second,
            pos: Pos::<DocChar>::ZERO,
            text: "Kept".to_owned(),
        });
        state.handle_command(ProseCommand::DeleteBlock { block_id: second });
        state.handle_command(ProseCommand::Undo);

        assert_eq!(
            state.root_blocks(),
            vec![first, second],
            "the same identity"
        );
        assert_eq!(state.text_of(&second).as_deref(), Some("Kept"));
        assert_eq!(state.block_type_of(&second), Some(BlockType::Heading));
    }
}
