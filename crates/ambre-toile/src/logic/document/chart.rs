//! A chart in the map of its element (`ambre-spec-charts.md` section 3).
//!
//! Each setting has its own key, and one that equals its default has none
//! (`CHART-004`). The values lie in a table. The ids of its rows are one list,
//! and those of its columns another (`TOILE-389`). Each cell stands under the
//! ids of its two lines (`TOILE-386`).

use ambre_chart::{
    ChartChoices, ChartSetting, ChartText, FileCell, Place, SeriesIn, SeriesKey, SeriesLook,
    SeriesSetting, SeriesSlot, ShownSeries, Solid, Stored,
};
use ambre_client_core::CellFloat;
use ambre_core::crdt::CrdtName as _;
use ambre_core::hash::{HashMap, HashSet};
use ambre_core::id::{ChartLine, Id};
use ambre_core::index::{Len, Pos};
use ambre_core::{Bounded, Validated};
use ambre_crdt::Fields;
use loro::{LoroMap, LoroMovableList, LoroResult, LoroValue};

use crate::message::{
    ChartContent, ElementKey, SeriesContent, TableCell, TableSide, ToileError, lines_beside,
};

/// A cell as the chart reads it, whichever side its series stand on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Spot {
    /// The name of a series.
    Name(Pos<ShownSeries>),
    /// The label of a place.
    Label(Pos<Place>),
    Value(Pos<ShownSeries>, Pos<Place>),
}

/// What parts the two halves of a key: the row and the column of a cell, or
/// the line and the setting of a series. No minted id holds it.
const PART: char = '/';

/// The setting that keeps the colour the theme gives a series, once a line
/// before it moved or went (`CHART-023`).
const SLOT: &str = "slot";

/// The word of a chart whose rows are its series.
const ROWS: &str = "rows";

/// A chart as the document holds it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ChartRecord {
    pub(crate) choices: ChartChoices,
    pub(crate) solid: Option<Solid>,
    pub(crate) description: Validated<ChartText>,
    pub(crate) series_in: SeriesIn,
    pub(crate) rows: Vec<Id<ChartLine>>,
    pub(crate) columns: Vec<Id<ChartLine>>,
    /// Row by row, each as long as `columns`.
    pub(crate) cells: Vec<Vec<FileCell>>,
    lines: HashMap<Id<ChartLine>, SeriesContent>,
}

impl ChartRecord {
    /// The chart the map of an element holds.
    pub(crate) fn read(map: &Fields<ElementKey>) -> Self {
        let held = map.map().get_deep_value();
        let Some(held) = held.as_map() else {
            return Self::default();
        };
        let field = |key: ElementKey| held.get(key.as_str());
        let rows = lines_of(field(ElementKey::GridRows));
        let mut columns = lines_of(field(ElementKey::GridCols));
        columns.truncate(lines_beside(Len::of(rows.len())).to_usize());
        Self {
            choices: ChartChoices::read(|key| held.get(key.as_str()).and_then(stored_of)),
            solid: match field(ElementKey::Solid) {
                Some(LoroValue::Binary(bytes)) => postcard::from_bytes(bytes).ok(),
                _ => None,
            },
            description: match field(ElementKey::Description) {
                Some(LoroValue::String(text)) => Validated::new(text.to_string()),
                _ => Validated::default(),
            },
            series_in: match field(ElementKey::SeriesIn) {
                Some(LoroValue::String(word)) if word.as_str() == ROWS => SeriesIn::Rows,
                _ => SeriesIn::Columns,
            },
            cells: cells_of(field(ElementKey::GridCells), &rows, &columns),
            lines: series_of(field(ElementKey::Series)),
            rows,
            columns,
        }
    }

    /// The lines of `side`, the one that names the other side first.
    pub(crate) fn lines(&self, side: TableSide) -> &[Id<ChartLine>] {
        match side {
            TableSide::Rows => &self.rows,
            TableSide::Columns => &self.columns,
        }
    }

