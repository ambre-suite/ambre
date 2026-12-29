//! The charts of a file, into the document and out of it
//! (`1-Foundations/ambre-spec-charts.md` section 3, the files).

use ambre_bus::interop::{Occurrences, Outcome};
use ambre_chart::{ChartLoss, FileAcross};
use ambre_core::id::{Floating, Id, Sheet};
use ambre_core::index::Pos;
use ambre_core::{Count, Point};
use ambre_xlsx::book::{BlockEnd, BookChart, BookSeries, ChartBlock, SeriesAlong};
use ambre_xlsx::cellref::CellRange;
use ambre_xlsx::floating::{Corner as FileCorner, Tie};
use ambre_xlsx::report::XlsxConstruct;

use super::lines::{RangeLines, ReadSheet};
use super::place::{sound_inset, sound_size};
use super::record::{Body, ChartRecord, Corner, FLOATING_MAX, FloatingRecord, LineRecord};
use super::values::ordered;
use crate::logic::cells::SheetLines;
use crate::logic::document::{SheetIndex, Uid};
use crate::logic::following::FollowingRange;
use crate::logic::hash::HashMap;
use crate::logic::xlsx_export::excel_ref;
use crate::logic::xlsx_rules::clipped;
use crate::logic::{Doc, Px, TrameState};
use crate::message::{
    CellPos, ChartHeads, ChartSource, CornerTie, FloatingPlace, LineNames, SeriesIn, SeriesShown,
    SheetName, StackEnd, TrameConstruct, TrameReport,
};

/// A chart of a file, and the sheet its cells stand on.
pub(in crate::logic) struct ImportedChart {
    pub(in crate::logic) source: Id<Sheet>,
    pub(in crate::logic) chart: BookChart,
}

const fn end_of(names: LineNames) -> BlockEnd {
    match names {
        LineNames::Names => BlockEnd::Names,
        LineNames::Values => BlockEnd::Values,
    }
}

const fn names_of(end: BlockEnd) -> LineNames {
    match end {
        BlockEnd::Names => LineNames::Names,
        BlockEnd::Values => LineNames::Values,
    }
}

impl TrameState {
    /// Write `charts` over the active sheet, in front of what stands there.
    /// Every sheet of the file stands already, so a chart finds the lines it
    /// reads. `report` counts each one the sheet refused. The caller commits.
    pub(in crate::logic) fn land_charts(
        &mut self,
        charts: Vec<ImportedChart>,
        report: &mut TrameReport,
    ) {
        let asked = charts.len();
        let room = FLOATING_MAX.saturating_sub(self.floating_records(&self.active_sheet).len());
        let named: Vec<(Uid, ImportedChart)> = charts
            .into_iter()
            .take(room)
            .filter_map(|chart| Some((self.mint_uid()?, chart)))
            .collect();
        let lines = self.sheet_lines();
        let mut stack = self.stack_end(StackEnd::Front);
        let mut landed = 0;
        for (uid, chart) in named {
            let Some(record) = self.imported(chart, stack, &lines) else {
                continue;
            };
            let id = Id::<Floating>::mint_from(uid.peer, uid.counter);
            if let Err(e) = self.create_floating(&self.active_sheet, &id, &record) {
                tracing::warn!("Trame: a chart of the file was refused: {e}");
                continue;
            }
            stack += 1.0;
            landed += 1;
        }
        report.record_count(
            TrameConstruct::Excel(XlsxConstruct::Chart),
            Outcome::Dropped,
            Count::<Occurrences>::of(asked - landed),
        );
    }

    /// The object of a chart of a file. `None` for one past the grid.
    fn imported(
        &self,
        ImportedChart { source, chart }: ImportedChart,
        stack: f64,
        lines: &SheetLines<'_>,
    ) -> Option<FloatingRecord> {
        let block = chart.block?;
        let index = lines.of(&source, None)?;
        let rect = clipped(block.range)?;
        let series_in = match block.along {
            SeriesAlong::Columns => SeriesIn::Columns,
            SeriesAlong::Rows => SeriesIn::Rows,
        };
        let labels = usize::from(block.labels == BlockEnd::Names);
        let block_lines: Vec<Uid> = match series_in {
            SeriesIn::Columns => {
                let cols = rect.cols().into_iter().skip(labels);
                cols.filter_map(|col| index.col_id(col)).collect()
            }
            SeriesIn::Rows => {
                let rows = rect.rows().into_iter().skip(labels);
                rows.filter_map(|row| index.row_id(row)).collect()
            }
        };
        let mut looks: HashMap<Uid, LineRecord> = HashMap::default();
        let mut order: Vec<Uid> = Vec::with_capacity(chart.series.len());
        for series in &chart.series {
            let uid = match series_in {
                SeriesIn::Columns => index.col_id(Pos::new(series.first.col.get())),
                SeriesIn::Rows => index.row_id(Pos::new(series.first.row.get())),
            };
            if let Some(uid) = uid {
                looks.entry(uid).or_default().look = series.look;
                order.push(uid);
            }
        }
        // A line of the block that the file draws no series from stays hidden.
        for uid in &block_lines {
            if !order.contains(uid) {
                looks.entry(*uid).or_default().shown = SeriesShown::Hidden;
            }
        }
        let standing = block_lines.iter().filter(|uid| order.contains(uid));
        if standing.eq(&order) {
            order.clear();
        }
        let cell = clipped(CellRange::spanning(chart.corner.cell, chart.corner.cell))?;
        let place = FloatingPlace {
            cell: cell.top_left,
            inset: chart.corner.inset,
            size: chart.size,
        };
        Some(FloatingRecord {
            corner: Some(self.corner_of(&place)),
            size: Some(sound_size(Some(chart.size))),
            tie: match chart.tie {
                Tie::Moves => CornerTie::Moves,
                Tie::MovesAndSizes => CornerTie::MovesAndSizes,
                Tie::Stays => CornerTie::Fixed,
            },
            stack,
            description: chart.description,
            body: Body::Chart(Box::new(ChartRecord {
                range: Some(FollowingRange::on(&source, rect, index)),
                series_in,
                heads: ChartHeads {
                    series: names_of(block.names),
                    places: names_of(block.labels),
                },
                order,
                lines: looks,
                choices: chart.choices,
                solid: chart.solid,
            })),
        })
    }

