//! The choices of the drop cap control of the context panel, and the write
//! each one makes (`PROSE-UI-449`).

use super::panel::TextValue;

/// The three places the drop cap control offers (`PROSE-UI-449`).
pub const DROP_CAP_PLACES: [(crate::message::DropCapPlace, ambre_commands::TitleWords); 3] = [
    (
        crate::message::DropCapPlace::Off,
        ambre_commands::TitleWords {
            en: "None",
            fr: "Aucune",
        },
    ),
    (
        crate::message::DropCapPlace::Dropped,
        ambre_commands::TitleWords {
            en: "Dropped",
            fr: "Dans le texte",
        },
    ),
    (
        crate::message::DropCapPlace::InMargin,
        ambre_commands::TitleWords {
            en: "In margin",
            fr: "Dans la marge",
        },
    ),
];

/// The fonts the drop cap control offers for its letter, the paragraph's
/// own first (`PROSE-UI-449`).
pub const DROP_CAP_FONTS: [(Option<ambre_core::FontFamily>, ambre_commands::TitleWords); 4] = [
    (
        None,
        ambre_commands::TitleWords {
            en: "Paragraph font",
            fr: "Police du paragraphe",
        },
    ),
    (
        Some(ambre_core::FontFamily::Serif),
        ambre_commands::TitleWords {
            en: "Serif",
            fr: "Serif",
        },
    ),
    (
        Some(ambre_core::FontFamily::Sans),
        ambre_commands::TitleWords {
            en: "Sans serif",
            fr: "Sans serif",
        },
    ),
    (
        Some(ambre_core::FontFamily::Mono),
        ambre_commands::TitleWords {
            en: "Monospace",
            fr: "Chasse fixe",
        },
    ),
];

/// The write one choice of the drop cap control makes: the field it names,
/// and no other (`PROSE-UI-449`).
#[must_use]
pub fn drop_cap_write(
    place: Option<crate::message::DropCapPlace>,
    lines: Option<ambre_core::Bounded<crate::message::DropCapLines>>,
    font: Option<Option<ambre_core::FontFamily>>,
) -> TextValue {
    use crate::message::LetterFont;
    TextValue::DropCap(crate::message::DropCapEdit {
        place,
        lines,
        font: font.map(|font| font.map_or(LetterFont::Paragraph, LetterFont::Family)),
        distance: None,
    })
}
