//! The frozen readings of an object that floats over the cells (`SCHEMA-017`).

use ambre_core::crdt::CrdtName;
use ambre_core::id::{Id, Sheet};
use loro::LoroValue;

use super::schema_reading::{Stored, cell, ordinal};
use crate::logic::TrameState;
use crate::logic::document::Uid;
use crate::logic::document::schema::FloatingKey;
use crate::logic::floating::Body;

/// The reading of one key of an object that floats over the cells.
pub(super) fn floating_reading(
    reader: &TrameState,
    stored: &Stored,
    sheet: &Id<Sheet>,
) -> Option<String> {
    let [id, key, rest @ ..] = stored.keys.as_slice() else {
        return None;
    };
    let (_, record) = reader
        .floating_records(sheet)
        .into_iter()
        .find(|(held, _)| held.as_str() == id)?;
    if let Body::Picture(picture) = &record.body {
        match FloatingKey::parse(key) {
            Some(FloatingKey::Kind) => return Some("a picture".to_owned()),
            Some(FloatingKey::Media) => {
                return Some(format!("the file {}", picture.address.as_ref()?.as_str()));
            }
            _ => {}
        }
    }
    let chart = record.body.chart();
    let value = match &stored.value {
        LoroValue::String(text) => Some(ambre_chart::Stored::Text(text.to_string())),
        LoroValue::Double(number) => Some(ambre_chart::Stored::Number(*number)),
        _ => None,
    };
    if let Some(key) = ambre_chart::ChartKey::parse(key) {
        return Some(format!(
            "{:?}",
            ambre_chart::ChartSetting::read(key, &value?)?
        ));
    }
    Some(match FloatingKey::parse(key)? {
        FloatingKey::Kind => "a chart".to_owned(),
        FloatingKey::Anchor => {
            let corner = record.corner?;
            let at = corner.cell.place(&reader.index)?.top_left;
            let (inset, point) = (corner.inset, corner.at);
            format!(
                "{} and {} x {} px inside, at {} x {} px of the sheet",
                cell(at),
                inset.x.get(),
                inset.y.get(),
                point.x.get(),
                point.y.get()
            )
        }
        FloatingKey::Size => {
            let size = record.size?;
            format!("{} x {} px", size.width.get(), size.height.get())
        }
        FloatingKey::Tie => format!("{:?}", record.tie),
        FloatingKey::Stack => format!("stands at {}", record.stack),
        FloatingKey::Description => format!("described as {:?}", record.description),
        FloatingKey::Range => {
            let range = chart?.range.as_ref()?.place(&reader.index)?;
            format!(
                "reads {}:{}",
                cell(range.top_left),
                cell(range.bottom_right)
            )
        }
        FloatingKey::SeriesIn => format!("a series in {:?}", chart?.series_in),
        FloatingKey::SeriesNames => format!("the series hold {:?}", chart?.heads.series),
        FloatingKey::PlaceNames => format!("the places hold {:?}", chart?.heads.places),
        FloatingKey::SeriesOrder => {
            let row = |uid: &Uid| reader.index.row_pos(uid).map(|row| ordinal(row.get()));
            format!(
                "the rows {:?}",
                chart?.order.iter().filter_map(row).collect::<Vec<_>>()
            )
        }
        // Of a picture alone, which the match above reads.
        FloatingKey::Media => return None,
        FloatingKey::Solid => format!("{:?}", chart?.solid?),
        FloatingKey::Series => {
            let (line, setting) = rest.first()?.split_once('/')?;
            let uid = Uid::parse(line)?;
            let row = ordinal(reader.index.row_pos(&uid)?.get());
            let held = chart?.lines.get(&uid)?;
            match ambre_chart::SeriesKey::parse(setting) {
                Some(key) => format!(
                    "row {row} draws {:?}",
                    ambre_chart::SeriesSetting::read(key, &value?)?
                ),
                None => format!("row {row} is {:?}", held.shown),
            }
        }
    })
}
