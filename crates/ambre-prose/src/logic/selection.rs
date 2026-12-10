//! The commands that write one value over every block a selection covers
//! (`features/ambre-spec-prose-toolbar.md section 3`). Each writes a value
//! mark, the paragraph properties, the kind of each paragraph, one step of
//! indent, or a default font.
//!
//! Each command writes every block it reaches, then commits once. One
//! gesture is therefore one undo item, whatever the number of blocks
//! (`CHROME-173`).

use loro::TreeID;
use loro::TreeParentId;

use crate::doc;
use crate::events::{BlockId, BlockType, ParagraphStyle, ProseOutcome, ProseRefusal, tree_id};
use crate::mark::{self, MarkRoot};
use crate::message::{DocChar, IndentStep, MarkKey, MarkValue, ParagraphKind};
use ambre_core::crdt::CrdtName as _;
use ambre_core::index::Pos;
use ambre_core::{PrintLength, Pt};

use super::ProseState;
use super::lists::{parent_of, previous_sibling};

/// The space after each body paragraph of a new document: 9 points, the
/// 12 CSS pixels of the chrome mockup (`PROSE-UI-285`).
const NEW_SPACE_AFTER: PrintLength<Pt> = PrintLength::<Pt>::new(9.0);

/// The first-line indent of each body paragraph of a new document: 0.5 cm,
/// as the Paragraph section of the chrome mockup reads it (`PROSE-UI-352`).
const NEW_FIRST_INDENT: PrintLength<Pt> = PrintLength::<ambre_core::Mm>::new(5.0).in_unit::<Pt>();

/// The four margins of a new document: 2.5 cm, as the Document panel of the
/// chrome mockup reads them (`PROSE-UI-304`).
const NEW_MARGIN: PrintLength<ambre_core::Mm> = PrintLength::<ambre_core::Mm>::new(25.0);

/// One step of left indent, for a block that is no list item. Half an inch
/// is the step of the office formats (`PROSE-UI-267`).
const INDENT_STEP: PrintLength<Pt> = PrintLength::new(36.0);

/// Whether a gesture wrote a block so far. A gesture that wrote none exports
/// no delta and leaves no undo item (`PROSE-047`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Changed {
    Nothing,
    Written,
}

impl Changed {
    /// The fold of two steps: written once one of them wrote.
    fn or(self, other: Self) -> Self {
        if self == Self::Written || other == Self::Written {
            Self::Written
        } else {
            Self::Nothing
        }
    }
}

/// The keys a value mark of the context panel writes: a colour, a
/// highlight, a size, a font and a link. Each needs a value, which the
/// presence marks of the format bar do not.
const VALUE_KEYS: [MarkRoot; 5] = [
    MarkRoot::Ink,
    MarkRoot::Highlight,
    MarkRoot::FontSize,
    MarkRoot::FontFamily,
    MarkRoot::Link,
];

/// The block type a kind writes.
fn type_of(kind: ParagraphKind) -> BlockType {
    match kind {
        ParagraphKind::Body | ParagraphKind::Quote => BlockType::Paragraph,
        ParagraphKind::Heading(_) => BlockType::Heading,
        ParagraphKind::List(_) => BlockType::ListItem,
    }
}

impl ProseState {
    /// Write one value mark over every block a selection covers, or remove it
    /// with `None`, in one commit (`PROSE-UI-188`, `PROSE-UI-190`).
    ///
    /// The value is checked under `key` before the first write, so a value
    /// the registry refuses leaves the document as it was
    /// (`PROSE-FEAT-022`).
    pub(super) fn mark_selection(
        &mut self,
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        key: &MarkKey,
        value: Option<&MarkValue>,
    ) -> ProseOutcome {
        // The whole key, not its root: `fs:x` names no control.
        if !MarkRoot::exactly(key).is_some_and(|root| VALUE_KEYS.contains(&root)) {
            return ProseOutcome::refused(ProseRefusal::UnknownMark(key.clone()));
        }
        let stored = match value {
            Some(value) => match mark::validate_value(key, Some(value.as_str())) {
                Ok(canonical) => Some(canonical),
                Err(_) => {
                    return ProseOutcome::refused(ProseRefusal::BadMarkValue {
                        key: key.clone(),
                        value: value.as_str().to_owned(),
                    });
                }
            },
            None => None,
        };
        let spans: Vec<_> = self
            .selected_spans(anchor, focus)
            .into_iter()
            .filter(|(_, span)| !span.is_empty())
            .collect();
        if spans.is_empty() {
            return Self::err_bad_range();
        }
        for (block, span) in spans {
            let (start, end) = (span.start.to_usize(), span.end.to_usize());
            let Some(body) = self.body_of(&tree_id(block)) else {
                return Self::err_no_block(&tree_id(block));
            };
            if end > body.len_unicode() {
                return Self::err_bad_range();
            }
            let written = match &stored {
                Some(value) => body.mark(start..end, key.as_str(), value.as_str()),
                None => body.unmark(start..end, key.as_str()),
            };
            if let Err(e) = written {
                return Self::err_write(e);
            }
        }
        let links = if key.as_str() == MarkRoot::Link.as_str() {
            vec![crate::events::ProseEvent::LinksUpdated {
                links: crate::link::links(&self.doc, &self.roots),
            }]
        } else {
            Vec::new()
        };
        self.commit_with(links)
    }

