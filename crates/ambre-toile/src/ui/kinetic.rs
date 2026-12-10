//! The board on the shared kinetic scroll
//! (`3-Toile/features/ambre-spec-toile-viewport.md section 3`).
//!
//! The model (`ambre_draw::kinetic`) hands back how far the view moves, in
//! screen pixels. The board moves its camera by it, the content going the
//! other way, so the zoom never changes how far a flick travels.

use ambre_core::{Css, Px, Vector, View};
use ambre_draw::kinetic::{EdgeSpeed, Kinetic, ScrollStep};
use ambre_draw::wheel::WheelDeltaMode;
use kurbo::Point;

use super::tool::Tool;
use super::viewport::ViewportTransform;
use ambre_core::{Instant, PageLoad};

/// What a finger on the board does for the length of its touch
/// (`TOILE-UI-378`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FingerRole {
    /// The finger drags the board, and a flick coasts.
    Pans,
    /// The finger acts as the mouse: it grabs, selects or draws.
    ActsAsMouse,
}

/// What lies under a finger as it presses: the empty board, or an element or
/// handle it can grab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Under {
    Empty,
    Grabbable,
}

impl Under {
    /// `Grabbable` when `grabbable` holds, `Empty` otherwise.
    pub fn grabbable_if(grabbable: bool) -> Self {
        if grabbable {
            Under::Grabbable
        } else {
            Under::Empty
        }
    }
}

/// The role of a finger pressed with `tool` over `under`. The hand always
/// pans. The select tool pans on the empty board, and grabs what it can grab;
/// a drawing tool always draws.
pub fn finger_role(tool: Tool, under: Under) -> FingerRole {
    match tool {
        Tool::Hand => FingerRole::Pans,
        Tool::Select if under == Under::Empty => FingerRole::Pans,
        _ => FingerRole::ActsAsMouse,
    }
}

/// A wheel event that pans the board: the content moves against the delta,
/// as a page scrolls, and a glide coasts once it pauses (`TOILE-UI-289`).
/// The `delta` is in pixels already; `mode` is the unit the event came in.
pub fn pan_by_wheel(
    cam: &mut ViewportTransform,
    kinetic: &mut Kinetic,
    delta: Vector<Px<Css>>,
    mode: WheelDeltaMode,
    now: Instant<PageLoad>,
) {
    let step = kinetic.wheel(delta, mode, now);
    move_view(cam, step);
}

/// Advance a flick or a glide by one frame (`KINETIC-004`). Answers whether
/// the board moved, so the view knows to ask for what came into sight.
pub fn coast(cam: &mut ViewportTransform, kinetic: &mut Kinetic, now: Instant<PageLoad>) -> bool {
    let Some(step) = kinetic.tick(now) else {
        return false;
    };
    move_view(cam, step);
    true
}

/// Move the camera by a view step of the model.
pub fn move_view(cam: &mut ViewportTransform, step: ScrollStep) {
    cam.pan_by_screen(step);
}

/// The speed a gesture held at `at` pans the board at, in screen pixels per
/// millisecond, on each axis (`KINETIC-007`). Zero away from the edges.
pub fn edge_pan_speed(cam: &ViewportTransform, at: Point) -> (EdgeSpeed, EdgeSpeed) {
    // A screen point of the board is a view pixel, in the `f64` kurbo takes.
    let screen_px = |at: f64| Px::<View>::new(at as f32);
    (
        EdgeSpeed::at(screen_px(at.x), screen_px(cam.size.width)),
        EdgeSpeed::at(screen_px(at.y), screen_px(cam.size.height)),
    )
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "kinetic_tests.rs"]
mod tests;
