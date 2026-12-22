//! The edit a shared cell control hands its application, and the words and
//! the order of each choice.

use ambre_commands::TitleWords;
use ambre_core::{BorderLine, BorderPen, BorderPreset, CellHAlign, CellVAlign, Rgb};

/// The four merge gestures of the merge split button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeGesture {
    /// One region over the whole selection.
    Merge,
    /// One region per row of the selection.
    Across,
    /// One region per column of the selection.
    Down,
    /// Split each region of the selection.
    Unmerge,
}

/// One pick of a shared cell control, before its application turns it into a
/// command of its own (`CHROME-648`). Each variant names one property
/// (`CHROME-649`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellEdit {
    /// The fill, `None` for none.
    Fill(Option<Rgb>),
    /// A border preset, drawn with the pen the borders row shows (`CHROME-646`).
    Borders {
        /// The edges the preset names.
        preset: BorderPreset,
        /// The line and the colour of the pen.
        pen: BorderPen,
    },
    /// The horizontal alignment.
    HAlign(CellHAlign),
    /// The vertical alignment.
    VAlign(CellVAlign),
    /// A merge gesture.
    Merge(MergeGesture),
}

/// The presets of the grid of borders, in its order: two rows of four
/// (`CHROME-416`).
pub const BORDER_GRID: [BorderPreset; 8] = [
    BorderPreset::All,
    BorderPreset::Inner,
    BorderPreset::Outline,
    BorderPreset::None,
    BorderPreset::Top,
    BorderPreset::Bottom,
    BorderPreset::Left,
    BorderPreset::Right,
];

/// The lines the line list offers, in its order, each with its name.
pub const BORDER_LINES: [(BorderLine, TitleWords); 6] = [
    (BorderLine::Solid, ambre_commands::words!("Solid", "Plein")),
    (
        BorderLine::Medium,
        ambre_commands::words!("Medium", "Moyen"),
    ),
    (
        BorderLine::Thick,
        ambre_commands::words!("Thick", "\u{c9}pais"),
    ),
    (
        BorderLine::Dashed,
        ambre_commands::words!("Dashed", "Tirets"),
    ),
    (
        BorderLine::Dotted,
        ambre_commands::words!("Dotted", "Pointill\u{e9}s"),
    ),
    (
        BorderLine::Double,
        ambre_commands::words!("Double", "Double"),
    ),
];

/// The tooltip of a preset of the grid of borders.
pub const fn preset_words(preset: BorderPreset) -> TitleWords {
    match preset {
        BorderPreset::All => ambre_commands::words!("All borders", "Toutes les bordures"),
        BorderPreset::Inner => ambre_commands::words!("Inner borders", "Bordures int\u{e9}rieures"),
        BorderPreset::InnerHorizontal => {
            ambre_commands::words!("Inner horizontal", "Int\u{e9}rieures horizontales")
        }
        BorderPreset::InnerVertical => {
            ambre_commands::words!("Inner vertical", "Int\u{e9}rieures verticales")
        }
        BorderPreset::Outline => {
            ambre_commands::words!("Outer borders", "Bordures ext\u{e9}rieures")
        }
        BorderPreset::Top => ambre_commands::words!("Top border", "Bordure sup\u{e9}rieure"),
        BorderPreset::Bottom => ambre_commands::words!("Bottom border", "Bordure inf\u{e9}rieure"),
        BorderPreset::Left => ambre_commands::words!("Left border", "Bordure gauche"),
        BorderPreset::Right => ambre_commands::words!("Right border", "Bordure droite"),
        BorderPreset::None => ambre_commands::words!("Clear borders", "Effacer les bordures"),
    }
}

/// The icon and the tooltip of a horizontal alignment. `Auto` shows as the
/// side it draws on, so it takes no face of its own and reads as Left.
pub fn h_align_face(align: CellHAlign) -> (icondata::Icon, TitleWords) {
    match align {
        CellHAlign::Auto | CellHAlign::Left => (
            icondata::LuAlignLeft,
            ambre_commands::words!("Align left", "Aligner \u{e0} gauche"),
        ),
        CellHAlign::Centre => (
            icondata::LuAlignCenter,
            ambre_commands::words!("Align center", "Centrer"),
        ),
        CellHAlign::Right => (
            icondata::LuAlignRight,
            ambre_commands::words!("Align right", "Aligner \u{e0} droite"),
        ),
        CellHAlign::Justify => (
            icondata::LuAlignJustify,
            ambre_commands::words!("Justify", "Justifier"),
        ),
    }
}

/// The icon and the tooltip of a vertical alignment.
pub fn v_align_face(align: CellVAlign) -> (icondata::Icon, TitleWords) {
    match align {
        CellVAlign::Top => (
            icondata::LuAlignVerticalJustifyStart,
            ambre_commands::words!("Align top", "Aligner en haut"),
        ),
        CellVAlign::Middle => (
            icondata::LuAlignVerticalJustifyCenter,
            ambre_commands::words!("Align middle", "Centrer verticalement"),
        ),
        CellVAlign::Bottom => (
            icondata::LuAlignVerticalJustifyEnd,
            ambre_commands::words!("Align bottom", "Aligner en bas"),
        ),
    }
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
