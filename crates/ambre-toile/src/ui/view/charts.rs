//! The value of a mark of a chart, under the pointer
//! (`features/ambre-spec-toile-charts.md` section 4).

use std::sync::Arc;

use ambre_bus::PictureStep;
use ambre_chart::{ChartInks, Shaper};
use ambre_commands::trf;
use ambre_core::Validated;
use ambre_draw::DrawSurface;

use super::{Consumed, DisplayGeom, Element, FontContext, Id, InputEvent, Point, Rect, ToileView};
use crate::message::SharedChart;
use crate::ui::walk::BoardWords;

/// The mark of a chart the pointer rests on.
#[derive(Clone, Debug)]
pub(super) struct Pointed {
    /// The chart as the pointer met it. The bubble goes when it changes.
    chart: Id<Element>,
    drawn: SharedChart,
    bounds: Rect,
    /// The words of the bubble.
    pub(super) text: String,
    /// Where the bubble points, on the board.
    at: Point,
}

impl ToileView {
    /// The steps of the copies of a chart as a picture since the last frame.
    pub fn take_picture_steps(&mut self) -> Vec<PictureStep> {
        std::mem::take(&mut self.picture_steps)
    }

    /// Say the value of the mark under the pointer, and nothing once the user
    /// presses, scrolls or types (`TOILE-UI-614`).
    pub(super) fn follow_mark(&mut self, ev: &InputEvent, taken: Consumed) -> Consumed {
        let mark = match ev {
            InputEvent::PointerMove { at } if self.panning.is_none() && !self.holds_a_drag() => {
                self.mark_under(super::driver::on_screen(*at))
            }
            _ => None,
        };
        let says = |mark: &Option<Pointed>| mark.as_ref().map(|m| (m.at, m.text.clone()));
        if says(&self.mark) != says(&mark) {
            self.overlay_dirty = true;
        }
        self.mark = mark;
        taken
    }

    /// Whether a gesture of the board holds the pointer.
    fn holds_a_drag(&self) -> bool {
        self.machine.is_active() || self.arrow_drag.is_some()
    }

    /// The mark at `screen`, when a chart shows it there and nothing covers it.
    fn mark_under(&self, screen: Point) -> Option<Pointed> {
        let world = self.cam.screen_to_world() * screen;
        let id = self.element_at(world)?;
        let element = self.find_element(&id)?;
        let DisplayGeom::Chart(chart) = &element.geom else {
            return None;
        };
        let scale = element.bounds.width() / chart.sheet.width.get();
        let turn = element.transform;
        let from = (turn.inverse() * world - element.bounds.origin()) / scale;
        let hit = self.charts.laid(&id)?.hit(from.to_point())?;
        let words = hit.read(&chart.drawing, &BoardWords::new(chart))?;
        Some(Pointed {
            chart: id,
            drawn: Arc::clone(chart),
            bounds: element.bounds,
            text: trf!(
                "{name}: {value}",
                name = words.name.as_str(),
                value = words.value.as_str()
            ),
            at: turn * (element.bounds.origin() + hit.at.to_vec2() * scale),
        })
    }

    /// Whether the board shows the chart as it was when the pointer met `mark`.
    fn still_shows(&self, mark: &Pointed) -> bool {
        self.find_element(&mark.chart).is_some_and(|element| {
            let same =
                matches!(&element.geom, DisplayGeom::Chart(c) if Arc::ptr_eq(c, &mark.drawn));
            same && element.bounds == mark.bounds
        })
    }

    /// Draw the bubble of the mark the pointer rests on, over the board.
    pub(super) fn paint_mark<S: DrawSurface>(&self, surface: &mut S, font_cx: &mut FontContext) {
        let Some(mark) = self.mark.as_ref().filter(|mark| self.still_shows(mark)) else {
            return;
        };
        let inks = match self.theme {
            ambre_canvas::Theme::Light => &ChartInks::LIGHT,
            ambre_canvas::Theme::Dark => &ChartInks::DARK,
        };
        let mut layout_cx = ambre_draw::LayoutContext::new();
        let mut shaper = Shaper {
            font_cx,
            layout_cx: &mut layout_cx,
        };
        let at = self.cam.world_to_screen() * mark.at;
        let room = Rect::from_origin_size(Point::ZERO, self.cam.size);
        let tip = shaper.tip(Validated::new(mark.text.clone()));
        tip.paint(at, room, inks, surface);
    }
}