    /// Write the paragraph properties `style` names on every block a
    /// selection covers, in one commit (`PROSE-UI-259`).
    ///
    /// Only a property whose value differs is written, so a write that
    /// changes nothing exports no delta (`PROSE-FEAT-025`).
    pub(super) fn set_selection_paragraph(
        &mut self,
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        style: &ParagraphStyle,
    ) -> ProseOutcome {
        let blocks = self.block_spans(anchor, focus);
        if blocks.is_empty() {
            return Self::err_bad_range();
        }
        let tree = doc::blocks(&self.doc);
        let mut wrote = false;
        for (block, _) in blocks {
            let id = tree_id(block);
            let Some(node) = doc::node_of(&tree, &id) else {
                return Self::err_no_block(&id);
            };
            let changed =
                doc::changed_paragraph_style(&doc::read_paragraph_style(&tree, &id), style);
            if changed.is_empty() {
                continue;
            }
            if let Err(e) = doc::write_paragraph_style(&node, &changed) {
                return Self::err_write(e);
            }
            wrote = true;
        }
        if !wrote {
            return ProseOutcome::nothing();
        }
        self.commit_with(Vec::new())
    }

    /// Make every paragraph, heading and list item a selection covers the
    /// kind `kind` names, in one commit (`PROSE-UI-189`, `PROSE-UI-260`).
    ///
    /// A code block or a table among them is left as it is. Each block is
    /// checked before the first write: a heading the tree may not hold where
    /// the block sits refuses the whole command (`PROSE-095`).
    pub(super) fn set_selection_kind(
        &mut self,
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        kind: ParagraphKind,
    ) -> ProseOutcome {
        let tree = doc::blocks(&self.doc);
        let targets: Vec<TreeID> = self
            .block_spans(anchor, focus)
            .into_iter()
            .map(|(block, _)| tree_id(block))
            // The paragraph style control turns these three into one another.
            .filter(|id| {
                matches!(
                    doc::block_type_of(&tree, id),
                    Some(BlockType::Paragraph | BlockType::Heading | BlockType::ListItem)
                )
            })
            .collect();
        if targets.is_empty() {
            return Self::err_bad_range();
        }
        let wanted = type_of(kind);
        for id in &targets {
            let parent = match tree.parent(*id) {
                Some(TreeParentId::Node(parent)) => Some(parent),
                Some(TreeParentId::Root) => None,
                _ => return Self::err_no_block(id),
            };
            if !doc::nesting_allows(&tree, parent, wanted) {
                return Self::err_nesting();
            }
        }
        for id in &targets {
            let written = Self::release_children(&tree, id, kind)
                .and_then(|()| Self::write_kind(&tree, id, kind));
            if let Err(e) = written {
                return Self::err_write(e);
            }
        }
        self.commit_with(Vec::new())
    }

    /// Move the blocks a list item holds just after it, in their order,
    /// unless `kind` is a list. A heading and a paragraph hold no block
    /// (`PROSE-UI-279`). The parent of the item held a list item, so it
    /// holds each child too.
    fn release_children(
        tree: &loro::LoroTree,
        id: &TreeID,
        kind: ParagraphKind,
    ) -> Result<(), doc::WriteError> {
        if matches!(kind, ParagraphKind::List(_)) {
            return Ok(());
        }
        let children = tree.children(TreeParentId::Node(*id)).unwrap_or_default();
        for child in children.iter().rev() {
            tree.mov_after(*child, *id)?;
        }
        Ok(())
    }

