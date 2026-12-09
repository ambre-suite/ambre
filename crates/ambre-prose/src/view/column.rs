//! The page column and the camera over it
//! (`features/ambre-spec-prose-viewport.md section 2`).
//!
//! Pages of one size, stacked with a fixed gutter, centred across the canvas.
//! Everything here is arithmetic over the layout in force: nothing shapes,
//! nothing reads the document, and nothing is sent.

use crate::message::Page;
use ambre_core::index::{Len, Pos, Span};

use ambre_core::{Doc, Point, Px, View};

use crate::layout::pass::PageLayout;

/// The gap between two pages, in document pixels.
pub const GUTTER: Px<Doc> = Px::<Doc>::new(24.0);
/// The ground above the first page and below the last, in document pixels.
/// The first page never touches the top of the canvas, under the header and
/// the ruler (`PROSE-UI-256`).
pub const INSET: Px<Doc> = Px::<Doc>::new(32.0);
/// The ground a fitted page leaves on each side, in screen pixels: the
/// pages never touch the edges of the canvas (`PROSE-UI-298`).
pub const FIT_GROUND: Px<View> = Px::<View>::new(16.0);

/// Whether this user sees the breaks between the pages. View state alone: the
/// status bar toggles it, it writes nothing and no peer sees it
/// (`PROSE-UI-297`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PageBreaks {
    /// The sheets stand apart, a gutter of ground between two of them.
    #[default]
    Shown,
    /// The sheets touch: the page reads as one continuous column.
    Hidden,
}

impl PageBreaks {
    /// The other state, which the toggle of the status bar picks.
    #[must_use]
    pub fn toggled(self) -> Self {
        match self {
            Self::Shown => Self::Hidden,
            Self::Hidden => Self::Shown,
        }
    }

    /// The gap this state leaves between two sheets.
    #[must_use]
    pub fn gutter(self) -> Px<Doc> {
        match self {
            Self::Shown => GUTTER,
            Self::Hidden => Px::<Doc>::ZERO,
        }
    }
}

/// Where the reader is looking. Local, and never sent (`PROSE-UI-010`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    /// From the top of the column, in document pixels.
    pub scroll_y: Px<Doc>,
    /// How far the canvas's left edge sits past the page's, in document
    /// pixels. Zero while the page fits the canvas, which centres it
    /// (`PROSE-UI-026`, `PROSE-UI-125`).
    pub scroll_x: Px<Doc>,
    /// The canvas, in screen pixels.
    pub width: Px<View>,
    pub height: Px<View>,
    /// One at a hundred per cent.
    pub zoom: ambre_core::Scale<ambre_core::Doc, ambre_core::View>,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            scroll_y: Px::<Doc>::ZERO,
            scroll_x: Px::<Doc>::ZERO,
            width: Px::<View>::ZERO,
            height: Px::<View>::ZERO,
            zoom: ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::ONE,
        }
    }
}

impl Viewport {
    /// The zoom a conversion divides by. The factor is positive and finite.
    /// One that an `f32` cannot hold reads as a hundred per cent, so nothing
    /// divides by zero. Clamping the zoom into a range lands with the "One
    /// zoom model" Story (`ambre-roadmap.md` E8).
    #[must_use]
    pub fn scale(&self) -> f32 {
        let zoom = self.zoom.get() as f32;
        if zoom.is_finite() && zoom > 0.0 {
            zoom
        } else {
            1.0
        }
    }

    /// How much of a page's width the canvas shows, in document pixels.
    #[must_use]
    pub fn visible_width(&self) -> Px<Doc> {
        Px::<Doc>::new((self.width.get() / self.scale()).max(0.0))
    }

    /// How much of the column the canvas shows, in document pixels.
    #[must_use]
    pub fn visible_height(&self) -> Px<Doc> {
        Px::<Doc>::new((self.height.get() / self.scale()).max(0.0))
    }
}

/// A point of the document, resolved to the page it falls on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DocPos {
    OnPage {
        page: Pos<Page>,
        x_in_page: Px<Doc>,
        y_in_page: Px<Doc>,
    },
    /// The layout has no page at all.
    Empty,
}

/// The geometry of the page column, rebuilt from each layout applied
/// (`PROSE-UI-131`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PageColumn {
    pub page_width: Px<Doc>,
    pub page_height: Px<Doc>,
    pub gutter: Px<Doc>,
    /// The ground above the first page and below the last.
    pub inset: Px<Doc>,
    /// Zero until a layout has arrived.
    pub page_count: Len<Page>,
    pub total_height: Px<Doc>,
}

