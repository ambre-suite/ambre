// ambre-trame/src/logic/cond_formats.rs
// The conditional formats of a sheet (`trame-cell-styles`, section 3).
//
// A rule recolours a cell at display time. Its result is an override the
// viewport merges over the stored style, and never a write: the stored style
// stays the author's (`TRAME-FEAT-028`).

use super::repaint::Repaint;
use super::*;
use crate::logic::formula::ACTIVE_SHEET;
use crate::logic::formula::shift::shift_expr;
use crate::logic::formula::text::CellText;
use crate::message::{
    CondFormatKind, CondFormatPriority, CondStyle, Percent, Ranks, TrameRefusal, literal_of,
};
use ambre_core::id::CondFormat;
use ambre_core::index::Len;
use ambre_core::{Count, Rank, Rgb};
use serde::{Deserialize, Serialize};
use std::cell::OnceCell;

/// What the register of one rule holds, postcard-encoded whole. The map key
/// is the rule's minted id. The rule sits at the key of its top-left cell.
/// The extent counts lines from there, so a rule over a whole column
/// materializes one cell.
#[derive(Serialize, Deserialize)]
pub(in crate::logic) struct CondFormatRecord {
    pub(in crate::logic) top_left: String,
    pub(in crate::logic) rows: Len<Row>,
    pub(in crate::logic) cols: Len<Col>,
    pub(in crate::logic) priority: i64,
    pub(in crate::logic) rule: StoredCondRule,
    pub(in crate::logic) style: CondStyle,
}

/// The predicate a register stores. An operand that opens with `=` is a
/// formula in the stored form a cell keeps, written at the top-left cell.
/// Its references follow their lines. Any other operand is a literal.
#[derive(Serialize, Deserialize)]
pub(in crate::logic) enum StoredCondRule {
    GreaterThan(String),
    LessThan(String),
    Between {
        low: String,
        high: String,
    },
    Equal(String),
    Contains(String),
    StartsWith(String),
    Formula(String),
    IsEmpty,
    IsNotEmpty,
    IsError,
    /// The colour of each value between the lowest and the highest one of the
    /// range. No command writes this kind or one below it yet.
    ColorScale2 {
        min_color: Rgb,
        max_color: Rgb,
    },
    ColorScale3 {
        min_color: Rgb,
        mid_color: Rgb,
        max_color: Rgb,
    },
    DataBar {
        color: Rgb,
    },
    TopN(Count<Ranks>),
    BottomN(Count<Ranks>),
    TopNPercent(Bounded<Percent>),
    BottomNPercent(Bounded<Percent>),
}

/// One conditional format of a sheet, placed at its grid rectangle.
#[derive(Debug, Clone)]
pub(super) struct Conditional {
    pub(super) id: Id<CondFormat>,
    pub(super) rect: CellRect,
    pub(super) priority: Rank<CondFormatPriority>,
    pub(super) rule: CondFormatKind,
    pub(super) style: CondStyle,
}

/// The most entries a sheet's rule map is read for. A peer writes them, so
/// the walk is bounded the same way on every peer.
const COND_FORMAT_MAX_ENTRIES: usize = 4_096;

impl TrameState {
    /// Add a conditional format over `range` of the active sheet
    /// (`TRAME-FEAT-018`). One commit: one undo item, one delta.
    pub(super) fn add_cond_format(
        &mut self,
        sheet_id: &Id<Sheet>,
        range: CellRect,
        rule: &CondFormatKind,
        style: CondStyle,
        priority: Rank<CondFormatPriority>,
    ) -> TrameOutcome {
        let Some(uid) = self.mint_uid() else {
            return TrameOutcome::display_only(vec![]);
        };
        let id = Id::<CondFormat>::mint_from(uid.peer, uid.counter);
        self.put_cond_format(sheet_id, &id, range, rule, style, priority)
    }

    /// Replace the rule `id` of the active sheet. A no-op when no such rule
    /// is stored.
    pub(super) fn update_cond_format(
        &mut self,
        sheet_id: &Id<Sheet>,
        id: &Id<CondFormat>,
        range: CellRect,
        rule: &CondFormatKind,
        style: CondStyle,
        priority: Rank<CondFormatPriority>,
    ) -> TrameOutcome {
        let held = self.cond_format_map(&self.active_sheet).get(id.as_str());
        if *sheet_id != self.active_sheet || held.is_none() {
            return TrameOutcome::display_only(vec![]);
        }
        self.put_cond_format(sheet_id, id, range, rule, style, priority)
    }

