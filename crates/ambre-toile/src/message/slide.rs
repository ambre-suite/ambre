//! Where a new slide lies, and how large it is (`toile-presentation`). Plain
//! functions of the boxes on the board, so each rule is tested without one.

use kurbo::{Point, Rect, Size};
use serde::{Deserialize, Serialize};

/// The box of the first slide of a board: 16:9, the page of the PDF export.
pub const FIRST_SLIDE: Size = Size::new(1280.0, 720.0);

/// The space between a slide and the next one, in world units.
const SLIDE_GAP: ambre_core::Px<ambre_core::Board> = ambre_core::Px::<ambre_core::Board>::new(80.0);

/// The shape a new slide takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SlideFormat {
    /// The size of the current slide.
    #[default]
    Current,
    /// 16:9.
    Wide,
    /// 4:3.
    Standard,
    /// An A4 page on its side.
    A4,
}

impl SlideFormat {
    /// The size of a slide of this shape beside one of size `current`. It
    /// keeps the width, so the slides of a deck line up.
    #[must_use]
    pub fn size(self, current: Size) -> Size {
        let height = match self {
            Self::Current => current.height,
            Self::Wide => current.width * 9.0 / 16.0,
            Self::Standard => current.width * 3.0 / 4.0,
            Self::A4 => current.width * 210.0 / 297.0,
        };
        Size::new(current.width, height)
    }
}

/// Where the frame tool puts a frame.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum FrameArea {
    /// The box the user dragged, already on the grid of a snapping board.
    Drawn(Rect),
    /// A plain click: a frame of the size of the last slide, centred there.
    /// Its corner lands on the grid step `step` of a snapping board.
    Click {
        centre: Point,
        step: Option<ambre_core::Px<ambre_core::Board>>,
    },
}

impl FrameArea {
    /// The box of the frame, given the size of the last slide of the show.
    #[must_use]
    pub fn rect(self, last: Option<Size>) -> Rect {
        match self {
            Self::Drawn(rect) => rect.abs(),
            Self::Click { centre, step } => {
                let rect = Rect::from_center_size(centre, last.unwrap_or(FIRST_SLIDE));
                let on_grid = |v: f64| match step {
                    Some(step) if step.get() > 0.0 => (v / step.get()).round() * step.get(),
                    _ => v,
                };
                rect.with_origin((on_grid(rect.x0), on_grid(rect.y0)))
            }
        }
    }
}

/// The corner of a slide of `size` to the right of `current`, its top aligned.
/// It moves further right past each box of `taken` it would cover.
#[must_use]
pub fn slide_beside(current: Rect, size: Size, taken: impl Iterator<Item = Rect>) -> Point {
    let (top, bottom) = (current.y0, current.y0 + size.height);
    let mut x = current.x1 + SLIDE_GAP.get();
    let mut ahead: Vec<Rect> = taken
        .filter(|b| b.x1 > x && b.y0 < bottom && b.y1 > top)
        .collect();
    ahead.sort_by(|a, b| a.x0.total_cmp(&b.x0));
    for b in ahead {
        if b.x0 >= x + size.width {
            break;
        }
        x = x.max(b.x1 + SLIDE_GAP.get());
    }
    Point::new(x, top)
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "slide_tests.rs"]
mod tests;
