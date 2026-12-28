//! The scroll of a drag held near an edge of the window: a selection, or a
//! block pulled by its handle.

use ambre_core::{Instant, PageLoad};
use ambre_draw::kinetic::EdgeSpeed;

use crate::ui::state::ProseUiState;

impl ProseUiState {
    /// The autoscroll speed the last pointer of a drag asks for, in screen
    /// pixels per millisecond, down for a positive one. It is the shared
    /// edge speed (`KINETIC-007`).
    fn autoscroll_speed(&self) -> Option<EdgeSpeed> {
        let block = self.pulled.block.and_then(|drag| drag.at);
        let at = block.or(self.drag_pointer.filter(|_| self.dragging.is_some()))?;
        Some(EdgeSpeed::at(at.y, self.viewport.height))
    }

    /// One autoscroll tick, once a frame (`PROSE-UI-038`). A drag held near
    /// an edge scrolls, and then the last pointer is resolved again, so the
    /// selection follows the text being revealed. Answers whether the view
    /// moved. With no drag in flight nothing is armed (`PROSE-UI-163`).
    pub fn tick_autoscroll(&mut self, now: Instant<PageLoad>) -> bool {
        let speed = self.autoscroll_speed().map(|y| (EdgeSpeed::NONE, y));
        let Some(step) = self.autoscroll.tick(speed, now) else {
            return false;
        };
        let before = self.viewport.scroll_y;
        self.scroll_by(step);
        if let Some(at) = self.pulled.block.and_then(|drag| drag.at) {
            self.pull_block(at);
        } else if let Some(at) = self.drag_pointer {
            self.update_drag(at);
        }
        self.viewport.scroll_y != before
    }
}
