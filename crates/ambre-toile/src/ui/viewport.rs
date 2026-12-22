// ambre-toile/src/ui/viewport.rs
// ============================================================================
// ViewportTransform: the render thread's world <-> screen camera (toile-viewport).
//
// Deliberately a distinct type from `crate::message::Viewport` (the Logic
// culling input). They carry identical fields, but this one is the GPU transform.
// It is updated locally and immediately on every pan / zoom for a jank-free
// gesture (toile-viewport). The UI forwards each change to Logic as `SetViewport`,
// but never waits on it to paint. Pure geometry -- host-unit-tested, no
// `cfg(wasm32)`.
// ============================================================================

use crate::message::Viewport;
/// Minimum / maximum zoom: the bounds the culling type clamps to
/// (`TOILE-UI-281`), so the camera and the Logic thread share one range.
pub use crate::message::{MAX_ZOOM, MIN_ZOOM, ZOOM_RANGE};
use ambre_core::{Board, Px, Scale, Vector, View};
use ambre_draw::kinetic::ScrollStep;
use ambre_draw::{Affine, Point, Rect, Size, Vec2};

/// Fractional breathing room left around the fitted content on a Fit /
/// Zoom-to-selection. The content occupies `1 / (1 + FIT_PAD)` of each
/// axis, so it never touches the viewport edge.
pub const FIT_PAD: f64 = 0.08;

/// The zoom a board opens at (`TOILE-UI-431`).
const OPEN_ZOOM: f64 = 0.75;
/// Where the origin of the board lands on a canvas at open, in CSS pixels
/// from its top-left corner (`TOILE-UI-431`).
const OPEN_INSET: Vec2 = Vec2::new(60.0, 50.0);
/// The same place on a canvas narrower than 600 pixels: the mockup
/// scrolls a phone board 40 pixels past its left edge.
const OPEN_INSET_COMPACT: Vec2 = Vec2::new(-40.0, 40.0);

/// The world <-> screen camera. `center` is the world point under the screen
/// center; `zoom` is world-units-per... no: screen = (world - center) * zoom +
/// size/2, so `zoom` is screen-pixels per world-unit. `size` is logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewportTransform {
    pub center: Point,
    pub zoom: Scale<Board, View>,
    pub size: Size,
}

impl Default for ViewportTransform {
    fn default() -> Self {
        Self {
            center: Point::ZERO,
            zoom: Scale::<Board, View>::ONE,
            size: Size::new(1280.0, 800.0),
        }
    }
}

impl ViewportTransform {
    /// Build from a logical canvas size, centered on the world origin at 1x.
    pub fn new(size: Size) -> Self {
        Self {
            center: Point::ZERO,
            zoom: Scale::<Board, View>::ONE,
            size: at_least_one(size),
        }
    }

    /// The camera a board opens on (`TOILE-UI-431`). It shows the board at
    /// 75 %, its origin near the top-left corner of the canvas, as the mockup
    /// draws it. A canvas narrower than 600 pixels takes the inset of a
    /// phone, which brings the origin 40 pixels past the left edge.
    pub fn opening(size: Size) -> Self {
        let size = at_least_one(size);
        let zoom = Scale::<Board, View>::positive(OPEN_ZOOM);
        // Under 600 pixels, the breakpoint of the adaptive layout, a canvas
        // takes the inset of a phone.
        let inset = if size.width < 600.0 {
            OPEN_INSET_COMPACT
        } else {
            OPEN_INSET
        };
        let z = zoom.get();
        Self {
            center: Point::new(
                (size.width / 2.0 - inset.x) / z,
                (size.height / 2.0 - inset.y) / z,
            ),
            zoom,
            size,
        }
    }

    /// The affine mapping a world point to a screen (logical-pixel) point:
    /// `screen = translate(size/2) * scale(zoom) * translate(-center)` applied to
    /// the world point (rightmost factor runs first, kurbo convention).
    pub fn world_to_screen(&self) -> Affine {
        let half = Vec2::new(self.size.width / 2.0, self.size.height / 2.0);
        Affine::translate(half)
            * Affine::scale(self.zoom.get())
            * Affine::translate(-self.center.to_vec2())
    }

    /// The board length that `screen` pixels cover at this zoom.
    #[must_use]
    pub fn to_board(&self, screen: Px<View>) -> Px<Board> {
        screen / self.zoom
    }

    /// The screen length that the board length `board` covers at `zoom`, in
    /// the `f64` of the drawing surface, so a padding keeps its precision.
    #[must_use]
    pub fn to_surface(
        board: Px<Board>,
        zoom: Scale<Board, View>,
    ) -> ambre_core::Px<ambre_core::Surface> {
        board.zoomed_on_surface(zoom)
    }

    /// The inverse mapping (screen -> world). Always invertible: `zoom > 0`.
    pub fn screen_to_world(&self) -> Affine {
        self.world_to_screen().inverse()
    }

