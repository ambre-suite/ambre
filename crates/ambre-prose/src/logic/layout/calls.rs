//! The number a footnote call is drawn as (`PROSE-UI-649`): its room in the
//! line, and its glyphs over that room.
//!
//! A call holds one character in the text, which no face draws. The shaper
//! reads a word joiner in its place, which has the same length in bytes, so
//! every offset of the text holds. The joiner takes the width of the number
//! as letter spacing, and keeps the number on the line of the word before
//! it. The number is shaped apart, since the shaper raises no glyph.

use super::marked::MarkedSpan;
use super::measure::{EffectiveStyle, shape_draft};
use super::note_plan::NOTE_NUMBER_SCALE;
use super::run::{ParleyRunData, RunChar, RunLine};
use crate::logic::document::CARRIER;
use crate::message::{DocChar, FootnoteCall};
use ambre_core::index::{Len, Pos, Span};
use ambre_core::{Byte, Doc, Ordinal, Px};
use ambre_draw::{Layout, ParleyBrush};
use parley::{FontContext, LayoutContext};
use std::sync::Arc;

/// What the shaper reads in the place of a call. It draws nothing, takes no
/// width of its own, and lets no line break before it.
const JOINER: char = '\u{2060}';
const _: () = assert!(JOINER.len_utf8() == CARRIER.len_utf8());

/// How far the number of a call stands over the baseline of its line, as a
/// share of the size of the text around it.
const RISE: f32 = 0.33;

/// The room the number of one call takes in its line.
#[derive(Clone, Copy, Debug)]
pub(super) struct CallRoom {
    /// The bytes of the call.
    pub(super) at: Span<Byte>,
    /// The width of its number.
    pub(super) width: Px<Doc>,
}

/// The number of one call, placed in its run.
#[derive(Clone)]
pub(super) struct PlacedNumber {
    layout: Arc<Layout<ParleyBrush>>,
    text: String,
    line: Pos<RunLine>,
    x: Px<Doc>,
    y: Px<Doc>,
}

/// The number of a call as the painter draws it.
pub struct CallNumber<'a> {
    /// The glyphs of the number.
    pub layout: &'a Layout<ParleyBrush>,
    /// The text they were shaped from.
    pub text: &'a str,
    /// The line of the run the call is on.
    pub line: Pos<RunLine>,
    /// Where the layout of the number stands in the run: its left and top.
    pub x: Px<Doc>,
    pub y: Px<Doc>,
}

/// Write the number of each call of `calls` on the marks of `text`.
pub(super) fn number(
    marks: &mut Vec<MarkedSpan>,
    text: &str,
    calls: impl Iterator<Item = (Pos<DocChar>, Ordinal<FootnoteCall>)>,
) {
    for (offset, ordinal) in calls {
        let start = ambre_core::char_to_byte(text, offset.as_axis::<ambre_core::Char>());
        // The mark of a call makes a span of its own in the text. A span
        // that carries another mark there covers the call alone.
        let slot = marks.partition_point(|span| span.start < start);
        match marks.get_mut(slot).filter(|span| span.start == start) {
            Some(span) => span.call = Some(ordinal),
            None => marks.insert(
                slot,
                MarkedSpan {
                    start,
                    end: start + Len::<Byte>::of(CARRIER.len_utf8()),
                    call: Some(ordinal),
                    ..MarkedSpan::default()
                },
            ),
        }
    }
}

/// The calls of `text` that have a number, each with its span. A span grows
/// over the text typed at its end, so the call is its first character.
fn numbered<'a>(
    text: &'a str,
    marks: &'a [MarkedSpan],
) -> impl Iterator<Item = (Span<Byte>, &'a MarkedSpan, Ordinal<FootnoteCall>)> {
    marks.iter().filter_map(move |span| {
        let ordinal = span.call?;
        text.get(span.start.to_usize()..)?
            .starts_with(CARRIER)
            .then(|| {
                let len = Len::<Byte>::of(CARRIER.len_utf8());
                (Span::<Byte>::from_len(span.start, len), span, ordinal)
            })
    })
}

