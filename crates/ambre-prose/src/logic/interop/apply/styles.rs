//! The named styles of a file, as the style store takes them
//! (`features/ambre-spec-prose-inline-styles.md section 3`). The import
//! writes each style the document lacks, and a block or a run of the file
//! names the style it named. A style the document holds already keeps its
//! fields: the document wins over the file, as a paste into Word does.

use std::collections::BTreeMap;

use ambre_core::Flag as _;
use ambre_core::{Alpha, FontFamily, Opaque};
use ambre_prose_form::style_model::{
    Alignment, ContextualSpacing, KeepLines, KeepNext, ListKind, NumberFormat, ParagraphFormat,
    RunFormat, VerticalPosition, WidowControl, WordStyle, WordStyleKind,
};
use loro::LoroValue;

use super::build::marked_of;
use crate::logic::document::sheet::{
    MAX_STYLE_DEPTH, NamedStyle, StyleKind, StyleMarks, StyleSheet,
};
use crate::logic::document::{BuiltInStyle, WriteError};
use crate::logic::interop::{IrLook, IrRun, Warnings};
use crate::message::{
    Align, HeadingLevel, KeepTogether, KeepWithNext, LineHeight, LineSpacingMultiple, ListStyle,
    LoneLines, MarkKey, OrderedStyle, ParagraphStyle, SameStyleGap, StyleId, UnsupportedFeature,
};
use ambre_prose_form::style_model::LineSpacing;
use ambre_prose_form::{IrStyles, Subscript, Superscript};

/// The styles an import writes, and the ids its blocks and its runs name.
#[derive(Debug, Default)]
pub(in crate::logic) struct ImportStyles {
    /// Each style the document lacks, as the store takes it.
    pub(super) written: Vec<(StyleId, NamedStyle)>,
    /// The family and the size of the text of the file that sets none.
    family: Option<FontFamily>,
    size: Option<ambre_core::FontSize>,
    /// The line height of the text of the file that sets none
    /// (`PROSE-IO-170`).
    pub(super) line: Option<LineSpacingMultiple>,
    /// Each style of the file a block or a run may name: one the import
    /// writes, or one the document held already. A character style carries
    /// its marks with those of its parents, so a run sheds the marks it
    /// repeats.
    named: BTreeMap<StyleId, Named>,
    /// The page of the file, which becomes the document's beside its
    /// defaults.
    pub(super) page: Option<ambre_prose_form::style_model::PageSetup>,
    /// The title of the file, which a document with no name takes
    /// (`PROSE-IO-191`).
    pub(super) title: Option<String>,
    /// The header and the footer of the file, which become the document's
    /// with its page (`PROSE-IO-165`).
    pub(super) bands: (
        Option<ambre_prose_form::IrBand>,
        Option<ambre_prose_form::IrBand>,
    ),
    /// Each footnote of the file: the number its calls name, the id the
    /// import minted for it, and its text (`PROSE-IO-169`).
    pub(super) notes: Vec<ImportNote>,
}

/// One footnote of a file, as the import writes it.
#[derive(Debug)]
pub(in crate::logic) struct ImportNote {
    pub(super) ordinal: ambre_core::Ordinal<crate::message::FootnoteCall>,
    pub(super) id: ambre_core::id::Id<ambre_core::id::Footnote>,
    /// The text of the note, with its marks.
    pub(super) runs: Vec<crate::logic::text::MarkedRun>,
    /// The paragraph properties the note sets of its own.
    pub(super) paragraph: ParagraphStyle,
}

/// What a block or a run of the file needs of a style it names.
#[derive(Debug)]
struct Named {
    kind: StyleKind,
    /// The marks the style sets, its parents' below its own.
    marks: StyleMarks,
    /// The built-in the style takes the place of.
    overrides: Option<BuiltInStyle>,
}

