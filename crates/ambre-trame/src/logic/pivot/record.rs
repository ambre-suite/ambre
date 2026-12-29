//! One pivot table as the document holds it.
//!
//! A key that is absent, or that holds a value no build writes, reads as the
//! default of its setting.

use ambre_core::crdt::CrdtName as _;
use ambre_core::id::{Id, Pivot, PivotValue, Sheet};
use loro::{Container, LoroMap, LoroValue, ValueOrContainer};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::settings::{Figure, LabelKey, Part, Share, Totals};
use super::source::Grows;
use crate::logic::document::Uid;
use crate::logic::document::schema::{FieldValues, PartWord, PivotKey};
use crate::logic::following::FollowingRange;
use crate::logic::{SheetRoot, TrameState};
use crate::message::{CellPos, PivotArea, SortOrder};

/// The most pivot tables a sheet reads. A peer writes the map, so each reader
/// stops at one bound.
pub(super) const PIVOTS_MAX: usize = 100;

/// The most fields of one area, and the most figures, a table reads.
pub(super) const FIELDS_MAX: usize = 32;

/// The first cell of a table.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::logic) struct Corner {
    /// The cell, named by its lines.
    pub(in crate::logic) cell: FollowingRange,
    /// Where it stood at its last write. It stands there again once a peer
    /// deleted one of its lines.
    pub(in crate::logic) at: CellPos,
}

/// Where a field stands, and the order of its labels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(in crate::logic) struct FieldRecord {
    pub(in crate::logic) area: PivotArea,
    /// Its place among the fields of the area. Equal ones stand by key.
    pub(in crate::logic) rank: f64,
    pub(in crate::logic) order: SortOrder,
}

/// What names a field: a column of the source, and what it reads of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::logic) struct FieldName {
    pub(in crate::logic) column: Uid,
    pub(in crate::logic) part: Part,
}

/// One figure.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(in crate::logic) struct ValueRecord {
    pub(in crate::logic) column: Uid,
    pub(in crate::logic) figure: Figure,
    pub(in crate::logic) share: Share,
    /// Its place among the figures. Equal ones stand by id.
    pub(in crate::logic) rank: f64,
}

/// The settings of a pivot table.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::logic) struct PivotRecord {
    pub(in crate::logic) source: Option<FollowingRange>,
    pub(in crate::logic) grows: Grows,
    pub(in crate::logic) corner: Option<Corner>,
    /// In the order they stand, those of both areas together.
    pub(in crate::logic) fields: Vec<(FieldName, FieldRecord)>,
    pub(in crate::logic) values: Vec<(Id<PivotValue>, ValueRecord)>,
    pub(in crate::logic) left_out: Vec<(Uid, LabelKey)>,
    pub(in crate::logic) totals: Totals,
}

impl PivotRecord {
    /// The table of the map `entry`.
    fn read(entry: &loro::LoroMapValue) -> Self {
        let held = FieldValues::<PivotKey>::new(entry);
        let is = |key, value| matches!(held.get(key), Some(LoroValue::Bool(b)) if *b == value);
        let mut fields: Vec<(FieldName, FieldRecord)> = entries(held.get(PivotKey::Fields))
            .filter_map(|(key, value)| Some((FieldName::parse(key)?, decoded(value)?)))
            .filter(|(_, field): &(_, FieldRecord)| field.rank.is_finite())
            .collect();
        // The sort keeps the order of the keys for equal ranks.
        fields.sort_by(|(_, a), (_, b)| a.rank.total_cmp(&b.rank));
        let mut values: Vec<(Id<PivotValue>, ValueRecord)> = entries(held.get(PivotKey::Values))
            .filter_map(|(key, value)| Some((Id::from_text(key.to_owned()), decoded(value)?)))
            .filter(|(_, value): &(_, ValueRecord)| value.rank.is_finite())
            .collect();
        values.sort_by(|(_, a), (_, b)| a.rank.total_cmp(&b.rank));
        values.truncate(FIELDS_MAX);
        Self {
            source: match held.get(PivotKey::Source) {
                Some(LoroValue::String(text)) => Some(FollowingRange::read(text)),
                _ => None,
            },
            grows: if is(PivotKey::Grows, true) {
                Grows::Under
            } else {
                Grows::No
            },
            corner: held.get(PivotKey::Corner).and_then(decoded),
            fields,
            values,
            left_out: entries(held.get(PivotKey::Filters))
                .filter(|(_, value)| matches!(value, LoroValue::Bool(true)))
                .filter_map(|(key, _)| {
                    let (column, label) = key.split_once('/')?;
                    Some((Uid::parse(column)?, label_of(label)?))
                })
                .collect(),
            totals: if is(PivotKey::Totals, false) {
                Totals::Hidden
            } else {
                Totals::Shown
            },
        }
    }

