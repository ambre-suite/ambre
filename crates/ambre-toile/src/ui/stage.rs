//! The stage of the show (`toile-presentation`, section 4): the slide alone,
//! clipped to its frame, inside a neutral letterbox, or a blank screen. The
//! board walk is the one the editing screen draws; the stage only decides
//! where it may land.

use ambre_core::index::{Len, Pos};
use ambre_core::{Board, Px, Scale, View};
use ambre_draw::{Color, DrawSurface, Rect};
use kurbo::{Point, Size};

use crate::logic::command::Slide;
use crate::message::PresentMode;

use super::render::{self, Scene};
use super::show::Blank;
use super::tool::world_rect_to_screen;
use super::viewport::ViewportTransform;
use super::walk::BoardWalk;

/// The colour around the slide: a neutral near-black, the same in both
/// themes, so no theme tints what the audience sees (`TOILE-UI-470`).
pub const LETTERBOX: Color = Color::from_rgba8(11, 10, 9, 255);

/// What the stage paints this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stage {
    /// The part of the screen the slide may paint, in screen space.
    pub window: Rect,
    /// A blank screen, which hides the slide whole (`TOILE-UI-479`).
    pub blank: Option<Blank>,
}

/// Whether a slide transition is running, which widens the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glide {
    Still,
    Moving,
}

/// The window the slide paints in: the active frame on screen. While a
/// transition glides, the window also covers the frame it leaves, so the
/// content that fades out stays visible until the end. A slide with no frame
/// on record takes the whole screen.
pub fn stage_window(
    cam: &ViewportTransform,
    from: Option<Rect>,
    to: Option<Rect>,
    glide: Glide,
) -> Rect {
    let screen = Rect::new(0.0, 0.0, cam.size.width, cam.size.height);
    let Some(to) = to else {
        return screen;
    };
    let mut window = world_rect_to_screen(to, cam);
    if glide == Glide::Moving
        && let Some(from) = from
    {
        window = window.union(world_rect_to_screen(from, cam));
    }
    window.intersect(screen)
}

/// Paint the show: the letterbox, then the slide clipped to `stage.window`,
/// or the blank colour alone (`TOILE-UI-470`, `TOILE-UI-479`).
pub fn paint_stage<S: DrawSurface>(
    surface: &mut S,
    cam: &ViewportTransform,
    scene: Scene<'_>,
    walk: BoardWalk<'_>,
    stage: Stage,
) {
    let screen = Rect::new(0.0, 0.0, cam.size.width, cam.size.height);
    match stage.blank {
        Some(Blank::Black) => surface.fill_rect(screen, Color::from_rgba8(0, 0, 0, 255)),
        Some(Blank::White) => surface.fill_rect(screen, Color::from_rgba8(255, 255, 255, 255)),
        None => {
            surface.fill_rect(screen, LETTERBOX);
            surface.push_clip(stage.window);
            render::paint_content(surface, cam, scene, walk, None, PresentMode::Presenting);
            surface.pop_clip();
        }
    }
}

/// The red of the laser dot, the same in both themes.
pub const LASER_RED: Color = Color::from_rgba8(255, 59, 48, 255);
/// The radius of the laser dot, and of its glow.
const LASER_DOT: Px<View> = Px::<View>::new(6.0);
const LASER_GLOW: Px<View> = Px::<View>::new(14.0);

/// Paint the laser dot at the screen point `at` (`TOILE-UI-482`).
pub fn paint_laser_dot<S: DrawSurface>(surface: &mut S, at: Point) {
    use kurbo::Shape;
    let glow = kurbo::Circle::new(at, f64::from(LASER_GLOW.get())).to_path(0.1);
    let dot = kurbo::Circle::new(at, f64::from(LASER_DOT.get())).to_path(0.1);
    surface.fill_path(&glow, &ambre_draw::Brush::Solid(LASER_RED.with_alpha(0.25)));
    surface.fill_path(&dot, &ambre_draw::Brush::Solid(LASER_RED));
}

/// The margin around the slide grid.
const GRID_PAD: Px<View> = Px::<View>::new(32.0);
/// The gap between two cells of the grid.
const GRID_GAP: Px<View> = Px::<View>::new(16.0);
/// The narrowest cell the grid lays out.
const GRID_MIN_CELL: Px<View> = Px::<View>::new(220.0);
/// The ground of a cell, under a slide that does not fill it.
pub const GRID_CELL: Color = Color::from_rgba8(27, 25, 22, 255);
/// The ring around the slide under the grid's cursor: the accent of the show.
pub const GRID_CURSOR: Color = Color::from_rgba8(236, 138, 60, 255);
/// The ring around the slide on screen, when the cursor is elsewhere.
pub const GRID_ACTIVE: Color = Color::from_rgba8(243, 239, 232, 140);

