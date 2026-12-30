//! What the panel shows of the pivot tables, and what the form of a new one
//! starts from.

use ambre_core::Count;
use ambre_core::id::{Id, Pivot, PivotColumn, Sheet};
use ambre_core::index::{Len, Pos};

use super::label::{Label, Rank};
use super::record::PivotRecord;
use super::settings::{LabelKey, Part};
use super::settle::{Indices, Standing, Worked};
use super::source::{Grows, Range};
use super::total::is_empty;
use crate::TrameEvent;
use crate::logic::document::columns::col_to_alpha;
use crate::logic::document::{SheetIndex, Uid};
use crate::logic::formula::ACTIVE_SHEET;
use crate::logic::formula::types::{CellValue, EngineSheet};
use crate::logic::hash::HashSet;
use crate::logic::number_format::{ShownAs, shown_as};
use crate::logic::{TrameOutcome, TrameState};
use crate::message::{
    CellPos, CellRect, Col, ColumnHolds, LabelKept, PivotArea, PivotBlocker, PivotColumnView,
    PivotField, PivotFieldView, PivotLabelView, PivotLabels, PivotSource, PivotStanding,
    PivotUnread, PivotValueView, PivotView, Row, SortOrder,
};

/// Every table of every sheet, as `all_pivot_records` reads them.
type Records = [(Id<Sheet>, Vec<(Id<Pivot>, PivotRecord)>)];

impl TrameState {
    /// The tables of the active sheet as the panel shows them.
    pub(super) fn pivot_views(&self, records: &Records, indices: &Indices) -> Vec<PivotView> {
        let own = records.iter().find(|(id, _)| *id == self.active_sheet);
        let own = own.map(|(_, records)| records.as_slice());
        own.unwrap_or_default()
            .iter()
            .filter_map(|(id, record)| {
                let table = self.pivots.tables.iter().find(|t| t.asked().id == *id)?;
                Some(self.pivot_view(table, record, indices))
            })
            .collect()
    }

    fn pivot_view(&self, table: &Worked, record: &PivotRecord, indices: &Indices) -> PivotView {
        let asked = table.asked();
        let source = asked.source.and_then(|source| {
            let mut range = source.rect;
            range.bottom_right.row = table.last();
            let sheet = self.sheets_by_idx.get(source.sheet.to_usize())?.clone();
            Some((source.sheet, sheet, range, indices.get(&source.sheet)?))
        });
        let columns = source
            .as_ref()
            .map_or_else(Vec::new, |(at, id, range, index)| {
                let cols = range.cols().into_iter();
                cols.filter_map(|col| {
                    let uid = index.col_id(col)?;
                    Some(PivotColumnView {
                        id: Id::from_text(uid.to_key_part()),
                        title: self.pivot_title(*at, index, CellPos::new(range.top_left.row, col)),
                        holds: self.holds_under((*at, id), index, *range, col),
                    })
                })
                .collect()
            });
        let fields = |area| {
            record
                .fields_of(area)
                .map(|(name, field)| PivotFieldView {
                    field: PivotField {
                        column: Id::from_text(name.column.to_key_part()),
                        part: name.part,
                    },
                    order: field.order,
                })
                .collect()
        };
        let mut filtered: Vec<Uid> = record.left_out.iter().map(|(column, _)| *column).collect();
        filtered.dedup();
        PivotView {
            id: asked.id.clone(),
            corner: asked.corner,
            standing: match table.standing() {
                Standing::Nowhere => PivotStanding::Nowhere,
                Standing::Over(rect) => PivotStanding::Over(rect),
                Standing::Blocked(at) => PivotStanding::Blocked {
                    at,
                    by: self.blocker_at(at),
                    needs: table.needs(),
                },
                Standing::TooLarge => PivotStanding::TooLarge,
                Standing::Circular => PivotStanding::Circular,
                Standing::NoSource => PivotStanding::NoSource,
            },
            source: source.map(|(_, sheet, range, _)| PivotSource {
                sheet,
                range,
                grows: record.grows,
            }),
            columns,
            rows: fields(PivotArea::Rows),
            across: fields(PivotArea::Columns),
            values: record
                .values
                .iter()
                .map(|(id, value)| PivotValueView {
                    id: id.clone(),
                    column: Id::from_text(value.column.to_key_part()),
                    figure: value.figure,
                    share: value.share,
                })
                .collect(),
            filtered: filtered
                .iter()
                .map(|column| Id::from_text(column.to_key_part()))
                .collect(),
            totals: record.totals,
            unread: table.unread().map(|(at, more)| PivotUnread {
                at,
                more: Count::of(more.to_usize()),
            }),
        }
    }

