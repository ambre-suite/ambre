//! The timings of the phases of one frame, for the performance HUD.

use ambre_core::{FracMs, TimeSpan};

/// Sub-phase timings for one frame.
///
/// All times are spans of the page clock, read through `performance.now()`.
/// The GPU work (copy_texture, blit pass, present) happens after these CPU
/// phases return and is measured separately as `last_gpu` in `UiState`.
#[derive(Default, Clone, Copy)]
pub struct DrawStats {
    /// Cells layer non-text geometry: pending bg, received-cell fills,
    /// grid lines. Zero on overlay-only frames.
    pub background: TimeSpan<FracMs>,
    /// Cells layer text (parley shaping + glyph atlas + push_glyph per cell).
    /// Zero on overlay-only frames or when `text_pass` is false.
    pub cells: TimeSpan<FracMs>,
    /// Overlay layer non-HUD: header backgrounds, active tints, separator
    /// lines, active border, header labels.
    pub headers: TimeSpan<FracMs>,
    /// Number of cells with non-empty text actually drawn this frame.
    pub cells_drawn: ambre_core::Count<ambre_canvas::CellsDrawn>,
    /// Latest measured input->caret latency (keydown to caret paint).
    /// Read against the keystroke-to-draft budget of `ambre-spec-budgets.md`.
    pub input_latency: TimeSpan<FracMs>,
}
