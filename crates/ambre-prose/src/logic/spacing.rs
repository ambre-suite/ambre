//! The space after the paragraphs of a new document
//! (`features/ambre-spec-prose-page-rendering.md section 3`, the defaults of
//! a new document).
//!
//! The style Body carries it, so a paragraph stores none of its own
//! (`PROSE-UI-285`). Three places read Body and stand tight all the same: a
//! cell, a note and a band. Each stores a space of zero (`PROSE-UI-738`).
//! A document an earlier release created holds the space on each paragraph,
//! and keeps it there.

use ambre_core::{PrintLength, Pt};
use loro::TreeID;

use super::ProseState;
use super::lists::parent_of;
use crate::logic::document::sheet::{
    EntryWrite, StyleSheet, read_sheet, style_of_block, write_entry,
};
use crate::logic::document::{self, BuiltInStyle, NodeKey, WriteError};
use crate::message::{
    BlockType, ParagraphField, ParagraphStyle, SameStyleGap, SourceProperty, StyleId,
};

/// The space after each body paragraph of a new document: 9 points. The
/// office formats store a print length, and 9 points draw as 12 CSS pixels
/// at 96 DPI (`PROSE-UI-285`).
pub(super) const NEW_SPACE_AFTER: PrintLength<Pt> = PrintLength::<Pt>::new(9.0);

/// The space after a heading made from a body paragraph of a new document:
/// 10.5 points. It draws the 14 CSS pixels the mockup sets under its heading
/// (`PROSE-UI-394`).
pub(super) const NEW_HEADING_SPACE_AFTER: PrintLength<Pt> = PrintLength::<Pt>::new(10.5);

/// The spacing a built-in style gives its paragraphs in a new document.
#[derive(Clone, Copy, Debug)]
pub(super) struct StyleSpace {
    style: BuiltInStyle,
    spacing: Spacing,
}

/// What one of those entries sets.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Spacing {
    /// The space after each paragraph.
    After(PrintLength<Pt>),
    /// No space between two paragraphs of the style. The space after the
    /// last one is that of Body (`PROSE-UI-752`).
    Closed,
}

impl Spacing {
    /// The spacing an entry holds, when it holds one.
    fn of(paragraph: &ParagraphStyle) -> Option<Self> {
        match (paragraph.space_after, paragraph.same_style_gap) {
            (Some(space), _) => Some(Self::After(space)),
            (None, Some(SameStyleGap::Closed)) => Some(Self::Closed),
            (None, _) => None,
        }
    }

    fn field(self) -> ParagraphField {
        match self {
            Self::After(_) => ParagraphField::SpaceAfter,
            Self::Closed => ParagraphField::SameStyleGap,
        }
    }

    fn as_paragraph(self) -> ParagraphStyle {
        match self {
            Self::After(space) => ParagraphStyle {
                space_after: Some(space),
                ..ParagraphStyle::default()
            },
            Self::Closed => ParagraphStyle {
                same_style_gap: Some(SameStyleGap::Closed),
                ..ParagraphStyle::default()
            },
        }
    }
}

/// The spacing each built-in style of a new document gives. The style gives
/// it, so no paragraph stores one its user never set (`PROSE-UI-748`).
pub(super) fn new_style_spaces() -> impl Iterator<Item = StyleSpace> {
    BuiltInStyle::ALL.into_iter().map(|style| StyleSpace {
        style,
        spacing: match style {
            BuiltInStyle::Heading(_) => Spacing::After(NEW_HEADING_SPACE_AFTER),
            BuiltInStyle::Body | BuiltInStyle::Code | BuiltInStyle::Quote => {
                Spacing::After(NEW_SPACE_AFTER)
            }
            BuiltInStyle::List => Spacing::Closed,
        },
    })
}

/// The space a block shows below it, and what the block was, before a
/// command changes its kind.
#[derive(Clone, Copy, Debug)]
pub(super) struct SpaceBefore {
    shown: Option<PrintLength<Pt>>,
    kind: Option<BlockType>,
}

