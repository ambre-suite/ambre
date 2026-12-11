// ambre-toile/src/ui/grid.rs
// ============================================================================
// Adaptive magnetic grid (toile-viewport). The grid step is chosen so the
// on-screen spacing stays in a comfortable pixel band as `zoom` changes (powers
// of the board `grid_size`). `snap_world` quantizes a world point to the current
// step for drag / resize snapping. Step selection is pure and host-tested; the
// paint helper emits one screen-space dot per grid crossing through the
// abstract DrawSurface.
// ============================================================================

use ambre_canvas::Palette;
use ambre_core::{Board, Px};
use ambre_draw::{DrawSurface, Point, Rect, Vec2};

use super::viewport::ViewportTransform;

/// The grid unit in world units of a board whose register holds no usable one.
/// A power-of-two multiple of the unit is the smallest step the adaptive grid
/// shows.
pub const BASE_GRID: Px<Board> = Px::<Board>::new(20.0);

/// The unit a grid steps by: a finite, positive board length.
///
/// A peer can write any number in the `board` register. A zero, a negative or
/// a NaN unit would stall the step search of [`grid_step`], so no such unit
/// is representable.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct GridUnit(Px<Board>);

impl GridUnit {
    /// The unit of a board whose register holds no usable one.
    pub const BASE: Self = Self(BASE_GRID);

    /// The unit `length`, or `None` when it is not finite and positive.
    #[must_use]
    pub fn new(length: Px<Board>) -> Option<Self> {
        (length.is_finite() && length > Px::<Board>::ZERO).then_some(Self(length))
    }

    /// The unit a board paints its grid on: its `board` register when that
    /// holds a usable unit, else [`GridUnit::BASE`] (`TOILE-UI-279`).
    #[must_use]
    pub fn of_register(register: Px<Board>) -> Self {
        Self::new(register).unwrap_or(Self::BASE)
    }

    /// The unit as a board length.
    #[must_use]
    pub fn get(self) -> Px<Board> {
        self.0
    }
}

/// Comfortable on-screen spacing band (logical pixels): the adaptive step keeps
/// the line spacing at or above `MIN_SPACING`, doubling the world step until
/// it does.
const MIN_SPACING: ambre_core::Px<ambre_core::View> = ambre_core::Px::<ambre_core::View>::new(24.0);
const MAX_SPACING: ambre_core::Px<ambre_core::View> = ambre_core::Px::<ambre_core::View>::new(96.0);

/// Choose the grid step (world units) for `zoom`: the smallest power-of-two
/// multiple of `base` whose screen spacing (`step * zoom`) is at least
/// `MIN_SPACING`. That step is then halved back down while it stays above
/// `MAX_SPACING`, never below `base`, so the grid stays magnetic to the board
/// unit.
pub fn grid_step(
    zoom: ambre_core::Scale<ambre_core::Board, ambre_core::View>,
    base: GridUnit,
) -> Px<Board> {
    // The band, in the f64 of the board's screen geometry.
    let (min, max) = (MIN_SPACING.surface_length(), MAX_SPACING.surface_length());
    let base = base.get();
    let mut step = base;
    // Zoomed out: coarsen until the spacing is legible.
    while step.zoomed_on_surface(zoom) < min {
        step = step * 2.0;
    }
    // Zoomed in: refine toward the band, but never finer than `base`.
    while step > base && step.zoomed_on_surface(zoom) > max {
        step = step / 2.0;
    }
    step
}

/// Quantize a world point to the nearest multiple of `step` on each axis.
pub fn snap_world(p: Point, step: Px<Board>) -> Point {
    let step = step.get();
    Point::new((p.x / step).round() * step, (p.y / step).round() * step)
}

/// Whether this user shows the board's grid. View state alone: the status bar
/// toggles it and no peer sees it (`CHROME-149`). A hidden grid also holds
/// back the snap, so no gesture lands on a grid the user cannot see.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum GridShown {
    /// The grid paints, and the snap of the board applies.
    #[default]
    Shown,
    /// The ground paints bare, and every gesture commits where it ends.
    Hidden,
}

impl GridShown {
    /// The other state, which the toggle of the status bar picks.
    #[must_use]
    pub fn toggled(self) -> Self {
        match self {
            Self::Shown => Self::Hidden,
            Self::Hidden => Self::Shown,
        }
    }
}

/// Whether this user lets the snap of the board apply. View state alone: the
/// Snap toggle of the status bar sets it, and no peer sees it (`CHROME-149`,
/// `CHROME-277`). The board keeps its own snap, which the panel writes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum UserSnap {
    /// The snap of the board applies to this user's gestures.
    #[default]
    On,
    /// This user's gestures commit where they end, whatever the board asks.
    Off,
}

impl UserSnap {
    /// The other state, which the toggle of the status bar picks.
    #[must_use]
    pub fn toggled(self) -> Self {
        match self {
            Self::On => Self::Off,
            Self::Off => Self::On,
        }
    }
}