impl ImportStyles {
    /// The styles of `styles` against the styles `sheet` holds.
    pub(in crate::logic) fn of(styles: &IrStyles, sheet: &StyleSheet) -> Self {
        let mut written = Vec::new();
        let mut file = BTreeMap::new();
        for style in &styles.named {
            let id = StyleId::new(style.id.clone());
            // A built-in name is never stored (`PROSE-093`).
            if style.id.is_empty() || BuiltInStyle::of(&id).is_some() {
                continue;
            }
            let entry = entry_of(style);
            file.insert(id.clone(), entry.clone());
            if sheet.get(&id).is_none() {
                written.push((id, entry));
            }
        }
        // The parent and the next style a style names must be ones the
        // document will hold (`PROSE-STYLE-038`). The style of a role the
        // file does not hold reads as the built-in of that role.
        let held = |id: StyleId| {
            if BuiltInStyle::of(&id).is_some() || file.contains_key(&id) || sheet.get(&id).is_some()
            {
                Some(id)
            } else {
                built_in_of(id.as_str()).map(|b| StyleId::new(b.name().to_owned()))
            }
        };
        for (_, entry) in &mut written {
            entry.based_on = entry.based_on.take().and_then(held);
            entry.next = entry.next.take().and_then(held);
        }
        let named = file
            .keys()
            .map(|id| {
                let entry = sheet.get(id).or_else(|| file.get(id));
                (
                    id.clone(),
                    Named {
                        kind: entry.map_or(StyleKind::Paragraph, |s| s.kind),
                        marks: chain_marks(id, &file, sheet),
                        overrides: entry.and_then(|s| s.overrides),
                    },
                )
            })
            .collect();
        Self {
            written,
            family: styles
                .default_run
                .font
                .as_deref()
                .map(FontFamily::from_label),
            size: styles.default_run.size,
            // The spacing of a paragraph that sets none, as the file's
            // defaults give it (`PROSE-IO-170`).
            line: styles
                .default_paragraph
                .line
                .and_then(line_height_of)
                .and_then(|line| match line {
                    LineHeight::Multiple(multiple) => Some(multiple),
                    LineHeight::Exact(_) | LineHeight::AtLeast(_) => None,
                }),
            named,
            page: None,
            title: None,
            bands: (None, None),
            notes: Vec::new(),
        }
    }

    /// Leave each built-in the document already sets to the document. A file
    /// brought into a document of its own keeps its look under its own
    /// styles, and restyles no paragraph around it (`PROSE-IO-197`).
    pub(super) fn yield_to(&mut self, sheet: &StyleSheet) {
        for (id, style) in &mut self.written {
            if style
                .overrides
                .is_some_and(|built_in| sheet.override_of(built_in).is_some())
            {
                style.overrides = None;
                if let Some(named) = self.named.get_mut(id) {
                    named.overrides = None;
                }
            }
        }
    }

    /// Write the family and the size of the file's text into the document
    /// defaults. A default the file does not set leaves the document's.
    ///
    /// # Errors
    /// The refusal of the defaults register, or of the CRDT engine.
    pub(super) fn write_defaults(&self, doc: &loro::LoroDoc) -> Result<(), WriteError> {
        if let Some(family) = &self.family {
            crate::logic::document::write_default_font(doc, family)?;
        }
        if let Some(size) = self.size {
            crate::logic::document::write_default_size(doc, size)?;
        }
        if let Some(line) = self.line {
            crate::logic::document::write_default_line(doc, line)?;
        }
        Ok(())
    }

    /// Name in `warnings` what the styles the import writes lose. A linked
    /// pair lands as two styles, and a family Ambre ships no face of keeps
    /// its name and shows in another face.
    pub(super) fn report(&self, styles: &IrStyles, warnings: &mut Warnings) {
        for (id, _) in &self.written {
            let Some(style) = styles.named.iter().find(|style| style.id == id.as_str()) else {
                continue;
            };
            if style.linked.is_some() {
                warnings.approximated(UnsupportedFeature::StyleLink);
            }
            if style
                .run
                .font
                .as_deref()
                .is_some_and(|font| FontFamily::from_label(font).is_approximated())
            {
                warnings.approximated(UnsupportedFeature::FontFamily);
            }
        }
    }

    /// The style a paragraph or a heading names, when the document holds it
    /// as a paragraph style.
    pub(super) fn paragraph(&self, id: Option<&ambre_core::Redacted<String>>) -> Option<StyleId> {
        self.of_kind(id, StyleKind::Paragraph)
    }

    /// The style an item of the file stores (`PROSE-IO-208`). An item under
    /// the list style of the file stores none, and so does each item of a
    /// format with no styles: it reads List. An item under no style of a
    /// file that has styles stands in the body style, and says so.
    pub(super) fn item(&self, id: Option<&ambre_core::Redacted<String>>) -> Option<StyleId> {
        let body =
            || (!self.named.is_empty()).then(|| StyleId::new(BuiltInStyle::Body.name().to_owned()));
        let Some(style) = self.paragraph(id) else {
            return body();
        };
        let role = self.named.get(&style).and_then(|named| named.overrides);
        (role != Some(BuiltInStyle::List)).then_some(style)
    }

    /// The style a run names, when the document holds it as a character
    /// style.
    pub(super) fn character(&self, id: Option<&ambre_core::Redacted<String>>) -> Option<StyleId> {
        self.of_kind(id, StyleKind::Character)
    }

    fn of_kind(
        &self,
        id: Option<&ambre_core::Redacted<String>>,
        kind: StyleKind,
    ) -> Option<StyleId> {
        let id = StyleId::new(id?.as_str().to_owned());
        (self.named.get(&id)?.kind == kind).then_some(id)
    }

