// ambre-trame/src/logic/validations.rs
// The data validations of a sheet (`trame-cell-editing`, section 3, the gate).
//
// A validation is an input aid, never an integrity barrier. A local write that
// breaks a `Reject` rule is refused before it reaches the document. A peer's
// write is applied whatever it breaks, then warned about.

use super::*;
use crate::logic::document::CellKey;
use crate::logic::following::FollowingRange;
use crate::message::{
    CellFloat, NumberBounds, RangeBounds, TrameRefusal, ValidationKind, ValidationOnInvalid,
    ValidationTone,
};
use ambre_core::index::Len;
use ambre_core::{Char, Instant, SheetDateTime};
use serde::{Deserialize, Serialize};

/// The sheet and the range a stored list reference names today, or `None`
/// once it names no cell.
pub(super) type ListPlace<'a> = &'a dyn Fn(&FollowingRange) -> Option<(Id<Sheet>, CellRect)>;

/// What the register of one validation holds, postcard-encoded whole. The map
/// key is its minted id. A key of version 17 is the key of a cell and names
/// nothing more. The range follows its cells (`TRAME-407`).
#[derive(Serialize, Deserialize)]
pub(in crate::logic) struct ValidationRecord {
    pub(in crate::logic) range: FollowingRange,
    pub(in crate::logic) rule: StoredRule,
    pub(in crate::logic) on_invalid: StoredOnInvalid,
    pub(in crate::logic) message: String,
}

/// The predicate a register stores. Its own layout, apart from the bus type,
/// so a change of the command surface never changes a stored document.
#[derive(Serialize, Deserialize)]
pub(in crate::logic) enum StoredRule {
    List(Vec<String>),
    Decimal {
        min: Bounded<CellFloat>,
        max: Bounded<CellFloat>,
        ends: StoredEnds,
    },
    Whole {
        min: Bounded<CellFloat>,
        max: Bounded<CellFloat>,
        ends: StoredEnds,
    },
    TextLength {
        min: Option<Len<Char>>,
        max: Option<Len<Char>>,
    },
    /// Dates between two serials, each end admitted, a missing one open.
    Date {
        min: Option<Instant<SheetDateTime>>,
        max: Option<Instant<SheetDateTime>>,
    },
    /// The values of a range, which names its sheet (`TRAME-FEAT-085`).
    ListRange {
        source: FollowingRange,
    },
}

/// Whether a stored number range admits its two limits.
#[derive(Serialize, Deserialize, Clone, Copy)]
pub(in crate::logic) enum StoredEnds {
    Exclusive,
    Inclusive,
}

/// What a stored rule does with a value it refuses.
#[derive(Serialize, Deserialize, Clone, Copy)]
pub(in crate::logic) enum StoredOnInvalid {
    Reject,
    Warn,
    Info,
}

/// One validation of the active sheet, placed at its grid rectangle.
#[derive(Debug, Clone)]
pub(super) struct Validation {
    pub(super) rect: CellRect,
    pub(super) kind: ValidationKind,
    pub(super) on_invalid: ValidationOnInvalid,
    pub(super) message: String,
}

/// What the gate answers for one write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Verdict {
    /// No rule covers the cell, or the value meets the rule.
    Pass,
    /// A `Warn` or an `Info` rule refuses the value: write it, and say so.
    Warn(Notice),
    /// A `Reject` rule refuses the value: write nothing, and say so.
    Reject(String),
    /// The cell is closed to this user, whatever the value.
    Closed(super::protections::Protected),
}

/// What a rule says of a value it lets in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Notice {
    pub(super) tone: ValidationTone,
    pub(super) message: String,
}

/// Keep in `held` the one notice a batch of writes shows (`TRAME-FEAT-082`):
/// the first one, unless a louder one comes.
pub(super) fn hold_notice(held: &mut Option<(CellPos, Notice)>, at: CellPos, notice: Notice) {
    if held
        .as_ref()
        .is_none_or(|(_, kept)| kept.tone < notice.tone)
    {
        *held = Some((at, notice));
    }
}

