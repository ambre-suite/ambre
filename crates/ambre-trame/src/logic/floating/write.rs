//! The writes of an object, each uncommitted.
//!
//! A field equal to its default leaves no key, as an untouched one.

use ambre_chart::{ChartSetting, SeriesSetting, Stored};
use ambre_core::Flag as _;
use ambre_core::crdt::CrdtName as _;
use ambre_core::id::{Floating, Id, Sheet};
use loro::{LoroMap, LoroResult, LoroValue};
use serde::Serialize;

use super::record::{Body, ChartRecord, FloatingRecord, line_key};
use crate::logic::document::Uid;
use crate::logic::document::schema::{Fields, FloatingKey, FloatingWord, HIDDEN_SERIES};
use crate::logic::{SheetRoot, TrameState};
use crate::message::{ChartHeads, CornerTie, SeriesIn, SeriesShown};

impl TrameState {
    /// Write `record` as the object `id` of `sheet`, every container it needs
    /// made with it. So no two peers make one of them twice.
    pub(super) fn create_floating(
        &self,
        sheet: &Id<Sheet>,
        id: &Id<Floating>,
        record: &FloatingRecord,
    ) -> LoroResult<()> {
        let map = self
            .sheet_map(SheetRoot::Floating, sheet)
            .insert_container(id.as_str(), LoroMap::new())?;
        let fields = Fields::<FloatingKey>::new(map.clone());
        fields.insert(FloatingKey::Stack, record.stack)?;
        put_register(&fields, FloatingKey::Anchor, record.corner.as_ref())?;
        put_register(&fields, FloatingKey::Size, record.size.as_ref())?;
        let tie = match record.tie {
            CornerTie::Moves => None,
            CornerTie::MovesAndSizes => Some(FloatingWord::MovesAndSizes),
            CornerTie::Fixed => Some(FloatingWord::Fixed),
        };
        put(
            &fields,
            FloatingKey::Tie,
            tie.map(|word| word.as_str().into()),
        )?;
        put_description(&fields, &record.description)?;
        match &record.body {
            Body::Chart(chart) => create_chart(&fields, chart),
            Body::Picture(picture) => {
                fields.insert(FloatingKey::Kind, FloatingWord::Picture.as_str())?;
                let address = picture.address.as_ref();
                let address = address.map(|address| address.as_str().into());
                put(&fields, FloatingKey::Media, address)
            }
            Body::Later => Ok(()),
        }
    }
}

/// Every key of `chart`, in the new map of its object.
fn create_chart(fields: &Fields<FloatingKey>, chart: &ChartRecord) -> LoroResult<()> {
    fields.insert(FloatingKey::Kind, FloatingWord::Chart.as_str())?;
    let series = fields.insert_container(FloatingKey::Series, LoroMap::new())?;
    put_source(fields, chart)?;
    put_order(fields, &chart.order)?;
    put_register(fields, FloatingKey::Solid, chart.solid.as_ref())?;
    for setting in ChartSetting::all(&chart.choices) {
        if let Some(stored) = setting.stored() {
            fields
                .map()
                .insert(setting.key().as_str(), value_of(stored))?;
        }
    }
    // Every run writes the same operations in the same order.
    let mut lines: Vec<_> = chart.lines.iter().collect();
    lines.sort_unstable_by_key(|(line, _)| **line);
    for (line, record) in lines {
        for setting in SeriesSetting::all(&record.look) {
            if let Some(stored) = setting.stored() {
                series.insert(&line_key(*line, setting.key().as_str()), value_of(stored))?;
            }
        }
        if !record.shown.as_bool() {
            series.insert(&line_key(*line, HIDDEN_SERIES), true)?;
        }
    }
    Ok(())
}

/// The range of `chart` and how it reads.
pub(super) fn put_source(fields: &Fields<FloatingKey>, chart: &ChartRecord) -> LoroResult<()> {
    let ChartHeads { series, places } = chart.heads;
    put(
        fields,
        FloatingKey::Range,
        chart.range.clone().map(Into::into),
    )?;
    let rows = chart.series_in == SeriesIn::Rows;
    put(
        fields,
        FloatingKey::SeriesIn,
        rows.then(|| FloatingWord::Rows.as_str().into()),
    )?;
    for (key, names) in [
        (FloatingKey::SeriesNames, series),
        (FloatingKey::PlaceNames, places),
    ] {
        put(fields, key, (!names.as_bool()).then(|| false.into()))?;
    }
    Ok(())
}

pub(super) fn put_order(fields: &Fields<FloatingKey>, order: &[Uid]) -> LoroResult<()> {
    let order: Vec<String> = order.iter().map(Uid::to_key_part).collect();
    let stored = (!order.is_empty()).then(|| order.join(" ").into());
    put(fields, FloatingKey::SeriesOrder, stored)
}

pub(super) fn put_description(fields: &Fields<FloatingKey>, text: &str) -> LoroResult<()> {
    let stored = (!text.is_empty()).then(|| text.into());
    put(fields, FloatingKey::Description, stored)
}

/// One setting of the whole chart.
pub(super) fn put_setting(entry: &LoroMap, setting: &ChartSetting) -> LoroResult<()> {
    put_key(
        entry,
        setting.key().as_str(),
        setting.stored().map(value_of),
    )
}

/// One setting of the series of `line`, in the `series` map of its chart.
pub(super) fn put_series(series: &LoroMap, line: Uid, setting: SeriesSetting) -> LoroResult<()> {
    let key = line_key(line, setting.key().as_str());
    put_key(series, &key, setting.stored().map(value_of))
}

/// Whether the chart shows the series of `line`.
pub(super) fn put_shown(series: &LoroMap, line: Uid, shown: SeriesShown) -> LoroResult<()> {
    let hidden = (!shown.as_bool()).then(|| true.into());
    put_key(series, &line_key(line, HIDDEN_SERIES), hidden)
}

/// `record` under `key`, encoded whole.
pub(super) fn put_register<T: Serialize>(
    fields: &Fields<FloatingKey>,
    key: FloatingKey,
    record: Option<&T>,
) -> LoroResult<()> {
    let bytes = record.and_then(|record| postcard::to_allocvec(record).ok());
    put(
        fields,
        key,
        bytes.map(|bytes| LoroValue::Binary(bytes.into())),
    )
}

fn put(fields: &Fields<FloatingKey>, key: FloatingKey, value: Option<LoroValue>) -> LoroResult<()> {
    put_key(fields.map(), key.as_str(), value)
}

/// `value` under `key`, or no key for the default. A write that changes
/// nothing writes nothing.
fn put_key(map: &LoroMap, key: &str, value: Option<LoroValue>) -> LoroResult<()> {
    match value {
        Some(value) => map.insert(key, value),
        None if map.get(key).is_some() => map.delete(key),
        None => Ok(()),
    }
}

fn value_of(stored: Stored) -> LoroValue {
    match stored {
        Stored::Text(text) => text.into(),
        Stored::Number(number) => number.into(),
    }
}
