//! The style commands: make a style of the selection, edit one, update one to
//! match the selection, rename one and delete one
//! (`features/ambre-spec-prose-style-management.md`).
//!
//! Each command is one commit, so one undo takes it back (`PROSE-STYLE-009`).
//! A style is keyed by an id and carries its name, so a rename writes no block
//! (`PROSE-STYLE-001`). A deletion marks the entry and writes no block either:
//! the cascade skips a deleted style and reads on through its parent
//! (`PROSE-STYLE-003`).

use loro::{LoroText, TreeID};

use crate::logic::document;
use crate::logic::document::BuiltInStyle;
use crate::logic::document::sheet::{
    EntryWrite, MAX_STYLE_DEPTH, NamedStyle, StyleKind, StyleMarks, StyleNames, StyleSheet,
    field_key, is_style_mark, read_sheet, style_of_block, write_entry, write_named_style,
};
use crate::logic::outcome::{ProseOutcome, tree_id};
use crate::message::{
    BlockId, BlockType, DocChar, ParagraphField, ParagraphStyle, ProseRefusal, StyleEdit, StyleId,
    StyleRefusal,
};
use ambre_core::crdt::CrdtName as _;
use ambre_core::index::{Pos, Span};
use ambre_core::{Opaque, Uuid};

use super::ProseState;
use super::text::marked_runs;

/// What one block sets over its style (`PROSE-STYLE-043`). These are its own
/// paragraph fields and the marks over its whole text, where they differ
/// from the style.
#[derive(Clone, Debug, Default, PartialEq)]
struct OwnSettings {
    paragraph: ParagraphStyle,
    marks: StyleMarks,
}

impl OwnSettings {
    fn is_empty(&self) -> bool {
        self.paragraph.is_empty() && self.marks.is_empty()
    }
}

fn refused(refusal: StyleRefusal) -> ProseOutcome {
    ProseOutcome::refused(ProseRefusal::Style(refusal))
}

/// The paragraph fields `own` sets to a value other than `base`'s.
fn over(own: ParagraphStyle, base: ParagraphStyle) -> ParagraphStyle {
    fn keep<T: PartialEq>(own: Option<T>, base: Option<T>) -> Option<T> {
        own.filter(|value| base.as_ref() != Some(value))
    }
    ParagraphStyle {
        align: keep(own.align, base.align),
        indent_first: keep(own.indent_first, base.indent_first),
        indent_left: keep(own.indent_left, base.indent_left),
        indent_right: keep(own.indent_right, base.indent_right),
        space_before: keep(own.space_before, base.space_before),
        space_after: keep(own.space_after, base.space_after),
        line_height: keep(own.line_height, base.line_height),
        keep_together: keep(own.keep_together, base.keep_together),
        keep_with_next: keep(own.keep_with_next, base.keep_with_next),
        lone_lines: keep(own.lone_lines, base.lone_lines),
        same_style_gap: keep(own.same_style_gap, base.same_style_gap),
        // A list item's marker is the item's, never a field of a style.
        list_marker: None,
    }
}

/// Each paragraph field `style` sets.
pub(super) fn fields_set(style: &ParagraphStyle) -> Vec<ParagraphField> {
    ParagraphField::ALL
        .into_iter()
        .filter(|field| match field {
            ParagraphField::Align => style.align.is_some(),
            ParagraphField::IndentFirst => style.indent_first.is_some(),
            ParagraphField::IndentLeft => style.indent_left.is_some(),
            ParagraphField::IndentRight => style.indent_right.is_some(),
            ParagraphField::SpaceBefore => style.space_before.is_some(),
            ParagraphField::SpaceAfter => style.space_after.is_some(),
            ParagraphField::LineHeight => style.line_height.is_some(),
            ParagraphField::KeepTogether => style.keep_together.is_some(),
            ParagraphField::KeepWithNext => style.keep_with_next.is_some(),
            ParagraphField::LoneLines => style.lone_lines.is_some(),
            ParagraphField::SameStyleGap => style.same_style_gap.is_some(),
        })
        .collect()
}