/// The most entries a sheet's validation map is read for. A peer writes
/// them, so the walk is bounded the same way on every peer.
const VALIDATION_MAX_ENTRIES: usize = 4_096;

impl TrameState {
    /// Attach a validation to `range` of the active sheet
    /// (`trame-cell-editing`). Every rule the range overlaps is replaced, as
    /// a spreadsheet replaces it, in one commit: one undo item, one delta.
    pub(super) fn add_validation(
        &mut self,
        sheet_id: &Id<Sheet>,
        range: CellRect,
        kind: ValidationKind,
        on_invalid: ValidationOnInvalid,
        message: String,
    ) -> TrameOutcome {
        if *sheet_id != self.active_sheet {
            return refusal(TrameRefusal::RuleOffScreen);
        }
        let Some(rule) = self.stored_rule(&kind) else {
            return refusal(TrameRefusal::RuleNotSupported);
        };
        if let Err(why) =
            self.insert_validation(range, rule, StoredOnInvalid::of(on_invalid), message)
        {
            return TrameOutcome::display_only(
                why.map(Unmaterialized::notice).into_iter().collect(),
            );
        }
        self.doc.commit();
        TrameOutcome {
            // The panel lists the rules again (`TRAME-FEAT-093`).
            display: vec![self.data_rules_event()],
            update: self.flush_delta(),
            ephemeral: None,
        }
    }

    /// Write `rule` over `range` of the active sheet, uncommitted, in place
    /// of every rule it overlaps (`TRAME-IO-117`). A kind the store cannot
    /// hold, or a cell past the materialize bound, writes nothing.
    pub(super) fn import_validation(&mut self, rule: Validation) {
        let Some(stored) = self.stored_rule(&rule.kind) else {
            return;
        };
        let _ = self.insert_validation(
            rule.rect,
            stored,
            StoredOnInvalid::of(rule.on_invalid),
            rule.message,
        );
    }

    /// Write a rule over `range`, uncommitted, once every entry `range`
    /// overlaps is gone. Its first cell gets its lines, so an insert a peer
    /// makes at once above it moves the rule. The error is why that cell could
    /// not be placed, if that is why.
    fn insert_validation(
        &mut self,
        range: CellRect,
        rule: StoredRule,
        on_invalid: StoredOnInvalid,
        message: String,
    ) -> Result<(), Option<Unmaterialized>> {
        self.materialize(range.top_left).map_err(Some)?;
        let uid = self.mint_uid().ok_or(Some(Unmaterialized::Unwritten))?;
        let id = Id::<ambre_core::id::Validation>::mint_from(uid.peer, uid.counter);
        let record = ValidationRecord {
            range: FollowingRange::over(range, &self.index),
            rule,
            on_invalid,
            message,
        };
        let bytes = postcard::to_allocvec(&record).map_err(|_| None)?;
        let map = self.validation_map(&self.active_sheet.clone());
        self.delete_validations_over(&map, range);
        let _ = map.insert(id.as_str(), LoroValue::Binary(bytes.into()));
        Ok(())
    }

    /// Remove every validation of the active sheet that `range` overlaps
    /// (`trame-cell-editing`). A no-op, with no delta, when none does.
    pub(super) fn remove_validation(
        &mut self,
        sheet_id: &Id<Sheet>,
        range: CellRect,
    ) -> TrameOutcome {
        if *sheet_id != self.active_sheet {
            return TrameOutcome::display_only(vec![]);
        }
        let map = self.validation_map(&self.active_sheet.clone());
        if !self.delete_validations_over(&map, range) {
            return TrameOutcome::display_only(vec![]);
        }
        self.doc.commit();
        TrameOutcome {
            // The panel lists the rules again (`TRAME-FEAT-093`).
            display: vec![self.data_rules_event()],
            update: self.flush_delta(),
            ephemeral: None,
        }
    }

