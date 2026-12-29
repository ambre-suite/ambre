//! One chart as a picture (`CHART-048`): its page, and the answer of the
//! converter thread that fills its pixels.

use ambre_bus::interop::{Direction, ExportedFile, FileFormat, InteropAnswer};
use ambre_chart::{ChartInks, Shaper};
use ambre_client_core::{ExportExtension, ExportFilename};
use ambre_convert::{Conversion, ConvertError, Converted, RASTER_EDGE};
use ambre_core::{Doc, Image, PrintLength, Px, Scale, Size, StopCause, Surface, View};
use ambre_draw::list::{ListRecorder, PrintDocument, PrintPage, RecorderTables};
use ambre_draw::{Affine, DrawSurface as _, FontContext, LayoutContext};

use crate::logic::interop::FileJob;
use crate::logic::{TrameOutcome, TrameState};
use crate::message::{
    ChartPicture, FloatingBody, PictureTarget, TrameEvent, TrameReport, export_stopped,
};
use crate::render::lay_object;

/// The pixels a picture gives one pixel of the sheet. Twice the screen at
/// 100 % stays sharp on a dense display, as the picture of a board does.
const PICTURE_ZOOM: Scale<Doc, View> = Scale::<Doc, View>::positive(2.0);

impl TrameState {
    /// Record one chart of the active sheet, and owe the converter thread its
    /// pixels. A picture is read on white, so it takes the light colours
    /// (`CHART-026`). It holds the chart alone, without the edge a sheet draws.
    ///
    /// # Errors
    ///
    /// The chart is gone, or its place leaves no room for a pixel.
    pub fn picture_start(
        &mut self,
        picture: &ChartPicture,
        font_cx: &mut FontContext,
    ) -> Result<(), StopCause> {
        // A formula past the window may wait for its value.
        let indices = self.engine_indices();
        self.engine.compute_all_dirty(&indices);
        let views = self.floating_views();
        let view = views.into_iter().find(|view| view.id == picture.chart);
        let view = view.ok_or(StopCause::SourceGone)?;
        let size = view.place.size;
        let (width, height) = (f64::from(size.width.get()), f64::from(size.height.get()));
        if width < 1.0 || height < 1.0 {
            return Err(StopCause::NothingToConvert);
        }
        let edge = f64::from(RASTER_EDGE.get());
        let zoom = PICTURE_ZOOM.get().min(edge / width.max(height));
        let pixels = |side: f64| {
            let side = (side * zoom).round().clamp(1.0, edge);
            Px::<Image>::new(u32::try_from(side as i64).unwrap_or(1))
        };
        let size = Size::new(pixels(width), pixels(height));
        // The page counts its pixels in points, so the module fills the raster
        // one for one.
        let points = |side: Px<Image>| PrintLength::new(side.get() as f32);
        let mut document = PrintDocument::new(PrintPage {
            width: points(size.width),
            height: points(size.height),
        });
        let mut layout_cx = LayoutContext::new();
        let mut shaper = Shaper {
            font_cx,
            layout_cx: &mut layout_cx,
        };
        let side = |side: f64| Px::<Surface>::new(side);
        // The words of a chart leave in the language the user reads.
        ambre_commands::show_locale(picture.language);
        let room = Size::new(side(width), side(height));
        let laid = lay_object(&view.body, room, &mut shaper);
        let mut tables = RecorderTables::default();
        let mut recorder = ListRecorder::new(&mut document, &mut tables);
        recorder.push_transform(Affine::scale(zoom));
        laid.paint(&ChartInks::LIGHT, &mut recorder);
        recorder.pop_transform();
        recorder.finish();
        self.file_jobs.ask(
            ambre_bus::next_request(),
            Conversion::WritePng {
                document: Box::new(document),
                size,
            },
            FileJob::WritePicture {
                to: picture.to,
                filename: self.picture_name(&view.body),
            },
        );
        Ok(())
    }

    /// The name a picture of `body` leaves under: the title of the chart, or
    /// the name of its sheet.
    fn picture_name(&self, body: &FloatingBody) -> ExportFilename {
        let title = match body {
            FloatingBody::Chart(chart) => chart.drawing.look.title.as_ref(),
            FloatingBody::Picture(_) | FloatingBody::Later => None,
        };
        let sheet = self.sheet_title(&self.active_sheet);
        let stem = title.map_or(sheet.as_str(), |title| title.as_str());
        ExportFilename::from_title(stem, "chart", ExportExtension::Png)
    }
}

/// The picture the module filled, for the clipboard or as a file, or why there
/// is none.
pub(in crate::logic) fn picture_written(
    answer: Result<Converted, ConvertError>,
    to: PictureTarget,
    filename: ExportFilename,
) -> TrameOutcome {
    let refused = |cause| export_stopped(Some(to), cause);
    let events = match (answer, to) {
        (Ok(Converted::File(data)), PictureTarget::Clipboard(ticket)) => {
            vec![TrameEvent::Picture(ticket, Some(data))]
        }
        (Ok(Converted::File(data)), PictureTarget::File) => {
            vec![TrameEvent::Interop(InteropAnswer::ExportReady {
                file: ExportedFile {
                    filename,
                    media_type: ambre_core::MediaType::from("image/png"),
                    data,
                },
                report: TrameReport::new(Direction::Export, FileFormat::Image),
            })]
        }
        (Ok(_), _) => refused(StopCause::ConverterAnswered),
        (Err(error), _) => refused(error.stop_cause()),
    };
    TrameOutcome::display_only(events)
}

/// The unit tests of this module.
#[cfg(test)]
#[cfg(not(target_arch = "wasm32"))]
#[path = "picture_tests.rs"]
mod tests;
