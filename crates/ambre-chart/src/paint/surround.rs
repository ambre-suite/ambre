//! The title and the legend of a chart, and the room they leave.

use ambre_core::Validated;
use ambre_core::index::Pos;
use ambre_draw::{Point, Rect};
use kurbo::Shape;

use super::inks::{Ink, Tint};
use super::laid::Laid;
use super::shapes::{Shaped, Stain, stains};
use super::text::{Role, Shaper, Written};
use super::words::ChartWords;
use crate::look::{ChartText, LegendPlace};
use crate::reduce::{Crowding, Drawing};
use crate::summary::label_of;

/// The space between the edge of a chart and what it holds.
const EDGE: f64 = 14.0;

/// The side of a colour of the legend, and the space around it.
const SWATCH: f64 = 10.0;
const SWATCH_GAP: f64 = 5.0;
const NAME_GAP: f64 = 15.0;

/// Lay the title and the legend out. The answer is the room of the plot, with
/// its axes.
pub(super) fn lay(
    laid: &mut Laid,
    drawing: &Drawing,
    words: &impl ChartWords,
    shaper: &mut Shaper<'_>,
) -> Rect {
    let bounds = laid.bounds();
    let mut room = Rect::new(
        EDGE,
        EDGE - 2.0,
        (bounds.x1 - EDGE).max(EDGE),
        (bounds.y1 - EDGE + 2.0).max(EDGE),
    );
    if let Some(title) = &drawing.look.title
        && !title.as_str().is_empty()
    {
        let title = shaper.write(title.clone(), Role::Title, room.width(), Ink::Text);
        // A title past a third of the chart would leave no plot (`CHART-024`).
        if title.height() <= bounds.height() / 3.0 && title.width() <= room.width() {
            let at = room.origin();
            room.y0 += title.height() + 8.0;
            laid.texts.push(title.from(at));
        }
    }
    let names = names(drawing, words);
    if names.len() < 2 && !drawing.look.kind.is_round() {
        return room;
    }
    match drawing.look.legend {
        LegendPlace::Hidden => room,
        LegendPlace::Below => below(laid, names, room, shaper),
        LegendPlace::Right => right(laid, names, room, shaper),
    }
}

/// The names of the legend with their colours: the series, or the slices.
fn names(drawing: &Drawing, words: &impl ChartWords) -> Vec<(Validated<ChartText>, Ink)> {
    if !drawing.look.kind.is_round() {
        return drawing
            .series
            .iter()
            .map(|series| {
                let tint = Tint::of(&series.look, series.slot);
                (series.name.clone(), Ink::Series(tint))
            })
            .collect();
    }
    let slices = drawing
        .series
        .iter()
        .flat_map(|series| &series.runs)
        .flatten();
    let named = slices.enumerate().filter_map(|(at, mark)| {
        Some((
            label_of(drawing, mark.place)?,
            Ink::Series(super::disc::tint(Pos::from_usize(at))),
        ))
    });
    let pooled = matches!(drawing.crowding, Some(Crowding::Slices { .. }))
        .then(|| (words.pooled(), Ink::Muted));
    named.chain(pooled).collect()
}

/// The legend in rows under the plot. A row past a third of the chart is left
/// out, and so is a name wider than the chart (`CHART-024`).
fn below(
    laid: &mut Laid,
    names: Vec<(Validated<ChartText>, Ink)>,
    room: Rect,
    shaper: &mut Shaper<'_>,
) -> Rect {
    let mut rows: Vec<Vec<(Written, Ink, f64)>> = vec![Vec::new()];
    let mut x = room.x0;
    let mut tall = 0.0_f64;
    for (name, ink) in names {
        let name = shaper.write(name, Role::Name, f64::MAX, Ink::Text);
        let wide = SWATCH + SWATCH_GAP + name.width();
        if wide > room.width() {
            continue;
        }
        if x + wide > room.x1 {
            rows.push(Vec::new());
            x = room.x0;
        }
        tall = tall.max(name.height() + 3.0);
        if let Some(row) = rows.last_mut() {
            row.push((name, ink, x));
        }
        x += wide + NAME_GAP;
    }
    if tall <= 0.0 {
        return room;
    }
    let most = (laid.bounds().height() / 3.0 / tall).floor().max(1.0) as usize;
    rows.truncate(most);
    let top = room.y1 - tall * rows.len() as f64;
    for (at, row) in rows.into_iter().enumerate() {
        let middle = top + tall * (at as f64 + 0.5);
        for (name, ink, x) in row {
            entry(laid, name, ink, Point::new(x, middle));
        }
    }
    Rect {
        y1: (top - 6.0).max(room.y0),
        ..room
    }
}

/// The legend in a column at the right of the plot.
fn right(
    laid: &mut Laid,
    names: Vec<(Validated<ChartText>, Ink)>,
    room: Rect,
    shaper: &mut Shaper<'_>,
) -> Rect {
    let most = room.width() * 0.4 - SWATCH - SWATCH_GAP;
    let names: Vec<(Written, Ink)> = names
        .into_iter()
        .map(|(name, ink)| {
            (
                shaper.write(name, Role::Name, most.max(1.0), Ink::Text),
                ink,
            )
        })
        .filter(|(name, _)| name.width() <= most)
        .collect();
    let wide = names
        .iter()
        .map(|(name, _)| name.width())
        .fold(0.0, f64::max);
    if names.is_empty() {
        return room;
    }
    let x = room.x1 - wide - SWATCH - SWATCH_GAP;
    let mut y = room.y0;
    for (name, ink) in names {
        let tall = name.height();
        if y + tall > room.y1 {
            break;
        }
        entry(laid, name, ink, Point::new(x, y + tall / 2.0));
        y += tall + 4.0;
    }
    Rect {
        x1: (x - NAME_GAP).max(room.x0),
        ..room
    }
}

/// One entry: the colour, then the name, both centred on the height of `at`.
fn entry(laid: &mut Laid, name: Written, ink: Ink, at: Point) {
    let swatch = Rect::new(
        at.x,
        at.y - SWATCH / 2.0,
        at.x + SWATCH,
        at.y + SWATCH / 2.0,
    );
    let path = swatch.to_rounded_rect(2.0).to_path(0.1);
    match ink {
        Ink::Series(tint) => laid.above.extend(stains(path, tint)),
        ink => laid.above.push(Shaped {
            path,
            ink,
            stain: Stain::Fill { alpha: 1.0 },
        }),
    }
    let top = at.y - name.height() / 2.0;
    laid.texts
        .push(name.from((at.x + SWATCH + SWATCH_GAP, top)));
}