    /// The validations of the active sheet, in ascending key order. Of two
    /// that cover one cell, the first in that order rules it, the same on
    /// every peer. An entry no build writes is said and skipped
    /// (`TRAME-248`).
    pub(super) fn validations(&self) -> Vec<Validation> {
        self.validations_of(&self.active_sheet, &self.index)
    }

    /// The validations of `sheet`, placed through `index`, its sheet index.
    /// The order and the bound are those of [`Self::validations`].
    pub(super) fn validations_of(&self, sheet: &Id<Sheet>, index: &SheetIndex) -> Vec<Validation> {
        let LoroValue::Map(entries) = self.validation_map(sheet).get_value() else {
            return Vec::new();
        };
        let mut keyed: Vec<(&String, &LoroValue)> = entries.iter().collect();
        keyed.sort_by(|a, b| a.0.cmp(b.0));
        keyed
            .into_iter()
            .take(VALIDATION_MAX_ENTRIES)
            .filter_map(|(_, value)| {
                let Some(record) = ValidationRecord::read(value) else {
                    self.note_unreadable_key();
                    return None;
                };
                record.placed(index, &|s| self.list_place(s))
            })
            .collect()
    }

    /// The validation `key` holds in the map of `sheet`, laid out by `index`.
    #[cfg(test)]
    pub(super) fn validation_at(
        &self,
        sheet: &Id<Sheet>,
        index: &SheetIndex,
        key: &str,
    ) -> Option<Validation> {
        let value = self.validation_map(sheet).get(key)?.into_value().ok()?;
        ValidationRecord::read(&value)?.placed(index, &|s| self.list_place(s))
    }

    /// Judge a local write of `text` at `at` against the validation that
    /// covers the cell (`TRAME-FEAT-020`, `TRAME-FEAT-021`). A cleared cell
    /// and a formula pass: the rule reads what the user types.
    pub(super) fn validate_write(&self, at: CellPos, text: &str) -> Verdict {
        self.judge(&self.gate(), at, text)
    }

    /// Write the text a user typed at `at`, through the gate. A `Reject`
    /// rule refuses it whole (`TRAME-FEAT-020`). A `Warn` rule writes it and
    /// warns (`TRAME-FEAT-021`). The gate runs before the date
    /// format a typed date sets, so a refused write changes nothing.
    pub(super) fn write_typed(
        &mut self,
        at: CellPos,
        typed: &super::locale::Typed,
    ) -> TrameOutcome {
        let warning = match self.validate_write(at, typed.text.as_str()) {
            Verdict::Reject(message) => return self.refuse_write(at, message),
            Verdict::Closed(by) => return self.deny_write(at, &by),
            Verdict::Warn(notice) => Some(self.warn_write(at, notice)),
            Verdict::Pass => None,
        };
        if typed.kind == super::locale::TypedKind::Date {
            self.format_typed_date(at);
        }
        self.write_cell(at, &typed.text);
        let mut out = self.finish_cell_writes();
        out.display.extend(warning);
        out
    }

    /// The refusal of a write a `Reject` rule blocked. It emits no CRDT delta
    /// (`TRAME-FEAT-047`) and names the rule (`TRAME-FEAT-020`). The view
    /// drew the text at once, so the cell is repainted from the document.
    pub(super) fn refuse_write(&self, at: CellPos, message: String) -> TrameOutcome {
        let mut display: Vec<TrameEvent> = self
            .repaint_event(repaint::Repaint::Cells(None).with(at))
            .into_iter()
            .collect();
        display.push(TrameEvent::ValidationError {
            version: self.served_version,
            row: at.row,
            col: at.col,
            message,
        });
        TrameOutcome::display_only(display)
    }

