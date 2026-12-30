//! The pivot tables of the workbook, kept true between two commands.
//!
//! The tail of each command and of each batch of a peer comes here. It places
//! the settings on the lines of now, and works out what changed. A long
//! source takes a slice, and the thread at rest goes on with it.

use ambre_bus::{CellRect, Row};
use ambre_core::id::{Id, Pivot, Sheet};
use ambre_core::index::{Len, Pos};

use super::pass::Progress;
use super::record::PivotRecord;
use super::settings::{Field, Filter, LabelKey, Measure, Settings, SourceCol, SourceRow};
use super::settle::{Asked, Ground, Indices, PivotTables, Worked};
use super::source::{Grows, Range};
use super::words::SourceStyles;
use crate::TrameEvent;
use crate::logic::document::{SheetIndex, Uid};
use crate::logic::following::FollowingRange;
use crate::logic::formula::ACTIVE_SHEET;
use crate::logic::formula::types::EngineSheet;
use crate::logic::hash::{HashMap, HashSet};
use crate::logic::repaint::Repaint;
use crate::logic::{TrameOutcome, TrameState};
use crate::message::{PivotArea, PivotSheet};

/// The rows of a source one command reads. A slice of them stays well inside
/// the budget of a command (`PIVOT-026`).
const SLICE: Len<SourceRow> = Len::new(2_000);

/// The settings of the tables, sheet by sheet.
type Records = Vec<(Id<Sheet>, Vec<(Id<Pivot>, PivotRecord)>)>;

/// How far a call works the tables out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::logic) enum Pace {
    Slice,
    /// To the end, for a reader that takes the figures away (`PIVOT-018`).
    Whole,
}

/// Whose edit the tables follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::logic) enum After {
    /// An edit of this user, which may hold the rows a source had taken in.
    OwnEdit,
    /// An undo, a peer's edit, or no edit.
    Other,
}

/// The pivot tables of the workbook and what the view holds of them.
#[derive(Default)]
pub(in crate::logic) struct LivePivots {
    pub(super) tables: PivotTables,
    /// The workbook and the sheet the tables were last settled on.
    at: Option<(loro::Frontiers, Id<Sheet>)>,
    /// The table the running command made.
    pub(super) made: Option<Id<Pivot>>,
    /// The tables of the active sheet, and what the view last heard of them.
    now: PivotSheet,
    told: PivotSheet,
    /// Whether the view still draws the figures from before a pass that ran
    /// whole.
    drawn: Drawn,
    /// The styles the figures and the labels take from their source.
    pub(super) styles: HashMap<Id<Pivot>, SourceStyles>,
}

/// Whether the view was told to draw the figures of now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Drawn {
    #[default]
    Told,
    Owed,
}

impl LivePivots {
    /// The tables of the sheet the engine calls `sheet`.
    pub(super) fn on(&self, sheet: Pos<EngineSheet>) -> impl Iterator<Item = &Worked> {
        self.tables
            .iter()
            .filter(move |table| table.asked().sheet == sheet)
    }
}

impl TrameState {
    /// Work the tables out after a change, and add to `display` what the view
    /// has to draw again.
    pub(in crate::logic) fn follow_pivots(&mut self, display: &mut Vec<TrameEvent>, after: After) {
        self.engine.changed.clear();
        self.settle_pivots(Pace::Slice, after);
        let owed = std::mem::take(&mut self.pivots.drawn) == Drawn::Owed;
        let repaint = if owed {
            Repaint::Whole
        } else {
            Repaint::Cells(None)
        };
        let repaint = self.take_engine_changes(repaint);
        let repaint = self.repaint_with_heights(repaint);
        let whole = display.iter().any(|e| matches!(e, TrameEvent::DataReset));
        if !whole {
            display.extend(self.repaint_event(repaint));
        }
        let made = self.pivots.made.take();
        if made.is_some() || self.pivots.now != self.pivots.told {
            self.pivots.told = self.pivots.now.clone();
            display.push(TrameEvent::Pivots(Box::new(PivotSheet {
                made,
                ..self.pivots.now.clone()
            })));
        }
    }

    /// The tables the view holds, for one that lost an answer.
    pub(in crate::logic) fn told_pivots(&self) -> Option<TrameEvent> {
        let told = &self.pivots.told;
        (!told.tables.is_empty()).then(|| TrameEvent::Pivots(Box::new(told.clone())))
    }

    /// Whether the active sheet holds a table.
    pub(in crate::logic) fn shows_pivots(&self) -> bool {
        self.pivots.on(ACTIVE_SHEET).next().is_some()
    }

