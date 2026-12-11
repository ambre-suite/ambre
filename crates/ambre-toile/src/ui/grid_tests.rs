use super::*;
use ambre_draw::testing::{DrawOp, RecordingSurface};

#[test]
fn spacing_never_illegible_across_zoom_sweep() {
    // For any zoom, the chosen step keeps the on-screen spacing at or above
    // the minimum legible band.
    let min = f64::from(MIN_SPACING.get());
    let mut z = min / (BASE_GRID.get() * 64.0); // very zoomed out
    while z <= MAX_ZOOM_SWEEP {
        let step = grid_step(
            ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(z),
            GridUnit::BASE,
        );
        let spacing = step.get() * z;
        assert!(
            spacing >= min - 1e-9,
            "zoom {z}: spacing {spacing} below min"
        );
        z *= 1.3;
    }
}

// A zoom range wide enough to exercise several doublings without exceeding
// the camera clamp.
const MAX_ZOOM_SWEEP: f64 = 10.0;

#[test]
fn step_is_power_of_two_multiple_of_base() {
    for z in [0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0] {
        let step = grid_step(
            ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(z),
            GridUnit::BASE,
        );
        let ratio = step / BASE_GRID;
        assert!(ratio >= 1.0 - 1e-9, "step below base at zoom {z}");
        // ratio must be a power of two.
        let log2 = ratio.log2();
        assert!(
            (log2 - log2.round()).abs() < 1e-9,
            "step ratio {ratio} not a power of two at zoom {z}"
        );
    }
}

fn palette() -> Palette {
    ambre_canvas::theme::LIGHT
}

/// The colours of a board on the ground of the light theme.
fn theme_colours() -> GroundColours {
    GroundColours::of(&palette(), crate::message::BoardGround::Theme)
}

fn grid_ops(cam: &ViewportTransform, unit: f64) -> Vec<DrawOp> {
    let mut surface = RecordingSurface::new();
    paint_grid(&mut surface, cam, theme_colours(), Px::<Board>::new(unit));
    surface.ops().to_vec()
}

/// Each grid dot as its screen rectangle.
fn dots(ops: &[DrawOp]) -> Vec<ambre_draw::Rect> {
    ops.iter()
        .filter_map(|o| match o {
            DrawOp::FillRect { rect, color } if *color == palette().grid_dot => Some(*rect),
            _ => None,
        })
        .collect()
}

/// The screen x of each column of grid dots.
fn columns(ops: &[DrawOp]) -> Vec<f64> {
    let all = dots(ops);
    let Some(top) = all.first().map(|d| d.y0) else {
        return Vec::new();
    };
    all.iter()
        .filter(|d| d.y0 == top)
        .map(|d| d.center().x)
        .collect()
}

/// `TOILE-UI-279`: the painted lines sit on the board's own unit, a board
/// on 32 apart from one on 20. A unit no step search can use falls back.
#[test]
fn a_board_paints_its_grid_on_its_own_unit() {
    let cam = ViewportTransform::new(ambre_draw::Size::new(1000.0, 800.0));
    // At 1x a unit of 20 doubles to stay legible; 32 and 50 already are.
    for (unit, step) in [(20.0, 40.0), (32.0, 32.0), (50.0, 50.0)] {
        let typed = GridUnit::of_register(Px::<Board>::new(unit));
        assert_eq!(grid_step(cam.zoom, typed), Px::<Board>::new(step));
        let xs = columns(&grid_ops(&cam, unit));
        assert!(xs.len() > 2, "unit {unit}: {xs:?}");
        for pair in xs.windows(2) {
            assert!((pair[1] - pair[0] - step).abs() < 1e-9, "unit {unit}");
        }
        // World x 0 sits under the screen centre, and it is a line.
        assert!(xs.iter().any(|x| (x - 500.0).abs() < 1e-9));
    }
    for unusable in [0.0, -8.0, f64::NAN, f64::INFINITY] {
        let length = Px::<Board>::new(unusable);
        assert_eq!(GridUnit::new(length), None, "{unusable}");
        assert_eq!(GridUnit::of_register(length), GridUnit::BASE, "{unusable}");
        assert_eq!(
            columns(&grid_ops(&cam, unusable)),
            columns(&grid_ops(&cam, BASE_GRID.get()))
        );
    }
}

