//! A body drawn with the looks of its runs and of its paragraphs.
//!
//! The walk and the inline editor read the same [`body_spans`] and paint the
//! same markers. So a text keeps its look when an edit opens
//! (`TOILE-UI-501`).

use ambre_canvas::{Palette, SpanShape, TextLength, hundredths, paragraph_start};
use ambre_core::cell::CellVAlign;
use ambre_core::index::{Pos, Span};
use ambre_core::{Board, Byte, Char, Doc, Flag as _, Px, Rgba, Slant};
use ambre_draw::{Affine, Alignment, Brush, Color, DrawSurface, Point, PositionedLayoutItem};

use super::board::{
    BoardWalk, TextHost, resolved_text_ink, rotate_about, style_color, text_rotation,
};
use crate::logic::animate::AnimatedElement;
use crate::message::{Body, DisplayElement, ElementStyle, RunLook, list_markers};

/// How far a body of `laid` height drops below the top of the inner box of
/// height `inner`, both in one unit. The style names the place
/// (`TOILE-UI-504`). With none, a label is centred down its box
/// (`TOILE-309`), and a note and a text start at the top. A body that
/// overflows starts at the top, whatever its place.
pub(crate) fn body_drop<S: ambre_core::Space<Repr = f64>>(
    host: TextHost,
    place: Option<CellVAlign>,
    inner: Px<S>,
    laid: Px<S>,
) -> Px<S> {
    let place = place.unwrap_or(match host {
        TextHost::Shape => CellVAlign::Middle,
        TextHost::Text | TextHost::Sticky => CellVAlign::Top,
    });
    let room = (inner - laid).max(Px::ZERO);
    match place {
        CellVAlign::Top => Px::ZERO,
        CellVAlign::Middle => room / 2.0,
        CellVAlign::Bottom => room,
    }
}

/// How the lines of a paragraph that names no alignment are set: as the style
/// names it, else as its host sets one (`TOILE-UI-503`).
pub(crate) fn body_alignment(host: TextHost, style: &ElementStyle) -> Alignment {
    style
        .align
        .map_or_else(|| host.alignment(), ambre_canvas::alignment)
}

/// The look a body of `host` is laid out in, at `font_size` and wrapped at
/// `wrap_w`. The walk and the fit of a note body share it, so the size a fit
/// picks is the size the walk draws.
pub(crate) fn body_look(
    host: TextHost,
    style: &ElementStyle,
    font_size: Px<Doc>,
    wrap_w: Px<Doc>,
) -> ambre_canvas::Look<'_, Px<Doc>> {
    ambre_canvas::Look {
        weight: host.face_weight(style.font.weight),
        slant: style.font.italic,
        family: Some(style.font.face()),
        align: body_alignment(host, style),
        line_height: host.line_height(),
        ..ambre_canvas::Look::body(font_size, wrap_w)
    }
}

/// How far each level of a list moves its text right, in heights of the font.
const LIST_STEP: f32 = 1.5;
/// The space between a marker and its text, in heights of the font.
const MARKER_GAP: f32 = 0.35;

/// The spans a body of `host` is shaped with at `size`: none for a body that
/// draws in the style of its element alone. Each run states its whole look
/// but its size and its family. A run can turn off an underline or an italic
/// its element sets, and a span only turns one on. So the caller lays the
/// body out in [`spanned_look`].
pub(crate) fn body_spans(
    host: TextHost,
    body: &Body,
    style: &ElementStyle,
    size: Px<Doc>,
) -> Vec<SpanShape> {
    if body.is_plain() {
        return Vec::new();
    }
    let bytes = ByteMap::of(body.text());
    let mut spans = Vec::new();
    let end = ambre_core::char_len(body.text()).as_end();
    let mut at = Pos::<Char>::ZERO;
    while at < end {
        let (look, to) = body.run_at(at);
        let to = to.unwrap_or(end).min(end);
        spans.push(run_span(host, &look, style, bytes.span(Span::new(at, to))));
        at = to;
    }
    let step = size.get() * LIST_STEP;
    for (span, _, look) in body.paragraphs() {
        let levels = look.list.map_or(0, |item| u16::from(item.level.get()) + 1);
        if levels == 0 && look.align.is_none() {
            continue;
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "an indent is a small positive count of whole units"
        )]
        let indent = Px::new((f32::from(levels) * step).round() as u16);
        // The closing break belongs to its paragraph, so an empty one holds
        // a byte too. The last one of a text has none, and its empty range
        // stands for it.
        let held = Span::new(span.start, span.end.next().min(end));
        spans.push(SpanShape {
            range: bytes.span(held),
            indent,
            align: look.align,
            ..SpanShape::default()
        });
    }
    spans
}

/// The span of one run, `bytes` long.
fn run_span(host: TextHost, look: &RunLook, style: &ElementStyle, range: Span<Byte>) -> SpanShape {
    let weight = look.weight.map(|weight| {
        host.editor_weight(ambre_core::Bounded::<ambre_core::FontWeight>::of(weight))
    });
    SpanShape {
        range,
        weight,
        italic: look.slant.unwrap_or(style.font.italic),
        family: look.family.clone(),
        underline: look.underline.unwrap_or(style.font.underline),
        strikethrough: look.strike.unwrap_or(style.font.strikethrough),
        size: look.size.map(|size| hundredths(size.to_px())),
        ink: look.ink,
        ..SpanShape::default()
    }
}