    /// What stands in the way of a table at `at` of the active sheet.
    fn blocker_at(&self, at: CellPos) -> PivotBlocker {
        if !self.cell_source(at).is_empty() {
            PivotBlocker::FilledCell
        } else if self.covered.contains(&at) || self.merges.contains_key(&at) {
            PivotBlocker::MergedCells
        } else {
            PivotBlocker::OtherPivot
        }
    }

    /// The title at `at`, or the letters of its column.
    fn pivot_title(&self, sheet: Pos<EngineSheet>, index: &SheetIndex, at: CellPos) -> String {
        self.engine
            .value_at(sheet, index, at)
            .map(|value| value.to_display())
            .filter(|title| !title.is_empty())
            .unwrap_or_else(|| col_to_alpha(at.col))
    }

    /// What the first filled cell of `col` under the titles holds.
    fn holds_under(
        &self,
        (at, sheet): (Pos<EngineSheet>, &Id<Sheet>),
        index: &SheetIndex,
        range: CellRect,
        col: Pos<Col>,
    ) -> ColumnHolds {
        let first = range.rows().into_iter().skip(1).find_map(|row| {
            let cell = CellPos::new(row, col);
            let value = self.engine.value_at(at, index, cell)?;
            (!is_empty(&value)).then_some((cell, value))
        });
        match first {
            Some((cell, CellValue::Number(_))) => {
                let style = self.stored_style(sheet, index, cell).unwrap_or_default();
                match shown_as(&style.format) {
                    ShownAs::Date => ColumnHolds::Dates,
                    ShownAs::Number => ColumnHolds::Numbers,
                }
            }
            _ => ColumnHolds::Texts,
        }
    }

    /// What `column` of the source of the table `id` holds.
    pub(super) fn column_holds(&self, id: &Id<Pivot>, column: &Id<PivotColumn>) -> ColumnHolds {
        let table = self.pivots.tables.iter().find(|t| t.asked().id == *id);
        let held = table.and_then(|table| {
            let source = table.asked().source?;
            let sheet = self.sheets_by_idx.get(source.sheet.to_usize())?;
            let lines = self.sheet_lines();
            let index = lines.of(sheet, None)?;
            let col = index.col_pos(&Uid::parse(column.as_str())?)?;
            let mut range = source.rect;
            range.bottom_right.row = table.last();
            Some(self.holds_under((source.sheet, sheet), index, range, col))
        });
        held.unwrap_or(ColumnHolds::Texts)
    }

    /// The labels of `column`, each one kept or left out.
    pub(in crate::logic) fn pivot_labels(
        &self,
        id: &Id<Pivot>,
        column: &Id<PivotColumn>,
    ) -> TrameOutcome {
        let labels = self.labels_of(id, column).unwrap_or_default();
        TrameOutcome::display_only(vec![TrameEvent::PivotLabels(Box::new(PivotLabels {
            pivot: id.clone(),
            column: column.clone(),
            labels,
        }))])
    }

    fn labels_of(&self, id: &Id<Pivot>, column: &Id<PivotColumn>) -> Option<Vec<PivotLabelView>> {
        let table = self.pivots.tables.iter().find(|t| t.asked().id == *id)?;
        let source = table.asked().source?;
        let sheet = self.sheets_by_idx.get(source.sheet.to_usize())?;
        let lines = self.sheet_lines();
        let index = lines.of(sheet, None)?;
        let uid = Uid::parse(column.as_str())?;
        let col = index.col_pos(&uid)?;
        let (on, _) = self.pivot_entry(id)?;
        let records = self.pivot_records(&on);
        let (_, record) = records.iter().find(|(held, _)| held == id)?;
        let left_out: HashSet<&LabelKey> = record
            .left_out
            .iter()
            .filter(|(column, _)| *column == uid)
            .map(|(_, label)| label)
            .collect();
        let forms = self.shown_forms();
        let mut seen: HashSet<LabelKey> = HashSet::default();
        let mut found: Vec<(Rank, PivotLabelView)> = Vec::new();
        for row in source.rect.top_left.row.next().through(table.last()) {
            // An empty row makes no group (`PIVOT-008`).
            if source.is_blank(&self.engine, index, row) {
                continue;
            }
            let at = CellPos::new(row, col);
            let value = self.engine.value_at(source.sheet, index, at);
            let label = Label::of(value.as_ref(), Part::Whole);
            let key = label.key();
            if !seen.insert(key.clone()) {
                continue;
            }
            let style = self.stored_style(sheet, index, at).unwrap_or_default();
            let text = value.map_or_else(String::new, |value| value.to_display());
            let kept = if left_out.contains(&key) {
                LabelKept::LeftOut
            } else {
                LabelKept::Kept
            };
            found.push((
                Rank::of(&label),
                PivotLabelView {
                    text: self.format_display(at, text, &style, &forms),
                    label: key,
                    kept,
                },
            ));
        }
        found.sort_by(|(a, _), (b, _)| a.cmp(b, SortOrder::Ascending));
        Some(found.into_iter().map(|(_, view)| view).collect())
    }

