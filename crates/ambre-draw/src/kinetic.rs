//! The one kinetic scroll every application shares
//! (`1-Foundations/ambre-spec-kinetic-scroll.md`).
//!
//! Pure arithmetic over timed pointer positions: no DOM, no GPU, no
//! application state. The model hands back distances in screen pixels. Each
//! application moves its own view by them: a column of pages, a grid of
//! cells, a board under a zoom. A trackpad glide that stops keeps its
//! momentum; a wheel notch never does (`KINETIC-002`, `KINETIC-009`).

use ambre_core::{Css, Point, Px, Vector, View};
use ambre_core::{FracMs, TimeSpan, ViewSpeed};

use crate::wheel::WheelDeltaMode;
use ambre_core::{Instant, PageLoad};

/// How far a pointer may move, in screen pixels, and still be a tap.
pub const TAP_SLOP: Px<View> = Px::<View>::new(8.0);
/// How long a press held inside the slop lasts before it is a long press
/// (`KINETIC-014`).
pub const LONG_PRESS: TimeSpan<FracMs> = TimeSpan::<FracMs>::new(500.0);
/// The window of samples the release speed is read over.
pub const SAMPLE_WINDOW: TimeSpan<FracMs> = TimeSpan::<FracMs>::new(100.0);
/// The time constant of the slowdown: the speed falls to about a third of
/// itself over this time.
pub const DECAY: TimeSpan<FracMs> = TimeSpan::<FracMs>::new(325.0);
/// Below this speed, in screen pixels per millisecond, a release leaves no
/// motion and a motion stops.
pub const STOP_SPEED: ViewSpeed = ViewSpeed::new(0.02);
/// The longest step one tick takes, so a stalled frame does not jump. It is
/// private: a step is timed here alone (`KINETIC-013`).
const MAX_STEP: TimeSpan<FracMs> = TimeSpan::<FracMs>::new(50.0);

/// A pixel wheel step at or past this, in screen pixels, is a notch.
/// Trackpad glides stay well under it; a notch sits well over it.
pub const WHEEL_NOTCH: Px<Css> = Px::<Css>::new(40.0);
/// A pause between wheel events this long ends a glide.
pub const WHEEL_GAP: TimeSpan<FracMs> = TimeSpan::<FracMs>::new(60.0);
/// A glide slower than this at its end, in screen pixels per millisecond,
/// leaves no motion.
pub const WHEEL_START_SPEED: ViewSpeed = ViewSpeed::new(0.05);
/// The weight of the newest wheel sample in the glide speed.
pub const WHEEL_BLEND: f32 = 0.8;

/// How far from an edge a drag starts to scroll, in screen pixels.
pub const EDGE_BAND: Px<View> = Px::<View>::new(32.0);
/// How deep past the band the edge speed still grows, in screen pixels.
pub const EDGE_DEPTH: Px<View> = Px::<View>::new(160.0);
/// The span the edge speed covers its depth in: 1/80 px/ms for each pixel
/// of depth, so 2 px/ms at most.
pub const EDGE_SPAN: TimeSpan<FracMs> = TimeSpan::<FracMs>::new(80.0);

/// How far the view moves, in screen pixels on each axis (`KINETIC-013`).
///
/// Only this model builds one, so an application reads a step and never
/// computes its own. A view's scroll by a pan, a flick, a glide or an edge
/// takes one. A notch is a step the model hands back one for one:
///
/// ```
/// use ambre_draw::kinetic::Kinetic;
/// use ambre_draw::wheel::WheelDeltaMode;
/// use ambre_core::{Css, Px, Vector};
/// let delta = Vector::new(Px::<Css>::ZERO, Px::<Css>::new(30.0));
/// let step = Kinetic::default().wheel(delta, WheelDeltaMode::Line, ambre_core::Instant::<ambre_core::PageLoad>::new(0.0));
/// assert_eq!(step.y(), ambre_core::Px::<ambre_core::View>::new(30.0));
/// ```
///
/// Each block below fails on the step it builds outside the model alone:
///
/// ```compile_fail
/// let (x, y) = (ambre_core::Px::<ambre_core::View>::ZERO, ambre_core::Px::<ambre_core::View>::new(30.0));
/// let step = ambre_draw::kinetic::ScrollStep { x, y };
/// ```
///
/// ```compile_fail
/// let step = ambre_draw::kinetic::ScrollStep::ZERO;
/// ```
///
/// ```compile_fail
/// let clamp = ambre_draw::kinetic::MAX_STEP;
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollStep {
    x: Px<View>,
    y: Px<View>,
}