/// `look`, for a body laid out with `spans`: upright, since each span states
/// its own slant.
pub(crate) fn spanned_look<'l>(
    look: ambre_canvas::Look<'l, Px<Doc>>,
    spans: &[SpanShape],
) -> ambre_canvas::Look<'l, Px<Doc>> {
    if spans.is_empty() {
        return look;
    }
    ambre_canvas::Look {
        slant: Slant::Upright,
        ..look
    }
}

/// The bytes the letters of a text start at.
pub(crate) struct ByteMap(Vec<usize>);

impl ByteMap {
    pub(crate) fn of(text: &str) -> Self {
        let starts = text.char_indices().map(|(at, _)| at);
        Self(starts.chain(std::iter::once(text.len())).collect())
    }

    /// The bytes of the letters of `span`.
    pub(crate) fn span(&self, span: Span<Char>) -> Span<Byte> {
        let last = self.0.last().copied().unwrap_or(0);
        let at = |at: Pos<Char>| self.0.get(at.to_usize()).copied().unwrap_or(last);
        Span::<Byte>::from_usize_range(at(span.start)..at(span.end))
    }
}

/// The marker of one item, placed beside its first line.
pub(crate) struct PlacedMarker {
    /// The bullet, or the number and its full stop.
    text: String,
    /// The look of the first letter of the item, which the marker takes.
    look: RunLook,
    /// Where the text of the item starts, and its baseline.
    start: ambre_core::Point<Px<ambre_canvas::Parley>>,
}

/// The markers of the lists of `body`, beside the lines of `layout`.
pub(crate) fn placed_markers(body: &Body, layout: &ambre_draw::Layout<Brush>) -> Vec<PlacedMarker> {
    let markers = list_markers(body);
    if markers.is_empty() {
        return Vec::new();
    }
    let bytes = ByteMap::of(body.text());
    markers
        .into_iter()
        .filter_map(|(at, text)| {
            Some(PlacedMarker {
                text,
                look: body.run_at(at).0,
                start: paragraph_start(layout, bytes.span(Span::new(at, at)).start)?,
            })
        })
        .collect()
}

/// How the markers of a body are drawn: the style of its element, and the
/// size and the transform its lines are drawn at.
pub(crate) struct MarkerPen<'p, L> {
    pub host: TextHost,
    pub style: &'p ElementStyle,
    /// The size of the body, in the units its lines are laid out in.
    pub size: L,
    /// The size of a run that sets its own, in those units.
    pub run_size: &'p dyn Fn(ambre_core::FontSize) -> L,
    /// The ink of a run that sets none.
    pub ink: Color,
    pub opacity: ambre_core::Bounded<ambre_core::Opacity>,
    /// From the frame of the layout to the frame of the surface.
    pub to_surface: Affine,
}

/// Draw `markers`, each left of its first line by a step of the list. A
/// marker wider than the step ends a gap before the text.
pub(crate) fn paint_markers<S: DrawSurface, L: TextLength>(
    surface: &mut S,
    walk: &mut BoardWalk<'_>,
    markers: &[PlacedMarker],
    pen: &MarkerPen<'_, L>,
) {
    for marker in markers {
        let size = marker.look.size.map_or(pen.size, pen.run_size);
        let weight = marker.look.weight.map_or(pen.style.font.weight, |weight| {
            ambre_core::Bounded::<ambre_core::FontWeight>::of(weight)
        });
        let family = marker.look.family.as_ref();
        let layout = walk.text_cache.get_or_build(
            walk.font_cx,
            &marker.text,
            ambre_canvas::Look {
                weight: pen.host.face_weight(weight),
                slant: marker.look.slant.unwrap_or(pen.style.font.italic),
                family: Some(family.unwrap_or(pen.style.font.face())),
                // Wide enough for any number, so a marker is one line.
                ..ambre_canvas::Look::body(size, L::from_layout_units(Px::new(1.0e4)))
            },
        );
        let base = pen.size.layout_units().get();
        let left = (marker.start.x.get() - base * LIST_STEP)
            .min(marker.start.x.get() - base * MARKER_GAP - layout.width());
        let ink = marker
            .look
            .ink
            .map_or(pen.ink, |ink| style_color(ink, pen.opacity));
        for item in layout.lines().flat_map(|line| line.items()) {
            let PositionedLayoutItem::GlyphRun(run) = item else {
                continue;
            };
            let at = Affine::translate((
                f64::from(left + run.offset()),
                f64::from(marker.start.y.get()),
            ));
            surface.draw_glyphs(
                &run,
                ambre_draw::LayoutText::whole(&marker.text),
                &Brush::Solid(ink),
                pen.to_surface * at,
            );
        }
    }
}

