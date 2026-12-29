//! The writes on a chart, and the one drawing its frames share
//! (`ambre-spec-charts.md` section 3).

use std::sync::Arc;

use ambre_chart::FileCell;
use ambre_client_core::DocumentLocale;
use ambre_core::hash::HashSet;
use ambre_core::id::{ChartLine, Element, Id};
use ambre_core::index::Len;

use super::ToileState;
use super::codec::has_type;
use super::names::{ElementKey, Fields};
use crate::logic::chart_view::board_chart;
use crate::logic::command::{ToileError, ToileEvent, ToileOutcome};
use crate::logic::document::chart::{ChartMap, ChartRecord};
use crate::logic::document::values::ElementKind;
use crate::message::{ChartWrite, SharedChart, TableCell, TableSide, lines_beside};

ambre_core::define_flag! {
    /// Whether a write touched a chart since its drawing was made.
    pub(super) enum Freshness {
        Fresh,
        Stale,
    }
}

/// The drawing of a chart, and what it was made from.
pub(super) struct DrawnChart {
    freshness: Freshness,
    size: kurbo::Size,
    locale: DocumentLocale,
    record: ChartRecord,
    view: SharedChart,
}

impl ToileState {
    /// The chart in the map `em` of `id`, drawn for a box of `size`. The same
    /// chart answers the same allocation, so the view lays out its letters
    /// once (`TOILE-UI-604`).
    pub(super) fn drawn_chart(
        &self,
        id: &Id<Element>,
        em: &Fields<ElementKey>,
        size: kurbo::Size,
    ) -> SharedChart {
        // The sides of a box drift with its corner. A move of a chart keeps
        // its drawing.
        let side = |v: f64| (v * 64.0).round() / 64.0;
        let size = kurbo::Size::new(side(size.width), side(size.height));
        let locale = self.document_locale();
        let mut charts = self.charts.borrow_mut();
        let held = charts
            .get(id)
            .filter(|held| held.size == size && held.locale == locale);
        if let Some(held) = held
            && held.freshness == Freshness::Fresh
        {
            return Arc::clone(&held.view);
        }
        let record = ChartRecord::read(em);
        // A move of the element, or a write of a peer that says the same.
        let same = held.filter(|held| held.record == record);
        let view = match same {
            Some(held) => Arc::clone(&held.view),
            None => Arc::new(board_chart(&record, size, locale.forms())),
        };
        let drawn = DrawnChart {
            freshness: Freshness::Fresh,
            size,
            locale,
            record,
            view: Arc::clone(&view),
        };
        charts.insert(id.clone(), drawn);
        view
    }

    /// Mark the drawing of each chart among `written` stale, and drop the one
    /// of a chart that is gone.
    pub(super) fn charts_touched(&self, written: &HashSet<Id<Element>>) {
        let mut charts = self.charts.borrow_mut();
        charts.retain(|id, held| {
            if written.contains(id) {
                held.freshness = Freshness::Stale;
                return self.element_map(id).is_some();
            }
            true
        });
    }

    /// Change the chart `id`, as one undo item. A write that changes nothing
    /// makes neither a commit nor a delta.
    pub(super) fn edit_chart(&mut self, id: &Id<Element>, write: ChartWrite) -> ToileOutcome {
        let Some(em) = self.element_map(id) else {
            return self.err_no_element(id);
        };
        if !has_type(&em, ElementKind::Chart) {
            return ToileOutcome::display_only(vec![ToileEvent::Error(
                ToileError::ContentKindMismatch,
            )]);
        }
        if self.lock_over(id).is_locked() {
            return ToileOutcome::display_only(Vec::new());
        }
        let Some(map) = ChartMap::of(&em) else {
            return ToileOutcome::display_only(vec![ToileEvent::Error(ToileError::WriteFailed)]);
        };
        let before = self.doc.oplog_vv();
        let written = self.write_chart(&map, &ChartRecord::read(&em), write);
        self.doc.commit();
        if self.doc.oplog_vv() == before {
            return ToileOutcome::display_only(
                written.err().map(ToileEvent::Error).into_iter().collect(),
            );
        }
        self.charts_touched(&HashSet::from_iter([id.clone()]));
        let mut events = vec![self.viewport_event()];
        events.extend(written.err().map(ToileEvent::Error));
        self.emit_with_update(events)
    }

