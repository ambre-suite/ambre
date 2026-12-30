//! The frames and the names of the collaborators over the cells
//! (`PRESENCE-016`, `TRAME-UI-414`).

use ambre_canvas::{FaceWeight, Look};
use ambre_core::hash::HashMap;
use ambre_core::{Flag as _, View};
use ambre_draw::{Brush, Point, peer_color};

use super::covered::Covers;
use super::*;
use crate::CellPos;

/// The width of a frame, the one of the user's own active border.
const FRAME: Px<Surface> = Px::<Surface>::new(2.0);

/// The size of a name, as the mockup draws it. A name is no content of the
/// sheet, so the zoom leaves it.
const NAME_SIZE: Px<View> = Px::<View>::new(11.0);

/// The room a name may take before it wraps: wider than any label.
const NAME_ROOM: Px<View> = Px::<View>::new(640.0);

/// The room on each side of a name in its badge.
const BADGE_PAD: Px<Surface> = Px::<Surface>::new(5.0);

/// The height of a badge.
const BADGE_HEIGHT: Px<Surface> = Px::<Surface>::new(16.0);

/// Frame the cell of each collaborator in their colour, with the name over it
/// while it stands. A merged block is framed whole.
///
/// Two of them on one cell read as two: the second frame lies inside the first
/// one, and the names stand side by side. The user's own border counts as the
/// first frame of the active cell.
pub(super) fn draw_colleagues<S: DrawSurface>(
    surface: &mut S,
    state: &TrameUiState,
    covers: &Covers,
    pen: TextPen<'_>,
) {
    let TextPen {
        font_cx,
        cache,
        pass,
    } = pen;
    // What stands on a cell already: how many frames, and where the next badge
    // starts.
    let mut taken: HashMap<CellPos, (f64, Option<f64>)> = HashMap::default();
    let block = |at: CellPos| {
        let merged = state.merge_master_at(at);
        let corner = merged.map_or(at, |rect| rect.top_left);
        let rect = match merged {
            Some(rect) => state.range_pixel_rect(rect),
            None => state.cell_pixel_rect(at),
        };
        (corner, rect)
    };
    if !state.selection.is_multi() && state.floating.selected().is_none() {
        taken.insert(block(state.active_cell()).0, (1.0, None));
    }
    for colleague in state.colleagues.iter() {
        let (corner, Some(cell)) = block(colleague.cursor.at) else {
            continue;
        };
        let color = peer_color(&colleague.cursor.user_id);
        let (frames, next) = taken.entry(corner).or_insert((0.0, None));
        let inset = *frames * FRAME.get();
        *frames += 1.0;
        covers.show(surface, cell.inflate(1.0, 1.0), |surface| {
            surface.stroke_rect(cell.inset(-inset), color, FRAME);
        });
        if !colleague.name.as_bool() {
            continue;
        }
        let label = colleague.cursor.label.as_str();
        let layout = cache.get_or_build(
            font_cx,
            label,
            Look {
                weight: FaceWeight::Bold,
                ..Look::body(NAME_SIZE, NAME_ROOM)
            },
        );
        let width = f64::from(layout.width()) + 2.0 * BADGE_PAD.get();
        // Over the cell, or under it when the header strip leaves no room.
        let above = cell.y0 - 1.0 - BADGE_HEIGHT.get();
        let y = if above >= state.header_h().get() {
            above
        } else {
            cell.y1 + 1.0
        };
        // A badge never leaves the grid on the right.
        let far = (state.canvas_width.get() - width).max(state.header_w().get());
        let x = next.unwrap_or(cell.x0 - 1.0).min(far);
        *next = Some(x + width + 1.0);
        let badge = Rect::new(x, y, x + width, y + BADGE_HEIGHT.get());
        surface.fill_rect(badge, color);
        if pass == render::TextPass::Shapes {
            continue;
        }
        let drop = (BADGE_HEIGHT.get() - f64::from(layout.height())) / 2.0;
        render::draw_layout_runs(
            surface,
            layout,
            label,
            Point::new(x + BADGE_PAD.get(), y + drop),
            &Brush::Solid(Color::from_rgba8(255, 255, 255, 255)),
        );
    }
}