/// `drawn` as the shaper reads it: a joiner in the place of each call.
pub(super) fn joined<'a>(
    drawn: std::borrow::Cow<'a, str>,
    rooms: &[CallRoom],
) -> std::borrow::Cow<'a, str> {
    if rooms.is_empty() {
        return drawn;
    }
    let mut out = drawn.into_owned();
    let joiner = JOINER.to_string();
    for room in rooms {
        out.replace_range(room.at.to_usize_range(), &joiner);
    }
    out.into()
}

/// The room each call of `text` takes.
pub(super) fn rooms(
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<ParleyBrush>,
    (text, marks): (&str, &[MarkedSpan]),
    style: &EffectiveStyle,
) -> Vec<CallRoom> {
    numbered(text, marks)
        .map(|(at, span, ordinal)| {
            let (layout, _) = shape(font_cx, layout_cx, (span, ordinal), style);
            CallRoom {
                at,
                width: Px::<Doc>::new(layout.full_width()),
            }
        })
        .collect()
}

/// The size of the text a call stands in.
fn size_of(span: &MarkedSpan, style: &EffectiveStyle) -> Px<Doc> {
    span.size
        .map_or(style.font_size, |size| Px::<Doc>::new(size.to_px().get()))
}

/// Shape the number of a call in the face and the ink of its text. The
/// lines and the box of that text run under the call itself.
fn shape(
    font_cx: &mut FontContext,
    layout_cx: &mut LayoutContext<ParleyBrush>,
    (span, ordinal): (&MarkedSpan, Ordinal<FootnoteCall>),
    style: &EffectiveStyle,
) -> (Layout<ParleyBrush>, String) {
    let text = ordinal.to_string();
    let small = EffectiveStyle {
        font_size: size_of(span, style) * NOTE_NUMBER_SCALE,
        indent_first: Px::<Doc>::ZERO,
        drop_cap: None,
        beside_cap: None,
        ..style.clone()
    };
    let marks = [MarkedSpan {
        start: Pos::<Byte>::ZERO,
        end: Len::<Byte>::of(text.len()).as_end(),
        size: None,
        call: None,
        underline: ambre_core::Underline::default(),
        strike: ambre_core::Strikethrough::default(),
        highlight: None,
        ..*span
    }];
    let layout = shape_draft(font_cx, layout_cx, (&text, &marks), &small);
    (layout, text)
}

impl ParleyRunData {
    /// Shape the number of each call of the run, over the room the shaper
    /// left it. A run whose style was not recorded holds no call.
    pub(super) fn with_numbers(
        mut self,
        font_cx: &mut FontContext,
        layout_cx: &mut LayoutContext<ParleyBrush>,
    ) -> Self {
        let Some(style) = self.style.clone() else {
            return self;
        };
        self.numbers = numbered(&self.text, &self.marks)
            .filter_map(|(at, span, ordinal)| {
                let before = self.text.get(..at.start.to_usize())?;
                let first = ambre_core::char_len(before).as_axis::<RunChar>().as_end();
                let box_of = self.range_boxes(Span::<RunChar>::from_len(first, Len::ONE));
                let line = self.line_at_byte(at.start);
                let (shaped, shift) = self.line(line)?;
                let (layout, text) = shape(font_cx, layout_cx, (span, ordinal), &style);
                let own = layout.lines().next()?.metrics().baseline;
                let rise = size_of(span, &style).get() * RISE;
                Some(PlacedNumber {
                    layout: Arc::new(layout),
                    text,
                    line,
                    x: Px::<Doc>::new(box_of.first()?.x0 as f32),
                    y: Px::<Doc>::new(shift.get() + shaped.metrics().baseline - rise - own),
                })
            })
            .collect();
        self
    }

    /// The numbers of the footnote calls of the run, in text order.
    pub fn call_numbers(&self) -> impl Iterator<Item = CallNumber<'_>> {
        self.numbers.iter().map(|number| CallNumber {
            layout: &number.layout,
            text: &number.text,
            line: number.line,
            x: number.x,
            y: number.y,
        })
    }
}

/// The tests of the numbers of the calls.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "calls_tests.rs"]
mod tests;
