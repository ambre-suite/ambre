//! The named styles an export writes: each live style of the store, under
//! the id the file names it by (`features/ambre-spec-prose-style-management.md
//! section 3`, the files).

use ambre_core::Flag as _;
use ambre_prose_form::style_model::{
    ListKind, NumberFormat, RunFormat, VerticalPosition, WordStyle, WordStyleKind,
};
use loro::LoroValue;

use super::styles::format_of;
use super::walk::{WalkMaps, ir_run};
use crate::logic::document::BuiltInStyle;
use crate::logic::document::sheet::{StyleKind, StyleMarks, StyleSheet};
use crate::logic::text::MarkedRun;
use crate::message::{HeadingLevel, ListStyle, OrderedStyle, StyleId};

/// The Word model of each live style `sheet` holds, sorted by id. An export
/// writes them, so a file keeps its styles (`PROSE-IO-134`).
///
/// A deleted style stays out, and a reference to it names the live style it
/// resolves to (`PROSE-STYLE-031`, `PROSE-STYLE-032`). A style in the place
/// of a built-in leaves under the Word id of that role. A file read back
/// then lands it in the same place (`PROSE-STYLE-037`).
pub(super) fn word_styles(sheet: &StyleSheet) -> Vec<WordStyle> {
    sheet
        .live()
        .filter_map(|(id, style)| {
            // Of two entries in the place of one built-in, the one the
            // cascade reads leaves alone.
            if let Some(built_in) = style.overrides {
                let read = sheet.override_entry(built_in).map(|(held, _)| held);
                if read != Some(id) {
                    return None;
                }
            }
            Some(WordStyle {
                id: file_id(sheet, id)?,
                // A style with no name of its own takes the name of its role,
                // else its id.
                name: match (&style.name, style.overrides) {
                    (Some(name), _) => name.as_str().to_owned(),
                    (None, Some(built_in)) => role_name(built_in),
                    (None, None) => id.as_str().to_owned(),
                },
                kind: match style.kind {
                    StyleKind::Paragraph => WordStyleKind::Paragraph,
                    StyleKind::Character => WordStyleKind::Character,
                },
                based_on: style.based_on.as_ref().and_then(|p| file_id(sheet, p)),
                linked: None,
                next: style.next.as_ref().and_then(|n| file_id(sheet, n)),
                numbering: style.numbering.map(list_kind_of),
                paragraph: format_of(&style.paragraph),
                run: run_format_of(&style.marks),
            })
        })
        .collect()
}

/// The id a file names the style `id` by. A built-in, or an entry in its
/// place, goes by the Word id of its role. Any other style goes by the id of
/// the live style it resolves to, and `None` when it resolves to none.
pub(super) fn file_id(sheet: &StyleSheet, id: &StyleId) -> Option<String> {
    if let Some(built_in) = BuiltInStyle::of(id) {
        return Some(role_id(built_in));
    }
    let live = sheet.live_of(id)?;
    Some(match sheet.get(&live).and_then(|style| style.overrides) {
        Some(built_in) => role_id(built_in),
        None => live.as_str().to_owned(),
    })
}

/// The `w:styleId` Word gives the style of a role.
fn role_id(built_in: BuiltInStyle) -> String {
    match built_in {
        BuiltInStyle::Body => "Normal".to_owned(),
        BuiltInStyle::Heading(level) => format!("Heading{}", heading_number(level)),
        BuiltInStyle::Quote => "Quote".to_owned(),
        BuiltInStyle::Code => "SourceCode".to_owned(),
        BuiltInStyle::List => "ListParagraph".to_owned(),
    }
}

/// The name Word gives the style of a role.
fn role_name(built_in: BuiltInStyle) -> String {
    match built_in {
        BuiltInStyle::Body => "Normal".to_owned(),
        BuiltInStyle::Heading(level) => format!("heading {}", heading_number(level)),
        BuiltInStyle::Quote => "Quote".to_owned(),
        BuiltInStyle::Code => "Source Code".to_owned(),
        BuiltInStyle::List => "List Paragraph".to_owned(),
    }
}

/// The digit of a heading level, as a style id spells it.
fn heading_number(level: HeadingLevel) -> &'static str {
    match level {
        HeadingLevel::H1 => "1",
        HeadingLevel::H2 => "2",
        HeadingLevel::H3 => "3",
        HeadingLevel::H4 => "4",
        HeadingLevel::H5 => "5",
        HeadingLevel::H6 => "6",
    }
}

/// The numbering a file gives a style of a list kind: the inverse of
/// [`list_style_of`]. A file has no checkbox, so a to-do style numbers
/// with a bullet, as a to-do item of the text does.
fn list_kind_of(style: ListStyle) -> ListKind {
    match style {
        ListStyle::Bullet | ListStyle::Todo(_) => ListKind::Bullet,
        ListStyle::Ordered(ordered) => ListKind::Numbered(match ordered {
            OrderedStyle::Decimal => NumberFormat::Decimal,
            OrderedStyle::LowerAlpha => NumberFormat::LowerLetter,
            OrderedStyle::UpperAlpha => NumberFormat::UpperLetter,
            OrderedStyle::LowerRoman => NumberFormat::LowerRoman,
            OrderedStyle::UpperRoman => NumberFormat::UpperRoman,
        }),
    }
}

/// The Word run format of the character defaults of a style, read as the
/// marks of a run are.
pub(super) fn run_format_of(marks: &StyleMarks) -> RunFormat {
    let marks = marks
        .iter()
        .map(|(key, value)| (key.clone(), LoroValue::from(value.as_str())))
        .collect();
    let run = ir_run(
        MarkedRun {
            text: String::new(),
            marks,
        },
        &WalkMaps::default(),
    );
    RunFormat {
        bold: run.bold,
        italic: run.italic,
        underline: run.underline,
        strike: run.strikethrough,
        casing: run.casing,
        position: if run.superscript.as_bool() {
            VerticalPosition::Superscript
        } else if run.subscript.as_bool() {
            VerticalPosition::Subscript
        } else {
            VerticalPosition::Baseline
        },
        size: run.look.font_size,
        color: run.look.color.map(ambre_core::Rgba::rgb),
        fill: run.look.background.map(ambre_core::Rgba::rgb),
        font: run.look.font_family.map(|family| family.label().to_owned()),
    }
}

/// The unit tests of the styles of an export.
#[cfg(test)]
#[path = "export_styles_tests.rs"]
mod tests;
