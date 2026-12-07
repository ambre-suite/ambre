//! The page zoom: the range of the page, through the one zoom engine
//! (`features/ambre-spec-prose-viewport.md section 2`, `UI-THREAD-012`).
//!
//! The zoom is local view state (`PROSE-UI-010`). Nothing here reads the
//! document, moves the caret or sends a command (`PROSE-UI-129`).

use ambre_core::{Doc, Point, Px, Scale, View, Zoom, ZoomRange};

pub use ambre_core::ZoomStep;

use crate::ui::ProseUiState;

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

    /// Zoom so a page fills the width of the canvas, a band of ground on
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
        if id == crate::commands::FIT_WINDOW {
            Some(self.fit_to_window())
        } else if id == crate::commands::ZOOM_TO_SELECTION {
            Some(self.zoom_to_selection())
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
        let ground = crate::view::column::FIT_GROUND.get() * 2.0;
        let room = ambre_core::Vector::new(
            Px::<View>::new(self.viewport.width.get() - ground),
            self.viewport.height,
        );
        let content = ambre_core::Vector::new(self.column.page_width, bottom - top);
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
    pub fn set_page_breaks(&mut self, breaks: crate::view::column::PageBreaks) -> ZoomChange {
        if breaks == self.page_breaks {
            return ZoomChange::Same;
        }
        self.page_breaks = breaks;
        self.column = crate::view::column::PageColumn::with_breaks(&self.shaped.layout, breaks);
        self.clamp_scroll();
        ZoomChange::Moved
    }

    /// Fit the width of a page wider than its canvas, on its first layout
    /// alone, so a phone shows the whole page (`PROSE-UI-299`). A canvas
    /// that holds the page keeps its zoom, and a later layout never zooms.
    pub(crate) fn fit_on_open(&mut self) {
        if self.open_fit == OpenFit::Done || self.column.page_count.is_zero() {
            return;
        }
        if self.viewport.width <= Px::<View>::ZERO {
            return;
        }
        self.open_fit = OpenFit::Done;
        let room = self.viewport.width.get() - crate::view::column::FIT_GROUND.get() * 2.0;
        if self.column.page_width.get() * self.viewport.scale() > room {
            let _ = self.fit_to_window();
        }
    }
}