    /// Remove the rule `id` of the active sheet. A no-op, with no delta, when
    /// no such rule is stored.
    pub(super) fn remove_cond_format(
        &mut self,
        sheet_id: &Id<Sheet>,
        id: &Id<CondFormat>,
    ) -> TrameOutcome {
        let map = self.cond_format_map(&self.active_sheet);
        if *sheet_id != self.active_sheet || map.get(id.as_str()).is_none() {
            return TrameOutcome::display_only(vec![]);
        }
        let _ = map.delete(id.as_str());
        self.doc.commit();
        self.cond_formats_written()
    }

    /// Write the rule `id` over `range`, and commit.
    fn put_cond_format(
        &mut self,
        sheet_id: &Id<Sheet>,
        id: &Id<CondFormat>,
        range: CellRect,
        rule: &CondFormatKind,
        style: CondStyle,
        priority: Rank<CondFormatPriority>,
    ) -> TrameOutcome {
        if *sheet_id != self.active_sheet {
            return refusal(TrameRefusal::RuleOffScreen);
        }
        if let Err(why) = self.materialize(range.top_left) {
            return TrameOutcome::display_only(vec![why.notice()]);
        }
        let Some(key) = self.index.key_at(range.top_left) else {
            return TrameOutcome::display_only(vec![Unmaterialized::Unwritten.notice()]);
        };
        let Some(stored) = self.stored_cond_rule(rule) else {
            return refusal(TrameRefusal::RuleNotSupported);
        };
        let record = CondFormatRecord {
            top_left: key.as_str().to_owned(),
            rows: range.row_count(),
            cols: range.col_count(),
            priority: priority.get(),
            rule: stored,
            style,
        };
        self.insert_cond_format(id, &record);
        self.doc.commit();
        self.cond_formats_written()
    }

    /// Write the rule an Excel import brings to the active sheet,
    /// uncommitted: the import commits once at its end (`TRAME-IO-122`). A
    /// rule whose formula names nothing this workbook holds is skipped.
    pub(super) fn import_cond_format(&mut self, rule: super::xlsx_conditions::ImportedCondition) {
        let Some(stored) = self.stored_cond_rule(&rule.rule) else {
            return;
        };
        let Some(uid) = self.mint_uid() else {
            return;
        };
        if self.materialize(rule.rect.top_left).is_err() {
            return;
        }
        let Some(key) = self.index.key_at(rule.rect.top_left) else {
            return;
        };
        let record = CondFormatRecord {
            top_left: key.as_str().to_owned(),
            rows: rule.rect.row_count(),
            cols: rule.rect.col_count(),
            priority: rule.priority.get(),
            rule: stored,
            style: rule.style,
        };
        self.insert_cond_format(&Id::<CondFormat>::mint_from(uid.peer, uid.counter), &record);
    }

    /// Write `record` under `id` in the active sheet's map, uncommitted.
    pub(super) fn insert_cond_format(&self, id: &Id<CondFormat>, record: &CondFormatRecord) {
        if let Ok(bytes) = postcard::to_allocvec(record) {
            let _ = self
                .cond_format_map(&self.active_sheet)
                .insert(id.as_str(), LoroValue::Binary(bytes.into()));
        }
    }

    /// The answer to a committed change of the rules: the delta, and the
    /// event that re-fetches the window with the new overrides.
    fn cond_formats_written(&mut self) -> TrameOutcome {
        TrameOutcome {
            display: vec![
                TrameEvent::CondFormatsUpdated {
                    version: self.served_version,
                },
                // The panel lists the rules again (`TRAME-FEAT-093`).
                self.data_rules_event(),
            ],
            update: self.flush_delta(),
            ephemeral: None,
        }
    }

    /// The stored form of `rule`, each formula operand bound to the lines it
    /// names. `None` for a kind this build does not store: the scales, the
    /// bar and the top-N wait for the second pass of the data tools.
    fn stored_cond_rule(&self, rule: &CondFormatKind) -> Option<StoredCondRule> {
        let lines = self.sheet_lines();
        let operand = |text: &str| -> Option<String> {
            if !text.starts_with('=') {
                return Some(text.to_owned());
            }
            self.canonicalize_input(
                &CellText::<SourceForm>::new(text.to_owned()),
                &self.active_sheet,
                &lines,
            )
            .ok()
            .map(|stored| stored.as_str().to_owned())
        };
        Some(match rule {
            CondFormatKind::GreaterThan(v) => StoredCondRule::GreaterThan(operand(v)?),
            CondFormatKind::LessThan(v) => StoredCondRule::LessThan(operand(v)?),
            CondFormatKind::Between { low, high } => StoredCondRule::Between {
                low: operand(low)?,
                high: operand(high)?,
            },
            CondFormatKind::Equal(v) => StoredCondRule::Equal(operand(v)?),
            CondFormatKind::Contains(v) => StoredCondRule::Contains(operand(v)?),
            CondFormatKind::StartsWith(v) => StoredCondRule::StartsWith(operand(v)?),
            CondFormatKind::Formula(source) => StoredCondRule::Formula(operand(source.as_str())?),
            CondFormatKind::IsEmpty => StoredCondRule::IsEmpty,
            CondFormatKind::IsNotEmpty => StoredCondRule::IsNotEmpty,
            CondFormatKind::IsError => StoredCondRule::IsError,
            CondFormatKind::ColorScale2 { .. }
            | CondFormatKind::ColorScale3 { .. }
            | CondFormatKind::DataBar { .. }
            | CondFormatKind::TopN(_)
            | CondFormatKind::BottomN(_)
            | CondFormatKind::TopNPercent(_)
            | CondFormatKind::BottomNPercent(_) => return None,
        })
    }