    /// The charts of `sheet`, laid out by `index`, as a file takes them. A
    /// chart whose range is gone or blank leaves with no series, and `report`
    /// says so.
    pub(in crate::logic) fn exported_charts(
        &self,
        sheet: &Id<Sheet>,
        index: &SheetIndex,
        lines: &SheetLines<'_>,
        report: &mut TrameReport,
    ) -> Vec<BookChart> {
        let mut charts = Vec::new();
        for (_, record) in self.floating_records(sheet) {
            // A kind of a later build, which this one cannot write.
            let Some(chart) = record.body.into_chart() else {
                let object = TrameConstruct::Excel(XlsxConstruct::Picture);
                report.record(object, Outcome::Dropped);
                continue;
            };
            let Some(corner) = file_corner(record.corner.as_ref(), index) else {
                continue;
            };
            let mut choices = chart.choices.clone();
            let (block, series) = match self.exported_block(&chart, sheet, lines) {
                Some(exported) => {
                    choices.places = Some(exported.places);
                    (Some(exported.block), exported.series)
                }
                None => {
                    let ranges = XlsxConstruct::ChartPart(ChartLoss::Ranges);
                    report.record(TrameConstruct::Excel(ranges), Outcome::Dropped);
                    (None, Vec::new())
                }
            };
            charts.push(BookChart {
                corner,
                size: sound_size(record.size),
                tie: match record.tie {
                    CornerTie::Moves => Tie::Moves,
                    CornerTie::MovesAndSizes => Tie::MovesAndSizes,
                    CornerTie::Fixed => Tie::Stays,
                },
                description: record.description,
                block,
                series,
                choices,
                solid: chart.solid,
            });
        }
        charts
    }

    /// The cells `chart` of the sheet `on` reads, and the series it shows.
    fn exported_block(
        &self,
        chart: &ChartRecord,
        on: &Id<Sheet>,
        lines: &SheetLines<'_>,
    ) -> Option<Exported> {
        let stored = chart.range.as_ref()?;
        let id = stored.sheet().unwrap_or_else(|| on.clone());
        let index = lines.of(&id, None)?;
        let sheet = ReadSheet::new(self, &id, index)?;
        let source = ChartSource {
            range: stored.place(index)?,
            series_in: chart.series_in,
            heads: chart.heads,
        };
        let range = RangeLines::of(&source, &sheet)?;
        let name = self.sheet_names().remove(&id);
        let name = name.unwrap_or_else(|| SheetName::of_id(&id));
        let shows = |uid: &Uid| {
            let line = chart.lines.get(uid);
            line.is_none_or(|line| line.shown == SeriesShown::Shown)
        };
        let series = ordered(&range.series, &chart.order)
            .into_iter()
            .filter(|line| shows(&line.uid))
            .filter_map(|line| {
                Some(BookSeries {
                    first: excel_ref(range.cell(line.slot, Pos::ZERO))?,
                    look: chart.lines.get(&line.uid).copied().unwrap_or_default().look,
                })
            })
            .collect();
        Some(Exported {
            block: ChartBlock {
                sheet: name.as_str().to_owned(),
                range: CellRange::spanning(
                    excel_ref(range.rect.top_left)?,
                    excel_ref(range.rect.bottom_right)?,
                ),
                along: match chart.series_in {
                    SeriesIn::Columns => SeriesAlong::Columns,
                    SeriesIn::Rows => SeriesAlong::Rows,
                },
                names: end_of(range.heads.series),
                labels: end_of(range.heads.places),
            },
            series,
            places: self.placing(chart, &range, &sheet),
        })
    }
}

/// What a file takes of the cells of a chart.
struct Exported {
    block: ChartBlock,
    series: Vec<BookSeries>,
    places: FileAcross,
}

/// `corner` as a file holds it. One whose cell is gone stands at its point,
/// from the first cell, and the codec finds the cell there.
fn file_corner(corner: Option<&Corner>, index: &SheetIndex) -> Option<FileCorner> {
    let (cell, inset) = match corner {
        None => (
            CellPos::ORIGIN,
            Point::new(Px::<Doc>::ZERO, Px::<Doc>::ZERO),
        ),
        Some(corner) => match corner.cell.place(index) {
            Some(rect) => (rect.top_left, sound_inset(corner.inset)),
            None => (CellPos::ORIGIN, sound_point(corner.at)),
        },
    };
    Some(FileCorner {
        cell: excel_ref(cell)?,
        inset,
    })
}

/// `at` on the sheet, whatever a peer wrote.
fn sound_point(at: Point<Px<Doc>>) -> Point<Px<Doc>> {
    let along = |at: Px<Doc>| if at.is_finite() { at } else { Px::<Doc>::ZERO };
    Point::new(along(at.x), along(at.y))
}
