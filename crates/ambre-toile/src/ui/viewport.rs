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

#[cfg(test)]
mod tests {
    use super::*;

    fn approx(a: Point, b: Point) -> bool {
        (a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6
    }

    #[test]
    fn round_trip_is_identity() {
        let vt = ViewportTransform {
            center: Point::new(120.0, -45.0),
            zoom: ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(2.5),
            size: Size::new(1000.0, 600.0),
        };
        let w2s = vt.world_to_screen();
        let s2w = vt.screen_to_world();
        for p in [
            Point::new(0.0, 0.0),
            Point::new(300.0, 200.0),
            Point::new(-50.0, 999.0),
        ] {
            let back = s2w * (w2s * p);
            assert!(approx(back, p), "round-trip failed for {p:?} -> {back:?}");
        }
    }

    #[test]
    fn center_maps_to_screen_center() {
        let vt = ViewportTransform {
            center: Point::new(10.0, 20.0),
            zoom: ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(3.0),
            size: Size::new(800.0, 400.0),
        };
        let s = vt.world_to_screen() * vt.center;
        assert!(approx(s, Point::new(400.0, 200.0)));
    }

    #[test]
    fn zoom_about_keeps_anchor_world_point_fixed() {
        let mut vt = ViewportTransform::new(Size::new(1200.0, 800.0));
        let anchor = Point::new(300.0, 250.0);
        let world_before = vt.screen_to_world() * anchor;
        vt.zoom_about(anchor, 1.8);
        let world_after = vt.screen_to_world() * anchor;
        assert!(
            approx(world_before, world_after),
            "anchor world point moved: {world_before:?} -> {world_after:?}"
        );
        assert!((vt.zoom.get() - 1.8).abs() < 1e-9);
    }

    #[test]
    fn zoom_clamps_to_range() {
        let mut vt = ViewportTransform::new(Size::new(1000.0, 1000.0));
        for _ in 0..100 {
            vt.zoom_about(Point::new(500.0, 500.0), 2.0);
        }
        assert!((vt.zoom.get() - MAX_ZOOM.get()).abs() < 1e-9);
        for _ in 0..200 {
            vt.zoom_about(Point::new(500.0, 500.0), 0.5);
        }
        assert!((vt.zoom.get() - MIN_ZOOM.get()).abs() < 1e-9);
    }

    #[test]
    fn zoom_by_center_keeps_center_world_point_fixed() {
        let mut vt = ViewportTransform::new(Size::new(1000.0, 800.0));
        vt.center = Point::new(42.0, -13.0);
        let center_before = vt.center;
        vt.step_zoom(ambre_core::ZoomStep::In);
        // The world point under the screen center is the camera center itself; it
        // must not move when zooming about the center.
        assert!(approx(vt.center, center_before));
        assert!(
            (vt.zoom.get() - 1.25).abs() < 1e-9,
            "the next stop of the ladder"
        );
    }

    #[test]
    fn reset_zoom_returns_to_100_percent() {
        let mut vt = ViewportTransform::new(Size::new(1000.0, 800.0));
        vt.zoom = ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(4.7);
        vt.center = Point::new(10.0, 20.0);
        vt.step_zoom(ambre_core::ZoomStep::Reset);
        assert!((vt.zoom.get() - 1.0).abs() < 1e-9);
        // Center is preserved (the chip resets scale, not position).
        assert!(approx(vt.center, Point::new(10.0, 20.0)));
    }

    #[test]
    fn fit_bounds_centers_and_scales_with_padding() {
        let mut vt = ViewportTransform::new(Size::new(1000.0, 800.0));
        // A 200x100 world rect centered at (150, 60).
        let world = Rect::new(50.0, 10.0, 250.0, 110.0);
        vt.fit_bounds(world, FIT_PAD);
        assert!(approx(vt.center, world.center()));
        // Fit is the tighter axis: height (800 / (100 * 1.08)) vs width
        // (1000 / (200 * 1.08)); the min governs.
        let pad = 1.0 + FIT_PAD;
        let expected = (1000.0 / (200.0 * pad)).min(800.0 / (100.0 * pad));
        assert!((vt.zoom.get() - expected).abs() < 1e-9);
        // The padded content fits inside the viewport on both axes.
        assert!(world.width() * vt.zoom.get() <= vt.size.width + 1e-6);
        assert!(world.height() * vt.zoom.get() <= vt.size.height + 1e-6);
    }

    #[test]
    fn fit_bounds_clamps_tiny_rect_to_max_zoom() {
        let mut vt = ViewportTransform::new(Size::new(1000.0, 800.0));
        // A sub-pixel rect would demand an enormous zoom; it must clamp.
        vt.fit_bounds(Rect::new(0.0, 0.0, 0.001, 0.001), FIT_PAD);
        assert!((vt.zoom.get() - MAX_ZOOM.get()).abs() < 1e-9);
    }

    #[test]
    fn fit_bounds_ignores_empty_rect() {
        let mut vt = ViewportTransform::new(Size::new(1000.0, 800.0));
        let before = vt;
        vt.fit_bounds(Rect::new(5.0, 5.0, 5.0, 5.0), FIT_PAD); // zero area
        assert_eq!(vt, before);
    }

    #[test]
    fn fit_target_matches_fit_bounds() {
        let vt = ViewportTransform::new(Size::new(1000.0, 800.0));
        let world = Rect::new(50.0, 10.0, 250.0, 110.0);
        let (center, zoom) = vt.fit_target(world, FIT_PAD).unwrap();
        // The pure solver returns exactly what the in-place fit settles on.
        let mut moved = vt;
        moved.fit_bounds(world, FIT_PAD);
        assert!(approx(center, moved.center));
        assert!((zoom.get() - moved.zoom.get()).abs() < 1e-9);
        // A zero-area rect yields no target.
        assert!(
            vt.fit_target(Rect::new(5.0, 5.0, 5.0, 5.0), FIT_PAD)
                .is_none()
        );
    }

    #[test]
    fn glide_interpolates_center_and_zoom() {
        let from = ViewportTransform {
            center: Point::new(0.0, 0.0),
            zoom: ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(1.0),
            size: Size::new(1000.0, 800.0),
        };
        let to_center = Point::new(100.0, 200.0);
        let to_zoom = ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(3.0);
        // t = 0 reproduces the source exactly.
        use crate::logic::animate::{Phase, Tween};
        use ambre_core::Bounded;
        let g0 = ViewportTransform::glide(from, to_center, to_zoom, Bounded::<Phase>::MIN);
        assert!(approx(g0.center, from.center));
        assert!((g0.zoom.get() - from.zoom.get()).abs() < 1e-9);
        // t = 1 lands exactly on the target.
        let g1 = ViewportTransform::glide(from, to_center, to_zoom, Bounded::<Phase>::MAX);
        assert!(approx(g1.center, to_center));
        assert!((g1.zoom.get() - to_zoom.get()).abs() < 1e-9);
        // Midpoint is the linear halfway (easing is applied by the caller).
        let gm = ViewportTransform::glide(from, to_center, to_zoom, Bounded::<Phase>::clamped(0.5));
        assert!(approx(gm.center, Point::new(50.0, 100.0)));
        assert!((gm.zoom.get() - 2.0).abs() < 1e-9);
        // Size is carried through unchanged.
        assert_eq!(gm.size, from.size);
    }

    #[test]
    fn pan_moves_content_with_the_drag() {
        let mut vt = ViewportTransform::new(Size::new(1000.0, 1000.0));
        vt.zoom = ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(2.0);
        let world_pt = Point::new(50.0, 50.0);
        let screen_before = vt.world_to_screen() * world_pt;
        vt.pan_by_screen(ScrollStep::dragged(
            ambre_core::Point::new(
                ambre_core::Px::<ambre_core::View>::ZERO,
                ambre_core::Px::<ambre_core::View>::ZERO,
            ),
            ambre_core::Point::new(
                ambre_core::Px::<ambre_core::View>::new(30.0),
                ambre_core::Px::<ambre_core::View>::new(-20.0),
            ),
        ));
        let screen_after = vt.world_to_screen() * world_pt;
        // A pan of (30, -20) screen px moves every painted world point by the
        // same screen delta.
        assert!((screen_after.x - screen_before.x - 30.0).abs() < 1e-6);
        assert!((screen_after.y - screen_before.y + 20.0).abs() < 1e-6);
    }

    /// `TOILE-UI-285`: a zoom past a stop leaves the zoom at the stop, and the
    /// world point under the anchor stays under it, at both stops.
    #[test]
    fn a_zoom_at_a_stop_holds_its_anchor() {
        for (zoom, factor) in [(MAX_ZOOM, 4.0), (MIN_ZOOM, 0.25)] {
            let mut vt = ViewportTransform::new(Size::new(1000.0, 800.0));
            vt.zoom = zoom;
            vt.center = Point::new(120.0, -40.0);
            let anchor = Point::new(810.0, 95.0);
            let under = vt.screen_to_world() * anchor;
            vt.zoom_about(anchor, factor);
            assert_eq!(vt.zoom, zoom, "the stop refuses the change");
            assert!(
                approx(vt.world_to_screen() * under, anchor),
                "zoom {zoom:?}"
            );
        }
    }

    /// `TOILE-UI-291`: a fit over an extent that is not finite leaves the
    /// camera as it was, as a zero-area fit does.
    #[test]
    fn a_fit_over_an_extent_that_is_not_finite_is_refused() {
        let mut vt = ViewportTransform::new(Size::new(1000.0, 800.0));
        vt.center = Point::new(3.0, 4.0);
        let before = vt;
        for world in [
            Rect::new(0.0, 0.0, f64::INFINITY, 10.0),
            Rect::new(f64::NEG_INFINITY, 0.0, 10.0, 10.0),
            Rect::new(0.0, 0.0, 10.0, f64::NAN),
            Rect::new(f64::NAN, f64::NAN, f64::NAN, f64::NAN),
        ] {
            assert_eq!(vt.fit_target(world, FIT_PAD), None, "{world:?}");
            vt.fit_bounds(world, FIT_PAD);
            assert_eq!(vt, before, "{world:?}");
        }
    }

    /// The room a fit frames into: the canvas less the strips `clear` covers.
    #[cfg(not(target_arch = "wasm32"))]
    fn room(size: Size, clear: kurbo::Insets) -> Rect {
        Rect::from_origin_size(Point::ZERO, size) - clear
    }

    #[cfg(not(target_arch = "wasm32"))]
    proptest::proptest! {
        /// A fit lands the whole box inside the uncovered part of the canvas,
        /// centred on it (`ZOOM-011`). That holds for any box, any measured
        /// clearance, and any canvas it leaves room in. When the clamp binds
        /// the box is not fitted, and then its centre alone is held at the
        /// centre of that part.
        #[test]
        fn a_fit_lands_clear_of_the_floating_surfaces(
            x in -1.0e5..1.0e5f64,
            y in -1.0e5..1.0e5f64,
            w in 1.0e-3..1.0e5f64,
            h in 1.0e-3..1.0e5f64,
            cw in 200.0..4000.0f64,
            ch in 200.0..3000.0f64,
            left in 0.0..150.0f64,
            top in 0.0..150.0f64,
        ) {
            let mut vt = ViewportTransform::new(Size::new(cw, ch));
            let world = Rect::new(x, y, x + w, y + h);
            let clear = kurbo::Insets { x0: left, y0: top, x1: 0.0, y1: 0.0 };
            vt.fit_bounds_clear_of(world, FIT_PAD, clear);
            let on_screen = vt.world_to_screen().transform_rect_bbox(world);
            let room = room(vt.size, clear);
            let tol = 1e-6 * (1.0 + on_screen.width().max(on_screen.height()));
            proptest::prop_assert!((on_screen.center() - room.center()).hypot() < 1e-3 + tol);
            let clamped = vt.zoom == MIN_ZOOM || vt.zoom == MAX_ZOOM;
            if !clamped {
                proptest::prop_assert!(on_screen.x0 >= room.x0 - tol && on_screen.x1 <= room.x1 + tol);
                proptest::prop_assert!(on_screen.y0 >= room.y0 - tol && on_screen.y1 <= room.y1 + tol);
            }
        }
    }

    #[test]
    fn a_canvas_too_small_for_the_clearance_frames_on_the_whole_of_it() {
        let mut vt = ViewportTransform::new(Size::new(60.0, 50.0));
        let world = Rect::new(0.0, 0.0, 10.0, 10.0);
        let clear = kurbo::Insets {
            x0: 78.0,
            y0: 87.0,
            x1: 0.0,
            y1: 0.0,
        };
        vt.fit_bounds_clear_of(world, FIT_PAD, clear);
        // No room is left once the strips are taken, so the box is centred on
        // the canvas, as a fit without clearance would place it.
        assert!(approx(vt.center, world.center()));
    }

    /// `TOILE-UI-431`, `TOILE-UI-432`: a board opens at 75 %. Its origin
    /// lies 60 by 50 pixels from the corner of a wide canvas, and -40 by 40
    /// on a narrow one.
    #[test]
    fn a_board_opens_at_75_percent_with_its_origin_near_the_corner() {
        for (size, at) in [
            (Size::new(1000.0, 600.0), Point::new(60.0, 50.0)),
            (Size::new(370.0, 600.0), Point::new(-40.0, 40.0)),
        ] {
            let cam = ViewportTransform::opening(size);
            assert!((cam.zoom.get() - 0.75).abs() < 1e-12);
            assert_eq!(cam.size, size, "TOILE-UI-432: the canvas stays");
            let origin = cam.world_to_screen() * Point::ZERO;
            assert!((origin - at).hypot() < 1e-9, "{size:?}: {origin:?}");
            let corner = cam.world_to_screen() * Point::new(240.0, 120.0);
            assert!((corner - (at + Vec2::new(180.0, 90.0))).hypot() < 1e-9);
        }
    }
}