impl ScrollStep {
    const ZERO: Self = Self {
        x: Px::<View>::ZERO,
        y: Px::<View>::ZERO,
    };

    /// The step along the horizontal axis.
    pub fn x(self) -> Px<View> {
        self.x
    }

    /// The step along the vertical axis.
    pub fn y(self) -> Px<View> {
        self.y
    }

    /// The step of a pointer dragged from `from` to `to`, one for one, the
    /// content going with the pointer. It has no slop and leaves no motion,
    /// which is what a mouse held on the board asks for (`KINETIC-001`).
    pub fn dragged(from: Point<Px<View>>, to: Point<Px<View>>) -> Self {
        let by = from - to;
        Self { x: by.dx, y: by.dy }
    }
}

/// The speed a drag held near an edge asks for, in screen pixels per
/// millisecond, towards the far end for a positive one (`KINETIC-007`).
/// Only [`EdgeSpeed::at`] builds a speed other than none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeSpeed(ViewSpeed);

impl EdgeSpeed {
    /// No edge scroll on this axis.
    pub const NONE: Self = Self(ViewSpeed::ZERO);

    /// The speed of a pointer at `at` along one axis, in a view of `extent`.
    /// Zero away from both edges.
    pub fn at(at: Px<View>, extent: Px<View>) -> Self {
        Self(edge_speed(at, extent))
    }

    /// The speed, for a reader.
    pub fn get(self) -> ViewSpeed {
        self.0
    }
}

/// The edge scroll of a held drag: its clock, and the step each frame takes
/// (`KINETIC-007`).
#[derive(Clone, Debug, Default)]
pub struct EdgeScroll {
    last_at: Option<Instant<PageLoad>>,
}

impl EdgeScroll {
    /// One frame of the edge scroll. No speed, or none on either axis, ends
    /// it. The first frame only starts the clock.
    pub fn tick(
        &mut self,
        speed: Option<(EdgeSpeed, EdgeSpeed)>,
        now: Instant<PageLoad>,
    ) -> Option<ScrollStep> {
        let still = (EdgeSpeed::NONE, EdgeSpeed::NONE);
        let Some((sx, sy)) = speed.filter(|&s| s != still) else {
            self.last_at = None;
            return None;
        };
        let last = self.last_at.replace(now)?;
        let elapsed = step_span(now - last);
        Some(ScrollStep {
            x: sx.0.over(elapsed),
            y: sy.0.over(elapsed),
        })
    }

    /// End the edge scroll: the drag ended.
    pub fn stop(&mut self) {
        self.last_at = None;
    }
}

/// What a release leaves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Release {
    /// The pointer never left the slop: a tap at its press point
    /// (`KINETIC-003`).
    Tap { at: Point<Px<View>> },
    /// A pan released with speed: the view keeps moving (`KINETIC-004`).
    Fling,
    /// A pan released at rest, a long press, or nothing pressed.
    Rest,
}

/// One pointer's pan, then the motion its release left.
#[derive(Clone, Debug, Default)]
pub struct Kinetic {
    pressed: Option<Pan>,
    motion: Option<Motion>,
    glide: Option<Glide>,
}

/// A trackpad glide under way: its speed so far and its last event.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Glide {
    speed: Vector<ViewSpeed>,
    last_at: Instant<PageLoad>,
}