    /// What a local write that broke a `Warn` or an `Info` rule adds to its
    /// reply (`TRAME-FEAT-021`, `TRAME-FEAT-101`).
    pub(super) fn warn_write(&self, at: CellPos, notice: Notice) -> TrameEvent {
        let Notice { tone, message } = notice;
        TrameEvent::ValidationWarning {
            tone,
            version: self.served_version,
            row: at.row,
            col: at.col,
            message,
        }
    }

    /// Take the notice the last batch of writes held.
    pub(super) fn take_notice(&mut self) -> Option<TrameEvent> {
        let (at, notice) = self.write_warning.take()?;
        Some(self.warn_write(at, notice))
    }

    /// The warning for the first cell of `keys` whose value a peer wrote
    /// against a local rule (`TRAME-FEAT-050`). The write stays applied
    /// (`TRAME-FEAT-022`). The reader is told once, in the tone of the
    /// rule. A `Reject` rule warns: the value is there already.
    pub(super) fn remote_validation_warning<'a>(
        &self,
        keys: impl IntoIterator<Item = &'a CellKey>,
    ) -> Option<TrameEvent> {
        let gate = self.gate();
        if !gate.has_rules() {
            return None;
        }
        keys.into_iter()
            .filter_map(|key| self.index.place(key.as_str()).map(|(at, _)| at))
            .find_map(|at| {
                let raw = self.cell_raw(at);
                if raw.as_str().is_empty() || raw.is_formula() {
                    return None;
                }
                let rule = self.broken_rule(&gate, at, raw.literal())?;
                Some(self.warn_write(at, rule.notice()))
            })
    }

    /// The validation map of `sheet`.
    fn validation_map(&self, sheet: &Id<Sheet>) -> loro::LoroMap {
        self.sheet_map(SheetRoot::Validations, sheet)
    }

    /// Delete, uncommitted, every entry of `map` whose rectangle meets
    /// `range`. Returns whether one went.
    fn delete_validations_over(&self, map: &loro::LoroMap, range: CellRect) -> bool {
        let LoroValue::Map(entries) = map.get_value() else {
            return false;
        };
        let gone: Vec<String> = entries
            .iter()
            .filter(|(_, value)| {
                ValidationRecord::read(value)
                    .and_then(|record| record.range.place(&self.index))
                    .is_some_and(|held| held.overlaps(range))
            })
            .map(|(key, _)| key.clone())
            .collect();
        for key in &gone {
            let _ = map.delete(key);
        }
        !gone.is_empty()
    }
}

impl Validation {
    /// Whether the rule admits the literal `text` a cell holds.
    pub(super) fn admits(&self, text: &str) -> bool {
        let number = crate::logic::formula::types::finite_number(text);
        match &self.kind {
            ValidationKind::List(values) => values
                .iter()
                .any(|v| crate::logic::formula::text::fold_cmp(v, text).is_eq()),
            ValidationKind::NumberRange { limits, bounds } => {
                number.is_some_and(|n| within(n, *limits, *bounds))
            }
            ValidationKind::NumberInteger { limits, bounds } => {
                number.is_some_and(|n| n.fract() == 0.0 && within(n, *limits, *bounds))
            }
            ValidationKind::TextLength { min, max } => {
                let len = Len::<Char>::of(text.chars().count());
                min.is_none_or(|min| len >= min) && max.is_none_or(|max| len <= max)
            }
            // A typed date is stored as its serial (`TRAME-FEAT-083`).
            ValidationKind::DateRange { min, max } => number.is_some_and(|n| {
                min.is_none_or(|min| n >= min.get()) && max.is_none_or(|max| n <= max.get())
            }),
            // The gate reads the values of a range; a kind the store cannot
            // hold never reaches here. Admit both.
            _ => true,
        }
    }

