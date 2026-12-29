//! The list-item gestures: the marker, and the two directions of nesting
//! (`features/ambre-spec-prose-lists.md section 3`).
//!
//! There is no list container. An item is a block of the movable tree, and
//! nesting is the tree's own parent chain. Indenting is therefore one move of
//! one subtree (`PROSE-005`). Nothing here writes a depth or an ordinal: both are
//! read back from the tree when the list is drawn (`PROSE-FEAT-002`).

use loro::{TreeID, TreeParentId};

use crate::logic::document;
use crate::logic::document::sheet::StyleSheet;
use crate::logic::outcome::ProseOutcome;
use crate::message::{
    BlockType, ListMarker, ListStyle, ParagraphKind, ParagraphStyle, TypedMarker,
};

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

/// Whether block `id` is a plain paragraph, of the page or of a table cell. A marker typed at its start starts a list (`PROSE-FEAT-454`).
///
/// A heading, a quote and an item are other kinds already. A header, a footer
/// and a note are one paragraph each, which no list can hold.
fn plain_paragraph(tree: &loro::LoroTree, id: &TreeID) -> bool {
    let plain = document::style_of(tree, id)
        .and_then(|style| document::BuiltInStyle::of(&style))
        .is_none_or(|style| style == document::BuiltInStyle::Body);
    plain
        && document::block_type_of(tree, id) == Some(BlockType::Paragraph)
        && !document::is_aside(tree, id)
        && document::nesting_allows(tree, parent_of(tree, id), BlockType::ListItem)
}

/// Whether block `id` names a style its writer picked. A heading, and a style
/// that stands for a built-in, say what the block is, so a change of kind
/// takes them off (`PROSE-STYLE-087`).
fn names_picked_style(tree: &loro::LoroTree, id: &TreeID, sheet: &StyleSheet) -> bool {
    document::block_type_of(tree, id) != Some(BlockType::Heading)
        && document::style_of(tree, id).is_some_and(|style| {
            document::BuiltInStyle::of(&style).is_none()
                && sheet
                    .get(&style)
                    .is_none_or(|entry| entry.overrides.is_none())
        })
}

