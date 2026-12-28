//! The defined names as the panel lists them, and the way to their cells
//! (`trame-named-ranges`).

use super::rename_name::refused;
use super::*;
use crate::logic::formula::types::{Anchor, AxisSpan, RangeDep, SheetQualifier, SpanLines};
use crate::message::{GoTo, NameEntry, NamePlace, Selected, SelectionKind, TrameRefusal};

/// Whether the view holds the names as they stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NamesTold {
    Current,
    /// The names were read again since the last list.
    Stale,
}

impl TrameState {
    /// Add the list of the names when a merge changed one and `events` holds
    /// no list.
    pub(super) fn tell_names(&mut self, events: &mut Vec<TrameEvent>) {
        let told = std::mem::replace(&mut self.names_told, NamesTold::Current);
        if told == NamesTold::Stale && !events.iter().any(|e| matches!(e, TrameEvent::Names(_))) {
            events.push(self.names_event());
        }
    }

    /// Every defined name with its cells as they stand, in alphabetical order.
    pub(super) fn names_event(&self) -> TrameEvent {
        let mut names: Vec<NameEntry> = self
            .named
            .iter()
            .map(|(name, target)| {
                let place = self.name_place(target);
                NameEntry {
                    name: name.clone(),
                    reference: place
                        .as_ref()
                        .map(|place| self.shown_reference(place))
                        .unwrap_or_default(),
                    place,
                }
            })
            .collect();
        names.sort_unstable_by(|a, b| {
            let fold = |entry: &NameEntry| entry.name.as_str().to_ascii_lowercase();
            fold(a)
                .cmp(&fold(b))
                .then_with(|| a.name.as_str().cmp(b.name.as_str()))
        });
        TrameEvent::Names(names.into())
    }

    /// Select what `to` names, on the sheet that holds it.
    pub(super) fn go_to(&mut self, to: &GoTo) -> TrameOutcome {
        let place = match to {
            GoTo::Cells(range) => {
                return TrameOutcome::display_only(vec![TrameEvent::SelectRange { rect: *range }]);
            }
            // A peer deleted the name since the list was sent.
            GoTo::Name(name) => match self.named.get(name) {
                Some(target) => self.name_place(target),
                None => return TrameOutcome::display_only(Vec::new()),
            },
        };
        let Some(place) = place else {
            return refused(TrameRefusal::NameBroken);
        };
        let mut outcome = self.activate_sheet(&place.sheet);
        outcome
            .display
            .push(TrameEvent::SelectRange { rect: place.range });
        outcome
    }

    /// Where `target` stands, or `None` once its cells are gone.
    fn name_place(&self, target: &NameTarget) -> Option<NamePlace> {
        let (sheet, range) = match target {
            NameTarget::Cell(at) => (at.sheet, CellRect::cell(CellPos::new(at.row, at.col))),
            NameTarget::Range(range) => (
                range.sheet,
                CellRect::spanning(
                    CellPos::new(range.row_start, range.col_start),
                    CellPos::new(range.row_end, range.col_end),
                ),
            ),
            NameTarget::Lines(span) => {
                let lines = match span.lines {
                    SpanLines::Rows { first, last } => Selected::Rows(first.through(last)),
                    SpanLines::Cols { first, last } => Selected::Cols(first.through(last)),
                };
                (span.sheet, lines.every_cell())
            }
            NameTarget::Broken => return None,
        };
        Some(NamePlace {
            sheet: self.sheets_by_idx.get(sheet.to_usize())?.clone(),
            range,
        })
    }

    /// The text a formula of the active sheet names `place` by.
    fn shown_reference(&self, place: &NamePlace) -> String {
        let (from, to) = (place.range.top_left, place.range.bottom_right);
        let typed = Anchor::Relative;
        let cells = match Selected::new(place.range, SelectionKind::Cells) {
            Selected::Cells(_) if from == to => Expr::CellRef(
                crate::logic::formula::types::CellRef::new(from.row, from.col),
            ),
            Selected::Cells(_) => Expr::Range(RangeDep::new(from.row, to.row, from.col, to.col)),
            Selected::Rows(_) => Expr::AxisSpan(AxisSpan::rows((from.row, typed), (to.row, typed))),
            Selected::Cols(_) | Selected::Sheet => {
                Expr::AxisSpan(AxisSpan::cols((from.col, typed), (to.col, typed)))
            }
        };
        let shown = match self.sheet_id_to_name.get(&place.sheet) {
            Some(name) if place.sheet != self.active_sheet => Expr::SheetRef {
                sheet: SheetQualifier::Name(name.clone()),
                inner: Box::new(cells),
            },
            _ => cells,
        };
        render::render(&shown)
    }
}

#[cfg(test)]
#[path = "name_list_tests.rs"]
mod tests;