    /// What this rule says of a value it lets in, in its own tone. A `Reject`
    /// rule warns: a peer wrote the value already.
    pub(super) fn notice(&self) -> Notice {
        let tone = match self.on_invalid {
            ValidationOnInvalid::Info => ValidationTone::Information,
            ValidationOnInvalid::Warn | ValidationOnInvalid::Reject => ValidationTone::Warning,
        };
        Notice {
            tone,
            message: self.message_or_rule(),
        }
    }

    /// The author's message, or the rule itself when the author wrote none,
    /// in a notation that reads in any language (`TRAME-FEAT-020`).
    pub(super) fn message_or_rule(&self) -> String {
        if !self.message.is_empty() {
            return self.message.clone();
        }
        let range = |limits: NumberBounds, bounds: RangeBounds| {
            let op = match bounds {
                RangeBounds::Exclusive => "<",
                RangeBounds::Inclusive => "<=",
            };
            format!("{} {op} x {op} {}", limits.min().get(), limits.max().get())
        };
        match &self.kind {
            ValidationKind::List(values) => values.join(", "),
            ValidationKind::NumberRange { limits, bounds } => range(*limits, *bounds),
            ValidationKind::NumberInteger { limits, bounds } => {
                format!("{}, x = 1, 2, 3 ...", range(*limits, *bounds))
            }
            ValidationKind::TextLength { min, max } => match (min, max) {
                (Some(min), Some(max)) => format!("{} <= len <= {}", min.get(), max.get()),
                (Some(min), None) => format!("len >= {}", min.get()),
                (None, Some(max)) => format!("len <= {}", max.get()),
                (None, None) => String::new(),
            },
            ValidationKind::DateRange { min, max } => match (min, max) {
                (Some(min), Some(max)) => format!("{} <= x <= {}", iso(*min), iso(*max)),
                (Some(min), None) => format!("x >= {}", iso(*min)),
                (None, Some(max)) => format!("x <= {}", iso(*max)),
                (None, None) => String::new(),
            },
            ValidationKind::ListRange { range, .. } => format!(
                "x in {}",
                render::render(&Expr::Range(crate::logic::formula::types::RangeDep::new(
                    range.top_left.row,
                    range.bottom_right.row,
                    range.top_left.col,
                    range.bottom_right.col,
                )))
            ),
            _ => String::new(),
        }
    }
}

impl ValidationRecord {
    /// The record `value` holds, or `None` for a value no build writes.
    pub(in crate::logic) fn read(value: &LoroValue) -> Option<Self> {
        match value {
            LoroValue::Binary(bytes) => postcard::from_bytes(bytes).ok(),
            _ => None,
        }
    }

    /// The validation, placed through `index`. `None` once a corner line of
    /// it is gone. `place` finds the range a list source names today.
    fn placed(self, index: &SheetIndex, place: ListPlace<'_>) -> Option<Validation> {
        Some(Validation {
            rect: self.range.place(index)?,
            kind: self.rule.kind(place)?,
            on_invalid: self.on_invalid.into(),
            message: self.message,
        })
    }
}

/// The ISO date of the day of `serial`, as a rule names it in any language.
fn iso(serial: Instant<SheetDateTime>) -> String {
    let Some(parts) = crate::message::DateParts::at(serial) else {
        return serial.get().to_string();
    };
    format!(
        "{:04}-{:02}-{:02}",
        parts.year.get(),
        parts.month.get(),
        parts.day.get()
    )
}

/// Whether `n` lies within `limits`, each end admitted per `bounds`.
fn within(n: f64, limits: NumberBounds, bounds: RangeBounds) -> bool {
    let (min, max) = (limits.min().get(), limits.max().get());
    match bounds {
        RangeBounds::Inclusive => min <= n && n <= max,
        RangeBounds::Exclusive => min < n && n < max,
    }
}

/// An outcome that answers `why` and writes nothing.
fn refusal(why: TrameRefusal) -> TrameOutcome {
    TrameOutcome::display_only(vec![TrameEvent::Error { refusal: why }])
}

