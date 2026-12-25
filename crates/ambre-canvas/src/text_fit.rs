//! The largest font size at which a text fits a height.
//!
//! Shaping is the dear step of a layout. A body of three hundred characters
//! costs about 600 000 instructions to shape, and about 30 000 to break into
//! lines. A search that lays the text out at each size it probes shapes it
//! about ten times.
//!
//! Yet a size changes nothing a shaper decides. An advance
//! and a line height scale with it, and a layout is as tall as its lines. A
//! layout at size `s` therefore breaks as the layout at the start size does
//! at a width `start / s` wider. It then stands `s / start` as tall. So the
//! search shapes the start once and probes by breaking a copy of it again.

use ambre_core::Px;
use ambre_draw::Brush;
use parley::{FontContext, Layout};

use crate::space::Parley;
use crate::text_cache::{Look, TextCache, TextLength};
use crate::text_shape::SpanShape;

/// How far down a fit may shrink a text, and how close it gets to the largest
/// size that fits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FitRange<L> {
    /// The smallest size a fit returns, whether the text fits at it or not.
    pub floor: L,
    /// The search stops once a size that fits and a size that overflows are
    /// this close.
    pub precision: L,
}

/// A fit read off a cached layout: what it was asked, in layout units, and
/// the size it found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fitted {
    room: Px<Parley>,
    floor: Px<Parley>,
    precision: Px<Parley>,
    size: Px<Parley>,
}

impl Fitted {
    /// The size this fit found, when it was asked the same question.
    fn answer(self, room: Px<Parley>, range: FitRange<Px<Parley>>) -> Option<Px<Parley>> {
        (self.room == room && self.floor == range.floor && self.precision == range.precision)
            .then_some(self.size)
    }
}

/// The size a search between `start` and `range.floor` settles on, given
/// whether the text `fits` at a size. It returns `start` when the text fits
/// there, and the floor when the text overflows even at it. Otherwise the
/// floor fits and `start` does not. It halves the gap between the two until
/// the gap is under the precision, and returns the size that fits.
fn search(
    start: Px<Parley>,
    range: FitRange<Px<Parley>>,
    mut fits: impl FnMut(Px<Parley>) -> bool,
) -> Px<Parley> {
    if fits(start) {
        return start;
    }
    if !fits(range.floor) {
        return range.floor;
    }
    let (mut low, mut high) = (range.floor, start);
    while high - low > range.precision {
        let mid = (low + high) / 2.0;
        if fits(mid) {
            low = mid;
        } else {
            high = mid;
        }
    }
    low
}

/// The search of [`search`] on one shaped layout: `reference`, shaped at
/// `start` and broken to `width`. A probe at a size breaks a copy of it
/// `start / size` wider, and scales its height by `size / start`.
fn search_rebroken(
    reference: &Layout<Brush>,
    width: Px<Parley>,
    start: Px<Parley>,
    room: Px<Parley>,
    range: FitRange<Px<Parley>>,
) -> Px<Parley> {
    let mut probe = reference.clone();
    search(start, range, |size| {
        let scale = size / start;
        probe.break_all_lines(Some((width / scale).get()));
        Px::<Parley>::new(probe.height()) * scale <= room
    })
}

impl TextCache {
    /// The largest font size, from `look.font_size` down to `range.floor`, at
    /// which `text` in `look` lays out no taller than `room`, to within
    /// `range.precision`. The floor when the text overflows even at it.
    /// `spans` gives the looks of its ranges at a size, none for a plain text.
    ///
    /// The layout at the start is shaped and cached, and the search probes by
    /// breaking a copy of it again, as the module states. The size it picks
    /// is then laid out and cached, which is the layout the caller draws. If
    /// that layout overflows, the search runs again on shaped layouts, so the
    /// size returned always fits unless it is the floor. The cached layout at
    /// the start keeps the size found: a later call for the same question
    /// reads it, and shapes and breaks nothing.
    pub fn fit_font_size<L: TextLength>(
        &mut self,
        font_cx: &mut FontContext,
        text: &str,
        look: Look<'_, L>,
        spans: &dyn Fn(L) -> Vec<SpanShape>,
        room: L,
        range: FitRange<L>,
    ) -> L {
        let room = room.layout_units();
        let range = FitRange {
            floor: range.floor.layout_units(),
            precision: range.precision.layout_units(),
        };
        let start = look.font_size.layout_units();
        let held = spans(look.font_size);
        let (reference, fitted) = self.fit_slot(font_cx, text, look, &held);
        if let Some(size) = fitted.and_then(|fitted| fitted.answer(room, range)) {
            return L::from_layout_units(size);
        }
        let candidate = if Px::<Parley>::new(reference.height()) <= room {
            start
        } else if !held.is_empty() {
            // A span may set a size of its own, which no scale of the text
            // moves, so each probe shapes the text.
            self.search_shaped(font_cx, text, look, spans, room, range)
        } else {
            search_rebroken(reference, look.max_width.layout_units(), start, room, range)
        };
        let size =
            if candidate == start || self.fits_at(font_cx, text, look, spans, candidate, room) {
                candidate
            } else {
                self.search_shaped(font_cx, text, look, spans, room, range)
            };
        *self.fit_slot(font_cx, text, look, &held).1 = Some(Fitted {
            room,
            floor: range.floor,
            precision: range.precision,
            size,
        });
        L::from_layout_units(size)
    }

    /// Whether `text` in `look`, laid out at `size`, stands no taller than
    /// `room`. The layout is shaped and cached.
    fn fits_at<L: TextLength>(
        &mut self,
        font_cx: &mut FontContext,
        text: &str,
        look: Look<'_, L>,
        spans: &dyn Fn(L) -> Vec<SpanShape>,
        size: Px<Parley>,
        room: Px<Parley>,
    ) -> bool {
        let look = Look {
            font_size: L::from_layout_units(size),
            ..look
        };
        let spans = spans(look.font_size);
        let layout = self.get_or_build_look(font_cx, text, look, &spans);
        Px::<Parley>::new(layout.height()) <= room
    }

    /// The search of [`search`] on layouts shaped at each size it probes: the
    /// way back when a size the broken copies picked overflows once shaped.
    fn search_shaped<L: TextLength>(
        &mut self,
        font_cx: &mut FontContext,
        text: &str,
        look: Look<'_, L>,
        spans: &dyn Fn(L) -> Vec<SpanShape>,
        room: Px<Parley>,
        range: FitRange<Px<Parley>>,
    ) -> Px<Parley> {
        search(look.font_size.layout_units(), range, |size| {
            self.fits_at(font_cx, text, look, spans, size, room)
        })
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "text_fit_tests.rs"]
mod tests;
