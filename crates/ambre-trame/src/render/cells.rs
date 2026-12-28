// ambre-trame/src/render/cells.rs.rs
//
// Part of the Trame software renderer, split out of render.rs by concern.
// Submodule of `render`; reaches sibling helpers, constants and imports through
// the `use super::*` glob (the parent re-exports every renderer item).

use super::content::{TextFit, Under, cell_alignment, cell_v_offset, rgb};
use super::narrow::{FIT_SLACK, narrow_number};
use super::*;
use crate::message::Overwide;
use ambre_core::index::Delta;
use ambre_core::{Px, Surface, View};

// -----------------------------------------------------------------------------
// draw_cells_on -- cell backgrounds + body text
// -----------------------------------------------------------------------------

/// Width (logical px) of the consecutive *empty* neighbour columns a non-wrapped
/// overflowing cell may spill its text over. The walk starts at `at` and steps
/// by `step` (`+1` right, `-1` left). It stops at whichever comes first: the
/// first non-empty neighbour, the grid edge, or `need` pixels of spill covered
/// (Excel/Sheets overflow, `trame-cell-rendering`). The result never exceeds
/// `need`.
pub(super) fn spill_width<E: Fn(CellPos) -> bool>(
    layout: &GridLayout<'_>,
    at: CellPos,
    step: Delta<Col>,
    need: Px<Surface>,
    is_empty: &E,
) -> Px<Surface> {
    let mut acc = Px::<Surface>::ZERO;
    let mut next = at.col.checked_offset(step);
    while let Some(c) = next
        && acc < need
        && c < layout.total_cols.as_end()
    {
        if !is_empty(CellPos::new(at.row, c)) {
            break;
        }
        acc += layout.col_w(c);
        next = c.checked_offset(step);
    }
    acc.min(need)
}

/// The mark that ends a line cut short of its room (`TRAME-UI-204`).
const ELLIPSIS: char = '\u{2026}';

/// A line made to fit its room, and the width it takes. A text keeps its head,
/// then an ellipsis (`TRAME-UI-204`). A number is rounded or marked
/// (`TRAME-UI-266`).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct CutLine {
    /// What shows in place of the line.
    pub(super) text: String,
    /// The width the shaped text takes.
    pub(super) width: Px<Surface>,
}

/// The longest head of `text` that fits `room` once an ellipsis follows it,
/// as `width_of` measures a shaped text. A room too narrow for any head
/// holds the ellipsis alone. The widths grow with the head, so a binary
/// search over the character count finds it in a few shapes.
pub(super) fn cut_to_room(
    text: &str,
    room: Px<Surface>,
    mut width_of: impl FnMut(&str) -> Px<Surface>,
) -> CutLine {
    let ends: Vec<usize> = text
        .char_indices()
        .map(|(i, _)| i)
        .skip(1)
        .chain(std::iter::once(text.len()))
        .collect();
    let head = |end: usize| -> String {
        let mut out = String::with_capacity(end + ELLIPSIS.len_utf8());
        out.push_str(text.get(..end).unwrap_or_default());
        out.push(ELLIPSIS);
        out
    };
    let fitting = ends.partition_point(|&end| width_of(&head(end)) <= room);
    let text = head(
        fitting
            .checked_sub(1)
            .and_then(|last| ends.get(last))
            .copied()
            .unwrap_or(0),
    );
    let width = width_of(&text);
    CutLine { text, width }
}

