//! What a move carries beside the cells: the merges, the data rules, the
//! conditional formats, the defined names and the comment threads.
//!
//! Each one that lies wholly in the block moves with it. One the block takes
//! a part of stays where it is, and only what its text reads follows.

use ambre_core::index::Len;
use loro::LoroValue;

use super::super::cells::SheetLines;
use super::super::*;
use crate::logic::cond_formats::{CondFormatRecord, StoredCondRule};
use crate::logic::formula::identity;
use crate::logic::formula::relocate::{Reader, Relocation, covers};
use crate::logic::formula::types::SheetQualifier;
use crate::logic::validations::{StoredRule, ValidationRecord};

/// The rectangle of a record of `rows` by `cols` lines whose top-left cell is
/// `at`.
fn extent_at(at: CellPos, rows: Len<Row>, cols: Len<Col>) -> CellRect {
    MergeSpan::new(rows.max(Len::ONE), cols.max(Len::ONE)).block_at(at)
}

impl TrameState {
    /// The entries of the map `root` of `sheet`, in key order.
    fn entries_of(&self, root: SheetRoot, sheet: &Id<Sheet>) -> Vec<(String, LoroValue)> {
        let map = self.doc.get_map(SheetContainer::of(root, sheet).as_str());
        let LoroValue::Map(entries) = map.get_value() else {
            return Vec::new();
        };
        let mut entries: Vec<(String, LoroValue)> = entries
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        entries.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        entries
    }

    /// The key of the cell where `at` of the block lands.
    fn landing_key(by: &Relocation<'_>, at: CellPos) -> Option<String> {
        let key = by.to_index.key_at(by.landing(at)?)?;
        Some(key.as_str().to_owned())
    }

    /// Move each merge of the block, and split each one the paste covers.
    pub(super) fn move_merges(&self, by: &Relocation<'_>, from_index: &SheetIndex) {
        let mut landed = Vec::new();
        let places = [
            (by.from_sheet, from_index, by.from),
            (by.to_sheet, by.to_index, by.to),
        ];
        for (n, (sheet, index, rect)) in places.into_iter().enumerate() {
            let map = self
                .doc
                .get_map(SheetContainer::of(SheetRoot::Merges, sheet).as_str());
            for (key, value) in self.entries_of(SheetRoot::Merges, sheet) {
                let LoroValue::String(extent) = &value else {
                    continue;
                };
                let (Some((master, _)), Some((end, _))) = (index.place(&key), index.place(extent))
                else {
                    continue;
                };
                if !covers(rect, CellRect::spanning(master, end)) {
                    continue;
                }
                if n == 0 {
                    landed.extend(Self::landing_key(by, master).zip(Self::landing_key(by, end)));
                }
                let _ = map.delete(&key);
            }
        }
        let map = self
            .doc
            .get_map(SheetContainer::of(SheetRoot::Merges, by.to_sheet).as_str());
        for (master, end) in landed {
            let _ = map.insert(&master, end.as_str());
        }
    }

    /// Move each data rule of the block, and carry the range each list of the
    /// workbook reads its values from.
    ///
    /// A rule that lands replaces the rules the paste covers. A wider one at
    /// the target stays: it still rules the cells around.
    pub(super) fn move_rules(&self, by: &Relocation<'_>, lines: &SheetLines<'_>) {
        let mut landed = Vec::new();
        for sheet in &self.sheets_by_idx {
            let Some(index) = lines.of(sheet, None) else {
                continue;
            };
            let map = self
                .doc
                .get_map(SheetContainer::of(SheetRoot::Validations, sheet).as_str());
            for (key, value) in self.entries_of(SheetRoot::Validations, sheet) {
                let LoroValue::Binary(bytes) = &value else {
                    continue;
                };
                let Ok(mut record) = postcard::from_bytes::<ValidationRecord>(bytes) else {
                    continue;
                };
                let reader = Reader {
                    before: None,
                    after: None,
                    serves: MergeSpan::CELL,
                };
                let follows = match &mut record.rule {
                    StoredRule::ListRange { source } => self
                        .relocated(source, by, reader, lines)
                        .map(|after| *source = after)
                        .is_some(),
                    _ => false,
                };
                let to = index
                    .place(&key)
                    .map(|(at, _)| at)
                    .filter(|&at| {
                        sheet == by.from_sheet
                            && covers(by.from, extent_at(at, record.rows, record.cols))
                    })
                    .and_then(|at| Self::landing_key(by, at));
                let Some(value) = encoded(&record) else {
                    continue;
                };
                match to {
                    Some(to) => {
                        let _ = map.delete(&key);
                        landed.push((to, value));
                    }
                    None if follows => {
                        let _ = map.insert(&key, value);
                    }
                    None => {}
                }
            }
        }
        if landed.is_empty() {
            return;
        }
        let map = self
            .doc
            .get_map(SheetContainer::of(SheetRoot::Validations, by.to_sheet).as_str());
        for (key, value) in self.entries_of(SheetRoot::Validations, by.to_sheet) {
            let covered = match &value {
                LoroValue::Binary(bytes) => postcard::from_bytes::<ValidationRecord>(bytes).ok(),
                _ => None,
            }
            .zip(by.to_index.place(&key))
            .is_some_and(|(record, (at, _))| {
                covers(by.to, extent_at(at, record.rows, record.cols))
            });
            if covered {
                let _ = map.delete(&key);
            }
        }
        for (key, value) in landed {
            // A wider rule that opens on the same cell holds the key. It
            // rules more cells than the one that lands, so it stays.
            if map.get(&key).is_none() {
                let _ = map.insert(&key, value);
            }
        }
    }