impl PageColumn {
    /// The column a layout describes, its page breaks shown.
    #[must_use]
    pub fn of(layout: &PageLayout) -> Self {
        Self::with_breaks(layout, PageBreaks::Shown)
    }

    /// The column a layout describes, with the gap `breaks` leaves between
    /// two sheets (`PROSE-UI-297`).
    #[must_use]
    pub fn with_breaks(layout: &PageLayout, breaks: PageBreaks) -> Self {
        let page_height = layout.page_height.max(Px::<Doc>::ZERO);
        let count = layout.page_count.get() as f32;
        // A flow is one sheet: its slices touch, whatever the toggle
        // (`PROSE-UI-355`).
        let gutter = if layout.flow.is_some() {
            Px::<Doc>::ZERO
        } else {
            breaks.gutter()
        };
        let total_height = if layout.page_count.is_zero() {
            Px::<Doc>::ZERO
        } else {
            INSET * 2.0 + page_height * count + gutter * (count - 1.0)
        };
        Self {
            page_width: layout.page_width.max(Px::<Doc>::ZERO),
            page_height,
            gutter,
            inset: INSET,
            page_count: layout.page_count,
            total_height,
        }
    }

    /// The zoom at which a page fills the width of `viewport`, less a band
    /// of ground on each side (`PROSE-UI-298`). `None` before a layout, or
    /// on a canvas with no width.
    #[must_use]
    pub fn fit_width(&self, viewport: &Viewport) -> Option<ambre_core::Scale<Doc, View>> {
        let room = viewport.width.get() - FIT_GROUND.get() * 2.0;
        let page = self.page_width.get();
        (room > 0.0 && page > 0.0)
            .then(|| ambre_core::Scale::<Doc, View>::new(f64::from(room / page)))
            .flatten()
    }

    fn stride(&self) -> Px<Doc> {
        self.page_height + self.gutter
    }

    /// Where a page starts, from the top of the column.
    #[must_use]
    pub fn page_top_y(&self, page: Pos<Page>) -> Px<Doc> {
        self.inset + self.stride() * page.get() as f32
    }

    /// The last offset the column scrolls to: its bottom at the canvas's.
    #[must_use]
    pub fn max_scroll(&self, viewport: &Viewport) -> Px<Doc> {
        (self.total_height - viewport.visible_height()).max(Px::<Doc>::ZERO)
    }

    /// An offset brought inside the column (`PROSE-UI-025`). One that is not a
    /// number goes back to the top.
    #[must_use]
    pub fn clamp_scroll(&self, viewport: &Viewport, scroll_y: Px<Doc>) -> Px<Doc> {
        if scroll_y.get().is_nan() {
            return Px::<Doc>::ZERO;
        }
        scroll_y.clamp(Px::<Doc>::ZERO, self.max_scroll(viewport))
    }

    /// The last horizontal offset: the page's right edge at the canvas's.
    /// Zero while the page fits the canvas.
    #[must_use]
    pub fn max_scroll_x(&self, viewport: &Viewport) -> Px<Doc> {
        (self.page_width - viewport.visible_width()).max(Px::<Doc>::ZERO)
    }

    /// A horizontal offset brought inside the page (`PROSE-UI-251`). One that
    /// is not a number goes back to the left edge.
    #[must_use]
    pub fn clamp_scroll_x(&self, viewport: &Viewport, scroll_x: Px<Doc>) -> Px<Doc> {
        if scroll_x.get().is_nan() {
            return Px::<Doc>::ZERO;
        }
        scroll_x.clamp(Px::<Doc>::ZERO, self.max_scroll_x(viewport))
    }

    /// The page a column offset belongs to, and the offset within it.
    ///
    /// An offset in a gutter goes to the nearer of the two page edges
    /// (`PROSE-UI-124`). One above or below the column, the inset included,
    /// goes to the edge of the first or the last page. `None` only for a layout with no page
    /// (`PROSE-UI-022`).
    #[must_use]
    pub fn doc_y_to_page(&self, doc_y: Px<Doc>) -> Option<(Pos<Page>, Px<Doc>)> {
        let last = self.page_count.last()?;
        let stride = self.stride();
        let below_inset = doc_y - self.inset;
        if doc_y.get().is_nan() || below_inset <= Px::<Doc>::ZERO || stride <= Px::<Doc>::ZERO {
            return Some((Pos::<Page>::ZERO, Px::<Doc>::ZERO));
        }
        let index = (below_inset / stride).floor();
        if index >= last.get() as f32 {
            let within = (doc_y - self.page_top_y(last)).min(self.page_height);
            return Some((last, within));
        }
        // `index` is below `last`, so it fits a page index.
        let page = Pos::<Page>::new(index as u32);
        let within = doc_y - self.page_top_y(page);
        if within <= self.page_height {
            return Some((page, within));
        }
        let past_bottom = within - self.page_height;
        if past_bottom * 2.0 <= self.gutter {
            Some((page, self.page_height))
        } else {
            Some((page.next(), Px::<Doc>::ZERO))
        }
    }

