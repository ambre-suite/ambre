//! The look of a range of a text, and the lines of its paragraphs.
//!
//! The text cache and the inline editor shape a span and break a paragraph
//! through this one module. So a text keeps its lines when an edit opens.

use ambre_core::index::{Pos, Span};
use ambre_core::{Byte, Px, Rgba, Slant, TextAlign};
use ambre_draw::{Brush, Color, TextBuilder};
use parley::style::{FontStyle, FontWeight, StyleProperty};
use parley::{Alignment, AlignmentOptions, BreakReason, Layout, YieldData};

use crate::space::{Parley, ParleyHundredths, WholeParley};
use crate::text_cache::registered_face;

/// What a span shapes over its byte range: the look of its letters, and the
/// indent and the alignment of its paragraphs. A caller that draws its ink and its tint over
/// the layout leaves the ink out, and out of the cache key (`CANVAS-081`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct SpanShape {
    pub range: Span<Byte>,
    pub weight: Option<ambre_core::Bounded<ambre_core::FontWeight>>,
    pub italic: Slant,
    pub family: Option<ambre_core::FontFamily>,
    pub underline: ambre_core::Underline,
    pub strikethrough: ambre_core::Strikethrough,
    /// A font size in place of the one of the text (`CANVAS-112`).
    pub size: Option<Px<ParleyHundredths>>,
    /// The ink the runs of the range carry. A run no span inks carries the
    /// default brush, which a painter reads as the ink of the text.
    pub ink: Option<Rgba>,
    /// How far right each paragraph holding bytes of the range starts, in
    /// the units of the width the text breaks to (`CANVAS-084`).
    pub indent: Px<WholeParley>,
    /// The alignment of each paragraph holding bytes of the range, in place
    /// of the one of the text (`CANVAS-113`).
    pub align: Option<TextAlign>,
}

/// The place the paragraphs that hold bytes of a range take.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ParagraphPlace {
    /// The bytes. An empty range at the end of the text holds a last
    /// paragraph with no letter yet, such as a list item just opened.
    pub range: Span<Byte>,
    /// How far right each line starts.
    pub indent: Px<Parley>,
    /// The alignment, `None` for the one of the text.
    pub align: Option<Alignment>,
}

impl ParagraphPlace {
    /// Whether the place holds the paragraph `held` of a text of `len` bytes.
    fn holds(&self, held: Span<Byte>, len: Pos<Byte>) -> bool {
        if self.range.is_empty() {
            return self.range.start == len && held.start == len;
        }
        self.range.start <= held.end && held.start < self.range.end
    }

    /// Whether the place moves a paragraph off the edge or the alignment of
    /// its text.
    pub(crate) fn moves(&self) -> bool {
        self.indent.get() > 0.0 || self.align.is_some()
    }
}

/// The parley alignment of a paragraph set to `align`.
#[must_use]
pub fn alignment(align: TextAlign) -> Alignment {
    match align {
        TextAlign::Left => Alignment::Left,
        TextAlign::Center => Alignment::Center,
        TextAlign::Right => Alignment::Right,
        TextAlign::Justify => Alignment::Justify,
    }
}

/// How one paragraph is set: how far right it starts, and its alignment.
#[derive(Clone, Copy, PartialEq)]
struct Setting {
    indent: Px<Parley>,
    align: Alignment,
}

/// How much wider than its content a line placed by hand may run. A rounding
/// error thus never sends its last word to the next line.
const SLACK: Px<Parley> = Px::<Parley>::new(0.05);

/// Break `layout`, laid out from `text`, to `width`, and align its lines to
/// `align`. A paragraph one of `places` holds starts at the largest indent
/// that holds it, and takes the last alignment that does. Its lines narrow
/// by the indent, so a wrapped line keeps the edge of the paragraph
/// (`CANVAS-084`, `CANVAS-113`). With no place, the plain break and the
/// plain alignment.
pub(crate) fn break_paragraphs<B: parley::Brush>(
    layout: &mut Layout<B>,
    text: &str,
    width: Px<Parley>,
    align: Alignment,
    places: &[ParagraphPlace],
) {
    if !places.iter().any(ParagraphPlace::moves) {
        layout.break_all_lines(Some(width.get()));
        layout.align(align, AlignmentOptions::default());
        return;
    }
    let len = Pos::<Byte>::from_usize(text.len());
    let fallback = Setting {
        indent: Px::ZERO,
        align,
    };
    let settings: Vec<Setting> = paragraphs(text)
        .map(|held| {
            let mut setting = fallback;
            for place in places.iter().filter(|place| place.holds(held, len)) {
                setting.indent = setting.indent.max(place.indent).min(width);
                setting.align = place.align.unwrap_or(setting.align);
            }
            setting
        })
        .collect();
    let at = |paragraph: usize| settings.get(paragraph).copied().unwrap_or(fallback);
    break_lines(layout, width, |paragraph, _| {
        (at(paragraph).indent, width - at(paragraph).indent)
    });
    let first = at(0).align;
    if settings.iter().all(|setting| setting.align == first) {
        layout.align(first, AlignmentOptions::default());
        return;
    }
    // Parley aligns a whole layout. The lines hold their words now, so each
    // is broken again in a box of its own. The box stands at the place of the
    // line and is as wide as its words, so no alignment moves it. A justified line keeps its full width.
    let mut paragraph = 0;
    let boxes: Vec<(Px<Parley>, Px<Parley>)> = layout
        .lines()
        .map(|line| {
            let Setting { indent, align } = at(paragraph);
            if line.break_reason() == BreakReason::Explicit {
                paragraph += 1;
            }
            let metrics = line.metrics();
            let content = Px::new(metrics.advance - metrics.trailing_whitespace);
            let free = (width - indent - content).max(Px::ZERO);
            let shift = match (align, layout.is_rtl()) {
                (Alignment::Justify, _) => return (indent, width - indent),
                (Alignment::Left, _) | (Alignment::Start, false) | (Alignment::End, true) => {
                    Px::ZERO
                }
                (Alignment::Center, _) => free / 2.0,
                (Alignment::Right, _) | (Alignment::End, false) | (Alignment::Start, true) => free,
            };
            (indent + shift, (content + SLACK).min(width - indent))
        })
        .collect();
    break_lines(layout, width, |_, line| {
        boxes.get(line).copied().unwrap_or((Px::ZERO, width))
    });
    let spread = settings
        .iter()
        .any(|setting| setting.align == Alignment::Justify);
    let rest = if spread {
        Alignment::Justify
    } else {
        Alignment::Start
    };
    layout.align(rest, AlignmentOptions::default());
}