/// A grid unit from a peer register is finite and positive, or refused.
/// The step search then always ends, from the smallest positive unit too.
#[test]
fn a_grid_unit_is_finite_and_positive() {
    for refused in [0.0, -0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert_eq!(GridUnit::new(Px::<Board>::new(refused)), None, "{refused}");
    }
    let tiny = GridUnit::new(Px::<Board>::new(f64::MIN_POSITIVE)).map(GridUnit::get);
    assert_eq!(tiny, Some(Px::<Board>::new(f64::MIN_POSITIVE)));
    let zoom = ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(1.0);
    let step = grid_step(
        zoom,
        GridUnit::of_register(Px::<Board>::new(f64::MIN_POSITIVE)),
    );
    assert!(step.get() >= f64::from(MIN_SPACING.get()));
}

/// `TOILE-UI-280`: a grid dot keeps its screen size at every zoom, and
/// the paint pushes no transform that could scale it.
#[test]
fn a_grid_dot_keeps_its_size_at_every_zoom() {
    for zoom in [0.1, 0.5, 1.0, 3.0, 10.0] {
        let mut cam = ViewportTransform::new(ambre_draw::Size::new(1000.0, 800.0));
        cam.zoom = ambre_core::Scale::<ambre_core::Board, ambre_core::View>::positive(zoom);
        let ops = grid_ops(&cam, BASE_GRID.get());
        assert!(
            !ops.iter()
                .any(|op| matches!(op, DrawOp::PushTransform { .. })),
            "zoom {zoom}: a scaled dot"
        );
        let all = dots(&ops);
        assert!(!all.is_empty(), "zoom {zoom} paints dots");
        for dot in all {
            assert_eq!(
                (dot.width(), dot.height()),
                (DOT.get(), DOT.get()),
                "zoom {zoom}"
            );
        }
    }
}

/// `TOILE-UI-424`: the default grid is dots at the crossings, in the dot
/// colour, on the warm ground: no line is drawn. Between two crossings the
/// ground shows, so the grid stays discreet.
#[test]
fn the_default_grid_is_dots_at_the_crossings_on_the_ground() {
    let cam = ViewportTransform::new(ambre_draw::Size::new(1000.0, 800.0));
    let ops = grid_ops(&cam, BASE_GRID.get());
    assert!(
        !ops.iter().any(|op| matches!(op, DrawOp::StrokeLine { .. })),
        "a dot grid draws no line"
    );
    let step = grid_step(cam.zoom, GridUnit::BASE).get();
    let xs = columns(&ops);
    let rows = dots(&ops).len() / xs.len();
    assert_eq!(dots(&ops).len(), xs.len() * rows, "one dot per crossing");
    for pair in xs.windows(2) {
        assert!((pair[1] - pair[0] - step).abs() < 1e-9);
    }
    for theme in [ambre_canvas::Theme::Light, ambre_canvas::Theme::Dark] {
        let p = theme.palette();
        assert_ne!(p.grid_dot, p.ground, "{theme:?}: a dot reads on the ground");
        assert_eq!(
            p.ground,
            theme.chrome_palette().surface_2,
            "{theme:?}: the board lies on the sunken ground of the chrome"
        );
    }
}

/// `TOILE-UI-045`: the background is the first thing painted, and it fills
/// the whole canvas, with or without the grid.
#[test]
fn the_background_fills_the_canvas_first() {
    let cam = ViewportTransform::new(ambre_draw::Size::new(640.0, 480.0));
    let mut bare = RecordingSurface::new();
    paint_background(&mut bare, &cam, theme_colours());
    for ops in [grid_ops(&cam, BASE_GRID.get()), bare.ops().to_vec()] {
        match ops.first() {
            Some(DrawOp::FillRect { rect, color }) => {
                assert_eq!(*rect, ambre_draw::Rect::new(0.0, 0.0, 640.0, 480.0));
                assert_eq!(*color, palette().ground);
            }
            other => panic!("the background comes first: {other:?}"),
        }
    }
}

/// The rule the owner replaced. A gesture lands on the step the grid draws, and on
/// none while the board lands free or this user hides the grid.
#[test]
fn the_snap_step_is_the_drawn_step() {
    use crate::message::GridSnap;
    let unit = Px::<Board>::new(32.0);
    for z in [0.1, 0.5, 1.0, 3.0, 10.0] {
        let zoom = ambre_core::Scale::<Board, ambre_core::View>::positive(z);
        let drawn = grid_step(zoom, GridUnit::of_register(unit));
        let on = UserSnap::On;
        assert_eq!(
            snap_step(GridSnap::Snapped, GridShown::Shown, on, zoom, unit),
            Some(drawn)
        );
        assert_eq!(
            snap_step(GridSnap::Free, GridShown::Shown, on, zoom, unit),
            None
        );
        assert_eq!(
            snap_step(GridSnap::Snapped, GridShown::Hidden, on, zoom, unit),
            None
        );
    }
}

