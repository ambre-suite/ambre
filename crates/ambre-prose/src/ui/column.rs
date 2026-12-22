//! The page column and the camera over it
//! (`features/ambre-spec-prose-viewport.md section 2`).
//!
//! Pages of one size, stacked with a fixed gutter, centred across the canvas.
//! Everything here is arithmetic over the layout in force: nothing shapes,
//! nothing reads the document, and nothing is sent.

use crate::message::Page;
use ambre_core::index::{Len, Pos, Span};

use ambre_core::{Doc, Point, Px, View};

use crate::logic::layout::pass::PageLayout;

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

    /// The page that fills most of the canvas, the first one on a tie: the
    /// sheet the vertical ruler measures (`PROSE-UI-447`). `None` for a
    /// layout with no page.
    #[must_use]
    pub fn page_in_view(&self, viewport: &Viewport) -> Option<Pos<Page>> {
        let top = viewport.scroll_y;
        let bottom = top + viewport.visible_height();
        let shown = |page: Pos<Page>| {
            let from = self.page_top_y(page);
            (bottom.min(from + self.page_height) - top.max(from)).max(Px::<Doc>::ZERO)
        };
        self.visible_pages(viewport)?
            .into_iter()
            .fold(None, |best: Option<(Pos<Page>, Px<Doc>)>, page| {
                let height = shown(page);
                match best {
                    Some((_, most)) if most >= height => best,
                    _ => Some((page, height)),
                }
            })
            .map(|(page, _)| page)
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

/// The unit tests of the `column` module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "column_tests.rs"]
mod tests;