    /// The side whose lines are the series.
    pub(crate) const fn series_side(&self) -> TableSide {
        match self.series_in {
            SeriesIn::Columns => TableSide::Columns,
            SeriesIn::Rows => TableSide::Rows,
        }
    }

    /// The lines of the series, in the order of the chart.
    pub(crate) fn series(&self) -> &[Id<ChartLine>] {
        self.lines(self.series_side()).get(1..).unwrap_or_default()
    }

    /// How many places the chart has.
    pub(crate) fn places(&self) -> Len<Place> {
        let across = match self.series_side() {
            TableSide::Rows => &self.columns,
            TableSide::Columns => &self.rows,
        };
        Len::of(across.len().saturating_sub(1))
    }

    /// The row and the column of `spot`. Each line of the names is 0.
    fn lines_at(&self, spot: Spot) -> (usize, usize) {
        let (series, place) = match spot {
            Spot::Name(series) => (series.to_usize() + 1, 0),
            Spot::Label(place) => (0, place.to_usize() + 1),
            Spot::Value(series, place) => (series.to_usize() + 1, place.to_usize() + 1),
        };
        match self.series_side() {
            TableSide::Columns => (place, series),
            TableSide::Rows => (series, place),
        }
    }

    /// What stands at `spot`. A spot past the table is empty.
    pub(crate) fn cell(&self, spot: Spot) -> &FileCell {
        let (row, column) = self.lines_at(spot);
        let row = self.cells.get(row);
        row.and_then(|row| row.get(column))
            .unwrap_or(&FileCell::Empty)
    }

    /// The cell of the table that `spot` reads.
    pub(crate) fn name_of(&self, spot: Spot) -> Option<TableCell> {
        let (row, column) = self.lines_at(spot);
        Some(TableCell {
            row: self.rows.get(row)?.clone(),
            column: self.columns.get(column)?.clone(),
        })
    }

    /// The look of the series of `line`.
    pub(crate) fn look(&self, line: &Id<ChartLine>) -> SeriesLook {
        self.lines
            .get(line)
            .map(|held| held.look)
            .unwrap_or_default()
    }

    /// The colour slot of each series, in the order of the chart. The slot a
    /// series stored is its own; two that name one, and each other, take the
    /// lowest that is free.
    pub(crate) fn slots(&self) -> Vec<Pos<SeriesSlot>> {
        let mut taken: HashSet<Pos<SeriesSlot>> = HashSet::default();
        let mut slots: Vec<Option<Pos<SeriesSlot>>> = Vec::with_capacity(self.series().len());
        for line in self.series() {
            let own = self.lines.get(line).and_then(|held| held.slot);
            slots.push(own.filter(|slot| taken.insert(*slot)));
        }
        let mut free = (0..).map(Pos::<SeriesSlot>::from_usize);
        let mut next = || {
            free.by_ref()
                .find(|slot| !taken.contains(slot))
                .unwrap_or(Pos::ZERO)
        };
        slots
            .into_iter()
            .map(|slot| slot.unwrap_or_else(&mut next))
            .collect()
    }

    /// The chart free of its ids.
    pub(crate) fn content(&self) -> ChartContent {
        let series = self.series().iter().zip(self.slots());
        ChartContent {
            choices: self.choices.clone(),
            solid: self.solid,
            description: self.description.clone(),
            series_in: self.series_in,
            cells: self.cells.clone(),
            series: series
                .map(|(line, slot)| SeriesContent {
                    look: self.look(line),
                    slot: Some(slot),
                })
                .collect(),
        }
    }
}

/// Every id of a list, once.
fn lines_of(list: Option<&LoroValue>) -> Vec<Id<ChartLine>> {
    let Some(LoroValue::List(list)) = list else {
        return Vec::new();
    };
    let mut seen = HashSet::default();
    list.iter()
        .filter_map(|line| match line {
            LoroValue::String(line) => Some(Id::<ChartLine>::from_text(line.to_string())),
            _ => None,
        })
        // An undo beside the edit of a peer may list a line twice.
        .filter(|line| seen.insert(line.clone()))
        .take(lines_beside(Len::ZERO).to_usize())
        .collect()
}

