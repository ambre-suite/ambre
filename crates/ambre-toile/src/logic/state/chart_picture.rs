//! One chart of the board as a picture (`CHART-048`): its page, and the answer
//! of the converter thread that fills its pixels.

use ambre_bus::PictureTarget;
use ambre_bus::interop::{Direction, ExportedFile, FileFormat, InteropAnswer, InteropError};
use ambre_canvas::Theme;
use ambre_chart::ChartPage;
use ambre_client_core::{ExportExtension, ExportFilename};
use ambre_convert::{Conversion, ConvertError, Converted, RASTER_EDGE};
use ambre_core::id::{Element, Id};
use ambre_core::{Px, Size, StopCause, Surface};
use ambre_draw::FontContext;

use super::ToileState;
use super::file_jobs::ToileFileJob;
use crate::logic::command::{ToileEvent, ToileOutcome};
use crate::message::{
    BoardChart, ChartPicture, DisplayElement, DisplayGeom, ToileReport, chart_sheet,
};
use crate::ui::walk::{board_inks, lay_chart};

impl ToileState {
    /// Record one chart, and owe the converter thread its pixels. A picture is
    /// read on white, so it takes the light colours (`CHART-026`), or the ones
    /// of the ground the user picked. It holds the chart alone, unturned.
    ///
    /// # Errors
    ///
    /// The chart is gone, or its box leaves no room for a pixel.
    pub fn picture_start(
        &mut self,
        picture: &ChartPicture,
        font_cx: &mut FontContext,
    ) -> Result<(), StopCause> {
        let element = self.display_element(&picture.chart);
        let element = element.ok_or(StopCause::SourceGone)?;
        let DisplayGeom::Chart(chart) = &element.geom else {
            return Err(StopCause::SourceGone);
        };
        // The words of a chart leave in the language the user reads.
        ambre_commands::show_locale(picture.language);
        let page = page_of(&element, chart, font_cx).ok_or(StopCause::NothingToConvert)?;
        let title = chart.choices.look.title.as_ref();
        self.file_jobs.ask(
            ambre_bus::next_request(),
            Conversion::WritePng {
                document: Box::new(page.document),
                size: page.size,
            },
            ToileFileJob::WritePicture {
                to: picture.to,
                filename: ExportFilename::from_title(
                    title.map_or("", |title| title.as_str()),
                    "chart",
                    ExportExtension::Png,
                ),
            },
        );
        Ok(())
    }

    /// The drawing of the chart `id` in the light colours. `None` for an
    /// element that is no chart, or a box with no room for a pixel.
    pub(super) fn chart_page(
        &self,
        id: &Id<Element>,
        font_cx: &mut FontContext,
    ) -> Option<ChartPage> {
        let element = self.display_element(id)?;
        match &element.geom {
            DisplayGeom::Chart(chart) => page_of(&element, chart, font_cx),
            _ => None,
        }
    }
}

/// `chart` alone, unturned, in the light colours (`CHART-026`).
fn page_of(
    element: &DisplayElement,
    chart: &BoardChart,
    font_cx: &mut FontContext,
) -> Option<ChartPage> {
    let side = |side: f64| Px::<Surface>::new(side);
    let of = element.bounds.size();
    let inks = board_inks(&element.style, Theme::Light.palette());
    ChartPage::record(
        Size::new(side(of.width), side(of.height)),
        chart_sheet(of),
        RASTER_EDGE,
        &inks,
        font_cx,
        |sheet, shaper| lay_chart(chart, sheet, shaper),
    )
}

/// What a refused picture answers: the reason, and the end of the copy that
/// waits for it (`UI-THREAD-095`).
#[must_use]
pub fn picture_stopped(to: PictureTarget, cause: StopCause) -> ToileOutcome {
    let mut outcome = ToileState::interop_failed(Direction::Export, InteropError::Stopped(cause));
    if let PictureTarget::Clipboard(ticket) = to {
        outcome.display.push(ToileEvent::Picture(ticket, None));
    }
    outcome
}

/// The picture the module filled, for the clipboard or as a file, or why there
/// is none.
pub(super) fn picture_written(
    answer: Result<Converted, ConvertError>,
    to: PictureTarget,
    filename: ExportFilename,
) -> ToileOutcome {
    let data = match answer {
        Ok(Converted::File(data)) => data,
        Ok(_) => return picture_stopped(to, StopCause::ConverterAnswered),
        Err(error) => return picture_stopped(to, error.stop_cause()),
    };
    ToileOutcome::display_only(vec![match to {
        PictureTarget::Clipboard(ticket) => ToileEvent::Picture(ticket, Some(data)),
        PictureTarget::File => ToileEvent::Interop(InteropAnswer::ExportReady {
            file: ExportedFile {
                filename,
                media_type: ambre_core::MediaType::from("image/png"),
                data,
            },
            report: ToileReport::new(Direction::Export, FileFormat::Image),
        }),
    }])
}

/// The unit tests of this module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "chart_picture_tests.rs"]
mod tests;