/// Draw the background fill and body text for each supplied cell.
///
/// `cells` yields `(at, content)` for the cells that exist (on screen: the
/// cells received from the Logic thread; for PDF: every used cell). Each gets an
/// opaque `palette.content_bg` fill, followed by its text when `text_pass`. On
/// screen that fill is what lifts a cell out of the "pending" grey.
///
/// `is_empty(at)` reports whether a neighbour cell carries no visible text,
/// so a non-wrapped overflowing line may spill over it. Overflow direction
/// follows the resolved alignment: left text spills right, right text spills
/// left, centred text both ways. The spill stops at the first non-empty neighbour.
/// A line the room still cannot hold ends on an ellipsis there
/// (`TRAME-UI-204`, `trame-cell-rendering`).
///
/// Grid lines are *not* drawn here: call [`draw_grid_lines_on`] afterwards so the
/// separators sit on top of the fills. Returns the number of cells that actually
/// had non-empty text drawn (font-independent count for stats/tests).
pub fn draw_cells_on<'a, S, I, E>(
    surface: &mut S,
    layout: &GridLayout<'_>,
    palette: &Palette,
    pen: TextPen<'_>,
    cells: I,
    is_empty: E,
) -> ambre_core::Count<ambre_canvas::CellsDrawn>
where
    S: DrawSurface,
    I: IntoIterator<Item = (CellPos, CellContent<'a>)>,
    E: Fn(CellPos) -> bool,
{
    let TextPen {
        font_cx,
        cache: text_cache,
        pass: text_pass,
    } = pen;
    let mut drawn = ambre_core::Count::<ambre_canvas::CellsDrawn>::ZERO;

    for (at, content) in cells {
        let content = content.laid_out();
        let CellPos { row, col } = at;
        let rect = layout.cell_rect(at);
        // Per-cell metrics (variable column width / row height).
        // The surface draws in bare f64: the lengths unwrap once, here.
        let col_w = layout.col_w(col).get();
        let row_h = layout.row_h(row);
        // The padding scales with the zoom, so a line fits at every zoom or at
        // none.
        let cell_max_width = (col_w - 2.0 * layout.pad_x().get()).max(0.0) as f32;
        // Lift the cell out of the pending grey with its fill (the manual fill
        // colour if set, else the opaque content background).
        let bg = content.bg.map(rgb).unwrap_or(palette.content_bg);
        surface.fill_rect(rect, bg);
        if let Some(bar) = &content.bar {
            let ink = content.fg.map(rgb).unwrap_or(palette.cell_text);
            draw_bar(surface, layout, rect, bar, Under { fill: bg, ink });
        }

        // Borders are a separate pass (draw_cell_borders_on) AFTER the grid lines,
        // so a deliberate border is never overpainted by a faint separator.

        if text_pass == TextPass::Shapes || content.text.is_empty() {
            continue;
        }

        // Wrap constrains the layout to the cell width so parley breaks lines;
        // otherwise the text lays out unbounded (Excel-style overflow). We always
        // shape left-aligned and position the run horizontally ourselves. Parley's
        // own alignment needs a finite advance, and an unbounded (non-wrap) layout
        // would push centred/right text off-screen.
        let wraps = content.wrap == ambre_core::Wrapping::Wrap;
        // A clipped line never spills and never takes an ellipsis: it is cut
        // at the cell's own box (`TRAME-UI-211`).
        let clips = content.wrap == ambre_core::Wrapping::Clip;
        let max_w = if wraps { cell_max_width } else { f32::MAX };
        // True zoom: the glyph size scales with the grid (the per-axis metrics
        // already do via `col_w`/`row_h`).
        let font_size = super::cell_font_size(content.size).zoomed(layout.zoom);
        let look = ambre_canvas::Look {
            weight: content.bold.into(),
            slant: content.italic,
            family: content.font,
            word_break: content.wrap.word_break(),
            ..ambre_canvas::Look::body(font_size, Px::<View>::new(max_w))
        };
        let layout_text: &Layout<ParleyBrush> =
            text_cache.get_or_build(font_cx, content.text, look);
        let text_h = layout_text.height() as f64;
        let mut text_w = layout_text.width() as f64;
        let fit = TextFit {
            box_height: row_h,
            text_height: Px::<Surface>::new(text_h),
        };
        let y_off = cell_v_offset(content.v_align, fit).get();
        let avail = cell_max_width as f64;
        // A non-wrapped single line wider than its column spills into empty
        // neighbour cells (`trame-cell-rendering`); wrapped or multi-line text is
        // clipped to its own box. `single_line` guards against newlines pushing a
        // non-wrap value taller than the row -- that case clips like wrap does.
        // The width of a text shaped as the cell shapes its own.
        let mut measure = |t: &str| {
            Px::<Surface>::new(f64::from(text_cache.get_or_build(font_cx, t, look).width()))
        };
        let align = cell_alignment(content.h_align, content.numeric);
        let single_line = text_h <= row_h.get();
        let overflow = !wraps && !clips && single_line && text_w > avail;
        // The text drawn when it is not the cell's own. A text short of room
        // shows its head and an ellipsis (`TRAME-UI-204`). A number shows
        // fewer decimals or marks (`TRAME-UI-266`).
        let mut shown: Option<String> = None;
        if content.overwide != Overwide::Cut && text_w > avail + FIT_SLACK.get() {
            let narrow = narrow_number(&content, Px::<Surface>::new(avail), &mut measure);
            text_w = narrow.width.get();
            shown = Some(narrow.text);
        }
        let (x_off, clip_rect, needs_clip) = if overflow {
            // Extend the clip rect into the empty neighbours in the spill
            // direction(s); the text is shifted so its anchored edge stays put.
            let need = Px::<Surface>::new(text_w - avail);
            match align {
                Alignment::Center => {
                    let half = need / 2.0;
                    let left =
                        spill_width(layout, at, Delta::<Col>::new(-1), half, &is_empty).get();
                    let right =
                        spill_width(layout, at, Delta::<Col>::new(1), half, &is_empty).get();
                    let clip = Rect::new(rect.x0 - left, rect.y0, rect.x1 + right, rect.y1);
                    let room = avail + left + right;
                    if room < text_w {
                        let cut = cut_to_room(content.text, Px::<Surface>::new(room), &mut measure);
                        let w = cut.width.get();
                        shown = Some(cut.text);
                        (-left + ((room - w) / 2.0).max(0.0), clip, true)
                    } else {
                        (-left, clip, true)
                    }
                }
                Alignment::End | Alignment::Right => {
                    let left =
                        spill_width(layout, at, Delta::<Col>::new(-1), need, &is_empty).get();
                    let clip = Rect::new(rect.x0 - left, rect.y0, rect.x1, rect.y1);
                    if avail + left < text_w {
                        let cut = cut_to_room(
                            content.text,
                            Px::<Surface>::new(avail + left),
                            &mut measure,
                        );
                        text_w = cut.width.get();
                        shown = Some(cut.text);
                    }
                    // Right-anchored: keep the right edge inside the cell content
                    // box (negative offset), clipped on the left at the spill.
                    (avail - text_w, clip, true)
                }
                _ => {
                    let right =
                        spill_width(layout, at, Delta::<Col>::new(1), need, &is_empty).get();
                    let clip = Rect::new(rect.x0, rect.y0, rect.x1 + right, rect.y1);
                    if avail + right < text_w {
                        let cut = cut_to_room(
                            content.text,
                            Px::<Surface>::new(avail + right),
                            &mut measure,
                        );
                        shown = Some(cut.text);
                    }
                    (0.0, clip, true)
                }
            }
        } else {
            // Fits, clipped, or wrapped / multi-line: position within the cell
            // content box, and clip the cases that can overshoot it.
            let x = match align {
                Alignment::Center => ((avail - text_w) / 2.0).max(0.0),
                Alignment::End | Alignment::Right => (avail - text_w).max(0.0),
                _ => 0.0,
            };
            (x, rect, wraps || !single_line || (clips && text_w > avail))
        };
        if needs_clip {
            surface.push_clip(clip_rect);
        }
        let fg = content.fg.map(rgb).unwrap_or(palette.cell_text);
        let origin_x = rect.x0 + layout.pad_x().get() + x_off;
        let text = shown.as_deref().unwrap_or(content.text);
        let layout_text = text_cache.get_or_build(font_cx, text, look);
        draw_layout_runs_decorated(
            surface,
            layout_text,
            text,
            Point::new(origin_x, rect.y0 + y_off),
            fg,
            font_size,
            Decoration::of(&content),
        );
        if needs_clip {
            surface.pop_clip();
        }
        drawn = drawn.incremented();
    }

    drawn
}
