//! The rows of the Format source section, as words a person reads
//! (`features/ambre-spec-prose-style-management.md section 3`).
//!
//! The Logic thread reads the levels of the cascade. This module turns each
//! row into its property, its value and its level, and the line a screen
//! reader hears for it (`PROSE-STYLE-022`).

use crate::logic::document::mark::MarkRoot;
use crate::message::{
    Align, LineHeight, ParagraphField, SourceLevel, SourceProperty, SourceRow, SourceValue,
    StyleChoice,
};
use ambre_core::{PanelSections, StaticKey};

/// The Format source section. It closes the panel of a caret and of a
/// selection, and starts folded.
pub const FORMAT_SOURCE: StaticKey<PanelSections> = StaticKey::new("prose.format_source");

/// The words a property reads as.
#[must_use]
pub fn property_words(property: &SourceProperty) -> &'static str {
    use ambre_commands::tr;
    match property {
        SourceProperty::Mark(key) => match MarkRoot::exactly(key) {
            Some(MarkRoot::FontFamily) => tr!("Font", "Police"),
            Some(MarkRoot::FontSize) => tr!("Size", "Taille"),
            Some(MarkRoot::Bold) => tr!("Bold", "Gras"),
            Some(MarkRoot::Italic) => tr!("Italic", "Italique"),
            Some(MarkRoot::Underline) => tr!("Underline", "Soulign\u{e9}"),
            Some(MarkRoot::Strike) => tr!("Strike-through", "Barr\u{e9}"),
            Some(MarkRoot::Ink) => tr!("Colour", "Couleur"),
            Some(MarkRoot::Highlight) => tr!("Highlight", "Surlignage"),
            _ => tr!("Format", "Format"),
        },
        SourceProperty::Paragraph(field) => match field {
            ParagraphField::Align => tr!("Alignment", "Alignement"),
            ParagraphField::IndentLeft => tr!("Left indent", "Retrait gauche"),
            ParagraphField::IndentFirst => tr!("First line", "Premi\u{e8}re ligne"),
            ParagraphField::IndentRight => tr!("Right indent", "Retrait droit"),
            ParagraphField::SpaceBefore => tr!("Space before", "Espace avant"),
            ParagraphField::SpaceAfter => tr!("Space after", "Espace apr\u{e8}s"),
            ParagraphField::LineHeight => tr!("Line spacing", "Interligne"),
            ParagraphField::KeepTogether => tr!("Keep together", "Lignes solidaires"),
            ParagraphField::KeepWithNext => tr!("Keep with next", "Paragraphes solidaires"),
            ParagraphField::LoneLines => tr!("Widows and orphans", "Veuves et orphelines"),
        },
    }
}

/// A length in points, as a row reads it.
fn points(length: ambre_core::PrintLength<ambre_core::Pt>) -> String {
    format!("{} pt", length.get())
}

/// The words a value reads as.
#[must_use]
pub fn value_words(value: &SourceValue) -> String {
    use ambre_commands::tr;
    match value {
        SourceValue::Mark(Some(value)) => value.as_str().to_owned(),
        SourceValue::Mark(None) => tr!("on", "activ\u{e9}").to_owned(),
        SourceValue::Default => tr!("default", "par d\u{e9}faut").to_owned(),
        SourceValue::Paragraph(style) => {
            let align = style.align.map(|align| {
                match align {
                    Align::Left => tr!("left", "gauche"),
                    Align::Center => tr!("centre", "centre"),
                    Align::Right => tr!("right", "droite"),
                    Align::Justify => tr!("justified", "justifi\u{e9}"),
                }
                .to_owned()
            });
            let line = style.line_height.map(|line| match line {
                LineHeight::Multiple(times) => format!("{} \u{d7}", times.get()),
                LineHeight::Exact(length) => points(length),
                LineHeight::AtLeast(length) => format!("\u{2265} {}", points(length)),
            });
            align
                .or(line)
                .or_else(|| {
                    [
                        style.indent_left,
                        style.indent_first,
                        style.indent_right,
                        style.space_before,
                        style.space_after,
                    ]
                    .into_iter()
                    .flatten()
                    .next()
                    .map(points)
                })
                .unwrap_or_default()
        }
    }
}

/// The words a level reads as: Direct, the style that gives the property,
/// the built-in, or the document default. A parent that gives it follows
/// the style the text names (`PROSE-STYLE-020`).
#[must_use]
pub fn level_words(level: &SourceLevel, styles: &[StyleChoice]) -> String {
    use crate::ui::style_list::style_label;
    use ambre_commands::tr;
    let from = |style, giver: &Option<crate::message::StyleId>| match giver {
        Some(giver) => format!(
            "{} {} {}",
            style_label(styles, style),
            tr!("from", "via"),
            style_label(styles, giver)
        ),
        None => style_label(styles, style),
    };
    match level {
        SourceLevel::Direct => tr!("Direct", "Direct").to_owned(),
        SourceLevel::CharacterStyle { style, giver }
        | SourceLevel::ParagraphStyle { style, giver } => from(style, giver),
        SourceLevel::BuiltIn(style) => format!(
            "{} ({})",
            style_label(styles, style),
            tr!("built-in", "int\u{e9}gr\u{e9}")
        ),
        SourceLevel::Default => tr!("Document default", "D\u{e9}faut du document").to_owned(),
    }
}

/// The line a screen reader hears for a row: its property, its value and
/// its level (`PROSE-STYLE-022`).
#[must_use]
pub fn spoken(row: &SourceRow, styles: &[StyleChoice]) -> String {
    format!(
        "{}: {}, {}",
        property_words(&row.property),
        value_words(&row.value),
        level_words(&row.level, styles)
    )
}

/// The name of what gives a field of the edit view, or `None` when the style
/// sets one of `properties` itself (`PROSE-STYLE-017`). The field then reads
/// faint, after that name: the parent, the built-in or the document default.
#[must_use]
pub fn inherited_from(
    sources: &[SourceRow],
    properties: &[SourceProperty],
    styles: &[StyleChoice],
) -> Option<String> {
    let rows: Vec<&SourceRow> = properties
        .iter()
        .filter_map(|property| sources.iter().find(|row| row.property == *property))
        .collect();
    let own = rows.iter().any(|row| {
        matches!(
            row.level,
            SourceLevel::ParagraphStyle { giver: None, .. }
                | SourceLevel::CharacterStyle { giver: None, .. }
        )
    });
    if own {
        return None;
    }
    Some(match rows.first().map(|row| &row.level) {
        Some(
            SourceLevel::ParagraphStyle {
                giver: Some(giver), ..
            }
            | SourceLevel::CharacterStyle {
                giver: Some(giver), ..
            },
        ) => crate::ui::style_list::style_label(styles, giver),
        Some(level) => level_words(level, styles),
        None => level_words(&SourceLevel::Default, styles),
    })
}

/// The unit tests of the `format_source` module.
#[cfg(test)]
#[path = "format_source_tests.rs"]
mod tests;