    /// Clamp a zoom request to the supported range, through the one engine
    /// (`UI-THREAD-012`, `ZOOM-002`).
    fn clamp_zoom(z: f64) -> Scale<Board, View> {
        ZOOM_RANGE.clamp(Scale::<Board, View>::positive(z))
    }

    /// The camera's zoom, read through the one engine (`UI-THREAD-012`).
    #[must_use]
    pub fn zoom_engine(&self) -> ambre_core::Zoom<Board> {
        ambre_core::Zoom::at(ZOOM_RANGE, self.zoom)
    }

    /// Step the zoom along the one ladder, or back to one, about the
    /// viewport center (`ZOOM-004`, `ZOOM-005`). The world point under the
    /// screen center stays there.
    pub fn step_zoom(&mut self, step: ambre_core::ZoomStep) {
        let next = self.zoom_engine().step(step).factor();
        self.zoom_by_center(next.get() / self.zoom.get());
    }

    /// Zoom by `factor` about a screen anchor (typically the cursor), keeping the
    /// world point currently under the anchor fixed on screen. A factor > 1
    /// zooms in. The zoom is clamped; at a clamp boundary the anchor still holds
    /// (the recomputed center uses the clamped zoom).
    pub fn zoom_about(&mut self, screen_anchor: Point, factor: f64) {
        let asked = Scale::<Board, View>::positive(self.zoom.get() * factor);
        self.zoom_to_about(screen_anchor, asked);
    }

    /// Zoom to `asked` about a screen anchor through the one engine
    /// (`UI-THREAD-012`, `ZOOM-003`). The engine clamps the factor and
    /// solves each axis so the board point under the anchor stays there.
    pub fn zoom_to_about(&mut self, screen_anchor: Point, asked: Scale<Board, View>) {
        let engine = self.zoom_engine();
        let axis = |center: f64, half: f64, at: f64| {
            // The board coordinate at the view's left or top edge.
            let origin = Px::<Board>::new(center) - Px::<View>::new(half as f32) / self.zoom;
            let moved = engine.about(asked, origin, Px::<View>::new(at as f32));
            let zoom = moved.zoom.factor();
            (moved.origin + Px::<View>::new(half as f32) / zoom, zoom)
        };
        let (x, zoom) = axis(self.center.x, self.size.width / 2.0, screen_anchor.x);
        let (y, _) = axis(self.center.y, self.size.height / 2.0, screen_anchor.y);
        self.zoom = zoom;
        self.center = Point::new(x.get(), y.get());
    }

    /// Zoom by `factor` about the viewport center: the zoom-in / zoom-out button
    /// affordance. Unlike `zoom_about` this keeps the world point under the
    /// screen center fixed, so the board scales in place. Clamped.
    pub fn zoom_by_center(&mut self, factor: f64) {
        let center_screen = Point::new(self.size.width / 2.0, self.size.height / 2.0);
        self.zoom_about(center_screen, factor);
    }

    /// Fit `world` into the viewport with `pad_frac` breathing room on each axis,
    /// centering the camera on the rect (Fit / Zoom-to-selection). A zero-area or
    /// non-finite rect is a no-op (nothing to frame). The fit zoom is clamped to
    /// the supported range, so a tiny rect does not blow past `MAX_ZOOM`.
    /// `pad_frac` grows the target extent so the content occupies `1 / (1 +
    /// pad_frac)` of the axis.
    pub fn fit_bounds(&mut self, world: Rect, pad_frac: f64) {
        self.fit_bounds_clear_of(world, pad_frac, kurbo::Insets::ZERO);
    }

    /// [`fit_bounds`](Self::fit_bounds) into the part of the canvas that
    /// `clear` leaves uncovered (`ZOOM-011`).
    pub fn fit_bounds_clear_of(&mut self, world: Rect, pad_frac: f64, clear: kurbo::Insets) {
        if let Some((center, zoom)) = self.fit_target_clear_of(world, pad_frac, clear) {
            self.center = center;
            self.zoom = zoom;
        }
    }

    /// The `(center, zoom)` a [`fit_bounds`](Self::fit_bounds) would settle on,
    /// without mutating the camera: the pure fit solver. `None` for a zero-area
    /// or non-finite rect (nothing to frame). Shared by the instant Fit and by
    /// the presentation camera glide, which lerps toward this target.
    pub fn fit_target(&self, world: Rect, pad_frac: f64) -> Option<(Point, Scale<Board, View>)> {
        self.fit_target_clear_of(world, pad_frac, kurbo::Insets::ZERO)
    }

