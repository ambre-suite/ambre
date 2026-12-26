//! A finger drag scrolls the column, and a flick keeps it moving
//! (`features/ambre-spec-prose-viewport.md section 3`).
//!
//! The gesture is the shared kinetic model
//! (`1-Foundations/ambre-spec-kinetic-scroll.md`): the column takes its
//! vertical distance, and meeting an end of the column stops it.

use ambre_core::{Css, Point, Px, Vector, View};
use ambre_draw::kinetic::Release;
use ambre_draw::{WHEEL_LINE, WheelDelta};

use crate::ui::state::ProseUiState;
use ambre_core::{Instant, PageLoad};

/// How long a finger holds still before a tap counts as a long press, as the
/// tooltips of the shell count it.
const LONG_PRESS: ambre_core::TimeSpan<ambre_core::FracMs> =
    ambre_core::TimeSpan::<ambre_core::FracMs>::new(500.0);

impl ProseUiState {
    /// A finger went down. It stops any motion left (`PROSE-UI-218`).
    pub fn touch_down(&mut self, at: Point<Px<View>>, now: Instant<PageLoad>) {
        self.kinetic.press(at, now);
        self.touched_at = Some(now);
    }

    /// A finger moved: past the tap slop the column follows it. Answers
    /// whether the view moved.
    pub fn touch_move(&mut self, at: Point<Px<View>>, now: Instant<PageLoad>) -> bool {
        let Some(step) = self.kinetic.sample(at, now) else {
            return false;
        };
        self.scroll_by(step);
        true
    }

    /// A finger lifted. A pan released with speed leaves a flick
    /// (`PROSE-UI-217`). A finger that never left the slop is a tap: its
    /// point comes back for the host to press there.
    ///
    /// A tap held still for a long press on a cell also asks for the page
    /// menu there. The host opens it once the tap has put the caret in the
    /// cell, and a phone raises it as a sheet (`PROSE-UI-481`). It does the
    /// same on a picture and on a table of contents (`PROSE-UI-647`). On a
    /// misspelled word the menu leads with its spelling group
    /// (`PROSE-UI-470`).
    pub fn touch_up(&mut self, now: Instant<PageLoad>) -> Option<Point<Px<View>>> {
        let held = self
            .touched_at
            .take()
            .is_some_and(|down| now - down >= LONG_PRESS);
        let at = match self.kinetic.release(now) {
            Release::Tap { at } => at,
            Release::Fling | Release::Rest => return None,
        };
        let on_cell = self
            .place_at(at)
            .is_some_and(|(block, _)| self.cell_top(block).is_some());
        if held {
            // A misspelled word opens its spelling menu, the same one a
            // secondary press opens (`PROSE-UI-470`).
            self.spelling_ask = self.long_press_spelling(at);
            // So does the text of a note (`PROSE-UI-630`).
            let on_note = self
                .place_at(at)
                .is_some_and(|(block, _)| self.note_page(block).is_some());
            let owned = on_cell || on_note || self.menu_block_at(at).is_some();
            if self.spelling_ask.is_none() && owned {
                self.menu_at = Some(at);
            }
        }
        Some(at)
    }

    /// The browser cancelled the finger: no tap and no flick (`KINETIC-010`).
    pub fn touch_cancel(&mut self) {
        self.kinetic.cancel();
        self.touched_at = None;
    }

    /// A wheel event: the column takes its step now. A line is
    /// [`WHEEL_LINE`] and a page is the viewport's height (`KINETIC-015`).
    /// A trackpad glide that pauses keeps its momentum; a notch never does
    /// (`KINETIC-002`).
    pub fn wheel(&mut self, delta: WheelDelta, now: Instant<PageLoad>) {
        let page = self.viewport.height.css_length();

        let line = Vector::new(WHEEL_LINE, WHEEL_LINE);
        let px = delta.to_px(line, Vector::new(page, page));
        let dy = px.dy;
        // The horizontal half moves a page wider than the canvas, at once.
        if px.dx != Px::<Css>::ZERO {
            self.scroll_across(px.dx.view_length());
        }
        let step = self
            .kinetic
            .wheel(Vector::new(Px::<Css>::ZERO, dy), delta.mode(), now);
        self.scroll_by(step);
    }

    /// Stop the motion a flick left (`PROSE-UI-218`).
    pub fn stop_fling(&mut self) {
        self.kinetic.stop();
    }

    /// One tick of a flick, once a frame (`PROSE-UI-217`). The speed falls
    /// each frame, and the motion stops once slow or at an end of the
    /// column. Nothing is sent. Answers whether the view moved.
    pub fn tick_fling(&mut self, now: Instant<PageLoad>) -> bool {
        let Some(step) = self.kinetic.tick(now) else {
            return false;
        };
        let dy = step.y();
        let before = self.viewport.scroll_y;
        self.scroll_by(step);
        let moved = self.viewport.scroll_y != before;
        if !moved && dy != ambre_core::Px::<ambre_core::View>::ZERO {
            self.kinetic.stop();
        }
        moved
    }

    /// The vertical speed of the flick in motion, if any.
    pub fn fling_speed(&self) -> Option<ambre_core::ViewSpeed> {
        self.kinetic.speed().map(|speed| speed.dy)
    }
}

/// The unit tests of the `fling` module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "fling_tests.rs"]
mod tests;