impl TrameState {
    /// The stored form of `kind`, or `None` for a kind this build does not
    /// store. A pattern and a formula wait for the second pass of the data
    /// tools. A list from a range stores the canonical text of its reference
    /// (`TRAME-FEAT-085`), and is refused past its bound (`TRAME-FEAT-086`).
    fn stored_rule(&self, kind: &ValidationKind) -> Option<StoredRule> {
        Some(match kind {
            ValidationKind::ListRange { sheet, range } => StoredRule::ListRange {
                source: self.list_source(sheet, *range)?,
            },
            other => StoredRule::of(other)?,
        })
    }
}

impl StoredRule {
    /// The stored form of a kind that names no cell, or `None` for one this
    /// build does not store.
    fn of(kind: &ValidationKind) -> Option<Self> {
        Some(match kind {
            ValidationKind::List(values) => Self::List(values.clone()),
            ValidationKind::NumberRange { limits, bounds } => Self::Decimal {
                min: limits.min(),
                max: limits.max(),
                ends: StoredEnds::of(*bounds),
            },
            ValidationKind::NumberInteger { limits, bounds } => Self::Whole {
                min: limits.min(),
                max: limits.max(),
                ends: StoredEnds::of(*bounds),
            },
            ValidationKind::TextLength { min, max } => Self::TextLength {
                min: *min,
                max: *max,
            },
            ValidationKind::DateRange { min, max } => {
                if let (Some(min), Some(max)) = (min, max)
                    && min.get() > max.get()
                {
                    return None;
                }
                Self::Date {
                    min: *min,
                    max: *max,
                }
            }
            ValidationKind::ListRange { .. }
            | ValidationKind::Regex(_)
            | ValidationKind::Formula(_) => return None,
        })
    }

    /// The kind the stored rule holds, a list reference placed by `place`.
    /// `None` for limits a peer wrote highest first, or a reference whose
    /// corner line is gone.
    fn kind(self, place: ListPlace<'_>) -> Option<ValidationKind> {
        Some(match self {
            Self::List(values) => ValidationKind::List(values),
            Self::Decimal { min, max, ends } => ValidationKind::NumberRange {
                limits: NumberBounds::new(min, max).ok()?,
                bounds: ends.into(),
            },
            Self::Whole { min, max, ends } => ValidationKind::NumberInteger {
                limits: NumberBounds::new(min, max).ok()?,
                bounds: ends.into(),
            },
            Self::TextLength { min, max } => ValidationKind::TextLength { min, max },
            Self::Date { min, max } => ValidationKind::DateRange { min, max },
            Self::ListRange { source } => {
                let (sheet, range) = place(&source)?;
                ValidationKind::ListRange { sheet, range }
            }
        })
    }
}

impl StoredEnds {
    fn of(bounds: RangeBounds) -> Self {
        match bounds {
            RangeBounds::Exclusive => Self::Exclusive,
            RangeBounds::Inclusive => Self::Inclusive,
        }
    }
}

impl From<StoredEnds> for RangeBounds {
    fn from(ends: StoredEnds) -> Self {
        match ends {
            StoredEnds::Exclusive => Self::Exclusive,
            StoredEnds::Inclusive => Self::Inclusive,
        }
    }
}

impl StoredOnInvalid {
    fn of(on_invalid: ValidationOnInvalid) -> Self {
        match on_invalid {
            ValidationOnInvalid::Reject => Self::Reject,
            ValidationOnInvalid::Warn => Self::Warn,
            ValidationOnInvalid::Info => Self::Info,
        }
    }
}

impl From<StoredOnInvalid> for ValidationOnInvalid {
    fn from(stored: StoredOnInvalid) -> Self {
        match stored {
            StoredOnInvalid::Reject => Self::Reject,
            StoredOnInvalid::Warn => Self::Warn,
            StoredOnInvalid::Info => Self::Info,
        }
    }
}