/// How many slides one row of the grid holds on a screen of `size`: as many
/// cells as fit, and at least one (`TOILE-UI-478`).
pub fn grid_row(size: Size, count: Len<Slide>) -> Len<Slide> {
    let pad = f64::from(GRID_PAD.get());
    let gap = f64::from(GRID_GAP.get());
    let min = f64::from(GRID_MIN_CELL.get());
    let usable = (size.width - 2.0 * pad).max(1.0);
    // A few dozen columns at most: the float holds the count exactly.
    let fit = ((usable + gap) / (min + gap)).floor().max(1.0) as usize;
    Len::<Slide>::of(fit.min(count.to_usize()).max(1))
}

/// The cells of the slide grid on a screen of `size`, one per slide in show
/// order, in screen space (`TOILE-UI-478`). Each holds a 16:9 box. The
/// columns are as many as fit, and the rows scroll so the cursor's row shows.
pub fn grid_cells(size: Size, count: Len<Slide>, cursor: Pos<Slide>) -> Vec<Rect> {
    let n = usize::try_from(count.get()).unwrap_or(usize::MAX);
    if n == 0 {
        return Vec::new();
    }
    let pad = f64::from(GRID_PAD.get());
    let gap = f64::from(GRID_GAP.get());
    let usable = (size.width - 2.0 * pad).max(1.0);
    let cols = grid_row(size, count).to_usize().max(1);
    let w = ((usable - gap * (cols - 1) as f64) / cols as f64).max(1.0);
    let h = w * 9.0 / 16.0;
    let rows_fit = (((size.height - 2.0 * pad + gap) / (h + gap))
        .floor()
        .max(1.0)) as usize;
    let cursor_row = usize::try_from(cursor.get()).unwrap_or(0) / cols;
    let first = cursor_row.saturating_sub(rows_fit.saturating_sub(1));
    (0..n)
        .map(|i| {
            let x = pad + (i % cols) as f64 * (w + gap);
            let y = pad + ((i / cols) as f64 - first as f64) * (h + gap);
            Rect::new(x, y, x + w, y + h)
        })
        .collect()
}

/// The slide whose cell holds the screen point `at`, if any.
pub fn grid_hit(cells: &[Rect], at: Point) -> Option<Pos<Slide>> {
    let i = cells.iter().position(|c| c.contains(at))?;
    u32::try_from(i).ok().map(Pos::<Slide>::new)
}

/// The camera that paints the world box `slide` fitted and centred inside the
/// screen box `cell`, on a screen of `size`. `None` for an empty slide.
pub fn cell_camera(size: Size, slide: Rect, cell: Rect) -> Option<ViewportTransform> {
    if slide.width() <= 0.0 || slide.height() <= 0.0 {
        return None;
    }
    let zoom = (cell.width() / slide.width()).min(cell.height() / slide.height());
    let zoom = Scale::<Board, View>::new(zoom)?;
    let z = zoom.get();
    let offset = (cell.center() - Point::new(size.width / 2.0, size.height / 2.0)) / z;
    Some(ViewportTransform {
        center: slide.center() - offset,
        zoom,
        size,
    })
}

/// Paint the slide grid over the show, one cell per slide (`TOILE-UI-478`).
/// `paint_slide` paints each through its own camera, clipped to the slide in
/// the cell. The cursor's cell takes the accent ring, and the slide on
/// screen a quiet one.
pub fn paint_grid<S: DrawSurface>(
    surface: &mut S,
    size: Size,
    deck: &[Option<Rect>],
    at: Pos<Slide>,
    cursor: Pos<Slide>,
    mut paint_slide: impl FnMut(&mut S, &ViewportTransform),
) {
    let screen = Rect::new(0.0, 0.0, size.width, size.height);
    surface.fill_rect(screen, LETTERBOX);
    let count = Len::<Slide>::of(deck.len());
    for (i, (cell, slide)) in grid_cells(size, count, cursor).iter().zip(deck).enumerate() {
        if cell.intersect(screen).is_zero_area() {
            continue;
        }
        surface.fill_rect(*cell, GRID_CELL);
        if let Some(slide) = slide
            && let Some(cam) = cell_camera(size, *slide, *cell)
        {
            surface.push_clip(world_rect_to_screen(*slide, &cam).intersect(*cell));
            paint_slide(surface, &cam);
            surface.pop_clip();
        }
        let here = Pos::<Slide>::from_usize(i);
        if here == cursor {
            surface.stroke_rect(cell.inflate(3.0, 3.0), GRID_CURSOR, Px::new(3.0));
        } else if here == at {
            surface.stroke_rect(cell.inflate(1.0, 1.0), GRID_ACTIVE, Px::new(1.5));
        }
    }
}

#[cfg(test)]
#[path = "stage_tests.rs"]
mod tests;
