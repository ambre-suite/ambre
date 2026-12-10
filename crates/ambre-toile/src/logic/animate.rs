//! Smart Animate transition solver (`toile-presentation`).
//!
//! Moving between slide A and slide B, Toile interpolates the animatable
//! properties of elements that appear in **both** frames and share the same
//! stable [`Id<Element>`]. Those are position, size, rotation, opacity and fill,
//! interpolated with an eased `lerp`. Elements only in A fade out, only in B
//! fade in. Matching is by **stable id**, so an element the author moved /
//! resized between two frames animates smoothly "for free": the Figma Smart
//! Animate model. Geometry / heuristic matching is the rejected alternative
//! (fragile).
//!
//! This module is **pure and deterministic**. Given two [`FrameSnapshot`]s and a
//! phase `t` it returns the [`AnimatedElement`]s to paint, with no CRDT
//! mutation. It animates the *presentation* of existing elements. The two
//! snapshots are derived by the engine (`ToileState::frame_snapshot`); consuming
//! the output in the `toile-presentation` camera pass is Phase 1 (roadmap).
//!
//! Frame membership is **explicit, not spatial** (note): a snapshot's elements
//! are the frame's declared `children`, not whatever overlaps its rect.

use ambre_core::hash::HashMap;

use ambre_core::{Bounded, Bounds, Refusal, Rgba};
use kurbo::Rect;

use ambre_core::id::{Element, Id};

// The `SnapElement` / `FrameSnapshot` capture DTOs live in `crate::message`, so the
// enriched `SlideChanged` event can carry them to the render thread. That
// thread owns no board state. This solver stays here as the sole consumer.
pub use crate::message::{FrameSnapshot, SnapElement};

/// A transition phase, in `0.0 ..= 1.0`: the marker of a [`Bounded<Phase>`].
/// The lowest value shows the source, the highest the target. It is never
/// NaN, so no interpolation it weights turns NaN.
///
/// It says how far a transition has come. `TransitionPhase` in the UI says
/// only whether it still runs, and reads `Done` once this phase is at its
/// highest.
pub enum Phase {}

impl Bounds for Phase {
    type Repr = f64;
    const MIN: f64 = 0.0;
    const MAX: f64 = 1.0;
    const NAME: ambre_core::StaticKey<ambre_core::DebugNames> = ambre_core::StaticKey::new("Phase");
    const REFUSAL: Refusal = Refusal::new("a transition phase lies in 0..=1, not ", "");
}

/// What a transition does with its phase: build one from any factor, and
/// read it backwards or eased. A trait, since a crate adds no inherent item
/// to [`Bounded`], which `ambre-core` owns.
pub trait Tween: Sized {
    /// The phase `t`, clamped to `0.0 ..= 1.0`. A NaN maps to the start.
    fn clamped(t: f64) -> Self;

    /// The remaining share, `1 - t`.
    #[must_use]
    fn rest(self) -> Self;

    /// The phase after the ease-in-out cubic curve (see
    /// [`ease_in_out_cubic`]).
    #[must_use]
    fn eased(self) -> Self;
}

impl Tween for Bounded<Phase> {
    fn clamped(t: f64) -> Self {
        Self::new(t.clamp(0.0, 1.0)).unwrap_or(Self::MIN)
    }

    fn rest(self) -> Self {
        Self::clamped(1.0 - self.get())
    }

    fn eased(self) -> Self {
        ease_in_out_cubic(self)
    }
}

/// The interpolated presentation of one element for a single transition frame.
/// Same shape as [`SnapElement`]; produced by [`lerp`](AnimatedElement::lerp) /
/// [`fade_in`](AnimatedElement::fade_in) / [`fade_out`](AnimatedElement::fade_out).
#[derive(Clone, Debug, PartialEq)]
pub struct AnimatedElement {
    pub id: Id<Element>,
    pub bounds: Rect,
    pub rotation: ambre_core::Radians,
    pub opacity: ambre_core::Bounded<ambre_core::Opacity>,
    pub fill: Option<Rgba>,
}

impl AnimatedElement {
    /// Tween a shared-id element from its A-state `a` to its B-state `b` at phase
    /// `t`. Every property is a plain `lerp`, so `t = 0` reproduces `a`
    /// exactly and `t = 1` reproduces `b` exactly (the endpoint guarantee tested
    /// in). `t` arrives already eased (see [`ease_in_out_cubic`]).
    pub fn lerp(a: &SnapElement, b: &SnapElement, t: Bounded<Phase>) -> Self {
        Self {
            // The id is shared by construction; keep it as the animated identity.
            id: b.id.clone(),
            bounds: lerp_rect(a.bounds, b.bounds, t),
            rotation: a.rotation + (b.rotation - a.rotation) * t.get(),
            opacity: a.opacity.lerp(b.opacity, t),
            fill: lerp_fill(a.fill, b.fill, t),
        }
    }

