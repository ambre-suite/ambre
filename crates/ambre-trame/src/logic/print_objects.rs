//! The charts of a printed sheet (`CHART-025`). Each stands over the cells it
//! covers, so a chart across a page edge is cut there as the cells are.

use ambre_chart::{ChartInks, Laid, Shaper};
use ambre_core::index::Span;
use ambre_core::{PrintUnit, Pt, Scale, Size, Surface, View};
use ambre_draw::{Affine, Color, DrawSurface, FontContext, LayoutContext, ParleyBrush, Rect};

use super::print::{PageCut, PrintArea};
use super::*;
use crate::message::{FloatingView, PageSetup};
use crate::render::{SheetAxes, draw_chart_on, lay_object, object_rect};

/// The objects of the sheet, from the back to the front, each with the
/// drawing a page first needed.
pub(super) struct PrintedObjects {
    held: Vec<(FloatingView, Option<Laid>)>,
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
    /// The colour of the edge of a chart.
    pub(super) border: Color,
}

impl PrintedObjects {
    pub(super) fn new(views: Vec<FloatingView>) -> Self {
        Self {
            held: views.into_iter().map(|view| (view, None)).collect(),
            layout_cx: LayoutContext::new(),
        }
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
        for (view, laid) in &mut self.held {
            let at = object_rect(axes, &view.place);
            if at.intersect(region).is_zero_area() {
                continue;
            }
            let laid = laid.get_or_insert_with(|| {
                let side = |side: f64| Px::<Surface>::new(side);
                let mut shaper = Shaper {
                    font_cx: &mut *font_cx,
                    layout_cx: &mut self.layout_cx,
                };
                lay_object(
                    &view.body,
                    Size::new(side(at.width()), side(at.height())),
                    &mut shaper,
                )
            });
            draw_chart_on(surface, laid, at, &ChartInks::LIGHT, page.border);
        }
        surface.pop_clip();
        surface.pop_transform();
        surface.pop_clip();
        surface.pop_transform();
    }
}
