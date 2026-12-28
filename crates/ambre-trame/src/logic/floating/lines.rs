//! The lines of a range as the series and the places of a chart.

use ambre_chart::{ChartText, Place, SeriesSlot};
use ambre_core::id::{ChartLine, Id, Sheet};
use ambre_core::index::{Len, Pos};
use ambre_core::{Flag as _, Validated};

use crate::logic::document::columns::{col_to_alpha, row_label};
use crate::logic::document::{SheetIndex, Uid};
use crate::logic::formula::types::CellValue;
use crate::logic::formula::{CellId, EngineSheet};
use crate::logic::{HashSet, SheetRoot, TrameState};
use crate::message::{
    CellPos, CellRect, CellStyle, ChartHeads, ChartSource, Col, LineNames, Row, SeriesIn,
};

/// The most series a chart reads, as in Excel.
const SERIES_MAX: usize = 255;

/// A sheet a chart reads: its layout, and the rows no chart draws.
pub(super) struct ReadSheet<'a> {
    pub(super) state: &'a TrameState,
    pub(super) id: &'a Id<Sheet>,
    pub(super) engine: Pos<EngineSheet>,
    pub(super) index: &'a SheetIndex,
    hidden: Option<HashSet<Pos<Row>>>,
}

impl<'a> ReadSheet<'a> {
    pub(super) fn new(
        state: &'a TrameState,
        id: &'a Id<Sheet>,
        index: &'a SheetIndex,
    ) -> Option<Self> {
        let hidden = (*id != state.active_sheet).then(|| {
            let map = state.sheet_map(SheetRoot::FilterHidden, id);
            let keys = map.keys();
            keys.filter_map(|key| index.row_pos(&Uid::parse(&key)?))
                .collect()
        });
        Some(Self {
            state,
            id,
            engine: *state.engine_sheet_by_id.get(id)?,
            index,
            hidden,
        })
    }

    /// Whether a filter hides `row`.
    fn hides(&self, row: Pos<Row>) -> bool {
        self.hidden
            .as_ref()
            .unwrap_or(&self.state.hidden_rows)
            .contains(&row)
    }

    /// The value of `at`, `Empty` for a cell no engine holds.
    pub(super) fn value(&self, at: CellPos) -> CellValue {
        self.index
            .row_id(at.row)
            .zip(self.index.col_id(at.col))
            .and_then(|(row, col)| {
                let cell = CellId::bound(self.engine, row, col);
                self.state.engine.evaluated_value(cell)
            })
            .unwrap_or(CellValue::Empty)
    }

    pub(super) fn style(&self, at: CellPos) -> CellStyle {
        let held = if *self.id == self.state.active_sheet {
            self.state.styles.get(&at).cloned()
        } else {
            self.state.stored_style(self.id, self.index, at)
        };
        held.unwrap_or_else(|| self.state.style_base.clone())
    }

    /// The text `at` shows.
    pub(super) fn text(&self, at: CellPos) -> Validated<ChartText> {
        let text = self.value(at).to_display();
        let forms = self.state.shown_forms();
        let shown = self.state.format_display(at, text, &self.style(at), &forms);
        Validated::new(shown)
    }
}

/// One line of the range, whether the chart shows it or not.
#[derive(Clone, Copy, Debug)]
pub(super) struct RangeLine {
    pub(super) uid: Uid,
    pub(super) slot: Pos<SeriesSlot>,
}

/// The id a message names the series of `line` by.
pub(super) fn chart_line(line: Uid) -> Id<ChartLine> {
    Id::<ChartLine>::from_text(line.to_key_part())
}

/// The cells of a range as series and places.
#[derive(Clone, Debug)]
pub(super) struct RangeLines {
    /// The first cell that holds a value.
    origin: CellPos,
    series_in: SeriesIn,
    /// The cells from the first line to the last that holds a value.
    pub(super) rect: CellRect,
    /// What the ends of the range hold. A range of one line has no line to
    /// spare for them.
    pub(super) heads: ChartHeads,
    pub(super) series: Vec<RangeLine>,
    /// The places a filter leaves, in order.
    pub(super) places: Vec<Pos<Place>>,
}