    /// The pages the canvas shows, first to last. `None` for a layout with no
    /// page; never inverted, and never a page the layout lacks
    /// (`PROSE-UI-021`, `PROSE-UI-123`).
    #[must_use]
    pub fn visible_pages(&self, viewport: &Viewport) -> Option<Span<Page>> {
        let top = viewport.scroll_y;
        let (first, _) = self.doc_y_to_page(top)?;
        let (last, _) = self.doc_y_to_page(top + viewport.visible_height())?;
        Some(first.min(last).through(last.max(first)))
    }

    /// The pages a frame builds: the visible ones and one more on each side,
    /// and never the whole document (`PROSE-UI-007`).
    #[must_use]
    pub fn built_pages(&self, viewport: &Viewport) -> Option<Span<Page>> {
        let visible = self.visible_pages(viewport)?;
        let last = self.page_count.last()?;
        let first = visible.start - Len::<Page>::ONE;
        let end = visible.last()?.next().min(last);
        Some(first.through(end))
    }

    /// The left edge of the column on the canvas, in screen pixels. A page
    /// that fits is centred (`PROSE-UI-026`). A wider one starts at the
    /// horizontal offset, so its whole width can be reached (`PROSE-UI-251`).
    #[must_use]
    pub fn left(&self, viewport: &Viewport) -> Px<View> {
        let scale = viewport.scale();
        let spare = viewport.width.get() - self.page_width.get() * scale;
        if spare >= 0.0 {
            return Px::<View>::new(spare / 2.0);
        }
        let past = self.clamp_scroll_x(viewport, viewport.scroll_x);
        Px::<View>::new(-past.get() * scale)
    }

    /// A point of a page as a canvas point, the inverse of
    /// [`Self::screen_to_doc`] for a point on a page (`PROSE-UI-023`).
    #[must_use]
    pub fn doc_to_screen(
        &self,
        viewport: &Viewport,
        page: Pos<Page>,
        x_in_page: Px<Doc>,
        y_in_page: Px<Doc>,
    ) -> Point<Px<View>> {
        let scale = viewport.scale();
        let doc_y = self.page_top_y(page) + y_in_page - viewport.scroll_y;
        Point::new(
            self.left(viewport) + Px::<View>::new(x_in_page.get() * scale),
            Px::<View>::new(doc_y.get() * scale),
        )
    }
    /// Whether a canvas point lies on a sheet, and not on the ground around
    /// the sheets or in a gap between two of them (`PROSE-UI-327`).
    #[must_use]
    pub fn on_sheet(&self, viewport: &Viewport, at: Point<Px<View>>) -> bool {
        let scale = viewport.scale();
        if self.page_count.is_zero() || scale <= 0.0 {
            return false;
        }
        let x = (at.x - self.left(viewport)).get() / scale;
        if !(0.0..=self.page_width.get()).contains(&x) {
            return false;
        }
        let doc_y = Px::<Doc>::new(at.y.get() / scale) + viewport.scroll_y;
        let below_inset = doc_y - self.inset;
        let stride = self.stride();
        if below_inset < Px::<Doc>::ZERO || stride <= Px::<Doc>::ZERO {
            return false;
        }
        let index = (below_inset / stride).floor();
        if index >= self.page_count.get() as f32 {
            return false;
        }
        let within = below_inset - stride * index;
        within <= self.page_height
    }

    /// A canvas point as a point of the document.
    #[must_use]
    pub fn screen_to_doc(&self, viewport: &Viewport, at: Point<Px<View>>) -> DocPos {
        let scale = viewport.scale();
        let doc_y = Px::<Doc>::new(at.y.get() / scale) + viewport.scroll_y;
        match self.doc_y_to_page(doc_y) {
            Some((page, y_in_page)) => DocPos::OnPage {
                page,
                x_in_page: Px::<Doc>::new((at.x - self.left(viewport)).get() / scale),

                y_in_page,
            },
            None => DocPos::Empty,
        }
    }
}

