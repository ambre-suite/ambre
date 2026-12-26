//! The box of a checklist item, which a press ticks and clears
//! (`features/ambre-spec-prose-lists.md section 4`).

use ambre_core::index::Pos;
use ambre_core::{Doc, Point, Px, View};
use ambre_draw::Consumed;

use crate::logic::layout::run::RunChar;
use crate::logic::outcome::tree_id;
use crate::message::{BlockId, ListStyle, ProseCommand, TodoMark};
use crate::ui::state::{ProseUiState, SendResult};

/// The side of the area that answers for a box, in screen pixels: what a
/// finger needs. Items stack closer than that, so the area ends at the edge of
/// its own item (`PROSE-UI-571`).
const BOX_AREA: Px<View> = Px::<View>::new(44.0);

impl ProseUiState {
    /// The checklist item whose box is under a canvas point, with the style a
    /// press gives it.
    fn box_at(&self, at: Point<Px<View>>) -> Option<(BlockId, ListStyle)> {
        let (block, _) = self.hit(at)?;
        // The glyph does not tell a box: a bullet may be drawn as one too.
        let (_, item) = self.shaped.markers.get(&tree_id(block))?;
        let ListStyle::Todo(mark) = item.style else {
            return None;
        };
        let line = self.run_of(block)?.caret_box(Pos::<RunChar>::ZERO);
        let middle = Px::<Doc>::new((line.y0 + line.y1) as f32 / 2.0);
        let text = self.run_to_screen(block, Point::new(Px::<Doc>::ZERO, middle))?;
        // The box stands left of the text, one step before it or further.
        let drawn = Px::<View>::new(item.at.get() * self.viewport.scale());
        let left = text.x + drawn.min(-BOX_AREA);
        let hit = at.x >= left && at.x < text.x && (at.y - text.y).abs() <= BOX_AREA / 2.0;
        hit.then_some((block, ListStyle::Todo(TodoMark::done_if(!mark.is_done()))))
    }

    /// A press on the box of a checklist item ticks it or clears it, and
    /// moves no caret (`PROSE-UI-570`). The input after it waits for the
    /// answer, so a second press reads the state this one left. The Logic thread drops the command of
    /// a reader, as it drops every edit of theirs.
    pub(crate) fn press_box(
        &mut self,
        at: Point<Px<View>>,
        send: &mut dyn FnMut(ProseCommand) -> SendResult,
    ) -> Consumed {
        let Some((block_id, style)) = self.box_at(at) else {
            return Consumed::No;
        };
        self.last_press = None;
        let _ = send(ProseCommand::SetListStyle { block_id, style });
        Consumed::Yes
    }
}

/// The unit tests of the `checkbox` module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "checkbox_tests.rs"]
mod tests;
