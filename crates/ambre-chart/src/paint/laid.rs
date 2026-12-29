//! A chart laid out at one size: every shape and every text at its place.

use crate::look::{ChartText, ShownSeries};
use ambre_core::index::Pos;
use ambre_core::{Flags, Px, Size, Surface, Validated};
use ambre_draw::{BezPath, DrawSurface, LazyScripts, Line, Point, Rect};

use super::inks::{ChartInks, Ink};
use super::shapes::Shaped;
use super::text::{Role, Shaper, Written};
use super::words::ChartWords;
use super::{axes, disc, plot, surround};
use crate::reduce::{Drawing, Mark};

/// What the pointer meets: a mark, or the slice of the pooled ones.
#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    /// The series, by its rank in the drawing.
    pub series: Pos<ShownSeries>,
    /// `None` on the slice that pools the smallest ones.
    pub mark: Option<Mark>,
    /// Where the bubble points.
    pub at: Point,
}

/// Where one mark answers the pointer.
pub(super) struct Target {
    pub(super) reach: Reach,
    pub(super) hit: Hit,
}

pub(super) enum Reach {
    Bar(Rect),
    Dot,
    Slice(BezPath),
}

/// How far from a dot the pointer still means it.
pub(super) const DOT_REACH: f64 = 10.0;

/// A chart laid out at one size: every shape and every text at its place.
pub struct Laid {
    size: Size<Px<Surface>>,
    /// The rectangle between the axes, which no mark leaves (`CHART-013`).
    pub(super) plot: Rect,
    pub(super) grid: Vec<(Line, Ink)>,
    /// The shapes cut at the plot.
    pub(super) marks: Vec<Shaped>,
    /// The shapes above them, never cut: the dots, the slices, the legend.
    pub(super) above: Vec<Shaped>,
    /// The line at zero, over the bars that start on it.
    pub(super) base: Option<Line>,
    pub(super) texts: Vec<Written>,
    pub(super) targets: Vec<Target>,
}

/// The space a notice leaves at each side of its box.
const NOTICE_PAD: f64 = 12.0;

impl Laid {
    /// A box of `size` with nothing in it.
    const fn empty(size: Size<Px<Surface>>) -> Self {
        Self {
            size,
            plot: Rect::ZERO,
            grid: Vec::new(),
            marks: Vec::new(),
            above: Vec::new(),
            base: None,
            texts: Vec::new(),
            targets: Vec::new(),
        }
    }

    /// Lay `drawing` out in a box of `size`.
    #[must_use]
    pub fn of(
        drawing: &Drawing,
        size: Size<Px<Surface>>,
        words: &impl ChartWords,
        shaper: &mut Shaper<'_>,
    ) -> Self {
        let mut laid = Self::empty(size);
        let room = surround::lay(&mut laid, drawing, words, shaper);
        if drawing.look.kind.is_round() {
            disc::lay(&mut laid, drawing, room, words, shaper);
        } else if let Some(axes) = axes::lay(&mut laid, drawing, room, words, shaper) {
            plot::lay(&mut laid, drawing, &axes, words, shaper);
        }
        laid
    }

    /// A box of `size` that holds `text` in its middle and no chart: why
    /// there is nothing to draw.
    #[must_use]
    pub fn notice(
        text: Validated<ChartText>,
        size: Size<Px<Surface>>,
        shaper: &mut Shaper<'_>,
    ) -> Self {
        let mut laid = Self::empty(size);
        let bounds = laid.bounds();
        let width = (bounds.width() - 2.0 * NOTICE_PAD).max(1.0);
        let text = shaper.write(text, Role::Name, width, Ink::Muted);
        laid.texts.push(text.centred(bounds.center()));
        laid
    }

    /// The box this chart was laid out in.
    #[must_use]
    pub const fn size(&self) -> Size<Px<Surface>> {
        self.size
    }

    /// Draw the chart with its top left corner at the origin of `surface`.
    pub fn paint<S: DrawSurface + ?Sized>(&self, inks: &ChartInks, surface: &mut S) {
        surface.fill_rect(self.bounds(), inks.fade(inks.surface));
        for (line, ink) in &self.grid {
            surface.stroke_line(*line, ink.color(inks), Px::new(1.0));
        }
        if !self.marks.is_empty() {
            surface.push_clip(self.plot);
            self.marks.iter().for_each(|mark| mark.paint(inks, surface));
            surface.pop_clip();
        }
        if let Some(base) = self.base {
            surface.stroke_line(base, inks.fade(inks.base), Px::new(1.0));
        }
        self.above.iter().for_each(|mark| mark.paint(inks, surface));
        for text in &self.texts {
            text.paint(text.ink.color(inks), surface);
        }
    }

    /// The scripts of its texts that no base face draws (`CHART-061`).
    #[must_use]
    pub fn scripts(&self) -> Flags<LazyScripts> {
        self.texts.iter().fold(Flags::EMPTY, |set, text| {
            set.with(LazyScripts::of_text(text.text.as_str()))
        })
    }

    /// The mark under `point`, the nearest one among the dots.
    #[must_use]
    pub fn hit(&self, point: Point) -> Option<&Hit> {
        let near = |target: &&Target| target.hit.at.distance_squared(point);
        self.targets
            .iter()
            .filter(|target| match &target.reach {
                Reach::Bar(bar) => bar.contains(point),
                Reach::Dot => near(target) <= DOT_REACH * DOT_REACH,
                Reach::Slice(path) => kurbo::Shape::contains(path, point),
            })
            .min_by(|a, b| near(a).total_cmp(&near(b)))
            .map(|target| &target.hit)
    }

    pub(super) fn bounds(&self) -> Rect {
        Rect::new(0.0, 0.0, self.size.width.get(), self.size.height.get())
    }
}
