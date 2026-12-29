//! The drop cap of a paragraph: its letter, the room the letter takes from
//! the lines beside it, and the run that holds both
//! (`features/ambre-spec-prose-drop-caps.md section 2`).
//!
//! The letter is shaped on its own. Its size sets its top on the cap height
//! of the first line, and its baseline on the baseline of the last line it
//! spans. The rest of the text is shaped once more, its first
//! lines shortened by the letter's width when it stands dropped
//! (`PROSE-FEAT-387`).

use super::measure::{EffectiveStyle, MarkedSpan, shape_draft, shape_paragraph};
use super::run::ParleyRunData;
use crate::message::{DropCap, DropCapPosition};
use ambre_core::index::Pos;
use ambre_core::{Byte, Doc, Px};
use ambre_draw::{Layout, ParleyBrush};
use parley::{FontContext, LayoutContext, YieldData};
use std::sync::Arc;
use unicode_segmentation::UnicodeSegmentation;

/// The room a dropped letter takes from the lines of its text: the first
/// `lines` of them start `inset` to the right (`PROSE-FEAT-387`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CapRoom {
    lines: usize,
    inset: Px<Doc>,
}

impl CapRoom {
    /// How far line `line` of the text starts to the right of the others.
    pub(super) fn inset_of(self, line: usize) -> Px<Doc> {
        if line < self.lines {
            self.inset
        } else {
            Px::<Doc>::ZERO
        }
    }
}

/// The letter of a drop cap, shaped on its own and placed in its run.
#[derive(Clone)]
pub(super) struct Cap {
    /// The letter's glyphs, on one line.
    pub(super) layout: Arc<Layout<ParleyBrush>>,
    /// The byte past the letter, where the rest of the text starts.
    pub(super) end: Pos<Byte>,
    /// The left of the letter's layout, from the left of the text.
    pub(super) x: Px<Doc>,
    /// The top of the letter's layout, from the top of the run.
    pub(super) y: Px<Doc>,
    /// The right of the room a press on the letter falls in.
    pub(super) reach: Px<Doc>,
    /// The bottom of that room: the baseline of the last line it spans.
    pub(super) bottom: Px<Doc>,
}

/// The letter of a drop cap as the painter draws it.
pub struct Letter<'a> {
    /// The letter's glyphs.
    pub layout: &'a Layout<ParleyBrush>,
    /// Where the letter's layout stands in the run: its left and its top.
    pub x: Px<Doc>,
    pub y: Px<Doc>,
    /// The text the letter was shaped from.
    pub text: &'a str,
}

impl Cap {
    /// A box of the letter's layout, moved to where the run draws it.
    pub(super) fn placed(&self, mut rect: ambre_draw::BoundingBox) -> ambre_draw::BoundingBox {
        let (x, y) = (f64::from(self.x.get()), f64::from(self.y.get()));
        rect.x0 += x;
        rect.x1 += x;
        rect.y0 += y;
        rect.y1 += y;
        rect
    }
}

impl ParleyRunData {
    /// The letter of the paragraph's drop cap, when it has one.
    #[must_use]
    pub fn letter(&self) -> Option<Letter<'_>> {
        let cap = self.cap.as_ref()?;
        Some(Letter {
            layout: &cap.layout,
            x: cap.x,
            y: cap.y,
            text: self.text.get(..cap.end.to_usize())?,
        })
    }

    /// The byte past the letter of the drop cap, zero without one.
    pub(super) fn letter_end(&self) -> Pos<Byte> {
        self.cap.as_ref().map_or(Pos::<Byte>::ZERO, |cap| cap.end)
    }
}

/// The byte past the letter a drop cap draws: the first grapheme cluster.
/// A quotation mark takes the next one along (`PROSE-FEAT-385`). `None` when the text opens on no letter to draw.
#[must_use]
pub fn letter_end(text: &str) -> Option<Pos<Byte>> {
    let mut graphemes = text.grapheme_indices(true);
    let (_, first) = graphemes.next()?;
    // A footnote call is no letter.
    if first
        .chars()
        .all(|c| c.is_whitespace() || c == crate::logic::document::CARRIER)
    {
        return None;
    }
    let end = if first.chars().all(is_quote) {
        match graphemes.next() {
            Some((at, next)) if !next.chars().all(char::is_whitespace) => at + next.len(),
            _ => first.len(),
        }
    } else {
        first.len()
    };
    Some(Pos::<Byte>::from_usize(end))
}