    /// The conditional formats of the active sheet, first rule first.
    pub(super) fn cond_formats(&self) -> Vec<Conditional> {
        self.cond_formats_of(&self.active_sheet, &self.index)
    }

    /// The conditional formats of `sheet`, placed through `index`, its sheet
    /// index, in ascending priority, the id breaking a tie the same way on
    /// every peer. A rule whose top-left cell no line places is gone with its
    /// cell. An entry no build writes is said and skipped (`TRAME-248`).
    pub(super) fn cond_formats_of(
        &self,
        sheet: &Id<Sheet>,
        index: &SheetIndex,
    ) -> Vec<Conditional> {
        let LoroValue::Map(entries) = self.cond_format_map(sheet).get_value() else {
            return Vec::new();
        };
        let mut keyed: Vec<(&String, &LoroValue)> = entries.iter().collect();
        keyed.sort_by(|a, b| a.0.cmp(b.0));
        let mut rules: Vec<Conditional> = keyed
            .into_iter()
            .take(COND_FORMAT_MAX_ENTRIES)
            .filter_map(|(key, value)| {
                let LoroValue::Binary(bytes) = value else {
                    self.note_unreadable_key();
                    return None;
                };
                let Ok(record) = postcard::from_bytes::<CondFormatRecord>(bytes) else {
                    self.note_unreadable_key();
                    return None;
                };
                let (top_left, _) = index.place(&record.top_left)?;
                Some(Conditional {
                    id: Id::<CondFormat>::from_text(key.clone()),
                    rect: CellRect::spanning(
                        top_left,
                        CellPos::new(
                            top_left.row + record.rows.saturating_sub(Len::<Row>::ONE),
                            top_left.col + record.cols.saturating_sub(Len::<Col>::ONE),
                        ),
                    ),
                    priority: Rank::new(record.priority),
                    rule: record.rule.kind(),
                    style: record.style,
                })
            })
            .collect();
        rules.sort_by(|a, b| {
            a.priority
                .get()
                .cmp(&b.priority.get())
                .then_with(|| a.id.as_str().cmp(b.id.as_str()))
        });
        rules
    }

    /// The rule map of `sheet`.
    fn cond_format_map(&self, sheet: &Id<Sheet>) -> loro::LoroMap {
        self.sheet_map(SheetRoot::CondFormats, sheet)
    }

    /// The rules of the active sheet that meet `window`, ready to test its
    /// cells: each formula parsed once, at today's position of its lines.
    pub(super) fn cond_tests(&self, window: CellRect) -> CondTests<'_> {
        let lines = self.sheet_lines();
        let prepared = self
            .cond_formats()
            .into_iter()
            .filter(|rule| rule.rect.overlaps(window))
            .map(|rule| {
                let formula = |text: &str| -> Operand {
                    let stored = CellText::<StoredForm>::new(text.to_owned());
                    if !stored.is_formula() {
                        return Operand::Literal(literal_operand(text));
                    }
                    let source = self.formula_source(&stored, &self.active_sheet, &lines);
                    match source.formula_body().map(parse_formula) {
                        Some(Ok(ast)) => Operand::Formula(ast),
                        _ => Operand::Broken,
                    }
                };
                let test = match &rule.rule {
                    CondFormatKind::GreaterThan(v) => Test::Greater(formula(v)),
                    CondFormatKind::LessThan(v) => Test::Less(formula(v)),
                    CondFormatKind::Between { low, high } => {
                        Test::Between(formula(low), formula(high))
                    }
                    CondFormatKind::Equal(v) => Test::Equal(formula(v)),
                    CondFormatKind::Contains(v) => Test::Contains(formula(v)),
                    CondFormatKind::StartsWith(v) => Test::StartsWith(formula(v)),
                    CondFormatKind::Formula(source) => Test::Formula(formula(source.as_str())),
                    CondFormatKind::IsEmpty => Test::IsEmpty,
                    CondFormatKind::IsNotEmpty => Test::IsNotEmpty,
                    CondFormatKind::IsError => Test::IsError,
                    _ => Test::Never,
                };
                (rule, test)
            })
            .collect();
        CondTests {
            state: self,
            rules: prepared,
            indices: OnceCell::new(),
        }
    }

    /// `repaint`, widened to every rule whose result can move with another
    /// cell than the one it colours: a formula, or an operand that is one.
    /// A value written anywhere then repaints the cells such a rule colours.
    pub(super) fn widen_for_cond_formats(&self, repaint: Repaint) -> Repaint {
        if !matches!(repaint, Repaint::Cells(Some(_))) {
            return repaint;
        }
        self.cond_formats()
            .into_iter()
            .filter(|rule| rule.rule.reads_other_cells())
            .fold(repaint, |held, rule| held.with_rect(rule.rect))
    }
}

