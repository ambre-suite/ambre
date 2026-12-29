//! The format source and the clear of a direct property
//! (`features/ambre-spec-prose-style-management.md section 3`). For each
//! property of the first character of the selection, it names the level of
//! the cascade that gives it.
//!
//! The levels run as the cascade does: direct, the character style, the
//! paragraph style with its parents, the built-in, then the document
//! defaults (`PROSE-STYLE-019`). The first character of the selection is
//! the point it reads, as Word's Reveal Formatting does (`PROSE-STYLE-021`).

use std::collections::BTreeMap;

use ambre_core::Opaque;
use ambre_core::index::{Pos, Span};

use crate::logic::document;
use crate::logic::document::BuiltInStyle;
use crate::logic::document::mark::{self, MarkRoot};
use crate::logic::document::sheet::{StyleMarks, StyleSheet, read_sheet};
use crate::logic::document::style::StoredMarkValues;
use crate::logic::outcome::{ProseOutcome, tree_id};
use crate::message::{
    BlockId, BlockType, DocChar, MarkKey, ParagraphField, ParagraphStyle, SourceLevel,
    SourceProperty, SourceRow, SourceValue, StyleId,
};

use super::ProseState;

/// The text properties the format source names, in its order.
const SOURCE_MARKS: [MarkRoot; 8] = [
    MarkRoot::FontFamily,
    MarkRoot::FontSize,
    MarkRoot::Bold,
    MarkRoot::Italic,
    MarkRoot::Underline,
    MarkRoot::Strike,
    MarkRoot::Ink,
    MarkRoot::Highlight,
];

/// The paragraph properties the format source names, in its order.
const SOURCE_FIELDS: [ParagraphField; 10] = [
    ParagraphField::Align,
    ParagraphField::IndentLeft,
    ParagraphField::IndentFirst,
    ParagraphField::IndentRight,
    ParagraphField::SpaceBefore,
    ParagraphField::SpaceAfter,
    ParagraphField::LineHeight,
    ParagraphField::KeepWithNext,
    ParagraphField::KeepTogether,
    ParagraphField::LoneLines,
];

/// The value of a stored mark as a row reads it. A mark that is on or off
/// carries no value.
fn mark_value(root: MarkRoot, stored: &Opaque<StoredMarkValues>) -> SourceValue {
    match root {
        MarkRoot::Bold
        | MarkRoot::Regular
        | MarkRoot::Italic
        | MarkRoot::Underline
        | MarkRoot::Strike => SourceValue::Mark(None),
        _ => SourceValue::Mark(mark::validate_value(&root.key(), Some(stored.as_str())).ok()),
    }
}

/// `style` with the one field `field` of `from`, and no other.
fn only(field: ParagraphField, from: &ParagraphStyle) -> Option<ParagraphStyle> {
    let mut out = ParagraphStyle::default();
    let set = match field {
        ParagraphField::Align => from.align.map(|v| out.align = Some(v)),
        ParagraphField::IndentFirst => from.indent_first.map(|v| out.indent_first = Some(v)),
        ParagraphField::IndentLeft => from.indent_left.map(|v| out.indent_left = Some(v)),
        ParagraphField::IndentRight => from.indent_right.map(|v| out.indent_right = Some(v)),
        ParagraphField::SpaceBefore => from.space_before.map(|v| out.space_before = Some(v)),
        ParagraphField::SpaceAfter => from.space_after.map(|v| out.space_after = Some(v)),
        ParagraphField::LineHeight => from.line_height.map(|v| out.line_height = Some(v)),
        ParagraphField::KeepTogether => from.keep_together.map(|v| out.keep_together = Some(v)),
        ParagraphField::KeepWithNext => from.keep_with_next.map(|v| out.keep_with_next = Some(v)),
        ParagraphField::LoneLines => from.lone_lines.map(|v| out.lone_lines = Some(v)),
    };
    set.map(|()| out)
}

/// The nearest style of the chain of `style` that gives `found`, as a
/// level: the style itself, or the parent that gives it.
fn chain_level<T>(
    sheet: &StyleSheet,
    style: &StyleId,
    found: impl Fn(&document::sheet::NamedStyle) -> Option<T>,
) -> Option<(Option<StyleId>, T)> {
    sheet
        .named_chain(style)
        .into_iter()
        .find_map(|(id, named)| Some((id, found(named)?)))
        .map(|(id, value)| ((id != *style).then_some(id), value))
}

