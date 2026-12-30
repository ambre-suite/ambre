//! The chart of the frozen board, and what each of its stored values means
//! (`SCHEMA-017`, `SCHEMA-018`).

use ambre_chart::{
    AxisLook, AxisSide, BarOrder, ChartChoices, ChartKey, ChartKind, ChartLook, ChartSetting,
    EmptyCells, FileAcross, FileCell, GridLines, LegendPlace, MarkerDots, SeriesIn, SeriesKey,
    SeriesLook, SeriesSetting, SeriesShape, Smoothing, Solid, SolidAngles, SolidBar, Stacking,
    Stored, ValueLabels,
};
use ambre_client_core::CellFloat;
use ambre_core::crdt::CrdtName;
use ambre_core::id::{ChartLine, Element, Id};
use ambre_core::index::Pos;
use ambre_core::{Bounded, Rgb, Validated};
use loro::LoroValue;

use super::ToileState;
use super::names::ElementKey;
use crate::logic::document::chart::ChartRecord;
use crate::message::{ChartContent, SeriesContent};

fn number(value: f64) -> Bounded<CellFloat> {
    Bounded::new(value).expect("a finite number")
}

fn text<V: ambre_core::Free>(words: &str) -> Validated<V> {
    Validated::new(words.to_owned())
}

/// The 3D settings, each at a value of its own.
pub(super) fn solid_of_every_field() -> Solid {
    Solid {
        bars: SolidBar::Cone,
        tilt: Bounded::new(15),
        turn: Bounded::new(20),
        perspective: Bounded::new(30),
        height: Bounded::new(40),
        depth: Bounded::new(50),
        gap: Bounded::new(60),
        angles: SolidAngles::Right,
    }
}

/// A chart with every setting away from its default, so each has a key.
pub(super) fn chart_of_every_key() -> ChartContent {
    let axis = |title: &str, at: f64| AxisLook {
        title: Some(text(title)),
        lowest: Some(number(at)),
        highest: Some(number(at + 10.0)),
        step: Some(number(2.5)),
        grid: GridLines::Hidden,
    };
    ChartContent {
        choices: ChartChoices {
            look: ChartLook {
                kind: ChartKind::Combined,
                stacking: Stacking::Stacked,
                title: Some(text("Sales")),
                legend: LegendPlace::Right,
                labels: Some(ValueLabels::Value),
                empty: EmptyCells::Zero,
                gap: Bounded::new(80).expect("a gap"),
                order: BarOrder::FromFoot,
                across: axis("Year", 0.0),
                main: axis("Units", 1.0),
                second: axis("Rate", 2.0),
            },
            formats: ambre_chart::AxisFormats {
                across: Some(text("0")),
                main: Some(text("0.0")),
                second: Some(text("0%")),
            },
            places: Some(FileAcross::Labels),
        },
        solid: Some(solid_of_every_field()),
        description: text("Two series"),
        series_in: SeriesIn::Rows,
        cells: vec![
            vec![FileCell::Empty, FileCell::Number(number(2025.0))],
            vec![FileCell::Text(text("Paper")), FileCell::Number(number(1.5))],
        ],
        series: vec![SeriesContent {
            look: SeriesLook {
                colour: Some(Rgb::from_bits(0x0010_2030)),
                shape: Some(SeriesShape::Line),
                side: AxisSide::Second,
                markers: MarkerDots::Hidden,
                smoothing: Smoothing::Smooth,
            },
            slot: Some(Pos::new(3)),
        }],
    }
}

/// The names a chart stores beside the keys of every element.
pub(super) fn chart_names() -> Vec<String> {
    let mut found: Vec<String> = ChartKey::ALL
        .iter()
        .map(|key| key.as_str().to_owned())
        .collect();
    found.extend(
        SeriesKey::ALL
            .iter()
            .map(|key| format!("*/{}", key.as_str())),
    );
    found.push("*/slot".to_owned());
    found
}

/// The segment a key made of two halves is frozen under. The line of a series
/// is data and its setting a word of the schema. Both halves of a cell are
/// data.
pub(super) fn chart_segment(key: &str) -> Option<String> {
    let (_, last) = key.split_once('/')?;
    Some(if SeriesKey::parse(last).is_some() || last == "slot" {
        format!("*/{last}")
    } else {
        "*/*".to_owned()
    })
}

/// What a stored value of the chart `id` means, `None` for one no reader of a
/// chart reads.
pub(super) fn chart_reading(
    reader: &ToileState,
    id: &Id<Element>,
    keys: &[&str],
    value: &LoroValue,
) -> Option<String> {
    let chart = ChartRecord::read(&reader.element_map(id)?);
    let [key, rest @ ..] = keys else {
        return None;
    };
    let held = match value {
        LoroValue::String(text) => Some(Stored::Text(text.to_string())),
        LoroValue::Double(number) => Some(Stored::Number(*number)),
        _ => None,
    };
    if let Some(key) = ChartKey::parse(key) {
        return Some(format!("{:?}", ChartSetting::read(key, &held?)?));
    }
    let rank = |lines: &[Id<ChartLine>], line: &str| {
        lines
            .iter()
            .position(|held| held.as_str() == line)
            .map(|at| at + 1)
    };
    Some(match ElementKey::parse(key)? {
        ElementKey::GridRows => {
            let LoroValue::String(line) = value else {
                return None;
            };
            format!("row {} of the table", rank(&chart.rows, line)?)
        }
        ElementKey::GridCols => {
            let LoroValue::String(line) = value else {
                return None;
            };
            format!("column {} of the table", rank(&chart.columns, line)?)
        }
        ElementKey::GridCells => {
            let (row, column) = rest.first()?.split_once('/')?;
            let (row, column) = (rank(&chart.rows, row)?, rank(&chart.columns, column)?);
            let cell = chart.cells.get(row - 1)?.get(column - 1)?;
            format!("row {row}, column {column} holds {cell:?}")
        }
        ElementKey::Series => {
            let (line, setting) = rest.first()?.split_once('/')?;
            let at = rank(chart.series(), line)?;
            match SeriesKey::parse(setting) {
                Some(key) => {
                    format!("series {at} draws {:?}", SeriesSetting::read(key, &held?)?)
                }
                None => format!(
                    "series {at} takes colour {}",
                    chart.slots().get(at - 1)?.get()
                ),
            }
        }
        ElementKey::SeriesIn => format!("a series in {:?}", chart.series_in),
        ElementKey::Solid => format!("{:?}", chart.solid?),
        ElementKey::Description => format!("described as {:?}", chart.description.as_str()),
        _ => return None,
    })
}
