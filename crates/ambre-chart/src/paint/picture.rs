//! One chart alone as a picture (`CHART-048`).

use ambre_core::{Image, PrintLength, Px, Size, Surface};
use ambre_draw::list::{ListRecorder, PrintDocument, PrintPage, RecorderTables};
use ambre_draw::{Affine, DrawSurface as _, FontContext, LayoutContext};

use super::inks::ChartInks;
use super::laid::Laid;
use super::text::Shaper;

/// The pixels a picture gives one pixel of the page. Twice the screen at
/// 100 % stays sharp on a dense display.
const PICTURE_ZOOM: f64 = 2.0;

/// The recording of a chart, and the raster it fills.
#[derive(Debug)]
pub struct ChartPage {
    pub document: PrintDocument,
    pub size: Size<Px<Image>>,
}

impl ChartPage {
    /// Record a chart that stands on its page in a box of `shown`, laid out
    /// at the size `sheet` by `lay`. No side of the raster passes `edge`.
    /// `None` for a box with no room for a pixel.
    #[must_use]
    pub fn record(
        shown: Size<Px<Surface>>,
        sheet: Size<Px<Surface>>,
        edge: Px<Image>,
        inks: &ChartInks,
        font_cx: &mut FontContext,
        lay: impl FnOnce(Size<Px<Surface>>, &mut Shaper<'_>) -> Laid,
    ) -> Option<Self> {
        let (width, height) = (shown.width.get(), shown.height.get());
        let room = width >= 1.0 && height >= 1.0 && sheet.width.get() > 0.0;
        if !(room && width.is_finite() && height.is_finite()) {
            return None;
        }
        let edge = f64::from(edge.get());
        let zoom = PICTURE_ZOOM.min(edge / width.max(height));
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
        let laid = lay(sheet, &mut shaper);
        let mut tables = RecorderTables::default();
        let mut recorder = ListRecorder::new(&mut document, &mut tables);
        recorder.push_transform(Affine::scale(zoom * width / sheet.width.get()));
        laid.paint(inks, &mut recorder);
        recorder.pop_transform();
        recorder.finish();
        Some(Self { document, size })
    }
}
