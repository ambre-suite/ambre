//! A chart as the view draws it, from the values its element holds
//! (`ambre-spec-charts.md` section 3).

use ambre_chart::{
    Across, AcrossValues, ChartCell, ChartSeries, ChartTable, FileAcross, FileCell, LabelDays,
    SeriesShown, SeriesView, ShownSeries, across_values, placing, reduce,
};
use ambre_client_core::DocumentLocale;
use ambre_client_core::number_pattern::ShownAs;
use ambre_core::index::Pos;
use ambre_core::{Flag as _, Validated};

use crate::logic::document::chart::{ChartRecord, Spot};
use crate::message::{BoardChart, TableCell, chart_cell_text, chart_sheet};

/// The chart `record` in a box of `size`.
pub(crate) fn board_chart(
    record: &ChartRecord,
    size: kurbo::Size,
    locale: &DocumentLocale,
) -> BoardChart {
    let forms = locale.forms();
    let look = &record.choices.look;
    let across_code = record.choices.formats.across.as_ref();
    let places = record.places();
    let count = record.series().len();
    let mut unread: Option<TableCell> = None;
    let mut read = Vec::with_capacity(count);
    for series in (0..count).map(Pos::<ShownSeries>::from_usize) {
        let cells: Vec<ChartCell> = (0..places.to_usize())
            .map(|place| Spot::Value(series, Pos::from_usize(place)))
            .map(|spot| chart_cell(record.cell(spot)))
            .collect();
        if unread.is_none() {
            let place = cells.iter().position(|cell| *cell == ChartCell::Unreadable);
            unread =
                place.and_then(|place| record.name_of(Spot::Value(series, Pos::from_usize(place))));
        }
        read.push(cells);
    }
    let days = label_days(record);
    let placed = placing(look.kind, record.choices.places, Some(days));
    let across = match placed {
        FileAcross::Labels => AcrossValues::default(),
        FileAcross::Dates | FileAcross::Numbers => across_values(
            (0..places.to_usize())
                .map(|place| chart_cell(record.cell(Spot::Label(Pos::from_usize(place))))),
        ),
    };
    if let Some(place) = across.unread {
        unread = unread.or_else(|| record.name_of(Spot::Label(place)));
    }
    let views: Vec<SeriesView> = record
        .series()
        .iter()
        .zip(record.slots())
        .enumerate()
        .map(|(rank, (line, slot))| {
            let name =
                chart_cell_text(record.cell(Spot::Name(Pos::from_usize(rank))), None, &forms);
            SeriesView {
                id: line.clone(),
                // A series with no name takes its number.
                name: name.unwrap_or_else(|| Validated::new((rank + 1).to_string())),
                slot,
                look: record.look(line),
                shown: SeriesShown::Shown,
            }
        })
        .collect();
    let table = ChartTable {
        places,
        across: match placed {
            FileAcross::Labels => Across::Labels,
            FileAcross::Dates => Across::Dates(&across.values),
            FileAcross::Numbers => Across::Numbers(&across.values),
        },
        series: views
            .iter()
            .zip(&read)
            .map(|(view, cells)| ChartSeries {
                name: view.name.clone(),
                slot: view.slot,
                look: view.look,
                cells,
                own_across: None,
            })
            .collect(),
    };
    let sheet = chart_sheet(size);
    let drawing = reduce(&table, look, sheet, |place| {
        chart_cell_text(record.cell(Spot::Label(place)), across_code, &forms)
            .unwrap_or_else(|| Validated::new((place.to_usize() + 1).to_string()))
    });
    BoardChart {
        choices: record.choices.clone(),
        description: record.description.clone(),
        series_in: record.series_in,
        rows: record.rows.clone(),
        columns: record.columns.clone(),
        cells: record.cells.clone(),
        series: views,
        drawing,
        sheet,
        forms,
        currency: locale.currency_symbol(),
        days,
        unread,
    }
}

/// Whether the labels of `record` are days: the first one is a number, shown
/// as a date.
fn label_days(record: &ChartRecord) -> LabelDays {
    let code = record.choices.formats.across.as_ref();
    LabelDays::from_bool(
        matches!(record.cell(Spot::Label(Pos::ZERO)), FileCell::Number(_))
            && code.is_some_and(|code| ShownAs::of_pattern(code.as_str()) == ShownAs::Date),
    )
}

/// What places the points of `record` from left to right.
pub(crate) fn places_of(record: &ChartRecord) -> FileAcross {
    let look = &record.choices.look;
    placing(look.kind, record.choices.places, Some(label_days(record)))
}

/// `cell` as a chart reads it.
fn chart_cell(cell: &FileCell) -> ChartCell {
    match cell {
        FileCell::Empty => ChartCell::Empty,
        FileCell::Number(number) => ChartCell::Number(*number),
        FileCell::Text(_) => ChartCell::Unreadable,
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "chart_view_tests.rs"]
mod tests;
