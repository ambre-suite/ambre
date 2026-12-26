//! The glyphs of one shaped run, as the document walk draws them
//! (`CANVAS-074`): its lines, the leaders of its tabs, its underlines and its
//! strike-throughs.

use ambre_core::index::{Pos, Span};
use ambre_core::{Px, Surface};
use ambre_draw::{
    Affine, Brush, Color, DrawSurface, LayoutText, Point, PositionedLayoutItem, Rect,
};

use crate::logic::layout::run::{ParleyRunData, RunLine, ShapedRun};
use crate::ui::cache::{RunCache, RunKey};
use crate::ui::walk::{Insertion, Placed};

/// Far enough past any page that a clip band never cuts a glyph vertically.
const BAND: Px<Surface> = Px::<Surface>::new(1.0e7);

/// Draw the glyphs of a run, building its drawing state on its first paint.
///
/// A line that carries insertions is drawn in slices, each clipped at an
/// insertion point and moved right by the widths before it (`PROSE-UI-199`).
pub(super) fn draw_run(
    surface: &mut dyn DrawSurface,
    cache: &mut RunCache,
    key: RunKey,
    run: &ShapedRun,
    placed: &Placed,
    color: Color,
    insertions: &[Insertion],
) {
    let data: &ParleyRunData = run.data();
    draw_leaders(surface, data, placed.origin, color);
    draw_letter(surface, data, placed, color);
    draw_numbers(surface, data, placed, color, insertions);
    // The glyph runs of a line follow each other in the order of its items,
    // so one walk of the items reaches them all. Parley walks a line from
    // its start to reach any item. A reach per glyph run then costs the
    // square of the style changes on the line.
    for on_line in cache
        .draw_state(key, run)
        .glyph_runs
        .chunk_by(|a, b| a.line == b.line)
    {
        let Some(first) = on_line
            .first()
            .filter(|at| placed.shows_line(at.top, at.bottom))
        else {
            continue;
        };
        let Some((line, shift)) = data.line(first.line) else {
            continue;
        };
        let text = data.line_text(first.line).unwrap_or(LayoutText::none());
        // A line shaped in a later segment is moved down to its place
        // (`PROSE-128`).
        let origin = placed.origin + (0.0, f64::from(shift.get()));
        let mut items = line.items().enumerate();
        for at in on_line {
            let Some((_, PositionedLayoutItem::GlyphRun(glyphs))) =
                items.find(|(index, _)| *index == at.item.to_usize())
            else {
                continue;
            };
            let mut cuts = insertions
                .iter()
                .filter(|cut| cut.line == at.line)
                .peekable();
            let (brush, color) = ink(&glyphs, color);
            if cuts.peek().is_none() {
                surface.draw_glyphs(&glyphs, text, &brush, run_at(&glyphs, origin));
                draw_lines(surface, &glyphs, origin, color);
                continue;
            }
            let band = BAND.get();
            let (mut from, mut shift) = (-band, 0.0);
            let slice = |surface: &mut dyn DrawSurface, from: f64, to: f64, shift: f64| {
                let left = origin.x + from + shift;
                let right = origin.x + to + shift;
                surface.push_clip(Rect::new(left, -band, right, band));
                let moved = origin + (shift, 0.0);
                surface.draw_glyphs(&glyphs, text, &brush, run_at(&glyphs, moved));
                draw_lines(surface, &glyphs, moved, color);
                surface.pop_clip();
            };
            for cut in cuts {
                let x = cut.x.get();
                if x > from {
                    slice(surface, from, x, shift);
                    from = x;
                }
                shift += cut.width.get();
            }
            slice(surface, from, band, shift);
        }
    }
}

/// Draw the letter of a drop cap with the first line of its paragraph
/// (`PROSE-FEAT-385`): a page that shows that line shows the letter.
fn draw_letter(surface: &mut dyn DrawSurface, data: &ParleyRunData, placed: &Placed, color: Color) {
    let Some(letter) = data.letter() else {
        return;
    };
    let tops = data.line_tops();
    let (Some(top), Some(bottom)) = (tops.first(), tops.get(1)) else {
        return;
    };
    if !placed.shows_line(*top, *bottom) {
        return;
    }
    let origin = placed.origin + (f64::from(letter.x.get()), f64::from(letter.y.get()));
    draw_apart(surface, (letter.layout, letter.text), origin, color);
}