#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// `PROSE-UI-327`: a point on a sheet is on it. The ground beside the
    /// sheet, above the first one and between two is on none.
    #[test]
    fn a_point_on_the_ground_around_the_sheets_is_on_no_sheet() {
        let column = column(2);
        let viewport = Viewport {
            width: Px::<View>::new(1000.0),
            height: Px::<View>::new(800.0),
            ..Viewport::default()
        };
        let left = column.left(&viewport).get();
        let top = column.page_top_y(Pos::<Page>::ZERO).get();
        assert!(column.on_sheet(&viewport, point(left + 10.0, top + 10.0)));
        assert!(
            !column.on_sheet(&viewport, point(left - 10.0, top + 10.0)),
            "beside"
        );
        assert!(
            !column.on_sheet(&viewport, point(left + 10.0, top - 10.0)),
            "above"
        );
        let gap = column.page_top_y(Pos::<Page>::new(1)).get() - column.gutter.get() / 2.0;
        assert!(
            !column.on_sheet(&viewport, point(left + 10.0, gap)),
            "between"
        );
    }

    fn point(x: f32, y: f32) -> Point<Px<View>> {
        Point::new(
            ambre_core::Px::<ambre_core::View>::new(x),
            ambre_core::Px::<ambre_core::View>::new(y),
        )
    }

    fn column(pages: u32) -> PageColumn {
        PageColumn::of(&PageLayout {
            page_width: Px::<Doc>::new(800.0),
            page_height: Px::<Doc>::new(1000.0),
            page_count: Len::<Page>::new(pages),
            ..PageLayout::default()
        })
    }

    fn viewport(scroll_y: f32, height_px: f32, zoom: f32) -> Viewport {
        Viewport {
            scroll_y: Px::<Doc>::new(scroll_y),
            scroll_x: Px::<Doc>::ZERO,
            width: Px::<View>::new(1200.0),
            height: Px::<View>::new(height_px),
            zoom: ambre_core::Scale::<ambre_core::Doc, ambre_core::View>::positive(f64::from(zoom)),
        }
    }

    proptest! {
        /// `PROSE-UI-023`: a page point and its canvas point map to each other
        /// both ways, up to `f32` rounding. It holds at every zoom, offset and
        /// width, a page wider than the canvas included.
        #[test]
        fn a_page_point_and_its_screen_point_map_to_each_other(
            pages in 1u32..200,
            page in 0u32..200,
            x in 0.0f32..800.0,
            y in 0.0f32..1000.0,
            scroll_y in 0.0f32..250_000.0,
            scroll_x in -100.0f32..900.0,
            width in 50.0f32..3000.0,
            zoom in 0.25f32..4.0,
        ) {
            let column = column(pages);
            let mut view = viewport(0.0, 900.0, zoom);
            view.width = Px::<View>::new(width);
            view.scroll_y = column.clamp_scroll(&view, Px::<Doc>::new(scroll_y));
            view.scroll_x = column.clamp_scroll_x(&view, Px::<Doc>::new(scroll_x));
            let page = Pos::<Page>::new(page % pages);
            let screen = column.doc_to_screen(&view, page, Px::<Doc>::new(x), Px::<Doc>::new(y));
            let DocPos::OnPage { page: back, x_in_page, y_in_page } = column.screen_to_doc(&view, screen) else {
                return Err(TestCaseError::fail("a page point resolved to no page"));
            };
            // A few `f32` steps of the largest offset the sums carry.
            let largest = view.scroll_y.get() + column.page_top_y(page).get() + 1000.0;
            let grain = 8.0 * f32::EPSILON * largest / zoom.min(1.0);
            let dy = column.page_top_y(back).get() + y_in_page.get() - column.page_top_y(page).get() - y;
            prop_assert!(dy.abs() <= grain, "y off by {dy}");
            prop_assert!((x_in_page.get() - x).abs() <= 1e-3, "x {x} came back {x_in_page:?}");
            let again = column.doc_to_screen(&view, back, x_in_page, y_in_page);
            prop_assert!((again.x - screen.x).get().abs() <= 1e-2 * zoom);
            prop_assert!((again.y - screen.y).get().abs() <= grain * zoom * 2.0);
        }

        #[test]
        fn the_visible_range_is_never_inverted_and_names_only_pages_the_layout_has(
            pages in 0u32..40,
            scroll in -5000.0f32..60000.0,
            height in 0.0f32..4000.0,
            zoom in 0.1f32..5.0,
        ) {
            let column = column(pages);
            let range = column.visible_pages(&viewport(scroll, height, zoom));
            match range {
                None => prop_assert_eq!(pages, 0),
                Some(range) => {
                    prop_assert!(!range.is_empty());
                    prop_assert!(range.end.get() <= pages);
                }
            }
        }

        #[test]
        fn every_position_resolves_to_a_page_unless_there_is_none(
            pages in 0u32..40,
            doc_y in -5000.0f32..60000.0,
        ) {
            let column = column(pages);
            match column.doc_y_to_page(Px::<Doc>::new(doc_y)) {
                None => prop_assert_eq!(pages, 0),
                Some((page, within)) => {
                    prop_assert!(page.get() < pages);
                    prop_assert!((0.0..=column.page_height.get()).contains(&within.get()));
                }
            }
        }

        #[test]
        fn a_frame_builds_the_visible_pages_and_one_more_on_each_side(
            pages in 1u32..200,
            scroll in 0.0f32..300000.0,
            height in 0.0f32..3000.0,
        ) {
            let column = column(pages);
            let view = viewport(scroll, height, 1.0);
            let visible = column.visible_pages(&view).expect("a page");
            let built = column.built_pages(&view).expect("a page");
            prop_assert_eq!(built.start, visible.start - Len::<Page>::ONE);
            prop_assert_eq!(
                built.last().expect("a page").get(),
                (visible.last().expect("a page").get() + 1).min(pages - 1)
            );
            // A canvas of at most three pages builds at most five, whatever
            // the length of the document.
            prop_assert!(built.len().get() <= 6);
        }

        #[test]
        fn a_clamped_offset_stays_inside_the_column(
            pages in 0u32..40,
            scroll in -1.0e7f32..1.0e7,
            height in 0.0f32..4000.0,
        ) {
            let column = column(pages);
            let view = viewport(0.0, height, 1.0);
            let clamped = column.clamp_scroll(&view, Px::<Doc>::new(scroll));
            prop_assert!(clamped >= Px::<Doc>::new(0.0));
            prop_assert!(clamped <= column.max_scroll(&view));
        }
    }

    #[test]
    fn a_position_in_a_gutter_goes_to_the_nearer_page_edge() {
        let column = column(3);
        let bottom = column.page_top_y(Pos::<Page>::ZERO) + column.page_height;
        assert_eq!(
            column.doc_y_to_page(bottom + Px::<Doc>::new(5.0)),
            Some((Pos::<Page>::ZERO, column.page_height))
        );
        let next = column.page_top_y(Pos::<Page>::new(1)).get();
        assert_eq!(
            column.doc_y_to_page(Px::<Doc>::new(next - 5.0)),
            Some((Pos::<Page>::new(1), Px::<Doc>::ZERO))
        );
    }

    /// `PROSE-UI-256`: the first page starts below the ground of the inset,
    /// at every zoom, and the column ends one inset below the last page. A
    /// point on that ground goes to the nearer page edge.
    #[test]
    fn the_first_page_sits_below_an_inset_of_ground() {
        let column = column(3);
        assert_eq!(column.page_top_y(Pos::<Page>::ZERO), INSET);
        let last = column.page_top_y(Pos::<Page>::new(2)) + column.page_height;
        assert_eq!(column.total_height, last + INSET);
        for zoom in [0.5, 1.0, 2.0] {
            let view = viewport(0.0, 800.0, zoom);
            let top =
                column.doc_to_screen(&view, Pos::<Page>::ZERO, Px::<Doc>::ZERO, Px::<Doc>::ZERO);
            assert!(
                (top.y.get() - INSET.get() * zoom).abs() < 1e-3,
                "zoom {zoom}"
            );
        }
        assert_eq!(
            column.doc_y_to_page(INSET / 2.0),
            Some((Pos::<Page>::ZERO, Px::<Doc>::ZERO))
        );
    }

    #[test]
    fn a_layout_with_no_page_resolves_nothing() {
        let column = column(0);
        assert_eq!(column.total_height, Px::<Doc>::new(0.0));
        assert_eq!(column.doc_y_to_page(Px::<Doc>::new(10.0)), None);
        assert_eq!(
            column.screen_to_doc(&viewport(0.0, 600.0, 1.0), point(10.0, 10.0)),
            DocPos::Empty
        );
    }

    #[test]
    fn a_screen_point_lands_on_the_page_drawn_under_it() {
        let column = column(3);
        let view = viewport(column.page_top_y(Pos::<Page>::new(1)).get(), 800.0, 2.0);
        let left = column.left(&view);
        let DocPos::OnPage {
            page,
            x_in_page,
            y_in_page,
        } = column.screen_to_doc(&view, point(left.get() + 100.0, 60.0))
        else {
            panic!("a page is under the point");
        };
        assert_eq!(page, Pos::<Page>::new(1));
        assert!((x_in_page - Px::<Doc>::new(50.0)).abs() < Px::<Doc>::new(1e-3));
        assert!((y_in_page - Px::<Doc>::new(30.0)).abs() < Px::<Doc>::new(1e-3));
    }
}