/// The formatting marks every character of `span` carries with one value.
fn shared_marks(body: &LoroText, span: Span<DocChar>) -> StyleMarks {
    let runs = marked_runs(body, span);
    let as_marks = |run: &super::text::MarkedRun| -> StyleMarks {
        run.marks
            .iter()
            .filter(|(key, _)| is_style_mark(key))
            .filter_map(|(key, value)| match value {
                loro::LoroValue::String(text) => Some((key.clone(), Opaque::new(text.to_string()))),
                _ => None,
            })
            .collect()
    };
    let mut runs = runs.iter();
    let Some(first) = runs.next() else {
        return StyleMarks::new();
    };
    runs.fold(as_marks(first), |mut shared, run| {
        let marks = as_marks(run);
        shared.retain(|key, value| marks.get(key) == Some(value));
        shared
    })
}

/// `name` with no space at either end, as a style stores it.
fn trimmed(name: &Opaque<StyleNames>) -> Opaque<StyleNames> {
    Opaque::new(name.as_str().trim().to_owned())
}

/// The display name of a stored style: its name, else its id.
fn display_name(id: &StyleId, style: &NamedStyle) -> String {
    style
        .name
        .as_ref()
        .map_or_else(|| id.as_str().to_owned(), |name| name.as_str().to_owned())
}

/// Refuse an empty name, or the name of a live style other than `except`
/// (`PROSE-STYLE-049`, `PROSE-STYLE-063`).
fn check_name(
    sheet: &StyleSheet,
    name: &Opaque<StyleNames>,
    except: Option<&StyleId>,
) -> Result<(), StyleRefusal> {
    let name = name.as_str().trim();
    if name.is_empty() {
        return Err(StyleRefusal::EmptyName);
    }
    let taken = sheet.live().any(|(id, style)| {
        Some(id) != except && display_name(id, style).trim().eq_ignore_ascii_case(name)
    });
    if taken {
        return Err(StyleRefusal::NameTaken);
    }
    Ok(())
}

/// The kind of a style id: a built-in is a paragraph style.
pub(super) fn kind_of(sheet: &StyleSheet, id: &StyleId) -> Option<StyleKind> {
    if BuiltInStyle::of(id).is_some() {
        return Some(StyleKind::Paragraph);
    }
    sheet
        .get(id)
        .filter(|style| !style.is_deleted())
        .map(|style| style.kind)
}

/// The key Ambre stores its own entry of a built-in under. A style of a file
/// in the place of the same built-in has a lower id, so it wins
/// (`PROSE-FEAT-361`).
pub(super) fn override_key(built_in: BuiltInStyle) -> StyleId {
    StyleId::new(format!("o:{}", built_in.name()))
}

/// The stored entry an edit of `style` writes into, and the built-in it must
/// name when the edit mints it (`PROSE-STYLE-053`). A built-in with no live
/// override writes into the key `o:` and its name. Two peers that edit it at
/// once then write into one entry (`PROSE-STYLE-027`).
fn edit_target(
    sheet: &StyleSheet,
    style: &StyleId,
) -> Result<(StyleId, Option<BuiltInStyle>), StyleRefusal> {
    if let Some(built_in) = BuiltInStyle::of(style) {
        return Ok(match sheet.override_entry(built_in) {
            Some((id, _)) => (id.clone(), None),
            None => (override_key(built_in), Some(built_in)),
        });
    }
    match sheet.get(style) {
        Some(named) if !named.is_deleted() => Ok((style.clone(), None)),
        _ => Err(StyleRefusal::NoSuchStyle),
    }
}

/// Whether basing `target` on `parent` closes a cycle: the walk up from
/// `parent` meets `target` (`PROSE-STYLE-055`).
fn closes_cycle(sheet: &StyleSheet, target: &StyleId, parent: &StyleId) -> bool {
    let mut at = Some(parent.clone());
    for _ in 0..=MAX_STYLE_DEPTH {
        let Some(current) = at.take() else {
            return false;
        };
        if &current == target {
            return true;
        }
        at = sheet.get(&current).and_then(|style| style.based_on.clone());
    }
    false
}

