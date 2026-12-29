//! The touch and pointer gestures of the list. A drag scrolls or selects, a
//! copy reads the selection, and an edge scrolls a drag on.
use super::{MurmureView, Repaint, down, on_screen};
use ambre_bus::Instant;
use ambre_core::PageLoad;
use ambre_core::{Px, View};
use ambre_draw::kinetic::Release;
use ambre_draw::wheel::WheelDeltaMode;

/// How long a finger holds still before a press counts as long, as the
/// tooltips of the shell count it.
const LONG_PRESS: ambre_core::TimeSpan<ambre_core::FracMs> =
    ambre_core::TimeSpan::<ambre_core::FracMs>::new(500.0);

impl MurmureView {
    /// A finger went down: it stops any motion left.
    pub fn touch_down(&mut self, at: ambre_core::Point<Px<View>>, now: Instant<PageLoad>) {
        self.leave_linked();
        let at = self.lifted(at);
        self.kinetic.press(at, now);
        self.touched_at = Some(now);
        self.point_at(None);
        self.bar_leaves();
    }

    /// Show the target of the link under `at`, or hide it with `None` or off
    /// every link (`MURMURE-899`). The page hears of a change alone, and no
    /// paint runs: the last one holds where each link lies.
    pub(super) fn point_at(&mut self, at: Option<ambre_core::Point<Px<View>>>) {
        let target = at.and_then(|at| self.last.as_ref()?.link_under(at).cloned());
        if target != self.link_target {
            (self.reads.show_target)(target.as_ref());
            self.link_target = target;
        }
    }

    /// A finger moved: past the tap slop the list follows it. Answers
    /// whether the list moved.
    pub fn touch_move(&mut self, at: ambre_core::Point<Px<View>>, now: Instant<PageLoad>) -> bool {
        let at = self.lifted(at);
        let Some(step) = self.kinetic.sample(at, now) else {
            return false;
        };
        self.scroll_by(step);
        true
    }

    /// A finger lifted: a pan released with speed leaves a flick. Answers
    /// the point of a tap, save one the view takes. A tap on the control back
    /// to the latest message presses it, and one on a band asks for its
    /// segment again (`MURMURE-513`). A tap in the composer puts its caret
    /// there and gives it the keys.
    pub fn touch_up(&mut self, now: Instant<PageLoad>) -> Option<ambre_core::Point<Px<View>>> {
        let tap = match self.kinetic.release(now) {
            Release::Tap { at } => Some(at),
            Release::Fling | Release::Rest => None,
        };
        let held = self
            .touched_at
            .take()
            .is_some_and(|down| now - down >= LONG_PRESS);
        match tap {
            // A long press on a link shows its target, and opens nothing
            // (`MURMURE-899`).
            Some(at)
                if held
                    && self
                        .last
                        .as_ref()
                        .is_some_and(|painted| painted.link_under(at).is_some()) =>
            {
                self.point_at(Some(at));
                None
            }
            Some(at) if self.on_jump(on_screen(at)) => {
                self.rest_at_latest();
                None
            }
            Some(at) if self.composer.on_also(at) => {
                if let Some(of) = self.writes_in() {
                    self.composer.toggle_also(of);
                    self.dirty = Repaint::Due;
                }
                None
            }
            Some(at) if self.composer.file_at(at).is_some() => {
                if let (Some(of), Some(index)) = (self.writes_in(), self.composer.file_at(at)) {
                    self.composer.uploads_mut().remove(of, index);
                    self.dirty = Repaint::Due;
                }
                None
            }
            Some(at) if self.in_composer(at.y) => {
                if let Some(of) = self.writes_in() {
                    self.composer.press(of, at);
                    // The tap already took the finger; the release only ends
                    // the drag the press began.
                    let _ = self.composer.release();
                    self.reads.pipe.focus();
                    self.dirty = Repaint::Due;
                }
                None
            }
            Some(at) if self.press_row(at.y) => None,
            Some(at) => {
                self.selecting.click = Some(at);
                self.dirty = Repaint::Due;
                Some(at)
            }
            None => None,
        }
    }

    /// The browser took the finger: no tap and no flick.
    pub fn touch_cancel(&mut self) {
        self.kinetic.cancel();
    }

    /// Whether a flick or a glide is still moving the list.
    pub fn scrolling(&self) -> bool {
        self.kinetic.moving()
    }

    /// Whether a finger holds the list.
    pub fn finger_down(&self) -> bool {
        self.kinetic.pressed()
    }

    /// Whether a mouse button holds a drag across the text. The page keeps
    /// its moves past the canvas edge, where the list scrolls under it.
    pub fn drags_text(&self) -> bool {
        self.drag.is_some()
    }

    /// Another region of the page took the keys: they go back to the list,
    /// and the caret leaves the composer.
    pub fn leave_composer(&mut self) {
        if self.composer.focused() {
            self.composer.blur();
            self.dirty = Repaint::Due;
        }
    }

    /// The text a copy puts on the clipboard: each selected message under
    /// its author and its time, `None` with nothing selected
    /// (`MURMURE-426`).
    pub fn copy(&self) -> Option<String> {
        let selection = self.selecting.selection?;
        let lists = self.lists.borrow();
        let list = self.shown(&lists.conversations, (self.reads.pane)())?;
        selection.copied(list, &*self.reads.name_of, &*self.reads.time_of)
    }

    /// A drag past the top or the bottom edge scrolls the list by how far
    /// it passed.
    pub(super) fn drag_past_edge(&mut self, y: Px<View>) {
        let bottom = self.list_height();
        let over = if y < Px::<View>::ZERO {
            y
        } else {
            (y - bottom).max(Px::<View>::ZERO)
        };
        if over != Px::<View>::ZERO {
            let now = (self.reads.now)();
            let step = self
                .kinetic
                .wheel(down(over.css_length()), WheelDeltaMode::Page, now);
            self.scroll_by(step);
        }
    }
}
