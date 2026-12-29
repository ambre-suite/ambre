//! The value of the mark under the pointer, in a bubble beside it
//! (`TRAME-UI-379`).

use ambre_chart::{ChartInks, Shaper};
use ambre_core::id::{Floating, Id};
use ambre_core::{Point, Px, Validated, View};
use ambre_draw::{DrawSurface, FontContext, Rect};

use super::FloatingViews;
use crate::message::FloatingBody;
use crate::render::ChartFigures;
use crate::ui::grid::TrameUiState;
use crate::ui::renderer::Pane;

ambre_core::define_flag! {
    /// Whether the pointer rests on another mark than before.
    pub enum PointedNews {
        Same,
        Changed,
    }
}

/// The mark the pointer rests on.
#[derive(Clone, Debug, PartialEq)]
pub struct Pointed {
    chart: Id<Floating>,
    /// The words of the bubble.
    pub(crate) text: String,
    /// Where the bubble points, from the corner of the chart.
    at: ambre_draw::Point,
    /// The part of the grid the pointer is in.
    pane: Pane,
}

impl FloatingViews {
    /// The mark of the chart `id` under `point`, from the corner of the chart.
    fn mark_at(&self, id: &Id<Floating>, point: ambre_draw::Point, pane: Pane) -> Option<Pointed> {
        let hit = self.laid(id)?.hit(point)?;
        let FloatingBody::Chart(chart) = &self.all().find(|view| view.id == *id)?.body else {
            return None;
        };
        let words = hit.read(&chart.drawing, &ChartFigures::new(&chart.styles))?;
        Some(Pointed {
            chart: id.clone(),
            text: ambre_commands::trf!(
                "{name}: {value}",
                name = words.name.as_str(),
                value = words.value.as_str()
            ),
            at: hit.at,
            pane,
        })
    }
}

impl TrameUiState {
    /// The mark under `at`, when a chart shows it there.
    #[must_use]
    pub(crate) fn mark_under(&self, at: Point<Px<View>>) -> Option<Pointed> {
        let (view, _, _) = self.floating_at(at)?;
        let (pane, point) = self.sheet_point(at)?;
        let corner = self.floating_rect(view).origin();
        let from = (point - corner).to_point();
        self.floating.mark_at(&view.id, from, pane)
    }

    /// Draw the bubble of the mark the pointer rests on, over the grid.
    pub(crate) fn draw_mark_tip<S: DrawSurface>(
        &mut self,
        surface: &mut S,
        inks: &ChartInks,
        font_cx: &mut FontContext,
    ) {
        let Some(pointed) = self.floating.pointed().cloned() else {
            return;
        };
        let Some(view) = self.floating.all().find(|view| view.id == pointed.chart) else {
            return;
        };
        let rect = self.floating_rect(view);
        let at = pointed.pane.camera(self) * (rect.origin() + pointed.at.to_vec2());
        let room = Rect::new(
            self.header_w().get(),
            self.header_h().get(),
            self.canvas_width.get(),
            self.grid_bottom().get(),
        );
        let mut shaper = Shaper {
            font_cx,
            layout_cx: self.floating.layout_cx(),
        };
        let tip = shaper.tip(Validated::new(pointed.text));
        tip.paint(at, room, inks, surface);
    }
}