    /// The source a new table starts from: the cells the user selected, or
    /// the filled cells around theirs, less a total at the foot
    /// (`PIVOT-019`).
    pub(in crate::logic) fn propose_pivot_source(&self) -> TrameOutcome {
        let selected = self.selected().every_cell();
        let source = if selected.extent() == ambre_bus::MergeSpan::CELL {
            self.filled_around(self.active)
                .map(|range| (range, Grows::Under))
        } else {
            Some((selected, Grows::No))
        };
        let source = source.map(|(range, grows)| PivotSource {
            sheet: self.active_sheet.clone(),
            range,
            grows,
        });
        TrameOutcome::display_only(vec![TrameEvent::PivotProposed(source)])
    }

    /// The block of filled cells around `at`, its titles in the first row.
    pub(in crate::logic) fn filled_around(&self, at: CellPos) -> Option<CellRect> {
        let used = self.index.used_range()?;
        let filled = |row: Pos<Row>, col: Pos<Col>| {
            let cell = self.active_cell_id(CellPos::new(row, col));
            self.engine.is_filled(cell)
        };
        let row_filled = |row, rect: CellRect| rect.cols().into_iter().any(|col| filled(row, col));
        let col_filled = |col, rect: CellRect| rect.rows().into_iter().any(|row| filled(row, col));
        let mut rect = CellRect::cell(at);
        loop {
            let before = rect;
            // The cell beside a corner joins the block too.
            let around = |rect: CellRect| {
                CellRect::spanning(
                    CellPos::new(
                        rect.top_left.row.prev().unwrap_or(Pos::ZERO),
                        rect.top_left.col.prev().unwrap_or(Pos::ZERO),
                    ),
                    CellPos::new(rect.bottom_right.row.next(), rect.bottom_right.col.next()),
                )
            };
            while rect.bottom_right.row < used.bottom_right.row
                && row_filled(rect.bottom_right.row.next(), around(rect))
            {
                rect.bottom_right.row = rect.bottom_right.row.next();
            }
            while let Some(row) = rect.top_left.row.prev()
                && row_filled(row, around(rect))
            {
                rect.top_left.row = row;
            }
            while rect.bottom_right.col < used.bottom_right.col
                && col_filled(rect.bottom_right.col.next(), around(rect))
            {
                rect.bottom_right.col = rect.bottom_right.col.next();
            }
            while let Some(col) = rect.top_left.col.prev()
                && col_filled(col, around(rect))
            {
                rect.top_left.col = col;
            }
            if rect == before {
                break;
            }
        }
        if rect == CellRect::cell(at) && !filled(at.row, at.col) {
            return None;
        }
        // The user may stand on the empty cell beside the block.
        while rect.top_left.row < rect.bottom_right.row && !row_filled(rect.top_left.row, rect) {
            rect.top_left.row = rect.top_left.row.next();
        }
        while rect.top_left.col < rect.bottom_right.col && !col_filled(rect.top_left.col, rect) {
            rect.top_left.col = rect.top_left.col.next();
        }
        // A heading over the block is one cell alone, and no row of titles.
        let alone = |row, rect: CellRect| {
            rect.cols()
                .into_iter()
                .filter(|col| filled(row, *col))
                .count()
                == 1
        };
        while rect.col_count() > Len::ONE
            && rect.top_left.row < rect.bottom_right.row
            && alone(rect.top_left.row, rect)
        {
            rect.top_left.row = rect.top_left.row.next();
        }
        while let Some(above) = rect.bottom_right.row.prev()
            && above > rect.top_left.row
        {
            let rows = Range {
                sheet: ACTIVE_SHEET,
                rect: CellRect::spanning(rect.top_left, CellPos::new(above, rect.bottom_right.col)),
                grows: Grows::No,
            };
            if !rows.is_total(&self.engine, &self.index, rect.bottom_right.row) {
                break;
            }
            rect.bottom_right.row = above;
        }
        Some(rect)
    }
}