/// Draw a sticky / text body or a shape's label in board units, laid out
/// within the element's bounds at its own font size. A label is centred
/// across and down its box (`TOILE-310`). The transform pushed before the walk scales
/// the glyphs, so a body reads at the same size relative to its card at every
/// zoom.
pub(super) fn paint_text<S: DrawSurface>(
    surface: &mut S,
    e: &DisplayElement,
    body: &Body,
    host: TextHost,
    palette: &Palette,
    walk: &mut BoardWalk<'_>,
    anim: Option<&AnimatedElement>,
) {
    let text = body.text();
    if text.is_empty() {
        return;
    }
    // Mid-transition, the body follows the tweened bounds and opacity; the
    // font attributes and (when unset) color are held from the static style.
    let bounds = anim.map(|a| a.bounds).unwrap_or(e.bounds);
    let opacity = anim.map(|a| a.opacity).unwrap_or(e.style.opacity);
    let fill = anim.map(|a| a.fill).unwrap_or(e.style.fill);
    // A sticky's font tracks the note size unless the style carries an explicit
    // override (size > 0); a text element uses its own style size.
    let font_size = super::note::fitted_body_size(
        BoardWalk {
            font_cx: walk.font_cx,
            text_cache: walk.text_cache,
        },
        body,
        host,
        &e.style,
        bounds,
    );
    // Body inset: the same padding the inline editor applies, so the static text
    // and the in-edit text share one origin + wrap width. The body does not jump
    // / re-wrap when entering or leaving edit.
    let pad = host.inset().get();
    let wrap_w = Px::<Doc>::new((bounds.width() - 2.0 * pad).max(1.0) as f32);
    // Text (foreground) colour, (see `resolved_text_ink`): `None` means "use
    // the theme text colour" (only a text element with neither text_color nor fill).
    let color = resolved_text_ink(host, e.style.text_color, fill)
        .map(|c| style_color(c, opacity))
        .unwrap_or(palette.cell_text);
    let spans = body_spans(host, body, &e.style, font_size);
    let look = spanned_look(body_look(host, &e.style, font_size, wrap_w), &spans);
    let layout = walk
        .text_cache
        .get_or_build_look(walk.font_cx, text, look, &spans);
    let drop = body_drop(
        host,
        e.style.place,
        Px::<Board>::new(bounds.height() - 2.0 * pad),
        Px::<Board>::new(f64::from(layout.height())),
    )
    .get();
    // A rotated element rotates its body too: the glyph run origins and the
    // decoration endpoints are mapped through a rotation about the note's
    // center. The text follows the card instead of staying axis-aligned
    // (toile-board-rendering). `None` (no rotation) keeps the fast
    // pure-translation path.
    let rot = text_rotation(e, anim);
    let rot_tf = (rot != ambre_core::Radians::ZERO).then(|| rotate_about(bounds.center(), rot));
    let origin = Point::new(bounds.x0 + pad, bounds.y0 + pad + drop);
    let to_surface = rot_tf.unwrap_or_default() * Affine::translate(origin.to_vec2());
    let font = &e.style.font;
    for item in layout.lines().flat_map(|line| line.items()) {
        let PositionedLayoutItem::GlyphRun(run) = item else {
            continue;
        };
        let set = run.style();
        // The ink a span gave the run, or the ink of the body.
        let ink = match &set.brush {
            Brush::Solid(ink) if set.brush != Brush::default() => {
                let ink = ink.to_rgba8();
                style_color(Rgba::from_channels(ink.r, ink.g, ink.b, ink.a), opacity)
            }
            _ => color,
        };
        let (left, base) = (f64::from(run.offset()), f64::from(run.baseline()));
        surface.draw_glyphs(
            &run,
            ambre_draw::LayoutText::whole(text),
            &Brush::Solid(ink),
            to_surface * Affine::translate((left, base)),
        );
        // The decorations, drawn in the ink of the run (as Trame's cells do).
        // An underline sits just below the baseline, and a strikethrough
        // through the x-height, about 0.3 em above it. The endpoints ride the
        // same rotation, so the rules stay glued to the text.
        let (underlined, struck) = if spans.is_empty() {
            (font.underline.as_bool(), font.strikethrough.as_bool())
        } else {
            (set.underline.is_some(), set.strikethrough.is_some())
        };
        let right = left + f64::from(run.advance());
        let mut rule = |y: f64| {
            surface.stroke_line(
                ambre_draw::Line::new(
                    to_surface * Point::new(left, y),
                    to_surface * Point::new(right, y),
                ),
                ink,
                ambre_core::Px::<ambre_core::Surface>::new(1.0),
            );
        };
        if underlined {
            rule(base + 2.0);
        }
        if struck {
            rule(base - f64::from(run.run().font_size()) * 0.3);
        }
    }
    let markers = placed_markers(body, layout);
    if !markers.is_empty() {
        let pen = MarkerPen {
            host,
            style: &e.style,
            size: font_size,
            run_size: &|size| size.to_px(),
            ink: color,
            opacity,
            to_surface,
        };
        paint_markers(surface, walk, &markers, &pen);
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "body_tests.rs"]
mod tests;