/// Whether a character opens a quotation.
fn is_quote(c: char) -> bool {
    matches!(
        c,
        '"' | '\'' | '\u{AB}' | '\u{BB}' | '\u{2018}'..='\u{201F}' | '\u{2039}' | '\u{203A}'
    )
}

/// Break the lines of `layout` to `width`, the first lines of `room`
/// shortened and set to the right by its inset (`PROSE-FEAT-387`).
pub(super) fn break_beside(layout: &mut Layout<ParleyBrush>, width: Px<Doc>, room: CapRoom) {
    let mut breaker = layout.break_lines();
    let mut line = 0_usize;
    loop {
        // A letter wider than the column leaves a sliver to the text rather
        // than none: the breaker needs a positive room.
        let inset = room.inset_of(line).min(width * 0.75);
        let state = breaker.state_mut();
        state.set_layout_max_advance(width.get());
        state.set_line_x(inset.get());
        state.set_line_max_advance((width - inset).get());
        match breaker.break_next() {
            Some(YieldData::LineBreak(_)) => line += 1,
            Some(_) => {}
            None => break,
        }
    }
    breaker.finish();
}

/// A cap height over the font size, for a face that does not tell its own.
const CAP_RATIO: f32 = 0.7;

/// The size a letter is shaped at to read its face's cap height.
const PROBE_SIZE: f32 = 100.0;

/// Shape a paragraph that carries a drop cap (`PROSE-FEAT-386`). `None`
/// when it carries none, or when its text opens on no letter: it is then
/// shaped as any other.
pub(super) fn shape_with_cap(
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<ParleyBrush>,
    (text, marks): (&str, &[MarkedSpan]),
    style: &EffectiveStyle,
    width: Px<Doc>,
) -> Option<ParleyRunData> {
    let cap = style.drop_cap.clone()?;
    let end = letter_end(text)?;
    let rest = text.get(end.to_usize()..)?;
    let rest_marks = shifted_marks(marks, end);
    // The first-line indent gives way to the letter (`PROSE-FEAT-388`).
    let plain = EffectiveStyle {
        indent_first: Px::<Doc>::ZERO,
        drop_cap: None,
        beside_cap: None,
        beside: None,
        ..style.clone()
    };
    let whole = shape_paragraph(font_cx, layout_cx, (rest, &rest_marks), &plain, width);
    let span = CapSpan::of(&whole, &cap);
    let letter = text.get(..end.to_usize())?;
    let letter_marks = letter_marks(marks, end, &cap);
    let letter_style = |size: f32| EffectiveStyle {
        font_family: cap
            .font
            .clone()
            .unwrap_or_else(|| style.font_family.clone()),
        font_size: Px::<Doc>::new(size),
        line_height: parley::LineHeight::FontSizeRelative(1.0),
        at_least_floor: None,
        align: crate::message::Align::Left,
        indent_first: Px::<Doc>::ZERO,
        tab_stops: Vec::new(),
        ..plain.clone()
    };
    let probe = shape_draft(
        font_cx,
        layout_cx,
        (letter, &letter_marks),
        &letter_style(PROBE_SIZE),
    );
    let ratio = cap_height(&probe).map_or(CAP_RATIO, |height| height / PROBE_SIZE);
    let size = (span.height / ratio).max(1.0);
    let glyphs = shape_draft(
        font_cx,
        layout_cx,
        (letter, &letter_marks),
        &letter_style(size),
    );
    let (advance, baseline) = glyphs.lines().next().map_or((0.0, 0.0), |line| {
        (line.metrics().advance, line.metrics().baseline)
    });
    let distance = cap.distance.to_doc_px();
    let room = Px::<Doc>::new(advance) + distance;
    let (layout, x, reach) = match cap.position {
        DropCapPosition::Dropped => {
            let beside = EffectiveStyle {
                beside_cap: Some(CapRoom {
                    lines: usize::from(cap.lines.get()),
                    inset: room,
                }),
                ..plain
            };
            let layout = shape_paragraph(font_cx, layout_cx, (rest, &rest_marks), &beside, width);
            (layout, Px::<Doc>::ZERO, room)
        }
        DropCapPosition::InMargin => (whole, -room, Px::<Doc>::ZERO),
    };
    let lines = CapSpan::of(&layout, &cap);
    let mut data = ParleyRunData::with_rest(text, end, layout, style.indent_left);
    data.cap = Some(Cap {
        layout: Arc::new(glyphs),
        end,
        x,
        y: Px::<Doc>::new(lines.baseline - baseline),
        reach,
        bottom: Px::<Doc>::new(lines.baseline),
    });
    // A paragraph shorter than its letter is as tall as the lines the letter
    // spans (`PROSE-FEAT-389`).
    data.stretch_to(Px::<Doc>::new(lines.bottom));
    Some(data)
}