    /// Move every block a selection covers one step in or out, in one commit
    /// (`PROSE-UI-267`).
    ///
    /// A list item changes level, as a press of Tab does. Any other block
    /// moves its left indent one step, never left of the margin. A gesture
    /// that moves no block writes nothing.
    pub(super) fn indent_selection(
        &mut self,
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        step: IndentStep,
    ) -> ProseOutcome {
        let blocks: Vec<TreeID> = self
            .block_spans(anchor, focus)
            .into_iter()
            .map(|(block, _)| tree_id(block))
            .collect();
        if blocks.is_empty() {
            return Self::err_bad_range();
        }
        let written = match step {
            IndentStep::In => self.indent_in(&blocks),
            IndentStep::Out => self.indent_out(&blocks),
        };
        match written {
            Ok(Changed::Nothing) => ProseOutcome::nothing(),
            Ok(Changed::Written) => self.commit_with(Vec::new()),
            Err(e) => Self::err_write(e),
        }
    }

    /// Move the left indent of one block that is no list item one
    /// [`INDENT_STEP`], never left of the margin.
    fn step_indent(&self, id: &TreeID, step: IndentStep) -> Result<Changed, doc::WriteError> {
        let tree = doc::blocks(&self.doc);
        let node = doc::node_of(&tree, id)
            .ok_or(doc::WriteError::Refused(doc::RefusalCause::BlockVanished))?;
        let held = doc::read_paragraph_style(&tree, id);
        let left = held.indent_left.unwrap_or(PrintLength::ZERO);
        let moved = match step {
            IndentStep::In => left + INDENT_STEP,
            IndentStep::Out => (left - INDENT_STEP).max(PrintLength::ZERO),
        };
        let wanted = ParagraphStyle {
            indent_left: Some(moved),
            ..ParagraphStyle::default()
        };
        let changed = doc::changed_paragraph_style(&held, &wanted);
        if changed.is_empty() {
            return Ok(Changed::Nothing);
        }
        doc::write_paragraph_style(&node, &changed)?;
        Ok(Changed::Written)
    }

    /// One step in, first block first. An item whose block moved with an
    /// item before it in this gesture stays where its parent took it.
    fn indent_in(&self, blocks: &[TreeID]) -> Result<Changed, doc::WriteError> {
        let tree = doc::blocks(&self.doc);
        let mut moved: Vec<TreeID> = Vec::new();
        let mut changed = Changed::Nothing;
        for id in blocks {
            if doc::block_type_of(&tree, id) != Some(BlockType::ListItem) {
                changed = changed.or(self.step_indent(id, IndentStep::In)?);
                continue;
            }
            let mut above = parent_of(&tree, id);
            while let Some(parent) = above {
                if moved.contains(&parent) {
                    break;
                }
                above = parent_of(&tree, &parent);
            }
            if above.is_some() {
                continue;
            }
            let Some(previous) = previous_sibling(&tree, id).filter(|previous| {
                doc::block_type_of(&tree, previous) == Some(BlockType::ListItem)
            }) else {
                continue;
            };
            tree.mov(*id, TreeParentId::Node(previous))?;
            moved.push(*id);
            changed = Changed::Written;
        }
        Ok(changed)
    }

    /// One step out, last block first, so items raised past one parent keep
    /// their order. A top-level item leaves its list, as a body paragraph.
    fn indent_out(&self, blocks: &[TreeID]) -> Result<Changed, doc::WriteError> {
        let tree = doc::blocks(&self.doc);
        blocks
            .iter()
            .rev()
            .try_fold(Changed::Nothing, |changed, id| {
                if doc::block_type_of(&tree, id) != Some(BlockType::ListItem) {
                    return Ok(changed.or(self.step_indent(id, IndentStep::Out)?));
                }
                match parent_of(&tree, id)
                    .filter(|parent| doc::block_type_of(&tree, parent) == Some(BlockType::ListItem))
                {
                    Some(parent) => tree.mov_after(*id, parent)?,
                    None => {
                        Self::release_children(&tree, id, ParagraphKind::Body)?;
                        Self::write_kind(&tree, id, ParagraphKind::Body)?;
                    }
                }
                Ok(Changed::Written)
            })
    }

