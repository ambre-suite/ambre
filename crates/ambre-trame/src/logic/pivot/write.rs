//! The writes of a pivot table, each uncommitted.
//!
//! A setting equal to its default leaves no key, as an untouched one.

use ambre_core::crdt::CrdtName as _;
use ambre_core::id::{Id, Pivot, PivotValue, Sheet};
use loro::{Container, LoroMap, LoroResult, LoroValue, ValueOrContainer};
use serde::Serialize;

use super::record::{Corner, FieldName, FieldRecord, PivotRecord, ValueRecord, label_key};
use super::settings::{LabelKey, Totals};
use super::source::Grows;
use crate::logic::document::Uid;
use crate::logic::document::schema::{Fields, PivotKey};
use crate::logic::following::FollowingRange;
use crate::logic::{SheetRoot, TrameState};
use crate::message::LabelKept;

impl TrameState {
    /// Write `record` as the table `id` of `sheet`, every container it needs
    /// made with it. So no two peers make one of them twice.
    pub(in crate::logic) fn create_pivot(
        &self,
        sheet: &Id<Sheet>,
        id: &Id<Pivot>,
        record: &PivotRecord,
    ) -> LoroResult<()> {
        let map = self
            .sheet_map(SheetRoot::Pivots, sheet)
            .insert_container(id.as_str(), LoroMap::new())?;
        let held = Fields::<PivotKey>::new(map);
        held.insert_container(PivotKey::Fields, LoroMap::new())?;
        held.insert_container(PivotKey::Values, LoroMap::new())?;
        held.insert_container(PivotKey::Filters, LoroMap::new())?;
        put_source(&held, record.source.clone(), record.grows)?;
        if let Some(corner) = &record.corner {
            put_corner(&held, corner)?;
        }
        for (name, field) in &record.fields {
            put_field(&held, *name, Some(field))?;
        }
        for (id, value) in &record.values {
            put_value(&held, id, Some(value))?;
        }
        for (column, label) in &record.left_out {
            put_kept(&held, *column, label, LabelKept::LeftOut)?;
        }
        put_totals(&held, record.totals)
    }
}

/// The map `key` of a table, made with it.
pub(super) fn nested(held: &Fields<PivotKey>, key: PivotKey) -> Option<LoroMap> {
    match held.get(key)? {
        ValueOrContainer::Container(Container::Map(map)) => Some(map),
        _ => None,
    }
}

pub(super) fn put_source(
    held: &Fields<PivotKey>,
    source: Option<FollowingRange>,
    grows: Grows,
) -> LoroResult<()> {
    put_key(
        held.map(),
        PivotKey::Source.as_str(),
        source.map(Into::into),
    )?;
    let grows = (grows == Grows::Under).then(|| true.into());
    put_key(held.map(), PivotKey::Grows.as_str(), grows)
}

pub(super) fn put_corner(held: &Fields<PivotKey>, corner: &Corner) -> LoroResult<()> {
    put_key(held.map(), PivotKey::Corner.as_str(), encoded(corner))
}

/// `field` under its name, or no key.
pub(super) fn put_field(
    held: &Fields<PivotKey>,
    name: FieldName,
    field: Option<&FieldRecord>,
) -> LoroResult<()> {
    let Some(map) = nested(held, PivotKey::Fields) else {
        return Ok(());
    };
    put_key(&map, &name.key(), field.and_then(encoded))
}

pub(super) fn put_value(
    held: &Fields<PivotKey>,
    id: &Id<PivotValue>,
    value: Option<&ValueRecord>,
) -> LoroResult<()> {
    let Some(map) = nested(held, PivotKey::Values) else {
        return Ok(());
    };
    put_key(&map, id.as_str(), value.and_then(encoded))
}

pub(super) fn put_kept(
    held: &Fields<PivotKey>,
    column: Uid,
    label: &LabelKey,
    kept: LabelKept,
) -> LoroResult<()> {
    let Some(map) = nested(held, PivotKey::Filters) else {
        return Ok(());
    };
    let left_out = (kept == LabelKept::LeftOut).then(|| true.into());
    put_key(&map, &label_key(column, label), left_out)
}

pub(super) fn put_totals(held: &Fields<PivotKey>, totals: Totals) -> LoroResult<()> {
    let hidden = (totals == Totals::Hidden).then(|| false.into());
    put_key(held.map(), PivotKey::Totals.as_str(), hidden)
}

pub(super) fn encoded<T: Serialize>(record: &T) -> Option<LoroValue> {
    let bytes = postcard::to_allocvec(record).ok()?;
    Some(LoroValue::Binary(bytes.into()))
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
