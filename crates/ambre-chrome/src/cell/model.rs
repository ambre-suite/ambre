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

/// The presets of the grid of borders, in its order: two rows of five
/// (`CHROME-416`).
pub const BORDER_GRID: [BorderPreset; 10] = [
    BorderPreset::All,
    BorderPreset::Inner,
    BorderPreset::InnerHorizontal,
    BorderPreset::InnerVertical,
    BorderPreset::Outline,
    BorderPreset::Top,
    BorderPreset::Bottom,
    BorderPreset::Left,
    BorderPreset::Right,
    BorderPreset::None,
];

/// The lines the line list offers, in its order, each with its name.
pub const BORDER_LINES: [(BorderLine, TitleWords); 6] = [
    (BorderLine::Solid, ambre_commands::words!("Solid")),
    (BorderLine::Medium, ambre_commands::words!("Medium")),
    (BorderLine::Thick, ambre_commands::words!("Thick")),
    (BorderLine::Dashed, ambre_commands::words!("Dashed")),
    (BorderLine::Dotted, ambre_commands::words!("Dotted")),
    (BorderLine::Double, ambre_commands::words!("Double")),
];

/// The tooltip of a preset of the grid of borders.
pub const fn preset_words(preset: BorderPreset) -> TitleWords {
    match preset {
        BorderPreset::All => ambre_commands::words!("All borders"),
        BorderPreset::Inner => ambre_commands::words!("Inner borders"),
        BorderPreset::InnerHorizontal => {
            ambre_commands::words!("Inner horizontal")
        }
        BorderPreset::InnerVertical => {
            ambre_commands::words!("Inner vertical")
        }
        BorderPreset::Outline => {
            ambre_commands::words!("Outer borders")
        }
        BorderPreset::Top => ambre_commands::words!("Top border"),
        BorderPreset::Bottom => ambre_commands::words!("Bottom border"),
        BorderPreset::Left => ambre_commands::words!("Left border"),
        BorderPreset::Right => ambre_commands::words!("Right border"),
        BorderPreset::None => ambre_commands::words!("Clear borders"),
    }
}

/// The icon and the tooltip of a horizontal alignment. `Auto` shows as the
/// side it draws on, so it takes no face of its own and reads as Left.
pub fn h_align_face(align: CellHAlign) -> (icondata::Icon, TitleWords) {
    match align {
        CellHAlign::Auto | CellHAlign::Left => {
            (icondata::LuAlignLeft, ambre_commands::words!("Align left"))
        }
        CellHAlign::Centre => (
            icondata::LuAlignCenter,
            ambre_commands::words!("Align center"),
        ),
        CellHAlign::Right => (
            icondata::LuAlignRight,
            ambre_commands::words!("Align right"),
        ),
        CellHAlign::Justify => (icondata::LuAlignJustify, ambre_commands::words!("Justify")),
    }
}

/// The icon and the tooltip of a vertical alignment.
pub fn v_align_face(align: CellVAlign) -> (icondata::Icon, TitleWords) {
    match align {
        CellVAlign::Top => (
            icondata::LuAlignVerticalJustifyStart,
            ambre_commands::words!("Align top"),
        ),
        CellVAlign::Middle => (
            icondata::LuAlignVerticalJustifyCenter,
            ambre_commands::words!("Align middle"),
        ),
        CellVAlign::Bottom => (
            icondata::LuAlignVerticalJustifyEnd,
            ambre_commands::words!("Align bottom"),
        ),
    }
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