    fn write_chart(
        &mut self,
        map: &ChartMap,
        chart: &ChartRecord,
        write: ChartWrite,
    ) -> Result<(), ToileError> {
        match write {
            ChartWrite::Set(settings) => {
                for setting in &settings {
                    map.set(setting)?;
                }
            }
            ChartWrite::Describe(text) => map.describe(&text)?,
            ChartWrite::Series { series, setting } => {
                // A line a peer took away keeps no setting of this user.
                for line in series.iter().filter(|line| chart.series().contains(line)) {
                    map.set_line(line, setting)?;
                }
            }
            ChartWrite::Order(order) => {
                let side = chart.series_side();
                let wanted = arranged(chart.lines(side), &order);
                if wanted != chart.lines(side) {
                    map.keep_colours(chart)?;
                    map.arrange(side, &wanted)?;
                }
            }
            ChartWrite::Switch => map.set_series_in(chart.series_in.switched())?,
            ChartWrite::Fill { at, cells } => self.fill(map, chart, &at, &cells)?,
            ChartWrite::AddLine { side, head } => {
                let across = match side {
                    TableSide::Rows => &chart.columns,
                    TableSide::Columns => &chart.rows,
                };
                if chart.lines(side).len() >= lines_beside(Len::of(across.len())).to_usize() {
                    return Ok(());
                }
                let line = map.add(side, self.mint_chart_line()?)?;
                let cell = match side {
                    TableSide::Rows => chart.columns.first().map(|column| (&line, column)),
                    TableSide::Columns => chart.rows.first().map(|row| (row, &line)),
                };
                if let Some((row, column)) = cell {
                    map.put_cell(row, column, &head)?;
                }
            }
            ChartWrite::RemoveLine(line) => {
                for side in [TableSide::Rows, TableSide::Columns] {
                    // The first line holds the names, so it stays.
                    if chart.lines(side).iter().skip(1).any(|held| *held == line) {
                        if side == chart.series_side() {
                            map.keep_colours(chart)?;
                        }
                        map.remove(side, &line)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Write `cells` with their corner at `at`, with a new line where the
    /// table has none.
    fn fill(
        &mut self,
        map: &ChartMap,
        chart: &ChartRecord,
        at: &TableCell,
        cells: &[Vec<FileCell>],
    ) -> Result<(), ToileError> {
        let place = |lines: &[Id<ChartLine>], line| lines.iter().position(|held| held == line);
        // A line of `at` that a peer took away leaves nowhere to write.
        let (Some(top), Some(left)) = (
            place(&chart.rows, &at.row),
            place(&chart.columns, &at.column),
        ) else {
            return Ok(());
        };
        let height = (top + cells.len()).min(lines_beside(Len::ZERO).to_usize());
        let widest = cells.iter().map(Vec::len).max().unwrap_or(0);
        let width = left + widest;
        let height = height.max(chart.rows.len());
        let width = width.min(lines_beside(Len::of(height)).to_usize());
        let (mut rows, mut columns) = (chart.rows.clone(), chart.columns.clone());
        while rows.len() < height {
            rows.push(map.add(TableSide::Rows, self.mint_chart_line()?)?);
        }
        while columns.len() < width {
            columns.push(map.add(TableSide::Columns, self.mint_chart_line()?)?);
        }
        for (row, cells) in rows.iter().skip(top).zip(cells) {
            for (column, cell) in columns.iter().skip(left).zip(cells) {
                map.put_cell(row, column, cell)?;
            }
        }
        Ok(())
    }
}

/// `lines` with those after the first in the order `wanted`. A line `wanted`
/// leaves out keeps its rank among the last.
fn arranged(lines: &[Id<ChartLine>], wanted: &[Id<ChartLine>]) -> Vec<Id<ChartLine>> {
    let rank = |line: &Id<ChartLine>| {
        let at = wanted.iter().position(|held| held == line);
        at.unwrap_or(wanted.len())
    };
    let mut arranged = lines.to_vec();
    if let Some(series) = arranged.get_mut(1..) {
        series.sort_by_cached_key(rank);
    }
    arranged
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "charts_tests.rs"]
mod tests;