/// `TOILE-UI-434`: a user who turns the snap off lands free on a board
/// that snaps. Turned back on, the gesture lands on the drawn step.
#[test]
fn a_user_snap_off_holds_back_the_snap_of_the_board() {
    use crate::message::GridSnap;
    let unit = Px::<Board>::new(32.0);
    let zoom = ambre_core::Scale::<Board, ambre_core::View>::positive(1.0);
    let off = UserSnap::On.toggled();
    assert_eq!(off, UserSnap::Off);
    assert_eq!(
        snap_step(GridSnap::Snapped, GridShown::Shown, off, zoom, unit),
        None
    );
    assert_eq!(
        snap_step(
            GridSnap::Snapped,
            GridShown::Shown,
            off.toggled(),
            zoom,
            unit
        ),
        Some(grid_step(zoom, GridUnit::of_register(unit)))
    );
}

/// `TOILE-UI-425`, `TOILE-UI-426`: a moved corner lands on a crossing. A
/// resized box keeps one step, and a nudge reaches the next line.
#[test]
fn a_snapped_geometry_sits_on_the_step() {
    let step = Px::<Board>::new(20.0);
    let moved = snap_delta(Point::new(3.0, 7.0), Vec2::new(25.0, -18.0), step);
    assert_eq!(Point::new(3.0, 7.0) + moved, Point::new(20.0, -20.0));
    assert_eq!(
        snap_rect(Rect::new(3.0, 7.0, 52.0, 9.0), step),
        Rect::new(0.0, 0.0, 60.0, 20.0)
    );
    assert_eq!(
        snap_rect(Rect::new(3.0, 7.0, -2.0, 9.0), step),
        Rect::new(0.0, 0.0, -20.0, 20.0)
    );
    let at = |p: Point, d: Vec2| p + nudge_on_grid(p, d, step);
    assert_eq!(
        at(Point::new(20.0, 40.0), Vec2::new(1.0, 0.0)),
        Point::new(40.0, 40.0)
    );
    assert_eq!(
        at(Point::new(20.0, 40.0), Vec2::new(0.0, -1.0)),
        Point::new(20.0, 20.0)
    );
    assert_eq!(
        at(Point::new(23.0, 5.0), Vec2::new(-1.0, 0.0)),
        Point::new(20.0, 5.0)
    );
    assert_eq!(
        at(Point::new(23.0, 5.0), Vec2::new(0.0, 1.0)),
        Point::new(23.0, 20.0)
    );
}

/// `TOILE-UI-430`: the ground of the theme follows the theme. A tint
/// draws as it is in both, and its dots take a shade off it by its
/// luminance.
#[test]
fn a_tint_draws_alike_in_both_themes_with_dots_off_it() {
    use crate::message::BoardGround;
    use ambre_canvas::theme::{DARK, LIGHT};
    for p in [&LIGHT, &DARK] {
        let theme = GroundColours::of(p, BoardGround::Theme);
        assert_eq!((theme.ground, theme.dot), (p.ground, p.grid_dot));
    }
    let luma = |c: ambre_draw::Color| {
        let [r, g, b, _] = c.to_rgba8().to_u8_array();
        u32::from(r) + u32::from(g) + u32::from(b)
    };
    let white = GroundColours::of(&LIGHT, BoardGround::Tint(WHITE));
    assert_eq!(white, GroundColours::of(&DARK, BoardGround::Tint(WHITE)));
    assert_eq!(ambre_draw::list::rgba_of(white.ground), WHITE);
    assert!(
        luma(white.dot) < luma(white.ground),
        "a light tint takes darker dots"
    );
    let night = GroundColours::of(&LIGHT, BoardGround::Tint(INK));
    assert!(
        luma(night.dot) > luma(night.ground),
        "a dark tint takes lighter dots"
    );
}

/// `TOILE-UI-421`: snapping moves a world point to the nearest multiple of
/// the grid step on each axis.
#[test]
fn snap_quantizes_to_step() {
    let s = snap_world(Point::new(23.0, -31.0), Px::<Board>::new(20.0));
    assert_eq!(s, Point::new(20.0, -40.0));
    // Past the half step, the point goes up: rounding down would answer 20.
    let up = snap_world(Point::new(31.0, 9.0), Px::<Board>::new(20.0));
    assert_eq!(up, Point::new(40.0, 0.0));
}