/// Whether the first layout still owes its fit to a narrow canvas
/// (`PROSE-UI-299`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OpenFit {
    /// No layout with a page has arrived on a sized canvas yet.
    #[default]
    Pending,
    /// The first layout was weighed against the canvas.
    Done,
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod tests {
    use super::*;
    use crate::layout::pass::PageLayout;
    use crate::message::Page;
    use crate::view::column::PageColumn;
    use ambre_core::index::{Len, Pos};
    use ambre_core::{Px, View};
    use proptest::prelude::*;

    fn a_view(pages: u32, width: f32) -> ProseUiState {
        let mut ui = ProseUiState::default();
        ui.resize(Px::<View>::new(width), Px::<View>::new(900.0));
        ui.column = PageColumn::of(&PageLayout {
            page_width: Px::<Doc>::new(816.0),
            page_height: Px::<Doc>::new(1056.0),
            page_count: Len::<Page>::new(pages),
            ..PageLayout::default()
        });
        ui
    }

    proptest! {
        /// `PROSE-UI-024`, `PROSE-UI-025`: whatever factor is asked, the zoom
        /// lands inside the preset range and the offset inside the column.
        #[test]
        fn a_zoom_stays_in_range_and_keeps_the_offset_in_the_column(
            asked in prop_oneof![
                -10.0f64..10.0,
                Just(f64::NAN),
                Just(f64::INFINITY),
                Just(0.0),
                Just(1.0e9),
            ],
            scroll in 0.0f32..400_000.0,
            pages in 1u32..300,
        ) {
            let mut ui = a_view(pages, 1200.0);
            ui.viewport.scroll_y = ui.column.clamp_scroll(&ui.viewport, Px::<Doc>::new(scroll));
            let _ = ui.zoom_to(Scale::<Doc, View>::positive(asked));
            let zoom = ui.viewport.zoom;
            prop_assert!(zoom >= ZOOM_RANGE.floor() && zoom <= ZOOM_RANGE.ceiling(), "{zoom:?}");
            prop_assert!(ui.viewport.scroll_y >= Px::<Doc>::ZERO);
            prop_assert!(ui.viewport.scroll_y <= ui.column.max_scroll(&ui.viewport));
        }

        /// `PROSE-UI-026`, `PROSE-UI-125`: at every zoom and every width, the
        /// column is centred when it fits, and pinned to the left edge when
        /// it does not.
        #[test]
        fn the_column_stays_centred_or_pinned_at_every_zoom(
            asked in 0.25f64..4.0,
            width in 0.0f32..4000.0,
        ) {
            let mut ui = a_view(3, width);
            let _ = ui.zoom_to(Scale::<Doc, View>::positive(asked));
            let left = ui.column.left(&ui.viewport).get();
            let page = ui.column.page_width.get() * ui.viewport.scale();
            if page <= width {
                prop_assert!(left >= 0.0);
                prop_assert!((left * 2.0 + page - width).abs() < 1e-2, "{left} {page} {width}");
            } else {
                prop_assert!(left == 0.0);
            }
        }
    }

    proptest! {
        /// `PROSE-UI-128`, `ZOOM-003`: the document point under the pointer
        /// stays under it, on each axis the clamp and the centring leave
        /// free. The zoom stays in range whatever factor is asked.
        #[test]
        fn a_zoom_about_a_point_keeps_the_point_under_it(
            from in 0.25f64..4.0,
            asked in 0.05f64..8.0,
            scroll in 0.0f32..300_000.0,
            across in 0.0f32..3000.0,
            width in 200.0f32..2400.0,
            x in 0.0f32..1.0,
            y in 0.0f32..1.0,
        ) {
            let mut ui = a_view(300, width);
            let _ = ui.zoom_to(Scale::<Doc, View>::positive(from));
            ui.viewport.scroll_y = Px::<Doc>::new(scroll);
            ui.viewport.scroll_x = Px::<Doc>::new(across);
            ui.clamp_scroll();
            let at = ambre_core::Point::new(Px::<View>::new(x * width), Px::<View>::new(y * 900.0));
            let crate::view::column::DocPos::OnPage { page, x_in_page, y_in_page } =
                ui.column.screen_to_doc(&ui.viewport, at)
            else {
                return Err(TestCaseError::fail("no page"));
            };
            // A point in a gutter resolves to a page edge (`PROSE-UI-124`), so
            // it is not the point under the pointer: leave it out.
            let under = ui.viewport.scroll_y.get() + at.y.get() / ui.viewport.scale();
            let resolved = ui.column.page_top_y(page).get() + y_in_page.get();
            prop_assume!((under - resolved).abs() <= 0.05);
            let _ = ui.zoom_about(Scale::<Doc, View>::positive(asked), at);
            let zoom = ui.viewport.zoom;
            prop_assert!(zoom >= ZOOM_RANGE.floor() && zoom <= ZOOM_RANGE.ceiling());
            let now = ui.column.doc_to_screen(&ui.viewport, page, x_in_page, y_in_page);
            let free_y = ui.viewport.scroll_y > Px::<Doc>::ZERO
                && ui.viewport.scroll_y < ui.column.max_scroll(&ui.viewport);
            let free_x = ui.viewport.scroll_x > Px::<Doc>::ZERO
                && ui.viewport.scroll_x < ui.column.max_scroll_x(&ui.viewport);
            // `f32` offsets of a 300-page column: a few steps of 300 000.
            let grain = 0.25 * ui.viewport.scale().max(1.0);
            if free_y {
                prop_assert!((now.y - at.y).get().abs() <= grain, "y {:?} -> {:?}", at.y, now.y);
            }
            if free_x {
                prop_assert!((now.x - at.x).get().abs() <= 1e-2, "x {:?} -> {:?}", at.x, now.x);
            }
        }

        /// `PROSE-UI-251`: a page wider than the canvas can be reached edge
        /// to edge, and never leaves a gap on either side of it.
        #[test]
        fn a_wide_page_is_reachable_edge_to_edge(
            zoom in 0.25f64..4.0,
            width in 100.0f32..3000.0,
            dx in -5000.0f32..5000.0,
        ) {
            let mut ui = a_view(3, width);
            let _ = ui.zoom_to(Scale::<Doc, View>::positive(zoom));
            ui.scroll_across(Px::<View>::new(dx));
            let left = ui.column.left(&ui.viewport).get();
            let page = ui.column.page_width.get() * ui.viewport.scale();
            if page > width {
                prop_assert!(left <= 0.0 && left + page >= width - 1e-2, "{left} {page} {width}");
                ui.scroll_across(Px::<View>::new(1.0e7));
                let right = ui.column.left(&ui.viewport).get() + page;
                prop_assert!((right - width).abs() <= 1e-2 * page.max(1.0) / 100.0 + 1e-2);
                ui.scroll_across(Px::<View>::new(-1.0e7));
                prop_assert!(ui.column.left(&ui.viewport).get() == 0.0);
            } else {
                prop_assert!((left * 2.0 + page - width).abs() < 1e-2);
            }
        }
    }

    /// `PROSE-UI-250`: a key steps to the next preset, stops at either end,
    /// and `Ctrl+0` returns to a hundred per cent.
    #[test]
    fn a_step_moves_one_preset_and_stops_at_the_ends() {
        let mut ui = a_view(10, 1200.0);
        assert_eq!(ui.step_zoom(ZoomStep::In), ZoomChange::Moved);
        assert_eq!(ui.viewport.zoom, zoom_stop(6));
        for _ in 0..20 {
            let _ = ui.step_zoom(ZoomStep::In);
        }
        assert_eq!(ui.viewport.zoom, zoom_stop(10));
        assert_eq!(ui.step_zoom(ZoomStep::In), ZoomChange::Same);
        assert_eq!(ui.step_zoom(ZoomStep::Out), ZoomChange::Moved);
        assert_eq!(ui.viewport.zoom, zoom_stop(9));
        assert_eq!(ui.step_zoom(ZoomStep::Reset), ZoomChange::Moved);
        assert_eq!(ui.viewport.zoom, Scale::<Doc, View>::ONE);
        // A factor between two presets steps to the nearer one on its side.
        let _ = ui.zoom_to(Scale::<Doc, View>::positive(1.05));
        assert_eq!(ui.step_zoom(ZoomStep::Out), ZoomChange::Moved);
        assert_eq!(ui.viewport.zoom, Scale::<Doc, View>::ONE);
        for _ in 0..20 {
            let _ = ui.step_zoom(ZoomStep::Out);
        }
        assert_eq!(ui.viewport.zoom, zoom_stop(0));
        assert_eq!(ui.step_zoom(ZoomStep::Out), ZoomChange::Same);
    }

    /// The text at the top of the canvas stays there across a zoom. The first
    /// line of a document read from its top stays in view.
    #[test]
    fn a_zoom_keeps_the_top_of_the_canvas_in_place() {
        let mut ui = a_view(50, 1200.0);
        ui.viewport.scroll_y = Px::<Doc>::new(10_000.0);
        let _ = ui.zoom_to(Scale::<Doc, View>::positive(2.0));
        assert_eq!(ui.viewport.scroll_y, Px::<Doc>::new(10_000.0));
        let _ = ui.zoom_to(Scale::<Doc, View>::positive(0.5));
        assert_eq!(ui.viewport.scroll_y, Px::<Doc>::new(10_000.0));
        let mut short = a_view(1, 1200.0);
        let _ = short.zoom_to(Scale::<Doc, View>::positive(2.0));
        assert_eq!(short.viewport.scroll_y, Px::<Doc>::ZERO);
    }

    /// `PROSE-UI-298`: Fit to window zooms a page to the width of the canvas,
    /// less a band of ground on each side. The zoom stays inside the range,
    /// and nothing moves before a layout.
    #[test]
    fn fit_to_window_fills_the_width_less_the_ground() {
        let mut ui = a_view(3, 1000.0);
        assert_eq!(ui.fit_to_window(), ZoomChange::Moved);
        let expected = (1000.0 - 2.0 * crate::view::column::FIT_GROUND.get()) / 816.0;
        assert!((ui.viewport.zoom.get() - f64::from(expected)).abs() < 1e-6);
        let mut narrow = a_view(3, 120.0);
        let _ = narrow.fit_to_window();
        assert_eq!(narrow.viewport.zoom, ZOOM_RANGE.floor(), "the floor holds");
        let mut empty = ProseUiState::default();
        empty.resize(Px::<View>::new(1000.0), Px::<View>::new(900.0));
        assert_eq!(empty.fit_to_window(), ZoomChange::Same);
    }

    /// `PROSE-UI-299`: the first layout of a page wider than its canvas
    /// fits the width, once. A canvas that holds the page keeps a hundred
    /// per cent.
    #[test]
    fn a_narrow_canvas_fits_the_first_layout_and_no_later_one() {
        let mut phone = a_view(1, 370.0);
        phone.fit_on_open();
        let fitted = phone.viewport.zoom;
        assert!(fitted < Scale::<Doc, View>::ONE, "{fitted:?}");
        let _ = phone.zoom_to(Scale::<Doc, View>::ONE);
        phone.fit_on_open();
        assert_eq!(
            phone.viewport.zoom,
            Scale::<Doc, View>::ONE,
            "a later layout never zooms"
        );
        let mut desktop = a_view(1, 1000.0);
        desktop.fit_on_open();
        assert_eq!(desktop.viewport.zoom, Scale::<Doc, View>::ONE);
    }

    /// `PROSE-UI-297`: hidden page breaks close the gutter, so the sheets
    /// touch and the column is shorter by one gutter per break. The toggle
    /// back restores it.
    #[test]
    fn hidden_page_breaks_close_the_gutter_between_the_sheets() {
        use crate::view::column::{GUTTER, PageBreaks};
        let layout = PageLayout {
            page_width: Px::<Doc>::new(816.0),
            page_height: Px::<Doc>::new(1056.0),
            page_count: Len::<Page>::new(3),
            ..PageLayout::default()
        };
        let shown = PageColumn::with_breaks(&layout, PageBreaks::Shown);
        let hidden = PageColumn::with_breaks(&layout, PageBreaks::Hidden);
        assert_eq!(shown, PageColumn::of(&layout));
        assert_eq!(hidden.gutter, Px::<Doc>::ZERO);
        assert_eq!(shown.total_height - hidden.total_height, GUTTER * 2.0);
        assert_eq!(
            hidden.page_top_y(Pos::<Page>::new(1)),
            hidden.page_top_y(Pos::<Page>::ZERO) + Px::<Doc>::new(1056.0)
        );
        let mut ui = ProseUiState::default();
        assert_eq!(ui.set_page_breaks(PageBreaks::Hidden), ZoomChange::Moved);
        assert_eq!(ui.set_page_breaks(PageBreaks::Hidden), ZoomChange::Same);
        assert_eq!(PageBreaks::Hidden.toggled(), PageBreaks::Shown);
    }

    /// `CHROME-278`, `ZOOM-007`, `ZOOM-010`: a zoom to the selection fits
    /// the selected lines in the height of the canvas, inside the range. It
    /// stays no wider than the page fits its width. The first line
    /// lands at the top, and the selection stays. No selection moves nothing.
    #[test]
    fn a_zoom_to_the_selection_fits_its_lines_and_keeps_it() {
        let (_, shaped) = crate::view::tests::laid_out(40, 20);
        let mut ui = ProseUiState::default();
        ui.resize(Px::<View>::new(1200.0), Px::<View>::new(900.0));
        ui.apply_layout(shaped);
        assert_eq!(ui.zoom_to_selection(), ZoomChange::Same, "no selection");
        let blocks: Vec<_> = ui
            .shaped
            .layout
            .blocks
            .iter()
            .filter(|block| !ui.shaped.blocks[&block.block_id].data().is_empty())
            .map(|block| crate::events::block_id(block.block_id))
            .collect();
        for (first, last) in [(3, 3), (5, 6), (2, 12)] {
            let (Some(&from), Some(&to)) = (blocks.get(first), blocks.get(last)) else {
                panic!("the document holds the blocks");
            };
            ui.cursor = Some(crate::message::CursorPosition {
                block_id: to,
                offset: Pos::new(10),
                anchor: Some((from, Pos::new(2))),
            });
            let _ = ui.zoom_to(Scale::<Doc, View>::ONE);
            let selection = ui.selection();
            let (top, bottom) = ui.selection_span().expect("the layout carries it");
            let _ = ui.zoom_to_selection();
            assert_eq!(ui.selection(), selection, "the selection stays");
            let zoom = ui.viewport.zoom;
            assert!(zoom >= ZOOM_RANGE.floor() && zoom <= ZOOM_RANGE.ceiling());
            let fit = ui.column.fit_width(&ui.viewport).expect("a layout");
            assert!(
                zoom <= fit || zoom == ZOOM_RANGE.floor(),
                "{zoom:?} over {fit:?}"
            );
            let tall = (bottom - top).get() * ui.viewport.scale();
            assert!(
                tall <= ui.viewport.height.get() + 1e-3 || zoom == ZOOM_RANGE.floor(),
                "{tall} at {zoom:?}"
            );
            let scrolled = ui.column.clamp_scroll(&ui.viewport, top);
            assert_eq!(ui.viewport.scroll_y, scrolled, "the first line at the top");
        }
    }
}