    /// Whether the character style `id` sets the mark `key` to `value`: a
    /// run under it then needs no mark of its own.
    pub(super) fn sets(&self, id: &StyleId, key: &MarkKey, value: &LoroValue) -> bool {
        let Some(named) = self.named.get(id) else {
            return false;
        };
        match (named.marks.get(key), value) {
            (Some(held), LoroValue::String(text)) => held.as_str() == text.as_str(),
            _ => false,
        }
    }
}

/// The marks the style `id` sets, its parents' below its own, the document's
/// entry first where it holds one.
fn chain_marks(
    id: &StyleId,
    file: &BTreeMap<StyleId, NamedStyle>,
    sheet: &StyleSheet,
) -> StyleMarks {
    let mut chain = Vec::new();
    let mut next = Some(id.clone());
    while let Some(at) = next.take() {
        if chain.len() >= MAX_STYLE_DEPTH {
            break;
        }
        let Some(style) = sheet.get(&at).or_else(|| file.get(&at)) else {
            break;
        };
        // A loop of parents ends at the first style met twice.
        if chain.iter().any(|(seen, _)| *seen == at) {
            break;
        }
        next.clone_from(&style.based_on);
        chain.push((at, style.marks.clone()));
    }
    let mut marks = StyleMarks::new();
    for (_, own) in chain.into_iter().rev() {
        marks.extend(own);
    }
    marks
}

/// The store entry of a Word style.
fn entry_of(style: &WordStyle) -> NamedStyle {
    let kind = match style.kind {
        WordStyleKind::Paragraph => StyleKind::Paragraph,
        WordStyleKind::Character => StyleKind::Character,
    };
    NamedStyle {
        name: (!style.name.is_empty()).then(|| Opaque::new(style.name.clone())),
        kind,
        based_on: style.based_on.clone().map(StyleId::new),
        next: style.next.clone().map(StyleId::new),
        overrides: (kind == StyleKind::Paragraph)
            .then(|| built_in_of(&style.id).or_else(|| list_by_name(&style.name)))
            .flatten(),
        paragraph: paragraph_of(&style.paragraph),
        marks: marks_of(&style.run),
        // A paragraph style of the file that numbers its paragraphs lands
        // with that numbering (`PROSE-STYLE-039`).
        numbering: (kind == StyleKind::Paragraph)
            .then_some(style.numbering)
            .flatten()
            .map(list_style_of),
        ..NamedStyle::default()
    }
}

/// The built-in a style of a file takes the place of, by the id Word or
/// OpenDocument gives its role (`PROSE-FEAT-361`, `PROSE-STYLE-037`).
fn built_in_of(id: &str) -> Option<BuiltInStyle> {
    let level = |n: &str| match n {
        "1" => Some(HeadingLevel::H1),
        "2" => Some(HeadingLevel::H2),
        "3" => Some(HeadingLevel::H3),
        "4" => Some(HeadingLevel::H4),
        "5" => Some(HeadingLevel::H5),
        "6" => Some(HeadingLevel::H6),
        _ => None,
    };
    match id {
        "Normal" | "Standard" => Some(BuiltInStyle::Body),
        "Quote" | "Quotations" => Some(BuiltInStyle::Quote),
        "ListParagraph" | "List_20_Paragraph" => Some(BuiltInStyle::List),
        "SourceCode" | "Preformatted_20_Text" => Some(BuiltInStyle::Code),
        _ => id
            .strip_prefix("Heading_20_")
            .or_else(|| id.strip_prefix("Heading"))
            .and_then(level)
            .map(BuiltInStyle::Heading),
    }
}

/// The list style of a file, by its name. Word spells the id of a style in
/// the language it runs in, and its name in English (`PROSE-IO-208`).
fn list_by_name(name: &str) -> Option<BuiltInStyle> {
    name.eq_ignore_ascii_case("List Paragraph")
        .then_some(BuiltInStyle::List)
}

/// The paragraph fields of a Word paragraph format.
pub(super) fn paragraph_of(format: &ParagraphFormat) -> ParagraphStyle {
    ParagraphStyle {
        align: format.align.map(|align| match align {
            Alignment::Start => Align::Left,
            Alignment::Center => Align::Center,
            Alignment::End => Align::Right,
            Alignment::Justified => Align::Justify,
        }),
        indent_first: format.indent_first,
        indent_left: format.indent_left,
        indent_right: format.indent_right,
        space_before: format.space_before,
        space_after: format.space_after,
        line_height: format.line.and_then(line_height_of),
        keep_together: format
            .keep_lines
            .map(|keep| KeepTogether::from_bool(keep.as_bool())),
        keep_with_next: format
            .keep_next
            .map(|keep| KeepWithNext::from_bool(keep.as_bool())),
        lone_lines: format.widow_control.map(|control| match control {
            WidowControl::On => LoneLines::Guarded,
            WidowControl::Off => LoneLines::Allowed,
        }),
        same_style_gap: format
            .contextual
            .map(|gap| SameStyleGap::from_bool(gap.as_bool())),
        list_marker: None,
    }
}