/// The rules one window of cells is tested against, in the order they rule.
pub(super) struct CondTests<'a> {
    state: &'a TrameState,
    rules: Vec<(Conditional, Test)>,
    /// The sheet indices a formula operand compiles against, built on the
    /// first formula the window tests.
    indices: OnceCell<HashMap<Pos<EngineSheet>, SheetIndex>>,
}

/// What one rule tests, its operands ready.
enum Test {
    Greater(Operand),
    Less(Operand),
    Between(Operand, Operand),
    Equal(Operand),
    Contains(Operand),
    StartsWith(Operand),
    Formula(Operand),
    IsEmpty,
    IsNotEmpty,
    IsError,
    Never,
}

/// One operand of a rule: a value, or a formula moved to each cell tested.
enum Operand {
    Literal(CellValue),
    Formula(Expr),
    /// A formula that no longer parses: it matches nothing.
    Broken,
}

impl CondTests<'_> {
    /// The style of the first rule that matches the cell `at`, which shows
    /// `shown` (`TRAME-FEAT-018`). `None` when no rule covers the cell or
    /// none matches.
    pub(super) fn style_at(&self, at: CellPos, shown: &str) -> Option<CondStyle> {
        self.rules
            .iter()
            .filter(|(rule, _)| rule.rect.contains(at))
            .find(|(rule, test)| self.matches(test, rule.rect.top_left, at, shown))
            .map(|(rule, _)| rule.style)
    }

    /// Whether `test` holds for the cell `at` of a rule anchored at `anchor`.
    /// A value of another kind than the operand never matches, and neither
    /// does an empty cell, but for the emptiness tests.
    fn matches(&self, test: &Test, anchor: CellPos, at: CellPos, shown: &str) -> bool {
        let state = self.state;
        let value = state
            .engine
            .evaluated_value(state.active_cell_id(at))
            .unwrap_or(CellValue::Empty);
        let operand = |held: &Operand| self.operand(held, anchor, at);
        let order = |held: &Operand| compare(&value, &operand(held)?);
        match test {
            Test::Greater(v) => order(v).is_some_and(std::cmp::Ordering::is_gt),
            Test::Less(v) => order(v).is_some_and(std::cmp::Ordering::is_lt),
            Test::Equal(v) => order(v).is_some_and(std::cmp::Ordering::is_eq),
            Test::Between(low, high) => {
                let (Some(a), Some(b)) = (order(low), order(high)) else {
                    return false;
                };
                // Either operand may be the lower: Excel admits both orders.
                (a.is_ge() && b.is_le()) || (a.is_le() && b.is_ge())
            }
            Test::Contains(v) => {
                text_of(operand(v)).is_some_and(|needle| fold(shown).contains(&fold(&needle)))
            }
            Test::StartsWith(v) => {
                text_of(operand(v)).is_some_and(|needle| fold(shown).starts_with(&fold(&needle)))
            }
            Test::Formula(v) => {
                matches!(operand(v), Some(CellValue::Boolean(true)))
                    || matches!(operand(v), Some(CellValue::Number(n)) if n != 0.0)
            }
            Test::IsEmpty => matches!(value, CellValue::Empty),
            Test::IsNotEmpty => !matches!(value, CellValue::Empty),
            Test::IsError => matches!(value, CellValue::Error(_)),
            Test::Never => false,
        }
    }

    /// The value of `operand` for the cell `at`. A formula moves by the
    /// offset of `at` from the rule's top-left cell, so a relative reference
    /// reads from the cell tested (`TRAME-FEAT-019`).
    fn operand(&self, operand: &Operand, anchor: CellPos, at: CellPos) -> Option<CellValue> {
        match operand {
            Operand::Literal(value) => Some(value.clone()),
            Operand::Broken => None,
            Operand::Formula(ast) => {
                let state = self.state;
                let moved = shift_expr(ast.clone(), at.row - anchor.row, at.col - anchor.col);
                let indices = self.indices.get_or_init(|| state.engine_indices());
                let ctx = super::formula_ctx::TrameCtx {
                    engine_sheet_by_name: &state.engine_sheet_by_name,
                    engine_sheet_by_id: &state.engine_sheet_by_id,
                    named: &state.named,
                };
                Some(
                    state
                        .engine
                        .evaluate_detached(moved, ACTIVE_SHEET, indices, &ctx),
                )
            }
        }
    }
}

