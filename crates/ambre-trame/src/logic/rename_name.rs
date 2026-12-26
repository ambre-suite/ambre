//! The rename of a defined name (`trame-named-ranges`, `TRAME-398`).
//!
//! A formula stores the name it reads, so a rename rewrites each formula that
//! uses it. The definition and the formulas go in one commit: one undo puts
//! all of them back.

use loro::LoroValue;

use super::cut::{Mark, Step, Writes};
use super::*;
use crate::logic::formula::rename::Renaming;
use crate::logic::formula::render;
use crate::message::TrameRefusal;

impl TrameState {
    /// Give the name of `by` its new spelling, wherever the workbook uses it.
    ///
    /// A name nobody defined changes nothing. A new spelling that no formula
    /// can read, or that names something already, is refused (`TRAME-400`).
    pub(super) fn rename_name(&mut self, by: Renaming<'_>) -> TrameOutcome {
        let names = self.doc.get_map(Root::NamedRanges.as_str());
        let Some(loro::ValueOrContainer::Value(target)) = names.get(by.from.as_str()) else {
            return TrameOutcome::display_only(vec![]);
        };
        if by.from == by.to {
            return TrameOutcome::display_only(vec![]);
        }
        if !Self::is_readable(by.to) {
            return refused(TrameRefusal::NameUnreadable);
        }
        if names.get(by.to.as_str()).is_some() {
            return refused(TrameRefusal::NameTaken);
        }
        let mut writes = Writes::default();
        writes.add(Step::Put, &names, by.to.as_str(), target);
        writes.add(Step::Clear, &names, by.from.as_str(), LoroValue::Null);
        for sheet in &self.sheets_by_idx {
            self.rename_in_cells(by, sheet, &mut writes);
            self.rename_in_rules(by, sheet, &mut writes);
        }
        writes.apply();
        self.doc.commit();
        self.reseed_engine();
        TrameOutcome {
            // The panel shows the formula of a rule (`TRAME-FEAT-093`).
            display: vec![TrameEvent::DataReset, self.data_rules_event()],
            update: self.flush_delta(),
            ephemeral: None,
        }
    }

    /// Read what each formula of `sheet` becomes. A cell of a removed line is
    /// read too, since an undo may bring the line back.
    fn rename_in_cells(&self, by: Renaming<'_>, sheet: &Id<Sheet>, writes: &mut Writes) {
        let map = self.sheet_map(SheetRoot::Cells, sheet);
        map.for_each(|key, value| {
            if let loro::ValueOrContainer::Value(LoroValue::String(text)) = value
                && let Some(after) = renamed(by, &text)
            {
                writes.add(Step::Put, &map, key, after.into());
            }
        });
    }

    /// Read what the formulas of the data rules and of the conditional formats
    /// of `sheet` become.
    fn rename_in_rules(&self, by: Renaming<'_>, sheet: &Id<Sheet>, writes: &mut Writes) {
        for root in [SheetRoot::Validations, SheetRoot::CondFormats] {
            let map = self.sheet_map(root, sheet);
            map.for_each(|key, value| {
                let loro::ValueOrContainer::Value(value) = value else {
                    return;
                };
                let Some(mut mark) = Mark::read(root, &value) else {
                    return;
                };
                let mut changed = false;
                for operand in mark.operands() {
                    if let Some(after) = renamed(by, operand) {
                        *operand = after;
                        changed = true;
                    }
                }
                if changed && let Some(value) = mark.stored() {
                    writes.add(Step::Put, &map, key, value);
                }
            });
        }
    }
}

/// An outcome that answers `why` and writes nothing.
fn refused(why: TrameRefusal) -> TrameOutcome {
    TrameOutcome::display_only(vec![TrameEvent::Error { refusal: why }])
}

/// `text`, a stored formula, with the name rewritten. `None` when it does not
/// use the name, or when it is no formula.
fn renamed(by: Renaming<'_>, text: &str) -> Option<String> {
    let body = text.strip_prefix('=')?;
    // A parse costs far more than a search, and few formulas use one name.
    if !body.contains(by.from.as_str()) {
        return None;
    }
    let after = by.of(parse_formula(body).ok()?)?;
    Some(format!("={}", render::render(&after)))
}