/// Break `layout` into lines, each in the box `place` gives it: its start and
/// its width, from the index of its paragraph and its own.
fn break_lines<B: parley::Brush>(
    layout: &mut Layout<B>,
    width: Px<Parley>,
    place: impl Fn(usize, usize) -> (Px<Parley>, Px<Parley>),
) {
    let mut lines = layout.break_lines();
    lines.state_mut().set_layout_max_advance(width.get());
    let (mut paragraph, mut at) = (0, 0);
    loop {
        // The state set before a break is the one the line it commits takes.
        let (start, room) = place(paragraph, at);
        let state = lines.state_mut();
        state.set_line_x(start.get());
        state.set_line_max_advance(room.get());
        match lines.break_next() {
            Some(YieldData::LineBreak(line)) => {
                at += 1;
                if line.reason == BreakReason::Explicit {
                    paragraph += 1;
                }
            }
            // No max height is set, and no box of the canvas is out of flow.
            // Another yield ends the break rather than loop on it.
            Some(_) | None => break,
        }
    }
    lines.finish();
}

/// Where the first line of a paragraph is drawn, in the frame of its layout:
/// the left edge of its words, and its baseline. A list marker stands there.
#[must_use]
pub fn paragraph_start<B: parley::Brush>(
    layout: &Layout<B>,
    at: Pos<Byte>,
) -> Option<ambre_core::Point<Px<Parley>>> {
    let line = layout
        .lines()
        .find(|line| line.text_range().start == at.to_usize())?;
    let metrics = line.metrics();
    Some(ambre_core::Point::new(
        Px::new(metrics.inline_min_coord + metrics.offset),
        Px::new(metrics.baseline),
    ))
}

/// The byte ranges of the paragraphs of `text`, each break left out. A break
/// is a mandatory one of UAX #14, the set parley ends a paragraph on. Parley
/// 0.10 breaks a CR LF twice, so a CR and its LF end a paragraph each. The
/// empty paragraph between them starts at the edge.
fn paragraphs(text: &str) -> impl Iterator<Item = Span<Byte>> + '_ {
    let mut start = 0;
    let mut chars = text.char_indices();
    std::iter::from_fn(move || {
        if start > text.len() {
            return None;
        }
        for (at, c) in chars.by_ref() {
            let mandatory = matches!(
                c,
                '\n' | '\r' | '\u{0B}' | '\u{0C}' | '\u{85}' | '\u{2028}' | '\u{2029}'
            );
            if mandatory {
                let held = Span::<Byte>::from_usize_range(start..at);
                start = at + c.len_utf8();
                return Some(held);
            }
        }
        let held = Span::<Byte>::from_usize_range(start..text.len());
        start = text.len() + 1;
        Some(held)
    })
}

/// Push the look of `shape` over its range, and say whether it was pushed.
/// A range that is empty or off a char boundary of `text` is not. The
/// inline editor shapes its spans through it too.
pub(crate) fn push_shape(builder: &mut TextBuilder<'_>, text: &str, shape: &SpanShape) -> bool {
    let range = shape.range.to_usize_range();
    let placed =
        !range.is_empty() && text.is_char_boundary(range.start) && text.is_char_boundary(range.end);
    if !placed {
        return false;
    }
    let span = shape.range;
    if let Some(weight) = shape.weight {
        let weight = FontWeight::new(f32::from(weight.get()));
        builder.push(StyleProperty::FontWeight(weight), span);
    }
    if shape.italic == Slant::Italic {
        builder.push(StyleProperty::FontStyle(FontStyle::Italic), span);
    }
    if let Some(family) = &shape.family {
        builder.push_family(registered_face(Some(family)), span);
    }
    if let Some(size) = shape.size {
        #[expect(clippy::cast_precision_loss, reason = "a font size in hundredths")]
        builder.push(StyleProperty::FontSize(size.get() as f32 / 100.0), span);
    }
    if let Some(ink) = shape.ink {
        let [r, g, b, a] = ink.channels();
        let ink = Brush::Solid(Color::from_rgba8(r, g, b, a));
        builder.push(StyleProperty::Brush(ink), span);
    }
    if shape.underline == ambre_core::Underline::Underlined {
        builder.push(StyleProperty::Underline(true), span);
    }
    if shape.strikethrough == ambre_core::Strikethrough::Struck {
        builder.push(StyleProperty::Strikethrough(true), span);
    }
    true
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "text_shape_tests.rs"]
mod tests;