impl ProseState {
    /// The paragraphs, headings and list items a selection covers, in order.
    pub(super) fn styled_blocks(
        &self,
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
    ) -> Vec<(TreeID, Span<DocChar>)> {
        let tree = document::blocks(&self.doc);
        self.block_spans(anchor, focus)
            .into_iter()
            .map(|(block, span)| (tree_id(block), span))
            .filter(|(id, _)| {
                matches!(
                    document::block_type_of(&tree, id),
                    Some(BlockType::Paragraph | BlockType::Heading | BlockType::ListItem)
                )
            })
            .collect()
    }

    /// What block `id` sets over the style `style` resolves to.
    fn own_settings(&self, id: &TreeID, style: &StyleId, sheet: &StyleSheet) -> OwnSettings {
        let tree = document::blocks(&self.doc);
        let paragraph = over(
            document::read_paragraph_style(&tree, id),
            sheet.paragraph_of(style),
        );
        let base = sheet.marks_of(style);
        let marks = self
            .body_of(id)
            .map(|body| shared_marks(&body, super::text::body_span(&body)))
            .unwrap_or_default()
            .into_iter()
            .filter(|(key, value)| base.get(key) != Some(value))
            .collect();
        OwnSettings { paragraph, marks }
    }

    /// Take `taken` off block `id`: each paragraph field it sets, and each
    /// mark over the whole text whose value it holds.
    fn take_off(&self, id: &TreeID, taken: &OwnSettings) -> Result<(), document::WriteError> {
        let tree = document::blocks(&self.doc);
        let Some(node) = document::node_of(&tree, id) else {
            return Ok(());
        };
        for field in fields_set(&taken.paragraph) {
            document::sheet::delete_key(&node, field_key(field))?;
        }
        let Some(body) = self.body_of(id) else {
            return Ok(());
        };
        let span = super::text::body_span(&body);
        let shared = shared_marks(&body, span);
        let (start, end) = (span.start.to_usize(), span.end.to_usize());
        for (key, value) in &taken.marks {
            if start < end && shared.get(key) == Some(value) {
                body.unmark(start..end, key.as_str())?;
            }
        }
        Ok(())
    }