/// What the letter spans of a shaped text. Its height runs from the cap
/// height of the first line to the baseline of the last. A text with fewer lines counts the missing ones
/// as tall as its last.
struct CapSpan {
    height: f32,
    baseline: f32,
    bottom: f32,
}

impl CapSpan {
    fn of(layout: &Layout<ParleyBrush>, cap: &DropCap) -> Self {
        let wanted = usize::from(cap.lines.get()).max(1);
        let lines: Vec<_> = layout.lines().map(|line| *line.metrics()).collect();
        let Some(last) = lines.last() else {
            return Self {
                height: 0.0,
                baseline: 0.0,
                bottom: 0.0,
            };
        };
        let first = lines.first().unwrap_or(last);
        let missing = wanted.saturating_sub(lines.len()) as f32;
        let nth = lines.get(wanted - 1).unwrap_or(last);
        let baseline = nth.baseline + missing * last.line_height;
        let bottom = nth.block_max_coord + missing * last.line_height;
        let top = cap_height(layout).unwrap_or(first.ascent * CAP_RATIO / 0.9);
        Self {
            height: baseline - (first.baseline - top),
            baseline,
            bottom,
        }
    }
}

/// The cap height of the first glyph run of a layout.
fn cap_height(layout: &Layout<ParleyBrush>) -> Option<f32> {
    let line = layout.lines().next()?;
    line.items().find_map(|item| match item {
        ambre_draw::PositionedLayoutItem::GlyphRun(glyphs) => glyphs.run().metrics().cap_height,
        ambre_draw::PositionedLayoutItem::InlineBox(_) => None,
    })
}

/// The marks of the text after the letter, counted from where it starts.
fn shifted_marks(marks: &[MarkedSpan], end: Pos<Byte>) -> Vec<MarkedSpan> {
    marks
        .iter()
        .filter(|span| span.end > end)
        .map(|span| MarkedSpan {
            start: Pos::<Byte>::from_usize(span.start.to_usize().saturating_sub(end.to_usize())),
            end: Pos::<Byte>::from_usize(span.end.to_usize() - end.to_usize()),
            ..span.clone()
        })
        .collect()
}

/// The marks the letter keeps: its weight, its slant, its casing and its
/// ink. Its size is the drop cap's, and a line or a highlight across a
/// letter that tall is no mark the reader asked for (`PROSE-FEAT-390`).
fn letter_marks(marks: &[MarkedSpan], end: Pos<Byte>, cap: &DropCap) -> Vec<MarkedSpan> {
    marks
        .iter()
        .filter(|span| span.start < end)
        .map(|span| MarkedSpan {
            end: span.end.min(end),
            size: None,
            underline: ambre_core::Underline::default(),
            strike: ambre_core::Strikethrough::default(),
            highlight: None,
            family: if cap.font.is_some() {
                None
            } else {
                span.family
            },
            ..span.clone()
        })
        .collect()
}

/// The tests of the drop cap layout.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "drop_cap_tests.rs"]
mod tests;