/// The name of the built-in body style.
fn body_name() -> StyleId {
    StyleId::new(BuiltInStyle::Body.name().to_owned())
}

/// The entry a new document, or an edit of the user, stores for Body.
fn body_entry() -> StyleId {
    super::styles::override_key(BuiltInStyle::Body)
}

/// The space after that `sheet` gives a body paragraph from the entry of
/// Ambre. A style of a file in the place of Body answers `None`: the file
/// then says how its cells and its notes stand.
fn own_body_space(sheet: &StyleSheet) -> Option<PrintLength<Pt>> {
    sheet
        .override_entry(BuiltInStyle::Body)
        .filter(|(id, _)| **id == body_entry())
        .and_then(|(_, style)| style.paragraph.space_after)
}

impl ProseState {
    /// The named styles of the document, read once for a command.
    pub(super) fn sheet(&self) -> StyleSheet {
        read_sheet(&self.doc, &self.roots)
    }

    /// Take the spacing off each entry Ambre stores for a built-in, and answer
    /// them. A file that states its own spacing replaces them. A document
    /// whose Body gives no space holds none to take.
    pub(super) fn take_style_spaces(&self) -> Result<Vec<StyleSpace>, WriteError> {
        let sheet = self.sheet();
        if own_body_space(&sheet).is_none() {
            return Ok(Vec::new());
        }
        let mut taken = Vec::new();
        for style in BuiltInStyle::ALL {
            let id = super::styles::override_key(style);
            let entry = sheet.get(&id).filter(|entry| !entry.is_deleted());
            if let Some(spacing) = entry.and_then(|entry| Spacing::of(&entry.paragraph)) {
                let field = [SourceProperty::Paragraph(spacing.field())];
                write_entry(&self.doc, &id, EntryWrite::Reset(&field))?;
                taken.push(StyleSpace { style, spacing });
            }
        }
        Ok(taken)
    }

    /// Write the spacing of the paragraphs of these built-in styles. The
    /// entry of List names Body as its parent, so its edit view says where
    /// the rest comes from.
    pub(super) fn write_style_spaces(
        &self,
        spaces: impl IntoIterator<Item = StyleSpace>,
    ) -> Result<(), WriteError> {
        for StyleSpace { style, spacing } in spaces {
            let entry = super::styles::override_key(style);
            write_entry(&self.doc, &entry, EntryWrite::Overrides(style))?;
            write_entry(
                &self.doc,
                &entry,
                EntryWrite::Paragraph(&spacing.as_paragraph()),
            )?;
            if style == BuiltInStyle::List {
                write_entry(&self.doc, &entry, EntryWrite::Parent(&body_name()))?;
            }
        }
        Ok(())
    }

    /// The space after that Body gives a paragraph, from any style.
    pub(super) fn body_space(&self) -> Option<PrintLength<Pt>> {
        self.sheet().paragraph_of(&body_name()).space_after
    }

    /// The space a new paragraph of a cell, a note or a band stores, so the
    /// space of Body does not reach it (`PROSE-UI-738`). `None` when Body
    /// gives none, and the paragraph then stores nothing.
    pub(super) fn tight_space(&self) -> Option<PrintLength<Pt>> {
        own_body_space(&self.sheet()).map(|_| PrintLength::<Pt>::ZERO)
    }

    /// Store the space of a new paragraph or list item that a cell holds, at
    /// any depth (`PROSE-UI-738`). A block of the body flow stores none.
    pub(super) fn tighten_in_cell(&self, id: &TreeID) -> Result<(), WriteError> {
        let tree = document::blocks(&self.doc);
        if !matches!(
            document::block_type_of(&tree, id),
            Some(BlockType::Paragraph | BlockType::ListItem)
        ) {
            return Ok(());
        }
        let in_cell = std::iter::successors(parent_of(&tree, id), |at| parent_of(&tree, at))
            .any(|at| document::block_type_of(&tree, &at) == Some(BlockType::TableCell));
        if !in_cell {
            return Ok(());
        }
        write_tight(&self.doc, id, self.tight_space())
    }