    /// Write one block's type, its style name and the attributes of `kind`.
    ///
    /// The attribute map stays, and each key of another kind is deleted in
    /// it. A concurrent write to one key of the map is then never dropped
    /// with a fresh container.
    fn write_kind(
        tree: &loro::LoroTree,
        id: &TreeID,
        kind: ParagraphKind,
    ) -> Result<(), doc::WriteError> {
        let node = doc::node_of(tree, id)
            .ok_or(doc::WriteError::Refused(doc::RefusalCause::BlockVanished))?;
        node.insert(doc::NodeKey::Type, i64::from(type_of(kind).code()))?;
        match kind {
            ParagraphKind::Quote => {
                node.insert(doc::NodeKey::Style, doc::BuiltInStyle::Quote.name())?;
            }
            _ => node.delete(doc::NodeKey::Style)?,
        }
        let attrs = doc::attrs_at(&node)
            .ok_or(doc::WriteError::Refused(doc::RefusalCause::AttrMapRefused))?;
        match kind {
            ParagraphKind::Body | ParagraphKind::Quote => {
                for key in [
                    doc::AttrKey::Level,
                    doc::AttrKey::Marker,
                    doc::AttrKey::Spelling,
                    doc::AttrKey::Ticked,
                ] {
                    attrs.delete(key)?;
                }
            }
            ParagraphKind::Heading(level) => {
                attrs.insert(doc::AttrKey::Level, i64::from(level.get()))?;
                for key in [
                    doc::AttrKey::Marker,
                    doc::AttrKey::Spelling,
                    doc::AttrKey::Ticked,
                ] {
                    attrs.delete(key)?;
                }
            }
            ParagraphKind::List(style) => {
                Self::write_list_style(&attrs, style)?;
                attrs.delete(doc::AttrKey::Level)?;
            }
        }
        Ok(())
    }

    /// Set the body font or the heading font of the document
    /// (`PROSE-UI-261`, `PROSE-UI-266`). One write, so one undo takes it
    /// back.
    pub(super) fn set_default_font(&mut self, font: crate::message::DefaultFont) -> ProseOutcome {
        use crate::message::DefaultFont;
        let now = doc::read_defaults(&self.doc, &self.roots);
        let written = match font {
            DefaultFont::Body(family) if now.font_family != family => {
                doc::write_default_font(&self.doc, &family)
            }
            DefaultFont::Heading(family) if now.heading_font_family != family => {
                doc::write_heading_font(&self.doc, family.as_ref())
            }
            DefaultFont::Body(_) | DefaultFont::Heading(_) => return ProseOutcome::nothing(),
        };
        if let Err(e) = written {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }

    /// Write the defaults of a new document. The body takes the page serif
    /// and the headings the sans. Each body paragraph of the root takes its
    /// space after (`PROSE-UI-285`) and its first-line indent (`PROSE-UI-352`),
    /// and each margin 2.5 cm (`PROSE-UI-304`). A split carries both to each
    /// new paragraph (`PROSE-038`). The write is the document's opening,
    /// so an undo never retracts it (`CommitOrigin::Load`). It is an ordinary
    /// edit, never the scaffold, so no schema version moves.
    pub(super) fn seed_new_document(&mut self) -> ProseOutcome {
        let body = ambre_core::FontFamily::Other(
            ambre_draw::BundledFamily::PageSerif.face_name().to_owned(),
        );
        if let Err(e) = doc::write_default_font(&self.doc, &body) {
            return Self::err_write(e);
        }
        if let Err(e) = doc::write_heading_font(&self.doc, Some(&ambre_core::FontFamily::Sans)) {
            return Self::err_write(e);
        }
        // The four margins of the mockup's page, on the format the scaffold
        // laid (`PROSE-UI-304`).
        let format = doc::PageFormat {
            margin_top: NEW_MARGIN,
            margin_bottom: NEW_MARGIN,
            margin_left: NEW_MARGIN,
            margin_right: NEW_MARGIN,
            ..doc::read_page_format(&self.doc, &self.roots)
        };
        if !doc::write_whole_page_format(&self.doc, format) {
            return ProseOutcome::refused(ProseRefusal::PageWithoutContent);
        }
        let tree = doc::blocks(&self.doc);
        for id in doc::roots(&tree) {
            if doc::block_type_of(&tree, &id) != Some(BlockType::Paragraph) {
                continue;
            }
            let written = doc::node_of(&tree, &id).map(|node| {
                node.insert(doc::NodeKey::SpaceAfter, f64::from(NEW_SPACE_AFTER.get()))
                    .and_then(|()| {
                        node.insert(doc::NodeKey::IndentFirst, f64::from(NEW_FIRST_INDENT.get()))
                    })
            });
            if let Some(Err(e)) = written {
                return Self::err_write(e);
            }
        }
        self.doc
            .set_next_commit_origin(ambre_core::crdt::CommitOrigin::Load.as_str());
        self.commit_with(Vec::new())
    }

    /// The defaults the document holds now: its fonts, its size, its line
    /// height. A read for the panel and for a test.
    #[must_use]
    pub fn defaults(&self) -> doc::DocDefaults {
        doc::read_defaults(&self.doc, &self.roots)
    }
}

/// The unit tests of the `selection` module.
#[cfg(test)]
#[path = "selection_tests.rs"]
pub(crate) mod tests;