/// Draw the number of each footnote call on the lines the page shows
/// (`PROSE-UI-638`). A number moves right with the text a composition makes
/// room for.
fn draw_numbers(
    surface: &mut dyn DrawSurface,
    data: &ParleyRunData,
    placed: &Placed,
    color: Color,
    insertions: &[Insertion],
) {
    let mut numbers = data.call_numbers().peekable();
    if numbers.peek().is_none() {
        return;
    }
    let tops = data.line_tops();
    for number in numbers {
        let line = number.line.to_usize();
        let (Some(top), Some(bottom)) = (tops.get(line), tops.get(line + 1)) else {
            continue;
        };
        if !placed.shows_line(*top, *bottom) {
            continue;
        }
        let x = f64::from(number.x.get());
        let room: f64 = insertions
            .iter()
            .filter(|cut| cut.line == number.line && cut.x.get() <= x)
            .map(|cut| cut.width.get())
            .sum();
        let origin = placed.origin + (x + room, f64::from(number.y.get()));
        draw_apart(surface, (number.layout, number.text), origin, color);
    }
}

/// Draw the glyphs of a text shaped apart from its run, from `origin`.
fn draw_apart(
    surface: &mut dyn DrawSurface,
    (layout, text): (&parley::Layout<ambre_draw::ParleyBrush>, &str),
    origin: Point,
    color: Color,
) {
    let text = LayoutText::from_byte(text, Pos::ZERO);
    for line in layout.lines() {
        for item in line.items() {
            if let PositionedLayoutItem::GlyphRun(glyphs) = item {
                let (brush, _) = ink(&glyphs, color);
                surface.draw_glyphs(&glyphs, text, &brush, run_at(&glyphs, origin));
            }
        }
    }
}

/// Draw the leaders the tabs of a run carry, on the baseline of their line
/// (`PROSE-FEAT-347`). A leader is a row of dots, a row of dashes or a line.
fn draw_leaders(surface: &mut dyn DrawSurface, data: &ParleyRunData, origin: Point, color: Color) {
    use crate::message::TabLeader;
    let width = ambre_core::Px::<ambre_core::Surface>::new(LEADER_STROKE);
    for mark in data.tab_leaders() {
        let Some((line, shift)) = data.line(mark.line) else {
            continue;
        };
        let y = origin.y + f64::from(shift.get() + line.metrics().baseline) - LEADER_STROKE;
        let (from, to) = (
            origin.x + f64::from(mark.from.get()),
            origin.x + f64::from(mark.to.get()),
        );
        // A dot and a dash each take a step of the row, the gap the rest.
        let (step, ink) = match mark.leader {
            TabLeader::None => continue,
            TabLeader::Line => (to - from, to - from),
            TabLeader::Dotted => (LEADER_DOT_STEP, LEADER_STROKE),
            TabLeader::Dashed => (LEADER_DASH_STEP, LEADER_DASH),
        };
        let mut x = from + (to - from).rem_euclid(step) / 2.0;
        while step > 0.0 && x + ink <= to + 0.01 {
            surface.stroke_line(ambre_draw::Line::new((x, y), (x + ink, y)), color, width);
            x += step;
        }
    }
}

/// The thickness of a leader, in pixels of the page.
const LEADER_STROKE: f64 = 1.0;
/// The pitch of a dotted leader.
const LEADER_DOT_STEP: f64 = 3.5;
/// The pitch and the length of a dash of a dashed leader.
const LEADER_DASH_STEP: f64 = 6.0;
const LEADER_DASH: f64 = 3.5;

/// The brush and the colour a glyph run is drawn in: the ink its mark set
/// on it (`PROSE-UI-210`), or `page` when none did. An unmarked run holds
/// the default brush, which is transparent.
fn ink(glyphs: &parley::GlyphRun<'_, ambre_draw::ParleyBrush>, page: Color) -> (Brush, Color) {
    match &glyphs.style().brush {
        Brush::Solid(marked) if glyphs.style().brush != Brush::default() => {
            (Brush::Solid(*marked), *marked)
        }
        _ => (Brush::Solid(page), page),
    }
}