impl CondFormatKind {
    /// Whether the rule's result can move with a cell other than the one it
    /// colours: a formula, or an operand that is one.
    fn reads_other_cells(&self) -> bool {
        let formula = |text: &str| text.starts_with('=');
        match self {
            Self::GreaterThan(v)
            | Self::LessThan(v)
            | Self::Equal(v)
            | Self::Contains(v)
            | Self::StartsWith(v) => formula(v),
            Self::Between { low, high } => formula(low) || formula(high),
            Self::Formula(_) => true,
            _ => false,
        }
    }
}

impl StoredCondRule {
    /// The kind the stored rule holds. A formula operand keeps its stored
    /// form: a reader moves it to today's lines before it runs.
    fn kind(self) -> CondFormatKind {
        match self {
            Self::GreaterThan(v) => CondFormatKind::GreaterThan(v),
            Self::LessThan(v) => CondFormatKind::LessThan(v),
            Self::Between { low, high } => CondFormatKind::Between { low, high },
            Self::Equal(v) => CondFormatKind::Equal(v),
            Self::Contains(v) => CondFormatKind::Contains(v),
            Self::StartsWith(v) => CondFormatKind::StartsWith(v),
            Self::Formula(v) => CondFormatKind::Formula(CellText::<SourceForm>::new(v)),
            Self::IsEmpty => CondFormatKind::IsEmpty,
            Self::IsNotEmpty => CondFormatKind::IsNotEmpty,
            Self::IsError => CondFormatKind::IsError,
            Self::ColorScale2 {
                min_color,
                max_color,
            } => CondFormatKind::ColorScale2 {
                min_color,
                max_color,
            },
            Self::ColorScale3 {
                min_color,
                mid_color,
                max_color,
            } => CondFormatKind::ColorScale3 {
                min_color,
                mid_color,
                max_color,
            },
            Self::DataBar { color } => CondFormatKind::DataBar { color },
            Self::TopN(count) => CondFormatKind::TopN(count),
            Self::BottomN(count) => CondFormatKind::BottomN(count),
            Self::TopNPercent(share) => CondFormatKind::TopNPercent(share),
            Self::BottomNPercent(share) => CondFormatKind::BottomNPercent(share),
        }
    }
}

/// The value a literal operand stands for: a number when it reads as one,
/// else its text.
fn literal_operand(text: &str) -> CellValue {
    let literal = literal_of(text);
    match crate::logic::formula::types::finite_number(literal) {
        Some(n) => CellValue::Number(n),
        None => CellValue::Text(literal.to_owned()),
    }
}

/// How `value` orders against `operand`: numbers by value, texts whatever
/// their case, booleans false first. `None` for two kinds, or an empty cell.
fn compare(value: &CellValue, operand: &CellValue) -> Option<std::cmp::Ordering> {
    match (value, operand) {
        (CellValue::Number(a), CellValue::Number(b)) => a.partial_cmp(b),
        (CellValue::Text(a), CellValue::Text(b)) => {
            Some(crate::logic::formula::text::fold_cmp(a, b))
        }
        (CellValue::Boolean(a), CellValue::Boolean(b)) => Some(a.cmp(b)),
        _ => None,
    }
}

/// The text an operand searches for. A number searches for its digits.
fn text_of(value: Option<CellValue>) -> Option<String> {
    match value? {
        CellValue::Text(text) => Some(text),
        CellValue::Number(n) => Some(CellValue::Number(n).to_display()),
        _ => None,
    }
}

/// `text` folded for a search whatever the case.
fn fold(text: &str) -> String {
    text.to_lowercase()
}

/// An outcome that answers `why` and writes nothing.
fn refusal(why: TrameRefusal) -> TrameOutcome {
    TrameOutcome::display_only(vec![TrameEvent::Error { refusal: why }])
}
