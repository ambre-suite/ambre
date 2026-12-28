//! The validation form of the panel, read on the Logic thread
//! (`TRAME-FEAT-100`).
//!
//! The form holds what a person typed. The Logic thread reads it in the
//! forms cell entry uses. So "1,5" is a number in French, and "31/12/2027"
//! a date wherever the day comes first. A source range is read by the formula
//! parser, so a sheet name in quotes resolves as a formula's does.

use super::*;
use crate::logic::formula::types::SheetQualifier;
use crate::message::CellFloat;
use crate::message::{
    NumberBounds, RangeBounds, RuleKind, TrameRefusal, ValidationForm, ValidationKind,
};
use ambre_core::index::Len;
use ambre_core::{Char, Instant, SheetDateTime};

impl TrameState {
    /// Set the validation of the tracked selection from `form`. A field
    /// that reads as no value of its kind changes nothing and says so.
    pub(super) fn write_validation(&mut self, form: ValidationForm) -> TrameOutcome {
        let Some(kind) = self.read_form(&form) else {
            return TrameOutcome::display_only(vec![TrameEvent::Error {
                refusal: TrameRefusal::RuleUnreadable,
            }]);
        };
        let sheet = self.active_sheet.clone();
        let range = self.selected().every_cell();
        self.add_validation(&sheet, range, kind, form.on_invalid, form.message)
    }

    /// The rule `form` describes, or `None` when a field reads as nothing
    /// of its kind. A bound left blank is open, but a range keeps one.
    fn read_form(&self, form: &ValidationForm) -> Option<ValidationKind> {
        let (first, second) = (form.first.trim(), form.second.trim());
        Some(match form.kind {
            RuleKind::List => {
                let values: Vec<String> = first
                    .split([',', ';'])
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
                    .map(str::to_owned)
                    .collect();
                if values.is_empty() {
                    return None;
                }
                ValidationKind::List(values)
            }
            RuleKind::ListRange => {
                let (sheet, range) = self.source_range(first)?;
                ValidationKind::ListRange { sheet, range }
            }
            RuleKind::Number | RuleKind::Whole => {
                let limits =
                    NumberBounds::new(self.form_number(first)?, self.form_number(second)?).ok()?;
                // "Between" admits its ends, as in Excel and Google Sheets.
                let bounds = RangeBounds::Inclusive;
                if form.kind == RuleKind::Number {
                    ValidationKind::NumberRange { limits, bounds }
                } else {
                    ValidationKind::NumberInteger { limits, bounds }
                }
            }
            RuleKind::TextLength => {
                let min = optional(first, |t| t.parse::<u32>().ok().map(Len::<Char>::new))?;
                let max = optional(second, |t| t.parse::<u32>().ok().map(Len::<Char>::new))?;
                if min.is_none() && max.is_none() || min.zip(max).is_some_and(|(a, b)| a > b) {
                    return None;
                }
                ValidationKind::TextLength { min, max }
            }
            RuleKind::Date => {
                let min = optional(first, |t| self.form_date(t))?;
                let max = optional(second, |t| self.form_date(t))?;
                if min.is_none() && max.is_none()
                    || min.zip(max).is_some_and(|(a, b)| a.get() > b.get())
                {
                    return None;
                }
                ValidationKind::DateRange { min, max }
            }
        })
    }

    /// A number typed in the reader's forms.
    fn form_number(&self, text: &str) -> Option<Bounded<CellFloat>> {
        let canonical = self.typed_forms().canonical(text)?;
        Bounded::<CellFloat>::try_new(canonical.parse::<f64>().ok()?).ok()
    }

    /// A date typed in the reader's forms, or in the ISO form.
    fn form_date(&self, text: &str) -> Option<Instant<SheetDateTime>> {
        let day = self
            .typed_forms()
            .typed_date(text)
            .and_then(super::locale::day_serial)
            .or_else(|| super::locale::iso_day(text))?;
        Some(Instant::<SheetDateTime>::new(day.get() as f64))
    }

    /// The sheet and the cells a source reference names, such as `A1:A3`
    /// or `'Lists'!A1:A3`. An unqualified reference names the active sheet.
    fn source_range(&self, text: &str) -> Option<(Id<Sheet>, CellRect)> {
        let (sheet, inner) = match parse_formula(text.trim_start_matches('=')).ok()? {
            Expr::SheetRef { sheet, inner } => {
                let id = match sheet {
                    SheetQualifier::Name(name) => self
                        .engine_sheet_by_name
                        .get(&name.key())
                        .and_then(|idx| self.sheets_by_idx.get(idx.to_usize()))
                        .cloned()?,
                    SheetQualifier::Id(id) => id,
                };
                (id, *inner)
            }
            bare => (self.active_sheet.clone(), bare),
        };
        let range = match inner {
            Expr::CellRef(at) => {
                let at = CellPos::new(at.row, at.col);
                CellRect::spanning(at, at)
            }
            Expr::Range(r) => CellRect::spanning(
                CellPos::new(r.row_start, r.col_start),
                CellPos::new(r.row_end, r.col_end),
            ),
            _ => return None,
        };
        Some((sheet, range))
    }
}

/// `read` of `text`, or `Some(None)` for a blank: a blank bound is open,
/// and a text that reads as nothing refuses the form.
fn optional<T>(text: &str, read: impl FnOnce(&str) -> Option<T>) -> Option<Option<T>> {
    if text.is_empty() {
        Some(None)
    } else {
        read(text).map(Some)
    }
}