/// The line height of a Word line spacing. Word counts a single line as
/// 12 pt of its share, so the multiple is that share over 12 pt.
fn line_height_of(line: LineSpacing) -> Option<LineHeight> {
    match line {
        LineSpacing::Auto(share) => {
            LineSpacingMultiple::new(share.get() / 12.0).map(LineHeight::Multiple)
        }
        LineSpacing::Exact(height) => Some(LineHeight::Exact(height)),
        LineSpacing::AtLeast(height) => Some(LineHeight::AtLeast(height)),
    }
}

/// The character defaults of a Word run format, spelled as the marks of a
/// run of the same format are (`PROSE-IO-025`).
fn marks_of(format: &RunFormat) -> StyleMarks {
    let run = IrRun {
        bold: format.bold,
        italic: format.italic,
        underline: format.underline,
        strikethrough: format.strike,
        casing: format.casing,
        superscript: Superscript::from_bool(format.position == VerticalPosition::Superscript),
        subscript: Subscript::from_bool(format.position == VerticalPosition::Subscript),
        look: IrLook {
            color: format.color.map(|rgb| rgb.to_rgba(Alpha::OPAQUE)),
            background: format.fill.map(|rgb| rgb.to_rgba(Alpha::OPAQUE)),
            font_size: format.size,
            font_family: format.font.as_deref().map(FontFamily::from_label),
        },
        ..IrRun::default()
    };
    marked_of(&run)
        .marks
        .into_iter()
        .filter_map(|(key, value)| match value {
            LoroValue::String(text) => Some((key, Opaque::new(text.to_string()))),
            _ => None,
        })
        .collect()
}

/// The list kind of the numbering a file gives a style.
fn list_style_of(kind: ListKind) -> ListStyle {
    match kind {
        ListKind::Bullet => ListStyle::Bullet,
        ListKind::Numbered(format) => ListStyle::Ordered(match format {
            NumberFormat::Decimal => OrderedStyle::Decimal,
            NumberFormat::LowerLetter => OrderedStyle::LowerAlpha,
            NumberFormat::UpperLetter => OrderedStyle::UpperAlpha,
            NumberFormat::LowerRoman => OrderedStyle::LowerRoman,
            NumberFormat::UpperRoman => OrderedStyle::UpperRoman,
        }),
    }
}

/// The Word paragraph format of the paragraph fields of a style or of a
/// paragraph: the inverse of [`paragraph_of`].
pub(super) fn format_of(paragraph: &ParagraphStyle) -> ParagraphFormat {
    ParagraphFormat {
        align: paragraph.align.map(|align| match align {
            Align::Left => Alignment::Start,
            Align::Center => Alignment::Center,
            Align::Right => Alignment::End,
            Align::Justify => Alignment::Justified,
        }),
        indent_left: paragraph.indent_left,
        indent_right: paragraph.indent_right,
        indent_first: paragraph.indent_first,
        space_before: paragraph.space_before,
        space_after: paragraph.space_after,
        keep_next: paragraph
            .keep_with_next
            .map(|keep| KeepNext::from_bool(keep.as_bool())),
        keep_lines: paragraph
            .keep_together
            .map(|keep| KeepLines::from_bool(keep.as_bool())),
        widow_control: paragraph.lone_lines.map(|lone| match lone {
            LoneLines::Guarded => WidowControl::On,
            LoneLines::Allowed => WidowControl::Off,
        }),
        contextual: paragraph
            .same_style_gap
            .map(|gap| ContextualSpacing::from_bool(gap.as_bool())),
        line: paragraph.line_height.map(line_spacing_of),
    }
}

/// The Word line spacing of a line height: the inverse of
/// [`line_height_of`].
pub(super) fn line_spacing_of(line: LineHeight) -> LineSpacing {
    match line {
        LineHeight::Multiple(multiple) => LineSpacing::Auto(ambre_core::PrintLength::<
            ambre_core::Pt,
        >::new(multiple.get() * 12.0)),
        LineHeight::Exact(height) => LineSpacing::Exact(height),
        LineHeight::AtLeast(height) => LineSpacing::AtLeast(height),
    }
}

/// The unit tests of the styles of an import.
#[cfg(test)]
#[path = "styles_tests.rs"]
mod tests;