    /// Take off the space a new cell gave its paragraph, for a style of a
    /// file that says its own.
    pub(super) fn loosen(&self, id: &TreeID) -> Result<(), WriteError> {
        let tree = document::blocks(&self.doc);
        match document::node_of(&tree, id) {
            Some(node) => document::sheet::delete_key(&node, NodeKey::SpaceAfter),
            None => Ok(()),
        }
    }

    /// What `id` shows below it now, for [`Self::settle_space`].
    pub(super) fn space_before_change(&self, id: &TreeID, sheet: &StyleSheet) -> SpaceBefore {
        let tree = document::blocks(&self.doc);
        SpaceBefore {
            shown: self.space_shown(id, sheet),
            kind: document::block_type_of(&tree, id),
        }
    }

    fn space_given(&self, id: &TreeID, sheet: &StyleSheet) -> Option<PrintLength<Pt>> {
        let tree = document::blocks(&self.doc);
        style_of_block(&tree, id).and_then(|style| sheet.paragraph_of(&style).space_after)
    }

    /// The space after `id`: its own, else that of its style.
    pub(super) fn space_shown(&self, id: &TreeID, sheet: &StyleSheet) -> Option<PrintLength<Pt>> {
        document::read_paragraph_style(&document::blocks(&self.doc), id)
            .space_after
            .or_else(|| self.space_given(id, sheet))
    }

    /// Keep the space after `id` once a command changed its kind
    /// (`PROSE-UI-394`). The default of the body becomes that of a heading,
    /// and back. A block stores none that its style gives, which is every kind
    /// of a new document (`PROSE-UI-748`). In a document whose Body alone gives
    /// a space, a heading and a quote store the space they had.
    pub(super) fn settle_space(
        &self,
        id: &TreeID,
        sheet: &StyleSheet,
        was: SpaceBefore,
    ) -> Result<(), WriteError> {
        let tree = document::blocks(&self.doc);
        let Some(node) = document::node_of(&tree, id) else {
            return Ok(());
        };
        let own = document::read_paragraph_style(&tree, id).space_after;
        let from_body = own_body_space(sheet).is_some();
        if own.is_none() && !from_body {
            return Ok(());
        }
        let given = self.space_given(id, sheet);
        if own.is_none() && given.is_some() {
            return Ok(());
        }
        let now = document::block_type_of(&tree, id);
        let turned = |to| now == Some(to) && was.kind != Some(to);
        let wanted = if turned(BlockType::Heading) && was.shown == Some(NEW_SPACE_AFTER) {
            Some(NEW_HEADING_SPACE_AFTER)
        } else if was.kind == Some(BlockType::Heading)
            && now != Some(BlockType::Heading)
            && was.shown == Some(NEW_HEADING_SPACE_AFTER)
        {
            Some(NEW_SPACE_AFTER)
        } else {
            was.shown
        };
        match wanted {
            Some(_) if from_body && wanted == given => {
                document::sheet::delete_key(&node, NodeKey::SpaceAfter)
            }
            Some(space) => {
                node.insert(NodeKey::SpaceAfter, f64::from(space.get()))?;
                Ok(())
            }
            None => Ok(()),
        }
    }
}

/// Store `space` below the new paragraph `id`, when there is one to store.
pub(super) fn write_tight(
    doc: &loro::LoroDoc,
    id: &TreeID,
    space: Option<PrintLength<Pt>>,
) -> Result<(), WriteError> {
    let Some(space) = space else {
        return Ok(());
    };
    let tree = document::blocks(doc);
    if let Some(node) = document::node_of(&tree, id) {
        node.insert(NodeKey::SpaceAfter, f64::from(space.get()))?;
    }
    Ok(())
}

/// The unit tests of the `spacing` module.
#[cfg(test)]
#[path = "spacing_tests.rs"]
mod tests;
