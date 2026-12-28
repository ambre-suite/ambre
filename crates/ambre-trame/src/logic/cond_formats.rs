// ambre-trame/src/logic/cond_formats.rs
// The conditional formats of a sheet (`trame-cell-styles`, section 3).
//
// A rule recolours a cell at display time. Its result is an override the
// viewport merges over the stored style, and never a write: the stored style
// stays the author's (`TRAME-FEAT-028`).

use super::cond_spread::{Painted, Spread};
use super::following::FollowingRange;
use super::repaint::Repaint;
use super::*;
use crate::logic::formula::ACTIVE_SHEET;
use crate::logic::formula::shift::shift_expr;
use crate::logic::formula::text::CellText;
use crate::message::{
    CondFormatKind, CondStyle, Percent, Ranks, RuleSide, TrameRefusal, literal_of,
};
use ambre_core::id::CondFormat;
use ambre_core::{Count, Rgb};
use serde::{Deserialize, Serialize};
use std::cell::OnceCell;

/// What the register of one rule holds, postcard-encoded whole. The map key
/// is the rule's minted id. The range follows its cells (`TRAME-407`).
#[derive(Serialize, Deserialize)]
pub(in crate::logic) struct CondFormatRecord {
    pub(in crate::logic) range: FollowingRange,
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
    /// range (`TRAME-430`).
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
    pub(super) rule: CondFormatKind,
    pub(super) style: CondStyle,
}

/// The most entries a sheet's rule map is read for. A peer writes them, so
/// the walk is bounded the same way on every peer.
const COND_FORMAT_MAX_ENTRIES: usize = 4_096;

/// The room between the last rule and a new one, so most moves write the one
/// rule moved.
const RANK_STEP: i64 = 1_024;

/// The ranks of the rules in a new order, from the ranks they `held`, once the
/// one at `moved` took its place there. Two rules side by side end on two
/// ranks around the one moved. The others keep theirs, unless it finds no
/// room: it then pushes the rules after it, up to the first gap.
fn settled(held: &[i64], moved: usize) -> Vec<i64> {
    let before = moved.checked_sub(1).and_then(|at| held.get(at)).copied();
    let after = moved.checked_add(1).and_then(|at| held.get(at)).copied();
    let rank = match (before, after) {
        (None, None) => held.get(moved).copied(),
        (None, Some(after)) => after.checked_sub(RANK_STEP),
        (Some(before), None) => before.checked_add(RANK_STEP),
        (Some(before), Some(after)) => {
            let middle = before.midpoint(after);
            if before < middle && middle < after {
                Some(middle)
            } else {
                before.checked_add(1)
            }
        }
    };
    rank.and_then(|rank| pushed(held, moved, rank))
        .unwrap_or_else(|| {
            // A rank a peer wrote at an end of the scale leaves no room.
            (0_i64..)
                .map(|at| at.saturating_mul(RANK_STEP))
                .take(held.len())
                .collect()
        })
}

/// `held` with `rank` at `moved`, and each rule after it past the one before.
/// `None` when the scale ends first.
fn pushed(held: &[i64], moved: usize, rank: i64) -> Option<Vec<i64>> {
    let mut ranks = held.to_vec();
    *ranks.get_mut(moved)? = rank;
    let mut last = rank;
    for next in ranks.iter_mut().skip(moved).skip(1) {
        if *next > last {
            break;
        }
        *next = last.checked_add(1)?;
        last = *next;
    }
    Some(ranks)
}

impl TrameState {
    /// Add a conditional format over `range` of the active sheet, which draws
    /// after every other one (`TRAME-FEAT-018`, `TRAME-421`). One commit: one
    /// undo item, one delta.
    pub(super) fn add_cond_format(
        &mut self,
        sheet_id: &Id<Sheet>,
        range: CellRect,
        rule: &CondFormatKind,
        style: CondStyle,
    ) -> TrameOutcome {
        let Some(uid) = self.mint_uid() else {
            return TrameOutcome::display_only(vec![]);
        };
        let id = Id::<CondFormat>::mint_from(uid.peer, uid.counter);
        self.put_cond_format(sheet_id, &id, range, rule, style)
    }

    /// Write the rule `id` of the active sheet as this one, at the place it
    /// holds. A rule a peer removed meanwhile comes back, last: the user who
    /// saves it had it in front of them (`TRAME-422`).
    pub(super) fn update_cond_format(
        &mut self,
        sheet_id: &Id<Sheet>,
        id: &Id<CondFormat>,
        range: CellRect,
        rule: &CondFormatKind,
        style: CondStyle,
    ) -> TrameOutcome {
        self.put_cond_format(sheet_id, id, range, rule, style)
    }

