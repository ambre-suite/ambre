//! The sizes of the grid chrome, the look of the grid, and the conversion
//! between grid surface and view pixels.

use crate::{Col, Row};
use ambre_core::index::Len;
use ambre_core::{Doc, Px, Surface, View};

/// Height of the column-letter strip at zoom 1.
pub const HEADER_HEIGHT: Px<Surface> = Px::<Surface>::new(26.0);

/// The narrowest the row-number strip gets at zoom 1. Five digits fit it, so
/// it widens only past row 99 999 (`TRAME-UI-198`).
pub const HEADER_WIDTH: Px<Surface> = Px::<Surface>::new(40.0);

/// The room a row number keeps on each side inside its strip, at zoom 1.
pub const HEADER_PAD_X: Px<Doc> = Px::<Doc>::new(4.0);

/// Whether the grid draws its header strips, the column letters and the row
/// numbers (`CHROME-276`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HeaderStrips {
    /// No strip shows: the cells start at the corner of the canvas.
    Hidden,
    /// Both strips show.
    #[default]
    Shown,
}

/// How this user sees the grid: its separators and its header strips. The
/// two toggles of the status bar write it, and the view polls it each frame.
/// It is view state alone: it reaches no document and no collaborator
/// (`CHROME-149`, `CHROME-276`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct GridLook {
    /// Whether the separators between the cells show.
    pub gridlines: crate::render::Gridlines,
    /// Whether the header strips show.
    pub headers: HeaderStrips,
}

/// Half-width (logical px) of the grab band straddling a header boundary that
/// arms a resize drag (`trame-resize`). A press within +/- this of a column's right
/// edge (resp. a row's bottom edge) resizes instead of selecting.
pub const RESIZE_BAND: Px<Surface> = Px::<Surface>::new(4.0);

pub(super) const PADDING_ROWS: Len<Row> = Len::<Row>::new(20);

pub(super) const PADDING_COLS: Len<Col> = Len::<Col>::new(5);

/// Side of the square autofill handle drawn at the selection's bottom-right
/// corner, in device pixels (`trame-autofill`).
pub const FILL_HANDLE_SIZE: Px<Surface> = Px::<Surface>::new(7.0);

/// Side of the square Excel-style autofilter button drawn at the right edge of
/// each current-region header cell, in device pixels at 100% zoom
/// (`trame-shared-filter`). Scaled by the grid zoom in
/// [`filter_button_rect`](super::TrameUiState::filter_button_rect).
pub const FILTER_BUTTON_SIZE: Px<Surface> = Px::<Surface>::new(13.0);

/// The grid surface's pixel under view coordinate `v`. The surface's top-left
/// corner is the canvas's, so the two spaces differ only in precision.
pub(crate) fn on_grid(v: Px<View>) -> Px<Surface> {
    v.on_surface(Px::<Surface>::ZERO)
}

/// The view coordinate of grid surface pixel `s`: the inverse of [`on_grid`].
pub(crate) fn in_view(s: Px<Surface>) -> Px<View> {
    s.in_view(Px::<Surface>::ZERO)
}
