// ambre-trame/src/ui/view/scroll.rs
// The grid's scroll motion: wheel steps, glides, finger pans and the edge
// scroll, folded into whole-cell pans of the viewport.

use ambre_canvas::WheelDelta;
use ambre_core::index::Delta;
use ambre_core::{Point, Px, Surface, Vector, View};
use ambre_draw::kinetic::{EdgeScroll, EdgeSpeed, Kinetic, Release, ScrollStep};

use super::ScrollOutcome;
use crate::ui::grid::{COL_WIDTH, ROW_HEIGHT, TrameUiState};
use crate::{Col, Row};
use ambre_core::{Instant, PageLoad};

/// The scroll motion of the grid, apart from the browser.
///
/// Every entry takes the time as an argument, so a native test drives it with
/// the clock it chooses, as Prose's view state is driven. The view owns one and
/// reads `performance.now()` for it.
#[derive(Default)]
pub(crate) struct GridScroll {
    /// Sub-cell residue (logical px) carried between events, so slow touchpad
    /// scrolls still accumulate into whole rows and columns.
    accum_x: Px<Surface>,
    accum_y: Px<Surface>,
    /// The shared kinetic scroll (`1-Foundations/ambre-spec-kinetic-scroll.md`).
    kinetic: Kinetic,
    /// The edge scroll of a held drag (`KINETIC-007`).
    edge: EdgeScroll,
}

impl GridScroll {
    /// A wheel event. Pixel deltas accumulate sub-cell residue; line and page
    /// deltas are read as pixels first (`KINETIC-015`).
    pub(crate) fn wheel(
        &mut self,
        grid: &mut TrameUiState,
        delta: WheelDelta,
        now: Instant<PageLoad>,
    ) -> ScrollOutcome {
        // A line step is one zoomed cell, so it scales with the grid zoom.
        let px = |v: Px<Surface>| v.view_length().css_length();
        let line = Vector::new(px(grid.scaled(COL_WIDTH)), px(grid.scaled(ROW_HEIGHT)));
        let page = Vector::new(px(grid.canvas_width), px(grid.canvas_height));
        // The shared model applies the step one for one, and lets a trackpad
        // glide coast once it pauses; a notch never coasts (`KINETIC-002`,
        // `KINETIC-009`).
        let step = self
            .kinetic
            .wheel(delta.to_px(line, page), delta.mode(), now);
        self.accumulate(step);
        let outcome = self.apply(grid);
        if matches!(outcome, ScrollOutcome::Edge) {
            self.kinetic.stop();
        }
        outcome
    }

    /// Add a step of the model to the sub-cell residue.
    fn accumulate(&mut self, step: ScrollStep) {
        self.accum_x += Px::<Surface>::new(f64::from(step.x().get()));
        self.accum_y += Px::<Surface>::new(f64::from(step.y().get()));
    }

    /// Peel whole rows and columns out of the accumulator and pan the grid,
    /// keeping the sub-cell remainder.
    fn apply(&mut self, grid: &mut TrameUiState) -> ScrollOutcome {
        let step_x = Px::<Surface>::new(f64::from(COL_WIDTH.get())) * grid.zoom.get();
        let step_y = Px::<Surface>::new(f64::from(ROW_HEIGHT.get())) * grid.zoom.get();
        let dc = (self.accum_x / step_x) as i32;
        let dr = (self.accum_y / step_y) as i32;
        if dr == 0 && dc == 0 {
            return ScrollOutcome::Idle;
        }
        self.accum_x -= step_x * f64::from(dc);
        self.accum_y -= step_y * f64::from(dr);
        if grid.scroll_by(Delta::<Row>::new(dr.into()), Delta::<Col>::new(dc.into())) {
            ScrollOutcome::Moved
        } else {
            // Pinned against a grid border: the motion had nowhere to go.
            ScrollOutcome::Edge
        }
    }

    /// Advance the kinetic motion by one frame. It stops once it dies down or
    /// the grid meets an edge.
    pub(crate) fn tick(
        &mut self,
        grid: &mut TrameUiState,
        now: Instant<PageLoad>,
    ) -> ScrollOutcome {
        let Some(step) = self.kinetic.tick(now) else {
            return ScrollOutcome::Idle;
        };
        self.accumulate(step);
        let outcome = self.apply(grid);
        if matches!(outcome, ScrollOutcome::Edge) {
            self.stop();
        }
        outcome
    }

    /// Scroll a held drag at `speed`, once a frame (`KINETIC-007`). `None`
    /// ends it; the first tick only starts the clock.
    pub(crate) fn edge(
        &mut self,
        grid: &mut TrameUiState,
        speed: Option<(EdgeSpeed, EdgeSpeed)>,
        now: Instant<PageLoad>,
    ) -> ScrollOutcome {
        let Some(step) = self.edge.tick(speed, now) else {
            return ScrollOutcome::Idle;
        };
        self.accumulate(step);
        self.apply(grid)
    }

    /// A finger went down: it stops any motion left (`KINETIC-006`).
    pub(crate) fn press(&mut self, at: Point<Px<View>>, now: Instant<PageLoad>) {
        self.stop();
        self.kinetic.press(at, now);
    }

    /// A finger moved: past the tap slop the grid follows it, cell by cell.
    pub(crate) fn pan(
        &mut self,
        grid: &mut TrameUiState,
        at: Point<Px<View>>,
        now: Instant<PageLoad>,
    ) -> ScrollOutcome {
        let Some(step) = self.kinetic.sample(at, now) else {
            return ScrollOutcome::Idle;
        };
        self.accumulate(step);
        self.apply(grid)
    }

    /// A finger lifted: a pan released with speed keeps moving.
    pub(crate) fn release(&mut self, now: Instant<PageLoad>) -> Release {
        self.kinetic.release(now)
    }

    /// The browser cancelled the finger: no click and no flick (`KINETIC-010`).
    pub(crate) fn cancel(&mut self) {
        self.kinetic.cancel();
    }

    /// Halt any kinetic motion and clear its residue.
    pub(crate) fn stop(&mut self) {
        self.kinetic.stop();
        self.accum_x = Px::<Surface>::ZERO;
        self.accum_y = Px::<Surface>::ZERO;
    }

    /// The speed of the motion in flight, px per ms, or `None` at rest.
    #[cfg(test)]
    pub(crate) fn speed(&self) -> Option<ambre_core::Vector<ambre_core::ViewSpeed>> {
        self.kinetic.speed()
    }
}

/// The unit tests of the scroll module.
#[cfg(test)]
#[path = "scroll_tests.rs"]
mod tests;