/// The snap of the board and the grid of this user, which the panel and the
/// status bar read.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoardLook {
    /// The unit of the board's grid, which the Grid row names.
    pub unit: Px<Board>,
    /// Whether the board asks its gestures to land on the grid.
    pub snap: crate::message::GridSnap,
    /// Whether this user shows the grid.
    pub grid: GridShown,
    /// Whether this user lets the snap of the board apply.
    pub user_snap: UserSnap,
    /// What the board lies on.
    pub ground: crate::message::BoardGround,
    /// A write of the board section the view has not sent yet. One signal
    /// carries the look and the write, so Main holds one signal type.
    pub asked: Option<crate::message::BoardEdit>,
}

impl Default for BoardLook {
    fn default() -> Self {
        Self {
            unit: BASE_GRID,
            snap: crate::message::GridSnap::default(),
            grid: GridShown::default(),
            user_snap: UserSnap::default(),
            ground: crate::message::BoardGround::default(),
            asked: None,
        }
    }
}

/// The grounds the board section offers, as the mockup draws them
/// (`CHROME-334`): the warm ground of the theme, then white, then a dark
/// ink. Each swatch shows the colour the light theme draws.
pub const GROUNDS: [Ground; 3] = [
    Ground {
        name: ambre_commands::words!("Default", "Par d\u{e9}faut"),
        ground: crate::message::BoardGround::Theme,
        swatch: ambre_core::Rgba::from_bits(0xEFEC_E6FF),
    },
    Ground {
        name: ambre_commands::words!("White", "Blanc"),
        ground: crate::message::BoardGround::Tint(WHITE),
        swatch: WHITE,
    },
    Ground {
        name: ambre_commands::words!("Ink", "Encre"),
        ground: crate::message::BoardGround::Tint(INK),
        swatch: INK,
    },
];

/// The white ground.
const WHITE: ambre_core::Rgba = ambre_core::Rgba::from_bits(0xFFFF_FFFF);
/// The dark ground of the mockup.
const INK: ambre_core::Rgba = ambre_core::Rgba::from_bits(0x1D1A_16FF);

/// One ground of the board section: its name, what it writes, and the
/// colour of its swatch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ground {
    /// The name a person reads.
    pub name: ambre_commands::TitleWords,
    /// What a press writes to the board.
    pub ground: crate::message::BoardGround,
    /// The colour the swatch shows.
    pub swatch: ambre_core::Rgba,
}

/// The step a drag, a resize and a nudge land on, `None` when they land
/// free. It is the step the grid draws at `zoom`, so the dots a user sees
/// are the points a gesture lands on (`TOILE-UI-025`). The board must ask
/// for the snap, and this user must show the grid and keep the snap on
/// (`TOILE-UI-434`).
#[must_use]
pub fn snap_step(
    snap: crate::message::GridSnap,
    shown: GridShown,
    user: UserSnap,
    zoom: ambre_core::Scale<Board, ambre_core::View>,
    unit: Px<Board>,
) -> Option<Px<Board>> {
    (snap == crate::message::GridSnap::Snapped && shown == GridShown::Shown && user == UserSnap::On)
        .then(|| grid_step(zoom, GridUnit::of_register(unit)))
}

/// The delta that lands the corner `anchor` of a moved box on the grid,
/// from the raw delta of the pointer. The boxes of the selection keep their
/// offsets to each other.
#[must_use]
pub fn snap_delta(anchor: Point, raw: Vec2, step: Px<Board>) -> Vec2 {
    snap_world(anchor + raw, step) - anchor
}

/// `r` with each edge on the grid, never narrower or lower than one step.
#[must_use]
pub fn snap_rect(r: Rect, step: Px<Board>) -> Rect {
    let p0 = snap_world(Point::new(r.x0, r.y0), step);
    let p1 = snap_world(Point::new(r.x1, r.y1), step);
    let s = step.get();
    // An edge that collapses onto its opposite keeps one step from it, on
    // the side the pointer dragged it to.
    let far = |lo: f64, hi: f64, raw: f64| {
        if (hi - lo).abs() >= s {
            hi
        } else if raw >= 0.0 {
            lo + s
        } else {
            lo - s
        }
    };
    Rect::new(
        p0.x,
        p0.y,
        far(p0.x, p1.x, r.x1 - r.x0),
        far(p0.y, p1.y, r.y1 - r.y0),
    )
}

/// The delta of a nudge on the grid. The corner `anchor` moves to the next
/// grid line along `dir`, on each axis that `dir` names by its sign.
#[must_use]
pub fn nudge_on_grid(anchor: Point, dir: Vec2, step: Px<Board>) -> Vec2 {
    let s = step.get();
    let axis = |at: f64, sign: f64| {
        if sign == 0.0 {
            return 0.0;
        }
        let q = at / s;
        let k = q.round();
        // A corner on a line moves one whole step. A corner between two
        // lines moves to the next one in the direction of the nudge.
        let on = (q - k).abs() < 1e-6;
        let to = match (on, sign > 0.0) {
            (true, true) => k + 1.0,
            (true, false) => k - 1.0,
            (false, true) => q.ceil(),
            (false, false) => q.floor(),
        };
        to * s - at
    };
    Vec2::new(axis(anchor.x, dir.x), axis(anchor.y, dir.y))
}