    /// The fit of [`fit_target`](Self::fit_target) into the part of the canvas
    /// that `clear` leaves uncovered (`ZOOM-011`). The camera is offset so the
    /// box is centred on that part, not on the canvas. A clearance that leaves
    /// no room on an axis is dropped, and the fit takes the whole canvas.
    pub fn fit_target_clear_of(
        &self,
        world: Rect,
        pad_frac: f64,
        clear: kurbo::Insets,
    ) -> Option<(Point, Scale<Board, View>)> {
        let canvas = Rect::from_origin_size(Point::ZERO, self.size);
        let inset = canvas - clear;
        let room = if inset.width() > 0.0 && inset.height() > 0.0 {
            inset
        } else {
            canvas
        };
        let pad = 1.0 + pad_frac.max(0.0);
        let content = Vector::new(
            Px::<Board>::new(world.width() * pad),
            Px::<Board>::new(world.height() * pad),
        );
        let view = Vector::new(
            Px::<View>::new(room.width() as f32),
            Px::<View>::new(room.height() as f32),
        );
        // An empty or non-finite box frames nothing (`ZOOM-009`).
        let zoom = self.zoom_engine().framing(content, view)?.factor();
        // The camera centre is the board point under the canvas centre. It
        // sits off the box centre by the room's offset from that centre.
        let off = room.center() - canvas.center();
        let center = world.center() - off / zoom.get();
        Some((center, zoom))
    }

    /// Interpolate the camera from `from` toward a target center + zoom at phase
    /// `t` (already eased), keeping the current `size` (the presentation glide of
    /// `toile-presentation`). `t = 0` reproduces `from`, `t = 1` lands exactly on the
    /// target.
    /// Pure -- host-tested; the caller assigns the result to `self`.
    pub fn glide(
        from: ViewportTransform,
        to_center: Point,
        to_zoom: Scale<Board, View>,
        t: ambre_core::Bounded<crate::logic::animate::Phase>,
    ) -> ViewportTransform {
        let t = t.get();
        ViewportTransform {
            center: Point::new(
                from.center.x + (to_center.x - from.center.x) * t,
                from.center.y + (to_center.y - from.center.y) * t,
            ),
            zoom: Scale::<Board, View>::positive(
                from.zoom.get() + (to_zoom.get() - from.zoom.get()) * t,
            ),
            size: from.size,
        }
    }

    /// Move the view by a step of the shared model, in screen pixels. The world
    /// center follows the step, scaled down by the current zoom, so a drag
    /// moves the content under the cursor by the drag. Only the model builds a
    /// step, so a distance the board computed itself does not move the camera
    /// (`KINETIC-001`).
    pub fn pan_by_screen(&mut self, step: ScrollStep) {
        let (dx, dy) = (self.to_board(step.x()), self.to_board(step.y()));
        self.center += Vec2::new(dx.get(), dy.get());
    }

    /// Set the logical canvas size (on resize). Keeps center and zoom.
    pub fn set_size(&mut self, size: Size) {
        self.size = at_least_one(size);
    }

    /// The world rectangle this camera shows.
    pub fn visible_world(&self) -> Rect {
        let half_w = self.size.width / (2.0 * self.zoom.get());
        let half_h = self.size.height / (2.0 * self.zoom.get());
        Rect::new(
            self.center.x - half_w,
            self.center.y - half_h,
            self.center.x + half_w,
            self.center.y + half_h,
        )
    }

    /// A culling viewport covering what this camera shows and what the camera
    /// `(to_center, to_zoom)` will (`TOILE-UI-085`).
    ///
    /// A slide transition glides between the two, and the culled set is asked
    /// for once per frame. Asking at the moving camera drops an element the
    /// glide leaves behind, which stops its fade-out halfway. The union keeps
    /// every element of both slides in the set for the whole transition, and
    /// adds nothing that is off both screens.
    pub fn covering_viewport(&self, to_center: Point, to_zoom: Scale<Board, View>) -> Viewport {
        let to = ViewportTransform {
            center: to_center,
            zoom: to_zoom,
            size: self.size,
        };
        let union = self.visible_world().union(to.visible_world());
        let zoom_x = self.size.width / union.width().max(f64::EPSILON);
        let zoom_y = self.size.height / union.height().max(f64::EPSILON);
        Viewport {
            center: union.center(),
            zoom: Self::clamp_zoom(zoom_x.min(zoom_y)),
            size: self.size,
        }
    }

    /// The Logic-side viewport whose culled set holds the whole of `world`,
    /// at this camera's size. The slide grid asks for it, since it paints
    /// every slide at once (`TOILE-UI-478`).
    pub fn covering(&self, world: Rect) -> Viewport {
        let zoom_x = self.size.width / world.width().max(f64::EPSILON);
        let zoom_y = self.size.height / world.height().max(f64::EPSILON);
        Viewport {
            center: world.center(),
            zoom: Self::clamp_zoom(zoom_x.min(zoom_y)),
            size: self.size,
        }
    }

    /// Project to the Logic-side `Viewport` for a `SetViewport` forward (the
    /// culling input). Identical fields, a distinct type by design.
    pub fn to_bus_viewport(&self) -> Viewport {
        Viewport {
            center: self.center,
            zoom: self.zoom,
            size: self.size,
        }
    }
}

/// A viewport `size` with each edge held to at least one pixel, so the camera
/// never divides by an empty box.
fn at_least_one(size: Size) -> Size {
    Size::new(size.width.max(1.0), size.height.max(1.0))
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "viewport_tests.rs"]
mod tests;
