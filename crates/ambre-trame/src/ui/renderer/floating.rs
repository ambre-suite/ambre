//! The charts over the cells, and the marks of the selected one.

use ambre_chart::ChartInks;
use ambre_core::{Px, Surface};
use ambre_draw::{Color, DrawSurface, Rect};

use super::cells::Pane;
use super::covered::Covers;
use crate::CellRect;
use crate::message::{FloatingBody, LineNames, SeriesIn};
use crate::render::{PictureInks, draw_chart_on, draw_picture_on};
use crate::ui::floating::Grip;
use crate::ui::grid::TrameUiState;
use ambre_canvas::{Palette, Theme};

/// The side of a handle of the selected object.
const HANDLE: Px<Surface> = Px::<Surface>::new(8.0);

/// The colours of a chart in `theme`.
pub(crate) fn chart_inks(theme: Theme) -> ChartInks {
    match theme {
        Theme::Light => ChartInks::LIGHT,
        Theme::Dark => ChartInks::DARK,
    }
}

/// The colours of a picture that shows no samples in `theme`.
fn picture_inks(theme: Theme) -> PictureInks {
    let palette = theme.palette();
    PictureInks {
        text: palette.cell_text,
        rule: palette.sheet_border,
        error: palette.cell_error,
    }
}

/// Draw the objects over the cells, inside `strip`. An object follows the
/// pane it lies in, so a frozen band cuts it as it cuts the cells.
pub fn draw_floating<S: DrawSurface>(
    surface: &mut S,
    state: &TrameUiState,
    theme: Theme,
    strip: Option<Rect>,
) {
    let inks = chart_inks(theme);
    for pane in Pane::all() {
        let shown = strip.map_or(pane.rect(state), |strip| pane.rect(state).intersect(strip));
        if shown.is_zero_area() {
            continue;
        }
        surface.push_clip(shown);
        surface.push_transform(pane.camera(state));
        for view in state.floating.all() {
            let at = state.floating_rect(view);
            if !pane.shows(state, at) {
                continue;
            }
            // The text of a cell, or of an object under this one, does not
            // show through it (`TRAME-UI-402`).
            if let FloatingBody::Picture(address) = &view.body {
                surface.raise();
                let address = address.as_ref();
                let shown = state.floating.media(address);
                draw_picture_on(surface, address, shown, at, picture_inks(theme));
            } else if let Some(laid) = state.floating.laid(&view.id) {
                surface.raise();
                draw_chart_on(surface, laid, at, &inks, theme.palette().sheet_border);
            }
        }
        surface.pop_transform();
        surface.pop_clip();
    }
}

/// Outline the selected object, its handles, and the cells it reads.
pub(super) fn draw_floating_selection<S: DrawSurface>(
    surface: &mut S,
    state: &TrameUiState,
    palette: &Palette,
    covers: &Covers,
) {
    let Some(view) = state.floating.selected() else {
        return;
    };
    let cells = Rect::new(
        state.header_w().get(),
        state.header_h().get(),
        state.canvas_width.get(),
        state.grid_bottom().get(),
    );
    surface.push_clip(cells);
    if let FloatingBody::Chart(chart) = &view.body
        && let Some(source) = &chart.source
        && source.sheet == state.active_sheet
    {
        let source = &source.source;
        tint(
            surface,
            state,
            covers,
            source.range,
            palette.selection.with_alpha(0.10),
        );
        let mut heads = source.range;
        match source.series_in {
            SeriesIn::Columns => heads.bottom_right.col = heads.top_left.col,
            SeriesIn::Rows => heads.bottom_right.row = heads.top_left.row,
        }
        if source.heads.places == LineNames::Names {
            tint(
                surface,
                state,
                covers,
                heads,
                palette.selection.with_alpha(0.12),
            );
        }
    }
    surface.pop_clip();
    let rect = state.floating_rect(view);
    for pane in Pane::all() {
        if !pane.shows(state, rect) {
            continue;
        }
        let on_screen = pane.camera(state).transform_rect_bbox(rect);
        // A handle on the edge of a pane still shows whole.
        surface.push_clip(pane.rect(state));
        surface.stroke_rect(on_screen, palette.selection, Px::<Surface>::new(1.5));
        for &grip in Grip::handles_of(&view.body) {
            let handle = Rect::from_center_size(grip.on(on_screen), (HANDLE.get(), HANDLE.get()));
            surface.fill_rect(handle, palette.content_bg);
            surface.stroke_rect(handle, palette.selection, Px::<Surface>::new(1.5));
        }
        surface.pop_clip();
    }
}

/// Tint the cells of `range` the grid shows and no object covers.
fn tint<S: DrawSurface>(
    surface: &mut S,
    state: &TrameUiState,
    covers: &Covers,
    range: CellRect,
    color: Color,
) {
    if let Some(rect) = state.range_pixel_rect(range) {
        covers.show(surface, rect, |surface| surface.fill_rect(rect, color));
    }
}
