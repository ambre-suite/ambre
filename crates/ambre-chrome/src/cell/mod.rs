//! The cell controls Prose and Trame share (`CHROME-634`): the borders, the
//! two alignments and the edit a control hands its application.
//!
//! The values both Logic threads read live in `ambre_core::cell`. This module
//! holds what the panel draws. It names neither application (`CHROME-635`).

mod controls;
/// The glyphs of the borders, the lines, the rows, the columns and the merge.
pub mod glyphs;
mod model;

pub use controls::{BorderColour, BorderGrid, BorderLineList, CellHAlignBar, CellVAlignBar};
pub use glyphs::{border_glyph, line_glyph};
pub use model::{
    BORDER_GRID, BORDER_LINES, CellEdit, MergeGesture, h_align_face, preset_words, v_align_face,
};