fn attrs_of(
    node: &document::Fields<document::NodeKey>,
) -> Result<document::Fields<document::AttrKey>, document::WriteError> {
    document::attrs_at(node).ok_or(document::WriteError::Refused(
        document::RefusalCause::AttrMapRefused,
    ))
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

    /// Make a list item of the plain paragraph that starts with `marker`, and
    /// take the marker out of its text (`PROSE-FEAT-450`, `PROSE-FEAT-451`).
    ///
    /// Both writes ride one commit, so one undo gives the typed characters
    /// back in a plain paragraph (`PROSE-FEAT-453`). The view asks on the text
    /// it shows. The document may hold another kind of block, or a
    /// collaborator's text before the marker. The characters then stay text,
    /// and nothing is refused (`PROSE-FEAT-454`).
    pub(super) fn start_typed_list(&mut self, id: &TreeID, marker: TypedMarker) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        if !plain_paragraph(&tree, id) {
            return ProseOutcome::nothing();
        }
        let Some(body) = self.body_of(id) else {
            return ProseOutcome::nothing();
        };
        if !body.to_string().starts_with(marker.text()) {
            return ProseOutcome::nothing();
        }
        let written = Self::enter_list(
            &tree,
            id,
            &self.sheet(),
            marker.into(),
            Some(ListMarker::default()),
        )
        .and_then(|()| Ok(body.delete(0, ambre_core::char_len(marker.text()).to_usize())?));
        if let Err(e) = written {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }

    /// Make block `id` an item of `style`. The style its writer picked and its
    /// paragraph settings stay (`PROSE-FEAT-452`). Body is stored as no name,
    /// and an item of no name reads List. So the type alone decides, and a
    /// style a colleague picks at the same moment stays (`PROSE-STYLE-088`).
    pub(super) fn enter_list(
        tree: &loro::LoroTree,
        id: &TreeID,
        sheet: &StyleSheet,
        style: ListStyle,
        marker: Option<ListMarker>,
    ) -> Result<(), document::WriteError> {
        let node = Self::live_node(tree, id)?;
        if !names_picked_style(tree, id, sheet) {
            document::sheet::delete_key(&node, document::NodeKey::Style)?;
        }
        node.insert(
            document::NodeKey::Type,
            i64::from(BlockType::ListItem.code()),
        )?;
        let attrs = attrs_of(&node)?;
        Self::write_list_style(&attrs, style)?;
        attrs.delete(document::AttrKey::Level)?;
        match marker {
            Some(marker) => document::write_paragraph_style(
                &node,
                &ParagraphStyle {
                    list_marker: Some(marker),
                    ..ParagraphStyle::default()
                },
            ),
            None => Ok(()),
        }
    }

    /// Make item `id` a paragraph again. The style its writer picked stays,
    /// and the items under it follow it, in their order.
    pub(super) fn leave_list(
        tree: &loro::LoroTree,
        id: &TreeID,
        sheet: &StyleSheet,
    ) -> Result<(), document::WriteError> {
        let node = Self::live_node(tree, id)?;
        Self::release_children(tree, id, ParagraphKind::Body)?;
        if !names_picked_style(tree, id, sheet) {
            document::sheet::delete_key(&node, document::NodeKey::Style)?;
        }
        node.insert(
            document::NodeKey::Type,
            i64::from(BlockType::Paragraph.code()),
        )?;
        let attrs = attrs_of(&node)?;
        for key in [
            document::AttrKey::Marker,
            document::AttrKey::Spelling,
            document::AttrKey::Ticked,
        ] {
            attrs.delete(key)?;
        }
        Ok(())
    }

    fn live_node(
        tree: &loro::LoroTree,
        id: &TreeID,
    ) -> Result<document::Fields<document::NodeKey>, document::WriteError> {
        document::node_of(tree, id).ok_or(document::WriteError::Refused(
            document::RefusalCause::BlockVanished,
        ))
    }

    /// End the list at the empty item `id`, for Enter in it. A nested item
    /// goes up one level (`PROSE-FEAT-551`), and one of the first level
    /// becomes a body paragraph (`PROSE-FEAT-552`).
    ///
    /// The items after it under the same parent become its own, so each one
    /// keeps its level and its place on the page (`PROSE-FEAT-553`).
    pub(super) fn end_list(&mut self, id: &TreeID) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        let parent = parent_of(&tree, id)
            .filter(|parent| document::block_type_of(&tree, parent) == Some(BlockType::ListItem));
        let written = match parent {
            Some(parent) => Self::raise_in_place(&tree, id, parent),
            None => self.become_body(&tree, id),
        };
        match written {
            Ok(()) => self.commit_with(Vec::new()),
            Err(e) => Self::err_write(e),
        }
    }

    fn raise_in_place(
        tree: &loro::LoroTree,
        id: &TreeID,
        parent: TreeID,
    ) -> Result<(), document::WriteError> {
        let after: Vec<TreeID> = document::children_of(tree, Some(parent))
            .into_iter()
            .skip_while(|sibling| sibling != id)
            .skip(1)
            .collect();
        tree.mov_after(*id, parent)?;
        for sibling in after {
            tree.mov(sibling, TreeParentId::Node(*id))?;
        }
        Ok(())
    }

    /// Make the empty item `id` a body paragraph. The place of its marker and
    /// of its text goes with the list.
    fn become_body(&self, tree: &loro::LoroTree, id: &TreeID) -> Result<(), document::WriteError> {
        let sheet = self.sheet();
        let was = self.space_before_change(id, &sheet);
        Self::release_children(tree, id, ParagraphKind::Body)?;
        Self::write_kind(tree, id, ParagraphKind::Body)?;
        let node = Self::live_node(tree, id)?;
        for key in [
            document::NodeKey::ListMarker,
            document::NodeKey::IndentLeft,
            document::NodeKey::IndentFirst,
        ] {
            document::sheet::delete_key(&node, key)?;
        }
        self.settle_space(id, &sheet, was)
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
        if let Err(e) = Self::leave_list(&document::blocks(&self.doc), id, &self.sheet()) {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }
}

/// The unit tests of the `lists` module.
#[cfg(test)]
#[path = "lists_tests.rs"]
mod tests;
