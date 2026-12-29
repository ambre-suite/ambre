//! The charts and the pictures of a printed sheet (`CHART-025`). Each stands
//! over the cells it covers, so one across a page edge is cut there as the
//! cells are.

use ambre_bus::interop::Occurrences;
use ambre_chart::{ChartInks, Laid, Shaper};
use ambre_core::index::Span;
use ambre_core::{Count, PrintUnit, Pt, Scale, Size, Surface, View};
use ambre_draw::{Affine, DrawSurface, FontContext, LayoutContext, ParleyBrush, Rect};

use super::floating::PrintedFiles;
use super::print::{PageCut, PrintArea};
use super::*;
use crate::message::{FloatingBody, FloatingView, MediaFailure, PageSetup, PictureShown};
use crate::render::{
    PictureInks, SheetAxes, draw_chart_on, draw_picture_on, lay_object, object_rect,
};

/// What a page draws of one object.
enum Drawn {
    Chart(Laid),
    Picture(PictureShown),
}

/// The objects of the sheet, from the back to the front, each with the
/// drawing a page first needed.
pub(super) struct PrintedObjects {
    held: Vec<(FloatingView, Option<Drawn>)>,
    files: PrintedFiles,
    /// The pictures a page drew without their file.
    missing: Count<Occurrences>,
    layout_cx: LayoutContext<ParleyBrush>,
}

/// What places the objects on one page.
pub(super) struct ObjectPage<'a> {
    pub(super) cut: &'a PageCut,
    /// The lines of the whole sheet. Those of a page alone would place the
    /// corner of a chart above it wrong.
    pub(super) axes: SheetAxes<'a>,
    pub(super) zoom: Scale<Doc, View>,
    pub(super) setup: PageSetup,
    /// The colours of the page.
    pub(super) palette: &'a ambre_canvas::Palette,
}

impl PrintedObjects {
    pub(super) fn new(views: Vec<FloatingView>, files: PrintedFiles) -> Self {
        Self {
            held: views.into_iter().map(|view| (view, None)).collect(),
            files,
            missing: Count::ZERO,
            layout_cx: LayoutContext::new(),
        }
    }

    /// How many pictures the pages show with no file.
    pub(super) const fn missing(&self) -> Count<Occurrences> {
        self.missing
    }

    /// Draw the objects `page` shows over its cells, below its title row. A
    /// file is read on white, so they take the light colours (`CHART-026`).
    pub(super) fn paint<S: DrawSurface>(
        &mut self,
        surface: &mut S,
        page: &ObjectPage<'_>,
        font_cx: &mut FontContext,
    ) {
        let (axes, cut, zoom) = (&page.axes, page.cut, page.zoom.get());
        let band = |rows: Span<Row>| {
            Rect::new(
                axes.col_x(cut.cols.start).get(),
                axes.row_y(rows.start).get(),
                axes.col_x(cut.cols.end).get(),
                axes.row_y(rows.end).get(),
            )
        };
        let region = band(cut.rows);
        let title = cut
            .title
            .map_or(0.0, |row| band(Span::new(row, row.next())).height());
        let margins = page.setup.margins;
        let left = f64::from(margins.left.to_doc_px().get());
        let top = f64::from(margins.top.to_doc_px().get());
        let area = PrintArea::of(page.setup);
        surface.push_transform(Affine::scale(1.0 / f64::from(Pt::DOC_PX)));
        surface.push_clip(Rect::new(
            left,
            top,
            left + f64::from(area.width.get()),
            top + f64::from(area.height.get()),
        ));
        surface.push_transform(
            Affine::translate((left, top + title * zoom))
                * Affine::scale(zoom)
                * Affine::translate((-region.x0, -region.y0)),
        );
        surface.push_clip(region);
        for (view, drawn) in &mut self.held {
            let at = object_rect(axes, &view.place);
            if at.intersect(region).is_zero_area() {
                continue;
            }
            let drawn = drawn.get_or_insert_with(|| {
                if let FloatingBody::Picture(address) = &view.body {
                    let file = address.as_ref().and_then(|at| self.files.get(at));
                    if file.is_none() {
                        self.missing = self.missing.incremented();
                    }
                    let gone = PictureShown::Failed(MediaFailure::Unavailable);
                    return Drawn::Picture(file.cloned().unwrap_or(gone));
                }
                let side = |side: f64| Px::<Surface>::new(side);
                let mut shaper = Shaper {
                    font_cx: &mut *font_cx,
                    layout_cx: &mut self.layout_cx,
                };
                Drawn::Chart(lay_object(
                    &view.body,
                    Size::new(side(at.width()), side(at.height())),
                    &mut shaper,
                ))
            });
            match (drawn, &view.body) {
                (Drawn::Picture(shown), FloatingBody::Picture(address)) => {
                    let inks = PictureInks::of(page.palette);
                    draw_picture_on(surface, address.as_ref(), shown, at, inks);
                }
                (Drawn::Chart(laid), _) => {
                    let border = page.palette.sheet_border;
                    draw_chart_on(surface, laid, at, &ChartInks::LIGHT, border);
                }
                (Drawn::Picture(_), _) => {}
            }
        }
        surface.pop_clip();
        surface.pop_transform();
        surface.pop_clip();
        surface.pop_transform();
    }
}
