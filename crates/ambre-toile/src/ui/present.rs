// ambre-toile/src/ui/present.rs
// ============================================================================
// Presentation transition core (toile-presentation Smart Animate + Focus
// Mode), pure and host-testable. Given the endpoints of a slide change and a
// wall-clock timestamp, it produces the camera transform: an eased glide toward
// the fitted target frame. It also produces the per-element content overrides
// for the current frame, the Smart Animate tween / fade set. It owns no GPU
// state and reads no board data.
//
// The enriched `SlideChanged` event carries the two `FrameSnapshot`s and the
// camera fit target into the view. The view builds
// a `Transition` and advances it each `plan_repaint` until it is `done`.
// ============================================================================

use crate::message::FrameSnapshot;
use ambre_draw::Point;

use crate::logic::animate::{AnimatedElement, Phase, Tween, ease_in_out_cubic, smart_animate};

use super::viewport::ViewportTransform;
use ambre_core::Flag as _;
use ambre_core::{Bounded, FracMs, Instant, PageLoad, TimeSpan};

/// One in-flight slide transition. Built by the view on a `SlideChanged` event
/// and advanced each frame. The camera glides from `cam_from` to `(cam_to_center,
/// cam_to_zoom)`; the content tweens from `from` to `to`. `started_at` is
/// stamped lazily on the first `advance` so the transition is measured from the
/// first frame it is actually shown, not from event dispatch.
pub struct Transition {
    started_at: Option<Instant<PageLoad>>,
    dur: std::time::Duration,
    cam_from: ViewportTransform,
    cam_to_center: Point,
    cam_to_zoom: ambre_core::Scale<ambre_core::Board, ambre_core::View>,
    from: FrameSnapshot,
    to: FrameSnapshot,
}

/// The camera + content state for one transition frame, returned by
/// [`Transition::advance`]. `overrides` are the Smart Animate elements to paint
/// this frame; `phase` is `Done` once the raw [`Phase`] reaches its end.
pub struct TransitionFrame {
    pub cam: ViewportTransform,
    pub overrides: Vec<AnimatedElement>,
    pub phase: TransitionPhase,
}

ambre_core::define_flag! {
    /// Whether a transition still runs or has reached its end. How far it has
    /// come is a [`Phase`], a factor in `0..=1`; this flag only reads whether
    /// that factor is at its end.
    pub enum TransitionPhase {
        Running,
        Done,
    }
}

impl Transition {
    /// Build a transition. `cam_to_center` / `cam_to_zoom` are the fit target for
    /// the new slide. The view resolves them from the frame rect, falling back to
    /// the current camera when the slide has no resolvable frame. A zero `dur`
    /// makes the transition resolve in a single `advance` (an instant snap).
    pub fn new(
        cam_from: ViewportTransform,
        cam_to_center: Point,
        cam_to_zoom: ambre_core::Scale<ambre_core::Board, ambre_core::View>,
        from: FrameSnapshot,
        to: FrameSnapshot,
        dur: std::time::Duration,
    ) -> Self {
        Self {
            started_at: None,
            dur,
            cam_from,
            cam_to_center,
            cam_to_zoom,
            from,
            to,
        }
    }

    /// The culling viewport that covers both ends of this transition
    /// (`TOILE-UI-085`). `cam` is the camera the frame is drawn at, and only
    /// its size is read.
    pub fn covering_viewport(&self, cam: &ViewportTransform) -> crate::message::Viewport {
        let from = ViewportTransform {
            size: cam.size,
            ..self.cam_from
        };
        from.covering_viewport(self.cam_to_center, self.cam_to_zoom)
    }

    /// Advance to the page clock's `now`, stamping the start on the first call. The
    /// raw phase `t` is `(now - start) / dur` clamped to `0..=1`. It is eased
    /// before both the camera glide and the content solve, so the whole
    /// transition shares one easing curve. `phase` uses the raw (un-eased) phase
    /// so the end is reached exactly at `dur`.
    pub fn advance(&mut self, now: Instant<PageLoad>) -> TransitionFrame {
        let start = *self.started_at.get_or_insert(now);
        let raw = if self.dur.is_zero() {
            Bounded::<Phase>::MAX
        } else {
            Bounded::<Phase>::clamped((now - start) / TimeSpan::<FracMs>::from_duration(self.dur))
        };
        let eased = ease_in_out_cubic(raw);
        TransitionFrame {
            cam: ViewportTransform::glide(
                self.cam_from,
                self.cam_to_center,
                self.cam_to_zoom,
                eased,
            ),
            overrides: smart_animate(&self.from, &self.to, eased),
            phase: TransitionPhase::from_bool(raw == Bounded::<Phase>::MAX),
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "present_tests.rs"]
mod tests;
