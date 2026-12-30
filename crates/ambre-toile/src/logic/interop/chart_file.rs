//! A chart of the board as an office file holds it, both ways
//! (`ambre-spec-charts.md` section 3, the files).
//!
//! A file gives each series its own labels, and the board keeps one table.
//! The labels of the first series are the ones a reader draws, so they fill
//! the first column. The series of a scatter each keep their own X: those
//! that differ stand on rows of their own.

use ambre_chart::{
    ChartChoices, ChartInks, ChartKind, ChartText, FileCell, FileCells, FileChart, FileSeries,
    Place, SeriesLook, SeriesSlot, ShownSeries,
};
use ambre_client_core::CellFloat;
use ambre_core::index::{Len, Pos};
use ambre_core::{Bounded, Rgb, Validated};

use crate::logic::chart_view::places_of;
use crate::logic::document::chart::{ChartRecord, Spot};
use crate::message::{ChartContent, SeriesContent, TableLine, lines_beside};

/// A chart of the board as an office file holds it.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartOnFile {
    pub chart: FileChart,
    /// What a screen reader hears, empty for none.
    pub description: Validated<ChartText>,
}

impl ChartOnFile {
    /// The chart of `record`, its values with it.
    pub(crate) fn of(record: &ChartRecord) -> Self {
        let places = || (0..record.places().to_usize()).map(Pos::<Place>::from_usize);
        let labels: Vec<FileCell> = places()
            .map(|place| record.cell(Spot::Label(place)).clone())
            .collect();
        let labels = if labels.iter().all(|label| *label == FileCell::Empty) {
            Vec::new()
        } else {
            labels
        };
        let series = record
            .series()
            .iter()
            .zip(record.slots())
            .enumerate()
            .map(|(rank, (line, slot))| {
                let at = Pos::<ShownSeries>::from_usize(rank);
                let look = record.look(line);
                FileSeries {
                    name: held(match record.cell(Spot::Name(at)) {
                        FileCell::Empty => Vec::new(),
                        name => vec![name.clone()],
                    }),
                    across: held(labels.clone()),
                    values: held(
                        places()
                            .map(|place| record.cell(Spot::Value(at, place)).clone())
                            .collect(),
                    ),
                    look: SeriesLook {
                        colour: look.colour.or_else(|| kept_colour(at, slot)),
                        ..look
                    },
                }
            })
            .collect();
        Self {
            chart: FileChart {
                look: record.choices.look.clone(),
                across: places_of(record),
                formats: record.choices.formats.clone(),
                solid: record.solid,
                series,
            },
            description: record.description.clone(),
        }
    }
}

const fn held(cells: Vec<FileCell>) -> FileCells {
    FileCells { range: None, cells }
}

/// The colour a series kept from another place (`CHART-023`). A file colours
/// a series by its rank, so the export names this one.
fn kept_colour(rank: Pos<ShownSeries>, slot: Pos<SeriesSlot>) -> Option<Rgb> {
    let inks = ChartInks::LIGHT;
    let kept = slot.to_usize() % inks.series.len() != rank.to_usize() % inks.series.len();
    kept.then(|| {
        let [r, g, b, _] = inks.of_slot(slot).to_rgba8().to_u8_array();
        Rgb::from_channels(r, g, b)
    })
}

ambre_core::define_flag! {
    /// Whether the table of a board took every value of a file.
    pub(super) enum TableRoom {
        Cut,
        Whole,
    }
}

/// The chart a board keeps for `chart` of a file, one column per series.
pub(super) fn chart_of_file(
    chart: &FileChart,
    description: &Validated<ChartText>,
) -> (ChartContent, TableRoom) {
    let series = &chart.series;
    let blocks = blocks_of(chart);
    let rows = blocks
        .last()
        .map_or(0, |block| (block.start + block.rows).to_usize());
    // The line of the names, then one row per place, inside the bound of the
    // table.
    let room = lines_beside(Len::of(series.len() + 1)).to_usize();
    let mut cells = vec![vec![FileCell::Empty; series.len() + 1]; (rows + 1).min(room)];
    let mut put = |row: usize, column: usize, cell: &FileCell| {
        let row = cells.get_mut(row);
        if let Some(place) = row.and_then(|row| row.get_mut(column)) {
            place.clone_from(cell);
        }
    };
    for (rank, one) in series.iter().enumerate() {
        put(
            0,
            rank + 1,
            one.name.cells.first().unwrap_or(&FileCell::Empty),
        );
    }
    for block in &blocks {
        let first = block.start.next().to_usize();
        for (row, label) in block.labels.iter().enumerate() {
            put(first + row, 0, label);
        }
        for rank in block.series.iter().map(|rank| rank.to_usize()) {
            let values = series.get(rank).map(|one| &one.values.cells);
            for (row, value) in values.into_iter().flatten().enumerate() {
                put(first + row, rank + 1, value);
            }
        }
    }
    let content = ChartContent {
        choices: ChartChoices {
            look: chart.look.clone(),
            formats: chart.formats.clone(),
            places: Some(chart.across),
        },
        solid: chart.solid,
        description: description.clone(),
        cells,
        series: series
            .iter()
            .map(|one| SeriesContent {
                look: one.look,
                slot: None,
            })
            .collect(),
        ..ChartContent::default()
    };
    let whole = rows < room;
    (content, ambre_core::Flag::from_bool(whole))
}

/// The series that share their labels, on rows of their own.
struct Block {
    /// The first row of the block, the line of the names apart.
    start: Pos<TableLine>,
    rows: Len<TableLine>,
    labels: Vec<FileCell>,
    /// The ranks of its series.
    series: Vec<Pos<ShownSeries>>,
}

/// The rows of `chart`: one block, or one per set of X of a scatter.
fn blocks_of(chart: &FileChart) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    let is_scatter = chart.look.kind == ChartKind::Scatter;
    for (rank, one) in chart.series.iter().enumerate() {
        let labels = &one.across.cells;
        let rank = Pos::from_usize(rank);
        let shared = blocks
            .iter_mut()
            .find(|block| !is_scatter || block.labels == *labels);
        let rows = Len::of(labels.len().max(one.values.cells.len()));
        if let Some(block) = shared {
            block.rows = block.rows.max(rows);
            block.series.push(rank);
            if block.labels.is_empty() {
                block.labels.clone_from(labels);
            }
        } else {
            blocks.push(Block {
                start: Pos::default(),
                rows,
                labels: labels.clone(),
                series: vec![rank],
            });
        }
    }
    let several = blocks.len() > 1;
    let mut start = Pos::default();
    for block in &mut blocks {
        block.start = start;
        start += block.rows;
        // X that a file left out are the ranks of the points. One block alone
        // says so with no label.
        if several && block.labels.is_empty() {
            block.labels = (1..=block.rows.get())
                .map(|rank| rank_of(Len::new(rank)))
                .collect();
        }
    }
    blocks
}

fn rank_of(rank: Len<TableLine>) -> FileCell {
    let rank = f64::from(rank.get());
    Bounded::<CellFloat>::new(rank).map_or(FileCell::Empty, FileCell::Number)
}

/// The unit tests of this module.
#[cfg(test)]
#[path = "chart_file_tests.rs"]
mod tests;