/// What the built-in of a block gives a text property, from the values
/// compiled in. These are a heading's weight and size, a code block's face
/// and a quote's slant (`PROSE-UI-263`, `PROSE-UI-287`).
fn built_in_gives(
    built_in: BuiltInStyle,
    root: MarkRoot,
    defaults: &document::DocDefaults,
) -> Option<SourceValue> {
    match (built_in, root) {
        (BuiltInStyle::Heading(_), MarkRoot::Bold) | (BuiltInStyle::Quote, MarkRoot::Italic) => {
            Some(SourceValue::Mark(None))
        }
        (BuiltInStyle::Heading(level), MarkRoot::FontSize) => {
            let size = document::style::heading_size(level, defaults);
            let raw = mark::canonical_number(size);
            Some(SourceValue::Mark(
                mark::validate_value(&root.key(), Some(&raw)).ok(),
            ))
        }
        (BuiltInStyle::Code, MarkRoot::FontFamily) => Some(SourceValue::Mark(
            mark::validate_value(&root.key(), Some(ambre_core::FontFamily::Mono.label())).ok(),
        )),
        _ => None,
    }
}

/// What the cascade reads for one point: the marks and the paragraph fields
/// set there, the character style, the paragraph style and the built-in.
struct Cascade<'a> {
    sheet: &'a StyleSheet,
    defaults: &'a document::DocDefaults,
    direct: &'a StyleMarks,
    own: &'a ParagraphStyle,
    char_style: Option<StyleId>,
    named: Option<StyleId>,
    built_in: Option<BuiltInStyle>,
}

impl Cascade<'_> {
    /// One row per property the cascade gives, with the level that gives it.
    fn rows(&self) -> Vec<SourceRow> {
        let mut rows = Vec::new();
        for root in SOURCE_MARKS {
            // The weight goes by two marks, and the nearest of them counts
            // (`PROSE-FEAT-544`).
            let roots: &[MarkRoot] = match root {
                MarkRoot::Bold => &[MarkRoot::Bold, MarkRoot::Regular],
                _ => std::slice::from_ref(&root),
            };
            let of = |marks: &StyleMarks| {
                let mut roots = roots.iter();
                roots.find_map(|root| Some((*root, marks.get(&root.key())?.clone())))
            };
            let found = |style: &document::sheet::NamedStyle| of(&style.marks);
            let mut root = root;
            let (value, level) = if let Some((by, stored)) = of(self.direct) {
                root = by;
                (mark_value(root, &stored), SourceLevel::Direct)
            } else if let Some((style, (giver, (by, stored)))) = self
                .char_style
                .as_ref()
                .and_then(|style| Some((style.clone(), chain_level(self.sheet, style, found)?)))
            {
                root = by;
                (
                    mark_value(root, &stored),
                    SourceLevel::CharacterStyle { style, giver },
                )
            } else if let Some((style, (giver, (by, stored)))) = self
                .named
                .as_ref()
                .and_then(|style| Some((style.clone(), chain_level(self.sheet, style, found)?)))
            {
                root = by;
                (
                    mark_value(root, &stored),
                    SourceLevel::ParagraphStyle { style, giver },
                )
            } else if let Some(value) = self
                .built_in
                .and_then(|b| built_in_gives(b, root, self.defaults))
            {
                let id = StyleId::new(self.built_in.map_or("", BuiltInStyle::name).to_owned());
                (value, SourceLevel::BuiltIn(id))
            } else if matches!(root, MarkRoot::FontFamily | MarkRoot::FontSize) {
                (SourceValue::Default, SourceLevel::Default)
            } else {
                continue;
            };
            rows.push(SourceRow {
                property: SourceProperty::Mark(root.key()),
                value,
                level,
            });
        }
        for field in SOURCE_FIELDS {
            let found = |style: &document::sheet::NamedStyle| only(field, &style.paragraph);
            let (value, level) = if let Some(value) = only(field, self.own) {
                (value, SourceLevel::Direct)
            } else if let Some((style, (giver, value))) = self
                .named
                .as_ref()
                .and_then(|style| Some((style.clone(), chain_level(self.sheet, style, found)?)))
            {
                (value, SourceLevel::ParagraphStyle { style, giver })
            } else if field == ParagraphField::IndentLeft
                && self.built_in == Some(BuiltInStyle::Quote)
            {
                let value = ParagraphStyle {
                    indent_left: Some(document::QUOTE_INDENT),
                    ..ParagraphStyle::default()
                };
                (
                    value,
                    SourceLevel::BuiltIn(StyleId::new(BuiltInStyle::Quote.name().to_owned())),
                )
            } else {
                continue;
            };
            rows.push(SourceRow {
                property: SourceProperty::Paragraph(field),
                value: SourceValue::Paragraph(value),
                level,
            });
        }
        rows
    }
}

