//! The figures and the words of a chart over the cells, in the format and the
//! language of the reader.

use ambre_chart::{Blank, ChartInks, ChartText, ChartWords, FigureOf, Laid};
use ambre_client_core::CellFloat;
use ambre_core::{Bounded, Px, Size, Surface, Validated};
use ambre_draw::{Color, DrawSurface, Rect};

use crate::Decimals;
use crate::message::{CellFormat, CellStyle, FigureStyles, FloatingBody, FloatingPlace};
use crate::render::SheetAxes;

/// The words of a chart whose figures follow the formats of its cells.
pub struct ChartFigures<'a>(&'a FigureStyles);

impl<'a> ChartFigures<'a> {
    /// The words of a chart whose cells carry `styles`.
    #[must_use]
    pub fn new(styles: &'a FigureStyles) -> Self {
        Self(styles)
    }
}

impl ChartWords for ChartFigures<'_> {
    fn figure(&self, value: Bounded<CellFloat>, of: FigureOf) -> Validated<ChartText> {
        let Self(styles) = self;
        let share;
        let style = match of {
            FigureOf::Main => &styles.main,
            FigureOf::Second => &styles.second,
            FigureOf::Across => &styles.across,
            FigureOf::Share => {
                share = CellStyle {
                    format: CellFormat::Percent,
                    decimals: Some(Bounded::<Decimals>::MIN),
                    ..CellStyle::default()
                };
                &share
            }
        };
        let text = crate::logic::formula::types::CellValue::Number(value.get()).to_display();
        Validated::new(crate::logic::packing::shown_text(
            text,
            style,
            &styles.forms,
            || styles.currency,
        ))
    }

    fn pooled(&self) -> Validated<ChartText> {
        Validated::new(ambre_commands::tr!("Others").to_owned())
    }
}

/// The drawing of an object in a box of `size`, or the words that say why it
/// has none.
#[must_use]
pub fn lay_object(
    body: &FloatingBody,
    size: Size<Px<Surface>>,
    shaper: &mut ambre_chart::Shaper<'_>,
) -> Laid {
    let mut notice = |words: &str| Laid::notice(Validated::new(words.to_owned()), size, shaper);
    match body {
        FloatingBody::Chart(chart) if chart.source.is_none() => {
            notice(ambre_commands::tr!("The cells of this chart are gone"))
        }
        FloatingBody::Chart(chart) => match chart.drawing.blank() {
            Some(Blank::NoNumber) => notice(ambre_commands::tr!("No number in these cells yet")),
            Some(Blank::NothingAboveZero) => {
                notice(ambre_commands::tr!("No value above zero to share out"))
            }
            Some(Blank::NoPoint) => {
                notice(ambre_commands::tr!("No row holds both numbers of a point"))
            }
            None => {
                let words = ChartFigures::new(&chart.styles);
                Laid::of(&chart.drawing, size, &words, shaper)
            }
        },
        // Its samples are drawn apart. These words stand where it has none.
        FloatingBody::Picture(_) => notice(ambre_commands::tr!("Picture")),
        FloatingBody::Later => notice(ambre_commands::tr!(
            "A newer version of Ambre draws this object"
        )),
    }
}

/// The box of an object at `place` of a sheet laid out by `axes`.
#[must_use]
pub fn object_rect(axes: &SheetAxes<'_>, place: &FloatingPlace) -> Rect {
    let at = ambre_draw::Point::new(
        axes.col_x(place.cell.col).get() + f64::from(place.inset.x.get()),
        axes.row_y(place.cell.row).get() + f64::from(place.inset.y.get()),
    );
    let size = (
        f64::from(place.size.width.get()),
        f64::from(place.size.height.get()),
    );
    Rect::from_origin_size(at, size)
}

/// Draw a chart in the box `at` of the sheet, and nothing outside of it
/// (`TRAME-UI-021`).
pub fn draw_chart_on<S: DrawSurface>(
    surface: &mut S,
    chart: &Laid,
    at: Rect,
    inks: &ChartInks,
    frame: Color,
) {
    surface.push_transform(ambre_draw::Affine::translate(at.origin().to_vec2()));
    let own = at.with_origin(ambre_draw::Point::ZERO);
    surface.push_clip(own);
    chart.paint(inks, surface);
    // Inside the box, so the clip leaves the whole line on each side.
    surface.stroke_rect(own.inflate(-0.5, -0.5), frame, Px::<Surface>::new(1.0));
    surface.pop_clip();
    surface.pop_transform();
}
