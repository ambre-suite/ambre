//! What a chart says of the mark under the pointer (`CHART-060`).

use ambre_client_core::CellFloat;
use ambre_core::{Bounded, Validated};
use ambre_draw::{Brush, DrawSurface, Point, Rect};

use super::inks::{ChartInks, Ink};
use super::laid::Hit;
use super::text::{Role, Shaper, Written};
use super::words::{ChartWords, FigureOf};
use crate::look::{AxisSide, ChartKind, ChartText};
use crate::reduce::{Drawing, DrawnSeries};
use crate::table::finite;

/// The space the bubble leaves at the sides of its text, then above and
/// below it.
const PAD: (f64, f64) = (8.0, 4.0);

/// The radius of the corners of the bubble.
const ROUND: f64 = 6.0;

/// How far the bubble stands from the point it names, past a hand pointer.
const AWAY: f64 = 10.0;

/// The name of a mark, and what it is worth.
#[derive(Clone, Debug, PartialEq)]
pub struct MarkWords {
    pub name: Validated<ChartText>,
    pub value: Validated<ChartText>,
}

impl Hit {
    /// The words of this mark of `drawing`. `None` once the drawing no longer
    /// holds its series.
    #[must_use]
    pub fn read(&self, drawing: &Drawing, words: &impl ChartWords) -> Option<MarkWords> {
        let series = drawing.series.get(self.series.to_usize())?;
        let Some(mark) = &self.mark else {
            return Some(MarkWords {
                name: words.pooled(),
                value: words.figure(rest_of(series)?, FigureOf::Share),
            });
        };
        let label = drawing
            .labels
            .iter()
            .find(|label| label.place == mark.place);
        let label = label.map_or("", |label| label.text.as_str());
        let of = match series.look.side {
            AxisSide::Main => FigureOf::Main,
            AxisSide::Second => FigureOf::Second,
        };
        let value = words.figure(mark.value, of);
        let text = |text: String| Validated::new(text);
        Some(match drawing.look.kind {
            ChartKind::Scatter => {
                let across = words.figure(mark.across, FigureOf::Across);
                MarkWords {
                    name: series.name.clone(),
                    // A comma stands inside a number in half of the languages.
                    value: text(format!("{}; {}", across.as_str(), value.as_str())),
                }
            }
            kind if kind.is_round() => {
                let share = words.figure(mark.share, FigureOf::Share);
                let alone = drawing.series.len() == 1;
                MarkWords {
                    name: text(joined(if alone { "" } else { series.name.as_str() }, label)),
                    value: text(format!("{} ({})", value.as_str(), share.as_str())),
                }
            }
            _ => MarkWords {
                name: text(joined(series.name.as_str(), label)),
                value,
            },
        })
    }
}

/// The name of a series and a label, one alone when the other is empty.
fn joined(series: &str, label: &str) -> String {
    match (series, label) {
        ("", one) | (one, "") => one.to_owned(),
        (series, label) => format!("{series}, {label}"),
    }
}

/// The share of the slices drawn as one, past the end of the last one drawn.
fn rest_of(series: &DrawnSeries) -> Option<Bounded<CellFloat>> {
    let last = series.runs.iter().flatten().last()?;
    finite(1.0 - last.to.get())
}

/// The bubble that names a mark, shaped once.
pub struct MarkTip {
    text: Written,
}

impl Shaper<'_> {
    /// Shape the bubble that says `text`, on one line.
    #[must_use]
    pub fn tip(&mut self, text: Validated<ChartText>) -> MarkTip {
        MarkTip {
            text: self.write(text, Role::Name, f64::MAX, Ink::Surface),
        }
    }
}

impl MarkTip {
    /// The box of the bubble: centred above `at`, below it when the room is
    /// short, and inside `room`.
    #[must_use]
    pub fn bounds(&self, at: Point, room: Rect) -> Rect {
        let (wide, tall) = (
            self.text.width() + 2.0 * PAD.0,
            self.text.height() + 2.0 * PAD.1,
        );
        let above = at.y - AWAY - tall;
        let y = if above >= room.y0 { above } else { at.y + AWAY };
        let x = (at.x - wide / 2.0).min(room.x1 - wide).max(room.x0);
        Rect::from_origin_size((x, y), (wide, tall))
    }

    /// Draw the bubble beside `at`, in the text colour, so that it reads over
    /// any mark.
    pub fn paint<S: DrawSurface>(&self, at: Point, room: Rect, inks: &ChartInks, surface: &mut S) {
        let bounds = self.bounds(at, room);
        let card = kurbo::Shape::to_path(&bounds.to_rounded_rect(ROUND), 0.1);
        surface.fill_path(&card, &Brush::Solid(inks.text));
        let hairline = kurbo::Stroke::new(1.0);
        surface.stroke_path(&card, &Brush::Solid(inks.surface), &hairline);
        surface.push_transform(ambre_draw::Affine::translate(
            bounds.origin().to_vec2() + ambre_draw::Vec2::from(PAD),
        ));
        self.text.paint(self.text.ink.color(inks), surface);
        surface.pop_transform();
    }
}