impl ProseState {
    /// The rows of the format source for the first character of a selection
    /// (`PROSE-STYLE-019`, `PROSE-STYLE-020`, `PROSE-STYLE-021`). It writes
    /// nothing.
    pub(super) fn format_source(
        &self,
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
    ) -> Vec<SourceRow> {
        let Some((block, span)) = self.block_spans(anchor, focus).into_iter().next() else {
            return Vec::new();
        };
        let tree = document::blocks(&self.doc);
        let sheet = read_sheet(&self.doc, &self.roots);
        let defaults = document::read_defaults(&self.doc, &self.roots);
        let direct = self.first_char_marks(block, span);
        let char_style = document::sheet::character_style_of(&direct)
            .filter(|id| sheet.get(id).is_some_and(|s| !s.is_deleted()));
        let named = document::sheet::style_of_block(&tree, &tree_id(block));
        let built_in = named.as_ref().and_then(BuiltInStyle::of).or_else(|| {
            (document::block_type_of(&tree, &tree_id(block)) == Some(BlockType::CodeBlock))
                .then_some(BuiltInStyle::Code)
        });
        let own = document::read_paragraph_style(&tree, &tree_id(block));
        Cascade {
            sheet: &sheet,
            defaults: &defaults,
            direct: &direct,
            own: &own,
            char_style,
            named,
            built_in,
        }
        .rows()
    }

    /// The rows of the cascade for style `style` alone, as its edit view
    /// reads them (`PROSE-STYLE-017`). A row the style itself gives names no
    /// parent; a row of a parent, the built-in or the default names it.
    pub(super) fn style_sources(&self, style: &StyleId) -> Vec<SourceRow> {
        let sheet = read_sheet(&self.doc, &self.roots);
        let defaults = document::read_defaults(&self.doc, &self.roots);
        let character = BuiltInStyle::of(style).is_none()
            && sheet
                .get(style)
                .is_some_and(|s| s.kind == document::sheet::StyleKind::Character);
        let (char_style, named) = if character {
            (Some(style.clone()), None)
        } else {
            (None, Some(style.clone()))
        };
        Cascade {
            sheet: &sheet,
            defaults: &defaults,
            direct: &StyleMarks::new(),
            own: &ParagraphStyle::default(),
            char_style,
            named,
            built_in: BuiltInStyle::of(style),
        }
        .rows()
    }

    /// The marks of the first character of `span` in `block`. A caret reads
    /// the character before it, or the first of its block, as typing there
    /// would.
    pub(super) fn first_char_marks(&self, block: BlockId, span: Span<DocChar>) -> StyleMarks {
        let Some(body) = self.body_of(&tree_id(block)) else {
            return BTreeMap::new();
        };
        let len = body.len_unicode();
        let start = span.start.to_usize().min(len);
        let at = if span.is_empty() && start > 0 {
            start - 1
        } else {
            start
        };
        if at >= len {
            return BTreeMap::new();
        }
        super::text::marked_runs(&body, Span::<DocChar>::from_usize_range(at..at + 1))
            .into_iter()
            .next()
            .map(super::text::MarkedRun::stored_marks)
            .unwrap_or_default()
    }

    /// Remove these direct properties from every character or block of a
    /// selection, in one commit (`PROSE-STYLE-075`).
    pub(super) fn clear_source_properties(
        &mut self,
        anchor: (BlockId, Pos<DocChar>),
        focus: (BlockId, Pos<DocChar>),
        properties: &[SourceProperty],
    ) -> ProseOutcome {
        let spans = self.block_spans(anchor, focus);
        if spans.is_empty() {
            return Self::err_bad_range();
        }
        let tree = document::blocks(&self.doc);
        for (block, span) in spans {
            for property in properties {
                let written = match property {
                    SourceProperty::Mark(key) => self.unmark_span(block, span, key),
                    SourceProperty::Paragraph(field) => document::node_of(&tree, &tree_id(block))
                        .map_or(Ok(()), |node| {
                            document::sheet::delete_key(&node, document::sheet::field_key(*field))
                        }),
                };
                if let Err(e) = written {
                    return Self::err_write(e);
                }
            }
        }
        self.commit_with(Vec::new())
    }

    /// Take mark `key` off `span` of `block`. A caret takes nothing.
    fn unmark_span(
        &self,
        block: BlockId,
        span: Span<DocChar>,
        key: &MarkKey,
    ) -> Result<(), document::WriteError> {
        let Some(body) = self.body_of(&tree_id(block)) else {
            return Ok(());
        };
        let (start, end) = (
            span.start.to_usize(),
            span.end.to_usize().min(body.len_unicode()),
        );
        if start >= end {
            return Ok(());
        }
        body.unmark(start..end, key.as_str())
            .map_err(document::WriteError::from)
    }
}

/// The unit tests of the format source.
#[cfg(test)]
#[path = "format_source_tests.rs"]
mod tests;