    /// Put the rule `id` of the active sheet on `side` of `other` in the order
    /// the rules draw in (`TRAME-423`). It writes the rules whose rank has to
    /// change, one alone while the ranks leave room. A no-op when either is
    /// gone, or when the rule stands there already.
    pub(super) fn move_cond_format(
        &mut self,
        sheet_id: &Id<Sheet>,
        id: &Id<CondFormat>,
        side: RuleSide,
        other: &Id<CondFormat>,
    ) -> TrameOutcome {
        if *sheet_id != self.active_sheet {
            return refusal(TrameRefusal::RuleOffScreen);
        }
        let mut order = self.cond_format_records(&self.active_sheet);
        let place = |order: &[(Id<CondFormat>, CondFormatRecord)], id: &Id<CondFormat>| {
            order.iter().position(|(held, _)| held == id)
        };
        let nothing = || TrameOutcome::display_only(vec![]);
        let (Some(from), Some(_)) = (place(&order, id), place(&order, other)) else {
            return nothing();
        };
        let moved = order.remove(from);
        let Some(at) = place(&order, other) else {
            return nothing();
        };
        let to = match side {
            RuleSide::Before => at,
            RuleSide::After => at.saturating_add(1),
        };
        if to == from {
            return nothing();
        }
        order.insert(to, moved);
        let held: Vec<i64> = order.iter().map(|(_, record)| record.priority).collect();
        for ((id, mut record), rank) in order.into_iter().zip(settled(&held, to)) {
            if record.priority != rank {
                record.priority = rank;
                self.insert_cond_format(&id, &record);
            }
        }
        self.doc.commit();
        self.cond_formats_written()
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

    /// Write the rule `id` over `range` at the place it holds, last for a new
    /// one, and commit.
    fn put_cond_format(
        &mut self,
        sheet_id: &Id<Sheet>,
        id: &Id<CondFormat>,
        range: CellRect,
        rule: &CondFormatKind,
        style: CondStyle,
    ) -> TrameOutcome {
        if *sheet_id != self.active_sheet {
            return refusal(TrameRefusal::RuleOffScreen);
        }
        if let Err(why) = self.materialize(range.top_left) {
            return TrameOutcome::display_only(vec![why.notice()]);
        }
        let Some(stored) = self.stored_cond_rule(rule) else {
            return refusal(TrameRefusal::RuleNotSupported);
        };
        let record = CondFormatRecord {
            range: FollowingRange::over(range, &self.index),
            priority: self.rank_of(id),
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
        let record = CondFormatRecord {
            range: FollowingRange::over(rule.rect, &self.index),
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
    /// names. `None` when an operand names a sheet no tab carries.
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
            CondFormatKind::ColorScale2 {
                min_color,
                max_color,
            } => StoredCondRule::ColorScale2 {
                min_color: *min_color,
                max_color: *max_color,
            },
            CondFormatKind::ColorScale3 {
                min_color,
                mid_color,
                max_color,
            } => StoredCondRule::ColorScale3 {
                min_color: *min_color,
                mid_color: *mid_color,
                max_color: *max_color,
            },
            CondFormatKind::DataBar { color } => StoredCondRule::DataBar { color: *color },
            CondFormatKind::TopN(count) => StoredCondRule::TopN(*count),
            CondFormatKind::BottomN(count) => StoredCondRule::BottomN(*count),
            CondFormatKind::TopNPercent(share) => StoredCondRule::TopNPercent(*share),
            CondFormatKind::BottomNPercent(share) => StoredCondRule::BottomNPercent(*share),
        })
    }

    /// The conditional formats of the active sheet, first rule first.
    pub(super) fn cond_formats(&self) -> Vec<Conditional> {
        self.cond_formats_of(&self.active_sheet, &self.index)
    }

    /// The conditional formats of `sheet`, placed through `index`, its sheet
    /// index, in ascending priority, the id breaking a tie the same way on
    /// every peer. A rule with a corner on a line that is gone covers nothing.
    /// An entry no build writes is said and skipped (`TRAME-248`).
    pub(super) fn cond_formats_of(
        &self,
        sheet: &Id<Sheet>,
        index: &SheetIndex,
    ) -> Vec<Conditional> {
        self.cond_format_records(sheet)
            .into_iter()
            .filter_map(|(id, record)| {
                Some(Conditional {
                    id,
                    rect: record.range.place(index)?,
                    rule: record.rule.kind(),
                    style: record.style,
                })
            })
            .collect()
    }

    /// The registers of the conditional formats of `sheet`, in the order the
    /// rules draw in: ascending priority, the id breaking a tie.
    pub(super) fn cond_format_records(
        &self,
        sheet: &Id<Sheet>,
    ) -> Vec<(Id<CondFormat>, CondFormatRecord)> {
        let LoroValue::Map(entries) = self.cond_format_map(sheet).get_value() else {
            return Vec::new();
        };
        let mut keyed: Vec<(&String, &LoroValue)> = entries.iter().collect();
        keyed.sort_by(|a, b| a.0.cmp(b.0));
        let mut records: Vec<(Id<CondFormat>, CondFormatRecord)> = keyed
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
                Some((Id::<CondFormat>::from_text(key.clone()), record))
            })
            .collect();
        // The sort is stable, so two rules of one priority stay in id order.
        records.sort_by_key(|(_, record)| record.priority);
        records
    }

    /// The rank the rule `id` of the active sheet holds, or the one after
    /// every other for a rule it does not hold (`TRAME-421`).
    fn rank_of(&self, id: &Id<CondFormat>) -> i64 {
        let records = self.cond_format_records(&self.active_sheet);
        let held = records.iter().find(|(key, _)| key == id);
        held.map_or_else(
            || {
                records
                    .last()
                    .map_or(0, |(_, last)| last.priority.saturating_add(RANK_STEP))
            },
            |(_, record)| record.priority,
        )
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
                    CondFormatKind::ColorScale2 { .. }
                    | CondFormatKind::ColorScale3 { .. }
                    | CondFormatKind::DataBar { .. }
                    | CondFormatKind::TopN(_)
                    | CondFormatKind::BottomN(_)
                    | CondFormatKind::TopNPercent(_)
                    | CondFormatKind::BottomNPercent(_) => Test::Spread(self.spread_of(&rule)),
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
    /// cell than the one it colours. A value written anywhere repaints the
    /// cells a formula colours. One written in the range of a scale, a bar or
    /// a ranking repaints that range (`TRAME-357`).
    pub(super) fn widen_for_cond_formats(&self, repaint: Repaint) -> Repaint {
        let Repaint::Cells(Some(written)) = repaint else {
            return repaint;
        };
        self.cond_formats()
            .into_iter()
            .filter(|rule| match rule.rule.reads() {
                Reads::Itself => false,
                Reads::ItsRange => rule.rect.overlaps(written),
                Reads::AnyCell => true,
            })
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
    /// The place of the number in the range, `None` when the rule marks none.
    Spread(Option<Spread>),
}

/// The cells the result of a rule moves with.
enum Reads {
    /// The one it colours.
    Itself,
    /// Every cell of its range.
    ItsRange,
    /// Any cell: a formula, or an operand that is one.
    AnyCell,
}

/// One operand of a rule: a value, or a formula moved to each cell tested.
enum Operand {
    Literal(CellValue),
    Formula(Expr),
    /// A formula that no longer parses: it matches nothing.
    Broken,
}

impl CondTests<'_> {
    /// What the first rule that matches the cell `at`, which shows `shown`,
    /// draws over it (`TRAME-FEAT-018`). `None` when no rule covers the cell
    /// or none matches.
    pub(super) fn style_at(&self, at: CellPos, shown: &str) -> Option<Painted> {
        self.rules
            .iter()
            .filter(|(rule, _)| rule.rect.contains(at))
            .find_map(|(rule, test)| match test {
                Test::Spread(spread) => spread.as_ref()?.paint(self.number_at(at)?, rule.style),
                _ => self
                    .matches(test, rule.rect.top_left, at, shown)
                    .then_some(Painted::plain(rule.style)),
            })
    }

    /// The finite number the cell `at` holds.
    fn number_at(&self, at: CellPos) -> Option<f64> {
        let state = self.state;
        match state.engine.evaluated_value(state.active_cell_id(at)) {
            Some(CellValue::Number(n)) if n.is_finite() => Some(n),
            _ => None,
        }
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
            // `style_at` places a number itself.
            Test::Spread(_) => false,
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
    /// The cells the rule's result moves with.
    fn reads(&self) -> Reads {
        let formula = |text: &str| {
            if text.starts_with('=') {
                Reads::AnyCell
            } else {
                Reads::Itself
            }
        };
        match self {
            Self::GreaterThan(v)
            | Self::LessThan(v)
            | Self::Equal(v)
            | Self::Contains(v)
            | Self::StartsWith(v) => formula(v),
            Self::Between { low, high } => match formula(low) {
                Reads::Itself => formula(high),
                reads => reads,
            },
            Self::Formula(_) => Reads::AnyCell,
            Self::IsEmpty | Self::IsNotEmpty | Self::IsError => Reads::Itself,
            Self::ColorScale2 { .. }
            | Self::ColorScale3 { .. }
            | Self::DataBar { .. }
            | Self::TopN(_)
            | Self::BottomN(_)
            | Self::TopNPercent(_)
            | Self::BottomNPercent(_) => Reads::ItsRange,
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

#[cfg(test)]
#[path = "cond_formats_tests.rs"]
mod tests;
