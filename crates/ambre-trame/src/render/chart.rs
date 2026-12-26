//! The figures and the words of a chart over the cells, in the format and the
//! language of the reader.

use ambre_chart::{ChartInks, ChartText, ChartWords, FigureOf};
use ambre_client_core::CellFloat;
use ambre_core::{Bounded, Validated};
use ambre_draw::{Color, DrawSurface, Rect};

use crate::Decimals;
use crate::message::{CellFormat, CellStyle, FigureStyles};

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

/// Draw a chart in the box `at` of the sheet, and nothing outside of it
/// (`TRAME-UI-021`).
pub fn draw_chart_on<S: DrawSurface>(
    surface: &mut S,
    chart: &ambre_chart::Laid,
    at: Rect,
    inks: &ChartInks,
    frame: Color,
) {
    surface.push_transform(ambre_draw::Affine::translate(at.origin().to_vec2()));
    let own = at.with_origin(ambre_draw::Point::ZERO);
    surface.push_clip(own);
    chart.paint(inks, surface);
    surface.stroke_rect(own, frame, ambre_core::Px::<ambre_core::Surface>::new(1.0));
    surface.pop_clip();
    surface.pop_transform();
}