#[derive(Clone, Debug)]
struct Pan {
    start: Point<Px<View>>,
    last: Point<Px<View>>,
    panned: bool,
    /// When the pointer went down.
    pressed_at: Instant<PageLoad>,
    /// The press became a long press: it pans nothing and taps nothing.
    held: bool,
    /// Recent positions and their times, for the release speed.
    samples: Vec<(Instant<PageLoad>, Point<Px<View>>)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Motion {
    /// Screen pixels per millisecond, on each axis.
    speed: Vector<ViewSpeed>,
    last_at: Option<Instant<PageLoad>>,
}

impl Kinetic {
    /// A pointer went down. It stops any motion left (`KINETIC-006`).
    pub fn press(&mut self, at: Point<Px<View>>, now: Instant<PageLoad>) {
        self.motion = None;
        self.glide = None;
        self.pressed = Some(Pan {
            start: at,
            last: at,
            panned: false,
            pressed_at: now,
            held: false,
            samples: vec![(now, at)],
        });
    }

    /// Whether the press became a long press by `now`: held inside the
    /// slop past the delay. The answer is its press point, once. The press
    /// then pans nothing, and its release is no tap (`KINETIC-014`).
    pub fn held(&mut self, now: Instant<PageLoad>) -> Option<Point<Px<View>>> {
        let pan = self.pressed.as_mut()?;
        if pan.panned || pan.held || now - pan.pressed_at < LONG_PRESS {
            return None;
        }
        pan.held = true;
        Some(pan.start)
    }

    /// The pointer moved. Inside the slop it moves nothing (`KINETIC-003`).
    /// Past it, the answer is how far the view follows, in screen pixels.
    /// The content moves with the pointer, so it is the pointer's step
    /// reversed.
    pub fn sample(&mut self, at: Point<Px<View>>, now: Instant<PageLoad>) -> Option<ScrollStep> {
        let pan = self.pressed.as_mut()?;
        if pan.held {
            return None;
        }
        if !pan.panned {
            let moved = at - pan.start;
            if moved.length() < TAP_SLOP {
                return None;
            }
            pan.panned = true;
        }
        let step = ScrollStep::dragged(pan.last, at);
        pan.last = at;
        pan.samples.push((now, at));
        pan.samples
            .retain(|(sampled, _)| now - *sampled <= SAMPLE_WINDOW);
        Some(step)
    }

    /// The pointer lifted. A pan released with speed leaves a motion, read
    /// over the last window of samples (`KINETIC-004`).
    pub fn release(&mut self, now: Instant<PageLoad>) -> Release {
        let Some(pan) = self.pressed.take() else {
            return Release::Rest;
        };
        if pan.held {
            return Release::Rest;
        }
        if !pan.panned {
            return Release::Tap { at: pan.start };
        }
        let mut recent = pan
            .samples
            .iter()
            .filter(|(sampled, _)| now - *sampled <= SAMPLE_WINDOW);
        let (Some(first), Some(last)) = (recent.next(), recent.next_back()) else {
            return Release::Rest;
        };
        let span = last.0 - first.0;
        if span <= TimeSpan::<FracMs>::ZERO {
            return Release::Rest;
        }
        let speed = (first.1 - last.1).per(span);
        if speed.magnitude() < STOP_SPEED {
            return Release::Rest;
        }
        self.motion = Some(Motion {
            speed,
            last_at: None,
        });
        Release::Fling
    }

    /// The browser cancelled the pointer: it took the gesture over. The pan
    /// ends with no tap and leaves no motion (`KINETIC-010`).
    pub fn cancel(&mut self) {
        self.pressed = None;
        self.motion = None;
        self.glide = None;
    }

