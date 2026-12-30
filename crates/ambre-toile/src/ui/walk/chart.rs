//! The charts of a board: each one laid out once, then painted at each frame
//! in the inks of its ground.

use ambre_canvas::{Palette, TextCache};
use ambre_chart::{Blank, ChartInks, ChartText, ChartWords, FigureOf, Laid, Shaper};
use ambre_client_core::CellFloat;
use ambre_client_core::number_pattern::format_custom;
use ambre_core::hash::HashMap;
use ambre_core::id::{Element, Id};
use ambre_core::{Bounded, Opacity, Px, Rgba, Size, Surface, Validated};
use ambre_draw::{Affine, Color, DrawSurface, FontContext, LayoutContext, ParleyBrush, Rect};

use super::board::{stroke_outline, style_color};
use super::ink::ink_on;
use super::paths::rect_path;
use crate::logic::animate::AnimatedElement;
use crate::message::{
    BoardChart, DisplayGeom, DisplayNode, DisplayViewport, ElementStyle, SharedChart, chart_figure,
    chart_sheet,
};

/// The words of a chart on a board, each axis in its own number format.
pub(crate) struct BoardWords<'c>(&'c BoardChart);

impl<'c> BoardWords<'c> {
    pub(crate) const fn new(chart: &'c BoardChart) -> Self {
        Self(chart)
    }
}

impl ChartWords for BoardWords<'_> {
    fn figure(&self, value: Bounded<CellFloat>, of: FigureOf) -> Validated<ChartText> {
        let Self(chart) = self;
        let formats = &chart.choices.formats;
        let code = match of {
            FigureOf::Main => formats.main.as_ref(),
            FigureOf::Second => formats.second.as_ref(),
            FigureOf::Across => formats.across.as_ref(),
            FigureOf::Share => {
                return Validated::new(format_custom(value.get(), "0%", &chart.forms));
            }
        };
        chart_figure(value, code, &chart.forms)
    }

    fn pooled(&self) -> Validated<ChartText> {
        Validated::new(ambre_commands::tr!("Others").to_owned())
    }
}

/// The drawing of `chart` in a box of `size`, or the words that say why it has
/// none (`CHART-057`).
#[must_use]
pub(crate) fn lay_chart(
    chart: &BoardChart,
    size: Size<Px<Surface>>,
    shaper: &mut Shaper<'_>,
) -> Laid {
    let notice = match chart.drawing.blank() {
        None => return Laid::of(&chart.drawing, size, &BoardWords::new(chart), shaper),
        Some(Blank::NoNumber) => ambre_commands::tr!("No number in these cells yet"),
        Some(Blank::NothingAboveZero) => ambre_commands::tr!("No value above zero to share out"),
        Some(Blank::NoPoint) => ambre_commands::tr!("No row holds both numbers of a point"),
    };
    Laid::notice(Validated::new(notice.to_owned()), size, shaper)
}

/// One chart at one size.
struct Held {
    chart: SharedChart,
    laid: Laid,
}

/// The charts of a view, each laid out for the box it is drawn in.
#[derive(Default)]
pub struct ChartLayouts {
    held: HashMap<Id<Element>, Held>,
    layout_cx: LayoutContext<ParleyBrush>,
}

impl ChartLayouts {
    /// Lay out the charts `viewport` shows. One that did not change keeps its
    /// layout, and one that left the view frees it.
    pub fn refresh(
        &mut self,
        viewport: &DisplayViewport,
        anim: &HashMap<Id<Element>, AnimatedElement>,
        font_cx: &mut FontContext,
        text_cache: &mut TextCache,
    ) {
        let mut before = std::mem::take(&mut self.held);
        for node in &viewport.nodes {
            let DisplayNode::Element(element) = node else {
                continue;
            };
            let DisplayGeom::Chart(chart) = &element.geom else {
                continue;
            };
            let bounds = anim.get(&element.id).map_or(element.bounds, |a| a.bounds);
            let size = chart_sheet(bounds.size());
            let same = before.remove(&element.id).filter(|held| {
                std::sync::Arc::ptr_eq(&held.chart, chart) && held.laid.size() == size
            });
            let held = same.unwrap_or_else(|| {
                let mut shaper = Shaper {
                    font_cx,
                    layout_cx: &mut self.layout_cx,
                };
                let laid = lay_chart(chart, size, &mut shaper);
                // The faces its letters lack (`CHART-061`).
                text_cache.require_missing(laid.scripts());
                Held {
                    chart: chart.clone(),
                    laid,
                }
            });
            self.held.insert(element.id.clone(), held);
        }
    }

    /// Forget every layout: a new face draws other letters.
    pub fn clear(&mut self) {
        self.held.clear();
    }

    /// The layout of the chart `id`.
    #[must_use]
    pub fn laid(&self, id: &Id<Element>) -> Option<&Laid> {
        self.held.get(id).map(|held| &held.laid)
    }
}

/// The 8-bit channels of `colour`.
fn rgba(colour: Color) -> Rgba {
    let [r, g, b, a] = colour.to_rgba8().to_u8_array();
    Rgba::from_channels(r, g, b, a)
}

/// The colours of a chart with `style` (`TOILE-UI-605`). Its ground is the
/// fill the user picked, or the ground of a chart in the theme. The letters
/// and the hues are those chosen for a light ground or for a dark one,
/// whichever reads better on it.
pub(crate) fn board_inks(style: &ElementStyle, palette: &Palette) -> ChartInks {
    let theme = |ground: Rgba| {
        let [dark, light] = [ChartInks::LIGHT, ChartInks::DARK].map(|inks| rgba(inks.text));
        if ink_on(ground, dark, light) == dark {
            ChartInks::LIGHT
        } else {
            ChartInks::DARK
        }
    };
    let inks = match style.fill {
        Some(fill) => ChartInks {
            surface: style_color(fill, Bounded::<Opacity>::OPAQUE),
            ..theme(Rgba::from_bits(fill.bits() | 0xFF))
        },
        None => theme(rgba(palette.content_bg)),
    };
    ChartInks {
        opacity: style.opacity,
        ..inks
    }
}

/// Paint `laid` in the box `at`, the size of its letters following the box.
#[inline(never)]
pub(super) fn paint_chart(
    surface: &mut dyn DrawSurface,
    laid: &Laid,
    at: Rect,
    style: &ElementStyle,
    palette: &Palette,
) {
    let width = laid.size().width.get();
    let scale = if width > 0.0 { at.width() / width } else { 1.0 };
    // Its letters cover the chart under it, and the next shape covers them
    // (`TOILE-UI-617`).
    surface.raise();
    surface.push_transform(Affine::translate(at.origin().to_vec2()) * Affine::scale(scale));
    laid.paint(&board_inks(style, palette), surface);
    surface.pop_transform();
    surface.raise();
    if style.stroke.is_some() {
        stroke_outline(surface, &rect_path(at), style);
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "chart_tests.rs"]
mod tests;