    /// Make a style of the selection and give it to the selection, in one
    /// commit (`features/ambre-spec-prose-style-management.md section 1.3`).
    pub(super) fn create_style_from_selection(
        &mut self,
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        name: &Opaque<StyleNames>,
        kind: StyleKind,
    ) -> ProseOutcome {
        let sheet = read_sheet(&self.doc, &self.roots);
        if let Err(refusal) = check_name(&sheet, name, None) {
            return refused(refusal);
        }
        let blocks = self.styled_blocks(anchor, focus);
        let Some((first, first_span)) = blocks.first().copied() else {
            return Self::err_bad_range();
        };
        // An id no other peer mints, so two peers that make one name keep
        // two styles (`PROSE-STYLE-048`, `PROSE-STYLE-030`).
        let id = StyleId::new(format!("u:{}", self.ids.mint::<Uuid>().to_hyphenated()));
        let name = trimmed(name);
        let written = match kind {
            StyleKind::Paragraph => self.make_paragraph_style(&id, name, first, &blocks, &sheet),
            StyleKind::Character => {
                if blocks.len() != 1 || first_span.start == first_span.end {
                    return Self::err_bad_range();
                }
                self.make_character_style(&id, name, first, first_span)
            }
        };
        if let Err(e) = written {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }

    /// A paragraph style of what `first` sets over its style, based on that
    /// style, named on every block of the selection (`PROSE-STYLE-043` to
    /// `PROSE-STYLE-045`).
    fn make_paragraph_style(
        &self,
        id: &StyleId,
        name: Opaque<StyleNames>,
        first: TreeID,
        blocks: &[(TreeID, Span<DocChar>)],
        sheet: &StyleSheet,
    ) -> Result<(), document::WriteError> {
        let tree = document::blocks(&self.doc);
        let parent = style_of_block(&tree, &first);
        let own = parent
            .as_ref()
            .map(|parent| self.own_settings(&first, parent, sheet))
            .unwrap_or_default();
        write_named_style(
            &self.doc,
            id,
            &NamedStyle {
                name: Some(name),
                kind: StyleKind::Paragraph,
                based_on: parent,
                paragraph: own.paragraph,
                marks: own.marks.clone(),
                ..NamedStyle::default()
            },
        )?;
        for (block, _) in blocks {
            if let Some(node) = document::node_of(&tree, block) {
                node.insert(document::NodeKey::Style, id.as_str())?;
            }
            self.take_off(block, &own)?;
        }
        Ok(())
    }

    /// A character style of the marks the whole range shares, named on the
    /// range (`PROSE-STYLE-046`, `PROSE-STYLE-047`).
    fn make_character_style(
        &self,
        id: &StyleId,
        name: Opaque<StyleNames>,
        block: TreeID,
        span: Span<DocChar>,
    ) -> Result<(), document::WriteError> {
        let Some(body) = self.body_of(&block) else {
            return Ok(());
        };
        let marks = shared_marks(&body, span);
        write_named_style(
            &self.doc,
            id,
            &NamedStyle {
                name: Some(name),
                kind: StyleKind::Character,
                marks: marks.clone(),
                ..NamedStyle::default()
            },
        )?;
        let (start, end) = (span.start.to_usize(), span.end.to_usize());
        body.mark(
            start..end,
            crate::message::mark::MarkRoot::CharStyle.as_str(),
            id.as_str(),
        )?;
        for key in marks.keys() {
            body.unmark(start..end, key.as_str())?;
        }
        Ok(())
    }

    /// Write one field of a style, or take one back
    /// (`features/ambre-spec-prose-style-management.md section 1.4`).
    pub(super) fn edit_style(&mut self, style: &StyleId, edit: &StyleEdit) -> ProseOutcome {
        let sheet = read_sheet(&self.doc, &self.roots);
        let (target, minted) = match edit_target(&sheet, style) {
            Ok(found) => found,
            Err(refusal) => return refused(refusal),
        };
        let kind = if minted.is_some() {
            StyleKind::Paragraph
        } else {
            sheet
                .get(&target)
                .map_or(StyleKind::Paragraph, |named| named.kind)
        };
        let canonical;
        let write = match edit {
            StyleEdit::SetParagraph(paragraph) => EntryWrite::Paragraph(paragraph),
            StyleEdit::SetMark { key, value } => {
                if !is_style_mark(key) {
                    return refused(StyleRefusal::NotAFormat);
                }
                let raw = value.as_ref().map(crate::message::MarkValue::as_str);
                match document::mark::validate_value(key, raw) {
                    Ok(value) => canonical = Opaque::new(value.as_str().to_owned()),
                    Err(_) => {
                        return ProseOutcome::refused(ProseRefusal::BadMarkValue {
                            key: key.clone(),
                            value: raw.unwrap_or_default().to_owned(),
                        });
                    }
                }
                EntryWrite::Mark(key, &canonical)
            }
            StyleEdit::Reset(properties) => EntryWrite::Reset(properties),
            StyleEdit::SetParent(parent) => {
                if kind_of(&sheet, parent) != Some(kind) {
                    return refused(StyleRefusal::OtherKind);
                }
                if closes_cycle(&sheet, &target, parent) {
                    return refused(StyleRefusal::Cycle);
                }
                EntryWrite::Parent(parent)
            }
            StyleEdit::SetNext(next) => {
                if kind != StyleKind::Paragraph
                    || next
                        .as_ref()
                        .is_some_and(|next| kind_of(&sheet, next) != Some(StyleKind::Paragraph))
                {
                    return refused(StyleRefusal::OtherKind);
                }
                EntryWrite::Next(next.as_ref())
            }
            StyleEdit::SetNumbering(numbering) => {
                if kind != StyleKind::Paragraph {
                    return refused(StyleRefusal::OtherKind);
                }
                EntryWrite::Numbering(*numbering)
            }
        };
        if let Some(built_in) = minted
            && let Err(e) = write_entry(&self.doc, &target, EntryWrite::Overrides(built_in))
        {
            return Self::err_write(e);
        }
        if let Err(e) = write_entry(&self.doc, &target, write) {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }

    /// Move what the first block of a selection sets over its style into
    /// that style. Each block of the selection that names the style then
    /// loses it (`features/ambre-spec-prose-style-management.md section 1.5`).
    pub(super) fn update_style_to_match(
        &mut self,
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
    ) -> ProseOutcome {
        let sheet = read_sheet(&self.doc, &self.roots);
        let blocks = self.styled_blocks(anchor, focus);
        let tree = document::blocks(&self.doc);
        let Some(((first, _), style)) = blocks
            .first()
            .and_then(|first| Some((*first, style_of_block(&tree, &first.0)?)))
        else {
            return Self::err_bad_range();
        };
        let own = self.own_settings(&first, &style, &sheet);
        if own.is_empty() {
            return refused(StyleRefusal::NothingToMatch);
        }
        let (target, minted) = match edit_target(&sheet, &style) {
            Ok(found) => found,
            Err(refusal) => return refused(refusal),
        };
        let written = (|| -> Result<(), document::WriteError> {
            if let Some(built_in) = minted {
                write_entry(&self.doc, &target, EntryWrite::Overrides(built_in))?;
            }
            if !own.paragraph.is_empty() {
                write_entry(&self.doc, &target, EntryWrite::Paragraph(&own.paragraph))?;
            }
            for (key, value) in &own.marks {
                write_entry(&self.doc, &target, EntryWrite::Mark(key, value))?;
            }
            for (block, _) in &blocks {
                if style_of_block(&tree, block).as_ref() == Some(&style) {
                    self.take_off(block, &own)?;
                }
            }
            Ok(())
        })();
        if let Err(e) = written {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }

    /// Write the name of a stored style, and nothing else
    /// (`features/ambre-spec-prose-style-management.md section 1.6`).
    pub(super) fn rename_style(
        &mut self,
        style: &StyleId,
        name: &Opaque<StyleNames>,
    ) -> ProseOutcome {
        let sheet = read_sheet(&self.doc, &self.roots);
        if BuiltInStyle::of(style).is_some()
            || sheet
                .get(style)
                .is_some_and(|named| named.overrides.is_some())
        {
            return refused(StyleRefusal::BuiltIn);
        }
        if sheet.get(style).is_none_or(NamedStyle::is_deleted) {
            return refused(StyleRefusal::NoSuchStyle);
        }
        if let Err(refusal) = check_name(&sheet, name, Some(style)) {
            return refused(refusal);
        }
        if let Err(e) = write_entry(&self.doc, style, EntryWrite::Name(&trimmed(name))) {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }

    /// Mark a stored style deleted, and write no block. A built-in name
    /// deletes the style that takes its place, which gives the built-in its
    /// settings back (`features/ambre-spec-prose-style-management.md section 1.7`).
    pub(super) fn delete_style(&mut self, style: &StyleId) -> ProseOutcome {
        let sheet = read_sheet(&self.doc, &self.roots);
        let target = match BuiltInStyle::of(style) {
            Some(built_in) => match sheet.override_entry(built_in) {
                Some((id, _)) => id.clone(),
                None => return refused(StyleRefusal::BuiltIn),
            },
            None if sheet.get(style).is_some_and(|named| !named.is_deleted()) => style.clone(),
            None => return refused(StyleRefusal::NoSuchStyle),
        };
        let restyled = self.blocks_naming(style);
        let name = sheet.get(&target).and_then(|entry| entry.name.clone());
        let peer = ambre_core::PeerId::new(self.doc.peer_id());
        if let Err(e) = write_entry(&self.doc, &target, EntryWrite::Deleted(peer)) {
            return Self::err_write(e);
        }
        let gone = crate::message::StyleGone {
            style: style.clone(),
            stored: target,
            name,
            restyled,
        };
        self.commit_with(vec![crate::message::ProseEvent::StyleDeleted(Box::new(
            gone,
        ))])
    }

    /// Take the deletion marker off stored entry `style`, as the Undo of the
    /// notice does (`PROSE-STYLE-066`). An entry that is live, or whose
    /// place another live entry took since, stays as it is.
    pub(super) fn restore_style(&mut self, style: &StyleId) -> ProseOutcome {
        let sheet = read_sheet(&self.doc, &self.roots);
        let Some(entry) = sheet.get(style).filter(|entry| entry.is_deleted()) else {
            return refused(StyleRefusal::NoSuchStyle);
        };
        // Two live entries in the place of one built-in, or two live styles
        // of one name, would make the cascade pick one (`PROSE-STYLE-011`).
        let taken = match entry.overrides {
            Some(built_in) => sheet.override_entry(built_in).is_some(),
            None => entry
                .name
                .as_ref()
                .is_some_and(|name| check_name(&sheet, &trimmed(name), Some(style)).is_err()),
        };
        if taken {
            return refused(StyleRefusal::NameTaken);
        }
        if let Err(e) = write_entry(&self.doc, style, EntryWrite::Restored) {
            return Self::err_write(e);
        }
        self.commit_with(Vec::new())
    }

    /// The count of paragraphs that name `style`: as their paragraph style,
    /// or in the character style of one of their runs.
    fn blocks_naming(&self, style: &StyleId) -> ambre_core::Count<crate::message::Paragraphs> {
        let tree = document::blocks(&self.doc);
        let cs = crate::message::mark::MarkRoot::CharStyle.as_str();
        let count = document::flow(&tree)
            .into_iter()
            .filter(|id| {
                document::sheet::style_of_block(&tree, id).as_ref() == Some(style)
                    || self.body_of(id).is_some_and(|body| {
                        marked_runs(&body, super::text::body_span(&body))
                            .iter()
                            .flat_map(|run| run.marks.iter())
                            .any(|(key, value)| {
                                key.as_str() == cs
                                    && matches!(value, loro::LoroValue::String(id) if id.as_str() == style.as_str())
                            })
                    })
            })
            .count();
        ambre_core::Count::of(count)
    }

    /// The next style a split at the end of block `id` opens, when its style
    /// names a live one (`PROSE-STYLE-072`, `PROSE-STYLE-073`). The field is
    /// read on the style alone, never through its parents (`PROSE-STYLE-007`).
    pub(super) fn next_style_of(&self, id: &TreeID) -> Option<StyleId> {
        let tree = document::blocks(&self.doc);
        let sheet = read_sheet(&self.doc, &self.roots);
        let own = document::style_of(&tree, id)?;
        let next = sheet
            .get(&own)
            .filter(|named| !named.is_deleted())?
            .next
            .clone()?;
        // A paragraph takes a stored style, or the body style. A heading or
        // a code block is a block type a split does not change into.
        match BuiltInStyle::of(&next) {
            Some(BuiltInStyle::Body) => Some(next),
            Some(_) => None,
            None => (kind_of(&sheet, &next) == Some(StyleKind::Paragraph)).then_some(next),
        }
    }
}

impl ProseState {
    /// The values style `style` resolves to, folded as the panel reads a
    /// selection, so the edit view feeds them to the same controls. It
    /// writes nothing.
    pub(super) fn read_style(&self, style: &StyleId) -> ProseOutcome {
        let sheet = read_sheet(&self.doc, &self.roots);
        let Some(kind) = kind_of(&sheet, style) else {
            return ProseOutcome::refused(ProseRefusal::Style(StyleRefusal::NoSuchStyle));
        };
        let entry =
            BuiltInStyle::of(style).map_or_else(|| sheet.get(style), |b| sheet.override_of(b));
        let paragraph = sheet.paragraph_of(style);
        let mut fold = super::marks::MarkFold::default();
        fold.take_block(
            &paragraph,
            super::marks::PageBreaks {
                lone_lines: paragraph.lone_lines.unwrap_or_default(),
                keep_together: paragraph.keep_together.unwrap_or_default(),
                keep_with_next: paragraph.keep_with_next.unwrap_or_default(),
            },
            None,
            Some(style.clone()),
        );
        let defaults = document::read_defaults(&self.doc, &self.roots);
        fold.take(&super::shown::marks_of_style(style, &sheet, &defaults));
        let marks = fold.finish();
        let mut outcome = ProseOutcome::nothing();
        outcome
            .display
            .push(crate::message::ProseEvent::StyleValues(Box::new(
                crate::message::StyleShown {
                    style: style.clone(),
                    kind,
                    parent: entry.and_then(|e| e.based_on.clone()),
                    next: entry.and_then(|e| e.next.clone()),
                    stored: match BuiltInStyle::of(style) {
                        Some(built_in) => sheet.override_entry(built_in).map(|(id, _)| id.clone()),
                        None => Some(style.clone()),
                    },
                    marks,
                    sources: self.style_sources(style),
                },
            )));
        outcome
    }

    /// Whether Update to match can run over a selection: its first block
    /// sets something over its style (`PROSE-STYLE-059`).
    pub(super) fn matchable(
        &self,
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
    ) -> ambre_core::Availability {
        let sheet = read_sheet(&self.doc, &self.roots);
        let tree = document::blocks(&self.doc);
        let own = self
            .styled_blocks(anchor, focus)
            .first()
            .and_then(|first| Some((*first, style_of_block(&tree, &first.0)?)))
            .map(|((first, _), style)| self.own_settings(&first, &style, &sheet));
        match own {
            Some(own) if !own.is_empty() => ambre_core::Availability::Enabled,
            _ => ambre_core::Availability::Disabled,
        }
    }

    /// `outcome`, with the values of `style` after it when it wrote: the
    /// edit view then reads what the edit made.
    pub(super) fn with_style_values(
        &self,
        mut outcome: ProseOutcome,
        style: &StyleId,
    ) -> ProseOutcome {
        if outcome.update.is_some() {
            outcome.display.extend(self.read_style(style).display);
        }
        outcome
    }
}

/// The values of a style an outcome answers, if any.
pub(super) fn shown_in(outcome: &ProseOutcome) -> Option<crate::message::StyleShown> {
    outcome.display.iter().find_map(|event| match event {
        crate::message::ProseEvent::StyleValues(shown) => Some(shown.as_ref().clone()),
        _ => None,
    })
}

impl ProseState {
    /// The live styles of the document, for a page with nothing in focus
    /// (`PROSE-STYLE-084`).
    pub(super) fn list_styles(&self) -> ProseOutcome {
        let sheet = document::sheet::read_sheet(&self.doc, &self.roots);
        let defaults = document::read_defaults(&self.doc, &self.roots);
        ProseOutcome::display_only(vec![crate::message::ProseEvent::StylesListed {
            styles: super::style_list::style_choices(&sheet),
            looks: super::style_list::style_looks(&sheet, &defaults),
        }])
    }

    /// The values of the style the open edit view shows, read again after a
    /// change, when they moved. A peer's edit of that style then reaches the
    /// view, and so does an undo. A style the document lost closes the view
    /// (`PROSE-STYLE-083`).
    pub(super) fn reread_shown_style(&mut self) -> Vec<crate::message::ProseEvent> {
        let Some(shown) = self.shown_style.as_ref() else {
            return Vec::new();
        };
        let Some(now) = shown_in(&self.read_style(&shown.style)) else {
            let lost = shown.style.clone();
            self.shown_style = None;
            return vec![crate::message::ProseEvent::StyleLost(lost)];
        };
        if *shown == now {
            return Vec::new();
        }
        self.shown_style = Some(now.clone());
        vec![crate::message::ProseEvent::StyleValues(Box::new(now))]
    }
}

/// The unit tests of the style commands.
#[cfg(test)]
#[path = "styles_tests.rs"]
pub(super) mod tests;

/// The style commands over two peers.
#[cfg(test)]
#[path = "styles_peer_tests.rs"]
mod peer_tests;

/// The notice of a deletion, and its Undo.
#[cfg(test)]
#[path = "styles_notice_tests.rs"]
mod notice_tests;

/// What the style commands leave alone.
#[cfg(test)]
#[path = "styles_frame_tests.rs"]
mod frame_tests;
