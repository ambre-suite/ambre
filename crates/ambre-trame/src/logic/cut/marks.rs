//! What a move carries beside the cells: the merges, the data rules, the
//! conditional formats and the defined names.
//!
//! Each one that lies wholly in the block moves with it. One the block takes
//! a part of stays where it is, and only what its text reads follows.

use loro::LoroValue;

use super::super::cells::SheetLines;
use super::super::*;
use super::writes::{Step, Writes};
use crate::logic::cond_formats::{CondFormatRecord, StoredCondRule};
use crate::logic::following::FollowingRange;
use crate::logic::formula::relocate::{Reader, Relocation, covers};
use crate::logic::validations::{StoredRule, ValidationRecord};

/// What an entry of a sheet lays over a rectangle of cells.
pub(in crate::logic) enum Mark {
    /// A merge, by the key of its last cell.
    Merge(String),
    Rule(ValidationRecord),
    Format(CondFormatRecord),
}

impl Mark {
    /// The mark `value` stores in the map `root`.
    pub(in crate::logic) fn read(root: SheetRoot, value: &LoroValue) -> Option<Self> {
        match (root, value) {
            (SheetRoot::Merges, LoroValue::String(end)) => Some(Self::Merge(end.to_string())),
            (SheetRoot::Validations, LoroValue::Binary(bytes)) => {
                postcard::from_bytes(bytes).ok().map(Self::Rule)
            }
            (SheetRoot::CondFormats, LoroValue::Binary(bytes)) => {
                postcard::from_bytes(bytes).ok().map(Self::Format)
            }
            _ => None,
        }
    }

    /// Its value as its map stores it.
    pub(in crate::logic) fn stored(self) -> Option<LoroValue> {
        let bytes = match self {
            Self::Merge(end) => return Some(end.into()),
            Self::Rule(record) => postcard::to_allocvec(&record),
            Self::Format(record) => postcard::to_allocvec(&record),
        };
        Some(LoroValue::Binary(bytes.ok()?.into()))
    }

    /// The rectangle it covers under `key` in the layout `index`. `None` once
    /// a line of a corner went.
    fn block(&self, key: &str, index: &SheetIndex) -> Option<CellRect> {
        let place = |key: &str| index.place(key).map(|(at, _)| at);
        match self {
            Self::Merge(end) => Some(CellRect::spanning(place(key)?, place(end)?)),
            Self::Rule(ValidationRecord { range, .. })
            | Self::Format(CondFormatRecord { range, .. }) => range.place(index),
        }
    }

    /// The range it covers, `None` for a merge, whose corners are its key and
    /// its value.
    pub(in crate::logic) const fn range_mut(&mut self) -> Option<&mut FollowingRange> {
        match self {
            Self::Rule(ValidationRecord { range, .. })
            | Self::Format(CondFormatRecord { range, .. }) => Some(range),
            Self::Merge(_) => None,
        }
    }

    /// The range whose values a list rule admits.
    pub(in crate::logic) const fn source_mut(&mut self) -> Option<&mut FollowingRange> {
        match self {
            Self::Rule(ValidationRecord {
                rule: StoredRule::ListRange { source },
                ..
            }) => Some(source),
            Self::Merge(_) | Self::Rule(_) | Self::Format(_) => None,
        }
    }

    /// The formulas and the literals it reads.
    pub(in crate::logic) fn operands(&mut self) -> Vec<&mut String> {
        match self {
            Self::Format(record) => operands(&mut record.rule),
            Self::Merge(_) | Self::Rule(_) => Vec::new(),
        }
    }
}

