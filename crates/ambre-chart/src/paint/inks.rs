//! The colours of a chart, read at the paint.

use ambre_core::index::Pos;
use ambre_core::{Bounded, Opacity, Rgb};
use ambre_draw::Color;

use crate::look::{SeriesLook, SeriesSlot};

/// The colours one theme gives a chart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartInks {
    pub surface: Color,
    pub text: Color,
    pub muted: Color,
    pub grid: Color,
    /// The line at zero.
    pub base: Color,
    /// The colours of the series, in the order a chart takes them
    /// (`CHART-021`).
    pub series: [Color; 6],
    /// How much of every colour stands, as an element of a board fades.
    pub opacity: Bounded<Opacity>,
}

impl ChartInks {
    /// The colours on a light background, which each PDF, print and saved
    /// picture takes (`CHART-026`).
    pub const LIGHT: Self = Self {
        surface: Color::from_rgb8(0xff, 0xff, 0xff),
        text: Color::from_rgb8(0x1a, 0x18, 0x14),
        muted: Color::from_rgb8(0x6b, 0x66, 0x5c),
        grid: Color::from_rgb8(0xe6, 0xe3, 0xdc),
        base: Color::from_rgb8(0x9a, 0x94, 0x88),
        series: [
            Color::from_rgb8(0x25, 0x7d, 0xe0),
            Color::from_rgb8(0xf4, 0x72, 0x30),
            Color::from_rgb8(0x00, 0xb8, 0x94),
            Color::from_rgb8(0xf2, 0xa6, 0x00),
            Color::from_rgb8(0xee, 0x7f, 0xac),
            Color::from_rgb8(0x00, 0x8a, 0x17),
        ],
        opacity: Bounded::<Opacity>::OPAQUE,
    };

    /// The colours on a dark background.
    pub const DARK: Self = Self {
        surface: Color::from_rgb8(0x1d, 0x1a, 0x16),
        text: Color::from_rgb8(0xf1, 0xee, 0xe7),
        muted: Color::from_rgb8(0xa8, 0xa2, 0x96),
        grid: Color::from_rgb8(0x38, 0x34, 0x2d),
        base: Color::from_rgb8(0x7a, 0x74, 0x68),
        series: [
            Color::from_rgb8(0x33, 0x8c, 0xed),
            Color::from_rgb8(0xe7, 0x66, 0x24),
            Color::from_rgb8(0x00, 0xa8, 0x88),
            Color::from_rgb8(0xd2, 0x8e, 0x05),
            Color::from_rgb8(0xe2, 0x4d, 0x8b),
            Color::from_rgb8(0x0a, 0xac, 0x23),
        ],
        opacity: Bounded::<Opacity>::OPAQUE,
    };

    /// `color` at the opacity of the chart.
    pub(super) fn fade(&self, color: Color) -> Color {
        color.multiply_alpha(self.opacity.get())
    }

    /// The colour the theme gives the series of `slot`, the first ones again
    /// past the last.
    #[must_use]
    pub fn of_slot(&self, slot: Pos<SeriesSlot>) -> Color {
        let [first, ..] = self.series;
        let slot = slot.to_usize() % self.series.len();
        self.series.get(slot).copied().unwrap_or(first)
    }
}

/// The colour of a shape or a text, resolved at the paint.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Ink {
    Text,
    Muted,
    Grid,
    Surface,
    /// The colour of a series.
    Series(Tint),
    /// The text that reads on the colour of a series.
    Over(Tint),
}

/// The colour of a series: one of its own, or a slot of the theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Tint {
    pub(super) own: Option<Rgb>,
    pub(super) slot: Pos<SeriesSlot>,
}

impl Tint {
    pub(super) fn of(look: &SeriesLook, slot: Pos<SeriesSlot>) -> Self {
        Self {
            own: look.colour,
            slot,
        }
    }

    /// Whether the theme gave this colour to an earlier slot, so that a dash
    /// must tell the two apart (`CHART-022`).
    pub(super) fn is_repeated(self) -> bool {
        self.own.is_none() && self.slot.to_usize() >= ChartInks::LIGHT.series.len()
    }

    pub(super) fn color(self, inks: &ChartInks) -> Color {
        self.own.map_or_else(
            || inks.of_slot(self.slot),
            |own| {
                let [r, g, b] = own.channels();
                Color::from_rgb8(r, g, b)
            },
        )
    }
}

impl Ink {
    pub(super) fn color(self, inks: &ChartInks) -> Color {
        inks.fade(match self {
            Self::Text => inks.text,
            Self::Muted => inks.muted,
            Self::Grid => inks.grid,
            Self::Surface => inks.surface,
            Self::Series(tint) => tint.color(inks),
            Self::Over(tint) => {
                let [r, g, b, _] = tint.color(inks).to_rgba8().to_u8_array();
                let under = Rgb::from_bits(u32::from_be_bytes([0, r, g, b]));
                if under.initials_ink() == Rgb::WHITE {
                    Color::WHITE
                } else {
                    Color::BLACK
                }
            }
        })
    }
}