    /// Move each conditional format of the block, and carry what the operands
    /// of every other one read.
    pub(super) fn move_cond_formats(&self, by: &Relocation<'_>, lines: &SheetLines<'_>) {
        let target = SheetContainer::of(SheetRoot::CondFormats, by.to_sheet);
        for sheet in &self.sheets_by_idx {
            let Some(index) = lines.of(sheet, None) else {
                continue;
            };
            let map = self
                .doc
                .get_map(SheetContainer::of(SheetRoot::CondFormats, sheet).as_str());
            for (id, value) in self.entries_of(SheetRoot::CondFormats, sheet) {
                let LoroValue::Binary(bytes) = &value else {
                    continue;
                };
                let Ok(mut record) = postcard::from_bytes::<CondFormatRecord>(bytes) else {
                    continue;
                };
                let to = index
                    .place(&record.top_left)
                    .map(|(at, _)| at)
                    .filter(|&at| {
                        sheet == by.from_sheet
                            && covers(by.from, extent_at(at, record.rows, record.cols))
                    })
                    .and_then(|at| Self::landing_key(by, at));
                let reader = Reader {
                    before: Some(sheet),
                    after: Some(if to.is_some() { by.to_sheet } else { sheet }),
                    serves: MergeSpan::new(record.rows, record.cols),
                };
                let mut follows = false;
                for operand in operands(&mut record.rule) {
                    if let Some(after) = self.relocated(operand, by, reader, lines) {
                        *operand = after;
                        follows = true;
                    }
                }
                let moves = to.is_some();
                if let Some(to) = to {
                    record.top_left = to;
                }
                if !moves && !follows {
                    continue;
                }
                let Some(value) = encoded(&record) else {
                    continue;
                };
                if moves && by.from_sheet != by.to_sheet {
                    let _ = map.delete(&id);
                    let _ = self.doc.get_map(target.as_str()).insert(&id, value);
                } else {
                    let _ = map.insert(&id, value);
                }
            }
        }
    }

    /// Carry the target of each defined name. A name stores positions, so its
    /// new target is written as positions too (`TRAME-062`).
    pub(super) fn move_names(&self, by: &Relocation<'_>, lines: &SheetLines<'_>) {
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
        let mut moved: Vec<(&String, String)> = names
            .iter()
            .filter_map(|(name, target)| {
                let LoroValue::String(target) = target else {
                    return None;
                };
                let after = self.relocated_expr(parse_formula(target).ok()?, by, reader, lines)?;
                let index_of = |q: Option<&SheetQualifier>| match q {
                    Some(SheetQualifier::Id(id)) => lines.of(id, None),
                    q => lines.of(first.as_ref()?, q),
                };
                Some((name, render::render(&identity::unbind(after, &index_of))))
            })
            .collect();
        moved.sort_unstable();
        for (name, target) in moved {
            let _ = map.insert(name, target.as_str());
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

/// `record` as its register stores it.
fn encoded(record: &impl serde::Serialize) -> Option<LoroValue> {
    let bytes = postcard::to_allocvec(record).ok()?;
    Some(LoroValue::Binary(bytes.into()))
}