impl RangeLines {
    /// The lines of `source` in `sheet`, up to the last one that holds a
    /// value. The blank end of a whole column draws nothing, and a write far
    /// below adds no place. `None` for a range that holds no value.
    pub(super) fn of(source: &ChartSource, sheet: &ReadSheet<'_>) -> Option<Self> {
        let first = source.range.top_left;
        let last = last_filled(source.range, sheet)?;
        let rect = CellRect::spanning(first, last);
        let sides = |rect: CellRect| {
            let (rows, cols) = (rect.row_count().get(), rect.col_count().get());
            match source.series_in {
                SeriesIn::Columns => (cols, rows),
                SeriesIn::Rows => (rows, cols),
            }
        };
        let (across, along) = sides(rect);
        // The range says what its ends hold, whatever part of it is filled.
        let (stored_across, stored_along) = sides(source.range);
        let heads = ChartHeads {
            series: LineNames::from_bool(source.heads.series.as_bool() && stored_along > 1),
            places: LineNames::from_bool(source.heads.places.as_bool() && stored_across > 1),
        };
        // The cells before the first value: one line of names on each side.
        let names = u32::from(heads.series.as_bool());
        let labels = u32::from(heads.places.as_bool());
        let (down, right) = match source.series_in {
            SeriesIn::Columns => (names, labels),
            SeriesIn::Rows => (labels, names),
        };
        let mut lines = Self {
            origin: CellPos::new(
                first.row + Len::<Row>::new(down),
                first.col + Len::<Col>::new(right),
            ),
            series_in: source.series_in,
            rect,
            heads,
            series: Vec::new(),
            places: Vec::new(),
        };
        lines.series = (0..across.saturating_sub(labels))
            .map(Pos::<SeriesSlot>::new)
            .filter_map(|slot| {
                let at = lines.cell(slot, Pos::ZERO);
                let uid = match lines.series_in {
                    SeriesIn::Columns => sheet.index.col_id(at.col)?,
                    SeriesIn::Rows => {
                        if sheet.hides(at.row) {
                            return None;
                        }
                        sheet.index.row_id(at.row)?
                    }
                };
                Some(RangeLine { uid, slot })
            })
            .take(SERIES_MAX)
            .collect();
        lines.places = (0..along.saturating_sub(names))
            .map(Pos::<Place>::new)
            .filter(|place| {
                let at = lines.cell(Pos::ZERO, *place);
                lines.series_in == SeriesIn::Rows || !sheet.hides(at.row)
            })
            .collect();
        Some(lines)
    }

    /// The cell of the series `slot` at `place`.
    pub(super) fn cell(&self, slot: Pos<SeriesSlot>, place: Pos<Place>) -> CellPos {
        let (down, right) = match self.series_in {
            SeriesIn::Columns => (place.get(), slot.get()),
            SeriesIn::Rows => (slot.get(), place.get()),
        };
        CellPos::new(
            self.origin.row + Len::<Row>::new(down),
            self.origin.col + Len::<Col>::new(right),
        )
    }

    /// The cell that labels `place`, `None` for a range with no labels.
    pub(super) fn label(&self, place: Pos<Place>) -> Option<CellPos> {
        if !self.heads.places.as_bool() {
            return None;
        }
        let at = self.cell(Pos::ZERO, place);
        Some(match self.series_in {
            SeriesIn::Columns => CellPos::new(at.row, at.col.prev()?),
            SeriesIn::Rows => CellPos::new(at.row.prev()?, at.col),
        })
    }