    /// A wheel event, already in screen pixels. The answer is the step the
    /// view takes now, one for one. A notch stops any motion and never starts
    /// one; a glide feeds a speed the motion starts from once the glide
    /// pauses (`KINETIC-002`, `KINETIC-009`). `mode` is the unit the event came
    /// in: a line or a page is a notch.
    pub fn wheel(
        &mut self,
        delta: Vector<Px<Css>>,
        mode: WheelDeltaMode,
        now: Instant<PageLoad>,
    ) -> ScrollStep {
        self.motion = None;
        // The wheel delta is already in screen pixels, a length and no
        // coordinate, so the step takes it one for one.
        let moved = ambre_core::Vector::new(delta.dx.view_length(), delta.dy.view_length());
        let step = ScrollStep {
            x: moved.dx,
            y: moved.dy,
        };
        let notch = delta.dx.abs() >= WHEEL_NOTCH || delta.dy.abs() >= WHEEL_NOTCH;
        if mode.is_step() || notch {
            self.glide = None;
            return step;
        }
        let speed = match self.glide {
            Some(glide) if now - glide.last_at <= WHEEL_GAP => {
                let dt = (now - glide.last_at)
                    .clamp(TimeSpan::<FracMs>::new(1.0), TimeSpan::<FracMs>::new(100.0));
                let b = WHEEL_BLEND;
                moved.per(dt).scaled(b) + glide.speed.scaled(1.0 - b)
            }
            _ => moved.per(TimeSpan::<FracMs>::new(16.0)),
        };
        self.glide = Some(Glide {
            speed,
            last_at: now,
        });
        step
    }

    /// One tick of the motion, once a frame. The answer is how far the view
    /// moves, each tick less than the one before; the first tick only starts
    /// the clock (`KINETIC-005`). The motion stops below the stop speed.
    /// A glide that paused past the gap launches its motion here.
    pub fn tick(&mut self, now: Instant<PageLoad>) -> Option<ScrollStep> {
        if self.motion.is_none() {
            let glide = self.glide?;
            if now - glide.last_at < WHEEL_GAP {
                return Some(ScrollStep::ZERO);
            }
            self.glide = None;
            if glide.speed.magnitude() < WHEEL_START_SPEED {
                return None;
            }
            self.motion = Some(Motion {
                speed: glide.speed,
                last_at: Some(now),
            });
            return Some(ScrollStep::ZERO);
        }
        let motion = self.motion.as_mut()?;
        let Some(last) = motion.last_at.replace(now) else {
            return Some(ScrollStep::ZERO);
        };
        let elapsed = step_span(now - last);
        let step = ScrollStep {
            x: motion.speed.dx.over(elapsed),
            y: motion.speed.dy.over(elapsed),
        };
        let decay = (-(elapsed / DECAY)).exp();
        let decay = decay as f32;
        motion.speed = motion.speed.scaled(decay);
        if motion.speed.magnitude() < STOP_SPEED {
            self.motion = None;
        }
        Some(step)
    }

    /// Stop the motion: the application met an edge, or took an input that
    /// stops it (`KINETIC-006`).
    pub fn stop(&mut self) {
        self.motion = None;
        self.glide = None;
    }

    /// Whether a motion is under way, or a glide may still launch one: the
    /// application keeps ticking while this holds.
    pub fn moving(&self) -> bool {
        self.motion.is_some() || self.glide.is_some()
    }

    /// The speed of the motion under way, in screen pixels per millisecond.
    pub fn speed(&self) -> Option<Vector<ViewSpeed>> {
        self.motion.map(|motion| motion.speed)
    }

    /// Whether a pointer is down.
    pub fn pressed(&self) -> bool {
        self.pressed.is_some()
    }
}

/// The span one tick moves by: never negative, and never past
/// [`MAX_STEP`].
fn step_span(elapsed: TimeSpan<FracMs>) -> TimeSpan<FracMs> {
    elapsed.clamp(TimeSpan::<FracMs>::ZERO, MAX_STEP)
}

/// The speed a drag held near an edge scrolls at, in screen pixels per
/// millisecond, towards the far end for a positive one (`KINETIC-007`).
///
/// `at` is the pointer along one axis, and `extent` the length of the view
/// on it. The speed is zero away from both edges. It grows with how deep
/// the pointer sits in the band or past it, and stops growing further out.
fn edge_speed(at: Px<View>, extent: Px<View>) -> ViewSpeed {
    let far = extent - EDGE_BAND;
    let depth = if at < EDGE_BAND {
        at - EDGE_BAND
    } else if at > far {
        at - far
    } else {
        Px::<View>::ZERO
    };
    depth.clamp(-EDGE_DEPTH, EDGE_DEPTH).per(EDGE_SPAN)
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "kinetic_tests.rs"]
mod tests;
