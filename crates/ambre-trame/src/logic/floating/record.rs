//! One object as the document holds it.
//!
//! A key that is absent, or that holds a value no build writes, reads as the
//! default of its field.

use ambre_chart::{
    ChartChoices, ChartKey, ChartSetting, SeriesKey, SeriesLook, SeriesSetting, Solid, Stored,
};
use ambre_core::crdt::CrdtName as _;
use ambre_core::id::{Floating, Id, Sheet};
use ambre_core::{ContentHash, Flag as _, Point, Size, Validated};
use loro::{Container, LoroValue, ValueOrContainer};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::logic::document::Uid;
use crate::logic::document::schema::{FieldValues, FloatingKey, FloatingWord, HIDDEN_SERIES};
use crate::logic::following::FollowingRange;
use crate::logic::hash::HashMap;
use crate::logic::{Doc, Px, SheetRoot, TrameState};
use crate::message::{ChartHeads, CornerTie, LineNames, SeriesIn, SeriesShown};

/// The most objects a sheet reads. A peer writes the map, so each reader
/// stops at one bound.
pub(super) const FLOATING_MAX: usize = 1_000;

/// The corner of an object.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(in crate::logic) struct Corner {
    /// The cell it stands in, named by its lines.
    pub(in crate::logic) cell: FollowingRange,
    /// How far it stands from the corner of that cell.
    pub(in crate::logic) inset: Point<Px<Doc>>,
    /// Where it stood on the sheet at its last write. It stands there again
    /// once a peer deleted the line of its cell.
    pub(in crate::logic) at: Point<Px<Doc>>,
}

/// One object of a sheet.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::logic) struct FloatingRecord {
    pub(in crate::logic) corner: Option<Corner>,
    pub(in crate::logic) size: Option<Size<Px<Doc>>>,
    pub(in crate::logic) tie: CornerTie,
    pub(in crate::logic) stack: f64,
    pub(in crate::logic) description: String,
    pub(in crate::logic) body: Body,
}

/// What an object holds, by its kind.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::logic) enum Body {
    Chart(Box<ChartRecord>),
    Picture(PictureRecord),
    /// A kind a later build writes.
    Later,
}

/// A picture as the document holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::logic) struct PictureRecord {
    /// The address the media flow gave the file, or `None` for a text that
    /// spells no address.
    pub(in crate::logic) address: Option<Validated<ContentHash>>,
}

impl Body {
    /// The chart, when the object is one.
    pub(in crate::logic) fn chart(&self) -> Option<&ChartRecord> {
        match self {
            Self::Chart(chart) => Some(chart),
            Self::Picture(_) | Self::Later => None,
        }
    }

    /// The chart by value, when the object is one.
    pub(in crate::logic) fn into_chart(self) -> Option<Box<ChartRecord>> {
        match self {
            Self::Chart(chart) => Some(chart),
            Self::Picture(_) | Self::Later => None,
        }
    }
}

/// What the user set on the line of one series.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::logic) struct LineRecord {
    pub(in crate::logic) look: SeriesLook,
    pub(in crate::logic) shown: SeriesShown,
}

impl Default for LineRecord {
    fn default() -> Self {
        Self {
            look: SeriesLook::default(),
            shown: SeriesShown::Shown,
        }
    }
}

/// A chart as the document holds it.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::logic) struct ChartRecord {
    pub(in crate::logic) range: Option<FollowingRange>,
    pub(in crate::logic) series_in: SeriesIn,
    pub(in crate::logic) heads: ChartHeads,
    pub(in crate::logic) order: Vec<Uid>,
    pub(in crate::logic) lines: HashMap<Uid, LineRecord>,
    pub(in crate::logic) choices: ChartChoices,
    pub(in crate::logic) solid: Option<Solid>,
}

impl FloatingRecord {
    /// The object of the map `entry`.
    fn read(entry: &loro::LoroMapValue) -> Self {
        let fields = FieldValues::<FloatingKey>::new(entry);
        let is = |key, word: FloatingWord| matches!(fields.get(key), Some(LoroValue::String(text)) if text.as_str() == word.as_str());
        Self {
            corner: decoded(fields.get(FloatingKey::Anchor)),
            size: decoded(fields.get(FloatingKey::Size)),
            tie: if is(FloatingKey::Tie, FloatingWord::MovesAndSizes) {
                CornerTie::MovesAndSizes
            } else if is(FloatingKey::Tie, FloatingWord::Fixed) {
                CornerTie::Fixed
            } else {
                CornerTie::Moves
            },
            stack: match fields.get(FloatingKey::Stack) {
                Some(LoroValue::Double(stack)) if stack.is_finite() => *stack,
                _ => 0.0,
            },
            description: text(fields.get(FloatingKey::Description)).unwrap_or_default(),
            body: if is(FloatingKey::Kind, FloatingWord::Chart) {
                Body::Chart(Box::new(ChartRecord::read(entry)))
            } else if is(FloatingKey::Kind, FloatingWord::Picture) {
                let address = text(fields.get(FloatingKey::Media));
                Body::Picture(PictureRecord {
                    address: address.and_then(|text| Validated::parse(text).ok()),
                })
            } else {
                Body::Later
            },
        }
    }
}

