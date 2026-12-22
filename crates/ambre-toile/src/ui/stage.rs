//! The stage of the show (`toile-presentation`, section 4): the slide alone,
//! clipped to its frame, inside a neutral letterbox, or a blank screen. The
//! board walk is the one the editing screen draws; the stage only decides
//! where it may land.

use ambre_draw::{Color, DrawSurface, Rect};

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

#[cfg(test)]
#[path = "stage_tests.rs"]
mod tests;