/// The table of the lines `rows` and `columns`. A cell of a line that is gone
/// is left unread (`TOILE-388`).
fn cells_of(
    held: Option<&LoroValue>,
    rows: &[Id<ChartLine>],
    columns: &[Id<ChartLine>],
) -> Vec<Vec<FileCell>> {
    let mut cells = vec![vec![FileCell::Empty; columns.len()]; rows.len()];
    let Some(LoroValue::Map(held)) = held else {
        return cells;
    };
    let ranks = |lines: &'_ [Id<ChartLine>]| -> HashMap<String, usize> {
        let ranked = lines.iter().enumerate();
        ranked
            .map(|(rank, line)| (line.as_str().to_owned(), rank))
            .collect()
    };
    let (row_ranks, column_ranks) = (ranks(rows), ranks(columns));
    for (key, value) in held.iter() {
        let place = key.split_once(PART).and_then(|(row, column)| {
            cells
                .get_mut(*row_ranks.get(row)?)?
                .get_mut(*column_ranks.get(column)?)
        });
        if let Some(cell) = place {
            *cell = cell_of(value);
        }
    }
    cells
}

/// The cell a value of the document is. A number that is not finite is none.
fn cell_of(value: &LoroValue) -> FileCell {
    match value {
        LoroValue::Double(number) => {
            Bounded::<CellFloat>::new(*number).map_or(FileCell::Empty, FileCell::Number)
        }
        LoroValue::String(text) if !text.is_empty() => {
            FileCell::Text(Validated::new(text.to_string()))
        }
        _ => FileCell::Empty,
    }
}

/// What the document holds for `cell`, `None` for an empty one.
fn cell_value(cell: &FileCell) -> Option<LoroValue> {
    match cell {
        FileCell::Empty => None,
        FileCell::Number(number) => Some(number.get().into()),
        FileCell::Text(text) => (!text.as_str().is_empty()).then(|| text.as_str().into()),
    }
}

/// The settings of each line the map `series` names.
fn series_of(held: Option<&LoroValue>) -> HashMap<Id<ChartLine>, SeriesContent> {
    let mut lines: HashMap<Id<ChartLine>, SeriesContent> = HashMap::default();
    let Some(LoroValue::Map(held)) = held else {
        return lines;
    };
    for (key, value) in held.iter() {
        let Some((line, setting)) = key.split_once(PART) else {
            continue;
        };
        let line = Id::<ChartLine>::from_text(line.to_owned());
        if setting == SLOT {
            if let LoroValue::I64(slot) = value
                && let Ok(slot) = u32::try_from(*slot)
            {
                lines.entry(line).or_default().slot = Some(Pos::new(slot));
            }
            continue;
        }
        let read = SeriesKey::parse(setting)
            .zip(stored_of(value))
            .and_then(|(key, stored)| SeriesSetting::read(key, &stored));
        if let Some(setting) = read {
            setting.apply(&mut lines.entry(line).or_default().look);
        }
    }
    lines
}

/// `value` free of its CRDT type.
fn stored_of(value: &LoroValue) -> Option<Stored> {
    match value {
        LoroValue::String(text) => Some(Stored::Text(text.to_string())),
        LoroValue::Double(number) => Some(Stored::Number(*number)),
        _ => None,
    }
}

fn value_of(stored: Stored) -> LoroValue {
    match stored {
        Stored::Text(text) => text.into(),
        Stored::Number(number) => number.into(),
    }
}

/// `value` under `key`, or no key for a default. A write that changes nothing
/// writes nothing.
fn put(map: &LoroMap, key: &str, value: Option<LoroValue>) -> LoroResult<()> {
    let held = map.get(key).and_then(|held| held.into_value().ok());
    match value {
        value if value == held => Ok(()),
        Some(value) => map.insert(key, value),
        None => map.delete(key),
    }
}