    /// The name of the series `slot`: its first cell, or the letter or the
    /// number of its line when the range names none.
    pub(super) fn name(
        &self,
        slot: Pos<SeriesSlot>,
        sheet: &ReadSheet<'_>,
    ) -> Validated<ChartText> {
        let first = self.cell(slot, Pos::ZERO);
        let head = match self.series_in {
            _ if !self.heads.series.as_bool() => None,
            SeriesIn::Columns => first.row.prev().map(|row| CellPos::new(row, first.col)),
            SeriesIn::Rows => first.col.prev().map(|col| CellPos::new(first.row, col)),
        };
        head.map(|at| sheet.text(at))
            .filter(|name| !name.as_str().is_empty())
            .unwrap_or_else(|| {
                Validated::new(match self.series_in {
                    SeriesIn::Columns => col_to_alpha(first.col),
                    SeriesIn::Rows => row_label(first.row),
                })
            })
    }
}

/// The last row and the last column of `range` that hold a value in it.
fn last_filled(range: CellRect, sheet: &ReadSheet<'_>) -> Option<CellPos> {
    let first = range.top_left;
    let last = CellPos::new(
        range.bottom_right.row.min(sheet.index.row_len().last()?),
        range.bottom_right.col.min(sheet.index.col_len().last()?),
    );
    if last.row < first.row || last.col < first.col {
        return None;
    }
    let used = CellRect::spanning(first, last);
    let filled = |at| !matches!(sheet.value(at), CellValue::Empty);
    let row = used.rows().into_iter().rev().find(|row| {
        let mut cols = used.cols().into_iter();
        cols.any(|col| filled(CellPos::new(*row, col)))
    })?;
    let col = used.cols().into_iter().rev().find(|col| {
        let mut rows = first.row.through(row).into_iter();
        rows.any(|row| filled(CellPos::new(row, *col)))
    })?;
    Some(CellPos::new(row, col))
}

/// How a new chart of `range` reads it: the shorter side holds the series,
/// and an end line of texts or of dates holds names.
pub(super) fn source_of(range: CellRect, sheet: &ReadSheet<'_>) -> ChartSource {
    let first = range.top_left;
    let last = last_filled(range, sheet).unwrap_or(first);
    let used = CellRect::spanning(first, last);
    let series_in = if used.col_count().get() > used.row_count().get() {
        SeriesIn::Rows
    } else {
        SeriesIn::Columns
    };
    let corner_is_empty = matches!(sheet.value(first), CellValue::Empty);
    let names = |mut cells: Box<dyn Iterator<Item = CellPos>>| {
        // Years over the columns are names when nothing stands in the corner.
        let mut held = 0;
        let named = cells.all(|at| match sheet.value(at) {
            CellValue::Empty => true,
            CellValue::Text(_) => {
                held += 1;
                true
            }
            CellValue::Number(_) => {
                held += 1;
                corner_is_empty
                    || crate::logic::number_format::ShownAs::of(&sheet.style(at).format)
                        == crate::logic::number_format::ShownAs::Date
            }
            _ => false,
        });
        LineNames::from_bool(named && held > 0)
    };
    let top = names(Box::new(
        used.cols()
            .into_iter()
            .skip(1)
            .map(move |col| CellPos::new(first.row, col)),
    ));
    let left = names(Box::new(
        used.rows()
            .into_iter()
            .skip(1)
            .map(move |row| CellPos::new(row, first.col)),
    ));
    // One column has no column beside it: its first cell alone can name it.
    let top = if used.col_count() == Len::ONE {
        LineNames::from_bool(matches!(sheet.value(first), CellValue::Text(_)))
    } else {
        top
    };
    let left = if used.row_count() == Len::ONE {
        LineNames::from_bool(matches!(sheet.value(first), CellValue::Text(_)))
    } else {
        left
    };
    // Two columns of numbers and nothing else are the X and the Y of points.
    let (across, series, mut places) = match series_in {
        SeriesIn::Columns => (used.col_count().get(), top, left),
        SeriesIn::Rows => (used.row_count().get(), left, top),
    };
    if across == 2 {
        places = LineNames::Names;
    }
    ChartSource {
        range,
        series_in,
        heads: ChartHeads { series, places },
    }
}
