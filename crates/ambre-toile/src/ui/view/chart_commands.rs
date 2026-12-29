//! The commands of a chart: a new one, and a picture of one
//! (`features/ambre-spec-toile-charts.md` section 4).

use ambre_bus::{PictureStep, PictureTarget};
use ambre_chart::{FileCell, SeriesIn};
use ambre_client_core::CellFloat;
use ambre_commands::trf;
use ambre_core::{Bounded, Validated};

use super::{ElementKind, ToileCommand, ToileView, ToolOutcome};
use crate::message::{ChartContent, ChartPicture, InitContent, NEW_CHART, ToileExport};
use crate::ui::menu::lone_chart;
use crate::ui::menu_bar::COPY_CHART_PICTURE;

/// The values a new chart shows, for the user to type over. A chart with no
/// value draws nothing, so the kinds would all look the same.
fn first_values() -> ChartContent {
    let text = |text: String| FileCell::Text(Validated::new(text));
    let figure =
        |value: f64| Bounded::<CellFloat>::new(value).map_or(FileCell::Empty, FileCell::Number);
    let mut cells = vec![vec![
        FileCell::Empty,
        text(trf!("Series {number}", number = 1)),
        text(trf!("Series {number}", number = 2)),
    ]];
    for (number, values) in [(1, [4.0, 2.0]), (2, [3.0, 4.0]), (3, [5.0, 3.0])] {
        let mut row = vec![text(trf!("Label {number}", number = number))];
        row.extend(values.map(figure));
        cells.push(row);
    }
    ChartContent {
        series_in: SeriesIn::Columns,
        cells,
        ..ChartContent::default()
    }
}

impl ToileView {
    /// Put a chart in the middle of the view and select it, so its panel
    /// opens on the values (`TOILE-UI-613`).
    pub(super) fn insert_chart(&mut self) {
        if self.present.is_presenting() {
            return;
        }
        let size = kurbo::Size::new(NEW_CHART.width.get(), NEW_CHART.height.get());
        let middle = self.cam.screen_to_world() * (self.cam.size / 2.0).to_vec2().to_point();
        self.apply_outcome(ToolOutcome::Command(ToileCommand::CreateElement {
            kind: ElementKind::Chart,
            at: middle - size.to_vec2() / 2.0,
            size,
            content: InitContent::Chart(Box::new(first_values())),
            fill: None,
            correlate: None,
        }));
    }

    /// Ask for the picture of the selected chart (`CHART-048`). It writes
    /// nothing, so a reader may ask too (`CHART-049`).
    pub(super) fn take_picture(&mut self, id: ambre_core::StaticKey<ambre_core::Commands>) {
        let chart = lone_chart(&self.selection, &self.selection_data).cloned();
        let Some(chart) = chart else {
            return;
        };
        let ticket = (id == COPY_CHART_PICTURE).then(|| self.copies.ticket());
        let sent = self.send_edit(ToileCommand::export(ToileExport::Picture(ChartPicture {
            chart,
            to: ticket.map_or(PictureTarget::File, PictureTarget::Clipboard),
            language: ambre_commands::shown_locale(),
        })));
        if let Some(ticket) = ticket.filter(|_| sent) {
            self.copies.asked(ticket);
            self.picture_steps.push(PictureStep::Asked(ticket));
        }
    }
}
