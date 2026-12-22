//! What the style list reads of the sheet: the live styles it offers, and
//! how each row draws its name (`features/ambre-spec-prose-style-management.md
//! section 4`).

use crate::logic::document;
use crate::logic::document::BuiltInStyle;
use crate::message::{BlockType, StyleId};

/// The paragraph styles of `sheet`, as the paragraph style list offers
/// them: each under its name, or its id when it has none (`PROSE-UI-397`).
pub(super) fn style_choices(
    sheet: &document::sheet::StyleSheet,
) -> Vec<crate::message::StyleChoice> {
    // A deleted style leaves the list (`PROSE-STYLE-010`), and a style that
    // takes the place of a built-in shows as that built-in.
    sheet
        .live()
        .filter(|(_, style)| style.overrides.is_none())
        .map(|(id, style)| crate::message::StyleChoice {
            id: id.clone(),
            name: ambre_core::Redacted::new(
                style
                    .name
                    .as_ref()
                    .map_or_else(|| id.as_str().to_owned(), |name| name.as_str().to_owned()),
            ),
            kind: style.kind,
        })
        .collect()
}

/// How each row of the style list draws its name: every built-in, then
/// every live style of the document (`PROSE-STYLE-012`).
pub(super) fn style_looks(
    sheet: &document::sheet::StyleSheet,
    defaults: &document::DocDefaults,
) -> Vec<crate::message::StyleLook> {
    let built_ins = BuiltInStyle::ALL
        .into_iter()
        .map(|b| StyleId::new(b.name().to_owned()));
    let stored = sheet
        .live()
        .filter(|(_, style)| style.overrides.is_none())
        .map(|(id, _)| id.clone());
    built_ins
        .chain(stored)
        .map(|style| {
            let built_in = BuiltInStyle::of(&style);
            let context = document::style::BlockContext {
                block_type: match built_in {
                    Some(BuiltInStyle::Heading(_)) => BlockType::Heading,
                    Some(BuiltInStyle::Code) => BlockType::CodeBlock,
                    _ => BlockType::Paragraph,
                },
                heading_level: match built_in {
                    Some(BuiltInStyle::Heading(level)) => Some(level),
                    _ => None,
                },
            };
            let look = document::style::resolve(&sheet.marks_of(&style), context, defaults);
            // The quote is italic by its built-in, not by a mark
            // (`PROSE-UI-263`).
            let slant = if built_in == Some(BuiltInStyle::Quote) {
                ambre_core::Slant::Italic
            } else {
                look.italic
            };
            crate::message::StyleLook {
                style,
                family: look.font_family,
                size: look.font_size,
                weight: look.bold,
                slant,
                ink: look.color,
            }
        })
        .collect()
}

/// The unit tests of the `style_list` module.
#[cfg(test)]
#[path = "style_list_tests.rs"]
mod tests;
