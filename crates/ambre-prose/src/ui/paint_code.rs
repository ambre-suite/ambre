//! The ground of a code block, under its name and its text
//! (`features/ambre-spec-prose-code-blocks.md section 3`).

use ambre_core::Px;
use ambre_draw::{Color, DrawSurface, Rect};

use super::hit::Fragment;
use super::paint::ContentBox;
use super::walk::{PageItem, PagePaint};
use crate::logic::layout::run::{CODE_FOOT, CODE_SIDE, NAME_ROOM, ShapedRun};

/// The ground of a code block, a shade under the sheet, on screen and in print
/// (`PROSE-UI-681`).
pub const CODE_GROUND: Color = Color::from_rgba8(0xf1, 0xec, 0xe3, 0xff);

/// The ground of the part of a code block a page shows (`PROSE-UI-681`). It
/// takes in the room of the name over the first line and the foot under the
/// last. A code cut by a page end keeps neither at the cut.
pub(super) fn code_ground(content: ContentBox, run: &ShapedRun, piece: Fragment) -> Rect {
    let data = run.data();
    let top = content.body_top.get() + f64::from(piece.top.get());
    let over = if piece.run_top <= Px::ZERO {
        NAME_ROOM
    } else {
        Px::ZERO
    };
    let shown = piece.run_top + piece.height;
    let under = if shown + Px::new(0.5) >= data.height() {
        CODE_FOOT
    } else {
        Px::ZERO
    };
    let side = f64::from(CODE_SIDE.get());
    let indent_right = data
        .style()
        .map_or(0.0, |style| f64::from(style.indent_right.get()));
    Rect::new(
        content.left.get() + f64::from(data.indent().get()) - side,
        top - f64::from(over.get()),
        content.left.get() + content.width.get() - indent_right + side,
        top + f64::from((piece.height + under).get()),
    )
}

/// Fill the ground of each code block `page` shows, in page coordinates.
pub(crate) fn fill_code(surface: &mut dyn DrawSurface, page: &PagePaint) {
    for item in &page.items {
        if let PageItem::CodeGround(ground) = item {
            surface.fill_rect(*ground, CODE_GROUND);
        }
    }
}

/// The tests of the ground of a code block.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "paint_code_tests.rs"]
mod tests;