    /// Whether a table waits for the rest of its source, for a change it did
    /// not read yet or for its drawing.
    pub(in crate::logic) fn pivots_pending(&self) -> bool {
        let pivots = &self.pivots;
        !pivots.tables.is_empty()
            && (pivots.drawn == Drawn::Owed
                || pivots.tables.is_pending()
                || !self.engine.is_quiet())
    }

    /// Run every pass to its end, for a reader that takes the figures away
    /// (`PIVOT-018`). The view hears of them after.
    pub(in crate::logic) fn settle_whole_pivots(&mut self) {
        if self.pivots_pending() {
            self.settle_undrawn(Pace::Whole);
        }
    }

    /// Work the tables out where no answer to the view follows. It hears of
    /// them at rest.
    pub(super) fn settle_undrawn(&mut self, pace: Pace) {
        self.settle_pivots(pace, After::Other);
        self.pivots.drawn = Drawn::Owed;
    }

    /// The next slice of a table that waits, for the thread at rest.
    pub(in crate::logic) fn pivot_slice(&mut self) -> TrameOutcome {
        let mut display = Vec::new();
        self.follow_pivots(&mut display, After::Other);
        self.tell_floating(&mut display);
        self.tell_tidy(&mut display);
        TrameOutcome::display_only(display)
    }

    /// Work the tables out on the document of now.
    pub(in crate::logic) fn settle_pivots(&mut self, pace: Pace, after: After) {
        let at = (self.doc.state_frontiers(), self.active_sheet.clone());
        let none = self.pivots.tables.is_empty();
        if self.pivots.at.as_ref() == Some(&at)
            && !self.pivots.tables.is_pending()
            && (self.engine.is_quiet() || none && self.engine.is_unwatched())
        {
            return;
        }
        let mut records = self.all_pivot_records();
        if records.is_empty() && none {
            self.pivots.at = Some(at);
            return;
        }
        let indices = self.engine_indices();
        let mut asked = self.asked_pivots(&records, &indices);
        if after == After::OwnEdit && self.hold_grown(&asked, &indices) {
            self.doc.commit();
            records = self.all_pivot_records();
            asked = self.asked_pivots(&records, &indices);
        }
        let merges = self.merges_under(&asked, &indices);
        let left = match pace {
            Pace::Slice => SLICE,
            Pace::Whole => Len::new(u32::MAX),
        };
        let mut tables = std::mem::take(&mut self.pivots.tables);
        let progress = tables.settle(
            &mut Ground {
                engine: &mut self.engine,
                indices: &indices,
                merges: &merges,
            },
            asked,
            left,
        );
        debug_assert!(progress == Progress::Done || pace == Pace::Slice);
        self.pivots.tables = tables;
        let styles: HashMap<Id<Pivot>, SourceStyles> = self
            .pivots
            .tables
            .iter()
            .map(|table| {
                (
                    table.asked().id.clone(),
                    self.source_styles(table, &indices),
                )
            })
            .collect();
        // A format set on the source shows in the table too.
        if styles != self.pivots.styles {
            self.pivots.styles = styles;
            self.pivots.drawn = Drawn::Owed;
        }
        self.pivots.now = PivotSheet {
            tables: self.pivot_views(&records, &indices),
            made: None,
        };
        self.pivots.at = Some((self.doc.state_frontiers(), self.active_sheet.clone()));
    }

    /// The settings of every table of the workbook.
    fn all_pivot_records(&self) -> Records {
        self.sheets_by_idx
            .iter()
            .map(|sheet| (sheet.clone(), self.pivot_records(sheet)))
            .filter(|(_, records)| !records.is_empty())
            .collect()
    }

    /// The tables of `records`, their lines at the places of now.
    fn asked_pivots(&self, records: &Records, indices: &Indices) -> Vec<Asked> {
        let on = |sheet: &Id<Sheet>| {
            let engine = *self.engine_sheet_by_id.get(sheet)?;
            Some((engine, indices.get(&engine)?))
        };
        let mut asked = Vec::new();
        for (sheet, records) in records {
            let Some((sheet, index)) = on(sheet) else {
                continue;
            };
            for (id, record) in records {
                let Some(corner) = &record.corner else {
                    continue;
                };
                let source = record.source.as_ref().and_then(|source| {
                    let (sheet, index) = on(&source.sheet()?)?;
                    let range = Range {
                        sheet,
                        rect: super::commands::in_use(source.place(index)?, index),
                        grows: record.grows,
                    };
                    Some((range, index))
                });
                asked.push(Asked {
                    id: id.clone(),
                    sheet,
                    corner: corner.place(index),
                    source: source.map(|(range, _)| range),
                    settings: source.map_or_else(Settings::default, |(range, index)| {
                        settings_of(record, range.rect, index)
                    }),
                });
            }
        }
        asked
    }

