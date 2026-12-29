// ambre-trame/src/ui/renderer/edit.rs
// Inline cell editor rendering: delegates to the shared `ambre_canvas::TextEditor`
// core (parley PlainEditor). The core lays out the buffer and resolves any queued
// pointer hits against that layout. It paints the selection band, the glyphs (with
// the live IME preedit) and the caret. This module only supplies the cell geometry
// + pinned style and paints the edit field background under it.

use super::*;

use ambre_canvas::TextEditorStyle;

/// Apply the queued edits of the open session against this frame's layout.
/// Answers the field the text takes, or `None` while its cell is not on screen.
///
/// The text of a cell wraps to the width of the cell, as the cell shows it. A
/// formula is one line, so its field grows instead. It grows to the right, then
/// to the left once it meets the edge of the grid. It wraps past the whole
/// width (`TRAME-UI-365`).
pub fn lay_edit(
    state: &TrameUiState,
    palette: &Palette,
    editor: &mut CellEditor,
    font_cx: &mut FontContext,
) -> Option<Rect> {
    // The formula of another sheet has no cell here.
    let cell = (editor.sheet == state.active_sheet)
        .then(|| state.cell_pixel_rect(editor.at))
        .flatten();

    // Match the cell's pinned formatting so the edit looks like the result.
    let (bold, italic) = state
        .cell_cache
        .get(&editor.at)
        .filter(|_| cell.is_some())
        .map(|c| (c.bold, c.italic))
        .unwrap_or_default();
    editor.core.set_style(TextEditorStyle {
        weight: ambre_core::Bounded::<ambre_core::FontWeight>::of(bold),
        italic,
        family: ambre_core::FontFamily::Sans,
        base_size: BODY_SIZE,
        color: palette.cell_text,
        underline: ambre_core::Underline::Plain,
        strikethrough: ambre_core::Strikethrough::Plain,
        line_height: ambre_canvas::LineHeight::Metrics,
    });

    // A formula holds no space, and its field shows it whole all the same.
    editor.core.set_word_break(ambre_core::WordBreak::Anywhere);

    let pad = CELL_PAD_X.zoomed_on_surface(state.zoom).get();
    let (left, right) = (state.header_w().get(), state.canvas_width.get());
    // A length on the surface is the same length on the view: only the origin
    // of a coordinate differs.
    let wrap_w = |grows: bool| {
        let room = match cell {
            Some(cell) if !grows => cell.width(),
            _ => right - left,
        };
        ambre_core::Px::<ambre_core::Surface>::new((room - 2.0 * pad).max(1.0))
            .in_view(ambre_core::Px::<ambre_core::Surface>::ZERO)
    };
    let is_formula = |editor: &CellEditor| editor.core.text().starts_with('=');
    let before = is_formula(editor);
    // The edits run whether the cell shows or not: a commit reads the buffer.
    editor.core.flush(font_cx, wrap_w(before), state.zoom);
    // One of them can make the text a formula, which takes another width.
    let grows = is_formula(editor);
    if grows != before {
        editor.core.flush(font_cx, wrap_w(grows), state.zoom);
    }

    let cell = cell?;
    // The field grows downward to fit every line, over the cells below, and is
    // never shorter than the row.
    let text_h = editor
        .core
        .layout_height()
        .unwrap_or(ambre_core::Px::<ambre_core::View>::ZERO)
        .on_surface(ambre_core::Px::<ambre_core::Surface>::ZERO)
        .get();
    let height = if text_h + 2.0 * pad <= cell.height() {
        cell.height()
    } else {
        text_h + 2.0 * pad
    };
    let (x, width) = if grows {
        let text_w = editor
            .core
            .layout()
            .map_or(0.0, |layout| f64::from(layout.width()));
        let caret = f64::from(ambre_canvas::CARET_WIDTH.get());
        let width = (text_w + caret + 2.0 * pad)
            .max(cell.width())
            .min(right - left);
        (cell.x0.min(right - width).max(left), width)
    } else {
        (cell.x0, cell.width())
    };
    Some(Rect::new(x, cell.y0, x + width, cell.y0 + height))
}

/// Where the text of the open session starts in its `field`. A layout that
/// fits the row stays vertically centred, as the static cell. A taller one
/// top-aligns with a small pad, so line 0 reads at the top.
pub fn edit_origin(state: &TrameUiState, editor: &CellEditor, field: Rect) -> ambre_draw::Point {
    let pad = CELL_PAD_X.zoomed_on_surface(state.zoom).get();
    let text_h = editor
        .core
        .layout_height()
        .unwrap_or(ambre_core::Px::<ambre_core::View>::ZERO)
        .on_surface(ambre_core::Px::<ambre_core::Surface>::ZERO)
        .get();
    let row = state
        .cell_pixel_rect(editor.at)
        .map_or(field.height(), |cell| cell.height());
    let y_off = if text_h + 2.0 * pad <= row {
        ((row - text_h) / 2.0).max(0.0)
    } else {
        pad
    };
    ambre_draw::Point::new(field.x0 + pad, field.y0 + y_off)
}

/// Draw the active edit session over the cell: a content-coloured field, then the
/// shared editor overlay (selection + text + caret). Called on the overlay layer
/// after `draw_overlay`, so it sits above the active-cell border and the grid.
/// `field` is the answer of [`lay_edit`] this frame.
///
/// Answers where the caret was laid out, in canvas pixels, so the host can
/// place the input pipe on it (`CHROME-007`).
pub fn draw_edit<S: DrawSurface>(
    surface: &mut S,
    state: &TrameUiState,
    palette: &Palette,
    editor: &mut CellEditor,
    field: Rect,
    caret: ambre_canvas::Caret,
) -> Option<Rect> {
    let origin = edit_origin(state, editor, field);
    surface.push_clip(field);
    // Content-coloured field over the underlying cell + active border interior.
    surface.fill_rect(field, palette.content_bg);
    // Selection band + glyphs (incl. IME preedit) + blinking caret.
    editor
        .core
        .render(surface, origin, palette.selection, caret);
    surface.pop_clip();
    // A field wider or taller than its cell leaves the border of the cell.
    if state
        .cell_pixel_rect(editor.at)
        .is_some_and(|cell| cell != field)
    {
        surface.stroke_rect(
            field,
            palette.selection,
            ambre_core::Px::<ambre_core::Surface>::new(2.0),
        );
    }
    let caret = editor.core.caret_local()?;
    Some(Rect::new(
        origin.x + caret.x0,
        origin.y + caret.y0,
        origin.x + caret.x1,
        origin.y + caret.y1,
    ))
}
