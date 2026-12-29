//! What the objects over the cells hide of the marks of the cells
//! (`TRAME-UI-390`). The cells lie in the persistent layer, under the objects.
//! Their selection, their borders and their buttons lie in the overlay, so each
//! one draws only where no object stands.

use super::*;

/// The boxes of the objects on the screen, each cut by the pane it lies in.
pub(super) struct Covers(Vec<Rect>);

impl Covers {
    pub(super) fn of(state: &TrameUiState) -> Self {
        let boxes = Pane::all().flat_map(|pane| {
            let camera = pane.camera(state);
            state
                .floating
                .all()
                .map(move |view| state.floating_rect(view))
                .filter(move |rect| pane.shows(state, *rect))
                .map(move |rect| camera.transform_rect_bbox(rect).intersect(pane.rect(state)))
        });
        Self(boxes.collect())
    }

    /// Run `draw`, whose marks all lie in `within`, where no object covers
    /// them.
    pub(super) fn show<S: DrawSurface>(
        &self,
        surface: &mut S,
        within: Rect,
        draw: impl Fn(&mut S),
    ) {
        let mut over = self
            .0
            .iter()
            .filter(|cover| !cover.intersect(within).is_zero_area())
            .peekable();
        if over.peek().is_none() {
            draw(surface);
            return;
        }
        let bare = over.fold(vec![within], |bare, cover| {
            bare.into_iter()
                .flat_map(|part| without(part, *cover))
                .collect()
        });
        for part in bare {
            surface.push_clip(part);
            draw(surface);
            surface.pop_clip();
        }
    }
}

/// The parts of `rect` outside `hole`: above it, below it, and on its two
/// sides. No two of them overlap, so a translucent tint keeps one strength.
fn without(rect: Rect, hole: Rect) -> impl Iterator<Item = Rect> {
    let cut = rect.intersect(hole);
    let parts = if cut.is_zero_area() {
        [rect, Rect::ZERO, Rect::ZERO, Rect::ZERO]
    } else {
        [
            Rect::new(rect.x0, rect.y0, rect.x1, cut.y0),
            Rect::new(rect.x0, cut.y1, rect.x1, rect.y1),
            Rect::new(rect.x0, cut.y0, cut.x0, cut.y1),
            Rect::new(cut.x1, cut.y0, rect.x1, cut.y1),
        ]
    };
    parts.into_iter().filter(|part| !part.is_zero_area())
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "covered_tests.rs"]
mod tests;