/// Where a glyph run is drawn from: its line's `origin`, moved along the line
/// to the run and down to its baseline. `draw_glyphs` places each glyph from
/// that point, so a line top would draw the glyphs above their line.
fn run_at(glyphs: &parley::GlyphRun<'_, ambre_draw::ParleyBrush>, origin: Point) -> Affine {
    let at = origin + (f64::from(glyphs.offset()), f64::from(glyphs.baseline()));
    Affine::translate(at.to_vec2())
}

/// Draw the underline and the strike-through a glyph run carries, at the
/// offsets and thicknesses its font gives (`PROSE-UI-209`). The run's line
/// is drawn from `origin`.
fn draw_lines(
    surface: &mut dyn DrawSurface,
    glyphs: &parley::GlyphRun<'_, ambre_draw::ParleyBrush>,
    origin: Point,
    color: Color,
) {
    let style = glyphs.style();
    let metrics = glyphs.run().metrics();
    let lines = [
        (
            style.underline.as_ref(),
            metrics.underline_offset,
            metrics.underline_size,
        ),
        (
            style.strikethrough.as_ref(),
            metrics.strikethrough_offset,
            metrics.strikethrough_size,
        ),
    ];
    let left = origin.x + f64::from(glyphs.offset());
    let right = left + f64::from(glyphs.advance());
    for (line, offset, size) in lines {
        let Some(line) = line else {
            continue;
        };
        let size = line.size.unwrap_or(size);
        let offset = line.offset.unwrap_or(offset);
        let at = origin.y + f64::from(glyphs.baseline() - offset + size / 2.0);
        surface.stroke_line(
            ambre_draw::Line::new((left, at), (right, at)),
            color,
            ambre_core::Px::<ambre_core::Surface>::new(f64::from(size)),
        );
    }
}

/// Draw every glyph of a shaped text from `at`, its top-left corner.
pub(crate) fn draw_shape(
    surface: &mut dyn DrawSurface,
    shape: &ShapedRun,
    at: Point,
    color: Color,
) {
    let data = shape.data();
    for index in Span::from_len(Pos::<RunLine>::ZERO, data.line_count()) {
        draw_line(surface, data, index, at, color);
    }
}

/// Draw the lines of a run its page shows (`PROSE-IO-131`), with no drawing
/// state kept. A print draws each page once, so a state built for it would
/// read the glyphs of the run a second time.
pub(super) fn draw_once(
    surface: &mut dyn DrawSurface,
    run: &ShapedRun,
    placed: &Placed,
    color: Color,
) {
    let data = run.data();
    draw_leaders(surface, data, placed.origin, color);
    draw_letter(surface, data, placed, color);
    draw_numbers(surface, data, placed, color, &[]);
    let tops = data.line_tops();
    let edges = tops.iter().zip(tops.iter().skip(1));
    for (index, (top, bottom)) in edges.enumerate() {
        if placed.shows_line(*top, *bottom) {
            let index = Pos::<RunLine>::from_usize(index);
            draw_line(surface, data, index, placed.origin, color);
        }
    }
}

/// Draw the glyphs of one line of a run drawn from `at`.
fn draw_line(
    surface: &mut dyn DrawSurface,
    data: &ParleyRunData,
    index: Pos<RunLine>,
    at: Point,
    color: Color,
) {
    let Some((line, shift)) = data.line(index) else {
        return;
    };
    let text = data.line_text(index).unwrap_or(LayoutText::none());
    let origin = at + (0.0, f64::from(shift.get()));
    for item in line.items() {
        if let PositionedLayoutItem::GlyphRun(glyphs) = item {
            let (brush, color) = ink(&glyphs, color);
            surface.draw_glyphs(&glyphs, text, &brush, run_at(&glyphs, origin));
            draw_lines(surface, &glyphs, origin, color);
        }
    }
}