/// The side of a grid dot, in screen pixels, at every zoom (`TOILE-UI-280`).
const DOT: ambre_core::Px<ambre_core::Surface> = ambre_core::Px::<ambre_core::Surface>::new(1.5);

/// The ground a board lies on and the colour of its grid dots.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroundColours {
    /// The fill under the whole canvas.
    pub ground: ambre_draw::Color,
    /// The colour of one grid dot.
    pub dot: ambre_draw::Color,
}

impl GroundColours {
    /// The colours of `ground` in the theme of `palette` (`TOILE-UI-430`).
    /// A tint draws as it is in both themes. Its dots take a shade off it,
    /// darker on a light tint and lighter on a dark one.
    #[must_use]
    pub fn of(palette: &Palette, ground: crate::message::BoardGround) -> Self {
        match ground {
            crate::message::BoardGround::Theme => Self {
                ground: palette.ground,
                dot: palette.grid_dot,
            },
            crate::message::BoardGround::Tint(tint) => {
                let [r, g, b, _] = tint.channels();
                let luma = 0.2126 * f64::from(r) + 0.7152 * f64::from(g) + 0.0722 * f64::from(b);
                // The light theme puts its dots at about 0.86 of its ground.
                let shade = |c: u8| {
                    let c = f64::from(c);
                    let to = if luma >= 128.0 {
                        c * 0.84
                    } else {
                        c + (255.0 - c) * 0.2
                    };
                    // A channel in 0..=255 stays in it, so the cast keeps it.
                    #[expect(
                        clippy::cast_possible_truncation,
                        clippy::cast_sign_loss,
                        reason = "the shade of a byte channel stays within 0..=255"
                    )]
                    let byte = to.round().clamp(0.0, 255.0) as u8;
                    byte
                };
                Self {
                    ground: ambre_draw::Color::from_rgba8(r, g, b, 255),
                    dot: ambre_draw::Color::from_rgba8(shade(r), shade(g), shade(b), 255),
                }
            }
        }
    }
}

/// Fill the board background only, without the grid. Used by presentation
/// focus mode (`toile-presentation`), which hides the grid so the audience sees
/// a clean slide.
pub fn paint_background<S: DrawSurface>(
    surface: &mut S,
    cam: &ViewportTransform,
    colours: GroundColours,
) {
    surface.fill_rect(
        ambre_draw::Rect::new(0.0, 0.0, cam.size.width, cam.size.height),
        colours.ground,
    );
}

/// Paint the board background and the adaptive dot grid for `cam`, on the
/// board's `unit`: one discreet dot at each crossing of the grid (`TOILE-UI-424`).
/// The dots are emitted in screen space. The surface transform stack is left
/// untouched here, so a dot keeps its size at every zoom.
pub fn paint_grid<S: DrawSurface>(
    surface: &mut S,
    cam: &ViewportTransform,
    colours: GroundColours,
    unit: Px<Board>,
) {
    // Board background fills the whole canvas.
    paint_background(surface, cam, colours);

    let step = grid_step(cam.zoom, GridUnit::of_register(unit)).get();
    let s2w = cam.screen_to_world();
    let w2s = cam.world_to_screen();
    // Visible world rect: the transform is translate+scale (axis-aligned), so the
    // top-left and bottom-right screen corners bound it.
    let tl = s2w * Point::new(0.0, 0.0);
    let br = s2w * Point::new(cam.size.width, cam.size.height);
    let (min_x, max_x) = (tl.x.min(br.x), tl.x.max(br.x));
    let (min_y, max_y) = (tl.y.min(br.y), tl.y.max(br.y));

    // The screen position of each world multiple of `step` the canvas shows.
    let crossings = |min: f64, max: f64, axis: fn(Point) -> f64, to_point: fn(f64) -> Point| {
        let mut at = (min / step).ceil() * step;
        let mut found = Vec::new();
        while at <= max {
            found.push(axis(w2s * to_point(at)));
            at += step;
        }
        found
    };
    let xs = crossings(min_x, max_x, |p| p.x, |x| Point::new(x, 0.0));
    let ys = crossings(min_y, max_y, |p| p.y, |y| Point::new(0.0, y));
    let half = DOT.get() / 2.0;
    for &sy in &ys {
        for &sx in &xs {
            surface.fill_rect(
                ambre_draw::Rect::new(sx - half, sy - half, sx + half, sy + half),
                colours.dot,
            );
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "grid_tests.rs"]
mod tests;
