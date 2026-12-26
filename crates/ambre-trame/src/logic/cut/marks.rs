//! What a move carries beside the cells: the merges, the data rules, the
//! conditional formats and the defined names.
//!
//! Each one that lies wholly in the block moves with it. One the block takes
//! a part of stays where it is, and only what its text reads follows.

use ambre_core::index::Len;
use loro::LoroValue;

use super::super::cells::SheetLines;
use super::super::*;
use super::writes::{Step, Writes};
use crate::logic::cond_formats::{CondFormatRecord, StoredCondRule};
use crate::logic::formula::identity;
use crate::logic::formula::relocate::{Reader, Relocation, covers};
use crate::logic::formula::types::SheetQualifier;
use crate::logic::validations::{StoredRule, ValidationRecord};

/// What an entry of a sheet lays over a rectangle of cells.
pub(in crate::logic) enum Mark {
    /// A merge, by the key of its last cell.
    Merge(String),
    Rule(ValidationRecord),
    Format(CondFormatRecord),
}

/// The extent of a record of `rows` by `cols` lines, one cell at least: a
/// peer may store none.
fn extent(rows: Len<Row>, cols: Len<Col>) -> MergeSpan {
    MergeSpan::new(rows.max(Len::ONE), cols.max(Len::ONE))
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
            Self::Rule(record) => Some(extent(record.rows, record.cols).block_at(place(key)?)),
            Self::Format(record) => {
                let span = extent(record.rows, record.cols);
                Some(span.block_at(place(&record.top_left)?))
            }
        }
    }

    /// The formulas and the literals it reads.
    pub(in crate::logic) fn operands(&mut self) -> Vec<&mut String> {
        match self {
            Self::Rule(ValidationRecord {
                rule: StoredRule::ListRange { source },
                ..
            }) => vec![source],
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
    /// rules the paste covers. A wider one at the target stays: it still
    /// rules the cells around.
    pub(super) fn move_marks(
        &self,
        by: &Relocation<'_>,
        lines: &SheetLines<'_>,
        writes: &mut Writes,
    ) {
        let landing_key = |at: CellPos| {
            let key = by.to_index.key_at(by.landing(at)?)?;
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
                        .and_then(|block| {
                            landing_key(block.top_left).zip(landing_key(block.bottom_right))
                        });
                    let reader = Reader {
                        before: Some(sheet),
                        after: match (&mark, &to) {
                            (Mark::Format(_), Some(_)) => Some(by.to_sheet),
                            (Mark::Format(_), None) => Some(sheet),
                            // The range of a list always names its sheet.
                            _ => None,
                        },
                        serves: match &mark {
                            Mark::Format(record) => extent(record.rows, record.cols),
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
                    let Some((first, last)) = to else {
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
                            *end = last;
                            first
                        }
                        Mark::Rule(_) => {
                            rule_lands = true;
                            first
                        }
                        Mark::Format(record) => {
                            record.top_left = first;
                            key.clone()
                        }
                    };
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

    /// Carry the target of each defined name. A name stores positions, so its
    /// new target is written as positions too (`TRAME-062`).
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
        // An unqualified target, which an older build stored, reads the first
        // sheet of the strip.
        let first = self.sheet_order_ids().into_iter().next();
        let reader = Reader {
            before: first.as_ref(),
            after: first.as_ref(),
            serves: MergeSpan::CELL,
        };
        let index_of = |q: Option<&SheetQualifier>| match q {
            Some(SheetQualifier::Id(id)) => lines.of(id, None),
            q => lines.of(first.as_ref()?, q),
        };
        for (name, target) in names.iter() {
            let LoroValue::String(target) = target else {
                continue;
            };
            let after = parse_formula(target)
                .ok()
                .and_then(|target| self.relocated_expr(target, by, reader, lines));
            if let Some(after) = after {
                let target = render::render(&identity::unbind(after, &index_of));
                writes.add(Step::Put, &map, name, target.into());
            }
        }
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
        StoredCondRule::IsEmpty | StoredCondRule::IsNotEmpty | StoredCondRule::IsError => {
            Vec::new()
        }
    }
}