impl ChartRecord {
    fn read(entry: &loro::LoroMapValue) -> Self {
        let fields = FieldValues::<FloatingKey>::new(entry);
        let names =
            |key| LineNames::from_bool(!matches!(fields.get(key), Some(LoroValue::Bool(false))));
        let mut choices = ChartChoices::default();
        for key in ChartKey::ALL {
            let stored = entry.get(key.as_str()).and_then(stored_of);
            if let Some(setting) = stored.and_then(|stored| ChartSetting::read(*key, &stored)) {
                setting.apply(&mut choices);
            }
        }
        Self {
            range: text(fields.get(FloatingKey::Range)).map(|text| FollowingRange::read(&text)),
            series_in: match fields.get(FloatingKey::SeriesIn) {
                Some(LoroValue::String(word)) if word.as_str() == FloatingWord::Rows.as_str() => {
                    SeriesIn::Rows
                }
                _ => SeriesIn::Columns,
            },
            heads: ChartHeads {
                series: names(FloatingKey::SeriesNames),
                places: names(FloatingKey::PlaceNames),
            },
            order: text(fields.get(FloatingKey::SeriesOrder))
                .map(|order| order.split(' ').filter_map(Uid::parse).collect())
                .unwrap_or_default(),
            lines: lines_of(fields.get(FloatingKey::Series)),
            choices,
            solid: decoded(fields.get(FloatingKey::Solid)),
        }
    }
}

/// The settings of each line the map `series` names.
fn lines_of(series: Option<&LoroValue>) -> HashMap<Uid, LineRecord> {
    let mut lines: HashMap<Uid, LineRecord> = HashMap::default();
    let Some(LoroValue::Map(entries)) = series else {
        return lines;
    };
    for (key, value) in entries.iter() {
        let Some((line, setting)) = key.split_once('/') else {
            continue;
        };
        let Some(line) = Uid::parse(line) else {
            continue;
        };
        if setting == HIDDEN_SERIES {
            if matches!(value, LoroValue::Bool(true)) {
                lines.entry(line).or_default().shown = SeriesShown::Hidden;
            }
            continue;
        }
        let read = SeriesKey::parse(setting)
            .zip(stored_of(value))
            .and_then(|(key, stored)| SeriesSetting::read(key, &stored));
        if let Some(setting) = read {
            setting.apply(&mut lines.entry(line).or_default().look);
        }
    }
    lines
}

/// The key of `setting` for the series of `line`.
pub(super) fn line_key(line: Uid, setting: &str) -> String {
    format!("{}/{setting}", line.to_key_part())
}

fn text(value: Option<&LoroValue>) -> Option<String> {
    match value? {
        LoroValue::String(text) => Some(text.to_string()),
        _ => None,
    }
}

/// The value a register holds, `None` for bytes no build writes.
fn decoded<T: DeserializeOwned>(value: Option<&LoroValue>) -> Option<T> {
    match value? {
        LoroValue::Binary(bytes) => postcard::from_bytes(bytes).ok(),
        _ => None,
    }
}

/// `value` free of its CRDT type.
fn stored_of(value: &LoroValue) -> Option<Stored> {
    match value {
        LoroValue::String(text) => Some(Stored::Text(text.to_string())),
        LoroValue::Double(number) => Some(Stored::Number(*number)),
        _ => None,
    }
}

impl TrameState {
    /// The objects of `sheet`, from the back to the front.
    pub(in crate::logic) fn floating_records(
        &self,
        sheet: &Id<Sheet>,
    ) -> Vec<(Id<Floating>, FloatingRecord)> {
        let map = self.sheet_map(SheetRoot::Floating, sheet);
        if map.is_empty() {
            return Vec::new();
        }
        let LoroValue::Map(entries) = map.get_deep_value() else {
            return Vec::new();
        };
        let mut ids: Vec<&String> = entries.keys().collect();
        ids.sort_unstable();
        let mut read: Vec<_> = ids
            .into_iter()
            .take(FLOATING_MAX)
            .filter_map(|id| match entries.get(id)? {
                LoroValue::Map(entry) => Some((
                    Id::<Floating>::from_text(id.clone()),
                    FloatingRecord::read(entry),
                )),
                _ => {
                    self.note_unreadable_key();
                    None
                }
            })
            .collect();
        // The sort keeps the order of the ids for equal places.
        read.sort_by(|(_, a), (_, b)| a.stack.total_cmp(&b.stack));
        read
    }

    /// The map of the object `id` of `sheet`, when it stands.
    pub(super) fn floating_entry(
        &self,
        sheet: &Id<Sheet>,
        id: &Id<Floating>,
    ) -> Option<loro::LoroMap> {
        match self
            .sheet_map(SheetRoot::Floating, sheet)
            .get(id.as_str())?
        {
            ValueOrContainer::Container(Container::Map(map)) => Some(map),
            _ => None,
        }
    }
}
