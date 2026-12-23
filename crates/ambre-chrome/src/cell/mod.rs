//! The cell controls both table applications share (`CHROME-651`). They are the
//! fill, the borders, the two alignments, the merge and the groups of the
//! rows and columns section. Each hands its application one edit.
//!
//! The values both Logic threads read live in `ambre_core::cell`. This module
//! holds what the panel draws. It names neither application (`CHROME-635`).

/// The fill, the merge split button and the groups of rows and columns.
mod actions;
/// The grid of borders, its pen, and the two alignment bars.
mod controls;
/// The glyphs of the borders, the lines, the rows, the columns and the merge.
pub mod glyphs;
/// The edit a shared cell control hands its application, and its words.
mod model;

pub use actions::{CellFill, LineGroup, MergeSplit, cell_parts};
pub use controls::{BorderColour, BorderGrid, BorderLineList, CellHAlignBar, CellVAlignBar};
pub use glyphs::{border_glyph, line_glyph};
pub use model::{
    BORDER_GRID, BORDER_LINES, CellEdit, MergeGesture, h_align_face, preset_words, v_align_face,
};