    /// The merged blocks of each sheet that holds a table.
    fn merges_under(
        &self,
        asked: &[Asked],
        indices: &Indices,
    ) -> HashMap<Pos<EngineSheet>, Vec<CellRect>> {
        let mut merges: HashMap<Pos<EngineSheet>, Vec<CellRect>> = HashMap::default();
        for table in asked {
            if merges.contains_key(&table.sheet) {
                continue;
            }
            let mut blocks: Vec<CellRect> = if table.sheet == ACTIVE_SHEET {
                let blocks = self.merges.iter();
                blocks
                    .map(|(first, last)| CellRect::spanning(*first, *last))
                    .collect()
            } else {
                let sheet = self.sheets_by_idx.get(table.sheet.to_usize());
                sheet
                    .zip(indices.get(&table.sheet))
                    .map(|(sheet, index)| self.resolved_merges(sheet, index))
                    .unwrap_or_default()
            };
            blocks.sort_unstable_by_key(|block| (block.top_left, block.bottom_right));
            merges.insert(table.sheet, blocks);
        }
        merges
    }

    /// Write the rows a source had taken in as part of its range, once an
    /// edit leaves an empty one among them (`PIVOT-015`). The rows under the
    /// gap would else leave the figures with no word. A total typed there
    /// ends the source, and nothing is written. Answers whether it wrote.
    fn hold_grown(&self, asked: &[Asked], indices: &Indices) -> bool {
        let mut wrote = false;
        for table in self.pivots.tables.iter() {
            let id = &table.asked().id;
            let now = asked.iter().find(|asked| asked.id == *id);
            let Some((source, index)) = now
                .and_then(|asked| asked.source)
                .filter(|source| source.grows == Grows::Under)
                .and_then(|source| Some((source, indices.get(&source.sheet)?)))
            else {
                continue;
            };
            let Some(last) = self.grown_past_a_gap(table, source, index) else {
                continue;
            };
            let mut range = source.rect;
            range.bottom_right.row = last;
            let Some(sheet) = self.sheets_by_idx.get(source.sheet.to_usize()) else {
                continue;
            };
            let range = FollowingRange::on(sheet, range, index);
            wrote |= self.put_pivot_range(id, range, source.grows).is_ok();
        }
        wrote
    }

    /// The last filled row `table` counted under its source, when an empty
    /// row now parts it from the others.
    fn grown_past_a_gap(
        &self,
        table: &Worked,
        source: Range,
        index: &SheetIndex,
    ) -> Option<Pos<Row>> {
        let counted = table.last_counted(index)?;
        let end = source.last_row(&self.engine, index);
        if counted <= end || !source.is_blank(&self.engine, index, end.next()) {
            return None;
        }
        let under = end.next().through(counted);
        under
            .into_iter()
            .rev()
            .find(|row| !source.is_blank(&self.engine, index, *row))
    }
}

/// The settings of `record`, its columns counted in the source `rect`. A
/// column that left the source asks for nothing, and counts again once it is
/// back.
fn settings_of(record: &PivotRecord, rect: CellRect, index: &SheetIndex) -> Settings {
    let place = |uid: &Uid| -> Option<Pos<SourceCol>> {
        let col = index.col_pos(uid)?;
        rect.cols()
            .contains(col)
            .then(|| Pos::new(col.len_from(rect.top_left.col).get()))
    };
    let fields = |area| {
        record
            .fields_of(area)
            .filter_map(|(name, field)| {
                Some(Field {
                    column: place(&name.column)?,
                    part: name.part,
                    order: field.order,
                })
            })
            .collect()
    };
    let mut left_out: Vec<(Pos<SourceCol>, HashSet<LabelKey>)> = Vec::new();
    for (column, label) in &record.left_out {
        let Some(column) = place(column) else {
            continue;
        };
        match left_out.iter_mut().find(|(held, _)| *held == column) {
            Some((_, labels)) => {
                labels.insert(label.clone());
            }
            None => left_out.push((column, std::iter::once(label.clone()).collect())),
        }
    }
    Settings {
        rows: fields(PivotArea::Rows),
        columns: fields(PivotArea::Columns),
        measures: record
            .values
            .iter()
            .filter_map(|(_, value)| {
                Some(Measure {
                    column: place(&value.column)?,
                    figure: value.figure,
                    share: value.share,
                })
            })
            .collect(),
        filters: left_out
            .into_iter()
            .map(|(column, left_out)| Filter { column, left_out })
            .collect(),
        totals: record.totals,
    }
}

/// The unit tests of the tables of a workbook, from the command to the cells.
#[cfg(test)]
#[path = "live_tests.rs"]
pub(in crate::logic) mod tests;