    /// An element new in B: hold its geometry, ramp opacity from 0 up to its own
    /// target with `t`. `t = 0` -> invisible, `t = 1` -> full.
    pub fn fade_in(e: &SnapElement, t: Bounded<Phase>) -> Self {
        Self {
            id: e.id.clone(),
            bounds: e.bounds,
            rotation: e.rotation,
            opacity: e.opacity.scaled(t.get() as f32),
            fill: e.fill,
        }
    }

    /// An element gone in B: hold its geometry, ramp opacity down from its own
    /// value to 0 with `t`. `t = 0` -> full, `t = 1` -> invisible.
    pub fn fade_out(a: &SnapElement, t: Bounded<Phase>) -> Self {
        Self {
            id: a.id.clone(),
            bounds: a.bounds,
            rotation: a.rotation,
            opacity: a.opacity.scaled(t.rest().get() as f32),
            fill: a.fill,
        }
    }
}

/// Solve the Smart Animate transition from `from` to `to` at phase `t`.
///
/// Elements shared by stable id are tweened; elements only in `to` fade in;
/// elements only in `from` fade out. Deterministic and allocation-light: each
/// side is indexed once (`HashMap<&str, &SnapElement>`) rather than an O(n*m)
/// `by_id` scan, to fit the < 4 ms / 500-element transition-frame budget.
/// The output paint order is `to`'s order (tweens + fade-ins) followed by the
/// fade-outs, matching the pseudo-code map/chain of `toile-presentation`.
pub fn smart_animate(
    from: &FrameSnapshot,
    to: &FrameSnapshot,
    t: Bounded<Phase>,
) -> Vec<AnimatedElement> {
    let from_by_id: HashMap<&str, &SnapElement> =
        from.elements.iter().map(|e| (e.id.as_str(), e)).collect();
    let to_by_id: HashMap<&str, &SnapElement> =
        to.elements.iter().map(|e| (e.id.as_str(), e)).collect();

    to.elements
        .iter()
        .map(|e| match from_by_id.get(e.id.as_str()) {
            Some(a) => AnimatedElement::lerp(a, e, t), // shared id -> tween
            None => AnimatedElement::fade_in(e, t),    // new in B
        })
        .chain(
            from.elements
                .iter()
                .filter(|a| !to_by_id.contains_key(a.id.as_str()))
                .map(|a| AnimatedElement::fade_out(a, t)), // gone in B
        )
        .collect()
}

/// The standard ease-in-out cubic curve the camera pass applies before feeding
/// `t` to [`smart_animate`] ("eased lerp"). Kept here so Phase 1 reuses the
/// same easing the tests pin. A [`Phase`] is in `0.0 ..= 1.0` already; the
/// curve is symmetric (`ease(0.5) == 0.5`) and monotonic.
pub fn ease_in_out_cubic(t: Bounded<Phase>) -> Bounded<Phase> {
    let t = t.get();
    Bounded::<Phase>::clamped(if t < 0.5 {
        4.0 * t * t * t
    } else {
        let f = -2.0 * t + 2.0;
        1.0 - f * f * f / 2.0
    })
}

// -- interpolation primitives -------------------------------------------------

fn lerp_f64(a: f64, b: f64, t: Bounded<Phase>) -> f64 {
    a + (b - a) * t.get()
}

fn lerp_rect(a: Rect, b: Rect, t: Bounded<Phase>) -> Rect {
    Rect::new(
        lerp_f64(a.x0, b.x0, t),
        lerp_f64(a.y0, b.y0, t),
        lerp_f64(a.x1, b.x1, t),
        lerp_f64(a.y1, b.y1, t),
    )
}

/// Interpolate two RGBA fills. Both present -> per-channel lerp. Otherwise there
/// is no common color to blend, so crossfade to the `t`-dominant side (`< 0.5`
/// keeps `a`, `>= 0.5` takes `b`). This keeps the tween deterministic and never
/// invents a color out of `None`.
fn lerp_fill(a: Option<Rgba>, b: Option<Rgba>, t: Bounded<Phase>) -> Option<Rgba> {
    match (a, b) {
        (Some(ca), Some(cb)) => Some(lerp_rgba(ca, cb, t)),
        _ => {
            if t.get() < 0.5 {
                a
            } else {
                b
            }
        }
    }
}

/// Per-channel lerp of two RGBA colors.
fn lerp_rgba(a: Rgba, b: Rgba, t: Bounded<Phase>) -> Rgba {
    let (a, b) = (a.bits(), b.bits());
    let ch = |shift: u32| {
        let ca = ((a >> shift) & 0xFF) as f64;
        let cb = ((b >> shift) & 0xFF) as f64;
        (lerp_f64(ca, cb, t).round().clamp(0.0, 255.0) as u32) << shift
    };
    Rgba::from_bits(ch(24) | ch(16) | ch(8) | ch(0))
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "animate_tests.rs"]
mod tests;