fn cell_key(row: &Id<ChartLine>, column: &Id<ChartLine>) -> String {
    format!("{}{PART}{}", row.as_str(), column.as_str())
}

impl From<loro::LoroError> for ToileError {
    fn from(_: loro::LoroError) -> Self {
        Self::WriteFailed
    }
}

/// The containers of a chart, to write in.
pub(crate) struct ChartMap {
    fields: LoroMap,
    rows: LoroMovableList,
    columns: LoroMovableList,
    cells: LoroMap,
    series: LoroMap,
}

impl ChartMap {
    /// The chart in the map of an element, `None` when a container is
    /// missing. No write makes one: two peers would each make their own.
    pub(crate) fn of(map: &Fields<ElementKey>) -> Option<Self> {
        let list = |key| {
            map.get(key)?
                .into_container()
                .ok()?
                .into_movable_list()
                .ok()
        };
        let inner = |key| map.get(key)?.into_container().ok()?.into_map().ok();
        Some(Self {
            fields: map.map().clone(),
            rows: list(ElementKey::GridRows)?,
            columns: list(ElementKey::GridCols)?,
            cells: inner(ElementKey::GridCells)?,
            series: inner(ElementKey::Series)?,
        })
    }

    /// Write `content` in the new map of an element, every container made
    /// with it (`TOILE-029`). `mint` answers a new id at each call.
    ///
    /// # Errors
    ///
    /// A session with no fresh id left, or a write Loro refused.
    pub(crate) fn create(
        map: &Fields<ElementKey>,
        content: &ChartContent,
        mut mint: impl FnMut() -> Result<Id<ChartLine>, ToileError>,
    ) -> Result<(), ToileError> {
        let chart = Self {
            fields: map.map().clone(),
            rows: map.insert_container(ElementKey::GridRows, LoroMovableList::new())?,
            columns: map.insert_container(ElementKey::GridCols, LoroMovableList::new())?,
            cells: map.insert_container(ElementKey::GridCells, LoroMap::new())?,
            series: map.insert_container(ElementKey::Series, LoroMap::new())?,
        };
        // The line of the names stands even in an empty table.
        let count = content
            .cells
            .len()
            .clamp(1, lines_beside(Len::ZERO).to_usize());
        let widest = content.cells.iter().map(Vec::len).max().unwrap_or(0);
        let width = widest.clamp(1, lines_beside(Len::of(count)).to_usize());
        let mut rows = Vec::with_capacity(count);
        for _ in 0..count {
            rows.push(chart.add(TableSide::Rows, mint()?)?);
        }
        let mut columns = Vec::with_capacity(width);
        for _ in 0..width {
            columns.push(chart.add(TableSide::Columns, mint()?)?);
        }
        for (row, cells) in rows.iter().zip(&content.cells) {
            for (column, cell) in columns.iter().zip(cells) {
                chart.put_cell(row, column, cell)?;
            }
        }
        for setting in ChartSetting::all(&content.choices) {
            chart.set(&setting)?;
        }
        chart.describe(&content.description)?;
        chart.set_series_in(content.series_in)?;
        let solid = content.solid.and_then(|s| postcard::to_allocvec(&s).ok());
        put(
            &chart.fields,
            ElementKey::Solid.as_str(),
            solid.map(|bytes| LoroValue::Binary(bytes.into())),
        )?;
        let lines = match content.series_in {
            SeriesIn::Columns => &columns,
            SeriesIn::Rows => &rows,
        };
        for (line, held) in lines.iter().skip(1).zip(&content.series) {
            for setting in SeriesSetting::all(&held.look) {
                chart.set_line(line, setting)?;
            }
            if let Some(slot) = held.slot {
                chart.put_slot(line, slot)?;
            }
        }
        Ok(())
    }

    pub(crate) fn set(&self, setting: &ChartSetting) -> LoroResult<()> {
        put(
            &self.fields,
            setting.key().as_str(),
            setting.stored().map(value_of),
        )
    }

