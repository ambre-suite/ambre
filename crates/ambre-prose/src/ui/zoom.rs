//! The page zoom: the range of the page, through the one zoom engine
//! (`features/ambre-spec-prose-viewport.md section 2`, `UI-THREAD-012`).
//!
//! The zoom is local view state (`PROSE-UI-010`). Nothing here reads the
//! document, moves the caret or sends a command (`PROSE-UI-129`).

use ambre_core::{Doc, Point, Px, Scale, View, Zoom, ZoomRange};

pub use ambre_core::ZoomStep;

use crate::ui::state::ProseUiState;

/// The factors the page supports (`PROSE-UI-024`). The chip and a zoom key
/// read the stops of the one ladder inside it (`ZOOM-006`).
pub const ZOOM_RANGE: ZoomRange<Doc> = ZoomRange::new(
    Scale::<Doc, View>::positive(0.25),
    Scale::<Doc, View>::positive(4.0),
);

/// The stop `index` of the page's presets, low to high, for the tests.
#[cfg(test)]
pub(crate) fn zoom_stop(index: usize) -> Scale<Doc, View> {
    ZOOM_RANGE.presets().nth(index).unwrap_or(Scale::ONE)
}

/// What a zoom request did to the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoomChange {
    /// The factor was already the one asked for, or a step found no preset.
    Same,
    /// The factor moved, so the pages repaint.
    Moved,
}

impl ProseUiState {
    /// Show the pages at `zoom`, clamped to the preset range (`PROSE-UI-024`).
    ///
    /// The document line at the top of the canvas stays there, so the first
    /// line of a short document never leaves the screen. The offset is then
    /// clamped to the column (`PROSE-UI-025`). The column recentres by
    /// itself (`PROSE-UI-026`).
    pub fn zoom_to(&mut self, zoom: Scale<Doc, View>) -> ZoomChange {
        let next = ZOOM_RANGE.clamp(zoom);
        if next == self.viewport.zoom {
            return ZoomChange::Same;
        }
        self.viewport.zoom = next;
        self.clamp_scroll();
        ZoomChange::Moved
    }

    /// Zoom to `asked` about a canvas point, through the one engine
    /// (`ZOOM-003`, `PROSE-UI-128`). The document point under `at` stays
    /// there. The clamp of the offsets (`PROSE-UI-025`) and the centring of
    /// a page that fits (`PROSE-UI-026`) may move it.
    pub fn zoom_about(&mut self, asked: Scale<Doc, View>, at: Point<Px<View>>) -> ZoomChange {
        let zoom = Zoom::at(ZOOM_RANGE, self.viewport.zoom);
        if zoom.to(asked).factor() == self.viewport.zoom {
            return ZoomChange::Same;
        }
        // The column coordinate at the canvas's left edge.
        let left = self.column.left(&self.viewport);
        let origin_x = Px::<View>::ZERO - left;
        let across = zoom.about(asked, origin_x / zoom.factor(), at.x);
        let down = zoom.about(asked, self.viewport.scroll_y, at.y);
        self.viewport.zoom = down.zoom.factor();
        self.viewport.scroll_y = down.origin;
        self.viewport.scroll_x = across.origin;
        self.clamp_scroll();
        ZoomChange::Moved
    }

    /// The factor a wheel step held with `Ctrl` asks for, a trackpad pinch
    /// included (`ZOOM-004`).
    #[must_use]
    pub fn wheel_zoom(&self, dy: Px<ambre_core::Css>) -> Scale<Doc, View> {
        Zoom::at(ZOOM_RANGE, self.viewport.zoom).wheeled(dy)
    }

    /// Move the zoom one preset up or down, or back to a hundred per cent
    /// (`PROSE-UI-250`). A step past either end of the ladder moves nothing.
    pub fn step_zoom(&mut self, step: ZoomStep) -> ZoomChange {
        let next = Zoom::at(ZOOM_RANGE, self.viewport.zoom).step(step).factor();
        self.zoom_to(next)
    }

    /// Zoom so the widest page fills the width of the canvas, a band of ground on
    /// each side (`PROSE-UI-298`). Before a layout, nothing moves.
    pub fn fit_to_window(&mut self) -> ZoomChange {
        match self.column.fit_width(&self.viewport) {
            Some(fit) => self.zoom_to(fit),
            None => ZoomChange::Same,
        }
    }

    /// Run the view command `id` of the zoom menu, view state alone. `None`
    /// for an id that is no view command (`PROSE-UI-298`).
    pub fn view_command(
        &mut self,
        id: ambre_core::StaticKey<ambre_core::Commands>,
    ) -> Option<ZoomChange> {
        if id == crate::ui::commands::FIT_WINDOW {
            Some(self.fit_to_window())
        } else if id == crate::ui::commands::ZOOM_TO_SELECTION {
            Some(self.zoom_to_selection())
        } else if id == crate::ui::commands::FORMATTING_MARKS {
            // View state alone: the marks move no line, and no command
            // leaves for the Logic thread (`PROSE-UI-435`, `PROSE-UI-442`).
            self.formatting_marks = self.formatting_marks.toggled();
            Some(ZoomChange::Moved)
        } else {
            None
        }
    }

    /// Zoom so the selected lines fill the canvas, top to bottom, and scroll
    /// the first of them to the top (`CHROME-278`, `ZOOM-007`). The zoom
    /// never passes the fit of the page width, so the selected lines show
    /// whole across. The factor is clamped to the range. The selection
    /// stays (`ZOOM-010`). No selection, or one the layout does not carry,
    /// moves nothing (`ZOOM-009`).
    pub fn zoom_to_selection(&mut self) -> ZoomChange {
        let Some((top, bottom)) = self.selection_span() else {
            return ZoomChange::Same;
        };
        // The page across, less its ground, and the selected lines down: the
        // tighter axis governs, so the lines show whole across too.
        let ground = crate::ui::column::FIT_GROUND.get() * 2.0;
        let room = ambre_core::Vector::new(
            Px::<View>::new(self.viewport.width.get() - ground),
            self.viewport.height,
        );
        let content = ambre_core::Vector::new(self.column.width, bottom - top);
        let Some(framed) = Zoom::at(ZOOM_RANGE, self.viewport.zoom).framing(content, room) else {
            return ZoomChange::Same;
        };
        let zoom = framed.factor();
        let before = (self.viewport.zoom, self.viewport.scroll_y);
        self.viewport.zoom = zoom;
        self.viewport.scroll_y = self.column.clamp_scroll(&self.viewport, top);
        self.clamp_scroll();
        if (self.viewport.zoom, self.viewport.scroll_y) == before {
            ZoomChange::Same
        } else {
            ZoomChange::Moved
        }
    }

    /// Show or hide the gap between two sheets (`PROSE-UI-297`). The column
    /// is rebuilt on the layout in force, and the offset clamped to it.
    pub fn set_page_breaks(&mut self, breaks: crate::ui::column::PageBreaks) -> ZoomChange {
        if breaks == self.page_breaks {
            return ZoomChange::Same;
        }
        self.page_breaks = breaks;
        self.column = crate::ui::column::PageColumn::with_breaks(&self.shaped.layout, breaks);
        self.clamp_scroll();
        ZoomChange::Moved
    }
}

/// The unit tests of the `zoom` module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "zoom_tests.rs"]
mod tests;