    /// The fields of `area`, in the order they stand.
    pub(super) fn fields_of(
        &self,
        area: PivotArea,
    ) -> impl Iterator<Item = &(FieldName, FieldRecord)> {
        let of_area = move |(_, field): &&(FieldName, FieldRecord)| field.area == area;
        self.fields.iter().filter(of_area).take(FIELDS_MAX)
    }
}

impl FieldName {
    /// Its key in the map of the fields.
    pub(in crate::logic) fn key(&self) -> String {
        format!("{}/{}", self.column.to_key_part(), word(self.part).as_str())
    }

    fn parse(key: &str) -> Option<Self> {
        let (column, part) = key.split_once('/')?;
        let part = match PartWord::parse(part)? {
            PartWord::Whole => Part::Whole,
            PartWord::Year => Part::Year,
            PartWord::Quarter => Part::Quarter,
            PartWord::Month => Part::Month,
            PartWord::Day => Part::Day,
        };
        Some(Self {
            column: Uid::parse(column)?,
            part,
        })
    }
}

const fn word(part: Part) -> PartWord {
    match part {
        Part::Whole => PartWord::Whole,
        Part::Year => PartWord::Year,
        Part::Quarter => PartWord::Quarter,
        Part::Month => PartWord::Month,
        Part::Day => PartWord::Day,
    }
}

/// The key of a label left out of `column`. Its first character says what it
/// holds, so the text `1` and the number 1 stay two.
pub(super) fn label_key(column: Uid, label: &LabelKey) -> String {
    let column = column.to_key_part();
    match label {
        LabelKey::Number(bits) => format!("{column}/n{bits:016x}"),
        LabelKey::Text(text) => format!("{column}/t{text}"),
        LabelKey::Boolean(true) => format!("{column}/btrue"),
        LabelKey::Boolean(false) => format!("{column}/bfalse"),
        LabelKey::Error(text) => format!("{column}/e{text}"),
        LabelKey::Empty => format!("{column}/-"),
    }
}

/// The label [`label_key`] writes as `text`, after its column.
fn label_of(text: &str) -> Option<LabelKey> {
    let kind = text.chars().next()?;
    let rest = text.get(kind.len_utf8()..)?;
    match kind {
        'n' => u64::from_str_radix(rest, 16).ok().map(LabelKey::Number),
        't' => Some(LabelKey::Text(rest.to_owned())),
        'b' => match rest {
            "true" => Some(LabelKey::Boolean(true)),
            "false" => Some(LabelKey::Boolean(false)),
            _ => None,
        },
        'e' => Some(LabelKey::Error(rest.to_owned())),
        '-' => rest.is_empty().then_some(LabelKey::Empty),
        _ => None,
    }
}

/// The entries of a nested map, by key, so every device reads them in one
/// order.
fn entries(value: Option<&LoroValue>) -> impl Iterator<Item = (&str, &LoroValue)> {
    let mut entries: Vec<(&str, &LoroValue)> = match value {
        Some(LoroValue::Map(map)) => map
            .iter()
            .map(|(key, value)| (key.as_str(), value))
            .collect(),
        _ => Vec::new(),
    };
    entries.sort_unstable_by_key(|(key, _)| *key);
    entries.into_iter()
}

/// The value a register holds, `None` for bytes no build writes.
fn decoded<T: DeserializeOwned>(value: &LoroValue) -> Option<T> {
    match value {
        LoroValue::Binary(bytes) => postcard::from_bytes(bytes).ok(),
        _ => None,
    }
}

impl TrameState {
    /// The pivot tables of `sheet`, the smaller id first.
    pub(in crate::logic) fn pivot_records(
        &self,
        sheet: &Id<Sheet>,
    ) -> Vec<(Id<Pivot>, PivotRecord)> {
        let map = self.sheet_map(SheetRoot::Pivots, sheet);
        if map.is_empty() {
            return Vec::new();
        }
        let held = map.get_deep_value();
        entries(Some(&held))
            .take(PIVOTS_MAX)
            .filter_map(|(id, entry)| match entry {
                LoroValue::Map(entry) => {
                    Some((Id::from_text(id.to_owned()), PivotRecord::read(entry)))
                }
                _ => {
                    self.note_unreadable_key();
                    None
                }
            })
            .collect()
    }

    /// The map of the table `id` and the sheet it stands on.
    pub(super) fn pivot_entry(&self, id: &Id<Pivot>) -> Option<(Id<Sheet>, LoroMap)> {
        self.sheets_by_idx.iter().find_map(|sheet| {
            let map = self.sheet_map(SheetRoot::Pivots, sheet);
            match map.get(id.as_str())? {
                ValueOrContainer::Container(Container::Map(map)) => Some((sheet.clone(), map)),
                _ => None,
            }
        })
    }
}
