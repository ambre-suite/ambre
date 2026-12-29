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

use crate::logic::document;
use crate::logic::document::mark::{self, MarkRoot};
use crate::logic::outcome::{ProseOutcome, block_id, tree_id};
use crate::message::{BlockId, BlockType, ParagraphStyle, ProseRefusal};
use crate::message::{DocChar, IndentStep, ListEdit, MarkKey, MarkValue, ParagraphKind};
use ambre_core::crdt::CrdtName as _;
use ambre_core::index::{Pos, Span};
use ambre_core::{PrintLength, Pt};

use super::ProseState;
use super::lists::{parent_of, previous_sibling};

/// The four margins of a new document: 2.5 cm, a metric value 0.4 mm short
/// of the inch of Word and Google Docs (`PROSE-UI-304`).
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
const VALUE_KEYS: [MarkRoot; 6] = [
    MarkRoot::Ink,
    MarkRoot::Highlight,
    MarkRoot::FontSize,
    MarkRoot::FontFamily,
    MarkRoot::Link,
    MarkRoot::CharStyle,
];

/// The block type a kind writes.
pub(super) fn type_of(kind: ParagraphKind) -> BlockType {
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
        let Some(root) = MarkRoot::exactly(key).filter(|root| VALUE_KEYS.contains(root)) else {
            return ProseOutcome::refused(ProseRefusal::UnknownMark(key.clone()));
        };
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
        // A run names a live character style of the document, or none
        // (`PROSE-STYLE-010`).
        if key.as_str() == MarkRoot::CharStyle.as_str()
            && let Some(id) = &stored
        {
            let sheet = document::sheet::read_sheet(&self.doc, &self.roots);
            let named = crate::message::StyleId::new(id.as_str().to_owned());
            if sheet.get(&named).is_none_or(|style| {
                style.kind != document::sheet::StyleKind::Character || style.is_deleted()
            }) {
                return Self::err_bad_range();
            }
        }
        let spans: Vec<_> = self
            .selected_spans(anchor, focus)
            .into_iter()
            .filter(|(_, span)| !span.is_empty())
            .collect();
        if spans.is_empty() {
            return Self::err_bad_range();
        }
        let stored = stored.map(|value| ambre_core::Opaque::new(value.as_str().to_owned()));
        for (block, span) in spans {
            if let Err(refused) = self.write_span(&tree_id(block), span, &[(root, stored.as_ref())])
            {
                return refused;
            }
        }
        let links = if key.as_str() == MarkRoot::Link.as_str() {
            vec![crate::message::ProseEvent::LinksUpdated {
                links: crate::logic::document::link::links(&self.doc, &self.roots),
            }]
        } else {
            Vec::new()
        };
        self.commit_with(links)
    }

    /// Write the marks pressed at a caret over the text typed there. The
    /// caller commits (`PROSE-FEAT-522`).
    pub(super) fn write_held(
        &self,
        id: &TreeID,
        typed: Span<DocChar>,
        held: crate::message::HeldMarks,
    ) -> Result<(), ProseOutcome> {
        if typed.is_empty() {
            return Ok(());
        }
        for (root, action) in held.iter() {
            self.write_flag(id, typed, root, action)?;
        }
        Ok(())
    }

    /// Write each mark of `writes` over one span of one block, or take it off
    /// with `None`. The caller checked each value, and commits.
    ///
    /// Every command that marks a selection writes through here.
    pub(super) fn write_span(
        &self,
        id: &TreeID,
        range: Span<DocChar>,
        writes: &[(
            MarkRoot,
            Option<&ambre_core::Opaque<document::style::StoredMarkValues>>,
        )],
    ) -> Result<(), ProseOutcome> {
        let span = super::marks::ordered(range);
        let (start, end) = (span.start.to_usize(), span.end.to_usize());
        let Some(body) = self.body_of(id) else {
            return Err(Self::err_no_block(id));
        };
        if end > body.len_unicode() {
            return Err(Self::err_bad_range());
        }
        for (root, value) in writes {
            match value {
                Some(value) => body.mark(start..end, root.as_str(), value.as_str()),
                None => body.unmark(start..end, root.as_str()),
            }
            .map_err(Self::err_write)?;
        }
        Ok(())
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
        // A band is aligned by its register, and the page reads no alignment
        // from its paragraph (`PROSE-FEAT-171`). It holds its own selection,
        // so it is the one block of the range.
        if let ([(block, _)], Some(align)) = (blocks.as_slice(), style.align) {
            let id = tree_id(*block);
            if document::read_bands(&self.doc, &self.roots).holds(&id) {
                return self.set_band_align(&id, align);
            }
        }
        let tree = document::blocks(&self.doc);
        let mut wrote = false;
        for (block, _) in blocks {
            let id = tree_id(block);
            let Some(node) = document::node_of(&tree, &id) else {
                return Self::err_no_block(&id);
            };
            let changed = document::changed_paragraph_style(
                &document::read_paragraph_style(&tree, &id),
                style,
            );
            if changed.is_empty() {
                continue;
            }
            if let Err(e) = document::write_paragraph_style(&node, &changed) {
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
        let tree = document::blocks(&self.doc);
        // The paragraph style control turns these three into one another.
        let targets = self.styled_blocks(anchor, focus);
        if targets.is_empty() {
            return Self::err_bad_range();
        }
        if let Err(refused) = Self::check_nesting(&tree, &targets, type_of(kind)) {
            return refused;
        }
        let sheet = self.sheet();
        for (id, _) in &targets {
            // The style List says nothing of the marker, so an item keeps
            // its own (`PROSE-STYLE-087`).
            let kind = match kind {
                ParagraphKind::List(_) => document::sheet::list_style_resolved(&tree, &sheet, id)
                    .map_or(kind, ParagraphKind::List),
                kind => kind,
            };
            let was = self.space_before_change(id, &sheet);
            let written = Self::release_children(&tree, id, kind)
                .and_then(|()| Self::write_kind(&tree, id, kind))
                .and_then(|()| self.settle_space(id, &sheet, was));
            if let Err(e) = written {
                return Self::err_write(e);
            }
        }
        self.commit_with(Vec::new())
    }

    /// Make every block a selection covers a heading of `level`, or a body
    /// paragraph when each one is that heading already (`PROSE-UI-588`).
    ///
    /// The document decides, and not the view: a second press leaves before
    /// the view hears what the first one did.
    pub(super) fn toggle_selection_heading(
        &mut self,
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        level: crate::message::HeadingLevel,
    ) -> ProseOutcome {
        let heading = ParagraphKind::Heading(level);
        let mut targets = self.styled_blocks(anchor, focus).into_iter();
        let kind = if targets.all(|(id, _)| self.paragraph_kind_of(&block_id(id)) == Some(heading))
        {
            ParagraphKind::Body
        } else {
            heading
        };
        self.set_selection_kind(anchor, focus, kind)
    }

    /// Put every block a selection covers in a list, or take its items out,
    /// in one commit. The style a person picked for a block stays
    /// (`PROSE-STYLE-087`).
    pub(super) fn set_selection_list(
        &mut self,
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        edit: ListEdit,
    ) -> ProseOutcome {
        let tree = document::blocks(&self.doc);
        let mut targets = self.styled_blocks(anchor, focus);
        if targets.is_empty() {
            return Self::err_bad_range();
        }
        // The document says whether the press gives the list or takes it off
        // (`PROSE-UI-761`).
        let on = match edit {
            ListEdit::On { style, marker } => Some((style, marker)),
            ListEdit::Off => None,
            ListEdit::Toggle(style) => {
                let is_one = |(id, _): &(TreeID, _)| {
                    matches!(
                        self.paragraph_kind_of(&block_id(*id)),
                        Some(ParagraphKind::List(held)) if held.is_kind_of(style)
                    )
                };
                (!targets.iter().all(is_one)).then_some((style, None))
            }
        };
        match on {
            Some(_) => {
                if let Err(refused) = Self::check_nesting(&tree, &targets, BlockType::ListItem) {
                    return refused;
                }
            }
            None => {
                targets.retain(|(id, _)| {
                    document::block_type_of(&tree, id) == Some(BlockType::ListItem)
                });
                if targets.is_empty() {
                    return ProseOutcome::nothing();
                }
            }
        }
        let sheet = self.sheet();
        for (id, _) in &targets {
            let was = self.space_before_change(id, &sheet);
            let written = match on {
                Some((style, marker)) => Self::enter_list(&tree, id, &sheet, style, marker),
                None => Self::leave_list(&tree, id, &sheet),
            };
            if let Err(e) = written.and_then(|()| self.settle_space(id, &sheet, was)) {
                return Self::err_write(e);
            }
        }
        self.commit_with(Vec::new())
    }

    /// Give every paragraph, heading and list item a selection covers the
    /// named style `style`, in one commit (`PROSE-UI-398`). A style the
    /// document does not hold is refused: the list offers none.
    pub(super) fn set_selection_style(
        &mut self,
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        style: &crate::message::StyleId,
    ) -> ProseOutcome {
        let sheet = document::sheet::read_sheet(&self.doc, &self.roots);
        if sheet.get(style).is_none_or(|named| {
            named.kind != document::sheet::StyleKind::Paragraph || named.is_deleted()
        }) {
            return Self::err_bad_range();
        }
        let numbering = sheet.numbering_of(style);
        let tree = document::blocks(&self.doc);
        let targets = self.styled_blocks(anchor, focus);
        if targets.is_empty() {
            return Self::err_bad_range();
        }
        if numbering.is_some()
            && let Err(refused) = Self::check_nesting(&tree, &targets, BlockType::ListItem)
        {
            return refused;
        }
        for (id, _) in &targets {
            if let Err(e) = Self::write_style_kind(&tree, id, style, numbering) {
                return Self::err_write(e);
            }
        }
        self.commit_with(Vec::new())
    }

    /// Refuse the whole command when the tree may not hold a block of type
    /// `wanted` where one of `targets` sits (`PROSE-095`).
    pub(super) fn check_nesting(
        tree: &loro::LoroTree,
        targets: &[(TreeID, Span<DocChar>)],
        wanted: BlockType,
    ) -> Result<(), ProseOutcome> {
        for (id, _) in targets {
            let parent = match tree.parent(*id) {
                Some(TreeParentId::Node(parent)) => Some(parent),
                Some(TreeParentId::Root) => None,
                _ => return Err(Self::err_no_block(id)),
            };
            if !document::nesting_allows(tree, parent, wanted) {
                return Err(Self::err_nesting());
            }
        }
        Ok(())
    }

    /// Name `style` on block `id`. A style that numbers makes the block a
    /// list item with no list kind of its own. The item then takes the
    /// numbering of the style (`PROSE-STYLE-040`). A style that does not
    /// makes a paragraph of an item with no list kind of its own
    /// (`PROSE-STYLE-041`).
    pub(super) fn write_style_kind(
        tree: &loro::LoroTree,
        id: &TreeID,
        style: &crate::message::StyleId,
        numbering: Option<crate::message::ListStyle>,
    ) -> Result<(), document::WriteError> {
        let node = document::node_of(tree, id).ok_or(document::WriteError::Refused(
            document::RefusalCause::BlockVanished,
        ))?;
        let is_item = document::block_type_of(tree, id) == Some(BlockType::ListItem);
        if numbering.is_some() {
            node.insert(
                document::NodeKey::Type,
                i64::from(BlockType::ListItem.code()),
            )?;
            if let Some(attrs) = document::attrs_read(tree, id) {
                for key in [
                    document::AttrKey::Level,
                    document::AttrKey::Marker,
                    document::AttrKey::Spelling,
                    document::AttrKey::Ticked,
                ] {
                    if attrs.contains(key) {
                        attrs.delete(key)?;
                    }
                }
            }
        } else if is_item && !document::sheet::has_own_list_kind(tree, id) {
            Self::release_children(tree, id, ParagraphKind::Body)?;
            node.insert(
                document::NodeKey::Type,
                i64::from(BlockType::Paragraph.code()),
            )?;
        }
        node.insert(document::NodeKey::Style, style.as_str())?;
        Ok(())
    }

    /// Move the blocks a list item holds just after it, in their order,
    /// unless `kind` is a list. A heading and a paragraph hold no block
    /// (`PROSE-UI-279`). The parent of the item held a list item, so it
    /// holds each child too.
    pub(super) fn release_children(
        tree: &loro::LoroTree,
        id: &TreeID,
        kind: ParagraphKind,
    ) -> Result<(), document::WriteError> {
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
    fn step_indent(&self, id: &TreeID, step: IndentStep) -> Result<Changed, document::WriteError> {
        let tree = document::blocks(&self.doc);
        let node = document::node_of(&tree, id).ok_or(document::WriteError::Refused(
            document::RefusalCause::BlockVanished,
        ))?;
        let held = document::read_paragraph_style(&tree, id);
        let left = held.indent_left.unwrap_or(PrintLength::ZERO);
        let moved = match step {
            IndentStep::In => left + INDENT_STEP,
            IndentStep::Out => (left - INDENT_STEP).max(PrintLength::ZERO),
        };
        let wanted = ParagraphStyle {
            indent_left: Some(moved),
            ..ParagraphStyle::default()
        };
        let changed = document::changed_paragraph_style(&held, &wanted);
        if changed.is_empty() {
            return Ok(Changed::Nothing);
        }
        document::write_paragraph_style(&node, &changed)?;
        Ok(Changed::Written)
    }

    /// One step in, first block first. An item whose block moved with an
    /// item before it in this gesture stays where its parent took it.
    fn indent_in(&self, blocks: &[TreeID]) -> Result<Changed, document::WriteError> {
        let tree = document::blocks(&self.doc);
        let mut moved: Vec<TreeID> = Vec::new();
        let mut changed = Changed::Nothing;
        for id in blocks {
            if document::block_type_of(&tree, id) != Some(BlockType::ListItem) {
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
                document::block_type_of(&tree, previous) == Some(BlockType::ListItem)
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
    /// their order. A top-level item leaves its list, and keeps a style its
    /// writer picked.
    fn indent_out(&self, blocks: &[TreeID]) -> Result<Changed, document::WriteError> {
        let tree = document::blocks(&self.doc);
        blocks
            .iter()
            .rev()
            .try_fold(Changed::Nothing, |changed, id| {
                if document::block_type_of(&tree, id) != Some(BlockType::ListItem) {
                    return Ok(changed.or(self.step_indent(id, IndentStep::Out)?));
                }
                match parent_of(&tree, id).filter(|parent| {
                    document::block_type_of(&tree, parent) == Some(BlockType::ListItem)
                }) {
                    Some(parent) => tree.mov_after(*id, parent)?,
                    None => Self::leave_list(&tree, id, &self.sheet())?,
                }
                Ok(Changed::Written)
            })
    }

    /// Write one block's type, its style name and the attributes of `kind`.
    ///
    /// The attribute map stays, and each key of another kind is deleted in
    /// it. A concurrent write to one key of the map is then never dropped
    /// with a fresh container.
    pub(super) fn write_kind(
        tree: &loro::LoroTree,
        id: &TreeID,
        kind: ParagraphKind,
    ) -> Result<(), document::WriteError> {
        let node = document::node_of(tree, id).ok_or(document::WriteError::Refused(
            document::RefusalCause::BlockVanished,
        ))?;
        node.insert(document::NodeKey::Type, i64::from(type_of(kind).code()))?;
        match kind {
            ParagraphKind::Quote => {
                node.insert(
                    document::NodeKey::Style,
                    document::BuiltInStyle::Quote.name(),
                )?;
            }
            _ => node.delete(document::NodeKey::Style)?,
        }
        let attrs = document::attrs_at(&node).ok_or(document::WriteError::Refused(
            document::RefusalCause::AttrMapRefused,
        ))?;
        match kind {
            ParagraphKind::Body | ParagraphKind::Quote => {
                for key in [
                    document::AttrKey::Level,
                    document::AttrKey::Marker,
                    document::AttrKey::Spelling,
                    document::AttrKey::Ticked,
                ] {
                    attrs.delete(key)?;
                }
            }
            ParagraphKind::Heading(level) => {
                attrs.insert(document::AttrKey::Level, i64::from(level.get()))?;
                for key in [
                    document::AttrKey::Marker,
                    document::AttrKey::Spelling,
                    document::AttrKey::Ticked,
                ] {
                    attrs.delete(key)?;
                }
            }
            ParagraphKind::List(style) => {
                Self::write_list_style(&attrs, style)?;
                attrs.delete(document::AttrKey::Level)?;
            }
        }
        Ok(())
    }

    /// Set the body font or the heading font of the document
    /// (`PROSE-UI-261`, `PROSE-UI-266`). One write, so one undo takes it
    /// back.
    pub(super) fn set_default_font(&mut self, font: crate::message::DefaultFont) -> ProseOutcome {
        use crate::message::DefaultFont;
        let now = document::read_defaults(&self.doc, &self.roots);
        let written = match font {
            DefaultFont::Body(family) if now.font_family != family => {
                document::write_default_font(&self.doc, &family)
            }
            DefaultFont::Heading(family) if now.heading_font_family != family => {
                document::write_heading_font(&self.doc, family.as_ref())
            }
            DefaultFont::Body(_) | DefaultFont::Heading(_) => return ProseOutcome::nothing(),
        };
        if let Err(e) = written {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }

    /// Write the defaults of a new document. The body takes the page serif
    /// and the headings the sans. The style Body takes the space after
    /// (`PROSE-UI-285`), and each margin 2.5 cm (`PROSE-UI-304`).
    /// No first-line indent is written (`PROSE-UI-352`).
    ///
    /// A paragraph stores no space of its own. The write is the document's
    /// opening, so an undo never retracts it (`CommitOrigin::Load`). It is an ordinary edit, never the scaffold, so
    /// no schema version moves.
    pub(super) fn seed_new_document(&mut self) -> ProseOutcome {
        let body = ambre_core::FontFamily::Other(
            ambre_draw::BundledFamily::PageSerif.face_name().to_owned(),
        );
        if let Err(e) = document::write_default_font(&self.doc, &body) {
            return Self::err_write(e);
        }
        if let Err(e) = document::write_heading_font(&self.doc, Some(&ambre_core::FontFamily::Sans))
        {
            return Self::err_write(e);
        }
        // The four margins of the mockup's page, on the format the scaffold
        // laid (`PROSE-UI-304`).
        let format = document::PageFormat {
            margin_top: NEW_MARGIN,
            margin_bottom: NEW_MARGIN,
            margin_left: NEW_MARGIN,
            margin_right: NEW_MARGIN,
            ..document::read_page_format(&self.doc, &self.roots)
        };
        if !document::write_whole_page_format(&self.doc, format) {
            return ProseOutcome::refused(ProseRefusal::PageWithoutContent);
        }
        if let Err(e) = self.write_style_spaces(super::spacing::new_style_spaces()) {
            return Self::err_write(e);
        }
        self.doc
            .set_next_commit_origin(ambre_core::crdt::CommitOrigin::Load.as_str());
        self.commit_with(Vec::new())
    }

    /// The defaults the document holds now: its fonts, its size, its line
    /// height. A read for the panel and for a test.
    #[must_use]
    pub fn defaults(&self) -> document::DocDefaults {
        document::read_defaults(&self.doc, &self.roots)
    }
}

/// The unit tests of the `selection` module.
#[cfg(test)]
#[path = "selection_tests.rs"]
pub(crate) mod tests;
