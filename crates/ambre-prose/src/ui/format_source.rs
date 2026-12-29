//! The rows of the Format source section, as words a person reads
//! (`features/ambre-spec-prose-style-management.md section 3`).
//!
//! The Logic thread reads the levels of the cascade. This module turns each
//! row into its property, its value and its level, and the line a screen
//! reader hears for it (`PROSE-STYLE-022`).

use crate::logic::document::mark::MarkRoot;
use crate::message::{
    Align, KeepTogether, KeepWithNext, LineHeight, LoneLines, ParagraphField, SameStyleGap,
    SourceLevel, SourceProperty, SourceRow, SourceValue, StyleChoice,
};
use ambre_core::{Flag as _, PanelSections, StaticKey};

/// The Format source section. It closes the panel of a caret and of a
/// selection, and starts folded.
pub const FORMAT_SOURCE: StaticKey<PanelSections> = StaticKey::new("prose.format_source");

/// The words a property reads as.
#[must_use]
pub fn property_words(property: &SourceProperty) -> &'static str {
    use ambre_commands::tr;
    match property {
        // A mark that turns a property off names the property it turns off.
        SourceProperty::Mark(key) => {
            match MarkRoot::exactly(key).map(|root| root.turns_off().unwrap_or(root)) {
                Some(MarkRoot::FontFamily) => tr!("Font"),
                Some(MarkRoot::FontSize) => tr!("Size"),
                Some(MarkRoot::Bold) => tr!("Bold"),
                Some(MarkRoot::Italic) => tr!("Italic"),
                Some(MarkRoot::Underline) => tr!("Underline"),
                Some(MarkRoot::Strike) => tr!("Strike-through"),
                Some(MarkRoot::Ink) => tr!("Colour"),
                Some(MarkRoot::Highlight) => tr!("Highlight"),
                _ => tr!("Format"),
            }
        }
        SourceProperty::Paragraph(field) => match field {
            ParagraphField::Align => tr!("Alignment"),
            ParagraphField::IndentLeft => tr!("Left indent"),
            ParagraphField::IndentFirst => tr!("First line"),
            ParagraphField::IndentRight => tr!("Right indent"),
            ParagraphField::SpaceBefore => tr!("Space before"),
            ParagraphField::SpaceAfter => tr!("Space after"),
            ParagraphField::LineHeight => tr!("Line spacing"),
            ParagraphField::KeepTogether => tr!("Keep the lines together"),
            ParagraphField::KeepWithNext => tr!("Keep with the next paragraph"),
            ParagraphField::LoneLines => tr!("Avoid lone lines"),
            ParagraphField::SameStyleGap => tr!("No space between paragraphs of the same style"),
        },
    }
}

/// A length in points, as a row reads it.
fn points(length: ambre_core::PrintLength<ambre_core::Pt>) -> String {
    format!("{} pt", length.get())
}

/// The words the value of a row reads as.
#[must_use]
pub fn value_words(row: &SourceRow) -> String {
    use ambre_commands::tr;
    let off = matches!(&row.property, SourceProperty::Mark(key)
        if MarkRoot::exactly(key).and_then(MarkRoot::turns_off).is_some());
    match &row.value {
        SourceValue::Mark(None) if off => tr!("off").to_owned(),
        SourceValue::Mark(Some(value)) => value.as_str().to_owned(),
        SourceValue::Mark(None) => tr!("on").to_owned(),
        SourceValue::Default => tr!("default").to_owned(),
        SourceValue::Paragraph(style) => {
            let align = style.align.map(|align| {
                match align {
                    Align::Left => tr!("left"),
                    Align::Center => tr!("centre"),
                    Align::Right => tr!("right"),
                    Align::Justify => tr!("justified"),
                }
                .to_owned()
            });
            let line = style.line_height.map(|line| match line {
                LineHeight::Multiple(times) => format!("{} \u{d7}", times.get()),
                LineHeight::Exact(length) => points(length),
                LineHeight::AtLeast(length) => format!("\u{2265} {}", points(length)),
            });
            let asked = [
                style.keep_with_next.map(|v| v == KeepWithNext::WithNext),
                style.keep_together.map(|v| v == KeepTogether::Together),
                style.lone_lines.map(|v| v == LoneLines::Guarded),
                style.same_style_gap.map(|v| v == SameStyleGap::Closed),
            ];
            let asked = asked.into_iter().flatten().next();
            let asked = asked.map(|on| if on { tr!("on") } else { tr!("off") }.to_owned());
            align
                .or(line)
                .or(asked)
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
            tr!("from"),
            style_label(styles, giver)
        ),
        None => style_label(styles, style),
    };
    match level {
        SourceLevel::Direct => tr!("Direct").to_owned(),
        SourceLevel::CharacterStyle { style, giver }
        | SourceLevel::ParagraphStyle { style, giver } => from(style, giver),
        SourceLevel::BuiltIn(style) => {
            format!("{} ({})", style_label(styles, style), tr!("built-in"))
        }
        SourceLevel::Default => tr!("Document default").to_owned(),
    }
}

/// The line a screen reader hears for a row: its property, its value and
/// its level (`PROSE-STYLE-022`).
#[must_use]
pub fn spoken(row: &SourceRow, styles: &[StyleChoice]) -> String {
    format!(
        "{}: {}, {}",
        property_words(&row.property),
        value_words(row),
        level_words(&row.level, styles)
    )
}

/// Whether what the panel shows sets one of `properties` itself: the style of
/// the edit view, or the text and the paragraphs of a selection.
#[must_use]
pub fn sets_own(sources: &[SourceRow], properties: &[SourceProperty], shows: Shows) -> ValueOwner {
    let own = |level: &SourceLevel| match shows {
        Shows::Selection => *level == SourceLevel::Direct,
        Shows::Style => matches!(
            level,
            SourceLevel::ParagraphStyle { giver: None, .. }
                | SourceLevel::CharacterStyle { giver: None, .. }
        ),
    };
    let set = |row: &SourceRow| properties.contains(&row.property) && own(&row.level);
    ValueOwner::from_bool(sources.iter().any(set))
}

/// What the text and the paragraph groups of the panel show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shows {
    /// The text and the paragraphs of a selection.
    Selection,
    /// The style of the edit view.
    Style,
}

ambre_core::define_flag! {
    /// What sets the value a field shows.
    pub enum ValueOwner {
        /// A style, a parent or the document.
        Elsewhere,
        /// What the panel shows sets it, so a cross can clear it.
        Shown,
    }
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
    if sets_own(sources, properties, Shows::Style) == ValueOwner::Shown {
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
        // Under the name of a field, on one line of a narrow column.
        Some(SourceLevel::Default) | None => ambre_commands::tr!("Default").to_owned(),
        Some(level) => level_words(level, styles),
    })
}

/// The unit tests of the `format_source` module.
#[cfg(test)]
#[path = "format_source_tests.rs"]
mod tests;