impl TrameState {
    /// Read where each merge, each data rule and each conditional format of
    /// the block lands, and what the text of every other one becomes.
    ///
    /// The paste splits the merges it covers. A rule that lands replaces the
    /// rules the paste covers. A wider one at the target stays, as it still
    /// rules the cells around. Of the two, the first in key order rules the
    /// cells of both.
    pub(super) fn move_marks(
        &self,
        by: &Relocation<'_>,
        lines: &SheetLines<'_>,
        writes: &mut Writes,
    ) {
        let landing_key = |at: CellPos| {
            let key = by.to_index.key_at(at)?;
            Some(key.as_str().to_owned())
        };
        // The rules the paste covers, which go once a rule lands.
        let mut covered = Writes::default();
        let mut rule_lands = false;
        for sheet in &self.sheets_by_idx {
            let Some(index) = lines.of(sheet, None) else {
                continue;
            };
            for root in [
                SheetRoot::Merges,
                SheetRoot::Validations,
                SheetRoot::CondFormats,
            ] {
                let map = self.sheet_map(root, sheet);
                let LoroValue::Map(entries) = map.get_value() else {
                    continue;
                };
                for (key, value) in entries.iter() {
                    let Some(mut mark) = Mark::read(root, value) else {
                        continue;
                    };
                    let block = mark.block(key, index);
                    let within = |rect| block.is_some_and(|block| covers(rect, block));
                    let to = block
                        .filter(|_| sheet == by.from_sheet && within(by.from))
                        .and_then(|block| by.landing_block(block));
                    let reader = Reader {
                        before: Some(sheet),
                        after: match (&mark, &to) {
                            (Mark::Format(_), Some(_)) => Some(by.to_sheet),
                            (Mark::Format(_), None) => Some(sheet),
                            _ => None,
                        },
                        serves: match &mark {
                            Mark::Format(_) => block.map_or(MergeSpan::CELL, |block| {
                                MergeSpan::new(block.row_count(), block.col_count())
                            }),
                            _ => MergeSpan::CELL,
                        },
                    };
                    let mut follows = false;
                    for operand in mark.operands() {
                        if let Some(after) = self.relocated(operand, by, reader, lines) {
                            *operand = after;
                            follows = true;
                        }
                    }
                    if let Some(source) = mark.source_mut()
                        && let Some(after) = self.relocated_range(source, by, lines)
                    {
                        *source = after;
                        follows = true;
                    }
                    // The rows of the mark went, and it goes with them.
                    if by.closing.is_some() && to.is_none() && within(by.from) {
                        writes.add(Step::Clear, &map, key, LoroValue::Null);
                        continue;
                    }
                    if to.is_some() && to == block && !follows {
                        continue;
                    }
                    let Some(to) = to else {
                        if follows && let Some(value) = mark.stored() {
                            writes.add(Step::Put, &map, key, value);
                        }
                        if sheet == by.to_sheet && within(by.to) {
                            match root {
                                SheetRoot::Merges => &mut *writes,
                                SheetRoot::Validations => &mut covered,
                                _ => continue,
                            }
                            .add(
                                Step::Clear,
                                &map,
                                key,
                                LoroValue::Null,
                            );
                        }
                        continue;
                    };
                    let landed = match &mut mark {
                        Mark::Merge(end) => {
                            let corners =
                                landing_key(to.top_left).zip(landing_key(to.bottom_right));
                            let Some((first, last)) = corners else {
                                continue;
                            };
                            *end = last;
                            first
                        }
                        Mark::Rule(ValidationRecord { range, .. })
                        | Mark::Format(CondFormatRecord { range, .. }) => {
                            *range = FollowingRange::over(to, by.to_index);
                            key.clone()
                        }
                    };
                    rule_lands |= root == SheetRoot::Validations;
                    if let Some(value) = mark.stored() {
                        writes.add(Step::Clear, &map, key, LoroValue::Null);
                        let map = self.sheet_map(root, by.to_sheet);
                        writes.add(Step::Land, &map, &landed, value);
                    }
                }
            }
        }
        if rule_lands {
            writes.append(covered);
        }
    }

    /// Carry the target of each defined name (`TRAME-388`).
    pub(super) fn move_names(
        &self,
        by: &Relocation<'_>,
        lines: &SheetLines<'_>,
        writes: &mut Writes,
    ) {
        let map = self.doc.get_map(Root::NamedRanges.as_str());
        let LoroValue::Map(names) = map.get_value() else {
            return;
        };
        if names.is_empty() {
            return;
        }
        for (name, target) in names.iter() {
            let LoroValue::String(target) = target else {
                continue;
            };
            if let Some(after) = self.relocated_range(&FollowingRange::read(target), by, lines) {
                writes.add(Step::Put, &map, name, after.into());
            }
        }
    }

    /// `range`, which names its sheet, after the move `by`. `None` when the
    /// move leaves it as it is.
    pub(in crate::logic) fn relocated_range(
        &self,
        range: &FollowingRange,
        by: &Relocation<'_>,
        lines: &SheetLines<'_>,
    ) -> Option<FollowingRange> {
        let reader = Reader {
            before: None,
            after: None,
            serves: MergeSpan::CELL,
        };
        self.relocated_expr(range.reference()?, by, reader, lines)
            .map(|after| FollowingRange::of(&after))
    }
}

/// The formula operands and the literals of a stored rule.
fn operands(rule: &mut StoredCondRule) -> Vec<&mut String> {
    match rule {
        StoredCondRule::GreaterThan(v)
        | StoredCondRule::LessThan(v)
        | StoredCondRule::Equal(v)
        | StoredCondRule::Contains(v)
        | StoredCondRule::StartsWith(v)
        | StoredCondRule::Formula(v) => vec![v],
        StoredCondRule::Between { low, high } => vec![low, high],
        StoredCondRule::IsEmpty
        | StoredCondRule::IsNotEmpty
        | StoredCondRule::IsError
        | StoredCondRule::ColorScale2 { .. }
        | StoredCondRule::ColorScale3 { .. }
        | StoredCondRule::DataBar { .. }
        | StoredCondRule::TopN(_)
        | StoredCondRule::BottomN(_)
        | StoredCondRule::TopNPercent(_)
        | StoredCondRule::BottomNPercent(_) => Vec::new(),
    }
}
