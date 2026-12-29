//! The shapes of a chart, and how they take their colour.

use ambre_core::{Px, Surface};
use ambre_draw::{BezPath, Brush, DrawSurface, Stroke};

use super::inks::{ChartInks, Ink, Tint};

/// How a shape takes its colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Stain {
    Fill { alpha: f32 },
    Stroke { width: Px<Surface> },
}

/// One shape of the chart.
pub(super) struct Shaped {
    pub(super) path: BezPath,
    pub(super) ink: Ink,
    pub(super) stain: Stain,
}

impl Shaped {
    pub(super) fn paint<S: DrawSurface + ?Sized>(&self, inks: &ChartInks, surface: &mut S) {
        let color = self.ink.color(inks);
        match self.stain {
            Stain::Fill { alpha } => {
                surface.fill_path(&self.path, &Brush::Solid(color.multiply_alpha(alpha)));
            }
            Stain::Stroke { width } => {
                let stroke = Stroke::new(width.get()).with_join(kurbo::Join::Round);
                surface.stroke_path(&self.path, &Brush::Solid(color), &stroke);
            }
        }
    }
}

/// The dash of a colour the theme gave before, along its line.
pub(super) const DASHES: [f64; 2] = [5.0, 3.0];

/// `path` in dashes. The surfaces draw plain strokes alone.
pub(super) fn dashed(path: &BezPath) -> BezPath {
    kurbo::dash(path.iter(), 0.0, &DASHES).collect()
}

/// `path` filled in the colour of a series. A repeated colour is paler and
/// takes a dashed edge (`CHART-022`).
pub(super) fn stains(path: BezPath, tint: Tint) -> impl Iterator<Item = Shaped> {
    let edge = tint.is_repeated().then(|| Shaped {
        path: dashed(&path),
        ink: Ink::Series(tint),
        stain: Stain::Stroke {
            width: Px::new(1.5),
        },
    });
    let alpha = if tint.is_repeated() { 0.35 } else { 1.0 };
    std::iter::once(Shaped {
        path,
        ink: Ink::Series(tint),
        stain: Stain::Fill { alpha },
    })
    .chain(edge)
}
