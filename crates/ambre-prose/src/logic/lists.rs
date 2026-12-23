//! The list-item gestures: the marker, and the two directions of nesting
//! (`features/ambre-spec-prose-lists.md section 3`).
//!
//! There is no list container. An item is a block of the movable tree, and
//! nesting is the tree's own parent chain. Indenting is therefore one move of
//! one subtree (`PROSE-005`). Nothing here writes a depth or an ordinal: both are
//! read back from the tree when the list is drawn (`PROSE-FEAT-002`).

use loro::{TreeID, TreeParentId};

use crate::logic::document;
use crate::logic::outcome::ProseOutcome;
use crate::message::{BlockType, ListStyle};

use super::ProseState;

/// The parent a block sits under, or `None` at the root of the body tree.
///
/// A block the tree does not hold answers `None` as well, which every caller
/// here has already refused.
pub(super) fn parent_of(tree: &loro::LoroTree, id: &TreeID) -> Option<TreeID> {
    match tree.parent(*id) {
        Some(TreeParentId::Node(parent)) => Some(parent),
        _ => None,
    }
}

/// The block just before `id` among its siblings, or `None` when it is first.
pub(super) fn previous_sibling(tree: &loro::LoroTree, id: &TreeID) -> Option<TreeID> {
    let siblings = document::children_of(tree, parent_of(tree, id));
    let here = siblings.iter().position(|sibling| sibling == id)?;
    siblings.get(here.checked_sub(1)?).copied()
}

impl ProseState {
    /// The marker a live list item carries, for a test and for the view.
    #[must_use]
    pub fn list_style_of(&self, id: &crate::message::BlockId) -> Option<ListStyle> {
        document::sheet::list_style_resolved(
            &document::blocks(&self.doc),
            &document::sheet::read_sheet(&self.doc, &self.roots),
            &crate::logic::outcome::tree_id(*id),
        )
    }

    /// Write the three marker keys of one style, and remove the ones that
    /// style does not carry.
    ///
    /// A bullet keeps no ordinal spelling and no ticked state. Absence is the
    /// value, so a key that no longer applies is deleted rather than left at a
    /// stale one (`PROSE-096`).
    pub(super) fn write_list_style(
        attrs: &document::Fields<document::AttrKey>,
        style: ListStyle,
    ) -> Result<(), document::WriteError> {
        match style {
            ListStyle::Bullet => {
                attrs.insert(document::AttrKey::Marker, 0_i64)?;
                attrs.delete(document::AttrKey::Spelling)?;
                attrs.delete(document::AttrKey::Ticked)?;
            }
            ListStyle::Ordered(ordered) => {
                attrs.insert(document::AttrKey::Marker, 1_i64)?;
                attrs.insert(document::AttrKey::Spelling, i64::from(ordered.code()))?;
                attrs.delete(document::AttrKey::Ticked)?;
            }
            ListStyle::Todo(ticked) => {
                attrs.insert(document::AttrKey::Marker, 2_i64)?;
                attrs.delete(document::AttrKey::Spelling)?;
                attrs.insert(document::AttrKey::Ticked, ticked.is_done())?;
            }
        }
        Ok(())
    }

    /// Set an item's marker (`PROSE-FEAT-140`, `PROSE-FEAT-278`).
    ///
    /// The text, the place in the tree and every other item are left alone
    /// (`PROSE-FEAT-141`). Changing one item's marker may break a numbering run
    /// in two, which is read back rather than written (`PROSE-FEAT-026`).
    pub(super) fn set_list_style(&mut self, id: &TreeID, style: ListStyle) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        if document::block_type_of(&tree, id) != Some(BlockType::ListItem) {
            return Self::err_no_block(id);
        }
        let Some(node) = document::node_of(&tree, id) else {
            return Self::err_no_block(id);
        };
        let Some(attrs) = document::attrs_at(&node) else {
            return Self::err_write(document::WriteError::Refused(
                document::RefusalCause::AttrMapRefused,
            ));
        };
        if let Err(e) = Self::write_list_style(&attrs, style) {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }

    /// Nest an item under the item before it (`PROSE-FEAT-142`).
    ///
    /// The descendants follow, because the tree moves a subtree as one
    /// (`PROSE-FEAT-143`). The first item of a run has no previous neighbour to
    /// become its parent. The command is refused and reported there, rather
    /// than silently dropped (`PROSE-FEAT-028`).
    pub(super) fn indent_list(&mut self, id: &TreeID) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        if document::block_type_of(&tree, id) != Some(BlockType::ListItem) {
            return Self::err_no_block(id);
        }
        let Some(previous) = previous_sibling(&tree, id) else {
            return Self::err_nesting();
        };
        if document::block_type_of(&tree, &previous) != Some(BlockType::ListItem) {
            return Self::err_nesting();
        }
        if let Err(e) = tree.mov(*id, TreeParentId::Node(previous)) {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }

    /// Raise an item one level, or take it out of the list
    /// (`PROSE-FEAT-145`, `PROSE-FEAT-027`).
    ///
    /// A nested item becomes a child of its grandparent, placed after the
    /// subtree of its former parent. An item whose parent is no list item is
    /// already at the top level. It becomes an ordinary paragraph, which is how
    /// a user leaves a list. Its text stays (`PROSE-FEAT-146`).
    pub(super) fn unindent_list(&mut self, id: &TreeID) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        if document::block_type_of(&tree, id) != Some(BlockType::ListItem) {
            return Self::err_no_block(id);
        }
        let parent = parent_of(&tree, id)
            .filter(|parent| document::block_type_of(&tree, parent) == Some(BlockType::ListItem));
        let Some(parent) = parent else {
            return self.leave_the_list(id);
        };
        if let Err(e) = tree.mov_after(*id, parent) {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }

    /// Turn a top-level item into an ordinary paragraph, keeping its text and
    /// its place (`PROSE-FEAT-027`).
    fn leave_the_list(&mut self, id: &TreeID) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        let Some(node) = document::node_of(&tree, id) else {
            return Self::err_no_block(id);
        };
        if let Err(e) = node.insert(
            document::NodeKey::Type,
            i64::from(BlockType::Paragraph.code()),
        ) {
            return Self::err_write(e);
        }
        if let Err(e) = node.delete(document::NodeKey::Attrs) {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }
}

/// The unit tests of the `lists` module.
#[cfg(test)]
#[path = "lists_tests.rs"]
mod tests;