    pub(crate) fn describe(&self, text: &Validated<ChartText>) -> LoroResult<()> {
        let text = text.as_str();
        put(
            &self.fields,
            ElementKey::Description.as_str(),
            (!text.is_empty()).then(|| text.into()),
        )
    }

    pub(crate) fn set_series_in(&self, series_in: SeriesIn) -> LoroResult<()> {
        put(
            &self.fields,
            ElementKey::SeriesIn.as_str(),
            (series_in == SeriesIn::Rows).then(|| ROWS.into()),
        )
    }

    /// One setting of the series of `line`.
    pub(crate) fn set_line(&self, line: &Id<ChartLine>, setting: SeriesSetting) -> LoroResult<()> {
        let key = format!("{}{PART}{}", line.as_str(), setting.key().as_str());
        put(&self.series, &key, setting.stored().map(value_of))
    }

    fn put_slot(&self, line: &Id<ChartLine>, slot: Pos<SeriesSlot>) -> LoroResult<()> {
        let key = format!("{}{PART}{SLOT}", line.as_str());
        put(&self.series, &key, Some(i64::from(slot.get()).into()))
    }

    /// Store the colour slot of each series of `record`, before a line goes
    /// or moves.
    pub(crate) fn keep_colours(&self, record: &ChartRecord) -> LoroResult<()> {
        for (line, slot) in record.series().iter().zip(record.slots()) {
            self.put_slot(line, slot)?;
        }
        Ok(())
    }

    pub(crate) fn put_cell(
        &self,
        row: &Id<ChartLine>,
        column: &Id<ChartLine>,
        cell: &FileCell,
    ) -> LoroResult<()> {
        put(&self.cells, &cell_key(row, column), cell_value(cell))
    }

    const fn list(&self, side: TableSide) -> &LoroMovableList {
        match side {
            TableSide::Rows => &self.rows,
            TableSide::Columns => &self.columns,
        }
    }

    /// `line` after the last one of `side`.
    pub(crate) fn add(&self, side: TableSide, line: Id<ChartLine>) -> LoroResult<Id<ChartLine>> {
        self.list(side).push(line.as_str())?;
        Ok(line)
    }

    /// Take `line` off `side`. Its cells stay, unread, for an undo.
    pub(crate) fn remove(&self, side: TableSide, line: &Id<ChartLine>) -> LoroResult<()> {
        let list = self.list(side);
        for (at, held) in self.listed(side).iter().enumerate().rev() {
            if held == line {
                list.delete(at, 1)?;
            }
        }
        Ok(())
    }

    /// Bring the lines of `side` in the order `wanted`, with as few moves as a
    /// drag of one line needs.
    pub(crate) fn arrange(&self, side: TableSide, wanted: &[Id<ChartLine>]) -> LoroResult<()> {
        let list = self.list(side);
        let mut held = self.listed(side);
        for at in 0..wanted.len() {
            let (Some(want), Some(here)) = (wanted.get(at), held.get(at)) else {
                break;
            };
            if want == here {
                continue;
            }
            // The next line belongs here, so this one went further down.
            let down = (held.get(at + 1) == Some(want))
                .then(|| wanted.iter().position(|line| line == here))
                .flatten();
            let from_to = match down {
                Some(to) => Some((at, to)),
                None => held
                    .iter()
                    .position(|line| line == want)
                    .map(|from| (from, at)),
            };
            if let Some((from, to)) = from_to.filter(|(_, to)| *to < held.len()) {
                list.mov(from, to)?;
                let line = held.remove(from);
                held.insert(to, line);
            }
        }
        Ok(())
    }

    /// Each entry of the list of `side`, as it stands.
    fn listed(&self, side: TableSide) -> Vec<Id<ChartLine>> {
        match self.list(side).get_value() {
            LoroValue::List(list) => list
                .iter()
                .map(|line| line.as_string().map(|s| s.to_string()).unwrap_or_default())
                .map(Id::<ChartLine>::from_text)
                .collect(),
            _ => Vec::new(),
        }
    }
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "chart_tests.rs"]
mod tests;
